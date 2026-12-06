<script lang="ts">
  // No reactive state needed — this is a static help page.
  // Section IDs are used for deep linking from contextual help buttons.
</script>

<!-- ── Page header ────────────────────────────────────────────────── -->
<header class="mb-8">
  <h1 class="text-3xl font-heading text-text-light dark:text-text-dark tracking-heading mb-3">
    Verifying Content Authenticity
  </h1>
  <p class="text-base text-text-light dark:text-quartz leading-relaxed max-w-2xl">
    The Verify section examines a file through multiple independent analysis signals and
    returns a verdict alongside a detailed breakdown. Every layer of the investigation,
    from EXIF anomalies to deep-learning AI detection, runs entirely on your device. No
    file data leaves Jura Trace.
  </p>
</header>

<!-- Earth-line divider -->
<div class="earth-line mb-8" role="separator" aria-hidden="true"></div>

<!-- ── Table of contents ───────────────────────────────────────────── -->
<nav aria-label="Page contents" class="mb-10">
  <p class="text-xs section-label uppercase tracking-widest mb-3">
    On this page
  </p>
  <ol class="space-y-1 text-sm">
    <li>
      <a href="#what-verify-does"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        1. What Verify Does
      </a>
    </li>
    <li>
      <a href="#input-methods"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        2. Input Methods
      </a>
    </li>
    <li>
      <a href="#investigation-modes"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        3. Investigation Modes
      </a>
    </li>
    <li>
      <a href="#trust-score"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        4. Understanding the Trust Score
      </a>
    </li>
    <li>
      <a href="#verdicts"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        5. Understanding Verdicts
      </a>
    </li>
    <li>
      <a href="#reading-results"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        6. Reading the Results
      </a>
    </li>
    <li>
      <a href="#video-and-audio"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        7. File Scope
      </a>
    </li>
    <li>
      <a href="#investigate-further"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        8. Investigate Further
      </a>
    </li>
    <li>
      <a href="#exporting-results"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        9. Exporting Results
      </a>
    </li>
    <li>
      <a href="#document-analysis"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        10. Weather Context Lookup
      </a>
    </li>
  </ol>
</nav>

<!-- ══════════════════════════════════════════════════════════════════
     1. What Verify Does
     ══════════════════════════════════════════════════════════════════ -->
<section id="what-verify-does" class="mb-12">
  <h2 class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    1. What Verify Does
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    When you submit a file for verification, Jura Trace runs it through several distinct
    analysis layers, each looking for different types of evidence. The results are combined
    into a single trust score and a three-way verdict.
  </p>

  <ul class="space-y-3 mb-6 text-sm text-text-light dark:text-quartz leading-relaxed">
    <li class="flex gap-3">
      <span class="text-lapis dark:text-lapis-light flex-none font-semibold mt-0.5">→</span>
      <span>
        <strong class="text-text-light dark:text-text-dark">C2PA credential checking</strong>:
        reads any embedded C2PA provenance manifest and verifies the content hash against
        the current file data.
      </span>
    </li>
    <li class="flex gap-3">
      <span class="text-lapis dark:text-lapis-light flex-none font-semibold mt-0.5">→</span>
      <span>
        <strong class="text-text-light dark:text-text-dark">EXIF metadata analysis</strong>:
        checks the metadata embedded in the file for internal inconsistencies and anomalies
        that may indicate manipulation.
      </span>
    </li>
    <li class="flex gap-3">
      <span class="text-lapis dark:text-lapis-light flex-none font-semibold mt-0.5">→</span>
      <span>
        <strong class="text-text-light dark:text-text-dark">Image forensic analysis</strong>:
        a suite of detectors (ELA, segmented ELA, noise analysis, copy-move detection,
        JPEG Ghost, and colour temperature) that look for traces of
        compositing, re-touching, or format manipulation at the pixel level. Three further
        detectors (NPR, shadow consistency, splice boundary) are available on demand.
      </span>
    </li>
    <li class="flex gap-3">
      <span class="text-lapis dark:text-lapis-light flex-none font-semibold mt-0.5">→</span>
      <span>
        <strong class="text-text-light dark:text-text-dark">AI-generation detection</strong>:
        a trained ensemble classifier that distinguishes characteristics common to
        AI-generated images from those of camera-captured photographs.
      </span>
    </li>
  </ul>

  <!-- Callout: local-first -->
  <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-4">
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
      <strong class="text-text-light dark:text-text-dark">All analysis is local.</strong>
      No file data, no metadata, and no analysis results are sent to any external server.
      The forensic pipeline runs on your device using the Analysis Engine and the Rust
      core engine.
    </p>
  </div>
