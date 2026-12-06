<!--
  NetworkActivityCard.svelte (W48-17 P14, design pass item 7)
  ─────────────────────────────────────────────────────────────────────
  Settings, Privacy and network: every connection the app made to the
  internet, newest first, from the network_events table (P13). Host names
  and codes only; the words come from lib/networkActivity.ts (approved
  section 7). A globe marks rows that only happen in Enhanced mode.
-->
<script lang="ts">
  import { onMount } from 'svelte';
  import Card from './ui/Card.svelte';
  import Button from './ui/Button.svelte';
  import { clearNetworkEvents, listNetworkEvents, type NetworkEvent } from '$lib/api';
  import { triggerDownload } from '$lib/blob';
  import { focusTrap } from '$lib/actions/focusTrap';
  import {
    CLEAR_LIST_BUTTON,
    CLEAR_LIST_CANCEL,
    CLEAR_LIST_CONFIRM,
    CLEAR_LIST_TEXT,
    CLEAR_LIST_TITLE,
    NETWORK_ACTIVITY_EMPTY,
    NETWORK_ACTIVITY_HEADING,
    NETWORK_ACTIVITY_INTRO,
    NETWORK_ACTIVITY_NOTE,
    PURPOSES,
    PURPOSE_LABEL,
    enhancedOnly,
    networkEventsCsv,
    outcomeLabel,
    purposeLabel,
    sentSentence,
    startedByLabel,
  } from '$lib/networkActivity';

  const PAGE = 50;

  let rows = $state<NetworkEvent[]>([]);
  let purpose = $state<string>('');
  let hasMore = $state(false);
  let loading = $state(false);
  let error = $state<string | null>(null);
  let confirmOpen = $state(false);
  let clearing = $state(false);

  async function load(reset: boolean) {
    loading = true;
    error = null;
    try {
      const offset = reset ? 0 : rows.length;
      const page = await listNetworkEvents(PAGE, offset, purpose || null);
      rows = reset ? page : [...rows, ...page];
      hasMore = page.length === PAGE;
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      loading = false;
    }
  }

  onMount(() => {
    void load(true);
  });

  function formatWhen(iso: string): string {
    const d = new Date(iso);
    if (Number.isNaN(d.getTime())) return iso;
    return d.toLocaleString('en-GB', { day: 'numeric', month: 'short', year: 'numeric', hour: '2-digit', minute: '2-digit' });
  }

  async function saveCsv() {
    // Every row for the filter, not only the page shown.
    const all: NetworkEvent[] = [];
    for (;;) {
      const page = await listNetworkEvents(1000, all.length, purpose || null);
      all.push(...page);
      if (page.length < 1000) break;
    }
    const blob = new Blob([networkEventsCsv(all)], { type: 'text/csv;charset=utf-8;' });
    await triggerDownload(blob, `jura_network_activity_${new Date().toISOString().slice(0, 10)}.csv`);
  }

  async function confirmClear() {
    clearing = true;
    try {
      await clearNetworkEvents();
      rows = [];
      hasMore = false;
      confirmOpen = false;
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      clearing = false;
    }
  }
</script>

