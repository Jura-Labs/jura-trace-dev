<script lang="ts">
  import PageHeader from '$lib/components/ui/PageHeader.svelte';
  // No reactive state needed — this is a static help page.
  // Section IDs are used for deep linking from contextual help buttons.
</script>

<!-- ── Page header ────────────────────────────────────────────────── -->
<PageHeader title="Checking a file" description="The Check page looks at a file and gives a combined signal score, a band and the findings behind them. The checks run on your computer. Your file is sent nowhere unless you choose reverse image search." />

<!-- Earth-line divider -->
<div class="earth-line mb-8" role="separator" aria-hidden="true"></div>

<!-- ── Table of contents ───────────────────────────────────────────── -->
<nav aria-label="Page contents" class="mb-10">
  <p class="text-xs section-label mb-3">
    On this page
  </p>
  <ol class="space-y-1 text-sm">
    <li>
      <a href="#what-verify-does"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        1. What the Check page does
      </a>
    </li>
    <li>
      <a href="#input-methods"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        2. Input methods
      </a>
    </li>
    <li>
      <a href="#investigation-modes"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        3. Investigation modes
      </a>
    </li>
    <li>
      <a href="#trust-score"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        4. Understanding the combined signal score
      </a>
    </li>
    <li>
      <a href="#verdicts"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        5. Understanding the result
      </a>
    </li>
    <li>
      <a href="#reading-results"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        6. Reading the results
      </a>
    </li>
    <li>
      <a href="#video-and-audio"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        7. File scope
      </a>
    </li>
    <li>
      <a href="#investigate-further"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        8. Investigate further
      </a>
    </li>
    <li>
      <a href="#exporting-results"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        9. Exporting results
      </a>
    </li>
    <li>
      <a href="#weather-context"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        10. Weather context lookup
      </a>
    </li>
  </ol>
</nav>

<!-- ══════════════════════════════════════════════════════════════════
     1. What the Check page does
     ══════════════════════════════════════════════════════════════════ -->
<section id="what-verify-does" class="mb-12">
  <h2 class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    1. What the Check page does
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    When you submit a file to check, Jura Trace runs it through several distinct
    analysis layers, each looking for different types of evidence. The results are combined
    into a combined signal score and one of four bands: High Trust, Uncertain, Low Trust or Inconclusive.
  </p>

  <ul class="space-y-3 mb-6 text-sm text-text-light dark:text-quartz leading-relaxed">
    <li class="flex gap-3">
      <span class="text-lapis dark:text-lapis-light flex-none font-semibold mt-0.5">→</span>
      <span>
        <strong class="text-text-light dark:text-text-dark">Content Credentials</strong>
        (the C2PA standard): reads any signed record in the file and checks that it still
        matches the file.
      </span>
    </li>
    <li class="flex gap-3">
      <span class="text-lapis dark:text-lapis-light flex-none font-semibold mt-0.5">→</span>
      <span>
        <strong class="text-text-light dark:text-text-dark">Camera metadata</strong>:
        checks the metadata embedded in the file for internal inconsistencies and anomalies
        that may indicate manipulation.
      </span>
    </li>
    <li class="flex gap-3">
      <span class="text-lapis dark:text-lapis-light flex-none font-semibold mt-0.5">→</span>
      <span>
        <strong class="text-text-light dark:text-text-dark">Image forensic analysis</strong>:
        a set of checks (ELA, regional ELA, noise analysis, copy-move check,
        JPEG ghost and colour temperature) that look for traces of
        compositing, re-touching, or format manipulation at the pixel level. Three further
        checks (neighbouring pixels, shadow consistency, splice boundary) are available on demand.
      </span>
    </li>
    <li class="flex gap-3">
      <span class="text-lapis dark:text-lapis-light flex-none font-semibold mt-0.5">→</span>
      <span>
        <strong class="text-text-light dark:text-text-dark">AI-generation detection</strong>:
        two trained models (the AI classifier and the AI image comparison) that look
        for characteristics common to AI-generated images rather than camera photographs.
      </span>
    </li>
  </ul>

  <!-- Callout: local-first -->
  <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-4">
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
      <strong class="text-text-light dark:text-text-dark">The checks run on your computer.</strong>
      Your files and results stay on your computer. Only reverse image search sends an
      image out, and only after you confirm.
    </p>
  </div>
</section>

<!-- ══════════════════════════════════════════════════════════════════
     2. Input methods
     ══════════════════════════════════════════════════════════════════ -->
