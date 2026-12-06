<script lang="ts">
  import type { VerificationResult, SidecarHealth, DeepfakeSignal } from '$lib/types';
  import { isDocumentMode } from '$lib/documentMode';
  import { DETECTOR_ID_LABELS } from '$lib/detectorLabels';
  import { DETECTOR_CITATIONS, type Citation } from '$lib/methodText';
  import { watermarkReaderRan } from '$lib/watermarkExport';
  import SignalAgreement from '$lib/components/SignalAgreement.svelte';

  // ── Props ────────────────────────────────────────────────────────────
  interface Props {
    result: VerificationResult;
    sidecarHealth: SidecarHealth | null;
    /**
     * Jura Trace desktop app version to display in the Version section.
     * Sourced from the Tauri `getVersion()` API in the calling page. Falls
     * back to "unknown" when not provided (e.g. browser dev mode).
     */
    appVersion?: string | null;
  }

  let { result, sidecarHealth, appVersion = null }: Props = $props();

  // ── Derived ──────────────────────────────────────────────────────────

  // One citation source for this panel, the PDF and the ZIP (VER-058).
  type StageCitation = Citation;

  // B5: a PDF in document mode runs none of the image stages, and its
  // backend result carries them as null, so presence is tested with != null.
  const documentMode = $derived(isDocumentMode(result));

  /**
   * Did a check run? Yes if the result carries its output, or the backend's
   * own list names it.
   */
  function ran(id: string, output: unknown): boolean {
    if (documentMode) return id === 'c2pa';
    if (id === 'c2pa') return true;
    if (output != null) return true;
    const list = result.detectorsRun;
    return !!list && list.includes(id);
  }

  /** Every check that can appear on the page, each marked Ran or Skipped (VER-057). */
  const stages = $derived([
    {
      id: 'exif_anomaly',
      label: DETECTOR_ID_LABELS.exif_anomaly,
      description: 'Reads the camera metadata and looks for gaps, contradictions and signs of editing software.',
      ran: ran('exif_anomaly', result.exifAnalysis),
      citation: DETECTOR_CITATIONS.exifAnomaly as StageCitation | undefined,
    },
    {
      id: 'c2pa',
      label: DETECTOR_ID_LABELS.c2pa,
      description: 'Reads the Content Credentials in the file, if there are any, and checks their signature.',
      ran: ran('c2pa', result.c2paManifest),
      // For a PDF the specification is the reference read, not something
      // the file conforms to (same override as pdf.ts).
      citation: (documentMode
        ? { ...DETECTOR_CITATIONS.c2pa, prefix: 'Specification' }
        : DETECTOR_CITATIONS.c2pa) as StageCitation | undefined,
    },
    {
      id: 'watermark',
      label: DETECTOR_ID_LABELS.watermark,
      description: 'Looks for an invisible TrustMark watermark of the kind the Protect page adds.',
      ran: !documentMode && watermarkReaderRan(result.watermarkCheck),
      citation: DETECTOR_CITATIONS.watermark as StageCitation | undefined,
    },
    {
      id: 'ela',
      label: DETECTOR_ID_LABELS.ela,
      description: 'Saves the image again at a known JPEG quality and compares the two. Areas that change more than the rest may have been edited.',
      ran: ran('ela', result.elaResult),
      citation: DETECTOR_CITATIONS.ela as StageCitation | undefined,
    },
    {
      id: 'noise',
      label: DETECTOR_ID_LABELS.noise,
      description: 'Measures the fine grain (noise) in each block of the image. Areas that do not match the rest may have been pasted in or painted over.',
      ran: ran('noise', result.noiseResult),
      citation: DETECTOR_CITATIONS.noise as StageCitation | undefined,
    },
    {
      id: 'copy_move',
      label: DETECTOR_ID_LABELS.copy_move,
      description: 'Looks for areas copied from one part of the image to another. It matches SIFT features, keeps pairs that fit a consistent shift, rotation or scaling, and groups them into regions.',
      ran: ran('copy_move', result.copyMoveResult),
      citation: DETECTOR_CITATIONS.copyMove as StageCitation | undefined,
    },
    {
      id: 'deepfake',
      label: DETECTOR_ID_LABELS.deepfake,
      // VER-056, split across the two AI rows (VER-057 lists each check).
      description: 'One of two AI checks: a classifier trained on image measurements. It gives a score.',
      ran: ran('deepfake', result.deepfakeResult),
      citation: DETECTOR_CITATIONS.deepfake as StageCitation | undefined,
    },
    {
      id: 'clip',
      label: DETECTOR_ID_LABELS.clip,
      description: 'The other AI check: a comparison with known AI images. It gives a score.',
      ran: ran('clip', result.clipResult),
      citation: DETECTOR_CITATIONS.clipDetect as StageCitation | undefined,
    },
    {
      id: 'jpeg_ghost',
      label: DETECTOR_ID_LABELS.jpeg_ghost,
      description: 'Saves the image again at many JPEG qualities. Areas with a different saving history may have been pasted in.',
      ran: ran('jpeg_ghost', result.jpegGhostResult),
      citation: DETECTOR_CITATIONS.jpegGhost as StageCitation | undefined,
    },
    {
      id: 'segmented_ela',
      label: DETECTOR_ID_LABELS.segmented_ela,
      description: 'Runs error level analysis on each square of an 8 by 8 grid and compares the squares.',
      ran: ran('segmented_ela', result.segmentedElaResult),
      citation: DETECTOR_CITATIONS.segmentedEla as StageCitation | undefined,
    },
    {
      id: 'colour_temperature',
      label: DETECTOR_ID_LABELS.colour_temperature,
      description: 'Measures the colour of the light in each area. Sudden changes can mean parts came from different photos.',
      ran: ran('colour_temperature', result.colourTemperatureResult),
      citation: DETECTOR_CITATIONS.colourTemperature as StageCitation | undefined,
    },
    {
      id: 'dct',
      label: 'DCT analysis',
      description: 'Looks at the 8 by 8 pixel blocks that JPEG uses, for blocks that do not match the rest. Not part of the score.',
      ran: !documentMode && result.dctAnalysisResult != null,
      citation: undefined as StageCitation | undefined,
    },
    {
      id: 'fourier',
      label: 'Fourier analysis',
      description: 'Looks for repeating patterns in the image frequencies, which some AI tools leave. Not part of the score.',
      ran: !documentMode && result.fourierAnalysisResult != null,
      citation: undefined as StageCitation | undefined,
    },
    {
      id: 'npr',
      label: DETECTOR_ID_LABELS.npr,
      description: 'Compares neighbouring pixels for patterns that AI image tools leave when they enlarge an image.',
      ran: ran('npr', result.nprResult),
      citation: DETECTOR_CITATIONS.npr as StageCitation | undefined,
    },
    {
      id: 'shadow_consistency',
      label: DETECTOR_ID_LABELS.shadow_consistency,
      description: 'Estimates where the light comes from in each area. Shadows that point different ways can mean parts were combined.',
      ran: ran('shadow_consistency', result.shadowConsistencyResult),
      citation: DETECTOR_CITATIONS.shadowConsistency as StageCitation | undefined,
    },
    {
      id: 'splice_boundary',
      label: DETECTOR_ID_LABELS.splice_boundary,
      description: 'Looks for the edges left where two images were joined.',
      ran: ran('splice_boundary', result.spliceBoundaryResult),
      citation: DETECTOR_CITATIONS.spliceBoundary as StageCitation | undefined,
    },
  ]);

  const triggeredSignalCount = $derived(
    result.deepfakeResult
      ? (result.deepfakeResult.signals ?? []).filter((s: DeepfakeSignal) => s.triggered).length
      : 0
  );

  const sidecarVersion = $derived(
    sidecarHealth?.version ?? null
  );
