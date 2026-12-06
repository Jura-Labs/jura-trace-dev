<script lang="ts">
  // Static reference page — no reactive state.
  //
  // Source: 2026-04-28 four-agent format-support audit (JTV-105 truth-grid).
  // The truth-grid is the single source of truth for which file formats
  // Jura Trace can meaningfully analyse, and what each format gets
  // in the pipeline. This page surfaces the same content to pilots so
  // they can decide before dropping a file rather than after.

  type Coverage = 'full' | 'partial' | 'provenance-only' | 'none';

  type Row = {
    family: string;
    formats: string;
    protect: string;
    verify: string;
    coverage: Coverage;
    note?: string;
  };

  const supportedRows: Row[] = [
    {
      family: 'Photographs (JPEG)',
      formats: 'JPEG',
      protect:
        'Content Credentials, perceptual fingerprint, full metadata',
      verify:
        'Full forensic stack. Standard mode: EXIF anomaly, Content Credentials, ELA, AI detection (GBM v4 + AI image probe) and CLIP. Deep mode adds noise analysis, copy-move, JPEG Ghost, segmented ELA and colour temperature.',
      coverage: 'full',
    },
    {
      family: 'Lossless images',
      formats: 'PNG, TIFF',
      protect:
        'Content Credentials, perceptual fingerprint, full metadata',
      verify:
        'EXIF anomaly, Content Credentials, AI detection and CLIP. Deep mode adds noise analysis, copy-move and colour temperature. ELA, segmented ELA and JPEG Ghost are switched off, because they only work on JPEG.',
      coverage: 'partial',
    },
    {
      family: 'Modern codecs',
      formats: 'WebP, HEIC/HEIF, AVIF',
      protect:
        'WebP only: Content Credentials and perceptual fingerprint. HEIC, HEIF and AVIF cannot be signed in this release.',
      verify:
        'EXIF anomaly, Content Credentials, AI detection and CLIP. Deep mode adds noise analysis, copy-move and colour temperature. ELA, segmented ELA and JPEG Ghost are switched off, because they only work on JPEG.',
      coverage: 'partial',
      note: 'iPhone photos arrive as HEIC. HEIC and AVIF support ships inside the analysis engine on macOS, Windows and Linux, so nothing extra needs installing.',
    },
    {
      family: 'Documents',
      formats: 'PDF',
      protect: 'Not supported. Jura Trace does not sign or watermark PDF files.',
      verify:
        "Read only. Jura Trace reads Content Credentials and checks the file's structure and recorded history. The image checks do not run on PDFs. Accepted in single and bulk verify, the jura command line and the REST API. No score is shown: the band comes from Content Credentials, and from whether the file names an AI tool as the software that made it (see Document Mode on the How Analysis Works page).",
      coverage: 'provenance-only',
      note: 'Images inside a PDF are not examined. A signature field in the PDF is listed, but Jura Trace does not check the signature. A PDF with more than one set of Content Credentials cannot be read yet. PDFs over 200 MB are refused. The C2PA conformance listing covers JPEG, PNG, TIFF and WebP, not PDF.',
    },
  ];

  const excludedRows: Row[] = [
    {
      family: 'Camera video',
      formats: 'MP4, MOV',
      protect: 'Not supported',
      verify: 'Not supported. Video files are left out of the Verify file picker. The image checks run on still images only, and video analysis is not in the app.',
      coverage: 'none',
    },
    {
      family: 'Other video',
      formats: 'WebM, MKV, AVI',
      protect: 'Not supported',
      verify: 'Not supported. No detector path, so these are left out of the file picker.',
      coverage: 'none',
    },
    {
      family: 'Audio',
      formats: 'WAV, MP3, FLAC, OGG, AAC, M4A',
      protect: 'Not supported',
      verify:
        'Not supported. Audio analysis is not in the app. The audio model was withdrawn before the first release because its training data covered only 2 speakers and 1 text-to-speech engine; an honest detector would need retraining on ASVspoof and WaveFake with held-out speakers.',
      coverage: 'none',
    },
    {
      family: 'Office and text documents',
      formats: 'DOCX, DOC, ODT, RTF, EPUB, TXT, CSV, spreadsheets and presentations',
      protect: 'Not supported',
      verify: 'Refused. No detector path, so they are left out of the file picker, and bulk verify, the jura command line and the REST API refuse them too. Among documents, Jura Trace reads PDF files only. It does not say whether text was written by AI (see What This Does Not Prove on the How Analysis Works page).',
      coverage: 'none',
    },
    {
      family: 'Animated images',
      formats: 'GIF',
      protect: 'Not supported',
      verify:
        'Animated GIFs have no Content Credentials or fingerprint path, so they are left out of the file picker.',
      coverage: 'none',
    },
    {
      family: '3D models',
      formats: 'STL, OBJ, GLTF, GLB',
      protect: 'Not supported',
      verify: 'No detector path. Out of scope.',
      coverage: 'none',
    },
  ];

  const badgeClass = (c: Coverage): string => {
    switch (c) {
      case 'full':
        return 'bg-malachite/15 text-malachite-dark dark:text-malachite-light border-malachite/30';
      case 'partial':
        return 'bg-amber/15 text-amber-dark dark:text-amber-light border-amber/30';
      case 'provenance-only':
        return 'bg-lapis/15 text-lapis-dark dark:text-lapis-light border-lapis/30';
      case 'none':
        return 'bg-flint/15 text-flint-dark dark:text-flint-light border-flint/30';
    }
  };

  const badgeLabel = (c: Coverage): string => {
    switch (c) {
      case 'full':
        return 'Full pipeline';
      case 'partial':
        return 'Partial';
      case 'provenance-only':
        return 'Provenance only';
      case 'none':
        return 'Not supported';
    }
  };
