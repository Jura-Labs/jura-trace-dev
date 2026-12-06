<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!--
  Status badge (DES-040, W48-17). Pills are only for status badges and
  filter chips. Tone follows principle 1: green means nothing was flagged,
  amber needs review, red is a concern, grey is not known, lapis is info.
-->
<script lang="ts">
  import type { Snippet } from 'svelte';

  type Tone = 'neutral' | 'clear' | 'review' | 'concern' | 'info';

  let {
    tone = 'neutral',
    class: extra = '',
    children,
    ...rest
  }: { tone?: Tone; class?: string; children: Snippet; [key: string]: unknown } = $props();

  const tones: Record<Tone, string> = {
    neutral: 'bg-gray-100 dark:bg-graphite-light text-flint-dark dark:text-flint-light border-border-light dark:border-border-dark',
    clear: 'bg-malachite/10 text-malachite-dark dark:text-malachite-light border-malachite/30',
    review: 'bg-amber/10 text-amber-dark dark:text-amber-light border-amber/30',
    concern: 'bg-cinnabar/10 text-cinnabar-dark dark:text-cinnabar-light border-cinnabar/30',
    info: 'bg-lapis/10 text-lapis dark:text-lapis-light border-lapis/30',
  };
</script>

<span class="inline-flex items-center gap-1 px-2 py-0.5 rounded-full border text-xs font-medium {tones[tone]} {extra}" {...rest}>
  {@render children()}
</span>