</script>

<!--
  MethodologyPanel — "How was this analysed?"
  A collapsible disclosure panel providing transparency about which pipeline
  stages ran, what each signal measures, version provenance, and a disclaimer.
-->
<details class="group bg-white dark:bg-obsidian/50 border border-border-light dark:border-graphite rounded-lg overflow-hidden">

  <!-- ── Toggle header ──────────────────────────────────────────────── -->
  <summary
    class="flex items-center justify-between gap-3 px-4 py-3 cursor-pointer select-none
           list-none
           focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis
           focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-obsidian
           hover:bg-gray-50 dark:hover:bg-graphite/40 transition-colors duration-150"
    aria-label="How was this analysed? Show or hide the details"
  >
    <span class="text-sm font-medium text-text-light dark:text-flint-light">How was this analysed?</span>

    <!-- Chevron rotates when open — group-open is set by <details> -->
    <svg
      class="w-4 h-4 text-text-light dark:text-flint-light flex-shrink-0 transition-transform duration-200 motion-safe:group-open:rotate-180"
      fill="none"
      stroke="currentColor"
      viewBox="0 0 24 24"
      aria-hidden="true"
    >
      <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M19 9l-7 7-7-7" />
    </svg>
  </summary>

  <!-- ── Panel body ──────────────────────────────────────────────────── -->
  <div class="border-t border-border-light dark:border-graphite divide-y divide-border-light dark:divide-graphite/60">

    <!-- ── Section: Signal agreement (DES-018) ─────────────────────────
         The full cross-check table. A one-line summary sits above the
         three cards on the Verify page. Image checks only. -->
    {#if !documentMode}
      <section class="px-4 py-4" aria-label="Signal agreement across all checks">
        <SignalAgreement {result} />
      </section>
    {/if}

    <!-- ── Section: Pipeline Stages ─────────────────────────────────── -->
    <section class="px-4 py-4" aria-labelledby="methodology-stages-heading">
      <h3 id="methodology-stages-heading" class="text-xs section-label mb-3">
        Checks
      </h3>

      <div class="space-y-2">
        {#each stages as stage (stage.id)}
          <div class="flex items-start gap-3">
            <!-- Status indicator -->
            <div
              class="flex-shrink-0 mt-0.5 w-5 h-5 rounded-full flex items-center justify-center
                     {stage.ran
                       ? 'bg-malachite/15 border border-malachite/30'
                       : 'bg-gray-100 dark:bg-graphite-light/50 border border-gray-200 dark:border-graphite-light'}"
              aria-label="{stage.label}: {stage.ran ? 'ran' : 'skipped'}"
            >
              {#if stage.ran}
                <!-- Tick mark -->
                <svg class="w-3 h-3 text-malachite-dark dark:text-malachite-light" fill="none" stroke="currentColor" viewBox="0 0 24 24" aria-hidden="true">
                  <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2.5" d="M5 13l4 4L19 7" />
                </svg>
              {:else}
                <!-- Dash / minus for skipped -->
                <svg class="w-3 h-3 text-flint-dark dark:text-flint-light" fill="none" stroke="currentColor" viewBox="0 0 24 24" aria-hidden="true">
                  <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2.5" d="M20 12H4" />
                </svg>
              {/if}
            </div>

            <!-- Stage name + description -->
            <div class="min-w-0 flex-1">
              <div class="flex items-center gap-2 flex-wrap">
                <span class="text-xs font-medium {stage.ran ? 'text-text-light dark:text-quartz' : 'text-flint-dark dark:text-flint-light'}">
                  {stage.label}
                </span>
                <span
                  class="text-xs px-1.5 py-px rounded
                         {stage.ran
                           ? 'bg-malachite/10 text-malachite-dark dark:text-malachite-light'
                           : 'bg-gray-100 dark:bg-graphite-light text-flint-dark dark:text-flint-light'}"
                >
                  {stage.ran ? 'Ran' : 'Skipped'}
                </span>
              </div>
              <p class="text-xs muted-help mt-0.5 leading-relaxed">{stage.description}</p>
              {#if stage.citation}
                <p class="text-xs muted-help mt-0.5 leading-snug italic">
                  {stage.citation.prefix ? `${stage.citation.prefix} ` : ''}{stage.citation.authors} ({stage.citation.year}). {stage.citation.paper}.
                </p>
              {/if}
            </div>
          </div>
        {/each}
      </div>
    </section>

    <!-- ── Section: Deepfake Signals (conditional) ───────────────────── -->
    {#if result.deepfakeResult && (result.deepfakeResult.signals?.length ?? 0) > 0}
      <section class="px-4 py-4" aria-labelledby="methodology-signals-heading">
        <h3 id="methodology-signals-heading" class="text-xs section-label mb-1">
          AI classifier signals
        </h3>
        <p class="text-xs muted-help mb-3">
          {triggeredSignalCount} of {result.deepfakeResult.signals.length} signals triggered in this analysis.
          Each signal adds a weighted part to the AI classifier's score.
        </p>

        <div class="space-y-1.5">
          {#each result.deepfakeResult.signals as signal (signal.name)}
            <div
              class="rounded-md px-3 py-2 text-xs
                     {signal.triggered
                       ? 'bg-amber/10 border border-amber/20'
                       : 'bg-gray-50 dark:bg-graphite-light/40 border border-gray-200 dark:border-graphite-light/60'}"
            >
              <div class="flex items-center justify-between gap-3 mb-0.5">
                <div class="flex items-center gap-2 min-w-0">
                  <!-- Triggered indicator -->
                  <span
                    class="flex-shrink-0 w-1.5 h-1.5 rounded-full {signal.triggered ? 'bg-amber' : 'bg-flint/40 dark:bg-flint/30'}"
                    aria-label="{signal.triggered ? 'Triggered' : 'Not triggered'}"
                  ></span>
                  <span class="font-mono {signal.triggered ? 'text-amber-dark dark:text-amber-light' : 'text-flint-dark dark:text-flint-light'} truncate">
                    {signal.name}
                  </span>
                </div>
                <div class="flex items-center gap-3 flex-shrink-0">
                  <span class="muted-help tabular-nums">
                    weight: {signal.weight.toFixed(1)}
                  </span>
                  <span
                    class="text-xs px-1.5 py-px rounded
                           {signal.triggered
                             ? 'bg-amber/15 text-amber-dark dark:text-amber-light'
                             : 'bg-gray-100 dark:bg-graphite-light text-flint-dark dark:text-flint-light'}"
                  >
                    {signal.triggered ? 'Flagged' : 'Nothing flagged'}
                  </span>
                </div>
              </div>
              <p class="muted-help leading-relaxed pl-3.5">{signal.description}</p>
            </div>
          {/each}
        </div>
      </section>
    {/if}

    <!-- ── Section: Version ──────────────────────────────────────────── -->
    <section class="px-4 py-4" aria-labelledby="methodology-version-heading">
      <h3 id="methodology-version-heading" class="text-xs section-label mb-2">
        Version
      </h3>

      <div class="space-y-1 text-xs">
        <div class="flex items-center justify-between gap-4">
          <span class="muted-help">Jura Trace</span>
          <span class="text-text-light dark:text-quartz font-mono tabular-nums">v{appVersion ?? 'unknown'}</span>
        </div>
        {#if sidecarVersion}
          <div class="flex items-center justify-between gap-4">
            <span class="muted-help">Analysis Engine</span>
            <span class="text-text-light dark:text-quartz font-mono tabular-nums">v{sidecarVersion}</span>
          </div>
        {:else}
          <div class="flex items-center justify-between gap-4">
            <span class="muted-help">Analysis Engine</span>
            <span class="muted-help font-mono">offline</span>
          </div>
        {/if}
      </div>
    </section>

    <!-- ── Section: Disclaimer ───────────────────────────────────────── -->
    <section class="px-4 py-4" aria-labelledby="methodology-disclaimer-heading">
      <h3 id="methodology-disclaimer-heading" class="text-xs section-label mb-2">
        What this does and does not prove
      </h3>
      <p class="text-xs muted-help leading-relaxed">
        These checks give signs, not proof. Any of them can be wrong, depending on the file and what
        was done to it. Weigh them with other evidence and your own judgement.
      </p>
    </section>

  </div>
</details>