</script>

<article aria-labelledby="format-support-heading">
  <header class="mb-10">
    <p class="text-xs section-label uppercase tracking-widest mb-2">
      Reference
    </p>
    <h1
      id="format-support-heading"
      class="font-heading text-3xl text-text-light dark:text-quartz mb-4 leading-tight tracking-heading"
    >
      Format Support
    </h1>
    <p class="text-base text-text-light dark:text-quartz leading-relaxed max-w-2xl">
      Jura Trace is honest about what it can and cannot meaningfully
      analyse. The grid below describes this release, drawn from the
      28 April 2026 audit that compared marketed format support against what
      the pipeline actually does, and checked against the current code. If
      your file type isn&rsquo;t listed under supported formats, the app
      refuses it rather than giving a score with no analysis behind it. The
      Protect file picker signs JPEG, PNG, TIFF and WebP only.
    </p>
    <div class="earth-line mt-6" aria-hidden="true"></div>
  </header>

  <section aria-labelledby="supported-heading" class="mb-12">
    <h2
      id="supported-heading"
      class="font-heading text-xl text-text-light dark:text-quartz mb-4 tracking-heading"
    >
      Supported formats
    </h2>
    <div class="overflow-x-auto -mx-4 sm:mx-0">
      <table class="w-full text-sm border-collapse">
        <thead>
          <tr class="border-b border-border-light dark:border-border-dark text-left">
            <th class="px-4 py-3 font-semibold text-text-light dark:text-text-dark">Format family</th>
            <th class="px-4 py-3 font-semibold text-text-light dark:text-text-dark">Coverage</th>
            <th class="px-4 py-3 font-semibold text-text-light dark:text-text-dark">Protect</th>
            <th class="px-4 py-3 font-semibold text-text-light dark:text-text-dark">Verify</th>
          </tr>
        </thead>
        <tbody>
          {#each supportedRows as row}
            <tr class="border-b border-border-light/60 dark:border-border-dark/40 align-top">
              <td class="px-4 py-4">
                <p class="font-medium text-obsidian dark:text-quartz">{row.family}</p>
                <p class="text-xs muted-help mt-0.5">{row.formats}</p>
              </td>
              <td class="px-4 py-4 whitespace-nowrap">
                <span class="text-[10px] px-1.5 py-0.5 rounded-full font-medium border {badgeClass(row.coverage)}">
                  {badgeLabel(row.coverage)}
                </span>
              </td>
              <td class="px-4 py-4 muted-help leading-relaxed">
                {row.protect}
              </td>
              <td class="px-4 py-4 muted-help leading-relaxed">
                {row.verify}
                {#if row.note}
                  <p class="text-[11px] italic mt-1 text-flint-dark dark:text-flint-light/80">{row.note}</p>
                {/if}
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  </section>

  <section aria-labelledby="excluded-heading" class="mb-12">
    <h2
      id="excluded-heading"
      class="font-heading text-xl text-text-light dark:text-quartz mb-4 tracking-heading"
    >
      Not supported in this release
    </h2>
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed max-w-2xl mb-4">
      These formats are left out of the app&rsquo;s file pickers because they
      have no working detector path in this release. We would rather refuse the file than
      return a 0.50 trust score with no underlying signal. User-testing on
      28 April 2026 confirmed this is the more honest design.
    </p>
    <div class="overflow-x-auto -mx-4 sm:mx-0">
      <table class="w-full text-sm border-collapse">
        <thead>
          <tr class="border-b border-border-light dark:border-border-dark text-left">
            <th class="px-4 py-3 font-semibold text-text-light dark:text-text-dark">Format family</th>
            <th class="px-4 py-3 font-semibold text-text-light dark:text-text-dark">Status</th>
            <th class="px-4 py-3 font-semibold text-text-light dark:text-text-dark">Reason</th>
          </tr>
        </thead>
        <tbody>
          {#each excludedRows as row}
            <tr class="border-b border-border-light/60 dark:border-border-dark/40 align-top">
              <td class="px-4 py-4">
                <p class="font-medium text-obsidian dark:text-quartz">{row.family}</p>
                <p class="text-xs muted-help mt-0.5">{row.formats}</p>
              </td>
              <td class="px-4 py-4 whitespace-nowrap">
                <span class="text-[10px] px-1.5 py-0.5 rounded-full font-medium border {badgeClass(row.coverage)}">
                  {badgeLabel(row.coverage)}
                </span>
              </td>
              <td class="px-4 py-4 muted-help leading-relaxed">
                {row.verify}
                {#if row.note}
                  <p class="text-[11px] italic mt-1 text-flint-dark dark:text-flint-light/80">{row.note}</p>
                {/if}
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  </section>

  <div class="earth-line my-10" aria-hidden="true"></div>

  <section aria-labelledby="why-heading">
    <h2
      id="why-heading"
      class="font-heading text-lg text-text-light dark:text-quartz mb-3 tracking-heading"
    >
      Why we exclude formats rather than report &ldquo;unknown&rdquo;
    </h2>
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed max-w-2xl mb-3">
      A trust score that does not reflect a working detector is a worse
      outcome than no score at all. For example, a DOCX file dropped onto
      the pipeline previously returned 0.50 trust with zero underlying
      analysis. Users interpreted that as &ldquo;clean&rdquo; when
      the system had not actually checked anything. The same principle
      applies to audio and video: the existing models trained on
      narrow corpora cannot defensibly assess voice notes or video clips
      submitted as evidence, so it is better to exclude the format than to
      ship false confidence.
    </p>
  </section>
</article>