</section>

<!-- ══════════════════════════════════════════════════════════════════
     2. Input Methods
     ══════════════════════════════════════════════════════════════════ -->
<section id="input-methods" class="mb-12">
  <h2 class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    2. Input Methods
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    The Verify page offers three ways to submit content for analysis. Select an input method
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
        will still be handled correctly. Verify accepts JPEG, PNG, TIFF, WebP, HEIC and
        AVIF images, and PDF files in a read only document mode (see
        <a href="#video-and-audio" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline">File Scope</a>
        below). Video and audio files are not supported in this release.
      </p>
    </div>

    <div>
      <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-2">
        Batch
      </h3>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-3">
        Drag multiple files or a folder onto the Verify drop zone, or use the file picker to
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
          <span>Results appear in a summary table showing the verdict, trust score, and key findings for each file. A PDF shows its band and no score.</span>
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
  </div>
</section>

<!-- ══════════════════════════════════════════════════════════════════
     3. Investigation Modes
     ══════════════════════════════════════════════════════════════════ -->
<section id="investigation-modes" class="mb-12">
  <h2 class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    3. Investigation Modes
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
          <td class="py-3 pr-4 font-semibold text-text-light dark:text-text-dark align-top">Standard</td>
          <td class="py-3 pr-4 align-top whitespace-nowrap">~15 s</td>
          <td class="py-3">
            EXIF anomaly analysis, C2PA credential check, ELA (Error Level Analysis),
            AI-generation detection (GBM v4 + AI image probe ensemble), and CLIP
            detection, which shows the probe&#8217;s score
          </td>
        </tr>
        <tr>
          <td class="py-3 pr-4 font-semibold text-text-light dark:text-text-dark align-top">Deep</td>
          <td class="py-3 pr-4 align-top whitespace-nowrap">~60 s</td>
          <td class="py-3">
            All Standard detectors, plus: noise analysis, copy-move detection,
            JPEG ghost, segmented ELA (8 × 8 regional grid), and colour temperature
            analysis. The three on-demand investigation tools (NPR, shadow consistency,
            splice boundary) can also be run manually in Deep mode. Recommended for
            suspected composites, digitised archive material, or any content where
            Standard returns an inconclusive result.
          </td>
        </tr>
      </tbody>
    </table>
  </div>

  <!-- Tip: which mode to use -->
  <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-4">
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
      <strong class="text-text-light dark:text-text-dark">Not sure which to choose?</strong>
      Start with Standard. If the result is inconclusive and the content is high-stakes,
      re-run in Deep mode. This is the mode to use for legal evidence handling,
      institutional acquisition, or digitised archive material.
    </p>
  </div>
</section>

<!-- ══════════════════════════════════════════════════════════════════
     4. Understanding the Trust Score
     ══════════════════════════════════════════════════════════════════ -->
