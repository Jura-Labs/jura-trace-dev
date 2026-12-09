<script lang="ts">
  import { onMount } from 'svelte';
  import { getAssets, getMonitorOverview, getAuditLog, getVerificationHistory, listMonitorUrls, addMonitorUrl, removeMonitorUrl, getMonitorEvents, updateMonitorCaseStatus, checkMonitorUrlNow, getMonitorAlertCounts, getNetworkMode, parseAppError } from '$lib/api';
  import type { Asset, MonitorOverview, AuditLogEntry, MonitorUrl, MonitorEvent, NetworkMode, VerificationSummary } from '$lib/types';
  import ContextualHelpLink from '$lib/components/ContextualHelpLink.svelte';
  import PageHeader from '$lib/components/ui/PageHeader.svelte';
  import Button from '$lib/components/ui/Button.svelte';
  import Chip from '$lib/components/ui/Chip.svelte';
  import Badge from '$lib/components/ui/Badge.svelte';
  import Banner from '$lib/components/ui/Banner.svelte';
  import Card from '$lib/components/ui/Card.svelte';
  import { V1_SHOW_WATCHED_LOCATIONS } from '$lib/featureFlags';
  import { monitorWatermarkLine, MONITOR_WATERMARK_NOTE } from '$lib/resultWording';
  import { restoreVerifySession } from '$lib/stores/verifySession';
  import {
    BAND_TONE,
    HISTORY_FILTERS,
    describeEntry,
    filterActions,
    filterEmptyText,
    matchChecks,
    openResultLogId,
    parseTime,
    unsentSearches,
    type HistoryContext,
    type OpenResult,
  } from '$lib/historyRows';
  import {
    CHECK_FREQUENCIES,
    DEFAULT_CHECK_FREQUENCY,
    WATCHED_LOCATIONS_INTRO,
    WATCHED_LOCATIONS_STANDARD_MODE,
    alertCountsByUrl,
    caseStatusLabel,
    eventTypeLabel,
    eventTypeSentence,
    eventTypeTone,
    frequencyLabel,
    isCredentialAlert,
    isUnreviewedAlert,
    monitorAlertCounts,
    rowAlertText,
  } from '$lib/watchedLocations';

  // ── State ──────────────────────────────────────────────────────

  let overview = $state<MonitorOverview | null>(null);
  let auditEntries = $state<AuditLogEntry[]>([]);
  /** The library, so activity rows show file names rather than IDs. */
  let libraryAssets = $state<Asset[]>([]);
  let libraryLoaded = $state(false);
  /** Stored check results, newest first, loaded as far back as the rows on screen. */
  let checkResults = $state<VerificationSummary[]>([]);
  let checkResultsDone = false;
  /** The result still open on the Check page, if there is one. */
  let openResult = $state<OpenResult | null>(null);
  let activeFilter = $state<string>('all');
  let auditOffset = $state(0);
  // True while the last page came back full, so there may be older entries.
  let auditHasMore = $state(false);
  let loading = $state(true);
  let loadingMore = $state(false);

  const PAGE_SIZE = 50;

  // ── Watchlist state ───────────────────────────────────────────

  let watchlistUrls = $state<MonitorUrl[]>([]);
  let watchlistLoading = $state(false);
  let watchlistError = $state<string | null>(null);

  // Add URL form state
  let showAddForm = $state(false);
  let newUrl = $state('');
  let newLabel = $state('');
  let newFrequency = $state(DEFAULT_CHECK_FREQUENCY);
  let addingUrl = $state(false);
  let addError = $state<string | null>(null);

  // Per-row expanded events
  let expandedUrlId = $state<string | null>(null);
  let expandedEvents = $state<MonitorEvent[]>([]);
  let eventsLoading = $state(false);

  // Network mode: scheduled checks run only in Enhanced. Read the way
  // Settings reads it.
  let networkMode = $state<NetworkMode>('enhanced');
  // Check now: the address being checked and the last error per address.
  let checkingUrlId = $state<string | null>(null);
  let checkErrors = $state<Record<string, string>>({});

  const alertsByUrl = $derived(alertCountsByUrl($monitorAlertCounts));

  async function refreshAlertCounts() {
    monitorAlertCounts.set(await getMonitorAlertCounts());
  }

  // ── Lifecycle ──────────────────────────────────────────────────

  onMount(async () => {
    void getAssets().then(list => {
      libraryAssets = list;
      libraryLoaded = true;
    });
    const session = restoreVerifySession();
    if (session?.result) {
      openResult = {
        filePath: session.filePath,
        overallTrust: session.result.overallTrust,
        band: session.result.verdict?.band ?? null,
      };
    }
    const tasks: [Promise<MonitorOverview>, Promise<AuditLogEntry[]>] = [
      getMonitorOverview(),
      getAuditLog(PAGE_SIZE),
    ];
    if (V1_SHOW_WATCHED_LOCATIONS) {
      const [ov, audit, urls, mode] = await Promise.all([...tasks, listMonitorUrls(), getNetworkMode()]);
      overview = ov;
      auditEntries = audit;
      watchlistUrls = urls;
      networkMode = mode;
      void refreshAlertCounts();
    } else {
      const [ov, audit] = await Promise.all(tasks);
      overview = ov;
      auditEntries = audit;
    }
    auditOffset = auditEntries.length;
    auditHasMore = auditEntries.length >= PAGE_SIZE;
    await loadCheckResultsFor(auditEntries);
    loading = false;
  });

  // ── Derived ────────────────────────────────────────────────────

  // The filter runs in the database (see setFilter), so every loaded entry
  // already matches it. Filtering in the page alone only ever searched the
  // newest page.
  const filteredAudit = $derived(auditEntries);

  // ── Helpers ────────────────────────────────────────────────────

  // Check rows show the result each check gave. The activity record and the
  // checks table share no ID, so results are read as far back as the oldest
  // check on screen and paired by time (see matchChecks).
  const RESULTS_PAGE = 200;
  const RESULTS_MAX = 5000;

  async function loadCheckResultsFor(entries: AuditLogEntry[]) {
    const times = entries.filter(e => e.action === 'verify').map(e => parseTime(e.createdAt)).filter(t => !Number.isNaN(t));
    if (times.length === 0) return;
    const oldest = Math.min(...times) - 5000;
    let results = checkResults;
    const reaches = () => results.length > 0 && parseTime(results[results.length - 1].createdAt) < oldest;
    while (!checkResultsDone && !reaches() && results.length < RESULTS_MAX) {
      const page = await getVerificationHistory(RESULTS_PAGE, results.length);
      const seen = new Set(results.map(r => r.verificationId));
      const fresh = page.filter(r => !seen.has(r.verificationId));
      results = [...results, ...fresh];
      // A short page is the end; so is a page with nothing new in it.
      if (page.length < RESULTS_PAGE || fresh.length === 0) checkResultsDone = true;
    }
    checkResults = results;
  }

  const historyContext = $derived.by((): HistoryContext => {
    const checks = matchChecks(auditEntries, checkResults);
    return {
      assetNames: Object.fromEntries(libraryAssets.map(a => [a.assetId, a.fileName])),
      assetNamesBySha: Object.fromEntries(
        libraryAssets.filter(a => a.sha256Hash).map(a => [(a.sha256Hash ?? '').toLowerCase(), a.fileName]),
      ),
      // "No longer in your library" is said once the whole library is in
      // hand: the list is loaded and is as long as the library count.
      assetsComplete: libraryLoaded && overview !== null && libraryAssets.length >= overview.protection.totalAssets,
      checks,
      unsent: unsentSearches(auditEntries),
      openLogId: openResultLogId(auditEntries, checks, openResult),
    };
  });

  const historyRows = $derived(
    filteredAudit.map(entry => ({ entry, row: describeEntry(entry, historyContext) })),
  );

  function formatDate(iso: string): string {
    return new Date(iso).toLocaleDateString('en-GB', {
      day: 'numeric',
      month: 'short',
      year: 'numeric',
    });
  }

  function formatDateTime(iso: string): string {
    return new Date(iso).toLocaleDateString('en-GB', {
      day: 'numeric',
      month: 'short',
      hour: '2-digit',
      minute: '2-digit',
    });
  }

  async function setFilter(key: string) {
    if (key === activeFilter) return;
    activeFilter = key;
    loadingMore = true;
    const filter = filterActions(key);
    const page = await getAuditLog(PAGE_SIZE, filter, 0);
    // Ignore a late answer if the user has picked another filter meanwhile.
    if (activeFilter !== key) return;
    await loadCheckResultsFor(page);
    if (activeFilter !== key) return;
    auditEntries = page;
    auditOffset = page.length;
    auditHasMore = page.length >= PAGE_SIZE;
    loadingMore = false;
  }

  async function loadMore() {
    loadingMore = true;
    const key = activeFilter;
    const filter = filterActions(key);
    const more = await getAuditLog(PAGE_SIZE, filter, auditOffset);
    if (activeFilter !== key) return;
    await loadCheckResultsFor(more);
    if (activeFilter !== key) return;
    // Entries logged since the last page shift the offset; skip any repeat.
    const existingIds = new Set(auditEntries.map(e => e.logId));
    const fresh = more.filter(e => !existingIds.has(e.logId));
    auditEntries = [...auditEntries, ...fresh];
    auditOffset += more.length;
    auditHasMore = more.length >= PAGE_SIZE;
    loadingMore = false;
  }

  // ── Watchlist helpers ─────────────────────────────────────────

  async function handleAddUrl() {
    const trimmed = newUrl.trim();
    if (!trimmed) {
      addError = 'Enter the address of an image.';
      return;
    }
    try {
      new URL(trimmed);
    } catch {
      addError = 'Enter the full address, starting with https:// or http://.';
      return;
    }
    addingUrl = true;
    addError = null;
    try {
      const added = await addMonitorUrl(trimmed, newLabel.trim() || undefined, newFrequency);
      watchlistUrls = [added, ...watchlistUrls];
      newUrl = '';
      newLabel = '';
      newFrequency = DEFAULT_CHECK_FREQUENCY;
      showAddForm = false;
    } catch (err) {
      addError = parseAppError(err).message;
    } finally {
      addingUrl = false;
    }
  }

  /** Check one address now. Works in either network mode: the person asked. */
  async function handleCheckNow(urlId: string) {
    checkingUrlId = urlId;
    const { [urlId]: _cleared, ...rest } = checkErrors;
    checkErrors = rest;
    try {
      const ev = await checkMonitorUrlNow(urlId);
      // A failed fetch (a web page, a file over 50 MB) is recorded as an
      // error event rather than rejected; say why straight away.
      if (ev?.eventType === 'error') {
        checkErrors = { ...checkErrors, [urlId]: ev.errorMessage ?? eventTypeSentence('error') ?? '' };
      }
    } catch (err) {
      checkErrors = { ...checkErrors, [urlId]: parseAppError(err).message };
    } finally {
      checkingUrlId = null;
    }
    // A failed check is recorded as an error event too, so refresh either way.
    watchlistUrls = await listMonitorUrls();
    await refreshAlertCounts();
    if (expandedUrlId === urlId) {
      await loadEvents(urlId, eventsLimit);
    }
  }

  // Events shown for the expanded address. The nav count covers every
  // event, so an unreviewed alert older than the newest few must still be
  // reachable: load further back until every unreviewed alert is on screen.
  const EVENTS_PAGE = 10;
  const EVENTS_MAX = 1000;
  let eventsLimit = $state(EVENTS_PAGE);

  async function loadEvents(urlId: string, limit: number) {
    const want = alertsByUrl[urlId] ?? 0;
    let evs = await getMonitorEvents(urlId, limit);
    while (
      evs.length === limit &&
      limit < EVENTS_MAX &&
      evs.filter(isUnreviewedAlert).length < want
    ) {
      limit = Math.min(limit * 5, EVENTS_MAX);
      evs = await getMonitorEvents(urlId, limit);
    }
    if (expandedUrlId !== urlId) return;
    eventsLimit = limit;
    expandedEvents = evs;
  }

  async function showEarlierChecks(urlId: string) {
    eventsLoading = true;
    try {
      await loadEvents(urlId, Math.min(eventsLimit + 50, EVENTS_MAX));
    } finally {
      eventsLoading = false;
    }
  }

  async function setCaseStatus(eventId: string, status: string) {
    try {
      await updateMonitorCaseStatus(eventId, status);
      expandedEvents = expandedEvents.map(e =>
        e.eventId === eventId ? { ...e, caseStatus: status } : e
      );
    } catch (err) {
      watchlistError = parseAppError(err).message;
    }
    await refreshAlertCounts();
  }

  async function handleRemoveUrl(urlId: string) {
    try {
      await removeMonitorUrl(urlId);
      watchlistUrls = watchlistUrls.filter(u => u.urlId !== urlId);
      if (expandedUrlId === urlId) {
        expandedUrlId = null;
        expandedEvents = [];
      }
      await refreshAlertCounts();
    } catch (err) {
      watchlistError = parseAppError(err).message;
    }
  }

  async function toggleExpanded(urlId: string) {
    if (expandedUrlId === urlId) {
      expandedUrlId = null;
      expandedEvents = [];
      return;
    }
    expandedUrlId = urlId;
    expandedEvents = [];
    eventsLoading = true;
    try {
      await loadEvents(urlId, EVENTS_PAGE);
    } finally {
      eventsLoading = false;
    }
  }

  type BadgeTone = 'neutral' | 'clear' | 'review' | 'concern' | 'info';

  // The row's lastStatus is the event type of its latest check. Green only
  // where the Content Credentials are still there (principle 1).
  function statusTone(status: string | null): BadgeTone {
    switch (eventTypeTone(status)) {
      case 'ok':    return 'clear';
      case 'warn':  return 'review';
      case 'alert': return 'concern';
      default:      return 'neutral';
    }
  }

  // Case status is a workflow state, not a finding about the file, so a
  // resolved or dismissed case is grey, not green.
  function caseStatusTone(cs: string): BadgeTone {
    switch (cs) {
      case 'investigating': return 'review';
      case 'escalated':     return 'concern';
      case 'resolved':
      case 'dismissed':     return 'neutral';
      default:              return 'info';
    }
  }

  function truncateUrl(url: string, maxLen = 60): string {
    if (url.length <= maxLen) return url;
    return url.slice(0, maxLen - 1) + '…';
  }

  // Filter chips: each covers a group of recorded actions (historyRows.ts).
  const filterTabs = HISTORY_FILTERS;
