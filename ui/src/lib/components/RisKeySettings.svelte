<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!--
  Settings, Reverse image search (B3, v1.3.0).

  The Google Cloud Vision key goes from the password field straight to
  `ris_set_key` and is cleared from the field afterwards, whether or not the
  save worked. It is never shown, stored or logged here; the backend keeps it
  in the operating system's key store and only ever reports whether one is saved.
-->
<script lang="ts">
  import { onMount } from 'svelte';
  import { risDeleteKey, risGetStatus, risSetKey } from '$lib/api';
  import type { NetworkMode, RisStatus } from '$lib/types';
  import ContextualHelpLink from '$lib/components/ContextualHelpLink.svelte';
  import { RIS_KEYSTORE_TEXT, RIS_COST_TEXT, RIS_COST_LINK_TEXT, RIS_COST_HELP_HREF, risErrorTextFrom } from '$lib/ris';

  interface Props {
    /** The page's current network mode, so the status refreshes when it changes. */
    networkMode?: NetworkMode;
  }

  let { networkMode }: Props = $props();

  let status = $state<RisStatus | null>(null);
  let loadFailed = $state(false);
  let keyInput = $state('');
  let saving = $state(false);
  let confirmRemove = $state(false);
  let removing = $state(false);
  let feedback = $state<{ ok: boolean; text: string } | null>(null);

  async function refresh() {
    try {
      status = await risGetStatus();
      loadFailed = false;
    } catch {
      loadFailed = true;
    }
  }

  onMount(() => {
    void refresh();
  });

  // Network mode is switched in the section below; reflect it here.
  let lastMode: NetworkMode | undefined = undefined;
  $effect(() => {
    const m = networkMode;
    if (lastMode !== undefined && m !== lastMode) void refresh();
    lastMode = m;
  });

  async function handleSave(e: SubmitEvent) {
    e.preventDefault();
    if (saving || !keyInput.trim()) return;
    saving = true;
    feedback = null;
    const replacing = !!status?.configured;
    try {
      status = await risSetKey(keyInput.trim());
      feedback = { ok: true, text: replacing ? 'Key replaced.' : 'Key saved.' };
    } catch (err) {
      feedback = { ok: false, text: risErrorTextFrom(err) };
    } finally {
      keyInput = '';
      saving = false;
    }
  }

  async function handleRemove() {
    if (removing) return;
    removing = true;
    feedback = null;
    try {
      status = await risDeleteKey();
      feedback = { ok: true, text: 'Key removed.' };
    } catch (err) {
      feedback = { ok: false, text: risErrorTextFrom(err) };
    } finally {
      confirmRemove = false;
      removing = false;
    }
  }

  const btnPrimary =
    'px-4 py-2 min-h-[44px] text-sm font-medium rounded bg-lapis text-white hover:bg-lapis-dark transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-graphite disabled:opacity-50 disabled:cursor-not-allowed';
  const btnDanger =
    'px-4 py-2 min-h-[44px] text-sm font-medium rounded border border-cinnabar/50 text-cinnabar-dark dark:text-cinnabar-light hover:bg-cinnabar/10 transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-cinnabar disabled:opacity-50 disabled:cursor-not-allowed';
  const btnQuiet =
    'px-4 py-2 min-h-[44px] text-sm rounded border border-border-light dark:border-border-dark text-flint-dark dark:text-flint-light hover:text-text-light dark:hover:text-quartz transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis';
</script>

<section
  id="reverse-image-search"
  class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-6"
  aria-labelledby="ris-settings-heading"
  data-testid="ris-settings"
