<script lang="ts">
  // The start page (DES-033, W48-17): a working page, not a landing page.
  // The main action is to check a file; below it, recent checks and any
  // Watched Locations alerts. The product explanation lives in Help.
  import { onDestroy, onMount } from 'svelte';
  import { getStats, getVerificationHistory } from '$lib/api';
  import { ENGINE_NOT_ASKED, ENGINE_STATUS_TEXT, engineState, watchEngine, type EngineView } from '$lib/engineStatus';
  import type { AppStats, VerificationSummary } from '$lib/types';
  import { VERDICT_BAND_LABEL } from '$lib/types';
  import Badge from '$lib/components/ui/Badge.svelte';
  import { V1_SHOW_WATCHED_LOCATIONS } from '$lib/featureFlags';
  import { monitorAlertCounts, totalAlertCount, navBadgeLabel } from '$lib/watchedLocations';
  import PageHeader from '$lib/components/ui/PageHeader.svelte';
  import Button from '$lib/components/ui/Button.svelte';
  import Card from '$lib/components/ui/Card.svelte';
  import LocalProcessingLine from '$lib/components/LocalProcessingLine.svelte';
  import { NEW_USER_CARDS } from '$lib/localProcessing';
  import { scoreOutOf, scorePercent } from '$lib/evidenceRows';
  import { BAND_TONE } from '$lib/historyRows';
  import {
    NEWSLETTER_HEADING,
    NEWSLETTER_BODY,
    NEWSLETTER_BUTTON_LABEL,
    NEWSLETTER_DISMISS_LABEL,
    isNewsletterCardDismissed,
    dismissNewsletterCard,
    openNewsletterSignup,
  } from '$lib/newsletter';

  let stats: AppStats = $state({
    totalAssets: 0,
    totalFingerprints: 0,
    totalVerifications: 0,
    c2paSignedCount: 0,
  });

  // Starting, running or not running. Red waits for a failed health reply.
  let engineView = $state<EngineView>(ENGINE_NOT_ASKED);
  const engineStatus = $derived(engineState(engineView));
  let stopEngineWatch: (() => void) | null = null;
  let recentChecks = $state<VerificationSummary[]>([]);

  // One-time newsletter card (W38-3). Starts hidden and is only shown once
  // onMount has read the dismissal flag, so a dismissed card never flashes.
  let showNewsletterCard = $state(false);
  let loaded = $state(false);

  // W48-17 P11: no checks of their own yet (practice checks do not count,
  // BL-UX-006; get_stats leaves them out), so show the three cards.
  const isNewUser = $derived(loaded && stats.totalVerifications === 0);

  function closeNewsletterCard() {
    showNewsletterCard = false;
    dismissNewsletterCard(typeof localStorage !== 'undefined' ? localStorage : null);
  }

  function signUpForNewsletter() {
    closeNewsletterCard();
    void openNewsletterSignup();
  }


  // Watched Locations alerts: the layout refreshes this store on every
  // navigation and once a minute, so the start page reads the same count
  // as the Monitor nav item.
  const alertTotal = $derived(V1_SHOW_WATCHED_LOCATIONS ? totalAlertCount($monitorAlertCounts) : 0);

  function plural(n: number, one: string, many: string): string {
    return `${n.toLocaleString()} ${n === 1 ? one : many}`;
  }

  // DES-032: the counters are one sentence, shown only once there is
  // activity. Parts with a zero count are left out.
  const activitySentence = $derived.by(() => {
    const parts: string[] = [];
    if (stats.totalVerifications > 0) parts.push(plural(stats.totalVerifications, 'check', 'checks'));
    if (stats.c2paSignedCount > 0) parts.push(plural(stats.c2paSignedCount, 'signed file', 'signed files'));
    if (stats.totalAssets > 0) parts.push(plural(stats.totalAssets, 'file in your library', 'files in your library'));
    return parts.length > 0 ? `${parts.join(', ')}.` : null;
  });

  // Each row shows the band its result showed, read from history (schema
  // v11, W48-17 answers 12 and 13). Checks from before v11 kept no band:
  // they show the neutral score only, never a band worked out from it
  // (same rule as batch rows, VER-021). A PDF has no score. The badge tone
  // for each band is BAND_TONE in historyRows.ts, shared with History.
  /** Home shows the last five checks; the rest are in History. */
  const RECENT_CHECKS = 5;

  // No score for a PDF, video or audio check: its band comes from Content
  // Credentials alone.
  function isDocument(check: VerificationSummary): boolean {
    const ct = check.contentType.toLowerCase();
    return (
      ct === 'document' || ct === 'application/pdf' ||
      ct === 'video' || ct.startsWith('video/') ||
      ct === 'audio' || ct.startsWith('audio/')
    );
  }

  // History stores the kind of content (`image`, `document`, `video`,
  // `audio`), not a MIME type; older test data used MIME types, so both
  // are read.
  function describeCheck(check: VerificationSummary): string {
    const ct = check.contentType.toLowerCase();
    const kind =
      ct === 'document' || ct === 'application/pdf' ? 'PDF document'
      : ct === 'image' || ct.startsWith('image/') ? 'Image'
      : ct === 'video' || ct.startsWith('video/') ? 'Video'
      : ct === 'audio' || ct.startsWith('audio/') ? 'Audio'
      : 'File';
    return check.sourceType === 'url' ? `${kind} from a web address` : kind;
  }


  function formatWhen(iso: string): string {
    const d = new Date(iso);
    if (Number.isNaN(d.getTime())) return iso;
    return d.toLocaleString(undefined, { dateStyle: 'medium', timeStyle: 'short' });
  }

  onMount(async () => {
    showNewsletterCard = !isNewsletterCardDismissed(
      typeof localStorage !== 'undefined' ? localStorage : null,
    );
    // The engine status does not wait for the statistics and history calls.
    stopEngineWatch = watchEngine((view) => {
      engineView = view;
    });
    [stats, recentChecks] = await Promise.all([getStats(), getVerificationHistory(RECENT_CHECKS)]);
    loaded = true;
  });

  onDestroy(() => stopEngineWatch?.());