<section id="trust-score" class="mb-12">
  <h2 class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    4. Understanding the Trust Score
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    The trust score is a percentage (0–100%) that expresses how much provenance evidence
    Jura Trace found in favour of the content being authentic. It is displayed as a
    coloured bar and a number at the top of the results panel.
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
          <td class="py-2 pr-4">71–100%</td>
          <td class="py-2">Strong provenance evidence. Multiple signals are consistent with authenticity.</td>
        </tr>
        <tr class="border-b border-border-light/50 dark:border-border-dark/50">
          <td class="py-2 pr-4 font-semibold text-amber-dark dark:text-amber-light">Moderate</td>
          <td class="py-2 pr-4">40–70%</td>
          <td class="py-2">Mixed or limited evidence. Some signals are normal; others are flagged. Use with caution.</td>
        </tr>
        <tr>
          <td class="py-2 pr-4 font-semibold text-cinnabar-dark dark:text-cinnabar-light">Low Trust</td>
          <td class="py-2 pr-4">0–39%</td>
          <td class="py-2">Significant anomalies detected. Multiple signals suggest manipulation or synthetic origin.</td>
        </tr>
      </tbody>
    </table>
  </div>

  <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-3">
    How the score is calculated
  </h3>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-3">
    The trust score combines five components in a defined order. No single
    component can override the others when it strongly disagrees with the
    evidence. The full walkthrough lives on the
    <a href="/help/methodology#scoring-formula" class="text-lapis dark:text-lapis-light underline decoration-lapis/30 hover:decoration-lapis">methodology page</a>;
    the summary below is what you need to read a result quickly.
  </p>

  <ol class="space-y-2 mb-4 text-sm text-text-light dark:text-quartz leading-relaxed list-decimal list-inside pl-2">
    <li>
      <strong class="text-text-light dark:text-text-dark">Forensic signal analysis (primary):</strong>
      worst-case across pixel-level detectors (ELA, noise, copy-move, JPEG ghost,
      deepfake ensemble, segmented ELA, colour temperature). Worst-case prevents a
      single strong negative signal from being averaged away.
    </li>
    <li>
      <strong class="text-text-light dark:text-text-dark">EXIF metadata consistency (corroborating, capped at 20%):</strong>
      camera make and model, GPS, software, timestamps, plus injection-detection
      rules. Capped at 20% because EXIF is trivially editable and frequently
      stripped by social platforms.
    </li>
    <li>
      <strong class="text-text-light dark:text-text-dark">C2PA provenance adjustment:</strong>
      +0.10 for a valid manifest from a signer on a C2PA trust list, -0.25 when the manifest itself declares AI
      generation.
    </li>
    <li>
      <strong class="text-text-light dark:text-text-dark">Composite-evidence cap (0.55):</strong>
      when two regional detectors agree, total trust is capped at 55% regardless
      of the weighted sum.
    </li>
    <li>
      <strong class="text-text-light dark:text-text-dark">Deepfake verdict ceiling:</strong>
      synthetic-high caps at 25%, synthetic-medium at 35%, synthetic-low at 45%,
      inconclusive at 55%. Screenshots and documents bypass this ceiling.
    </li>
  </ol>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    When two or more regional detectors fire together (for example, segmented ELA and shadow
    inconsistency in the same image), the forensic contribution is amplified to reflect the
    compounding evidence, up to a maximum cap. This prevents a single marginal signal from
    dominating the score whilst still surfacing genuine multi-signal anomalies.
  </p>

  <!-- Important caveat -->
  <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-4">
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
      <strong class="text-text-light dark:text-text-dark">The trust score is not a guarantee.</strong>
      A score of 85% does not mean the content is definitely authentic. A score of 20% does
      not mean it is definitely synthetic. The score reflects the weight of available
      evidence, which is always incomplete. Use it alongside your own professional judgement
      and additional investigation where appropriate.
    </p>
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mt-2">
      For a full explanation of every detector and its weighting, see
      <a href="/help/methodology" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline">
        How Analysis Works
      </a>.
    </p>
  </div>
</section>

<!-- ══════════════════════════════════════════════════════════════════
     5. Understanding Verdicts
     ══════════════════════════════════════════════════════════════════ -->
<section id="verdicts" class="mb-12">
  <h2 class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    5. Understanding Verdicts
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    Jura Trace returns one of three verdicts, shown in the verdict badge at the top of the
    results panel. The verdict is determined by the AI-detection ensemble (specifically by
    the deepfake score), not by the trust score. The two figures are related but independent.
  </p>

  <div class="space-y-4 mb-6">
    <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-4">
      <div class="flex items-center gap-3 mb-2">
        <span class="inline-block px-2 py-0.5 rounded text-xs font-semibold bg-malachite text-white dark:bg-malachite-light dark:text-obsidian">
          Authentic
        </span>
      </div>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
        The AI-detection ensemble found no significant indicators of synthetic generation.
        The deepfake score is below 0.30. This verdict means the detectors are consistent
        with a camera-captured or otherwise non-AI-generated image. It does not rule out
        human editing or compositing.
      </p>
    </div>

    <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-4">
      <div class="flex items-center gap-3 mb-2">
        <span class="inline-block px-2 py-0.5 rounded text-xs font-semibold bg-amber text-obsidian dark:bg-amber-light dark:text-obsidian">
          Inconclusive
        </span>
      </div>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
        The deepfake score falls between 0.30 and 0.65. Evidence is present but not
        sufficient to make a confident determination. <strong class="text-text-light dark:text-text-dark">Inconclusive
        is the most common and expected outcome for real-world content.</strong> Many authentic
        photographs (particularly those that have been edited, cropped, or heavily
        compressed) will return an inconclusive result. Treat it as a signal to investigate
        further, not as evidence of manipulation.
      </p>
    </div>

    <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-4">
      <div class="flex items-center gap-3 mb-2">
        <span class="inline-block px-2 py-0.5 rounded text-xs font-semibold bg-cinnabar text-white dark:bg-cinnabar-light dark:text-obsidian">
          Synthetic
        </span>
      </div>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
        The deepfake score exceeds 0.65 in the
        file metadata. The detectors found strong indicators consistent with AI-generated
        content. This verdict warrants careful review and corroboration before acting on it.
      </p>
    </div>
  </div>

  <!-- Tip: verdicts vs trust score -->
  <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-4">
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
      <strong class="text-text-light dark:text-text-dark">Verdict and trust score can diverge.</strong>
      An image may return an <em>Authentic</em> verdict (low deepfake score) but a low trust
      score (many EXIF anomalies). Conversely, a <em>Synthetic</em> verdict with a moderate
      trust score may indicate AI-assisted editing rather than full AI generation. Read both
      together for the most complete picture.
    </p>
  </div>