<section id="input-methods" class="mb-12">
  <h2 class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    2. Input methods
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    The Check page offers three ways to submit content for analysis. Select an input method
    using the tabs at the top of the page.
  </p>

  <div class="space-y-5">
    <div>
      <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-2">
        File
      </h3>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
        Drag a file onto the drop area, or click <strong class="text-text-light dark:text-text-dark">Browse</strong>
        to open the file picker. Jura Trace detects the format from the file's magic bytes,
        not the extension, so a JPEG saved as <span class="font-mono text-xs bg-graphite/60 dark:bg-graphite-light/20 px-1 py-0.5 rounded">.png</span>
        will still be handled correctly. Jura Trace accepts JPEG, PNG, TIFF, WebP, HEIC and
        AVIF images, and PDF files in a read only document mode (see
        <a href="#video-and-audio" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline">File scope</a>
        below). MP4, MOV and M4A files are read for their Content Credentials only.
      </p>
      <p id="too-large" class="text-sm text-text-light dark:text-quartz leading-relaxed mt-2 scroll-mt-20">
        An image over 20,000 pixels on a side, or over 179 megapixels in total, is too large to
        check. Jura Trace reads only the image's size from the file, says it is too large, gives
        its size and does not check it. In a batch, the other files are still checked and the
        files that were too large are listed when the batch ends. An import on the Protect page
        skips them the same way.
      </p>
    </div>

    <div>
      <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-2">
        Batch
      </h3>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-3">
        Drag multiple files or a folder onto the Check drop zone, or use the file picker to
        select several files at once. Each file is queued and analysed sequentially using
        the investigation mode you have selected.
      </p>
      <ul class="space-y-2 mb-3">
        <li class="flex gap-2 text-sm text-text-light dark:text-quartz leading-relaxed">
          <span class="text-lapis dark:text-lapis-light mt-0.5 flex-none font-semibold">→</span>
          <span>A progress bar shows the current file being analysed and overall completion across the queue.</span>
        </li>
        <li class="flex gap-2 text-sm text-text-light dark:text-quartz leading-relaxed">
          <span class="text-lapis dark:text-lapis-light mt-0.5 flex-none font-semibold">→</span>
          <span>Results appear in a summary table showing the band, combined signal score, and key findings for each file. A PDF shows its band and no score.</span>
        </li>
        <li class="flex gap-2 text-sm text-text-light dark:text-quartz leading-relaxed">
          <span class="text-lapis dark:text-lapis-light mt-0.5 flex-none font-semibold">→</span>
          <span>Expand any row in the summary table for the full detail view of that file's analysis.</span>
        </li>
        <li class="flex gap-2 text-sm text-text-light dark:text-quartz leading-relaxed">
          <span class="text-lapis dark:text-lapis-light mt-0.5 flex-none font-semibold">→</span>
          <span>Batch results can be exported as a combined PDF report covering all files, or as individual reports per file.</span>
        </li>
      </ul>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
        Batch mode is useful when reviewing a set of images from a single news event,
        assessing a collection submission, or processing multiple files before an editorial deadline.
      </p>
    </div>

    <div>
      <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-2">
        URL
      </h3>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-2">
        Paste a public URL and Jura Trace will fetch the resource and analyse it. The
        request is made from your device. No proxy or cloud service is involved.
      </p>
      <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-4">
        <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
          <strong class="text-text-light dark:text-text-dark">Security note:</strong>
          Jura Trace will not fetch URLs pointing to your local network, private IP address
          ranges, or loopback addresses (e.g.
          <span class="font-mono text-xs">localhost</span>,
          <span class="font-mono text-xs">192.168.x.x</span>). This prevents
          accidental or malicious requests to internal services.
        </p>
      </div>
    </div>

    <div>
      <h3 id="file-manager" class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-2 scroll-mt-20">
        Check from your file manager
      </h3>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-3">
        You can send JPEG, PNG, TIFF, WebP, HEIC and AVIF images to Jura Trace from the
        file manager. If Jura Trace is already open, the files go to that window. One file
        is checked straight away in your saved mode, and several go to the batch list.
        PDF, MP4, MOV and M4A files are not offered there, so open those from the Check page.
      </p>
      <ul class="space-y-2">
        <li class="flex gap-2 text-sm text-text-light dark:text-quartz leading-relaxed">
          <span class="text-lapis dark:text-lapis-light mt-0.5 flex-none font-semibold">→</span>
          <span><strong class="text-text-light dark:text-text-dark">macOS:</strong> in Finder, Control-click an image, choose Open With, then Jura Trace. You can also drop images on the Jura Trace icon in the Dock. Jura Trace does not become the default app for any file type.</span>
        </li>
        <li class="flex gap-2 text-sm text-text-light dark:text-quartz leading-relaxed">
          <span class="text-lapis dark:text-lapis-light mt-0.5 flex-none font-semibold">→</span>
          <span><strong class="text-text-light dark:text-text-dark">Windows:</strong> in File Explorer, right-click an image and choose Check with Jura Trace. On Windows 11 it is under Show more options. The entry comes with the EXE installer (the file ending in setup.exe) only for now, so an install from the MSI file does not have it. Your default app for images does not change, and uninstalling Jura Trace removes the entry.</span>
        </li>
        <li class="flex gap-2 text-sm text-text-light dark:text-quartz leading-relaxed">
          <span class="text-lapis dark:text-lapis-light mt-0.5 flex-none font-semibold">→</span>
          <span><strong class="text-text-light dark:text-text-dark">Linux:</strong> in your file manager, right-click an image, choose Open With, then Jura Trace. This comes with the .deb package. The AppImage does not add it.</span>
        </li>
      </ul>
    </div>
  </div>
</section>

<!-- ══════════════════════════════════════════════════════════════════
     3. Investigation modes
     ══════════════════════════════════════════════════════════════════ -->
<section id="investigation-modes" class="mb-12">
  <h2 class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    3. Investigation modes
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    Choose a mode before submitting a file. Each mode runs a different set of detectors
    and trades speed for depth. The selector is shown below the input area.
  </p>

  <div class="overflow-x-auto mb-6">
    <table class="w-full text-sm border-collapse">
      <thead>
        <tr class="border-b border-border-light dark:border-border-dark">
          <th class="text-left py-2 pr-4 text-text-light dark:text-text-dark font-semibold">Mode</th>
          <th class="text-left py-2 pr-4 text-text-light dark:text-text-dark font-semibold">Typical time</th>
          <th class="text-left py-2 text-text-light dark:text-text-dark font-semibold">Detectors included</th>
        </tr>
      </thead>
      <tbody class="muted-help">
        <tr class="border-b border-border-light/50 dark:border-border-dark/50">
          <td class="py-3 pr-4 font-semibold text-text-light dark:text-text-dark align-top">Quick</td>
          <td class="py-3 pr-4 align-top whitespace-nowrap">~15 s</td>
          <td class="py-3">
            4 image checks: camera metadata, error level analysis (ELA, JPEG only), the
            AI classifier and the AI image comparison. Content Credentials and the
            watermark are read too
          </td>
        </tr>
        <tr>
          <td class="py-3 pr-4 font-semibold text-text-light dark:text-text-dark align-top">Deep</td>
          <td class="py-3 pr-4 align-top whitespace-nowrap">~60 s</td>
          <td class="py-3">
            All Quick checks, plus: noise analysis, copy-move check, JPEG ghost,
            regional ELA (8 × 8 grid), colour temperature, DCT and Fourier: 11 image
            checks for a JPEG, 8 for other image formats, because ELA, JPEG ghost and
            regional ELA run on JPEG files only. DCT and Fourier are shown and do not
            change the score. The three on-demand
            tools (neighbouring pixels, shadow consistency, splice boundary) can be
            run by hand in either mode. Deep mode is recommended for suspected
            composites, digitised archive material, or any file where Quick gives
            an Uncertain or Inconclusive result.
          </td>
        </tr>
      </tbody>
    </table>
  </div>

  <!-- Tip: which mode to use -->
  <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-4">
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
      <strong class="text-text-light dark:text-text-dark">Not sure which to choose?</strong>
      Start with Quick. If the result is Uncertain or Inconclusive and the file matters,
      re-run in Deep mode. Use Deep mode for any file you plan to rely on, such as archive
      material or a file in dispute.
    </p>
  </div>
</section>

<!-- ══════════════════════════════════════════════════════════════════
     4. Understanding the combined signal score
     ══════════════════════════════════════════════════════════════════ -->
