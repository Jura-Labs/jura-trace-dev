<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!--
  One banner (DES-023, DES-048, W48-17). Colour follows principle 1:
    info      neutral surface, lapis rule: an expected state or a tip
    review    amber rule: something needs the reader's review
    degraded  amber rule: a service is down or running with less
    error     neutral surface, cinnabar rule and icon: something failed
  Errors announce themselves (role="alert"); the others are a status.
-->
<script lang="ts">
  import type { Snippet } from 'svelte';

  type Tone = 'info' | 'review' | 'degraded' | 'error';

  let {
    tone = 'info',
    title = undefined,
    dismissLabel = undefined,
    ondismiss = undefined,
    class: extra = '',
    children,
    actions = undefined,
    ...rest
  }: {
    tone?: Tone;
    title?: string;
    /** Give with ondismiss to show a close button, e.g. "Hide this note". */
    dismissLabel?: string;
    ondismiss?: () => void;
    class?: string;
    children: Snippet;
    actions?: Snippet;
    [key: string]: unknown;
  } = $props();

  const rule: Record<Tone, string> = {
    info: 'border-l-lapis dark:border-l-lapis-light',
    review: 'border-l-amber',
    degraded: 'border-l-amber',
    error: 'border-l-cinnabar dark:border-l-cinnabar-light',
  };
  const icon: Record<Tone, string> = {
    info: 'text-lapis dark:text-lapis-light',
    review: 'text-amber-dark dark:text-amber-light',
    degraded: 'text-amber-dark dark:text-amber-light',
    error: 'text-cinnabar-dark dark:text-cinnabar-light',
  };
</script>

<div
  role={tone === 'error' ? 'alert' : 'status'}
  class="flex items-start gap-3 rounded-r border border-border-light dark:border-border-dark border-l-4 {rule[tone]} bg-white dark:bg-graphite px-4 py-3 {extra}"
  {...rest}
>
  <svg class="w-4 h-4 mt-0.5 flex-shrink-0 {icon[tone]}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
    {#if tone === 'error'}
      <circle cx="12" cy="12" r="10" /><line x1="15" y1="9" x2="9" y2="15" /><line x1="9" y1="9" x2="15" y2="15" />
    {:else if tone === 'info'}
      <circle cx="12" cy="12" r="10" /><line x1="12" y1="16" x2="12" y2="12" /><line x1="12" y1="8" x2="12.01" y2="8" />
    {:else}
      <path d="M10.29 3.86L1.82 18a2 2 0 001.71 3h16.94a2 2 0 001.71-3L13.71 3.86a2 2 0 00-3.42 0z" /><line x1="12" y1="9" x2="12" y2="13" /><line x1="12" y1="17" x2="12.01" y2="17" />
    {/if}
  </svg>
  <div class="flex-1 min-w-0 text-sm text-text-light dark:text-quartz">
    {#if title}<p class="font-medium mb-0.5">{title}</p>{/if}
    <div class="text-flint-dark dark:text-flint-light leading-relaxed">{@render children()}</div>
    {#if actions}<div class="mt-2 flex flex-wrap gap-2">{@render actions()}</div>{/if}
  </div>
  {#if ondismiss && dismissLabel}
    <button
      type="button"
      onclick={ondismiss}
      aria-label={dismissLabel}
      class="flex-shrink-0 -mr-2 -my-1 min-w-[44px] min-h-[44px] inline-flex items-center justify-center rounded text-flint-dark dark:text-flint-light hover:text-obsidian dark:hover:text-quartz focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis"
    >
      <svg class="w-4 h-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><line x1="18" y1="6" x2="6" y2="18" /><line x1="6" y1="6" x2="18" y2="18" /></svg>
    </button>
  {/if}
</div>
