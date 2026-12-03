<script lang="ts">
  import { onMount } from 'svelte';
  import { getStats, checkSidecarHealth } from '$lib/api';
  import type { AppStats, SidecarHealth } from '$lib/types';
  import {
    NEWSLETTER_HEADING,
    NEWSLETTER_BODY,
    NEWSLETTER_BUTTON_LABEL,
    NEWSLETTER_DISMISS_LABEL,
    isNewsletterCardDismissed,
    dismissNewsletterCard,
    openNewsletterSignup,
  } from '$lib/newsletter';
  // EnhancedModeBanner removed 2026-04-25 — Enhanced is now the
  // default NetworkMode, so the banner only ever fired for users
  // who actively switched to Standard.  That's not first-run
  // nudge territory.

  let stats: AppStats = $state({
    totalAssets: 0,
    totalFingerprints: 0,
    totalVerifications: 0,
    c2paSignedCount: 0,
  });

  let sidecarHealth = $state<SidecarHealth | null>(null);

  // One-time newsletter card (W38-3). Starts hidden and is only shown once
  // onMount has read the dismissal flag, so a dismissed card never flashes.
  let showNewsletterCard = $state(false);

  function closeNewsletterCard() {
    showNewsletterCard = false;
    dismissNewsletterCard(typeof localStorage !== 'undefined' ? localStorage : null);
  }

  function signUpForNewsletter() {
    closeNewsletterCard();
    void openNewsletterSignup();
  }

  const sidecarAvailable = $derived(sidecarHealth?.status === 'ok');
  const hasAssets = $derived(stats.totalAssets > 0);
  const isFirstRun = $derived(stats.totalAssets === 0 && stats.totalVerifications === 0);

  onMount(async () => {
    showNewsletterCard = !isNewsletterCardDismissed(
      typeof localStorage !== 'undefined' ? localStorage : null,
    );
    [stats, sidecarHealth] = await Promise.all([
      getStats(),
      checkSidecarHealth(),
    ]);
  });
</script>

