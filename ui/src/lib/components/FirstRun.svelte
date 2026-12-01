<script lang="ts">
  // SPDX-License-Identifier: AGPL-3.0-or-later
  //
  // The one first-run screen (BL-UX-006). Replaces the three-slide welcome
  // and the two-step setup wizard: what Jura Trace does in two sentences,
  // the network mode choice (the one first-run decision with a privacy
  // consequence), and a button that checks a practice image.
  import { onMount, onDestroy, tick } from 'svelte';
  import { getNetworkMode, setNetworkMode } from '$lib/api';
  import type { NetworkMode } from '$lib/types';

  interface Props {
    onComplete: (choice: 'sample' | 'own') => void;
  }
  const { onComplete }: Props = $props();

  let mode = $state<NetworkMode>('enhanced');
  let saving = $state(false);
  let dialogEl: HTMLElement | null = $state(null);
  let primaryEl: HTMLButtonElement | null = $state(null);
  let previouslyFocused: HTMLElement | null = null;

  onMount(async () => {
    previouslyFocused = document.activeElement as HTMLElement | null;
    try {
      mode = await getNetworkMode();
    } catch {
      // Browser dev mode: keep the default.
    }
    await tick();
    primaryEl?.focus();
  });

  onDestroy(() => previouslyFocused?.focus());

  async function finish(choice: 'sample' | 'own') {
    saving = true;
    try {
      await setNetworkMode(mode);
    } catch {
      // The choice can still be made in Settings; do not block first use.
    }
    saving = false;
    onComplete(choice);
  }

  function handleKeydown(e: KeyboardEvent) {
    if (e.key !== 'Tab' || !dialogEl) return;
    const focusable = dialogEl.querySelectorAll<HTMLElement>(
      'button:not([disabled]), input:not([disabled]), a[href]'
    );
    if (focusable.length === 0) return;
    const first = focusable[0];
    const last = focusable[focusable.length - 1];
    if (e.shiftKey && document.activeElement === first) {
      e.preventDefault();
      last.focus();
    } else if (!e.shiftKey && document.activeElement === last) {
      e.preventDefault();
      first.focus();
    }
  }

  const options: { value: NetworkMode; title: string; body: string }[] = [
    {
      value: 'enhanced',
      title: 'Allow online features',
      body: 'Jura Trace checks for updates once a day and can look up historical weather for a photo.',
    },
    {
      value: 'standard',
      title: 'Stay offline',
      body: 'No automatic update check and no weather lookup. You can check for updates by hand.',
    },
  ];
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div
  class="fixed inset-0 z-50 flex items-center justify-center backdrop-blur-sm"
  style="background: rgba(30,33,40,0.95);"
  role="dialog"
  aria-modal="true"
  aria-labelledby="first-run-heading"
  tabindex="-1"
  bind:this={dialogEl}
  onkeydown={handleKeydown}
  data-testid="first-run"
>
  <div
    class="relative w-full max-w-lg mx-4 rounded-xl overflow-hidden px-8 pt-10 pb-8"
    style="background: #272B34; border: 1px solid rgba(122,119,112,0.2);"
  >
    <p class="text-xs font-medium text-lapis-light uppercase tracking-widest mb-4">
      Welcome to Jura Trace
    </p>
    <h2
      id="first-run-heading"
      class="font-heading text-2xl font-semibold text-quartz leading-tight mb-4"
      style="letter-spacing: -0.01em;"
    >
      Check a photo on your own computer
    </h2>
    <p class="text-sm text-quartz leading-relaxed mb-6">
      Jura Trace reads a photo's Content Credentials and looks for signs of editing and AI
      generation. It shows you the evidence and leaves the decision to you, and your files are
      checked on this computer, not uploaded.
    </p>

    <fieldset class="mb-6">
      <legend class="text-sm font-medium text-quartz mb-2.5">Online features</legend>
      <div class="flex flex-col gap-2">
        {#each options as opt (opt.value)}
          <label
            class="flex items-start gap-3 rounded-lg border px-3 py-2.5 cursor-pointer
                   {mode === opt.value ? 'border-lapis bg-lapis/10' : 'border-[rgba(122,119,112,0.3)]'}"
          >
            <input
              type="radio"
              name="first-run-network"
              value={opt.value}
              bind:group={mode}
              class="mt-1 accent-lapis"
            />
            <span>
              <span class="block text-sm text-quartz">{opt.title}</span>
              <span class="block text-xs text-flint-light leading-relaxed">{opt.body}</span>
            </span>
          </label>
        {/each}
      </div>
      <p class="text-xs text-flint-light mt-2">You can change this at any time in Settings.</p>
    </fieldset>

    <div class="flex flex-col sm:flex-row gap-2">
      <button
        bind:this={primaryEl}
        type="button"
        disabled={saving}
        onclick={() => finish('sample')}
        class="flex-1 min-h-[44px] px-4 rounded-lg bg-lapis text-white text-sm font-medium
               hover:bg-lapis-dark disabled:opacity-50
               focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis
               focus-visible:ring-offset-2 focus-visible:ring-offset-graphite"
        data-testid="first-run-sample"
      >
        Try a sample image
      </button>
      <button
        type="button"
        disabled={saving}
        onclick={() => finish('own')}
        class="flex-1 min-h-[44px] px-4 rounded-lg border border-[rgba(122,119,112,0.4)] text-quartz text-sm
               hover:border-lapis/60 disabled:opacity-50
               focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis
               focus-visible:ring-offset-2 focus-visible:ring-offset-graphite"
        data-testid="first-run-own"
      >
        Start with my own file
      </button>
    </div>
  </div>
</div>