<section id="trust-score" class="mb-12">
  <h2 class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    4. Understanding the combined signal score
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    The combined signal score, from 0 to 100, shows how well the evidence fits an unedited photo
    from a camera. It is shown as a number in a small labelled ring at the top of the results.
    History, the PDF report and the case ZIP give it in the same way, such as 61 out of 100.
  </p>

  <div class="overflow-x-auto mb-6">
    <table class="w-full text-sm border-collapse">
      <thead>
        <tr class="border-b border-border-light dark:border-border-dark">
          <th class="text-left py-2 pr-4 text-text-light dark:text-text-dark font-semibold">Band</th>
          <th class="text-left py-2 pr-4 text-text-light dark:text-text-dark font-semibold">Score</th>
          <th class="text-left py-2 text-text-light dark:text-text-dark font-semibold">Interpretation</th>
        </tr>
      </thead>
      <tbody class="muted-help">
        <tr class="border-b border-border-light/50 dark:border-border-dark/50">
          <td class="py-2 pr-4 font-semibold text-malachite-dark dark:text-malachite-light">High Trust</td>
                    <td class="py-2 pr-4">70 to 100</td>
          <td class="py-2">The checks found nothing that suggests editing or AI generation.</td>
        </tr>
        <tr class="border-b border-border-light/50 dark:border-border-dark/50">
          <td class="py-2 pr-4 font-semibold text-amber-dark dark:text-amber-light">Uncertain</td>
          <td class="py-2 pr-4">40 to 69</td>
          <td class="py-2">Mixed or limited evidence. Some checks are normal; others flag something. Look closer.</td>
        </tr>
        <tr class="border-b border-border-light/50 dark:border-border-dark/50">
          <td class="py-2 pr-4 font-semibold text-cinnabar-dark dark:text-cinnabar-light">Low Trust</td>
          <td class="py-2 pr-4">0 to 39</td>
          <td class="py-2">Several checks found signs of editing or AI generation.</td>
        </tr>
        <tr>
          <td class="py-2 pr-4 font-semibold text-text-light dark:text-text-dark">Inconclusive</td>
          <td class="py-2 pr-4">Any score</td>
          <td class="py-2">The main checks could not run, so the score says little.</td>
        </tr>
      </tbody>
    </table>
  </div>

  <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-3">
    How the score is calculated
  </h3>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-3">
    The combined signal score is built in seven steps. The five that matter most are below.
    The full walkthrough lives on the
    <a href="/help/methodology#scoring-formula" class="text-lapis dark:text-lapis-light underline decoration-lapis/30 hover:decoration-lapis">methodology page</a>;
    the summary below is what you need to read a result quickly.
  </p>

  <ol class="space-y-2 mb-4 text-sm text-text-light dark:text-quartz leading-relaxed list-decimal list-inside pl-2">
    <li>
      <strong class="text-text-light dark:text-text-dark">Forensic signal analysis (primary):</strong>
      ELA, noise, copy-move and JPEG ghost are averaged by weight into one
      manipulation reading. The AI reading and the regional reading (regional
      ELA, colour temperature) are kept apart, and the lowest of the three is
      used, so a single strong sign is not averaged away by clean results
      elsewhere. When regional ELA
      did not run (it never runs on files that are not JPEG), the colour temperature
      row is shown but does not change the score.
    </li>
    <li>
      <strong class="text-text-light dark:text-text-dark">Camera metadata (supporting, capped at 20% of the weight):</strong>
      camera make and model, GPS, software and timestamps, plus checks for metadata
      that looks typed in. Capped at 20% of the weight because metadata is easy to edit and social
      platforms often remove it.
    </li>
    <li>
      <strong class="text-text-light dark:text-text-dark">Content Credentials adjustment:</strong>
      +0.10 (10 points) for valid Content Credentials from a signer on a C2PA trust list, -0.25 (25 points) when the credentials or XMP metadata declare AI
      generation.
    </li>
    <li>
      <strong class="text-text-light dark:text-text-dark">Regional cap (55):</strong>
      when regional ELA and colour temperature both flag the image, the score is
      capped at 55, whatever the earlier steps give.
    </li>
    <li>
      <strong class="text-text-light dark:text-text-dark">AI-detection cap:</strong>
      when the AI check says synthetic, the score is capped at 25 for high confidence,
      35 for medium or 45 for low. An inconclusive AI result caps it at 55. It does
      not apply to screenshots and documents.
    </li>
  </ol>

      

  <!-- Important caveat -->
  <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-4">
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
      <strong class="text-text-light dark:text-text-dark">The combined signal score does not decide for you.</strong>
      A score of 85 does not mean the content is real. A score of 20 does
      not mean it was made with AI. The score reflects the weight of available
      evidence, which is always incomplete. Use it alongside your own professional judgement
      and additional investigation where appropriate.
    </p>
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mt-2">
      For a full explanation of every detector and its weighting, see
      <a href="/help/methodology" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline">
              How analysis works
      </a>.
    </p>
  </div>
</section>

<!-- ══════════════════════════════════════════════════════════════════
     5. Understanding the result
     ══════════════════════════════════════════════════════════════════ -->
<section id="verdicts" class="mb-12">
  <h2 class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    5. Understanding the result
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    The headline shows the band name (High Trust, Uncertain, Low Trust or Inconclusive)
    and a plain next step. The band comes from the combined signal score. The AI check also gives
    its own reading: looks like a camera photo, inconclusive (could not tell)
    or synthetic (found patterns often seen in AI images). That reading comes from the
    AI score (0 to 1), not from the combined signal score.
  </p>
  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    The two can differ. A result can be Low Trust while the AI check reads inconclusive,
    because the other checks also count. The AI image comparison row has its own line
    (0.60), so it can read synthetic while the combined AI check, whose line is 0.66,
    reads inconclusive. The combined AI score decides, not one row.
  </p>

  <div class="space-y-4 mb-6">
    <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-4">
      <div class="flex items-center gap-3 mb-2">
        <span class="inline-block px-2 py-0.5 rounded text-xs font-semibold bg-malachite-dark text-white dark:bg-malachite-light dark:text-obsidian">
          Looks like a camera photo
        </span>
      </div>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
        The AI check found no strong sign of AI generation: the AI score is below 0.25.
        It does not rule out human editing or compositing.
      </p>
    </div>

    <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-4">
      <div class="flex items-center gap-3 mb-2">
        <span class="inline-block px-2 py-0.5 rounded text-xs font-semibold bg-amber text-obsidian dark:bg-amber-light dark:text-obsidian">
          Inconclusive
        </span>
      </div>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
        The AI score is between 0.25 and 0.66. Evidence is present but not
        sufficient to decide. This holds the combined signal score to 55 at most, so the band is
        Uncertain or lower. <strong class="text-text-light dark:text-text-dark">Uncertain is
        a common result for real photographs</strong>, especially edited, cropped or
        compressed ones. Treat it as a reason to look closer, not as a sign of editing.
      </p>
    </div>

    <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-4">
      <div class="flex items-center gap-3 mb-2">
        <span class="inline-block px-2 py-0.5 rounded text-xs font-semibold bg-cinnabar-dark text-white dark:bg-cinnabar-light dark:text-obsidian">
          Synthetic
        </span>
      </div>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
        The AI check scored the image as likely AI-generated (an AI score above 0.66,
        or an invisible AI watermark was found). Review it carefully and look for other
        evidence before acting on it.
      </p>
    </div>
  </div>

  <!-- Tip: verdicts vs combined signal score -->
  <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-4">
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
      <strong class="text-text-light dark:text-text-dark">The AI reading and the band can differ.</strong>
      An image may get a <em>Looks like a camera photo</em> AI reading but a low combined signal score (for example,
      many metadata problems). Read both together.
    </p>
  </div>