<div class="space-y-0">

  <!-- Hero -->
  <section class="text-center py-16 pb-12">
    <p class="text-xs text-flint-dark dark:text-flint-light dark:text-[#A09D95] uppercase tracking-widest mb-5">Ten forensic detectors plus three on-demand investigation tools. Your files stay on your device unless you choose to send one.</p>
    <h1
      class="text-4xl font-heading text-text-light dark:text-quartz mb-5 font-normal"
      style="letter-spacing: -0.01em; line-height: 1.3;"
    >
      Know What's Real
    </h1>
    <p class="text-base text-flint-dark dark:text-flint-light dark:text-[#9B9890] max-w-md mx-auto mb-3 leading-relaxed">
      AI-generated content has made verification essential. Jura Trace gives you a forensic-detector ensemble and C2PA Validator-Conformant provenance verification, all running locally, with no cloud and no accounts.
    </p>
  </section>

  <!-- Earth line -->
  <div class="earth-line" aria-hidden="true"></div>

  <!-- Quiet accomplishments -->
  <section
    class="py-14 flex justify-center gap-16 flex-wrap"
    aria-label="Summary statistics"
  >
    <div class="text-center">
      <p
        class="font-heading text-3xl font-normal text-lapis dark:text-lapis-light dark:text-[#8AABBF] tracking-tight"
        style="letter-spacing: -0.02em;"
        aria-label="{stats.totalAssets.toLocaleString()} assets protected"
      >
        {stats.totalAssets.toLocaleString()}
      </p>
      <p class="text-xs text-flint-dark dark:text-flint-light dark:text-[#A09D95] mt-1.5 tracking-wide lowercase">assets protected</p>
    </div>

    <div class="text-center">
      <p
        class="font-heading text-3xl font-normal text-lapis dark:text-lapis-light dark:text-[#8AABBF] tracking-tight"
        style="letter-spacing: -0.02em;"
        aria-label="{stats.c2paSignedCount.toLocaleString()} C2PA-signed files"
      >
        {stats.c2paSignedCount.toLocaleString()}
      </p>
      <p class="text-xs text-flint-dark dark:text-flint-light dark:text-[#A09D95] mt-1.5 tracking-wide lowercase">C2PA-signed files</p>
    </div>

    <div class="text-center">
      <p
        class="font-heading text-3xl font-normal text-lapis dark:text-lapis-light dark:text-[#8AABBF] tracking-tight"
        style="letter-spacing: -0.02em;"
        aria-label="{stats.totalFingerprints.toLocaleString()} fingerprints"
      >
        {stats.totalFingerprints.toLocaleString()}
      </p>
      <p class="text-xs text-flint-dark dark:text-flint-light dark:text-[#A09D95] mt-1.5 tracking-wide lowercase">fingerprints</p>
    </div>

    <div class="text-center">
      <p
        class="font-heading text-3xl font-normal text-lapis dark:text-lapis-light dark:text-[#8AABBF] tracking-tight"
        style="letter-spacing: -0.02em;"
        aria-label="{stats.totalVerifications.toLocaleString()} verifications"
      >
        {stats.totalVerifications.toLocaleString()}
      </p>
      <p class="text-xs text-flint-dark dark:text-flint-light dark:text-[#A09D95] mt-1.5 tracking-wide lowercase">verifications</p>
    </div>
  </section>

  <!-- Earth line -->
  <div class="earth-line" aria-hidden="true"></div>

  <!-- First-run welcome state -->
  {#if isFirstRun}
    <section
      class="py-14 flex justify-center"
      aria-label="Getting started"
    >
      <div
        class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-10 text-center max-w-md w-full"
      >
        <h2
          class="font-heading text-2xl font-normal text-text-light dark:text-quartz mb-3"
          style="letter-spacing: -0.01em;"
        >
          Welcome to Jura Trace
        </h2>
        <div class="earth-line mb-6" aria-hidden="true"></div>
        <p class="text-sm text-flint-dark dark:text-flint-light dark:text-[#9B9890] leading-relaxed mb-2">
          Start by verifying an image or protecting your content.
        </p>
        <p class="text-sm text-flint-dark dark:text-flint-light dark:text-[#9B9890] leading-relaxed mb-8">
          Your activity will appear here as you use the tool.
        </p>
        <div class="flex flex-col sm:flex-row gap-3 justify-center">
          <a
            href="/verify"
            class="inline-flex items-center justify-center px-5 py-2.5 min-h-[44px] rounded border border-lapis text-lapis dark:text-lapis-light dark:border-lapis-light text-sm font-medium
                   hover:bg-lapis hover:text-white dark:hover:bg-lapis-light dark:hover:text-obsidian transition-colors
                   focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-graphite"
          >
            Verify Content
          </a>
          <a
            href="/protect"
            class="inline-flex items-center justify-center px-5 py-2.5 min-h-[44px] rounded border border-lapis text-lapis dark:text-lapis-light dark:border-lapis-light text-sm font-medium
                   hover:bg-lapis hover:text-white dark:hover:bg-lapis-light dark:hover:text-obsidian transition-colors
                   focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-graphite"
          >
            Protect Content
          </a>
        </div>
      </div>
    </section>
  {/if}

  <!-- Analysis services status -->
  <div class="py-8 text-center" aria-live="polite" aria-atomic="true">
    {#if sidecarAvailable}
      <span
        class="inline-flex items-center gap-2 text-xs px-5 py-2 rounded-full border
               text-malachite-dark dark:text-malachite-light
               bg-malachite/5 dark:bg-malachite/10 border-malachite/20"
      >
        <span class="w-1.5 h-1.5 rounded-full bg-malachite" aria-hidden="true"></span>
        Analysis services connected
      </span>
    {:else}
      <span
        class="inline-flex items-center gap-2 text-xs px-5 py-2 rounded-full border text-flint-dark dark:text-flint-light border-border-light dark:border-border-dark"
      >
        <span class="w-1.5 h-1.5 rounded-full bg-flint/40" aria-hidden="true"></span>
        Analysis services offline
      </span>
    {/if}
  </div>

  <!-- Newsletter opt-in (W38-3). Shown until either button is pressed, then
       never again. Opens juralabs.org in the default browser; the app never
       handles an email address. The permanent link lives in Settings. -->
  <!-- BL-UX-006 step 5: the release-news card waits until the user has
       checked a file of their own (practice checks are not counted). -->
  {#if showNewsletterCard && stats.totalVerifications > 0}
    <section class="pb-8 flex justify-center" aria-labelledby="newsletter-card-heading">
      <div
        class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-6 max-w-md w-full"
      >
        <h2
          id="newsletter-card-heading"
          class="text-sm font-medium text-text-light dark:text-quartz mb-2"
        >
          {NEWSLETTER_HEADING}
        </h2>
        <p class="text-sm text-flint-dark dark:text-flint-light dark:text-[#9B9890] leading-relaxed mb-5">
          {NEWSLETTER_BODY}
        </p>
        <div class="flex flex-col sm:flex-row gap-3">
          <button
            type="button"
            onclick={signUpForNewsletter}
            class="inline-flex items-center justify-center px-5 py-2.5 min-h-[44px] rounded border border-lapis text-lapis dark:text-lapis-light dark:border-lapis-light text-sm font-medium
                   hover:bg-lapis hover:text-white dark:hover:bg-lapis-light dark:hover:text-obsidian transition-colors
                   focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-graphite"
          >
            {NEWSLETTER_BUTTON_LABEL}
            <span class="sr-only">(opens in your browser)</span>
          </button>
          <button
            type="button"
            onclick={closeNewsletterCard}
            aria-label="No thanks, hide this newsletter note"
            class="inline-flex items-center justify-center px-5 py-2.5 min-h-[44px] rounded text-sm text-flint-dark dark:text-flint-light hover:text-obsidian dark:hover:text-quartz transition-colors
                   focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-graphite"
          >
            {NEWSLETTER_DISMISS_LABEL}
          </button>
        </div>
      </div>
    </section>
  {/if}

  <!-- Earth line -->
  <div class="earth-line" aria-hidden="true"></div>

  <!-- Narrative chapters -->
  <section class="pt-2 pb-12" aria-label="What you can do">

    <!-- Protect -->
    <div class="py-12 border-t border-border-light dark:border-[rgba(122,119,112,0.15)]">
      <div class="flex items-baseline gap-4 mb-4">
        <span class="text-xs uppercase tracking-widest text-flint-dark dark:text-flint-light dark:text-[#A09D95] flex-shrink-0 w-20">Protect</span>
        <h2
          class="font-heading text-2xl font-normal text-text-light dark:text-quartz"
          style="letter-spacing: -0.01em;"
        >
          <a
            href="/protect"
            class="hover:text-lapis dark:hover:text-lapis dark:text-lapis-light transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded"
          >
            Sign your work with a C2PA provenance manifest
          </a>
        </h2>
      </div>
      <p class="text-sm text-flint-dark dark:text-flint-light dark:text-[#9B9890] leading-relaxed pl-24 max-w-2xl">
        Embed a cryptographically signed C2PA provenance manifest in your image,
        signed with a per-install local certificate (Local Signing). The provenance
        follows the file wherever it goes. Verification is C2PA Validator-Conformant.
      </p>
    </div>

    <!-- Verify -->
    <div class="py-12 border-t border-border-light dark:border-[rgba(122,119,112,0.15)]">
      <div class="flex items-baseline gap-4 mb-4">
        <span class="text-xs uppercase tracking-widest text-flint-dark dark:text-flint-light dark:text-[#A09D95] flex-shrink-0 w-20">Verify</span>
        <h2
          class="font-heading text-2xl font-normal text-text-light dark:text-quartz"
          style="letter-spacing: -0.01em;"
        >
          <a
            href="/verify"
            class="hover:text-lapis dark:hover:text-lapis dark:text-lapis-light transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded"
          >
            Check what you're looking at
          </a>
        </h2>
      </div>
      <p class="text-sm text-flint-dark dark:text-flint-light dark:text-[#9B9890] leading-relaxed pl-24 max-w-2xl">
        Drop an image or paste a URL. Jura Trace examines the evidence layer by layer
        — forensic analysis, metadata inspection, region-based composite detection — and
        tells you what it finds. Honestly. No certainty where none exists.
      </p>
    </div>

    <!-- Monitor -->
    <div class="py-12 border-t border-border-light dark:border-[rgba(122,119,112,0.15)]">
      <div class="flex items-baseline gap-4 mb-4">
        <span class="text-xs uppercase tracking-widest text-flint-dark dark:text-flint-light dark:text-[#A09D95] flex-shrink-0 w-20">Monitor</span>
        <h2
          class="font-heading text-2xl font-normal text-text-light dark:text-quartz"
          style="letter-spacing: -0.01em;"
        >
          <a
            href="/monitor"
            class="hover:text-lapis dark:hover:text-lapis dark:text-lapis-light transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded"
          >
            See what has happened to your work
          </a>
        </h2>
      </div>
      <p class="text-sm text-flint-dark dark:text-flint-light dark:text-[#9B9890] leading-relaxed pl-24 max-w-2xl">
        Review your content's protection history, track verification outcomes, and follow
        the complete audit trail of every action taken. A narrative record of your archive,
        kept entirely on your machine.
      </p>
    </div>


  </section>

</div>
