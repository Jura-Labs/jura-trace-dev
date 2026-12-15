<script lang="ts">
  import '../app.css';
  import { onMount, onDestroy } from 'svelte';
  import { goto, afterNavigate } from '$app/navigation';
  import FirstRun from '$lib/components/FirstRun.svelte';
  import { FIRST_SAMPLE } from '$lib/samples';
  import SetupWizard from '$lib/components/SetupWizard.svelte';
  import LogoMark from '$lib/components/LogoMark.svelte';
  import FeedbackPanel from '$lib/components/FeedbackPanel.svelte';
  import WhatsNewDialog from '$lib/components/WhatsNewDialog.svelte';
  import Button from '$lib/components/ui/Button.svelte';
  import { getSkipWizard, getVersion, getMonitorAlertCounts } from '$lib/api';
  import { V1_SHOW_WATCHED_LOCATIONS } from '$lib/featureFlags';
  import { monitorAlertCounts, totalAlertCount, navBadgeText, navBadgeLabel } from '$lib/watchedLocations';
  import { engineReminderVisible, hideEngineReminder, dismissEngineReminderForGood } from '$lib/engineReminder';
  import { DONATE_URL, DONATE_FOOTER_LABEL } from '$lib/donate';
  import { NAV_ITEMS, isNavActive } from '$lib/nav';
  import { shouldShowWhatsNew, markWhatsNewSeen, openUserGroupPage } from '$lib/userGroup';
  import { OPEN_FILES_EVENT, OPEN_FILES_SETTLE_MS, addToInbox, isEmptyOpened, takeOpenedFiles } from '$lib/openedFiles';

  let { children } = $props();

  let darkMode = $state(true);
  let showOnboarding = $state(false);
  let showSetupWizard = $state(false);
  let showFeedback = $state(false);
  // "What's new" screen for v1.3 (W48-17). Pending is decided once in
  // onMount; the screen itself waits until onboarding and the setup wizard
  // (which reopens after an update) are out of the way.
  let whatsNewPending = $state(false);
  const showWhatsNew = $derived(whatsNewPending && !showOnboarding && !showSetupWizard);
  let mobileMenuOpen = $state(false);
  let currentPath = $state('/');
  // Automatic update check (T1.2). Holds the version when one is found, so
  // the banner below can name it; null means nothing to show.
  let updateAvailableVersion = $state<string | null>(null);
  // Real app version for the footer, resolved from the Tauri runtime in
  // onMount. Defaults to the current release so a browser-dev render and the
  // pre-resolve frame are never wrong.
  let appVersion = $state('1.0.0');

  // ── Webview zoom ──────────────────────────────────────────────────────────
  // Persists across launches via localStorage.  Steps 0.1 in range [0.8, 1.5].
  // Applied via the Tauri Webview.setZoom() API (available in @tauri-apps/api/webview).
  // In plain-browser dev mode the API import is skipped gracefully.
  const ZOOM_MIN = 0.8;
  const ZOOM_MAX = 1.5;
  const ZOOM_STEP = 0.1;
  const ZOOM_DEFAULT = 1.0;
  const ZOOM_KEY = 'jura-ui-zoom';

  let zoomFactor = $state(ZOOM_DEFAULT);

  async function applyZoom(factor: number) {
    const tauriAvailable = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
    if (!tauriAvailable) return;
    try {
      const { getCurrentWebview } = await import('@tauri-apps/api/webview');
      await getCurrentWebview().setZoom(factor);
    } catch {
      // Non-fatal — setZoom may not be available in dev/mock builds
    }
  }

  function clampZoom(f: number): number {
    return Math.round(Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, f)) * 10) / 10;
  }

  function handleZoom(direction: 'in' | 'out' | 'reset') {
    let next: number;
    if (direction === 'reset') {
      next = ZOOM_DEFAULT;
    } else if (direction === 'in') {
      next = clampZoom(zoomFactor + ZOOM_STEP);
    } else {
      next = clampZoom(zoomFactor - ZOOM_STEP);
    }
    zoomFactor = next;
    localStorage.setItem(ZOOM_KEY, String(next));
    applyZoom(next);
  }

  // Unlisten functions for native OS menu events.
  // Populated in onMount (Tauri env only), cleaned up in onDestroy.
  let menuUnlisteners: Array<() => void> = [];

  // Watched Locations alerts (B4 part 3): a count on the Monitor nav item of
  // removed or changed Content Credentials not yet reviewed. In the app
  // only; no OS notification. Refreshed on every navigation and once a
  // minute, since the scheduler sends nothing to the webview.
  const monitorAlertTotal = $derived(totalAlertCount($monitorAlertCounts));
  const monitorBadge = $derived(V1_SHOW_WATCHED_LOCATIONS ? navBadgeText(monitorAlertTotal) : null);
  let monitorAlertTimer: ReturnType<typeof setInterval> | null = null;

  async function refreshMonitorAlerts() {
    if (!V1_SHOW_WATCHED_LOCATIONS) return;
    monitorAlertCounts.set(await getMonitorAlertCounts());
  }

  afterNavigate((nav) => {
    if (nav.to?.url) currentPath = nav.to.url.pathname;
    void refreshMonitorAlerts();
  });

  let updateRecheckTimer: ReturnType<typeof setInterval> | null = null;

  onDestroy(() => {
    for (const off of menuUnlisteners) {
      off();
    }
    menuUnlisteners = [];
    if (monitorAlertTimer) clearInterval(monitorAlertTimer);
    if (updateRecheckTimer) clearInterval(updateRecheckTimer);
    colourSchemeQuery?.removeEventListener('change', followSystemTheme);
  });

  // Record "seen" as soon as the screen is actually on screen, so it is shown
  // once even if the app is closed without pressing a button. Local only.
  $effect(() => {
    if (showWhatsNew) markWhatsNewSeen(localStorage);
  });

  // ── Files from the operating system (v1.3.1, W48-17 WS-09a) ──────────
  // A file opened with Jura Trace from the desktop, a second launch, or a
  // macOS open event is queued in Rust. Read the queue once at start (cold
  // start) and again after each queue event, and go to Check, which takes
  // the files from the inbox. Its own onMount, ahead of the awaits below, so
  // a cold start does not wait for them. The listener is added before the
  // first read, so nothing queued in between is missed.
  let openFilesTimer: ReturnType<typeof setTimeout> | null = null;
  let stopOpenFilesListener: (() => void) | null = null;

  async function collectOpenedFiles() {
    try {
      const opened = await takeOpenedFiles();
      if (isEmptyOpened(opened)) return;
      addToInbox(opened);
      if (window.location.pathname !== '/verify') await goto('/verify');
    } catch (err) {
      console.warn('[open-files] could not read the queue:', err);
    }
  }

  onMount(() => {
    if (!('__TAURI_INTERNALS__' in window)) return;
    void (async () => {
      const { listen } = await import('@tauri-apps/api/event');
      stopOpenFilesListener = await listen(OPEN_FILES_EVENT, () => {
        if (openFilesTimer) clearTimeout(openFilesTimer);
        openFilesTimer = setTimeout(() => {
          openFilesTimer = null;
          void collectOpenedFiles();
        }, OPEN_FILES_SETTLE_MS);
      });
      await collectOpenedFiles();
    })();
    return () => {
      stopOpenFilesListener?.();
      if (openFilesTimer) clearTimeout(openFilesTimer);
    };
  });

  onMount(async () => {
    // DES-030: with no saved choice the theme follows the OS setting, and
    // keeps following it until the person picks one with the toggle. A
    // saved choice ('true' or 'false') always wins.
    const stored = localStorage.getItem('jura-dark-mode');
    colourSchemeQuery = window.matchMedia?.('(prefers-color-scheme: dark)') ?? null;
    if (stored === null) {
      darkMode = colourSchemeQuery?.matches ?? true;
      colourSchemeQuery?.addEventListener('change', followSystemTheme);
    } else {
      darkMode = stored === 'true';
    }
    applyTheme(darkMode);

    // Restore persisted zoom level
    const storedZoom = localStorage.getItem(ZOOM_KEY);
    if (storedZoom !== null) {
      const parsed = parseFloat(storedZoom);
      if (!isNaN(parsed)) {
        zoomFactor = clampZoom(parsed);
        applyZoom(zoomFactor);
      }
    }

    currentPath = window.location.pathname;

    if (V1_SHOW_WATCHED_LOCATIONS) {
      monitorAlertTimer = setInterval(() => void refreshMonitorAlerts(), 60_000);
    }

    let reportedVersion: string | null = null;
    try {
      reportedVersion = await getVersion();
      appVersion = reportedVersion;
    } catch {
      // Browser dev mode — keep the default.
    }

    // Automatic update check (T1.2). Deliberately not awaited: it must never
    // delay the first paint, and nothing below depends on its result.
    //
    // Before this existed the only route to an update was a menu item behind
    // Help, and the evidence is that nobody ever used it: zero requests to
    // /api/updates in 24 hours of Cloudflare data, and zero downloads of the
    // macOS updater archive in the 79 days since release. A correct manifest
    // reaches nobody if nothing asks for it.
    //
    // This path reports; it never installs. See runStartupUpdateCheck.
    //
    // Rust decides whether to connect (Enhanced mode, at most once a day)
    // and logs every outcome. The app may stay open for days, so it asks
    // again every few hours; Rust skips until a day has passed.
    const automaticUpdateCheck = async () => {
      try {
        const { runStartupUpdateCheck, makeStartupCheckDeps } = await import('$lib/updater');
        const outcome = await runStartupUpdateCheck(await makeStartupCheckDeps());
        if (outcome.kind === 'available' && !isUpdateNoticeDismissed(outcome.version)) {
          updateAvailableVersion = outcome.version;
        } else if (outcome.kind === 'failed') {
          // Logged, not surfaced. An unprompted check that failed is not
          // something to interrupt someone with; the Settings page reports
          // failures properly when a person actually asks.
          console.warn('[updater] startup check failed:', outcome.message);
        }
      } catch (err) {
        console.warn('[updater] startup check could not run:', err);
      }
    };
    void automaticUpdateCheck();
    void import('$lib/updater').then(({ STARTUP_RECHECK_INTERVAL_MS }) => {
      updateRecheckTimer = setInterval(() => void automaticUpdateCheck(), STARTUP_RECHECK_INTERVAL_MS);
    });

    // Managed deployments can set skip_setup_wizard=true in config.json to
    // suppress the wizard for all users on that machine. When the flag is set
    // we also write the localStorage key so subsequent mounts are fast and do
    // not re-call the backend on every navigation.
    const skipWizard = await getSkipWizard();
    if (skipWizard) {
      // Mark as complete in localStorage so future loads skip the IPC call
      // and the wizard is never shown, even after the flag is read.
      localStorage.setItem('jura-setup-complete', 'managed');
    }

    // BL-UX-006: the setup wizard no longer reopens after an update. Its
    // only remaining step (the Analysis Engine status) is in Settings, and
    // the What's New screen covers what changed.

    // Show onboarding on first launch (no prior completion recorded)
    if (!localStorage.getItem('jura-onboarded')) {
      showOnboarding = true;
    } else if (!skipWizard && !localStorage.getItem('jura-setup-complete')) {
      // Already onboarded but setup not completed (e.g. app relaunched mid-setup)
      showSetupWizard = true;
    }

    // Decided only now, after the onboarding and setup-wizard flags are set:
    // a fresh install runs onboarding then the wizard, and an update reopens
    // the wizard. The screen (and its "seen" flag) waits until both are
    // closed, and must not flash up during the awaits above.
    whatsNewPending = shouldShowWhatsNew({
      appVersion: reportedVersion,
      storage: localStorage,
    });

    // The Analysis Engine reminder no longer runs on a timer here
    // (BL-UX-006 step 4). It shows after a real check ran without the
    // engine; see $lib/engineReminder.

    // ── Native OS menu event listeners ─────────────────────────────────────
    // Only wire up when running inside Tauri (browser dev mode has no menu).
    // Each listener returns an unlisten function stored in menuUnlisteners so
    // onDestroy can clean them up and prevent duplicate registrations on
    // hot-reload.
    const tauriAvailable = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
    if (tauriAvailable) {
      const { listen } = await import('@tauri-apps/api/event');

      // menu:navigate — route to any app tab
      menuUnlisteners.push(
        await listen<string>('menu:navigate', (event) => {
          goto(event.payload);
        }),
      );

      // menu:show-feedback — open the feedback panel
      menuUnlisteners.push(
        await listen('menu:show-feedback', () => {
          showFeedback = true;
        }),
      );

      // menu:check-updates — navigate to Settings and let it run the check
      //
      // This used to call checkForUpdate here with a no-op status handler,
      // on the reasoning that "Settings page owns the status UI". It does,
      // but it was not being given anything to render: the call ran a second,
      // parallel state machine whose transitions went into an empty function.
      // Since checkForUpdate downloads and installs as soon as it finds a
      // version, choosing Check for updates could start an 800 MB download
      // and an app restart with no progress shown anywhere.
      //
      // Settings now runs the check itself, through its own state variable,
      // so the person who asked can see what is happening.
      menuUnlisteners.push(
        await listen('menu:check-updates', async () => {
          await goto('/settings?check=1');
        }),
      );

      // menu:join-user-group — open the user group page in the OS browser.
      // The URL lives in $lib/userGroup; nothing is sent by the app.
      menuUnlisteners.push(
        await listen('menu:join-user-group', () => {
          void openUserGroupPage();
        }),
      );

      // menu:search-help — navigate to help with search focus flag
      menuUnlisteners.push(
        await listen('menu:search-help', () => {
          goto('/help?search=1');
        }),
      );

      // menu:zoom — adjust webview zoom level
      menuUnlisteners.push(
        await listen<string>('menu:zoom', (event) => {
          const direction = event.payload as 'in' | 'out' | 'reset';
          handleZoom(direction);
        }),
      );
    }
  });

  // BL-UX-006: one first-run screen. It records both first-run flags, so
  // the setup wizard does not follow it, and opens the verify page, with a
  // practice image when the user asked for one.
  async function completeOnboarding(choice: 'sample' | 'own') {
    localStorage.setItem('jura-onboarded', 'true');
    localStorage.setItem('jura-setup-complete', 'true');
    try {
      localStorage.setItem('jura-setup-version', await getVersion());
    } catch {
      // Browser dev mode: skip version tracking.
    }
    showOnboarding = false;
    await goto(choice === 'sample' ? `/verify?sample=${FIRST_SAMPLE}` : '/verify');
  }

  async function completeSetup() {
    localStorage.setItem('jura-setup-complete', 'true');
    try {
      const currentVersion = await getVersion();
      localStorage.setItem('jura-setup-version', currentVersion);
    } catch {
      // Browser dev mode — skip version tracking
    }
    showSetupWizard = false;
  }

  function handleSidecarSetUp() {
    hideEngineReminder();
    void goto('/settings');
  }

  function closeWhatsNew() {
    whatsNewPending = false;
  }

  function joinUserGroupFromWhatsNew() {
    whatsNewPending = false;
    void openUserGroupPage();
  }

  function handleSidecarNotNow() {
    hideEngineReminder();
  }

  function handleSidecarDontRemind() {
    dismissEngineReminderForGood();
  }

  // ── Update notice (T1.2) ──────────────────────────────────────────────────
  // Dismissal is keyed to the version, so declining 1.1.0 does not also
  // suppress the notice for 1.2.0. A blanket "don't remind me" would silently
  // opt a user out of every future security update, which is not a choice
  // worth offering by accident.
  const UPDATE_DISMISSED_KEY = 'jura.updater.dismissedVersion';

  function isUpdateNoticeDismissed(version: string): boolean {
    try {
      return localStorage.getItem(UPDATE_DISMISSED_KEY) === version;
    } catch {
      return false;
    }
  }

  function handleUpdateDismiss() {
    try {
      if (updateAvailableVersion !== null) {
        localStorage.setItem(UPDATE_DISMISSED_KEY, updateAvailableVersion);
      }
    } catch {
      // Storage unavailable; the notice simply reappears next launch.
    }
    updateAvailableVersion = null;
  }

  async function handleUpdateView() {
    updateAvailableVersion = null;
    await goto('/settings');
  }

  function applyTheme(dark: boolean) {
    if (dark) {
      document.documentElement.classList.add('dark');
    } else {
      document.documentElement.classList.remove('dark');
    }
  }

  let colourSchemeQuery: MediaQueryList | null = null;

  function followSystemTheme(e: MediaQueryListEvent) {
    darkMode = e.matches;
    applyTheme(darkMode);
  }

  function toggleDarkMode() {
    darkMode = !darkMode;
    localStorage.setItem('jura-dark-mode', String(darkMode));
    colourSchemeQuery?.removeEventListener('change', followSystemTheme);
    applyTheme(darkMode);
  }

  const themeLabel = $derived(darkMode ? 'Switch to light mode' : 'Switch to dark mode');

  function toggleMobileMenu() {
    mobileMenuOpen = !mobileMenuOpen;
    // Lock body scroll when menu is open
    if (typeof document !== 'undefined') {
      document.body.style.overflow = mobileMenuOpen ? 'hidden' : '';
    }
  }

  function closeMobileMenu() {
    mobileMenuOpen = false;
    if (typeof document !== 'undefined') {
      document.body.style.overflow = '';
    }
  }

  function handleNavClick(href: string) {
    currentPath = href;
    closeMobileMenu();
  }

  function isActive(href: string): boolean {
    return isNavActive(href, currentPath);
  }

  // Navigation items (DES-025, W48-17) come from NAV_ITEMS in lib/nav.ts,
  // with v2's items and labels for now (decision D3: the Dashboard item
  // stays until the menu names are decided). Help and Settings sit apart
  // at the right; the wordmark also links to the start page ('/').
  const primaryNav = NAV_ITEMS.filter((i) => i.group === 'primary');
  const secondaryNav = NAV_ITEMS.filter((i) => i.group === 'secondary');
  const navItems = [...primaryNav, ...secondaryNav];