</section>

<!-- ══════════════════════════════════════════════════════════════════
     6. Reading the results
     ══════════════════════════════════════════════════════════════════ -->
<section id="reading-results" class="mb-12">
  <h2 class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    6. Reading the results
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-6">
    Once analysis completes, the results panel unfolds below the input area. It is organised
    into sections you can work through from top to bottom.
  </p>

  <div class="space-y-6">

    <div>
      <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-2">
                Headline, score and the four rows
      </h3>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
        The headline shows the band name and a plain next step, with the combined signal
        score in a small labelled ring beside it. Below them are four rows: Content
        Credentials, Signs of editing, Signs of AI and File details. Each row gives one
        status word and one line saying what was found. Select a row to open its card
        with the detail. The Signs of editing row also says how many checks ran.
      </p>
    </div>

    <div>
      <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-2">
        File details card
      </h3>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-2">
        Describes the file's camera details (EXIF) in plain sentences. Each finding starts with
        <strong class="text-text-light dark:text-text-dark">Does not fit</strong>,
        <strong class="text-text-light dark:text-text-dark">Worth a look</strong> or
        <strong class="text-text-light dark:text-text-dark">Note</strong>, with a short line on
        what it means. Dates are written in words, and shutter speed, aperture and focal length
        show their units. A location carries a note that it is stored in the file and that
        opening the map sends it to OpenStreetMap.
      </p>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-2">
        A file with no camera details says so, and the row reads Inconclusive, not Flagged.
        Shared copies usually lose their camera details, so this tells you little either way.
      </p>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
        Many camera photos also carry a small preview picture. Jura Trace compares it with the
        main image. When they match, the card says &ldquo;The small preview picture stored in
        the file matches the main image.&rdquo; When they differ, a Note says so. That can happen
        when an image is changed after the camera saved it, and some cameras and editing apps
        cause it too. When the file has a preview that could not be read, or that has a
        different shape from the image, the PDF report says Not compared. The result data gives
        the reason in every case, including a file with no preview or a file type that has none;
        the card and the PDF say nothing about the preview then. The preview check adds nothing
        to the score and does not move the band.
      </p>
    </div>

    <div>
      <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-2">
                Content Credentials panel
      </h3>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
        If the file has Content Credentials, this panel shows the tool that made them, the
        signing time, and whether they still match the file. A mismatch is shown in red
        and means the file was changed after signing.
      </p>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed mt-2">
        If the panel says no Content Credentials are attached, that is normal. Most images
        have none, real or AI-made. Credentials are often removed when an image is shared,
        so their absence tells you nothing either way. When the row reads Not found, a
        panel lists other clues about where the file came from, each on its own with
        what it can and cannot show.
      </p>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed mt-2">
        Jura Trace never contacts certificate authorities, in either network mode. Some
        credentials carry a certificate status response stored when they were signed; Jura
        Trace checks that on your computer and the panel says what it found. Otherwise the
        panel says revocation was not checked, because Jura Trace cannot tell whether the
        signing certificate was withdrawn after it was issued.
      </p>
    </div>

    <div id="watermark">
      <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-2">
        Watermark row (images)
      </h3>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-2">
        Jura Trace looks for an invisible TrustMark watermark of the kind the Protect page adds.
        The watermark is a random ID that carries no name. Jura Trace reports it only when it
        matches the file's own Content Credentials or this computer's watermark register.
        It never shows the ID itself.
      </p>
      <ul class="space-y-1 text-sm text-text-light dark:text-quartz leading-relaxed mb-2 list-disc pl-5">
        <li><strong class="text-text-light dark:text-text-dark">Matched:</strong>
          the row says where the match came from. A register match shows this file beside the
          register's thumbnail, so you can compare them, because someone could copy a watermark
          onto a different picture.</li>
        <li><strong class="text-text-light dark:text-text-dark">Possible watermark, not linked:</strong>
          something was read, but it matches neither the Content Credentials nor the register,
          so Jura Trace says nothing more about it.</li>
        <li><strong class="text-text-light dark:text-text-dark">No watermark found:</strong>
          watermarks can be lost through heavy cropping, editing or deliberate removal, so a
          missing watermark tells you nothing.</li>
        <li><strong class="text-text-light dark:text-text-dark">Not run:</strong>
          the reader is not installed, the Analysis Engine was not running, or the picture could
          not be read.</li>
      </ul>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
        The watermark never changes the combined signal score or the band.
      </p>
    </div>

    <div id="ai-label">
      <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-2 scroll-mt-20">
        AI label in the file (images)
      </h3>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-2">
        Some AI tools and apps write a label into the file's own details to say it was made
        with AI. China's standard for AI content labels (GB 45438-2025) asks for one, and the
        IPTC photo metadata standard has AI fields too. Jura Trace reads both in image files
        and shows what it finds in File details and in the PDF report, with the place it found it, for example
        "AIGC label in PNG text" or "IPTC: AI system used".
      </p>
      <ul class="space-y-1 text-sm text-text-light dark:text-quartz leading-relaxed mb-2 list-disc pl-5">
        <li><strong class="text-text-light dark:text-text-dark">The file says it was made with AI:</strong>
          a label was found. Anyone can add or remove a label, so it says what the file claims
          and not how the image was made. Read it with the other evidence.</li>
        <li><strong class="text-text-light dark:text-text-dark">What the label says:</strong>
          China's standard has three values: made by AI, may have been made by AI, and suspected
          of being made by AI. The last two are guesses, which are weaker than a label saying it
          was made by AI.</li>
        <li><strong class="text-text-light dark:text-text-dark">More than one label:</strong>
          the standard allows one per file. When there are several, the row also says whether
          they agree.</li>
        <li><strong class="text-text-light dark:text-text-dark">No AI label row:</strong>
          no label was found, or the file could not be read for one. Most files have none,
          sharing apps often remove file details, and a file that is too large to read is not
          read for a label. A missing label tells you nothing, so the row is not shown.</li>
      </ul>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-2">
        A label can hold a code for the maker or for the app that shared the file. Codes can
        contain personal details, so Jura Trace shows only how many characters a code has and
        never the code itself. It has no control to remove or change a label.
      </p>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
        The label never changes the combined signal score or the band. PDF, video and audio
        files have no AI label row.
      </p>
    </div>

    <div>
      <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-2">
        Forensic details (expandable)
      </h3>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-2">
        Each forensic detector appears as an expandable row. Click any row to see the full
        signal detail, including the pictures for ELA and noise analysis, matched
        clone regions for copy-move detection, and the feature breakdown for AI detection.
      </p>
      <ul class="space-y-2 mb-2">
        <li class="flex gap-2 text-sm text-text-light dark:text-quartz leading-relaxed">
          <span class="text-lapis dark:text-lapis-light flex-none">→</span>
          <span><strong class="text-text-light dark:text-text-dark">ELA picture:</strong>
          bright areas changed more when the file was saved again. Edges and fine texture are
          often bright in an untouched photo. The picture is brightened so that small
          differences can be seen, so a bright area is not by itself a large difference. When
          the differences are too small to show, a sentence takes the place of the picture. A
          file that is not a JPEG has no ELA picture, and the card says why.</span>
        </li>
        <li class="flex gap-2 text-sm text-text-light dark:text-quartz leading-relaxed">
          <span class="text-lapis dark:text-lapis-light flex-none">→</span>
          <span><strong class="text-text-light dark:text-text-dark">Noise picture:</strong>
          each square is one block of the photo. Blue blocks are smooth, and green, yellow and
          red blocks have more fine grain. The colours compare the blocks within this picture.
          They do not show how much grain the photo has.</span>
        </li>
        <li class="flex gap-2 text-sm text-text-light dark:text-quartz leading-relaxed">
          <span class="text-lapis dark:text-lapis-light flex-none">→</span>
          <span>A picture that can no longer be loaded is replaced by a sentence. Check the
          file again to see it.</span>
        </li>
      </ul>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-2">
        No picture alone shows that a file was edited. Scores and bands do not depend on how
        the pictures are drawn.
      </p>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
        A one-line summary above the cards says whether the checks agree. The full Signal
        Agreement table, check by check, is in "How was this analysed?" at the bottom of the
        result. When several independent checks flag the same concern, that is stronger
        evidence than any one check alone.
      </p>
    </div>

    <div>
      <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-2">
        Region analysis (Deep mode only)
      </h3>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
        When you run Deep mode, a region analysis section appears showing the two
        automatic regional detectors: segmented ELA and colour temperature. These divide
        the image into a grid and look for inconsistencies between regions, a key signal
        for composite images where different sections originate from different sources.
        Two further regional tools, shadow consistency and splice boundary, are available
        on demand in the same panel for manual inspection.
      </p>
    </div>

  </div>

  <!-- HLP1-066 (W48-17): made from test data, not a real check. The photo
       is the shipped practice image resaved-uncertain.jpg; its ELA image
       was computed from that file. -->
  <figure class="my-6">
    <img
      src="/help/verify-uncertain-ela.png"
      width="860"
      height="1533"
      loading="lazy"
      class="w-full max-w-2xl h-auto rounded-lg border border-border-light dark:border-border-dark"
      alt="A result for a re-saved JPEG: the band reads Uncertain, with a combined signal score of 61 out of 100 in a small ring. Under it, four rows: Content Credentials, Not found; Signs of editing, Nothing flagged; Signs of AI, Nothing flagged; File details, Inconclusive. Below are the next steps and the cards. The Signs of editing card is open at Error level analysis, which shows a dark ELA heatmap with no bright patches."
    />
    <figcaption class="mt-2 text-xs muted-help">
      Example: a photo that scored 61 (Uncertain), with the ELA row open. Made from example data.
    </figcaption>
  </figure>
