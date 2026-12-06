<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!--
  One page header for every route (DES-039, W48-17): a left-aligned serif
  title, an optional one-sentence description and an optional right-side
  meta slot (status, counts, a single action).
-->
<script lang="ts">
  import type { Snippet } from 'svelte';

  let {
    title,
    description = undefined,
    id = undefined,
    meta = undefined,
  }: {
    title: string;
    description?: string;
    id?: string;
    meta?: Snippet;
  } = $props();
</script>

<header class="mb-8 flex flex-col sm:flex-row sm:items-end sm:justify-between gap-3">
  <div class="min-w-0">
    <h1 {id} class="font-heading text-2xl sm:text-3xl text-obsidian dark:text-quartz tracking-heading">{title}</h1>
    {#if description}
      <p class="mt-2 text-sm text-flint-dark dark:text-flint-light max-w-prose">{description}</p>
    {/if}
  </div>
  {#if meta}
    <div class="flex-shrink-0 text-sm text-flint-dark dark:text-flint-light">{@render meta()}</div>
  {/if}
</header>