</section>

<!-- ══════════════════════════════════════════════════════════════════
     6. Reading the Results
     ══════════════════════════════════════════════════════════════════ -->
<section id="reading-results" class="mb-12">
  <h2 class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    6. Reading the Results
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-6">
    Once analysis completes, the results panel unfolds below the input area. It is organised
    into sections you can work through from top to bottom.
  </p>

  <div class="space-y-6">

    <div>
      <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-2">
        Verdict badge and trust score bar
      </h3>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
        The verdict badge (Authentic / Inconclusive / Synthetic) and the trust score bar
        appear at the very top of the results. A confidence indicator shows how many
        detectors contributed to the verdict. A higher count means more evidence was
        available.
      </p>
    </div>

    <div>
      <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-2">
        Metadata section
      </h3>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
        Shows the file's EXIF data and any anomalies detected. Each anomaly is listed with a
        brief explanation of why it is considered unusual. A higher number of anomalies
        contributes to a lower EXIF trust contribution.
      </p>
    </div>

    <div>
      <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-2">
        C2PA credential panel
      </h3>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
        If a C2PA manifest is present, this panel shows the claim generator, signing
        timestamp, and whether the content hash is valid. A hash mismatch is shown in red
        and means the file has been modified after signing.
      </p>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed mt-2">
        If the panel says no Content Credentials are attached, that is normal. Most images
        have none, real or AI-made. Credentials are often removed when an image is shared,
        so their absence tells you nothing either way.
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
        The watermark is a random ID that carries no name. Verify reports it only when it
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
          missing watermark proves nothing.</li>
        <li><strong class="text-text-light dark:text-text-dark">Not run:</strong>
          the reader is not installed, the Analysis Engine was not running, or the picture could
          not be read.</li>
      </ul>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
        The watermark never changes the trust score or the verdict.
      </p>
    </div>

    <div>
      <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-2">
        Forensic details (expandable)
      </h3>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-2">
        Each forensic detector appears as an expandable row. Click any row to see the full
        signal detail, including visualisation heatmaps for ELA and noise analysis, matched
        clone regions for copy-move detection, and the feature breakdown for AI detection.
      </p>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
        The Signal Agreement panel summarises which detectors agree and which disagree.
        When multiple independent detectors flag the same concern, the agreement is stronger
        evidence than any single signal alone.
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

  <div class="text-xs muted-help italic my-2" role="note">
    Visual guide: Results panel with an Inconclusive verdict badge, a 61% trust score bar, EXIF anomalies highlighted, and an expanded ELA forensic row with heatmap.
  </div>
</section>

<!-- ══════════════════════════════════════════════════════════════════
     7. File Scope
     ══════════════════════════════════════════════════════════════════ -->