</section>

<!-- ══════════════════════════════════════════════════════════════════
     7. File scope
     ══════════════════════════════════════════════════════════════════ -->
<section id="video-and-audio" class="mb-12">
  <h2 class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    7. File scope
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    Jura Trace analyses still images: JPEG, PNG, TIFF, WebP, HEIC, and AVIF.
    The image checks (camera metadata, the AI classifier, the AI image comparison, and in
    Deep mode noise, copy-move, colour temperature, DCT and Fourier) run on all of these.
    ELA, JPEG ghost and regional ELA run on JPEG files only.
  </p>

  <h3 id="document-analysis" class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-2 scroll-mt-20">
    PDF files: document mode
  </h3>
  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    PDFs are accepted in single and batch checks, the
    <code class="font-mono text-xs">jura</code> command line and the REST API. A PDF is
    analysed read only. Jura Trace checks the file's structure and its recorded history
    (the software it names as its producer, whether it has more than one saved section, whether
    it has signature fields or redaction marks, whether it declares PDF/A, and how many fonts it embeds),
    and reads its Content Credentials if it has any. The image checks do not run, and
    images inside the PDF are not examined.
  </p>
  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    The app, the PDF report and the <code class="font-mono text-xs">jura</code> command line show no score for a PDF. A number is kept with the stored result, and is in the JSON output, but it does not set the band. The band comes from its Content Credentials and from whether the file names an AI tool as the software that made it: credentials
    that declare AI generation, or that fail validation, or a file that names an AI tool, give Low Trust; valid
    credentials from a signer on a C2PA trust list give Uncertain; anything else gives
    Inconclusive. A signer on no trust list adds nothing. See
    <a href="/help/methodology#document-mode" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline">How analysis works</a>
    for the full rule.
  </p>
  <ul class="space-y-2 mb-6">
    <li class="flex gap-2 text-sm text-text-light dark:text-quartz leading-relaxed">
      <span class="text-lapis dark:text-lapis-light mt-0.5 flex-none font-semibold">→</span>
      <span>Signature fields in the PDF are listed, but Jura Trace does not check the signature.</span>
    </li>
    <li class="flex gap-2 text-sm text-text-light dark:text-quartz leading-relaxed">
      <span class="text-lapis dark:text-lapis-light mt-0.5 flex-none font-semibold">→</span>
      <span>A PDF with more than one set of Content Credentials cannot be read yet. The result says the credentials could not be read.</span>
    </li>
    <li class="flex gap-2 text-sm text-text-light dark:text-quartz leading-relaxed">
      <span class="text-lapis dark:text-lapis-light mt-0.5 flex-none font-semibold">→</span>
      <span>PDFs over 200 MB are refused.</span>
    </li>
    <li class="flex gap-2 text-sm text-text-light dark:text-quartz leading-relaxed">
      <span class="text-lapis dark:text-lapis-light mt-0.5 flex-none font-semibold">→</span>
      <span>Jura Trace never signs or watermarks PDF files.</span>
    </li>
  </ul>

  <h3 id="pdf-content-credentials" class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-2 scroll-mt-20">
    Content Credentials in PDF files
  </h3>
  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    Jura Trace reads Content Credentials in a PDF and checks their signature. The Content
    Credentials row of the result shows what it found: the signer, whether the signature
    is valid, and whether the credentials say AI was used.
  </p>
  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    Jura Trace is a C2PA Conformant Validator for JPEG, PNG, TIFF and WebP. That listing does not cover PDF.
    So what a PDF result says about Content Credentials is a reading of the file, without
    the conformance listing behind it. Weigh it with the other evidence you have.
  </p>

  <h3 id="pdf-file-details" class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-2 scroll-mt-20">
    File details for a PDF
  </h3>
  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-6">
    A PDF has no camera details. The File details row shows what the PDF records about
    itself instead: the software it names as its creator and producer, the dates it gives
    for when it was created and last changed, its PDF version and its number of pages. The row reads Found when Jura Trace read these
    details, and Could not be read when it could not. The file states these details
    itself and anyone who edits a PDF can change them, so treat them as leads. They do
    not change the band.
  </p>
  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-6">
    The PDF details may say the file has more than one saved section. Microsoft Office
    and other tools often write more than one section in a single save, and files made
    for fast viewing on the web have two by design. So this alone says nothing about
    editing, and Jura Trace does not flag it.
  </p>
  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-3">
    The PDF details in the Content Credentials card show more of what the file states.
    None of it changes the band, and none of it is flagged.
  </p>
  <ul class="space-y-2 mb-6">
    <li class="flex gap-2 text-sm text-text-light dark:text-quartz leading-relaxed">
      <span class="text-lapis dark:text-lapis-light mt-0.5 flex-none font-semibold">→</span>
      <span><strong class="font-medium">Title and author.</strong> The author is a person's name stored in the file. It is shown on the result screen and left out of the PDF report.</span>
    </li>
    <li class="flex gap-2 text-sm text-text-light dark:text-quartz leading-relaxed">
      <span class="text-lapis dark:text-lapis-light mt-0.5 flex-none font-semibold">→</span>
      <span><strong class="font-medium">The XMP record.</strong> A PDF can record its details in two places: its document information and an XMP record. Jura Trace shows both, with any history the XMP record lists. When the two disagree on the software, or give dates more than one day apart, the result says so in one sentence. A tool that updates one place and not the other can cause this.</span>
    </li>
    <li class="flex gap-2 text-sm text-text-light dark:text-quartz leading-relaxed">
      <span class="text-lapis dark:text-lapis-light mt-0.5 flex-none font-semibold">→</span>
      <span><strong class="font-medium">Redaction marks.</strong> A redaction mark is an area marked for removal. The content is removed when the tool applies the mark, so the text under a mark that is not yet applied may still be in the file. Jura Trace counts these marks. It does not read what is under them.</span>
    </li>
    <li class="flex gap-2 text-sm text-text-light dark:text-quartz leading-relaxed">
      <span class="text-lapis dark:text-lapis-light mt-0.5 flex-none font-semibold">→</span>
      <span><strong class="font-medium">Signatures.</strong> For each signature, the result gives the signer name and signing time the file states, and how much of the file the signature covers: the whole file, or up to a given byte, with the number of later saves added after signing. A later signature or timestamp is a common reason for a later save. An empty signature box is not counted as a signature. Jura Trace does not check who the signer is or whether their certificate is trusted.</span>
    </li>
  </ul>

  <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-2">
    Video and audio: Content Credentials only
  </h3>
  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    MP4 and MOV video and M4A audio are accepted in single and batch checks, the
    <code class="font-mono text-xs">jura</code> command line and the REST API. Jura Trace reads
    and validates any Content Credentials in the file. It does not examine the pictures or the
    sound for AI or editing, and the result says so first. There is no score, and the band comes
    from the Content Credentials alone. Credentials that declare AI generation, or that fail validation,
    give Low Trust; valid credentials from a signer on a C2PA trust list give Uncertain;
    anything else gives Inconclusive.
  </p>
  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-6">
    Most video and audio shared through messaging apps or social media arrives with its
    Content Credentials removed, so finding none tells you nothing about the recording itself.
    The C2PA conformance listing covers JPEG, PNG, TIFF and WebP, not video or audio.
  </p>

  <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-4 mb-6">
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
      <strong class="text-text-light dark:text-text-dark">Other video, audio and documents are not supported in this release.</strong>
      WebM, MKV, WAV, MP3 and other audio files are left out of the file picker. Sent through the
      REST API, or named on its own on the <code class="font-mono text-xs">jura</code> command line, such a file is treated like
      MP4: no examination of the pictures or sound, and no score. DOCX, TXT, CSV and other Office
      files are left out of the file picker too, and batch checks, the command line and the REST API
      refuse them.
    </p>
  </div>
