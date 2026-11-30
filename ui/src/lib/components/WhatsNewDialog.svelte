<script lang="ts">
  // SPDX-License-Identifier: AGPL-3.0-or-later
  //
  // "What's new" screen for v1.3 (W48-17). Shown once after updating; the
  // gate and the "seen" flag live in $lib/userGroup. This component only
  // renders and reports which button was pressed.
  import { onMount, onDestroy } from 'svelte';
  import {
    WHATS_NEW_HEADING,
    USER_GROUP_INVITATION,
    USER_GROUP_LINK_LABEL,
    WHATS_NEW_CLOSE_LABEL,
  } from '$lib/userGroup';

  interface Props {
    onClose: () => void;
    onJoin: () => void;
  }

  const { onClose, onJoin }: Props = $props();

  let dialogEl: HTMLElement | null = $state(null);
  let joinEl: HTMLButtonElement | null = $state(null);
  let previouslyFocused: HTMLElement | null = null;

  function handleKeydown(event: KeyboardEvent) {
    if (event.key === 'Escape') {
      event.preventDefault();
      onClose();
      return;
    }
    // Keep Tab inside the dialog.
    if (event.key !== 'Tab' || !dialogEl) return;
    const focusable = Array.from(dialogEl.querySelectorAll<HTMLElement>('button'));
    if (focusable.length === 0) return;
    const first = focusable[0];
    const last = focusable[focusable.length - 1];
    if (event.shiftKey && document.activeElement === first) {
      event.preventDefault();
      last.focus();
    } else if (!event.shiftKey && document.activeElement === last) {
      event.preventDefault();
      first.focus();
    }
  }

  onMount(() => {
    previouslyFocused = document.activeElement as HTMLElement | null;
    joinEl?.focus();
  });

  onDestroy(() => {
    previouslyFocused?.focus();
  });
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div
  class="fixed inset-0 z-50 flex items-center justify-center backdrop-blur-sm"
  style="background: rgba(30,33,40,0.85);"
  role="dialog"
  aria-modal="true"
  aria-labelledby="whats-new-heading"
  aria-describedby="whats-new-body"
  tabindex="-1"
  bind:this={dialogEl}
  onkeydown={handleKeydown}
>
  <div
    class="relative w-full max-w-md mx-4 rounded-xl px-8 pt-8 pb-6"
    style="background: #272B34; border: 1px solid rgba(122,119,112,0.2);"
  >
    <h2
      id="whats-new-heading"
      class="font-heading text-xl font-semibold text-quartz leading-tight mb-4"
      style="letter-spacing: -0.01em;"
    >
      {WHATS_NEW_HEADING}
    </h2>

    <p id="whats-new-body" class="text-sm text-quartz leading-relaxed mb-6">
      {USER_GROUP_INVITATION}
    </p>

    <div class="flex flex-col sm:flex-row gap-3">
      <button
        type="button"
        bind:this={joinEl}
        onclick={onJoin}
        class="inline-flex items-center justify-center px-5 py-2.5 min-h-[44px] rounded bg-lapis hover:bg-lapis-dark text-white text-sm font-medium transition-colors
               focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-graphite"
      >
        {USER_GROUP_LINK_LABEL}
        <span class="sr-only">(opens in your browser)</span>
      </button>
      <button
        type="button"
        onclick={onClose}
        class="inline-flex items-center justify-center px-5 py-2.5 min-h-[44px] rounded border border-[rgba(122,119,112,0.3)] text-flint-light hover:text-quartz text-sm transition-colors
               focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-graphite"
      >
        {WHATS_NEW_CLOSE_LABEL}
      </button>
    </div>
  </div>
</div>
