<script lang="ts">
  // ── SignalAgreement ─────────────────────────────────────────────────────
  // Per-detector summary table showing the result of each analysis layer
  // at a glance. Highlights disagreements between detectors.
  // Designed to give analysts a quick cross-signal overview.

  import type { VerificationResult } from '$lib/types';
  import { DETECTOR_ID_LABELS } from '$lib/detectorLabels';
  import { forensicScoreClass } from '$lib/scoring';

  // ── Props ───────────────────────────────────────────────────────────────

  interface Props {
    result: VerificationResult;
    /**
     * 'table' (default): the full per-check table, shown in "How was this
     * analysed?". 'summary': one neutral line above the three cards
     * (DES-018, W48-17).
     */
    variant?: 'table' | 'summary';
  }

  const { result, variant = 'table' }: Props = $props();

  // ── Types ───────────────────────────────────────────────────────────────

  type SignalOutcome = 'clean' | 'concerns' | 'suspicious' | 'not_run' | 'valid' | 'not_present' | 'invalid' | 'authentic' | 'inconclusive' | 'synthetic';

  interface SignalRow {
    id: string;
    detector: string;
    outcome: SignalOutcome;
    /** The check's own 0 to 1 score, as on its card; null when it has none or did not run */
    score: number | null;
  }

  // ── Derived rows ────────────────────────────────────────────────────────

  const rows = $derived<SignalRow[]>([
    // C2PA Provenance
    {
      id: 'c2pa',
      detector: DETECTOR_ID_LABELS.c2pa,
      outcome: result.c2paManifest == null
        ? 'not_present'
        : result.c2paManifest.isValid
          ? 'valid'
          : 'invalid',
      score: null,
    },

    // EXIF Metadata — map trustScore to three buckets
    {
      id: 'exif',
      detector: DETECTOR_ID_LABELS.exif_anomaly,
      outcome: result.exifAnalysis == null
        ? 'not_run'
        : result.exifAnalysis.trustScore > 0.8
          ? 'clean'
          : result.exifAnalysis.trustScore >= 0.4
            ? 'concerns'
            : 'suspicious',
      score: null,
    },

    // ELA
    {
      id: 'ela',
      detector: DETECTOR_ID_LABELS.ela,
      outcome: result.elaResult == null
        ? 'not_run'
        : result.elaResult.suspicious
          ? 'suspicious'
          : 'clean',
      score: result.elaResult?.score ?? null,
    },

    // Noise Analysis
    {
      id: 'noise',
      detector: DETECTOR_ID_LABELS.noise,
      outcome: result.noiseResult == null
        ? 'not_run'
        : result.noiseResult.suspicious
          ? 'suspicious'
          : 'clean',
      score: result.noiseResult?.score ?? null,
    },

    // Copy-Move Detection
    {
      id: 'copymove',
      detector: DETECTOR_ID_LABELS.copy_move,
      outcome: result.copyMoveResult == null
        ? 'not_run'
        : result.copyMoveResult.suspicious
          ? 'suspicious'
          : 'clean',
      score: result.copyMoveResult?.score ?? null,
    },

    // AI Generation Detection — use verdictLevel when present
    {
      id: 'deepfake',
      detector: DETECTOR_ID_LABELS.deepfake,
      outcome: result.deepfakeResult == null
        ? 'not_run'
        : result.deepfakeResult.verdictLevel === 'authentic'
          ? 'authentic'
          : result.deepfakeResult.verdictLevel === 'inconclusive'
            ? 'inconclusive'
            : result.deepfakeResult.verdictLevel === 'synthetic'
              ? 'synthetic'
              : result.deepfakeResult.suspicious
                ? 'suspicious'
                : 'clean',
      score: result.deepfakeResult?.score ?? null,
    },

    // NPR (Neighbouring Pixel Relationships) — deep mode only
    {
      id: 'npr',
      detector: DETECTOR_ID_LABELS.npr,
      outcome: result.nprResult == null
        ? 'not_run'
        : result.nprResult.suspicious
          ? 'suspicious'
          : 'clean',
      score: result.nprResult?.score ?? null,
    },

    // JPEG Ghost Detection — deep mode only
    {
      id: 'jpegGhost',
      detector: DETECTOR_ID_LABELS.jpeg_ghost,
      outcome: result.jpegGhostResult == null
        ? 'not_run'
        : result.jpegGhostResult.suspicious
          ? 'suspicious'
          : 'clean',
      score: result.jpegGhostResult?.score ?? null,
    },
  ]);

  // ── Disagreement detection ───────────────────────────────────────────────
  //
  // A "disagreement" exists when the subset of detectors that *did* run
  // contains at least one clean/authentic/valid signal AND at least one
  // suspicious/synthetic/invalid signal. Concerns and inconclusive alone
  // do not constitute a hard disagreement but do contribute to "mixed".

  const runRows = $derived(rows.filter((r) => r.outcome !== 'not_run'));

  const hasCleanSignal = $derived(
    runRows.some((r) => r.outcome === 'clean' || r.outcome === 'authentic' || r.outcome === 'valid')
  );

  const hasSuspiciousSignal = $derived(
    runRows.some((r) => r.outcome === 'suspicious' || r.outcome === 'synthetic' || r.outcome === 'invalid')
  );

  const hasConcernSignal = $derived(
    runRows.some((r) => r.outcome === 'concerns' || r.outcome === 'inconclusive')
  );

  /**
   * Hard disagreement: at least one clean/authentic detector contradicts
   * at least one suspicious/synthetic/invalid detector.
   */
  const hasDisagreement = $derived(hasCleanSignal && hasSuspiciousSignal);

  /**
   * Mixed: concerns/inconclusive alongside clean, without hard disagreement.
   */
  const hasMixed = $derived(!hasDisagreement && hasConcernSignal && hasCleanSignal);

  /** One neutral line for the summary variant (DES-018). */
  const summaryLine = $derived.by(() => {
    if (runRows.length === 0) return 'No checks ran, so there is nothing to compare.';
    if (hasDisagreement) return 'The checks disagree: some found nothing wrong and others raised a concern. Read each card before you decide.';
    if (hasMixed) return 'Some checks found nothing wrong and others were inconclusive.';
    if (hasSuspiciousSignal) return 'The checks agree: those that ran raised a concern.';
    if (hasCleanSignal && !hasConcernSignal) return 'The checks agree: none of those that ran raised a concern.';
    return 'None of the checks gave a clear answer.';
  });

  // ── Colour helpers ───────────────────────────────────────────────────────

  function outcomeTextClass(outcome: SignalOutcome): string {
    switch (outcome) {
      case 'clean':
      case 'authentic':
      case 'valid':
        return 'text-malachite-dark dark:text-malachite-light';
      case 'concerns':
        return 'text-amber-dark dark:text-amber-light';
      case 'suspicious':
      case 'synthetic':
      case 'invalid':
        return 'text-cinnabar-dark dark:text-cinnabar-light';
      case 'inconclusive':
      case 'not_run':
      case 'not_present':
      default:
        return 'text-flint-dark dark:text-flint-light';
    }
  }

  function outcomeBgClass(outcome: SignalOutcome): string {
    switch (outcome) {
      case 'clean':
      case 'authentic':
      case 'valid':
        return 'bg-malachite/10 border-malachite/20';
      case 'concerns':
        return 'bg-amber/10 border-amber/20';
      case 'suspicious':
      case 'synthetic':
      case 'invalid':
        return 'bg-cinnabar/10 border-cinnabar/20';
      case 'inconclusive':
      case 'not_run':
      case 'not_present':
      default:
        return 'bg-gray-100 dark:bg-graphite border-border-light dark:border-graphite-light';
    }
  }

  function outcomeLabel(outcome: SignalOutcome): string {
    switch (outcome) {
      // Status words from decision 4 (docs/design/copy-vocabulary.md).
      case 'clean':       return 'Nothing flagged';
      case 'authentic':   return 'Looks like a camera photo';
      case 'valid':       return 'Signature valid';
      case 'concerns':    return 'Flagged';
      case 'inconclusive': return 'Inconclusive';
      case 'suspicious':  return 'Flagged';
      case 'synthetic':   return 'Flagged';
      case 'invalid':     return 'Signature failed';
      case 'not_present': return 'Not found';
      case 'not_run':
      default:            return 'Not checked';
    }
  }

  /** Row border class — highlight disagreeing rows with amber */
  function rowBorderClass(row: SignalRow): string {
    if (!hasDisagreement) return 'border-border-light dark:border-graphite/60';
    const isSuspicious = row.outcome === 'suspicious' || row.outcome === 'synthetic' || row.outcome === 'invalid';
    const isClean = row.outcome === 'clean' || row.outcome === 'authentic' || row.outcome === 'valid';
    if (isSuspicious || isClean) return 'border-amber/30';
    return 'border-border-light dark:border-graphite/60';
  }

  /** Score as a whole percentage, clamped to 0 to 100 */
  function scorePercent(value: number): number {
    return Math.round(Math.min(Math.max(value, 0), 1) * 100);
  }