</section>

<!-- ══════════════════════════════════════════════════════════════════
     8. Investigate further
     ══════════════════════════════════════════════════════════════════ -->
<section id="investigate-further" class="mb-12">
  <h2 class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    8. Investigate further
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    An Uncertain or Inconclusive result is not the end of the investigation. Jura Trace provides tools
    and guidance to help you dig deeper.
  </p>

  <div class="space-y-5">

    <div>
      <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-2">
        Reverse image search
      </h3>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-2">
        Reverse image search looks for other pages on the web that show the image you are
        checking. It can help you find earlier copies, where the image first appeared, or
        other places it has been published. It uses Google Cloud Vision with your own API key,
        which you add in Settings, Reverse image search.
      </p>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-2">
        It works only in Enhanced network mode, and only for an image file on your computer:
        not for a URL check or the practice images. Choose <strong>Search with Google</strong>
        under the results. Jura Trace asks you before every search, and sends nothing until
        you choose <strong>Send to Google and search</strong>. Google accepts images up to
        7 MB, and Jura Trace allows 50 searches a day.
      </p>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-2">
        The results list the pages Google found, grouped as the same image, part of it, or
        similar images. Each shows the site, the page title and its address as text. Nothing
        from those pages is loaded in Jura Trace; a page opens in your browser only when you
        choose it. The results show where else an image appears. They do not show whether it is real or who made it, and they do not change the combined signal score.
      </p>
      <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-4">
        <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
          <strong class="text-text-light dark:text-text-dark">Privacy note:</strong>
          A search sends a copy of the image to Google, under your Google account, and Google's
          terms apply. Jura Trace removes the location, camera serial numbers and Content
          Credentials from the copy first; the picture, any caption, the time it was taken and
          the camera model still go. If they cannot be removed, nothing is sent. Jura Labs does not see it. If the image is confidential, unpublished, or could
          put someone at risk, do not search with it.
        </p>
      </div>
    </div>

    <div>
      <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-2">
        Manual visual inspection: eight checks
      </h3>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-3">
        Automated detectors can miss artefacts that a careful human reviewer will spot.
        Run through these eight checks for any image where the result is Uncertain or
        Inconclusive, or where the case is high-stakes. The checks are designed for trained reviewers
        but are accessible to any careful observer.
      </p>
      <ol class="space-y-3 text-sm text-text-light dark:text-quartz leading-relaxed list-decimal pl-5">
        <li>
          <strong class="text-text-light dark:text-text-dark">Text rendering.</strong>
          Are text elements clear, correctly spelled, and properly aligned? AI-generated
          images frequently produce garbled, misspelled, or nonsensical text. Look for
          floating letters, incorrect words, or blended characters.
        </li>
        <li>
          <strong class="text-text-light dark:text-text-dark">Hand and finger anatomy.</strong>
          Do hands have the right number of fingers? Older AI tools often got this wrong;
          recent ones rarely do, so a correct hand tells you nothing. AI image generators
          have produced hands with extra, fused, or missing fingers, and joints that bend
          at implausible angles.
        </li>
        <li>
          <strong class="text-text-light dark:text-text-dark">Skin texture.</strong>
          Does skin show natural pores, lines, and imperfections? Synthetically generated
          skin often appears unnaturally smooth, overly blended, or symmetrical in ways
          real skin is not.
        </li>
        <li>
          <strong class="text-text-light dark:text-text-dark">Geometric perspective.</strong>
          Do parallel lines converge naturally? Is perspective consistent across the entire
          scene? Look for objects that appear to be at incompatible scales, or architecture
          whose geometry does not hold up under scrutiny.
        </li>
        <li>
          <strong class="text-text-light dark:text-text-dark">Shadow direction.</strong>
          Are shadows consistent across all objects in the scene? Shadows cast by different
          objects should all originate from the same light source. Inconsistent shadow
          directions are a common sign of compositing.
        </li>
        <li>
          <strong class="text-text-light dark:text-text-dark">Reflections.</strong>
          Are reflections present where expected and physically correct? Reflective
          surfaces (water, glass, metal) should mirror their surroundings accurately.
          Missing or distorted reflections suggest manipulation or generation.
        </li>
        <li>
          <strong class="text-text-light dark:text-text-dark">Background detail.</strong>
          Are background elements sharp and free of blending artefacts or repeating
          patterns? AI-generated backgrounds often contain copy-move artefacts, mismatched
          detail levels, or implausible geometry at the edges of objects.
        </li>
        <li>
          <strong class="text-text-light dark:text-text-dark">Contextual logic.</strong>
          Does the scene make logical sense overall? Consider whether the combination of
          objects, people, environment, and lighting is physically plausible and
          contextually coherent.
        </li>
      </ol>
      
    </div>

    <div>
      <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-2">
        Re-run in a deeper mode
      </h3>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
        If Quick mode gave an Uncertain or Inconclusive result and you want the full set of
        regional checks, use the mode selector to switch to Deep and run the analysis again. You
        do not need to re-import the file.
      </p>
    </div>

    <div>
      <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-2">
        Report a wrong result
      </h3>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
        If you think a result is wrong, tell us through Feedback in the menu, or by
        email to feedback@juralabs.org. Nothing is sent automatically, and the file is
        not sent unless you choose to attach it.
      </p>
    </div>

  </div>

  <!-- ── On-demand Investigation Tools ───────────────────────────── -->
  <div class="mt-8">

    <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-3">
            On-demand investigation tools
    </h3>

    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      Three forensic detectors do not run automatically. They are triggered by
      clicking the corresponding button in the results panel. Running them
      <strong class="text-text-light dark:text-text-dark">does not change the combined signal score</strong>
      already shown: they are for cross-examination only, excluded from automatic
      scoring because they produce higher false-positive rates on everyday photographs.
    </p>

    <div class="space-y-4">

      <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-5">
        <p class="text-sm font-semibold text-text-light dark:text-text-dark mb-2">
                    Neighbouring pixels (NPR)
        </p>
        <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
          Analyses local pixel correlations for signatures characteristic of
          AI-generation artefacts. Natural photographs show predictable spatial
          correlations; generative model output often disrupts them. The result
          includes a heatmap showing regions of anomalous correlation and a
          summary score. Takes approximately 5 to 15 seconds.
        </p>
      </div>

      <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-5">
        <p class="text-sm font-semibold text-text-light dark:text-text-dark mb-2">
                    Shadow consistency
        </p>
        <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
          Checks whether shadows across the image originate from a consistent light
          source. Composited images frequently combine regions photographed under
          different lighting conditions, producing shadows that point in different
          directions. The detector segments the image and compares shadow angles
          between regions. Takes approximately 5 to 20 seconds.
        </p>
      </div>

      <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-5">
        <p class="text-sm font-semibold text-text-light dark:text-text-dark mb-2">
                    Splice boundary
        </p>
        <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
          Looks for the cut edges that appear when regions from different source images
          are composited together. Splice boundaries often leave a detectable transition
          in noise texture, colour response, or compression characteristics. The result
          includes a heatmap marking candidate splice locations. Takes approximately
          5 to 20 seconds.
        </p>
      </div>

    </div>
  </div>

  <!-- ── Image Viewing ─────────────────────────────────────────────── -->
  <div class="mt-8">

    <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-3">
            Image viewing
    </h3>

    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      Forensic heatmaps from automatic detectors (ELA, noise, copy-move, segmented ELA,
      and others) are displayed inline in each detector's expanded row. Two viewing
      affordances are available for closer inspection.
    </p>

    <div class="space-y-4">

      <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-5">
        <p class="text-sm font-semibold text-text-light dark:text-text-dark mb-2">
          Heatmap zoom
        </p>
        <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
          Click a picture to enlarge it. The enlarged ELA picture is up to 1600 pixels on
          its long side.
          Use this when you need to examine a specific region of a forensic visualisation
          more closely.
        </p>
      </div>

      <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-5">
        <p class="text-sm font-semibold text-text-light dark:text-text-dark mb-2">
          Full-size image overlay
        </p>
        <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
          Click the submitted image at the top of the results panel to view it at full
          resolution. Press Escape or click outside the image to close. No analysis is
          re-run; this is a display-only affordance.
          A signed or watermarked copy opened from
          the Protect page shows its preview here too. If a preview cannot be loaded, the page
          says &ldquo;The preview could not be shown. The checks still ran.&rdquo;
        </p>
      </div>

    </div>
  </div>

