<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!--
  Pages for a long list (W48-17): Previous, "Page 2 of 7", Next and rows per
  page (10, 20 or 50). Used by History, the Check batch table and the Protect
  library. Shown once there is more than the smallest page holds.

  The list keeps its own "Showing 11 to 20 of 64" line (paging.ts
  showingLine) in a polite live region next to the rows, so it can share
  that line with an empty-list sentence.

    page   the page the buttons act from
    shown  the page the rows on screen belong to (History loads a page
           at a time, so `page` can run ahead); defaults to `page`
-->
<script lang="ts">
  import { tick } from 'svelte';
  import Button from '$lib/components/ui/Button.svelte';
  import { PAGE_SIZES, pageCount, pageLine } from '$lib/paging';

  let {
    page,
    shown = undefined,
    total,
    size,
    label,
    testid,
    sizeId,
    onpage,
    onsize,
    status = $bindable(null),
  }: {
    page: number;
    shown?: number;
    total: number;
    size: number;
    /** The nav landmark's name, e.g. "Activity pages". */
    label: string;
    /** data-testid prefix: `<testid>-pager` on the nav, `<testid>-page` on the page line. */
    testid: string;
    /** id for the rows per page select. */
    sizeId: string;
    onpage: (page: number) => void | Promise<void>;
    onsize: (size: number) => void;
    /** The page line, for a caller that moves focus to it. */
    status?: HTMLElement | null;
  } = $props();

  const lastPage = $derived(pageCount(total, size));

  const FIELD =
    'h-10 rounded-md border border-flint bg-transparent dark:bg-graphite px-3 text-sm text-text-light dark:text-quartz ' +
    'focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-1 ' +
    'focus-visible:ring-offset-white dark:focus-visible:ring-offset-graphite dark:[color-scheme:dark]';

  async function go(next: number) {
    const target = Math.min(lastPage, Math.max(1, next));
    if (target === page) return;
    await onpage(target);
    await tick();
    // At either end the button just pressed is disabled and loses focus;
    // keep the keyboard's place on the page line.
    const active = document.activeElement;
    if (active === null || active === document.body || (active as HTMLButtonElement).disabled) status?.focus();
  }
</script>

{#if total > PAGE_SIZES[0]}
  <nav class="mt-6 flex flex-wrap items-center gap-x-6 gap-y-3" aria-label={label} data-testid="{testid}-pager">
    <div class="flex items-center gap-3">
      <Button onclick={() => go(page - 1)} disabled={page <= 1} aria-label="Previous page">
        Previous
      </Button>
      <span
        bind:this={status}
        tabindex="-1"
        aria-current="page"
        class="text-sm text-text-light dark:text-quartz tabular-nums lining-nums rounded focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis"
        data-testid="{testid}-page"
      >{pageLine(shown ?? page, total, size)}</span>
      <Button onclick={() => go(page + 1)} disabled={page >= lastPage} aria-label="Next page">
        Next
      </Button>
    </div>
    <div class="flex items-center gap-2">
      <label for={sizeId} class="text-xs muted-help">Rows per page</label>
      <select
        id={sizeId}
        value={size}
        onchange={(e) => onsize(Number(e.currentTarget.value))}
        class={FIELD}
      >
        {#each PAGE_SIZES as option (option)}
          <option value={option}>{option}</option>
        {/each}
      </select>
    </div>
  </nav>
{/if}
