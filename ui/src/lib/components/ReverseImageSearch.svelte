<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!--
  Reverse image search (B3, v1.3.0) on the Verify page.

  Bring your own Google Cloud Vision key, Enhanced mode only, confirmed
  before every search. Hidden when there is no local file (URL verifies)
  and for the bundled practice images. Results are text only: no <img>,
  no prefetch; a page opens in the person's own browser on click, after
  safeResultUrl accepts it. The backend enforces every gate again.
-->
<script lang="ts">
  import { onMount } from 'svelte';
  import { risGetStatus, risPreflight, risSearch, getSampleImagePath, SAMPLE_IMAGES } from '$lib/api';
  import { formatFileSize } from '$lib/types';
  import type { RisPreflight, RisSearchResult, RisStatus } from '$lib/types';
  import { focusTrap } from '$lib/actions/focusTrap';
  import {
    NETWORK_SETTINGS_HREF,
    RIS_DIALOG_CANCEL,
    RIS_DIALOG_CONFIRM,
    RIS_DIALOG_TITLE,
    RIS_GROUPS,
    RIS_KEYSTORE_TEXT,
    RIS_NO_KEY_TEXT,
    RIS_RESULTS_CAVEAT,
    RIS_SETTINGS_HREF,
    RIS_STANDARD_MODE_TEXT,
    groupMatches,
    openResultUrl,
    risCountLine,
    risDialogBody,
    risSentLine,
    RIS_SENDS_TO_GOOGLE,
    RIS_REMOVED_HEADING,
    RIS_REMOVED_TEXT,
    RIS_PANEL_PRIVACY,
    risMonthLine,
    RIS_COST_TEXT,
    RIS_COST_LINK_TEXT,
    RIS_COST_HELP_HREF,
    risErrorText,
    risErrorTextFrom,
    safeResultUrl,
  } from '$lib/ris';

  interface Props {
    /** Local path of the checked file; null for URL verifies. */
    filePath: string | null;
    /** Set while a bundled practice image is shown (BL-UX-006). */
    sampleName?: string | null;
    /** Called after a search completed, so reports can say it went online (VER-083). */
    onSearched?: () => void;
  }

  let { filePath, sampleName = null, onSearched }: Props = $props();

  let status = $state<RisStatus | null>(null);
  // Hidden until we know this is not a bundled sample.
  let isSample = $state<boolean | null>(null);
  let phase = $state<'idle' | 'preflight' | 'confirm' | 'searching' | 'done'>('idle');
  let preflight = $state<RisPreflight | null>(null);
  let searchResult = $state<RisSearchResult | null>(null);
  let errorText = $state<string | null>(null);

  const visible = $derived(!!filePath && isSample === false && status !== null);
  const capReached = $derived(!!status && status.callsToday >= status.dailyCap);
  const canSearch = $derived(
    !!status && status.enhanced && status.keystoreAvailable && status.configured && !capReached,
  );
  const busy = $derived(phase === 'preflight' || phase === 'searching');
  const grouped = $derived(searchResult ? groupMatches(searchResult.matches) : null);

  /**
   * A restored session keeps the sample's path but not its name, so compare
   * the path with where the bundled samples live. Outside the desktop app
   * the lookup fails and only `sampleName` counts.
   */
  async function detectSample(path: string | null): Promise<boolean> {
    if (sampleName) return true;
    if (!path) return false;
    const base = path.split(/[\\/]/).pop() ?? '';
    if (!(SAMPLE_IMAGES as readonly string[]).includes(base)) return false;
    try {
      const paths = await Promise.all(SAMPLE_IMAGES.map((n) => getSampleImagePath(n).catch(() => null)));
      return paths.includes(path);
    } catch {
      return false;
    }
  }

  onMount(() => {
    void detectSample(filePath).then((s) => { isSample = s; });
    void refreshStatus();
  });

  async function refreshStatus() {
    try {
      status = await risGetStatus();
    } catch {
      // Backend without the command, or it failed: show nothing.
      status = null;
    }
  }

  async function startSearch() {
    if (!filePath || !canSearch || busy) return;
    errorText = null;
    phase = 'preflight';
    try {
      preflight = await risPreflight(filePath);
      if (preflight.sizeBytes > preflight.maxImageBytes) {
        errorText = risErrorText('image_too_large');
        phase = 'idle';
        return;
      }
      phase = 'confirm';
    } catch (e) {
      errorText = risErrorTextFrom(e);
      phase = 'idle';
    }
  }

  function cancelDialog() {
    phase = 'idle';
    preflight = null;
  }

  async function confirmSearch() {
    if (!filePath || !preflight || phase !== 'confirm') return;
    const sha = preflight.imageSha256;
    searchResult = null;
    phase = 'searching';
    try {
      searchResult = await risSearch(filePath, true, sha);
      if (status) {
        status = { ...status, callsToday: searchResult.callsToday, dailyCap: searchResult.dailyCap };
      }
      phase = 'done';
      onSearched?.();
    } catch (e) {
      errorText = risErrorTextFrom(e);
      phase = 'idle';
      void refreshStatus();
    } finally {
      preflight = null;
    }
  }

  const linkClass =
    'text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded';