</section>

<!-- ══════════════════════════════════════════════════════════════════
     9. Exporting results
     ══════════════════════════════════════════════════════════════════ -->
<section id="exporting-results" class="mb-12">
  <h2 class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    9. Exporting results
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-6">
    Once analysis is complete, use <strong class="text-text-light dark:text-text-dark">Save evidence</strong>
    at the bottom of the result. It offers the PDF report (Short or Full), the case files as
    a ZIP, and a signed record of the result (the Examination Record).
  </p>

  <!-- ── Analyst Declaration ──────────────────────────────────────── -->
  <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-5 mb-6">
    <p class="text-sm font-semibold text-text-light dark:text-text-dark mb-2">
            Analyst declaration
    </p>
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-3">
      Before you export, you can add your name, organisation, case reference and date. They
      appear at the top of the PDF report, so readers know who did the check.
    </p>
    <ul class="space-y-2 mb-3">
      <li class="flex gap-2 text-sm text-text-light dark:text-quartz leading-relaxed">
        <span class="text-lapis dark:text-lapis-light mt-0.5 flex-none font-semibold">→</span>
        <span>The declaration is saved locally and pre-filled on the next export, so you do not need to re-enter your details each time.</span>
      </li>
      <li class="flex gap-2 text-sm text-text-light dark:text-quartz leading-relaxed">
        <span class="text-lapis dark:text-lapis-light mt-0.5 flex-none font-semibold">→</span>
        <span>The PDF comes in two lengths, Short and Full. A report laid out to follow the <a href="/help/berkeley-protocol" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline">Berkeley Protocol</a> on Digital Open Source Investigations is planned but not available yet. No report makes the result legal evidence (see What a check cannot show on the <a href="/help/methodology#limitations" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline">How analysis works</a> page).</span>
      </li>
    </ul>
    <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-4">
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
        <strong class="text-text-light dark:text-text-dark">Note:</strong>
        The analyst declaration fields are optional. If you leave them blank, the PDF report
        is generated without a declaration header. No declaration data is stored externally
        or transmitted; it remains in application local storage on your device.
      </p>
    </div>
  </div>

  <div class="space-y-5 mb-6">

    <div>
      <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-2">
        PDF trust report
      </h3>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-2">
        A formatted document containing the band, combined signal score, investigation mode, a
        summary of each detector's findings, camera metadata, and Content Credentials details where
        present. The PDF also records the Jura Trace version and the date and time of
        analysis. The ELA, noise and AI classifier pictures in the report each carry a line
        saying they are brightened or scaled for display.
      </p>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
        Use the PDF report when you need a human-readable record to share with a colleague,
        attach to a story, or submit to an editorial standards process.
      </p>
    </div>

    <div>
      <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-2">
        ZIP case export
      </h3>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-2">
        A compressed archive containing the full machine-readable result data (JSON), the
        method notes and the pictures from the checks. A README in the pictures folder says
        what each picture shows and how it is brightened or scaled for display. Jura Trace does not copy the
        original file into the archive. Add it yourself if you need it.
      </p>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
        Use the ZIP export when you are archiving a case, passing a case to a colleague or adviser,
        or sharing a full investigation record with another analyst.
      </p>
    </div>

  </div>

  <div class="overflow-x-auto">
    <table class="w-full text-sm border-collapse">
      <thead>
        <tr class="border-b border-border-light dark:border-border-dark">
          <th class="text-left py-2 pr-4 text-text-light dark:text-text-dark font-semibold">Export format</th>
          <th class="text-left py-2 pr-4 text-text-light dark:text-text-dark font-semibold">Best for</th>
          <th class="text-left py-2 text-text-light dark:text-text-dark font-semibold">Contains</th>
        </tr>
      </thead>
      <tbody class="muted-help">
        <tr class="border-b border-border-light/50 dark:border-border-dark/50">
          <td class="py-2 pr-4 font-semibold text-text-light dark:text-text-dark align-top">PDF report (Short or Full)</td>
          <td class="py-2 pr-4 align-top">Sharing with non-technical colleagues, editorial review</td>
          <td class="py-2 align-top">Band, score, detector summaries, metadata, Content Credentials</td>
        </tr>
        <tr>
          <td class="py-2 pr-4 font-semibold text-text-light dark:text-text-dark align-top">ZIP export</td>
          <td class="py-2 pr-4 align-top">Archiving, full investigation handover</td>
          <td class="py-2 align-top">Result data (JSON), method notes and the pictures from the checks</td>
        </tr>
      </tbody>
    </table>
  </div>