>
  <div class="flex items-center gap-1.5 mb-1">
    <h2 id="ris-settings-heading" class="text-lg font-heading text-text-light dark:text-quartz">Reverse image search</h2>
    <ContextualHelpLink href="/help/settings#reverse-image-search" label="Learn about reverse image search" />
  </div>
  <p class="text-xs muted-help mb-4 leading-relaxed">
    On the Verify page, you can look for other pages on the web that show an image, using Google Cloud Vision
    with your own API key. It works only in Enhanced mode, and asks you before each search. Each search sends
    the image to Google under your account. Your key is kept in your operating system's key store, not in
    Jura Trace's files, and is never shown again after you save it.
  </p>
  <p class="text-xs text-text-light dark:text-quartz mb-4 leading-relaxed" data-testid="ris-settings-cost">
    <strong class="font-semibold">Searches may cost money.</strong>
    {RIS_COST_TEXT}
    <a href={RIS_COST_HELP_HREF} class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline">{RIS_COST_LINK_TEXT}</a>.
  </p>

  {#if loadFailed}
    <p class="text-xs muted-help">Reverse image search settings could not be loaded. Restart Jura Trace and try again.</p>
  {:else if status}
    <div class="flex flex-wrap items-center gap-x-4 gap-y-1 mb-4 text-xs" aria-live="polite">
      <span>
        <span class="font-medium text-text-light dark:text-quartz">Google Cloud Vision key:</span>
        <span
          class={status.configured ? 'text-malachite-dark dark:text-malachite-light' : 'text-flint-dark dark:text-flint-light'}
          data-testid="ris-key-state"
        >{status.configured ? 'Key saved' : 'No key'}</span>
      </span>
      <span class="text-flint-dark dark:text-flint-light" data-testid="ris-calls-today">
        Searches today: {status.callsToday} of {status.dailyCap}. This month: {status.callsThisMonth}.
      </span>
    </div>

    {#if !status.enhanced}
      <p class="text-xs muted-help mb-4">
        Searching also needs Enhanced mode, in Network Access below. You can save a key in either mode.
      </p>
    {/if}

    {#if !status.keystoreAvailable}
      <p class="text-xs px-3 py-2 rounded border border-amber/30 bg-amber/5 text-amber-dark dark:text-amber-light mb-4" data-testid="ris-no-keystore">
        {RIS_KEYSTORE_TEXT}
      </p>
    {:else}
      <form class="flex flex-wrap items-end gap-2 mb-3" onsubmit={handleSave}>
        <div class="flex-1 min-w-[16rem]">
          <label for="ris-key-input" class="block text-xs muted-help mb-1">
            {status.configured ? 'New Google Cloud Vision API key' : 'Google Cloud Vision API key'}
          </label>
          <input
            id="ris-key-input"
            type="password"
            bind:value={keyInput}
            autocomplete="off"
            autocapitalize="off"
            spellcheck="false"
            disabled={saving}
            class="w-full bg-gray-50 dark:bg-obsidian border border-border-light dark:border-border-dark rounded px-3 py-2 min-h-[44px] text-sm font-mono text-text-light dark:text-quartz focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis"
          />
        </div>
        <button type="submit" class={btnPrimary} disabled={saving || !keyInput.trim()} aria-busy={saving}>
          {saving ? 'Saving...' : status.configured ? 'Replace key' : 'Save key'}
        </button>
      </form>

      {#if status.configured}
        {#if confirmRemove}
          <div class="flex flex-wrap items-center gap-2 mb-3" role="group" aria-label="Confirm removing the key">
            <p class="text-xs text-text-light dark:text-quartz">
              Remove the saved key? Reverse image search stops until you add a key again.
            </p>
            <button type="button" class={btnDanger} onclick={handleRemove} disabled={removing}>
              {removing ? 'Removing...' : 'Remove key'}
            </button>
            <button type="button" class={btnQuiet} onclick={() => { confirmRemove = false; }}>Cancel</button>
          </div>
        {:else}
          <button type="button" class="{btnDanger} mb-3" onclick={() => { confirmRemove = true; feedback = null; }}>
            Remove key
          </button>
        {/if}
      {/if}
    {/if}

    {#if feedback}
      <p
        class="mb-3 text-sm px-3 py-2 rounded border
               {feedback.ok
                 ? 'text-malachite-dark dark:text-malachite-light border-malachite/20 bg-malachite/5'
                 : 'text-cinnabar-dark dark:text-cinnabar-light border-cinnabar/20 bg-cinnabar/5'}"
        role="status"
        aria-live="polite"
        data-testid="ris-settings-feedback"
      >{feedback.text}</p>
    {/if}

    <details class="text-xs muted-help">
      <summary class="cursor-pointer text-lapis dark:text-lapis-light min-h-[44px] flex items-center focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        How to get a key
      </summary>
      <ol class="list-decimal pl-5 space-y-1 mt-1 leading-relaxed">
        <li>Sign in to the Google Cloud console (console.cloud.google.com) and choose or create a project.</li>
        <li>Turn on the Cloud Vision API for that project. Google asks for billing details, and may charge your account for searches.</li>
        <li>Under APIs and Services, Credentials, create an API key. Restrict it to the Cloud Vision API.</li>
        <li>Paste the key above and save it.</li>
      </ol>
      <p class="mt-2 leading-relaxed">
        Jura Trace allows {status.dailyCap} searches a day, and Google accepts images up to
        {Math.round(status.maxImageBytes / (1024 * 1024))} MB.
      </p>
    </details>
  {/if}
</section>
