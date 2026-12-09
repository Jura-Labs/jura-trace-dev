<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!--
  One card surface (DES-048, W48-17): white or graphite, one border, one
  radius, and in light mode a small shadow so it stands off the page. Use plain spacing inside it, not earth lines (DES-051).
-->
<script lang="ts">
  import type { Snippet } from 'svelte';

  let {
    as = 'section',
    padded = true,
    class: extra = '',
    children,
    ...rest
  }: {
    as?: 'section' | 'div' | 'article' | 'aside' | 'li';
    padded?: boolean;
    class?: string;
    children: Snippet;
    [key: string]: unknown;
  } = $props();

  const cls = $derived(
    `bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark shadow-sm dark:shadow-none ${padded ? 'p-5 sm:p-6' : ''} ${extra}`.trim()
  );
</script>

<svelte:element this={as} class={cls} {...rest}>{@render children()}</svelte:element>