</section>

<!-- ══════════════════════════════════════════════════════════════════
     10. Weather Context
     ══════════════════════════════════════════════════════════════════ -->
<section id="weather-context" class="mb-12">
  <h2 class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    10. Weather context lookup
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    When an image carries both GPS coordinates and a capture timestamp in its EXIF data,
    a <strong class="text-text-light dark:text-text-dark">Weather context</strong> lookup
    is available in the Geolocation &amp; Temporal panel of the results view. This is a
    manual corroboration aid, not an automatic detector. It does not contribute to the
    combined signal score.
  </p>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    The lookup retrieves historical weather data (temperature, conditions, precipitation,
    and cloud cover) for the image's GPS coordinates and capture date from the
    Open-Meteo historical archive. You can compare the reported conditions against what is
    visible in the image: an image claiming to be a sunny outdoor scene at a given
    location and date should be consistent with the historical weather record for that
    place and time. A significant discrepancy is worth investigating further.
  </p>

  <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-4 mb-4">
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-2">
      <strong class="text-text-light dark:text-text-dark">Requirements.</strong>
      Weather context needs all three of these:
    </p>
    <ul class="space-y-1 text-sm text-text-light dark:text-quartz leading-relaxed pl-4">
      <li class="flex gap-2">
        <span class="text-lapis dark:text-lapis-light flex-none font-semibold">→</span>
        <span>GPS latitude and longitude present in the image's EXIF data.</span>
      </li>
      <li class="flex gap-2">
        <span class="text-lapis dark:text-lapis-light flex-none font-semibold">→</span>
        <span>A capture date/time present in the image's EXIF data.</span>
      </li>
      <li class="flex gap-2">
        <span class="text-lapis dark:text-lapis-light flex-none font-semibold">→</span>
        <span>Enhanced network mode on in Settings (it is on by default). The lookup sends the
        image's GPS position and date in one request to the Open-Meteo public service.</span>
      </li>
    </ul>
  </div>

  <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-4">
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
      <strong class="text-text-light dark:text-text-dark">This is a corroboration tool, not evidence.</strong>
      Historical weather data is accurate to broad regional conditions. Microclimatic
      variation, indoor scenes, and studio photography are not captured. Use weather context
      as a supplementary cross-reference alongside the forensic signals, not as a
      standalone finding.
    </p>
  </div>
</section>

<!-- ── Next steps ─────────────────────────────────────────────────── -->
<div class="earth-line mb-8" role="separator" aria-hidden="true"></div>

<section aria-label="Next steps" class="mb-4">
  <h2 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-3">
    Next steps
  </h2>
  <ul class="space-y-2 text-sm">
    <li>
      <a href="/help/methodology"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
                How analysis works
      </a>
      <span class="muted-help">: the full technical methodology behind every detector and combined signal score component</span>
    </li>
    <li>
      <a href="/help/glossary"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        Glossary
      </a>
      <span class="muted-help">: definitions of ELA, NPR, pHash, C2PA, and all other technical terms</span>
    </li>
    <li>
      <a href="/help/personas"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
                Usage guides
      </a>
      <span class="muted-help">: practical workflows for museum curators, journalists, and fact-checkers</span>
    </li>
    <li>
      <a href="/help/protect"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
                Protecting your content
      </a>
      <span class="muted-help">: add Content Credentials to your own images</span>
    </li>
  </ul>
</section>