</script>

<!-- ── Loading skeleton ─────────────────────────────────────────── -->
{#if loading}
  <div class="py-32 text-center" aria-live="polite" aria-busy="true">
    <p class="text-sm muted-help">Loading activity record…</p>
  </div>

{:else}
<div>

  <!-- ── Page header (DES-039) ──────────────────────────────────
    Copy reset 2026-04-28 after pilot UX review: name the boundary first
    (what this machine knows), then say plainly that Monitor does not
    search the web, so nobody expects reverse image search here.
  -->
  <PageHeader
    title="History"
    description="What this machine knows about your content: what you have done in Jura Trace on this computer, and the image addresses you watch."
  />
  <p class="-mt-5 mb-10 text-sm muted-help max-w-prose leading-relaxed">
    It does not search the web or detect whether your content has been reused without your knowledge.
    Everything here is stored on this computer. Watched Locations connects to the addresses you add.
  </p>

  <!-- ── Earth line: header to sections ────────────────────────── -->
  <div class="earth-line" aria-hidden="true"></div>

  <!-- ── Activity Record ───────────────────────────────────────── -->
  <section
    class="py-12"
    aria-labelledby="activity-heading"
  >
    <div class="flex items-baseline gap-4 mb-6">
      <div class="flex items-center gap-2">
        <h2
          id="activity-heading"
          class="font-heading text-2xl font-normal text-text-light dark:text-quartz"
          style="letter-spacing: -0.01em;"
        >
          Everything that happened here
        </h2>
        <ContextualHelpLink href="/help/monitor" label="Learn about the monitor" />
      </div>
    </div>

    <!-- Filter tabs -->
    <div
      class="flex gap-2 mb-6 flex-wrap"
      role="group"
      aria-label="Filter activity by action type"
    >
      {#each filterTabs as tab (tab.key)}
        <Chip pressed={activeFilter === tab.key} onclick={() => { void setFilter(tab.key); }}>
          {tab.label}
        </Chip>
      {/each}
    </div>

    <!-- Entries -->
    <div>
      {#if filteredAudit.length === 0}
        <p class="text-sm muted-help py-4" data-testid="history-empty">
          {filterEmptyText(activeFilter)}
        </p>
      {:else}
        <!-- One sentence for each entry (historyRows.ts). The internal
             action name, the ID and the stored details are never shown as
             stored; what is worth looking up sits under Details. -->
        <ul aria-label="Activity log entries" class="list-none p-0 m-0">
          {#each historyRows as { entry, row } (entry.logId)}
            <li
              class="py-3 border-b border-border-light dark:border-border-dark last:border-0"
              data-testid="history-row"
            >
              <div class="flex items-baseline gap-x-3 gap-y-1 flex-wrap sm:flex-nowrap">
                <span class="text-xs muted-help flex-shrink-0 w-28 tabular-nums lining-nums">
                  <time datetime={entry.createdAt}>{formatDateTime(entry.createdAt)}</time>
                </span>
                <div class="min-w-0 flex-1 basis-64">
                  <p class="text-sm text-text-light dark:text-quartz leading-relaxed [overflow-wrap:anywhere]">
                    {#if row.check}
                      <span data-testid="history-summary">{row.lead}</span>
                      <!-- The band in words on its badge, never colour alone. -->
                      <span class="inline-flex items-baseline gap-2 flex-wrap ml-1 align-baseline" data-testid="history-result">
                        <span class="sr-only">Result:</span>
                        {#if row.check.band && row.check.bandLabel}
                          <Badge tone={BAND_TONE[row.check.band]}>{row.check.bandLabel}</Badge>
                        {/if}
                        {#if row.check.scoreText}
                          <span class="text-xs muted-help tabular-nums lining-nums">{row.check.scoreText}</span>
                        {/if}
                      </span>
                    {:else}
                      <span data-testid="history-summary">{row.summary}</span>
                    {/if}
                  </p>
                  {#if row.note}
                    <p class="text-xs muted-help mt-0.5 leading-relaxed">{row.note}</p>
                  {/if}
                  {#if row.details.length > 0}
                    <details class="mt-1">
                      <summary
                        class="inline-block text-xs text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline cursor-pointer rounded focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis"
                      >
                        Details<span class="sr-only">: {row.lead}</span>
                      </summary>
                      <dl class="mt-1.5 grid grid-cols-[auto_1fr] gap-x-3 gap-y-1 text-xs">
                        {#each row.details as detail (detail.label)}
                          <dt class="muted-help">{detail.label}</dt>
                          <dd class="m-0 text-text-light dark:text-quartz [overflow-wrap:anywhere]">{detail.value}</dd>
                        {/each}
                      </dl>
                    </details>
                  {/if}
                </div>
                {#if row.link}
                  <a
                    href={row.link.href}
                    aria-label={row.link.ariaLabel}
                    class="flex-shrink-0 text-xs text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline rounded focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis"
                    data-testid="history-link"
                  >{row.link.label}</a>
                {/if}
              </div>
            </li>
          {/each}
        </ul>

        <!-- Show more -->
        {#if auditHasMore}
          <div class="mt-6">
            <Button
              onclick={loadMore}
              disabled={loadingMore}
              aria-label="Load more activity entries"
            >
              {loadingMore ? 'Loading…' : 'Show more'}
            </Button>
          </div>
        {/if}
      {/if}
    </div>
  </section>


  <!-- ── Protection Chronicle ──────────────────────────────────── -->
  <section
    class="py-12 border-t border-border-light dark:border-border-dark"
    aria-labelledby="chronicle-heading"
  >
    <div class="flex items-baseline gap-4 mb-4">
      <h2
        id="chronicle-heading"
        class="font-heading text-2xl font-normal text-text-light dark:text-quartz"
        style="letter-spacing: -0.01em;"
      >
        <a
          href="/protect"
          class="hover:text-lapis dark:hover:text-lapis-light transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded"
        >
          Your files
        </a>
      </h2>
    </div>

    {#if overview && overview.protection.totalAssets > 0}
      {@const p = overview.protection}
      <p class="text-sm muted-help leading-relaxed max-w-2xl mb-8">
        {p.totalAssets.toLocaleString()} {p.totalAssets === 1 ? 'file' : 'files'} in your library,
        {p.c2paSigned.toLocaleString()} signed with Content Credentials,
        {p.fingerprinted.toLocaleString()} fingerprinted.
        {#if p.earliestAt}
          First added {formatDate(p.earliestAt)}.
        {/if}
      </p>

      <!-- Quiet figures -->
      <div
        class="flex gap-12 flex-wrap"
        aria-label="Protection statistics"
      >
        <div class="text-center">
          <p
            class="font-heading text-3xl font-normal text-text-light dark:text-quartz tracking-tight"
            style="letter-spacing: -0.02em;"
            aria-label="{p.totalAssets.toLocaleString()} total assets"
          >
            {p.totalAssets.toLocaleString()}
          </p>
          <p class="text-xs muted-help mt-1.5 tracking-wide lowercase">
            assets
          </p>
        </div>

        <div class="text-center">
          <p
            class="font-heading text-3xl font-normal text-text-light dark:text-quartz tracking-tight"
            style="letter-spacing: -0.02em;"
            aria-label="{p.c2paSigned.toLocaleString()} signed with Content Credentials"
          >
            {p.c2paSigned.toLocaleString()}
          </p>
          <p class="text-xs muted-help mt-1.5 tracking-wide lowercase">
            signed
          </p>
        </div>

        <div class="text-center">
          <p
            class="font-heading text-3xl font-normal text-text-light dark:text-quartz tracking-tight"
            style="letter-spacing: -0.02em;"
            aria-label="{p.fingerprinted.toLocaleString()} fingerprinted"
          >
            {p.fingerprinted.toLocaleString()}
          </p>
          <p class="text-xs muted-help mt-1.5 tracking-wide lowercase">
            fingerprinted
          </p>
        </div>
      </div>

      <!-- Content type breakdown -->
      {#if Object.keys(p.byContentType).length > 0}
        <div class="mt-8 flex flex-wrap gap-2" aria-label="Content types in your library">
          {#each Object.entries(p.byContentType) as [type, count]}
            <Badge>
              <span class="text-text-light dark:text-quartz">{count}</span>
              {type}
            </Badge>
          {/each}
        </div>
      {/if}

    {:else}
      <p class="text-sm muted-help leading-relaxed max-w-2xl">
        No files in your library yet.
        <a
          href="/protect"
          class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded"
        >
          Visit the Protect page
        </a>
        to import your first content.
      </p>
    {/if}
  </section>


  <!-- ── Trust Landscape ───────────────────────────────────────── -->
  <section
    class="py-12 border-t border-border-light dark:border-border-dark"
    aria-labelledby="trust-heading"
  >
    <div class="flex items-baseline gap-4 mb-4">
      <h2
        id="trust-heading"
        class="font-heading text-2xl font-normal text-text-light dark:text-quartz"
        style="letter-spacing: -0.01em;"
      >
        Results of your checks
      </h2>
    </div>

    {#if overview && overview.trust.total > 0}
      {@const t = overview.trust}
      <!-- Counts by the band each result showed, stored with the check
           (schema v11, W48-17 answer 2). Older checks kept no band; they are
           listed apart and never sorted by score. -->
      {@const parts = [
        { label: 'High Trust', n: t.highCount, cls: 'bg-malachite dark:bg-malachite-light' },
        { label: 'Uncertain', n: t.mediumCount, cls: 'bg-amber dark:bg-amber-light' },
        { label: 'Low Trust', n: t.lowCount, cls: 'bg-cinnabar dark:bg-cinnabar-light' },
        { label: 'Inconclusive', n: t.inconclusiveCount ?? 0, cls: 'bg-flint-dark dark:bg-flint-light' },
      ].filter((x) => x.n > 0)}
      {@const unbanded = t.unbandedCount ?? 0}

      <p class="text-sm muted-help leading-relaxed max-w-2xl mb-6" data-testid="results-summary">
        {t.total.toLocaleString()} {t.total === 1 ? 'check' : 'checks'}{#if parts.length > 0}: {parts.map((x) => `${x.n.toLocaleString()} ${x.label}`).join(', ')}{/if}.
        {#if unbanded > 0}
          {unbanded.toLocaleString()} {unbanded === 1 ? 'check was' : 'checks were'} made before Jura Trace kept the result band, so {unbanded === 1 ? 'it is' : 'they are'} not counted by band.
        {/if}
        {#if t.latestAt}
          Last checked {formatDate(t.latestAt)}.
        {/if}
      </p>

      {#if parts.length > 0}
        <div class="max-w-lg" aria-label="Results by band">
          <div
            class="flex h-2 rounded-full overflow-hidden mb-3 bg-gray-100 dark:bg-graphite-light/30"
            role="img"
            aria-label="Results: {parts.map((x) => `${x.n} ${x.label}`).join(', ')}{unbanded > 0 ? `, ${unbanded} with no band kept` : ''}"
          >
            {#each parts as part (part.label)}
              <div class={part.cls} style="width: {(part.n / t.total) * 100}%"></div>
            {/each}
          </div>

          <div class="flex flex-wrap gap-x-4 gap-y-1 text-xs muted-help" aria-hidden="true">
            {#each parts as part (part.label)}
              <span class="flex items-center gap-1.5">
                <span class="w-2 h-2 rounded-full {part.cls} flex-shrink-0"></span>
                {part.label} ({part.n})
              </span>
            {/each}
            {#if unbanded > 0}
              <span class="flex items-center gap-1.5">
                <span class="w-2 h-2 rounded-full border border-flint-dark dark:border-flint-light flex-shrink-0"></span>
                No band kept ({unbanded})
              </span>
            {/if}
          </div>
        </div>
      {/if}

    {:else}
      <p class="text-sm muted-help leading-relaxed max-w-2xl">
        No checks yet.
        <a
          href="/verify"
          class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded"
        >
          Go to the Check page
        </a>
        to examine your first file.
      </p>
    {/if}
  </section>


  <!-- ── Watched locations ─────────────────────────────────────── -->
  <!--
    Renamed from "URL Watchlist" 2026-04-28. The previous label
    carried a policing connotation and did not telegraph the
    user-effort needed (the user must already know which URLs to
    seed). "Watched locations" is neutral and human-scaled.

    On from v1.3.0 (B4, BL-MON-001): the scheduler fetches each listed
    image address on its schedule, in Enhanced mode, while the app is open,
    and records when the Content Credentials are removed or changed. Alerts
    are in the app only (row status and the Monitor nav count). It checks
    only the listed addresses; never describe it as finding copies
    elsewhere. A watermark match is shown only through monitorWatermarkLine,
    never with its mark ID.
  -->
  {#if V1_SHOW_WATCHED_LOCATIONS}
  <section
    class="py-12 border-t border-border-light dark:border-border-dark"
    aria-labelledby="watchlist-heading"
  >
    <div class="flex items-baseline gap-4 mb-2">
      <div class="flex items-center gap-1.5">
        <h2
          id="watchlist-heading"
          class="font-heading text-2xl font-normal text-text-light dark:text-quartz"
          style="letter-spacing: -0.01em;"
        >
          Watched Locations
        </h2>
        <ContextualHelpLink href="/help/monitor#watched-locations" label="Learn about watched locations" />
      </div>
    </div>

    <p class="text-sm muted-help leading-relaxed max-w-2xl mb-6" data-testid="watched-locations-intro">
      {WATCHED_LOCATIONS_INTRO}
    </p>

    <div>

      {#if networkMode === 'standard'}
        <Banner
          tone="info"
          role="note"
          aria-label="Watched Locations is off in Standard mode"
          data-testid="watched-locations-standard"
          class="mb-6 max-w-2xl"
        >
          <p class="text-text-light dark:text-quartz">
            {WATCHED_LOCATIONS_STANDARD_MODE}
          </p>
          <p class="text-xs mt-1.5">
            Check now still checks an address when you press it.
            <a
              href="/settings#network-access"
              class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded-sm"
            >Open Network access settings</a>.
          </p>
        </Banner>
      {/if}

      <!-- Add an address button / inline form -->
      {#if !showAddForm}
        <Button class="mb-6" onclick={() => { showAddForm = true; addError = null; }}>
          Add an image address
        </Button>
      {:else}
        <div
          class="mb-6 rounded-lg border border-border-light dark:border-border-dark bg-white dark:bg-graphite p-5 max-w-2xl"
          role="form"
          aria-label="Add an image address"
        >
          <div class="space-y-3">
            <div>
              <label
                for="watchlist-url"
                class="block text-xs muted-help mb-1.5"
              >
                Image address <span class="text-cinnabar-dark dark:text-cinnabar-light" aria-hidden="true">*</span>
              </label>
              <p id="watchlist-url-hint" class="text-xs muted-help mb-1.5">
                The address of the image file itself, not the web page it appears on.
              </p>
              <input
                id="watchlist-url"
                type="url"
                bind:value={newUrl}
                placeholder="https://example.com/images/my-photo.jpg"
                class="w-full rounded-md border border-flint bg-transparent px-3 py-2 text-sm text-text-light dark:text-quartz placeholder:text-flint-dark dark:text-flint-light dark:placeholder:text-flint-light focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-1 focus-visible:ring-offset-white dark:focus-visible:ring-offset-graphite"
                aria-required="true"
                aria-describedby="watchlist-url-hint"
                autocomplete="url"
              />
            </div>
            <div>
              <label
                for="watchlist-label"
                class="block text-xs muted-help mb-1.5"
              >
                Label <span class="text-flint-dark dark:text-flint-light font-normal">(optional)</span>
              </label>
              <input
                id="watchlist-label"
                type="text"
                bind:value={newLabel}
                maxlength="200"
                placeholder="For example, Museum collection photo"
                class="w-full rounded-md border border-flint bg-transparent px-3 py-2 text-sm text-text-light dark:text-quartz placeholder:text-flint-dark dark:text-flint-light dark:placeholder:text-flint-light focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-1 focus-visible:ring-offset-white dark:focus-visible:ring-offset-graphite"
                autocomplete="off"
              />
            </div>
            <div>
              <label
                for="watchlist-frequency"
                class="block text-xs muted-help mb-1.5"
              >
                How often to check
              </label>
              <select
                id="watchlist-frequency"
                bind:value={newFrequency}
                class="min-h-[44px] rounded-md border border-flint bg-transparent dark:bg-graphite px-3 py-2 text-sm text-text-light dark:text-quartz focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-1 focus-visible:ring-offset-white dark:focus-visible:ring-offset-graphite"
              >
                {#each CHECK_FREQUENCIES as f (f.value)}
                  <option value={f.value}>{f.label}</option>
                {/each}
              </select>
              <p class="text-xs muted-help mt-1.5 leading-relaxed">
                Checks run only while Jura Trace is open, and only in Enhanced mode.
              </p>
            </div>
          </div>

          {#if addError}
            <p class="mt-3 text-xs text-cinnabar-dark dark:text-cinnabar-light" role="alert">{addError}</p>
          {/if}

          <div class="mt-4 flex gap-3">
            <Button variant="primary" onclick={handleAddUrl} disabled={addingUrl}>
              {addingUrl ? 'Adding…' : 'Add address'}
            </Button>
            <Button onclick={() => { showAddForm = false; addError = null; newUrl = ''; newLabel = ''; newFrequency = DEFAULT_CHECK_FREQUENCY; }}>
              Cancel
            </Button>
          </div>
        </div>
      {/if}

      {#if watchlistError}
        <p class="mb-4 text-sm text-cinnabar-dark dark:text-cinnabar-light" role="alert">{watchlistError}</p>
      {/if}

      <!-- Watched addresses -->
      {#if watchlistUrls.length === 0}
        <Card as="div" class="text-center max-w-md">
          <h3
            class="font-heading text-lg font-normal text-text-light dark:text-quartz mb-3"
            style="letter-spacing: -0.01em;"
          >
            No addresses added yet
          </h3>
          <p class="text-sm muted-help leading-relaxed mb-2">
            Add the address of an image you have published with Content Credentials.
            Jura Trace will tell you if its Content Credentials are removed or changed.
          </p>
          <p class="text-sm text-text-light dark:text-quartz leading-relaxed mt-4">
            Use the button above to add your first address.
          </p>
        </Card>
      {:else}
        <ul class="list-none p-0 m-0 max-w-4xl" aria-label="Watched addresses">
          {#each watchlistUrls as entry (entry.urlId)}
            {@const alertText = rowAlertText(alertsByUrl[entry.urlId] ?? 0)}
            <li class="border-b border-border-light dark:border-border-dark last:border-0" data-testid="watched-row">
              <!-- Address row -->
              <div class="py-4">
                <div class="flex items-start gap-3 flex-wrap">
                  <!-- Expand/collapse button -->
                  <button
                    onclick={() => toggleExpanded(entry.urlId)}
                    class="flex-1 min-w-0 text-left group focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded"
                    aria-expanded={expandedUrlId === entry.urlId}
                    aria-controls="events-{entry.urlId}"
                  >
                    <div class="flex items-center gap-2 min-w-0">
                      <!-- Chevron -->
                      <svg
                        xmlns="http://www.w3.org/2000/svg"
                        viewBox="0 0 20 20"
                        fill="currentColor"
                        class="h-3.5 w-3.5 flex-shrink-0 text-flint-dark dark:text-flint-light transition-transform {expandedUrlId === entry.urlId ? 'rotate-90' : ''}"
                        aria-hidden="true"
                      >
                        <path
                          fill-rule="evenodd"
                          d="M7.21 14.77a.75.75 0 0 1 .02-1.06L11.168 10 7.23 6.29a.75.75 0 1 1 1.04-1.08l4.5 4.25a.75.75 0 0 1 0 1.08l-4.5 4.25a.75.75 0 0 1-1.06-.02Z"
                          clip-rule="evenodd"
                        />
                      </svg>
                      <div class="min-w-0">
                        {#if entry.label}
                          <p class="text-sm font-medium text-text-light dark:text-quartz truncate">
                            {entry.label}
                          </p>
                          <p class="text-xs muted-help mt-0.5 truncate">
                            {truncateUrl(entry.url)}
                          </p>
                        {:else}
                          <p class="text-sm text-text-light dark:text-quartz truncate">
                            {truncateUrl(entry.url)}
                          </p>
                        {/if}
                      </div>
                    </div>
                  </button>

                  <!-- Status badge + meta + Check now + remove -->
                  <div class="flex items-center gap-2 flex-wrap max-w-full">
                    <Badge tone={statusTone(entry.lastStatus)} data-testid="watched-row-status">{eventTypeLabel(entry.lastStatus)}</Badge>

                    {#if alertText}
                      <span class="text-xs font-medium text-cinnabar-dark dark:text-cinnabar-light" data-testid="watched-row-alerts">
                        {alertText}
                      </span>
                    {/if}

                    {#if entry.lastCheckedAt}
                      <span class="text-xs muted-help">
                        <time datetime={entry.lastCheckedAt}>
                          {formatDateTime(entry.lastCheckedAt)}
                        </time>
                      </span>
                    {/if}

                    <span class="text-xs muted-help">
                      {frequencyLabel(entry.checkFrequency)}
                    </span>

                    <Button
                      onclick={() => handleCheckNow(entry.urlId)}
                      disabled={checkingUrlId !== null}
                      aria-busy={checkingUrlId === entry.urlId}
                      aria-label="Check {entry.label ?? entry.url} now"
                    >
                      {checkingUrlId === entry.urlId ? 'Checking…' : 'Check now'}
                    </Button>

                    <button
                      onclick={() => handleRemoveUrl(entry.urlId)}
                      class="min-h-[44px] min-w-[44px] flex items-center justify-center rounded text-flint-dark dark:text-flint-light hover:text-cinnabar-dark dark:text-cinnabar-light dark:hover:text-cinnabar-light transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-cinnabar"
                      aria-label="Remove {entry.label ?? entry.url} from Watched Locations"
                    >
                      <svg
                        xmlns="http://www.w3.org/2000/svg"
                        viewBox="0 0 20 20"
                        fill="currentColor"
                        class="h-4 w-4"
                        aria-hidden="true"
                      >
                        <path
                          fill-rule="evenodd"
                          d="M8.75 1A2.75 2.75 0 0 0 6 3.75v.443c-.795.077-1.584.176-2.365.298a.75.75 0 1 0 .23 1.482l.149-.022.841 10.518A2.75 2.75 0 0 0 7.596 19h4.807a2.75 2.75 0 0 0 2.742-2.53l.841-10.52.149.023a.75.75 0 0 0 .23-1.482A41.03 41.03 0 0 0 14 4.193V3.75A2.75 2.75 0 0 0 11.25 1h-2.5ZM10 4c.84 0 1.673.025 2.5.075V3.75c0-.69-.56-1.25-1.25-1.25h-2.5c-.69 0-1.25.56-1.25 1.25v.325C8.327 4.025 9.16 4 10 4ZM8.58 7.72a.75.75 0 0 0-1.5.06l.3 7.5a.75.75 0 1 0 1.5-.06l-.3-7.5Zm4.34.06a.75.75 0 1 0-1.5-.06l-.3 7.5a.75.75 0 1 0 1.5.06l.3-7.5Z"
                          clip-rule="evenodd"
                        />
                      </svg>
                    </button>
                  </div>
                </div>
                {#if checkErrors[entry.urlId]}
                  <p class="mt-2 text-xs text-cinnabar-dark dark:text-cinnabar-light" role="alert">
                    {checkErrors[entry.urlId]}
                  </p>
                {/if}
              </div>

              <!-- Expanded events panel -->
              {#if expandedUrlId === entry.urlId}
                <div
                  id="events-{entry.urlId}"
                  class="pb-4 pl-5"
                  aria-label="Recent checks of {entry.label ?? entry.url}"
                >
                  {#if eventsLoading}
                    <p class="text-xs muted-help py-2">Loading checks…</p>
                  {:else if expandedEvents.length === 0}
                    <p class="text-xs muted-help py-2">
                      Not checked yet. The first check records how the image is now, so later checks have something to compare with.
                    </p>
                  {:else}
                    <ul class="list-none p-0 m-0 space-y-2" aria-label="Checks">
                      {#each expandedEvents as ev (ev.eventId)}
                        {@const sentence = eventTypeSentence(ev.eventType)}
                        {@const watermarkLine = monitorWatermarkLine(ev.watermarkLink)}
                        {@const alert = isCredentialAlert(ev.eventType)}
                        <li class="rounded-md border border-border-light dark:border-border-dark bg-gray-50 dark:bg-graphite/50 px-4 py-3" data-testid="watched-event">
                          <div class="flex items-start gap-3 flex-wrap">
                            <div class="flex-1 min-w-0">
                              <div class="flex items-center gap-2 flex-wrap">
                                <Badge tone={statusTone(ev.eventType)}>{eventTypeLabel(ev.eventType)}</Badge>
                                {#if alert}
                                  <Badge tone={caseStatusTone(ev.caseStatus)}>{caseStatusLabel(ev.caseStatus)}</Badge>
                                {/if}
                              </div>
                              {#if sentence}
                                <p class="text-xs text-text-light dark:text-quartz mt-1.5 leading-relaxed">{sentence}</p>
                              {/if}
                              {#if ev.eventType === 'error' && ev.errorMessage}
                                <p class="text-xs text-text-light dark:text-quartz mt-1 leading-relaxed" data-testid="watched-event-error">{ev.errorMessage}</p>
                              {/if}
                              {#if watermarkLine}
                                <p class="text-xs text-text-light dark:text-quartz mt-1 leading-relaxed" data-testid="watched-event-watermark">{watermarkLine}</p>
                              {/if}
                              <p class="text-xs muted-help mt-1">
                                <time datetime={ev.checkedAt}>{formatDateTime(ev.checkedAt)}</time>
                                {#if ev.httpStatus}
                                  &middot; HTTP {ev.httpStatus}
                                {/if}
                                {#if ev.responseTimeMs}
                                  &middot; {ev.responseTimeMs} ms
                                {/if}
                              </p>
                              {#if ev.caseNotes}
                                <p class="text-xs muted-help mt-1.5 italic">
                                  {ev.caseNotes}
                                </p>
                              {/if}
                            </div>

                            <!-- Review controls, for credential alerts only -->
                            {#if alert && (ev.caseStatus === 'new' || ev.caseStatus === 'investigating')}
                              <div class="flex gap-1.5 flex-shrink-0 flex-wrap">
                                {#if ev.caseStatus === 'new'}
                                  <Button onclick={() => setCaseStatus(ev.eventId, 'investigating')}>Investigate</Button>
                                {/if}
                                <Button onclick={() => setCaseStatus(ev.eventId, 'resolved')}>Resolve</Button>
                                <Button onclick={() => setCaseStatus(ev.eventId, 'dismissed')}>Dismiss</Button>
                              </div>
                            {/if}
                          </div>
                        </li>
                      {/each}
                    </ul>
                    {#if expandedEvents.length === eventsLimit && eventsLimit < EVENTS_MAX}
                      <Button class="mt-2" onclick={() => showEarlierChecks(entry.urlId)}>
                        Show earlier checks
                      </Button>
                    {/if}
                  {/if}
                </div>
              {/if}
            </li>
          {/each}
        </ul>
      {/if}

      <!-- Watermark note: once per section (B4 part 2 wording). -->
      <p class="mt-6 max-w-2xl text-xs muted-help leading-relaxed" data-testid="watched-locations-watermark-note">
        {MONITOR_WATERMARK_NOTE}
      </p>

      <!-- What a watched address cannot show. -->
      <Banner
        tone="info"
        role="note"
        aria-label="What Watched Locations does not do"
        title="What Watched Locations does not do"
        class="mt-6 max-w-2xl"
      >
        <p class="text-xs leading-relaxed">
          It does not search the web for your image. To look for copies published elsewhere,
          check the image on the Check page and use Reverse image search there. It needs
          Enhanced mode and your own Google Cloud Vision key.
        </p>
        <p class="text-xs leading-relaxed mt-1.5">
          It cannot tell whether your image has been used to train an AI model. Content
          Credentials and watermarks do not survive that kind of use.
          <a
            href="/help/methodology"
            class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded-sm"
          >
            Learn more about these limits
          </a>.
        </p>
      </Banner>
    </div>
  </section>
  {/if}

</div>
{/if}
