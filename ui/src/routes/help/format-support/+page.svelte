<script lang="ts">
  import PageHeader from '$lib/components/ui/PageHeader.svelte';
  // Static reference page — no reactive state.
  //
  // Source: 2026-04-28 four-agent format-support audit (JTV-105 truth-grid).
  // The truth-grid is the single source of truth for which file formats
  // Jura Trace can meaningfully analyse, and what each format gets
  // in the pipeline. This page surfaces the same content to pilots so
  // they can decide before dropping a file rather than after.

  type Coverage = 'full' | 'partial' | 'provenance-only' | 'protect-only' | 'none';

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
        'Content Credentials, invisible watermark, perceptual fingerprint, full metadata',
      verify:
        'All image checks. Quick mode: camera metadata, ELA, the AI classifier and the AI image comparison, plus Content Credentials and the watermark. Deep mode adds noise analysis, copy-move check, JPEG ghost, regional ELA, colour temperature, DCT and Fourier.',
      coverage: 'full',
    },
    {
      family: 'Lossless images',
      formats: 'PNG, TIFF',
      protect:
        'Content Credentials, invisible watermark, perceptual fingerprint, full metadata',
      verify:
        'Camera metadata, Content Credentials, the AI classifier and the AI image comparison. Deep mode adds noise analysis, copy-move check, colour temperature, DCT and Fourier. ELA, regional ELA and JPEG ghost are switched off, because they only work on JPEG.',
      coverage: 'partial',
    },
    {
      family: 'Modern codecs',
      formats: 'WebP, HEIC/HEIF, AVIF',
      protect:
        'WebP: Content Credentials, invisible watermark and perceptual fingerprint. HEIC, HEIF and AVIF: perceptual fingerprint only, made once the Analysis Engine is running. They cannot be signed or watermarked.',
      verify:
        'Camera metadata, Content Credentials, the AI classifier and the AI image comparison. Deep mode adds noise analysis, copy-move check, colour temperature, DCT and Fourier. ELA, regional ELA and JPEG ghost are switched off, because they only work on JPEG.',
      coverage: 'partial',
      note: 'iPhone photos arrive as HEIC. HEIC and AVIF support ships inside the analysis engine on macOS, Windows and Linux, so nothing extra needs installing.',
    },
    {
      family: 'Documents',
      formats: 'PDF',
      protect: 'Jura Trace protects images only. You can still check PDFs on the Check page.',
      verify:
        "Read only. Jura Trace reads Content Credentials and checks the file's structure and recorded history. The File details row shows what the PDF says about itself: the software it names as its creator and producer, its dates, its PDF version and its number of pages. The image checks do not run on PDFs. Accepted in single and batch checks, the jura command line and the REST API. No score is shown: the band comes from Content Credentials, and from whether the file names an AI tool as the software that made it (see Document mode on the How analysis works page).",
      coverage: 'provenance-only',
      note: 'Images inside a PDF are not examined. A signature field in the PDF is listed, but Jura Trace does not check the signature. A PDF with more than one set of Content Credentials cannot be read yet. PDFs over 200 MB are refused. The C2PA conformance listing covers JPEG, PNG, TIFF and WebP, not PDF.',
    },
    {
      family: 'Bitmap images',
      formats: 'BMP',
      protect: 'Invisible watermark and perceptual fingerprint. BMP files cannot be signed.',
      verify: 'Not supported. BMP files are left out of the Check file picker.',
      coverage: 'protect-only',
    },
    {
      family: 'Phone video and audio',
      formats: 'MP4, MOV, M4A',
      protect: 'Not supported',
      verify:
        'Content Credentials only. Jura Trace reads and validates any Content Credentials in the file and does not examine the pictures or sound for AI or editing. No score is shown: the band comes from the Content Credentials alone. Accepted in single and batch checks, the jura command line and the REST API.',
      coverage: 'provenance-only',
      note: 'Most video and audio shared through messaging apps or social media arrives with its Content Credentials removed, so finding none tells you nothing about the recording itself. The C2PA conformance listing covers JPEG, PNG, TIFF and WebP, not video or audio.',
    },
  ];

  const excludedRows: Row[] = [
    {
      family: 'Other video',
      formats: 'WebM, MKV, AVI',
      protect: 'Not supported',
      verify:
        'Left out of the file picker. Sent through the REST API, or named on its own on the jura command line, such a file is treated like MP4: no examination of the pictures or sound, and no score.',
      coverage: 'none',
    },
    {
      family: 'Audio',
      formats: 'WAV, MP3, FLAC, OGG, AAC',
      protect: 'Not supported',
      verify:
        'Not supported, apart from M4A (see Phone video and audio above). Sent through the REST API, or named on its own on the jura command line, these files are treated like M4A: no examination of the sound, and no score. Audio analysis is not in the app. The audio model was withdrawn before the first release because its training data covered only 2 speakers and 1 text-to-speech engine; an honest check would need retraining on ASVspoof and WaveFake with held-out speakers.',
      coverage: 'none',
    },
    {
      family: 'Office and text documents',
      formats: 'DOCX, DOC, ODT, RTF, EPUB, TXT, CSV, spreadsheets and presentations',
      protect: 'Not supported',
      verify: 'Refused. No detector path, so they are left out of the file picker, and batch checks, the jura command line and the REST API refuse them too. Among documents, Jura Trace reads PDF files only. It does not say whether text was written by AI (see What a check cannot show on the How analysis works page).',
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

  // Neutral for every level (principle 1): green and amber describe results
  // only. The label carries the meaning.
  const badgeClass = (c: Coverage): string => {
    switch (c) {
      case 'full':
        return 'text-flint-dark dark:text-flint-light border-border-light dark:border-border-dark';
      case 'partial':
        return 'text-flint-dark dark:text-flint-light border-border-light dark:border-border-dark';
      case 'provenance-only':
      case 'protect-only':
        return 'text-flint-dark dark:text-flint-light border-border-light dark:border-border-dark';
      case 'none':
        return 'text-flint-dark dark:text-flint-light border-border-light dark:border-border-dark';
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
      case 'protect-only':
        return 'Protect only';
      case 'none':
        return 'Not supported';
    }
  };
</script>

<article aria-labelledby="format-support-heading">
  <PageHeader title="Format support" id="format-support-heading" description="This page lists the files Jura Trace can check, what each type gets, and what it refuses. If your file type isn’t listed under supported formats, the app refuses it rather than giving a score with no analysis behind it. Protect signs JPEG, PNG, TIFF and WebP. It can also watermark BMP and fingerprint HEIC and AVIF." />
  <div class="earth-line mb-8" aria-hidden="true"></div>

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
            <th class="px-4 py-3 font-semibold text-text-light dark:text-text-dark">Check</th>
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
                <span class="text-xs px-1.5 py-0.5 rounded-full font-medium border {badgeClass(row.coverage)}">
                  {badgeLabel(row.coverage)}
                </span>
              </td>
              <td class="px-4 py-4 muted-help leading-relaxed">
                {row.protect}
              </td>
              <td class="px-4 py-4 muted-help leading-relaxed">
                {row.verify}
                {#if row.note}
                  <p class="text-xs italic mt-1 text-flint-dark dark:text-flint-light">{row.note}</p>
                {/if}
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
    <p id="size-limit" class="text-sm text-text-light dark:text-quartz leading-relaxed mt-4 scroll-mt-20">
      <strong class="font-semibold text-text-light dark:text-text-dark">Size limit.</strong>
      An image over 20,000 pixels on a side, or over 179 megapixels in total, is too large to
      check. Jura Trace reads only its size from the file and refuses it with a message that gives
      the size. A batch check or a Protect import skips it, carries on with the other files and
      lists it at the end. PDFs over 200 MB are refused.
    </p>
  </section>

  <section aria-labelledby="excluded-heading" class="mb-12">
    <h2
      id="excluded-heading"
      class="font-heading text-xl text-text-light dark:text-quartz mb-4 tracking-heading"
    >
      Not supported in this release
    </h2>
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed max-w-2xl mb-4">
      These formats are left out of the file pickers because no check works on
      them yet. We would rather refuse a file than give it a score of 50 out of 100 with
      nothing behind it.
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
                <span class="text-xs px-1.5 py-0.5 rounded-full font-medium border {badgeClass(row.coverage)}">
                  {badgeLabel(row.coverage)}
                </span>
              </td>
              <td class="px-4 py-4 muted-help leading-relaxed">
                {row.verify}
                {#if row.note}
                  <p class="text-xs italic mt-1 text-flint-dark dark:text-flint-light">{row.note}</p>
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
      A combined signal score that does not reflect a working detector is a worse
      outcome than no score at all. For example, a DOCX file dropped onto
      the pipeline once returned a score of 50 out of 100 with no analysis behind it. Users interpreted that as &ldquo;clean&rdquo; when
      the system had not actually checked anything. The same principle
      applies to audio and video: the existing models trained on
      narrow corpora cannot defensibly assess voice notes or video clips
      submitted as evidence, so it is better to exclude the format than to
      ship false confidence.
    </p>
  </section>
</article>