</script>

<PageHeader
  title="Home"
  description="Check a photo or other file. Jura Trace reads its Content Credentials and looks for signs of editing and AI generation, on this computer."
>
  {#snippet meta()}
    <span class="inline-flex items-center gap-2 text-xs font-medium {engineStatus === 'running' ? 'text-malachite-dark dark:text-malachite-light' : engineStatus === 'starting' ? 'text-flint-dark dark:text-flint-light' : 'text-cinnabar-dark dark:text-cinnabar-light'}" aria-live="polite" aria-atomic="true" data-testid="engine-status" data-state={engineStatus}>
      <span
        class="w-2 h-2 rounded-full {engineStatus === 'running' ? 'bg-malachite-dark dark:bg-malachite-light' : engineStatus === 'starting' ? 'bg-flint-dark dark:bg-flint-light' : 'bg-cinnabar-dark dark:bg-cinnabar-light'}"
        aria-hidden="true"
      ></span>
      {ENGINE_STATUS_TEXT[engineStatus]}
    </span>
  {/snippet}
</PageHeader>

<div class="space-y-10">
  {#if isNewUser}
    <!-- W48-17 P11 (item 5): three cards until the first check of your own. -->
    <section aria-label="Get started" class="space-y-3">
      <ul class="grid grid-cols-1 md:grid-cols-3 gap-4" data-testid="home-new-user-cards">
        {#each NEW_USER_CARDS as card (card.id)}
          <li>
            <Card class="h-full flex flex-col" data-testid="home-card-{card.id}">
              <h2 class="font-heading text-lg text-text-light dark:text-quartz">{card.title}</h2>
              <p class="mt-1 mb-4 text-sm text-flint-dark dark:text-flint-light leading-relaxed flex-1">{card.line}</p>
              <div>
                <Button variant={card.primary ? 'primary' : 'secondary'} href={card.href}>{card.button}</Button>
              </div>
            </Card>
          </li>
        {/each}
      </ul>
      <LocalProcessingLine />
    </section>
  {:else}
  <!-- The main action (DES-034): one primary button, one text link. -->
  <section aria-label="Check a file" class="space-y-3">
    <div class="flex flex-col sm:flex-row sm:items-center gap-4">
      <Button variant="primary" href="/verify" class="px-6">Check a file</Button>
      <a
        href="/protect"
        class="text-sm text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded"
      >
        Or sign your own work with Content Credentials
      </a>
    </div>
    <LocalProcessingLine />
  </section>
  {/if}

  {#if activitySentence}
    <p class="text-sm text-flint-dark dark:text-flint-light tabular-nums lining-nums" data-testid="activity-summary">
      {activitySentence}
    </p>
  {/if}

  <!-- Watched Locations alerts -->
  {#if alertTotal > 0}
    <Card as="section" aria-labelledby="alerts-heading" data-testid="home-alerts">
      <h2 id="alerts-heading" class="text-sm font-medium text-text-light dark:text-quartz">Watched Locations</h2>
      <p class="mt-1 text-sm text-flint-dark dark:text-flint-light tabular-nums lining-nums">
        {navBadgeLabel(alertTotal)}.
        <a
          href="/monitor"
          class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded"
        >Review in History</a>
      </p>
    </Card>
  {/if}

  <!-- Last five checks -->
  {#if recentChecks.length > 0}
    <section aria-labelledby="recent-heading" data-testid="recent-checks">
      <div class="flex items-baseline justify-between gap-4 mb-3">
        <h2 id="recent-heading" class="font-heading text-xl text-text-light dark:text-quartz">Recent checks</h2>
        <a
          href="/monitor?kind=check"
          class="text-sm text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded"
          data-testid="see-all-history"
        >See all history</a>
      </div>
      <Card padded={false}>
        <ul class="divide-y divide-border-light dark:divide-border-dark">
          {#each recentChecks.slice(0, RECENT_CHECKS) as check (check.verificationId)}
            <li class="flex items-center justify-between gap-4 px-5 py-3">
              <div class="min-w-0">
                <p class="text-sm text-text-light dark:text-quartz truncate" title={check.fileName ?? undefined}>{check.fileName ?? describeCheck(check)}</p>
                <p class="text-xs text-flint-dark dark:text-flint-light tabular-nums lining-nums">
                  {#if check.fileName}{describeCheck(check)}{' · '}{/if}<time datetime={check.createdAt}>{formatWhen(check.createdAt)}</time>
                </p>
              </div>
              <span class="flex-shrink-0 flex items-center gap-2 text-xs text-flint-dark dark:text-flint-light tabular-nums lining-nums">
                {#if check.verdictBand}
                  <Badge tone={BAND_TONE[check.verdictBand]} data-testid="recent-band">{VERDICT_BAND_LABEL[check.verdictBand]}</Badge>
                {/if}
                {#if !isDocument(check)}<span>{scoreOutOf(scorePercent(check.overallTrust))}</span>{/if}
              </span>
            </li>
          {/each}
        </ul>
      </Card>
    </section>
  {/if}

  <!-- Newsletter opt-in (W38-3). Shown until either button is pressed, then
       never again. Opens juralabs.org in the default browser; the app never
       handles an email address. The permanent link lives in Settings.
       BL-UX-006 step 5: it waits until the user has checked a file of their
       own (practice checks are not counted). -->
  {#if showNewsletterCard && stats.totalVerifications > 0}
    <Card aria-labelledby="newsletter-card-heading" class="max-w-md">
      <h2
        id="newsletter-card-heading"
        class="text-sm font-medium text-text-light dark:text-quartz mb-2"
      >
        {NEWSLETTER_HEADING}
      </h2>
      <p class="text-sm text-flint-dark dark:text-flint-light leading-relaxed mb-5">
        {NEWSLETTER_BODY}
      </p>
      <div class="flex flex-col sm:flex-row gap-3">
        <Button variant="secondary" onclick={signUpForNewsletter}>
          {NEWSLETTER_BUTTON_LABEL}
          <span class="sr-only">(opens in your browser)</span>
        </Button>
        <Button variant="quiet" onclick={closeNewsletterCard} aria-label="No thanks, hide this newsletter note">
          {NEWSLETTER_DISMISS_LABEL}
        </Button>
      </div>
    </Card>
  {/if}

  <!-- DES-035: one linked line each, no landing-page chapters. Signing is
       linked once, beside "Check a file" above. -->
  <section aria-labelledby="more-heading">
    <h2 id="more-heading" class="text-sm font-medium text-text-light dark:text-quartz mb-2">What else you can do</h2>
    <ul class="space-y-1.5 text-sm">
      <li>
        <a href="/monitor" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">See what you have signed and checked</a>
      </li>
      <li>
        <a href="/help" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">Read how Jura Trace checks a file</a>
      </li>
    </ul>
  </section>
</div>