</script>

<!--
  SignalAgreement — per-detector result summary table.

  Columns: Detector | Result | Score
  Rows: C2PA, EXIF, ELA, Noise, Copy-Move, AI Detection

  Agreement / disagreement summary banner shown at top.
-->
{#if variant === 'summary'}
<p class="mt-1 text-sm text-flint-dark dark:text-flint-light" data-testid="signal-agreement-summary">{summaryLine}</p>
{:else}
<div
  class="bg-white dark:bg-obsidian/50 border border-border-light dark:border-graphite rounded-lg overflow-hidden"
  aria-label="Signal agreement summary"
>

  <!-- ── Section header ─────────────────────────────────────────────── -->
  <div class="flex items-center justify-between gap-3 px-4 py-3 border-b border-border-light dark:border-graphite">
    <h3 class="text-sm font-medium muted-help">Signal agreement</h3>

    <!-- Agreement indicator badge -->
    {#if hasDisagreement}
      <span
        class="text-xs px-2 py-0.5 rounded border bg-amber/10 text-amber-dark dark:text-amber-light border-amber/30 font-medium"
        role="status"
        aria-label="Detectors disagree. Mixed signals present"
      >
        Mixed signals
      </span>
    {:else if hasMixed}
      <span
        class="text-xs px-2 py-0.5 rounded border bg-gray-100 dark:bg-graphite-light text-flint-dark dark:text-flint-light border-border-light dark:border-border-dark"
        role="status"
        aria-label="Some inconclusive signals present"
      >
        Some inconclusive
      </span>
    {:else if runRows.length === 0}
      <span class="text-xs muted-help">No detectors ran</span>
    {:else}
      <!-- Neutral: agreement is not evidence of authenticity (DES-018). -->
      <span
        class="text-xs px-2 py-0.5 rounded border bg-gray-100 dark:bg-graphite-light text-flint-dark dark:text-flint-light border-border-light dark:border-border-dark"
        role="status"
        aria-label="Detectors agree"
      >
        Consistent
      </span>
    {/if}
  </div>

  <!-- ── Disagreement callout ────────────────────────────────────────── -->
  {#if hasDisagreement}
    <div
      class="px-4 py-2.5 border-b border-border-light dark:border-graphite bg-amber/5 text-xs text-amber-dark dark:text-amber-light leading-relaxed"
      role="alert"
      aria-live="polite"
    >
      <span class="font-medium text-amber-dark dark:text-amber-light">Detectors disagree.</span>
      Some analysis layers returned clean results while others flagged concerns.
      This pattern can occur with recompressed images, modern codecs, or partial edits.
      Review individual sections for detail.
    </div>
  {/if}

  <!-- ── Table header ────────────────────────────────────────────────── -->
  <div
    class="grid grid-cols-[1fr_120px_80px] sm:grid-cols-[1fr_120px_96px] gap-3 px-4 py-2 border-b border-border-light dark:border-graphite text-xs section-label"
    aria-hidden="true"
  >
    <span>Detector</span>
    <span>Result</span>
    <span class="text-right">Score</span>
  </div>

  <!-- ── Rows ────────────────────────────────────────────────────────── -->
  <ul
    class="divide-y divide-border-light dark:divide-graphite/60"
    role="list"
    aria-label="Detection results by method"
  >
    {#each rows as row (row.id)}
      <li
        class="grid grid-cols-[1fr_120px_80px] sm:grid-cols-[1fr_120px_96px] gap-3 items-center px-4 py-2.5
               border-l-2 transition-colors duration-150
               {rowBorderClass(row)}"
        role="listitem"
        aria-label="{row.detector.replace(' *', '')}: {outcomeLabel(row.outcome)}{row.score != null ? ', score ' + scorePercent(row.score) + ' out of 100' : ''}"
      >

        <!-- Detector name -->
        <span class="text-xs text-text-light dark:text-quartz leading-snug">{row.detector}</span>

        <!-- Result badge -->
        <span>
          <span
            class="inline-block text-xs px-2 py-0.5 rounded border font-medium
                   {outcomeTextClass(row.outcome)} {outcomeBgClass(row.outcome)}"
            aria-hidden="true"
          >
            {outcomeLabel(row.outcome)}
          </span>
        </span>

        <!-- Score: the check's own score, coloured as on its card -->
        <div class="flex flex-col items-end gap-1" aria-hidden="true">
          {#if row.score != null}
            <!-- "NN out of 100" on one line from sm up; on a phone the
                 words drop under the number so the 80px column holds. -->
            <span class="text-xs tabular-nums text-right {forensicScoreClass(row.score)}">
              {scorePercent(row.score)}<span class="block sm:inline whitespace-nowrap">{' '}out of 100</span>
            </span>
            <!-- Mini progress bar -->
            <div
              class="w-12 h-1 rounded-full bg-gray-200 dark:bg-graphite-light overflow-hidden"
              role="presentation"
            >
              <div
                class="h-full rounded-full transition-all duration-300 ease-out
                       {row.outcome === 'clean' || row.outcome === 'authentic' || row.outcome === 'valid'
                         ? 'bg-malachite'
                         : row.outcome === 'concerns'
                           ? 'bg-amber'
                           : row.outcome === 'inconclusive'
                             ? 'bg-flint'
                             : row.outcome === 'not_run' || row.outcome === 'not_present'
                               ? 'bg-flint/20'
                               : 'bg-cinnabar'}"
                style="width: {scorePercent(row.score)}%"
              ></div>
            </div>
          {:else}
            <span class="text-xs muted-help">—</span>
          {/if}
        </div>

      </li>
    {/each}
  </ul>

</div>
{/if}