</script>

<!-- Skip navigation -->
<a
  href="#main-content"
  class="sr-only focus:not-sr-only focus:fixed focus:top-4 focus:left-4 focus:z-50 focus:px-4 focus:py-2.5 focus:bg-lapis focus:text-white focus:rounded-lg focus:ring-2 focus:ring-lapis-light focus:shadow-lg focus:text-sm"
>
  Skip to main content
</a>

<div class="min-h-screen flex flex-col bg-surface-light dark:bg-surface-dark text-text-light dark:text-text-dark">
  <!-- Header -->
  <header class="border-b border-border-light dark:border-[rgba(122,119,112,0.15)] sticky top-0 z-40 bg-surface-light dark:bg-surface-dark">
    <div class="max-w-page mx-auto px-6 lg:px-8 h-16 flex items-center justify-between">

      <!-- Brand: logo + name. Links to the start page. -->
      <a
        href="/"
        onclick={() => handleNavClick('/')}
        class="flex items-center gap-3 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-obsidian rounded"
        aria-label="Jura Trace home"
        aria-current={currentPath === '/' ? 'page' : undefined}
      >
        <LogoMark size={64} />
        <span class="brand-name whitespace-nowrap text-lg sm:text-[21px] text-text-light dark:text-text-dark">Jura Trace</span>
      </a>

      <!-- Desktop nav -->
      <nav class="hidden md:flex items-center gap-6" aria-label="Main navigation">
        {#each primaryNav as item}
          {@render navLink(item)}
        {/each}
        <span class="h-5 w-px bg-border-light dark:bg-border-dark" aria-hidden="true"></span>
        {#each secondaryNav as item}
          {@render navLink(item)}
        {/each}
        <span class="h-5 w-px bg-border-light dark:bg-border-dark" aria-hidden="true"></span>
        {@render themeToggle()}
      </nav>

      <!-- Mobile controls -->
      <div class="flex items-center gap-2 md:hidden">
        {@render themeToggle()}

        <!-- Hamburger button -->
        <button
          onclick={toggleMobileMenu}
          class="min-w-[44px] min-h-[44px] flex items-center justify-center text-flint-dark dark:text-flint-light hover:text-text-light dark:hover:text-text-dark transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-obsidian rounded"
          aria-label={mobileMenuOpen ? 'Close navigation menu' : 'Open navigation menu'}
          aria-expanded={mobileMenuOpen}
          aria-controls="mobile-menu"
        >
          <svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24" aria-hidden="true">
            {#if mobileMenuOpen}
              <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M6 18L18 6M6 6l12 12" />
            {:else}
              <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M4 6h16M4 12h16M4 18h16" />
            {/if}
          </svg>
        </button>
      </div>

    </div>

    <!-- Mobile menu -->
    {#if mobileMenuOpen}
      <div
        id="mobile-menu"
        class="md:hidden border-t border-border-light dark:border-[rgba(122,119,112,0.15)] bg-surface-light dark:bg-surface-dark"
      >
        <nav class="flex flex-col py-2 max-w-page mx-auto px-6" aria-label="Mobile navigation">
          {#each navItems as item, i}
            {#if i === primaryNav.length}
              <span class="my-2 h-px bg-border-light dark:bg-border-dark" aria-hidden="true"></span>
            {/if}
            <a
              href={item.href}
              onclick={() => handleNavClick(item.href)}
              class="flex items-center h-[44px] px-2 text-sm nav-link transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-lapis
                     {isActive(item.href)
                       ? 'border-l-2 border-lapis dark:border-lapis-light font-semibold text-lapis dark:text-lapis-light'
                       : 'border-l-2 border-transparent text-flint-dark dark:text-flint-light hover:text-lapis dark:hover:text-lapis-light'}"
              aria-current={isActive(item.href) ? 'page' : undefined}
            >
              {item.label}
              {#if item.href === '/monitor' && monitorBadge}
                <span
                  class="ml-2 inline-flex items-center justify-center min-w-[1.25rem] h-5 px-1.5 rounded-full text-xs font-semibold bg-cinnabar-dark text-white"
                  data-testid="monitor-alert-count-mobile"
                ><span aria-hidden="true">{monitorBadge}</span><span class="sr-only">, {navBadgeLabel(monitorAlertTotal)}</span></span>
              {/if}
            </a>
          {/each}
        </nav>
      </div>
    {/if}
  </header>

  <!-- Main content: header, main and footer share one 900px container (DES-028) -->
  <main
    id="main-content"
    tabindex="-1"
    class="flex-1 max-w-page w-full mx-auto px-6 lg:px-8 py-10 outline-none"
  >
    {@render children()}
  </main>

  <!-- Update available banner (T1.2) -->
  {#if updateAvailableVersion}
    <div
      class="sticky bottom-0 z-30 border-t border-lapis/30 bg-lapis/10 dark:bg-lapis/5"
      role="status"
      aria-live="polite"
    >
      <div class="max-w-page mx-auto px-6 lg:px-8 py-4 flex flex-col sm:flex-row items-start sm:items-center gap-3">
        <div class="flex-1 min-w-0">
          <p class="text-sm font-medium text-text-light dark:text-quartz">
            Version {updateAvailableVersion} is available
          </p>
          <p class="text-xs muted-help mt-0.5">
            You are running version {appVersion}. Updates are installed from Settings, so
            nothing is downloaded until you choose to.
          </p>
        </div>
        <div class="flex items-center gap-2 shrink-0">
          <Button variant="primary" onclick={handleUpdateView}>View update</Button>
          <Button variant="secondary" onclick={handleUpdateDismiss}>Not now</Button>
        </div>
      </div>
    </div>
  {/if}

  <!-- Sidecar offline reminder banner -->
  {#if $engineReminderVisible}
    <div
      class="sticky bottom-0 z-30 border-t border-amber/30 bg-amber/10 dark:bg-amber/5"
      role="status"
      aria-live="polite"
    >
      <div class="max-w-page mx-auto px-6 lg:px-8 py-4 flex flex-col sm:flex-row items-start sm:items-center gap-3">
        <div class="flex-1 min-w-0">
          <p class="text-sm font-medium text-text-light dark:text-quartz">
            Your last check ran without the Analysis Engine
          </p>
          <p class="text-xs muted-help mt-0.5">
            So the forensic and AI checks did not run, and the result rests on Content Credentials and metadata only.
            Jura Trace starts the engine by itself. If this keeps happening, check its status in Settings.
          </p>
        </div>
        <div class="flex items-center gap-2 shrink-0">
          <Button variant="primary" onclick={handleSidecarSetUp}>Check status</Button>
          <Button variant="secondary" onclick={handleSidecarNotNow}>Not now</Button>
          <Button variant="quiet" onclick={handleSidecarDontRemind}>Don't remind me</Button>
        </div>
      </div>
    </div>
  {/if}

  <!-- Footer -->
  <footer class="border-t border-border-light dark:border-[rgba(122,119,112,0.15)] mt-auto">
    <div class="max-w-page mx-auto px-6 lg:px-8 py-8">
      <div class="flex flex-col sm:flex-row items-center justify-between gap-4 text-sm text-flint-dark dark:text-flint-light">
        <div class="flex items-center gap-3">
          <LogoMark size={24} />
          <span class="brand-name text-xs text-text-light dark:text-text-dark">Jura Trace</span>
          <span class="text-xs">v{appVersion}</span>
        </div>
        <p class="text-xs text-center muted-help">Made by Jura Labs CIC, a public-interest technology lab.</p>
        <div class="flex items-center gap-4 text-xs">
          <button
            onclick={() => showFeedback = true}
            class="text-xs text-flint-dark dark:text-flint-light hover:text-lapis dark:hover:text-lapis-light transition-colors duration-150 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-obsidian rounded"
          >
            Feedback
          </button>
          <a
            href="https://juralabs.org"
            target="_blank"
            rel="noopener noreferrer"
            class="underline underline-offset-2 hover:no-underline hover:text-lapis dark:hover:text-lapis-light transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded"
          >
            Jura Labs CIC
            <span class="sr-only">(opens in new tab)</span>
          </a>
          <a
            href="/help/open-source"
            class="underline underline-offset-2 hover:no-underline hover:text-lapis dark:hover:text-lapis-light transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded"
          >
            Licences
          </a>
          <a
            href={DONATE_URL}
            target="_blank"
            rel="noopener noreferrer"
            class="underline underline-offset-2 hover:no-underline hover:text-lapis dark:hover:text-lapis-light transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded"
          >
            {DONATE_FOOTER_LABEL}
            <span class="sr-only">(opens in new tab)</span>
          </a>
        </div>
      </div>
      <!-- AGPL-3.0 §5(d) Appropriate Legal Notices -->
      <p class="mt-4 text-xs leading-relaxed text-center muted-help">
        Copyright &copy; 2025{new Date().getFullYear() > 2025 ? ` to ${new Date().getFullYear()}` : ''} Paul Griffiths, published by Jura Labs CIC.
        Free software under
        <a
          href="/help/open-source"
          class="underline underline-offset-2 hover:text-lapis dark:hover:text-lapis-light focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded"
          >AGPL-3.0-or-later</a
        >, distributed WITHOUT WARRANTY.
      </p>
    </div>
  </footer>
</div>

{#if showOnboarding}
  <FirstRun onComplete={completeOnboarding} />
{/if}

{#if showSetupWizard}
  <SetupWizard onComplete={completeSetup} />
{/if}

{#if showWhatsNew}
  <WhatsNewDialog onClose={closeWhatsNew} onJoin={joinUserGroupFromWhatsNew} />
{/if}

{#if showFeedback}
  <FeedbackPanel onClose={() => showFeedback = false} />
{/if}

<!-- No `rounded` on a nav link. With a border on one side only, a corner
     radius bends the ends of the selected underline and leaves faint arcs at
     the other corners, which read as jagged text (WebKit, 1x and 2x). The
     selected link is marked by the underline and a heavier weight, not by
     colour alone. -->
{#snippet navLink(item: { href: string; label: string; title: string })}
  <a
    href={item.href}
    onclick={() => handleNavClick(item.href)}
    class="nav-link transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-obsidian
           {isActive(item.href)
             ? 'border-b-2 border-lapis dark:border-lapis-light font-semibold text-lapis dark:text-lapis-light'
             : 'border-b-2 border-transparent text-flint-dark dark:text-flint-light hover:text-lapis dark:hover:text-lapis-light'}"
    title={item.title}
    aria-current={isActive(item.href) ? 'page' : undefined}
  >
    {item.label}
    {#if item.href === '/monitor' && monitorBadge}
      <span
        class="ml-1 inline-flex items-center justify-center min-w-[1.25rem] h-5 px-1.5 rounded-full text-xs font-semibold bg-cinnabar-dark text-white align-middle"
        data-testid="monitor-alert-count"
      ><span aria-hidden="true">{monitorBadge}</span><span class="sr-only">, {navBadgeLabel(monitorAlertTotal)}</span></span>
    {/if}
  </a>
{/snippet}

<!-- Theme toggle (DES-029): a sun or moon icon, not a word, so it does not
     read as another destination. The label appears under it on keyboard
     focus; screen readers get the same words from aria-label. -->
{#snippet themeToggle()}
  <button
    type="button"
    onclick={toggleDarkMode}
    class="group relative min-w-[44px] min-h-[44px] flex items-center justify-center text-flint-dark dark:text-flint-light hover:text-lapis dark:hover:text-lapis-light transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-obsidian rounded"
    title={themeLabel}
    aria-label={themeLabel}
    aria-pressed={darkMode}
    data-testid="theme-toggle"
  >
    {#if darkMode}
      <!-- Sun: switch to light -->
      <svg class="w-5 h-5" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <circle cx="12" cy="12" r="4" />
        <path d="M12 2v2M12 20v2M4.93 4.93l1.41 1.41M17.66 17.66l1.41 1.41M2 12h2M20 12h2M4.93 19.07l1.41-1.41M17.66 6.34l1.41-1.41" />
      </svg>
    {:else}
      <!-- Moon: switch to dark -->
      <svg class="w-5 h-5" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <path d="M21 12.79A9 9 0 1 1 11.21 3 7 7 0 0 0 21 12.79z" />
      </svg>
    {/if}
    <span
      class="hidden group-focus-visible:block absolute top-full right-0 mt-1 whitespace-nowrap rounded border border-border-light dark:border-border-dark bg-white dark:bg-graphite px-2 py-1 text-xs text-text-light dark:text-quartz shadow-sm"
      aria-hidden="true"
    >{themeLabel}</span>
  </button>
{/snippet}
