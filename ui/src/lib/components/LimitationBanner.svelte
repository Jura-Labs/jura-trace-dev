<script lang="ts">
  import type { InputQualityAssessment } from '$lib/types';
  import Banner from '$lib/components/ui/Banner.svelte';

  let { quality }: { quality: InputQualityAssessment } = $props();

  // Build list of applicable warnings based on quality assessment conditions
  let warnings = $derived.by(() => {
    const w: { id: string; text: string }[] = [];

    if (quality.isJpeg && quality.jpegQualityEstimate != null && quality.jpegQualityEstimate < 40) {
      w.push({
        id: 'low-quality',
        text: `This image has been heavily compressed (estimated quality: ${quality.jpegQualityEstimate}%). Compression reduces the reliability of ELA, noise analysis, and JPEG ghost detection.`,
      });
    }

    if (quality.resolutionCategory === 'low') {
      w.push({
        id: 'low-res',
        text: `This is a low-resolution image (${quality.width}\u00d7${quality.height}). The AI checks, the copy-move check and regional ELA are less reliable at this resolution.`,
      });
    }

    if (quality.isScreenshotLikely) {
      w.push({
        id: 'screenshot',
        text: 'This appears to be a screenshot. Screenshots lose compression artefacts and metadata, reducing the effectiveness of EXIF analysis, JPEG forensics, and frequency analysis.',
      });
    }

    if (quality.isModernLossyCodec) {
      w.push({
        id: 'modern-lossy-codec',
        text: 'This file is saved as AVIF or WebP, which removes the traces the editing checks look for. Those checks are much less reliable here. If possible, obtain the original JPEG for a more reliable analysis.',
      });
    } else if (!quality.isJpeg && quality.resolutionCategory !== 'n/a') {
      w.push({
        id: 'non-jpeg',
        text: 'JPEG ghost analysis is not applicable to this file format.',
      });
    }

    if (quality.metadataCompletelyAbsent) {
      w.push({
        id: 'no-metadata',
        text: 'No metadata found, so the camera and the date taken cannot be read. This is common for files downloaded from social media or converted between formats. If possible, obtain the original file with metadata intact.',
      });
    } else if (!quality.hasGps || !quality.hasTimestamp) {
      w.push({
        id: 'no-geo',
        text: 'No GPS coordinates or timestamp found in metadata. Sun position, weather cross-reference, and shadow time estimation are unavailable.',
      });
    }

    return w;
  });
</script>

<!-- One banner for all the limits (DES-023, DES-048): amber is kept for
     checks that run with less, here because of the file itself. -->
{#if warnings.length > 0}
  <div role="region" aria-label="Analysis limitations">
    <Banner tone="degraded" title="What limits this result">
      {#if warnings.length === 1}
        <p>{warnings[0].text}</p>
      {:else}
        <ul class="list-disc pl-4 space-y-1">
          {#each warnings as warning (warning.id)}
            <li>{warning.text}</li>
          {/each}
        </ul>
      {/if}
    </Banner>
  </div>
{/if}
