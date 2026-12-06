<!--
  FindingDetail.svelte (W48-17 P10, design pass item 4)
  ─────────────────────────────────────────────────────────────────────
  One shape for every finding: What was checked, What was found, What it
  means, Limits, Method and version. A closed <details> under the row, so
  the row stays short. Empty parts are not shown. The "What it means"
  lines are the approved set in methodText.ts (CHECK_MEANINGS); they never
  say what the file is.
-->
<script lang="ts">
  import {
    CHECK_MEANINGS,
    CHECK_METHOD,
    DETECTOR_CITATIONS,
    citationText,
    type CheckId,
  } from '$lib/methodText';
  import type { CheckState } from '$lib/scoring';
  import { getContext } from 'svelte';

  /** The page may share one version line for every finding (see FINDING_VERSION_KEY). */
  const versionFromPage = getContext<(() => string | null) | undefined>('finding-version');

  interface Props {
    checkId: CheckId;
    /** The check's state, from checkState(). Picks the "What it means" line. */
    state: CheckState;
    /** What was found, in a sentence. Most rows already show it, so it is optional. */
    found?: string | null;
    /** Extra limits for this result (score caps, shared copy). */
    extraLimits?: string[];
    /** Version line, e.g. "Pipeline 1.3.0, Analysis Engine 1.3.0". */
    version?: string | null;
  }

  const { checkId, state, found = null, extraLimits = [], version: versionProp = null }: Props = $props();
  const version = $derived(versionProp ?? versionFromPage?.() ?? null);

  const meaning = $derived(CHECK_MEANINGS[checkId]);
  const meaningLine = $derived(
    state === 'concern' ? meaning.flagged : state === 'clear' ? meaning.clear : null,
  );
  const limits = $derived([meaning.limits, ...extraLimits].filter(Boolean));
  const method = $derived(CHECK_METHOD[checkId]);
  const citation = $derived(method?.citation ? DETECTOR_CITATIONS[method.citation] : undefined);
</script>

<details class="mt-2 ml-6 group" data-testid="finding-detail-{checkId}">
  <summary
    class="inline-flex items-center gap-1 min-h-[24px] text-xs text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline cursor-pointer
           focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded"
  >What was checked and what it means</summary>
  <dl class="mt-2 space-y-2 text-xs leading-relaxed max-w-prose">
    <div>
      <dt class="font-medium text-obsidian dark:text-quartz">What was checked</dt>
      <dd class="text-text-light dark:text-quartz" data-testid="finding-checked">{meaning.checked}</dd>
    </div>
    {#if found}
      <div>
        <dt class="font-medium text-obsidian dark:text-quartz">What was found</dt>
        <dd class="text-text-light dark:text-quartz" data-testid="finding-found">{found}</dd>
      </div>
    {/if}
    {#if meaningLine}
      <div>
        <dt class="font-medium text-obsidian dark:text-quartz">What it means</dt>
        <dd class="text-text-light dark:text-quartz" data-testid="finding-meaning">{meaningLine}</dd>
      </div>
    {/if}
    {#if limits.length > 0}
      <div>
        <dt class="font-medium text-obsidian dark:text-quartz">Limits</dt>
        {#each limits as line (line)}
          <dd class="text-text-light dark:text-quartz" data-testid="finding-limits">{line}</dd>
        {/each}
      </div>
    {/if}
    {#if method?.method || citation || version}
      <div>
        <dt class="font-medium text-obsidian dark:text-quartz">Method and version</dt>
        {#if method?.method}<dd class="muted-help" data-testid="finding-method">{method.method}</dd>{/if}
        {#if citation}<dd class="muted-help">{citationText(citation)}</dd>{/if}
        {#if version}<dd class="muted-help font-mono" data-testid="finding-version">{version}</dd>{/if}
      </div>
    {/if}
  </dl>
</details>
