<script lang="ts">
  import { onMount } from 'svelte';
  import { getMonitorOverview, getAuditLog, listMonitorUrls, addMonitorUrl, removeMonitorUrl, getMonitorEvents, updateMonitorCaseStatus, checkMonitorUrlNow, getMonitorAlertCounts, getNetworkMode, parseAppError } from '$lib/api';
  import type { MonitorOverview, AuditLogEntry, MonitorUrl, MonitorEvent, NetworkMode } from '$lib/types';
  import ContextualHelpLink from '$lib/components/ContextualHelpLink.svelte';
  import { V1_SHOW_WATCHED_LOCATIONS } from '$lib/featureFlags';
  import { monitorWatermarkLine, MONITOR_WATERMARK_NOTE } from '$lib/resultWording';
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
    loading = false;
  });

  // ── Derived ────────────────────────────────────────────────────

  // The filter runs in the database (see setFilter), so every loaded entry
  // already matches it. Filtering in the page alone only ever searched the
  // newest page.
  const filteredAudit = $derived(auditEntries);

  // ── Helpers ────────────────────────────────────────────────────

  const ACTION_VERBS: Record<string, string> = {
    import: 'Imported',
    verify: 'Verified',
    sign: 'Signed',
    delete: 'Removed',
    fingerprint: 'Fingerprinted',
    false_positive: 'Reported false positive for',
  };

  function formatAction(entry: AuditLogEntry): string {
    const verb = ACTION_VERBS[entry.action] ?? entry.action;
    return `${verb} ${entry.targetId}`;
  }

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

  function trustColour(score: number): string {
    if (score >= 0.7) return 'text-malachite-dark dark:text-malachite-light';
    if (score >= 0.4) return 'text-amber-dark dark:text-amber-light';
    return 'text-cinnabar-dark dark:text-cinnabar-light';
  }

  function trustLabel(score: number): string {
    if (score >= 0.7) return 'High confidence';
    if (score >= 0.4) return 'Under review';
    return 'Concern raised';
  }

  async function setFilter(key: string) {
    if (key === activeFilter) return;
    activeFilter = key;
    loadingMore = true;
    const filter = key === 'all' ? undefined : key;
    const page = await getAuditLog(PAGE_SIZE, filter, 0);
    // Ignore a late answer if the user has picked another filter meanwhile.
    if (activeFilter !== key) return;
    auditEntries = page;
    auditOffset = page.length;
    auditHasMore = page.length >= PAGE_SIZE;
    loadingMore = false;
  }

  async function loadMore() {
    loadingMore = true;
    const key = activeFilter;
    const filter = key === 'all' ? undefined : key;
    const more = await getAuditLog(PAGE_SIZE, filter, auditOffset);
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

  // The row's lastStatus is the event type of its latest check.
  function statusBadgeClass(status: string | null): string {
    switch (eventTypeTone(status)) {
      case 'ok':    return 'bg-malachite/15 text-malachite-dark dark:bg-malachite/20 dark:text-malachite-light';
      case 'warn':  return 'bg-amber/15 text-amber-dark dark:bg-amber/20 dark:text-amber-light';
      case 'alert': return 'bg-cinnabar/15 text-cinnabar-dark dark:bg-cinnabar/20 dark:text-cinnabar-light';
      default:      return 'bg-graphite/30 text-flint-dark dark:bg-graphite-light/30 dark:text-flint-light';
    }
  }

  function caseStatusBadgeClass(cs: string): string {
    switch (cs) {
      case 'investigating': return 'bg-amber/15 text-amber-dark dark:bg-amber/20 dark:text-amber-light';
      case 'resolved':      return 'bg-malachite/15 text-malachite-dark dark:bg-malachite/20 dark:text-malachite-light';
      case 'escalated':     return 'bg-cinnabar/15 text-cinnabar-dark dark:bg-cinnabar/20 dark:text-cinnabar-light';
      case 'dismissed':     return 'bg-graphite/30 text-flint-dark dark:bg-graphite-light/30 dark:text-flint-light';
      default:              return 'bg-lapis/10 text-lapis dark:text-lapis-light';
    }
  }

  function truncateUrl(url: string, maxLen = 60): string {
    if (url.length <= maxLen) return url;
    return url.slice(0, maxLen - 1) + '…';
  }

  // Filter tab definitions
  const filterTabs = [
    { key: 'all',       label: 'All' },
    { key: 'import',    label: 'Import' },
    { key: 'verify',    label: 'Verify' },
    { key: 'sign',      label: 'Sign' },
  ];
</script>

<!-- ── Loading skeleton ─────────────────────────────────────────── -->
{#if loading}
  <div class="py-32 text-center" aria-live="polite" aria-busy="true">
    <p class="text-sm muted-help">Loading activity record…</p>
  </div>

{:else}
<div class="space-y-0">

  <!-- ── Hero ──────────────────────────────────────────────────── -->
  <!--
    Hero copy reset 2026-04-28 after pilot UX agent review.  The previous
    headline "What has happened to your work" was poetic but read as a
    promise the page does not keep — pilots arrived expecting reverse-
    image-search-style scanning of the open web.  The replacement names
    the boundary positively first ("what this machine knows") and then
    closes the gap explicitly so the user is not blindsided by the
    Watched Locations section below.

    The previous top-level AI-training-detection notice was moved into
    the Watched Locations section as a contextual sub-note, where it is
    accurate rather than globally alarming on first paint.
  -->
  <section class="text-center py-16 pb-12">
    <p class="text-xs section-label uppercase tracking-widest mb-5">
      Your local record
    </p>
    <h1
      class="text-4xl font-heading text-text-light dark:text-quartz mb-5 font-normal"
      style="letter-spacing: -0.01em; line-height: 1.3;"
    >
      What this machine knows about your content
    </h1>
    <p class="text-base muted-help max-w-xl mx-auto mb-3 leading-relaxed">
      Monitor shows what Jura Trace has done here: files protected, claims examined, and any
      image addresses you have asked it to watch. It does not search the web or detect whether
      your content has been reused without your knowledge.
    </p>
    <p class="text-sm muted-help max-w-sm mx-auto italic leading-relaxed">
      Everything stored locally. Nothing leaves this machine.
    </p>
  </section>

  <!-- ── Earth line ────────────────────────────────────────────── -->
  <div class="earth-line" aria-hidden="true"></div>

  <!-- ── Activity Record ───────────────────────────────────────── -->
  <section
    class="py-12 border-t border-border-light dark:border-[rgba(122,119,112,0.15)]"
    aria-labelledby="activity-heading"
  >
    <div class="flex items-baseline gap-4 mb-6">
      <span
        class="text-xs section-label uppercase tracking-widest flex-shrink-0 w-20"
        aria-hidden="true"
      >
        Record
      </span>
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
      class="pl-24 flex gap-2 mb-6 flex-wrap"
      role="group"
      aria-label="Filter activity by action type"
    >
      {#each filterTabs as tab}
        <button
          onclick={() => { void setFilter(tab.key); }}
          class="min-h-[44px] px-4 py-2 text-xs rounded-full transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-obsidian
                 {activeFilter === tab.key
                   ? 'bg-lapis text-white dark:bg-lapis-light dark:text-obsidian'
                   : 'text-flint-dark dark:text-flint-light hover:text-text-light dark:hover:text-quartz bg-transparent hover:bg-gray-100 dark:hover:bg-graphite-light/40'}"
          aria-pressed={activeFilter === tab.key}
        >
          {tab.label}
        </button>
      {/each}
    </div>

    <!-- Entries -->
    <div class="pl-24">
      {#if filteredAudit.length === 0}
        <p class="text-sm muted-help py-4">
          {activeFilter === 'all' ? 'No activity recorded yet.' : `No ${activeFilter} activity recorded.`}
        </p>
      {:else}
        <ul aria-label="Activity log entries" class="list-none p-0 m-0">
          {#each filteredAudit as entry (entry.logId)}
            <li class="py-3 border-b border-border-light dark:border-[rgba(122,119,112,0.12)] last:border-0">
              <div class="flex items-baseline gap-3">
                <span class="text-xs muted-help flex-shrink-0 w-28">
                  <time datetime={entry.createdAt}>{formatDateTime(entry.createdAt)}</time>
                </span>
                <span class="text-sm text-text-light dark:text-quartz leading-relaxed">
                  {formatAction(entry)}
                </span>
              </div>
              {#if entry.details}
                <p class="text-xs muted-help mt-1 ml-31 pl-[calc(theme(spacing.28)+theme(spacing.3))] leading-relaxed">
                  {entry.details}
                </p>
              {/if}
            </li>
          {/each}
        </ul>

        <!-- Show more -->
        {#if auditHasMore}
          <div class="mt-6">
            <button
              onclick={loadMore}
              disabled={loadingMore}
              class="min-h-[44px] px-5 py-2.5 text-sm text-flint-dark dark:text-flint-light hover:text-text-light dark:hover:text-quartz transition-colors rounded-full border border-border-light dark:border-[rgba(122,119,112,0.3)] hover:border-flint/40 dark:hover:border-flint-light/40 disabled:opacity-50 disabled:cursor-not-allowed focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-obsidian"
              aria-label="Load more activity entries"
            >
              {loadingMore ? 'Loading…' : 'Show more'}
            </button>
          </div>
        {/if}
      {/if}
    </div>
  </section>

  <!-- ── Earth line ────────────────────────────────────────────── -->
  <div class="earth-line" aria-hidden="true"></div>

  <!-- ── Protection Chronicle ──────────────────────────────────── -->
  <section
    class="py-12 border-t border-border-light dark:border-[rgba(122,119,112,0.15)]"
    aria-labelledby="chronicle-heading"
  >
    <div class="flex items-baseline gap-4 mb-4">
      <span
        class="text-xs section-label uppercase tracking-widest flex-shrink-0 w-20"
        aria-hidden="true"
      >
        Archive
      </span>
      <h2
        id="chronicle-heading"
        class="font-heading text-2xl font-normal text-text-light dark:text-quartz"
        style="letter-spacing: -0.01em;"
      >
        <a
          href="/protect"
          class="hover:text-lapis dark:hover:text-lapis dark:text-lapis-light transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded"
        >
          Your protected collection
        </a>
      </h2>
    </div>

    {#if overview && overview.protection.totalAssets > 0}
      {@const p = overview.protection}
      <p class="text-sm muted-help leading-relaxed pl-24 max-w-2xl mb-8">
        {p.totalAssets.toLocaleString()} {p.totalAssets === 1 ? 'file' : 'files'} in your archive,
        {p.c2paSigned.toLocaleString()} with C2PA provenance,
        {p.fingerprinted.toLocaleString()} fingerprinted.
        {#if p.earliestAt}
          First protected {formatDate(p.earliestAt)}.
        {/if}
      </p>

      <!-- Quiet figures -->
      <div
        class="pl-24 flex gap-12 flex-wrap"
        aria-label="Protection statistics"
      >
        <div class="text-center">
          <p
            class="font-heading text-3xl font-normal text-lapis dark:text-lapis-light dark:text-[#8AABBF] tracking-tight"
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
            class="font-heading text-3xl font-normal text-lapis dark:text-lapis-light dark:text-[#8AABBF] tracking-tight"
            style="letter-spacing: -0.02em;"
            aria-label="{p.c2paSigned.toLocaleString()} with C2PA provenance"
          >
            {p.c2paSigned.toLocaleString()}
          </p>
          <p class="text-xs muted-help mt-1.5 tracking-wide lowercase">
            C2PA signed
          </p>
        </div>

        <div class="text-center">
          <p
            class="font-heading text-3xl font-normal text-lapis dark:text-lapis-light dark:text-[#8AABBF] tracking-tight"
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
        <div class="pl-24 mt-8 flex flex-wrap gap-2" aria-label="Content types in collection">
          {#each Object.entries(p.byContentType) as [type, count]}
            <span class="inline-flex items-center gap-1.5 text-xs px-3 py-1 rounded-full bg-gray-100 dark:bg-graphite-light text-flint-dark dark:text-flint-light">
              <span class="font-medium text-text-light dark:text-quartz">{count}</span>
              {type}
            </span>
          {/each}
        </div>
      {/if}

    {:else}
      <p class="text-sm muted-help leading-relaxed pl-24 max-w-2xl">
        No files protected yet.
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

  <!-- ── Earth line ────────────────────────────────────────────── -->
  <div class="earth-line" aria-hidden="true"></div>

  <!-- ── Trust Landscape ───────────────────────────────────────── -->
  <section
    class="py-12 border-t border-border-light dark:border-[rgba(122,119,112,0.15)]"
    aria-labelledby="trust-heading"
  >
    <div class="flex items-baseline gap-4 mb-4">
      <span
        class="text-xs section-label uppercase tracking-widest flex-shrink-0 w-20"
        aria-hidden="true"
      >
        Trust
      </span>
      <h2
        id="trust-heading"
        class="font-heading text-2xl font-normal text-text-light dark:text-quartz"
        style="letter-spacing: -0.01em;"
      >
        How verified content is holding up
      </h2>
    </div>

    {#if overview && overview.trust.total > 0}
      {@const t = overview.trust}

      <p class="text-sm muted-help leading-relaxed pl-24 max-w-2xl mb-6">
        Of {t.total.toLocaleString()} {t.total === 1 ? 'verification' : 'verifications'},
        {t.highCount.toLocaleString()} returned high confidence,
        {t.mediumCount.toLocaleString()} {t.mediumCount === 1 ? 'was' : 'were'} reviewed,
        and {t.lowCount.toLocaleString()} raised {t.lowCount === 1 ? 'a concern' : 'concerns'}.
        {#if t.latestAt}
          Last checked {formatDate(t.latestAt)}.
        {/if}
      </p>

      <!-- Trust distribution bar -->
      <div class="pl-24 max-w-lg" aria-label="Trust distribution">
        <div
          class="flex h-2 rounded-full overflow-hidden mb-3 bg-gray-100 dark:bg-graphite-light/30"
          role="img"
          aria-label="Trust distribution: {t.highCount} high, {t.mediumCount} medium, {t.lowCount} low"
        >
          {#if t.highCount > 0}
            <div
              class="bg-malachite dark:bg-malachite-light"
              style="width: {(t.highCount / t.total) * 100}%"
            ></div>
          {/if}
          {#if t.mediumCount > 0}
            <div
              class="bg-amber dark:bg-amber-light"
              style="width: {(t.mediumCount / t.total) * 100}%"
            ></div>
          {/if}
          {#if t.lowCount > 0}
            <div
              class="bg-cinnabar dark:bg-cinnabar-light"
              style="width: {(t.lowCount / t.total) * 100}%"
            ></div>
          {/if}
        </div>

        <!-- Bar legend -->
        <div class="flex gap-4 text-xs muted-help" aria-hidden="true">
          <span class="flex items-center gap-1.5">
            <span class="w-2 h-2 rounded-full bg-malachite dark:bg-malachite-light flex-shrink-0"></span>
            High ({t.highCount})
          </span>
          <span class="flex items-center gap-1.5">
            <span class="w-2 h-2 rounded-full bg-amber dark:bg-amber-light flex-shrink-0"></span>
            Review ({t.mediumCount})
          </span>
          <span class="flex items-center gap-1.5">
            <span class="w-2 h-2 rounded-full bg-cinnabar dark:bg-cinnabar-light flex-shrink-0"></span>
            Concern ({t.lowCount})
          </span>
        </div>
      </div>

      <!-- Average trust -->
      <div class="pl-24 mt-8">
        <p
          class="font-heading text-4xl font-normal tracking-tight {trustColour(t.averageTrust)}"
          style="letter-spacing: -0.02em;"
          aria-label="Average trust score: {Math.round(t.averageTrust * 100)} per cent"
        >
          {Math.round(t.averageTrust * 100)}%
        </p>
        <p class="text-xs muted-help mt-1.5 tracking-wide lowercase">
          average trust score
        </p>
      </div>

    {:else}
      <p class="text-sm muted-help leading-relaxed pl-24 max-w-2xl">
        No verifications yet.
        <a
          href="/verify"
          class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded"
        >
          Visit the Verify page
        </a>
        to examine your first file.
      </p>
    {/if}
  </section>

  <!-- ── Earth line ────────────────────────────────────────────── -->
  <div class="earth-line" aria-hidden="true"></div>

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
    class="py-12 border-t border-border-light dark:border-[rgba(122,119,112,0.15)]"
    aria-labelledby="watchlist-heading"
  >
    <div class="flex items-baseline gap-4 mb-2">
      <span
        class="text-xs section-label uppercase tracking-widest flex-shrink-0 w-20"
        aria-hidden="true"
      >
        Watch
      </span>
      <div class="flex items-center gap-1.5">
        <h2
          id="watchlist-heading"
          class="font-heading text-2xl font-normal text-text-light dark:text-quartz"
          style="letter-spacing: -0.01em;"
        >
          Watched locations
        </h2>
        <ContextualHelpLink href="/help/monitor#url-watchlist" label="Learn about watched locations" />
      </div>
    </div>

    <p class="text-sm muted-help leading-relaxed pl-24 max-w-2xl mb-6" data-testid="watched-locations-intro">
      {WATCHED_LOCATIONS_INTRO}
    </p>

    <div class="pl-24">

      {#if networkMode === 'standard'}
        <div
          role="note"
          aria-label="Watched Locations is off in Standard mode"
          data-testid="watched-locations-standard"
          class="rounded-lg border border-amber/30 bg-amber/5 px-4 py-3 mb-6 max-w-2xl"
        >
          <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
            {WATCHED_LOCATIONS_STANDARD_MODE}
          </p>
          <p class="text-xs muted-help leading-relaxed mt-1.5">
            Check now still checks an address when you press it.
            <a
              href="/settings#network-access"
              class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded-sm"
            >Open Network Access settings</a>.
          </p>
        </div>
      {/if}

      <!-- Add an address button / inline form -->
      {#if !showAddForm}
        <button
          onclick={() => { showAddForm = true; addError = null; }}
          class="min-h-[44px] px-5 py-2.5 text-sm rounded-full border border-lapis/40 text-lapis dark:text-lapis-light dark:border-lapis-light/40 hover:bg-lapis/10 dark:hover:bg-lapis-light/10 transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-obsidian mb-6"
        >
          Add an image address
        </button>
      {:else}
        <div
          class="mb-6 rounded-lg border border-border-light dark:border-[rgba(122,119,112,0.2)] bg-white dark:bg-graphite p-5 max-w-2xl"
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
                class="w-full rounded-md border border-border-light dark:border-[rgba(122,119,112,0.3)] bg-transparent px-3 py-2 text-sm text-text-light dark:text-quartz placeholder:text-flint-dark dark:text-flint-light dark:placeholder:text-flint-light/50 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-1 focus-visible:ring-offset-white dark:focus-visible:ring-offset-graphite"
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
                class="w-full rounded-md border border-border-light dark:border-[rgba(122,119,112,0.3)] bg-transparent px-3 py-2 text-sm text-text-light dark:text-quartz placeholder:text-flint-dark dark:text-flint-light dark:placeholder:text-flint-light/50 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-1 focus-visible:ring-offset-white dark:focus-visible:ring-offset-graphite"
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
                class="min-h-[44px] rounded-md border border-border-light dark:border-[rgba(122,119,112,0.3)] bg-transparent dark:bg-graphite px-3 py-2 text-sm text-text-light dark:text-quartz focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-1 focus-visible:ring-offset-white dark:focus-visible:ring-offset-graphite"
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
            <button
              onclick={handleAddUrl}
              disabled={addingUrl}
              class="min-h-[44px] px-5 py-2 text-sm rounded-full bg-lapis text-white dark:bg-lapis-light dark:text-obsidian hover:opacity-90 disabled:opacity-50 disabled:cursor-not-allowed transition-opacity focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-graphite"
            >
              {addingUrl ? 'Adding…' : 'Add address'}
            </button>
            <button
              onclick={() => { showAddForm = false; addError = null; newUrl = ''; newLabel = ''; newFrequency = DEFAULT_CHECK_FREQUENCY; }}
              class="min-h-[44px] px-5 py-2 text-sm rounded-full text-flint-dark dark:text-flint-light hover:text-text-light dark:hover:text-quartz border border-border-light dark:border-[rgba(122,119,112,0.3)] hover:border-flint/40 dark:hover:border-flint-light/40 transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-graphite"
            >
              Cancel
            </button>
          </div>
        </div>
      {/if}

      {#if watchlistError}
        <p class="mb-4 text-sm text-cinnabar-dark dark:text-cinnabar-light" role="alert">{watchlistError}</p>
      {/if}

      <!-- Watched addresses -->
      {#if watchlistUrls.length === 0}
        <div
          class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-10 text-center max-w-md"
        >
          <h3
            class="font-heading text-lg font-normal text-text-light dark:text-quartz mb-3"
            style="letter-spacing: -0.01em;"
          >
            No addresses added yet
          </h3>
          <div class="earth-line mb-5" aria-hidden="true"></div>
          <p class="text-sm muted-help leading-relaxed mb-2">
            Add the address of an image you have published with Content Credentials.
            Jura Trace will tell you if they are removed or changed at that address.
          </p>
          <p class="text-sm text-text-light dark:text-quartz leading-relaxed mt-4">
            Use the button above to add your first address.
          </p>
        </div>
      {:else}
        <ul class="list-none p-0 m-0 max-w-4xl" aria-label="Watched addresses">
          {#each watchlistUrls as entry (entry.urlId)}
            {@const alertText = rowAlertText(alertsByUrl[entry.urlId] ?? 0)}
            <li class="border-b border-border-light dark:border-[rgba(122,119,112,0.12)] last:border-0" data-testid="watched-row">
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
                    <span
                      class="inline-flex items-center px-2.5 py-0.5 rounded-full text-xs font-medium {statusBadgeClass(entry.lastStatus)}"
                      data-testid="watched-row-status"
                    >
                      {eventTypeLabel(entry.lastStatus)}
                    </span>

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

                    <button
                      onclick={() => handleCheckNow(entry.urlId)}
                      disabled={checkingUrlId !== null}
                      aria-busy={checkingUrlId === entry.urlId}
                      aria-label="Check {entry.label ?? entry.url} now"
                      class="min-h-[44px] px-3 py-1 text-xs rounded-full border border-lapis/40 text-lapis dark:text-lapis-light dark:border-lapis-light/40 hover:bg-lapis/10 dark:hover:bg-lapis-light/10 disabled:opacity-50 disabled:cursor-not-allowed transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis"
                    >
                      {checkingUrlId === entry.urlId ? 'Checking…' : 'Check now'}
                    </button>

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
                        <li class="rounded-md border border-border-light dark:border-[rgba(122,119,112,0.15)] bg-gray-50 dark:bg-graphite/50 px-4 py-3" data-testid="watched-event">
                          <div class="flex items-start gap-3 flex-wrap">
                            <div class="flex-1 min-w-0">
                              <div class="flex items-center gap-2 flex-wrap">
                                <span
                                  class="inline-flex items-center px-2 py-0.5 rounded-full text-xs font-medium {statusBadgeClass(ev.eventType)}"
                                >
                                  {eventTypeLabel(ev.eventType)}
                                </span>
                                {#if alert}
                                  <span
                                    class="inline-flex items-center px-2 py-0.5 rounded-full text-xs {caseStatusBadgeClass(ev.caseStatus)}"
                                  >
                                    {caseStatusLabel(ev.caseStatus)}
                                  </span>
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
                                  <button
                                    onclick={() => setCaseStatus(ev.eventId, 'investigating')}
                                    class="min-h-[44px] px-3 py-1 text-xs rounded-full border border-amber/40 text-amber-dark dark:text-amber-light hover:bg-amber/10 transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-amber"
                                  >
                                    Investigate
                                  </button>
                                {/if}
                                <button
                                  onclick={() => setCaseStatus(ev.eventId, 'resolved')}
                                  class="min-h-[44px] px-3 py-1 text-xs rounded-full border border-malachite/40 text-malachite-dark dark:text-malachite-light hover:bg-malachite/10 transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-malachite"
                                >
                                  Resolve
                                </button>
                                <button
                                  onclick={() => setCaseStatus(ev.eventId, 'dismissed')}
                                  class="min-h-[44px] px-3 py-1 text-xs rounded-full border border-border-light dark:border-[rgba(122,119,112,0.3)] text-flint-dark dark:text-flint-light hover:bg-gray-100 dark:hover:bg-graphite-light/40 transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis"
                                >
                                  Dismiss
                                </button>
                              </div>
                            {/if}
                          </div>
                        </li>
                      {/each}
                    </ul>
                    {#if expandedEvents.length === eventsLimit && eventsLimit < EVENTS_MAX}
                      <button
                        onclick={() => showEarlierChecks(entry.urlId)}
                        class="mt-2 min-h-[44px] px-3 py-1 text-xs rounded-full border border-border-light dark:border-[rgba(122,119,112,0.3)] text-flint-dark dark:text-flint-light hover:bg-gray-100 dark:hover:bg-graphite-light/40 transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis"
                      >
                        Show earlier checks
                      </button>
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
      <div
        role="note"
        aria-label="What Watched Locations does not do"
        class="mt-6 max-w-2xl rounded-lg border border-lapis/20 bg-lapis/5 px-4 py-3"
      >
        <p class="text-sm font-medium text-lapis dark:text-lapis-light mb-1">
          What Watched Locations does not do
        </p>
        <p class="text-xs muted-help leading-relaxed">
          It does not search the web for your image. To look for copies published elsewhere,
          check the image on the Verify page and use Reverse image search there. It needs
          Enhanced mode and your own Google Cloud Vision key.
        </p>
        <p class="text-xs muted-help leading-relaxed mt-1.5">
          It cannot tell whether your image has been used to train an AI model. Content
          Credentials and watermarks do not survive that kind of use.
          <a
            href="/help/methodology"
            class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded-sm"
          >
            Learn more about these limits
          </a>.
        </p>
      </div>
    </div>
  </section>
  {/if}

</div>
{/if}