<Card id="network-activity" class="scroll-mt-24" aria-labelledby="network-activity-heading" data-testid="network-activity">
  <h3 id="network-activity-heading" class="font-heading text-xl text-text-light dark:text-quartz mb-1">{NETWORK_ACTIVITY_HEADING}</h3>
  <p class="text-xs muted-help mb-4 max-w-prose">{NETWORK_ACTIVITY_INTRO}</p>

  <div class="flex flex-col sm:flex-row sm:items-end gap-3 mb-4">
    <label class="text-xs text-text-light dark:text-quartz flex flex-col gap-1">
      What for
      <select
        bind:value={purpose}
        onchange={() => void load(true)}
        class="min-h-[44px] px-3 text-sm rounded border border-border-light dark:border-border-dark bg-white dark:bg-graphite text-text-light dark:text-quartz
               focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis"
        data-testid="network-activity-filter"
      >
        <option value="">All</option>
        {#each PURPOSES as p (p)}
          <option value={p}>{PURPOSE_LABEL[p]}</option>
        {/each}
      </select>
    </label>
    <div class="flex gap-2 sm:ml-auto">
      {#if rows.length > 0}
        <Button onclick={() => void saveCsv()}>Save as CSV</Button>
        <Button variant="danger" onclick={() => (confirmOpen = true)}>{CLEAR_LIST_BUTTON}</Button>
      {/if}
    </div>
  </div>

  {#if error}
    <p class="text-xs text-cinnabar-dark dark:text-cinnabar-light mb-3" role="alert">{error}</p>
  {/if}

  {#if rows.length === 0 && !loading}
    <p class="text-sm text-flint-dark dark:text-flint-light" data-testid="network-activity-empty">{NETWORK_ACTIVITY_EMPTY}</p>
  {:else}
    <div class="overflow-x-auto">
      <table class="w-full text-xs text-left" data-testid="network-activity-table">
        <thead class="text-flint-dark dark:text-flint-light">
          <tr>
            <th scope="col" class="py-2 pr-3 font-medium">Time</th>
            <th scope="col" class="py-2 pr-3 font-medium">What for</th>
            <th scope="col" class="py-2 pr-3 font-medium">Site</th>
            <th scope="col" class="py-2 pr-3 font-medium">What was sent</th>
            <th scope="col" class="py-2 pr-3 font-medium">Started by</th>
            <th scope="col" class="py-2 font-medium">Result</th>
          </tr>
        </thead>
        <tbody class="divide-y divide-border-light dark:divide-border-dark text-text-light dark:text-quartz">
          {#each rows as e (e.id)}
            <tr data-testid="network-activity-row">
              <td class="py-2 pr-3 whitespace-nowrap tabular-nums lining-nums"><time datetime={e.at}>{formatWhen(e.at)}</time></td>
              <td class="py-2 pr-3">
                <span class="inline-flex items-center gap-1">
                  {#if enhancedOnly(e)}
                    <svg class="w-3.5 h-3.5 text-flint-dark dark:text-flint-light" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" role="img" aria-label="Enhanced mode" data-testid="network-activity-globe">
                      <circle cx="12" cy="12" r="9" /><path d="M3 12h18M12 3c2.5 2.5 3.5 5.5 3.5 9s-1 6.5-3.5 9c-2.5-2.5-3.5-5.5-3.5-9s1-6.5 3.5-9z" />
                    </svg>
                  {/if}
                  {purposeLabel(e.purpose)}
                </span>
              </td>
              <td class="py-2 pr-3 font-mono break-all">{e.host}</td>
              <td class="py-2 pr-3 max-w-md">{sentSentence(e)}</td>
              <td class="py-2 pr-3">{startedByLabel(e.startedBy)}</td>
              <td class="py-2">{outcomeLabel(e)}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
    {#if hasMore}
      <div class="mt-4">
        <Button onclick={() => void load(false)} disabled={loading}>{loading ? 'Loading…' : 'Show more'}</Button>
      </div>
    {/if}
  {/if}

  <p class="mt-4 text-xs muted-help max-w-prose">{NETWORK_ACTIVITY_NOTE}</p>
</Card>

{#if confirmOpen}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- Backdrop onclick is a pointer convenience; Escape (focusTrap) and Cancel are the keyboard paths. -->
  <div
    class="fixed inset-0 z-50 flex items-center justify-center bg-obsidian/70 backdrop-blur-sm px-4"
    role="alertdialog"
    aria-modal="true"
    aria-labelledby="clear-network-heading"
    aria-describedby="clear-network-body"
    tabindex="-1"
    use:focusTrap={{ onEscape: () => { if (!clearing) confirmOpen = false; } }}
    onclick={() => { if (!clearing) confirmOpen = false; }}
  >
    <!-- svelte-ignore a11y_click_events_have_key_events -->
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <div
      class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark max-w-md w-full p-6 shadow-2xl"
      onclick={(ev) => ev.stopPropagation()}
      role="document"
    >
      <h3 id="clear-network-heading" class="font-heading text-xl text-text-light dark:text-quartz mb-2">{CLEAR_LIST_TITLE}</h3>
      <p id="clear-network-body" class="text-sm text-flint-dark dark:text-flint-light leading-relaxed mb-5">{CLEAR_LIST_TEXT}</p>
      <div class="flex justify-end gap-2">
        <Button onclick={() => (confirmOpen = false)} disabled={clearing}>{CLEAR_LIST_CANCEL}</Button>
        <Button variant="danger" onclick={() => void confirmClear()} disabled={clearing}>{CLEAR_LIST_CONFIRM}</Button>
      </div>
    </div>
  </div>
{/if}