</script>

{#if visible && status}
  <section
    class="mb-4 bg-white dark:bg-graphite border border-border-light dark:border-border-dark rounded-xl overflow-hidden"
    aria-labelledby="ris-heading"
    data-testid="reverse-image-search"
  >
    <div class="px-5 py-4">
      <div class="flex items-start justify-between gap-3 flex-wrap">
        <div>
          <h2 id="ris-heading" class="font-serif text-base text-obsidian dark:text-quartz">
            Reverse image search
          </h2>
          <p class="text-xs text-flint-dark dark:text-flint-light mt-0.5">
            Informational. Does not affect the combined signal score.
          </p>
        </div>
        <button
          type="button"
          onclick={startSearch}
          disabled={!canSearch || busy}
          aria-describedby="ris-state"
          class="flex-shrink-0 text-xs px-3 py-2 min-h-[44px] rounded border border-lapis/40 text-lapis dark:text-lapis-light
                 hover:bg-lapis/10 transition-colors disabled:opacity-50 disabled:cursor-not-allowed
                 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis"
          data-testid="ris-search-button"
        >
          {searchResult ? 'Search again with Google' : 'Search with Google'}
        </button>
      </div>

      <div id="ris-state" class="mt-2 text-xs text-flint-dark dark:text-flint-light leading-relaxed max-w-prose">
        {#if !status.enhanced}
          <p data-testid="ris-standard-mode">
            {RIS_STANDARD_MODE_TEXT}
            <a href={NETWORK_SETTINGS_HREF} class={linkClass}>Open Settings</a>
          </p>
        {:else if !status.keystoreAvailable}
          <p data-testid="ris-no-keystore">{RIS_KEYSTORE_TEXT}</p>
        {:else if !status.configured}
          <p data-testid="ris-no-key">
            {RIS_NO_KEY_TEXT}
            <a href={RIS_SETTINGS_HREF} class={linkClass}>Open Settings</a>
          </p>
        {:else if capReached}
          <p data-testid="ris-cap">{risErrorText('daily_cap_reached')}</p>
        {:else if !searchResult}
          <p>
            Look for other pages on the web that show this image, using Google Cloud Vision and your own key.
            <span data-testid="ris-panel-privacy">{RIS_PANEL_PRIVACY}</span>
            Each search is a request to Google that may be charged to your Google account.
            You will be asked before anything is sent.
            <a href={RIS_COST_HELP_HREF} class={linkClass}>{RIS_COST_LINK_TEXT}</a>.
          </p>
        {/if}
        {#if status.enhanced && status.configured}
          <p class="mt-1">Searches today: {status.callsToday} of {status.dailyCap}. This month: {status.callsThisMonth}.</p>
        {/if}
      </div>

      {#if phase === 'preflight' || phase === 'searching'}
        <div class="mt-3 flex items-center gap-2" aria-live="polite" aria-busy="true">
          <span
            class="w-3.5 h-3.5 border-2 border-lapis border-t-transparent rounded-full motion-safe:animate-spin flex-shrink-0"
            aria-hidden="true"
          ></span>
          <p class="text-xs text-flint-dark dark:text-flint-light">
            {phase === 'preflight' ? 'Reading the file...' : 'Searching with Google...'}
          </p>
        </div>
      {/if}

      {#if errorText}
        <p class="mt-3 text-xs text-cinnabar-dark dark:text-cinnabar-light" role="alert" data-testid="ris-error">
          {errorText}
        </p>
      {/if}

      {#if searchResult && grouped}
        <div class="mt-3" aria-live="polite" data-testid="ris-results">
          <p class="text-sm font-medium text-obsidian dark:text-quartz">{risCountLine(searchResult)}</p>
          <p class="text-xs text-flint-dark dark:text-flint-light mt-1 leading-relaxed max-w-prose" data-testid="ris-sent-line">
            {risSentLine(searchResult.metadataRemoved)}
          </p>
          <p class="text-xs text-flint-dark dark:text-flint-light mt-1 leading-relaxed max-w-prose">
            {RIS_RESULTS_CAVEAT}
          </p>
          {#each RIS_GROUPS as group (group.kind)}
            {#if grouped[group.kind].length > 0}
              <h3 class="mt-4 text-xs font-semibold text-obsidian dark:text-quartz">
                {group.heading} ({grouped[group.kind].length})
              </h3>
              <ul class="mt-2 space-y-2" aria-label={group.heading}>
                {#each grouped[group.kind] as match, i (match.pageUrl + i)}
                  {@const safe = safeResultUrl(match.pageUrl)}
                  <li class="px-3 py-2 rounded-lg border border-border-light dark:border-border-dark bg-gray-50 dark:bg-obsidian/40 text-xs leading-relaxed min-w-0">
                    <p class="font-medium text-obsidian dark:text-quartz break-words">{match.domain}</p>
                    {#if match.pageTitle}
                      <p class="text-obsidian/90 dark:text-quartz/90 break-words">{match.pageTitle}</p>
                    {/if}
                    {#if safe}
                      <button
                        type="button"
                        class="text-left break-all {linkClass}"
                        onclick={() => openResultUrl(safe)}
                        title="Opens in your browser"
                      >{match.pageUrl}</button>
                    {:else}
                      <p class="break-all text-flint-dark dark:text-flint-light">{match.pageUrl}</p>
                    {/if}
                    {#if match.imageUrl}
                      <p class="break-all text-flint-dark dark:text-flint-light mt-0.5">
                        Image address: <span class="font-mono">{match.imageUrl}</span>
                      </p>
                    {/if}
                  </li>
                {/each}
              </ul>
            {/if}
          {/each}
          <p class="mt-3 text-xs text-flint-dark dark:text-flint-light leading-relaxed max-w-prose border-t border-border-light dark:border-border-dark/60 pt-3">
            Page addresses open in your browser when you choose them. Nothing on these pages is loaded here.
          </p>
        </div>
      {/if}
    </div>
  </section>
{/if}

{#if phase === 'confirm' && preflight}
  <!-- svelte-ignore a11y_click_events_have_key_events a11y_no_noninteractive_element_interactions -->
  <!-- Backdrop onclick is a redundant pointer convenience; Escape (via focusTrap) and Cancel are the keyboard paths. -->
  <div
    class="fixed inset-0 z-50 bg-black/60 flex items-center justify-center p-4"
    role="dialog"
    aria-modal="true"
    aria-labelledby="ris-dialog-title"
    aria-describedby="ris-dialog-body"
    tabindex="-1"
    use:focusTrap={{ onEscape: cancelDialog }}
    onclick={(e) => { if (e.target === e.currentTarget) cancelDialog(); }}
    data-testid="ris-confirm-dialog"
  >
    <div class="bg-white dark:bg-graphite border border-border-light dark:border-border-dark rounded-xl p-6 w-full max-w-md space-y-4 raised-panel dark:shadow-none">
      <h2 id="ris-dialog-title" class="font-serif text-lg text-obsidian dark:text-quartz">{RIS_DIALOG_TITLE}</h2>
      <div id="ris-dialog-body" class="space-y-3">
        <p class="text-sm font-semibold text-obsidian dark:text-quartz" data-testid="ris-sends-to-google">{RIS_SENDS_TO_GOOGLE}</p>
        <p class="text-sm text-obsidian dark:text-quartz leading-relaxed break-words">
          {risDialogBody(preflight.fileName, formatFileSize(preflight.sizeBytes))}
        </p>
        <div class="rounded-lg border border-lapis/30 bg-lapis/5 dark:bg-lapis/10 px-3 py-2" data-testid="ris-removed-note">
          <p class="text-sm font-medium text-obsidian dark:text-quartz">{RIS_REMOVED_HEADING}</p>
          <p class="text-sm text-obsidian dark:text-quartz leading-relaxed mt-0.5">{RIS_REMOVED_TEXT}</p>
        </div>
      </div>
      <p class="text-sm text-obsidian dark:text-quartz leading-relaxed" data-testid="ris-cost-notice">
        <strong class="font-semibold">This search may cost money.</strong>
        {RIS_COST_TEXT}
        {#if status}{risMonthLine(status.callsThisMonth)}{/if}
        <a href={RIS_COST_HELP_HREF} class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline">{RIS_COST_LINK_TEXT}</a>.
      </p>
      <!-- Cancel comes first in the DOM so focusTrap focuses it by default. -->
      <div class="flex flex-wrap justify-end gap-2 pt-2">
        <button
          type="button"
          class="px-4 py-2 min-h-[44px] text-sm text-flint-dark dark:text-flint-light border border-border-light dark:border-border-dark rounded-lg hover:text-obsidian dark:hover:text-quartz transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis"
          onclick={cancelDialog}
          data-testid="ris-cancel"
        >{RIS_DIALOG_CANCEL}</button>
        <button
          type="button"
          class="px-4 py-2 min-h-[44px] text-sm font-medium bg-lapis text-white rounded-lg hover:bg-lapis-dark transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis"
          onclick={confirmSearch}
          data-testid="ris-confirm"
        >{RIS_DIALOG_CONFIRM}</button>
      </div>
    </div>
  </div>
{/if}