<section id="video-and-audio" class="mb-12">
  <h2 class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    7. File Scope
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    Jura Trace analyses still images: JPEG, PNG, TIFF, WebP, HEIC, and AVIF.
    The full forensic pipeline (ELA, noise, copy-move, deepfake detection, JPEG Ghost,
    segmented ELA, colour temperature, CLIP) applies to these formats.
  </p>

  <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-2">
    PDF files: document mode
  </h3>
  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    PDFs are accepted in single and bulk verify, the
    <code class="font-mono text-xs">jura</code> command line and the REST API. A PDF is
    analysed read only. Jura Trace checks the file's structure and its recorded history
    (the software it names as its producer, whether it was saved more than once, whether
    it has signature fields or redaction marks, whether it declares PDF/A, and how many fonts it embeds),
    and reads its Content Credentials if it has any. The image checks do not run, and
    images inside the PDF are not examined.
  </p>
  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    A PDF gets no score. Its band comes from its Content Credentials alone: credentials
    that declare AI generation, or that fail validation, give Low Trust; valid
    credentials from a signer on a C2PA trust list give Uncertain; anything else gives
    Inconclusive. A signer on no trust list adds nothing. See
    <a href="/help/methodology#document-mode" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline">How Analysis Works</a>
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
    <li class="flex gap-2 text-sm text-text-light dark:text-quartz leading-relaxed">
      <span class="text-lapis dark:text-lapis-light mt-0.5 flex-none font-semibold">→</span>
      <span>Jura Trace is a C2PA Conformant Validator for JPEG, PNG, TIFF and WebP. That listing does not cover PDF.</span>
    </li>
  </ul>

  <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-4 mb-6">
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
      <strong class="text-text-light dark:text-text-dark">Video, audio and other documents are not supported in this release.</strong>
      MP4, MOV, WAV, MP3, DOCX, TXT, CSV and other Office files are left out of the file
      picker, and bulk verify, the command line and the REST API refuse them.
    </p>
  </div>
</section>

<!-- ══════════════════════════════════════════════════════════════════
     8. Investigate Further
     ══════════════════════════════════════════════════════════════════ -->
<section id="investigate-further" class="mb-12">
  <h2 class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    8. Investigate Further
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    An inconclusive result is not the end of the investigation. Jura Trace provides tools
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
        choose it. The results show where else an image appears. They do not show whether it
        is authentic or who made it, and they do not change the trust score.
      </p>
      <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-4">
        <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
          <strong class="text-text-light dark:text-text-dark">Privacy note:</strong>
          A search sends the image to Google, under your Google account, and Google's terms
          apply. Jura Labs does not see it. If the image is confidential, unpublished, or could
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
        Run through these eight checks for any image where the verdict is inconclusive
        or where the case is high-stakes. The checks are designed for trained reviewers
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
          Do hands have the correct number of fingers with natural proportions? AI image
          generators commonly produce hands with extra, fused, or missing fingers, and
          joints that bend at implausible angles.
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
      <p class="text-xs muted-help leading-relaxed mt-3 italic">
        These checks were previously available as an interactive in-app component. They were
        moved to the help docs in April 2026 because forensic visual inspection is reference
        material that benefits from being browseable and printable, not a fillable form.
      </p>
    </div>

    <div>
      <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-2">
        Re-run in a deeper mode
      </h3>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
        If Standard mode returned inconclusive and you want the full set of regional
        detectors, use the mode selector to switch to Deep and run the analysis again. You
        do not need to re-import the file.
      </p>
    </div>

    <div>
      <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-2">
        Report a false positive
      </h3>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
        If you believe a result is incorrect (for example, a known authentic photograph
        returned a Synthetic verdict), use the "Report False Positive" button. This records
        the case locally (no data is shared externally) and contributes to improving the
        classifier over time.
      </p>
    </div>

  </div>

  <!-- ── On-demand Investigation Tools ───────────────────────────── -->
  <div class="mt-8">

    <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-3">
      On-demand Investigation Tools
    </h3>

    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      Three forensic detectors do not run automatically. They are triggered by
      clicking the corresponding button in the results panel. Running them
      <strong class="text-text-light dark:text-text-dark">does not change the trust score</strong>
      already shown: they are for cross-examination only, excluded from automatic
      scoring because they produce higher false-positive rates on everyday photographs.
    </p>

    <div class="space-y-4">

      <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-5">
        <p class="text-sm font-semibold text-text-light dark:text-text-dark mb-2">
          Neighbouring Pixel Relationships (NPR)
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
          Shadow Consistency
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
          Splice Boundary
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
      Image Viewing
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
          Click any heatmap thumbnail to open it at full size in a lightbox overlay.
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
        </p>
      </div>

    </div>
  </div>

</section>

<!-- ══════════════════════════════════════════════════════════════════
     9. Exporting Results
     ══════════════════════════════════════════════════════════════════ -->
