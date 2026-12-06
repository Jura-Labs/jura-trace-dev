<script lang="ts">
  import type { InputQualityAssessment, JpegQuantTables } from '$lib/types';
  import { jpegQualityFromTable, lowJpegQualityLine } from '$lib/jpegQuality';
  import Banner from '$lib/components/ui/Banner.svelte';

  let {
    quality,
    quantTables = null,
  }: { quality: InputQualityAssessment; quantTables?: JpegQuantTables | null } = $props();

  // Build list of applicable warnings based on quality assessment conditions
  let warnings = $derived.by(() => {
    const w: { id: string; text: string }[] = [];

    // v1.3.0 A6: from the file's own quantisation table. The old line used
    // `jpegQualityEstimate`, a bytes-per-pixel band that called a normal
    // quality 70 to 80 shared copy "heavily compressed (35%)".
    // `jpegTableQuality` is there for every JPEG from v1.3.0, shared copies
    // with no EXIF included; older results fall back to the stored table.
    const lowQuality = quality.isJpeg
      ? lowJpegQualityLine(quality.jpegTableQuality ?? jpegQualityFromTable(quantTables?.luminance))
      : null;
    if (lowQuality) {
      w.push({ id: 'low-quality', text: lowQuality });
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
