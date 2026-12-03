<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Filter chip (DES-040, W48-17): a toggle button shaped as a pill. -->
<script lang="ts">
  import type { Snippet } from 'svelte';

  let {
    pressed = false,
    onclick,
    children,
    ...rest
  }: { pressed?: boolean; onclick: () => void; children: Snippet; [key: string]: unknown } = $props();
</script>

<button
  type="button"
  aria-pressed={pressed}
  {onclick}
  class="inline-flex items-center min-h-[32px] px-3 rounded-full border text-xs font-medium transition-colors
         focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis
         {pressed
           ? 'bg-lapis/10 border-lapis text-lapis dark:border-lapis-light dark:text-lapis-light'
           : 'border-border-light dark:border-border-dark text-flint-dark dark:text-flint-light hover:border-lapis hover:text-lapis dark:hover:border-lapis-light dark:hover:text-lapis-light'}"
  {...rest}
>
  {@render children()}
</button>