<section id="exporting-results" class="mb-12">
  <h2 class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    9. Exporting Results
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-6">
    Once analysis is complete, you can export the results in two formats. The export buttons
    appear at the bottom of the results panel.
  </p>

  <!-- ── Analyst Declaration ──────────────────────────────────────── -->
  <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-5 mb-6">
    <p class="text-sm font-semibold text-text-light dark:text-text-dark mb-2">
      Analyst Declaration
    </p>
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-3">
      Before exporting, an analyst declaration modal allows you to record your name,
      organisation, case reference, and the date of analysis. This information appears in the
      header block of the PDF trust report, establishing a clear chain of custody for the
      document.
    </p>
    <ul class="space-y-2 mb-3">
      <li class="flex gap-2 text-sm text-text-light dark:text-quartz leading-relaxed">
        <span class="text-lapis dark:text-lapis-light mt-0.5 flex-none font-semibold">→</span>
        <span>The declaration is saved locally and pre-filled on the next export, so you do not need to re-enter your details each time.</span>
      </li>
      <li class="flex gap-2 text-sm text-text-light dark:text-quartz leading-relaxed">
        <span class="text-lapis dark:text-lapis-light mt-0.5 flex-none font-semibold">→</span>
        <span>For legal evidence work, select the <strong class="text-text-light dark:text-text-dark">Berkeley Protocol</strong> report format. This produces a structured PDF with seven evidence sections aligned with the Berkeley Protocol on Digital Open Source Investigations, designed for use in legal proceedings.</span>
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
        A formatted document containing the verdict, trust score, investigation mode, a
        summary of each detector's findings, EXIF metadata, and C2PA manifest details where
        present. The PDF also records the Jura Trace version and the date and time of
        analysis.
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
        A compressed archive containing the original file, the PDF trust report, all
        forensic visualisation heatmaps, and a JSON file with the full machine-readable
        result data. This gives a complete, self-contained evidence bundle.
      </p>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
        Use the ZIP export when you are archiving a case, passing evidence to a legal team,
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
          <td class="py-2 pr-4 font-semibold text-text-light dark:text-text-dark align-top">PDF report</td>
          <td class="py-2 pr-4 align-top">Sharing with non-technical colleagues, editorial review</td>
          <td class="py-2 align-top">Verdict, score, detector summaries, metadata, C2PA details</td>
        </tr>
        <tr class="border-b border-border-light/50 dark:border-border-dark/50">
          <td class="py-2 pr-4 font-semibold text-text-light dark:text-text-dark align-top">Berkeley Protocol report</td>
          <td class="py-2 pr-4 align-top">Legal proceedings, formal evidence submission</td>
          <td class="py-2 align-top">7 structured evidence sections + analyst declaration + raw signal scores</td>
        </tr>
        <tr>
          <td class="py-2 pr-4 font-semibold text-text-light dark:text-text-dark align-top">ZIP export</td>
          <td class="py-2 pr-4 align-top">Legal evidence, archival, full investigation handover</td>
          <td class="py-2 align-top">Original file + PDF + heatmaps + full JSON data</td>
        </tr>
      </tbody>
    </table>
  </div>
</section>

<!-- ══════════════════════════════════════════════════════════════════
     10. Weather Context
     ══════════════════════════════════════════════════════════════════ -->
<section id="document-analysis" class="mb-12">
  <h2 class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    10. Weather Context Lookup
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    When an image carries both GPS coordinates and a capture timestamp in its EXIF data,
    a <strong class="text-text-light dark:text-text-dark">Weather Context</strong> lookup
    is available in the Geolocation &amp; Temporal panel of the results view. This is a
    manual corroboration aid, not an automatic detector. It does not contribute to the
    trust score.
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
      Weather Context requires three conditions to be met:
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
        <span>Enhanced network mode enabled in Settings. The lookup makes a single outbound
        request to the Open-Meteo public API. It is disabled in Standard (local-first) mode
        to preserve the offline-first default.</span>
      </li>
    </ul>
  </div>

  <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-4">
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
      <strong class="text-text-light dark:text-text-dark">This is a corroboration tool, not evidence.</strong>
      Historical weather data is accurate to broad regional conditions. Microclimatic
      variation, indoor scenes, and studio photography are not captured. Use Weather Context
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
        How Analysis Works
      </a>
      <span class="muted-help">: the full technical methodology behind every detector and trust score component</span>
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
        Usage Guides
      </a>
      <span class="muted-help">: practical workflows for museum curators, journalists, and fact-checkers</span>
    </li>
    <li>
      <a href="/help/protect"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        Protecting Your Content
      </a>
      <span class="muted-help">: apply C2PA credentials to your own assets</span>
    </li>
  </ul>
</section>
