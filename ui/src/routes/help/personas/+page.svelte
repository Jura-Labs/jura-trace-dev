<script lang="ts">
  // On-page navigation anchors for the eight persona sections.
  const sections = [
    { id: 'museums',     label: 'Museum and archive staff' },
    { id: 'journalists', label: 'Journalists and fact-checkers' },
    { id: 'creators',    label: 'Content creators' },
    { id: 'researchers', label: 'Researchers and analysts' },
    { id: 'legal',       label: 'Legal and compliance professionals' },
    { id: 'insurance',   label: 'Insurance and claims investigation' },
    { id: 'corporate',   label: 'Corporate communications and security' },
    { id: 'human-rights', label: 'Human rights documentation' },
  ] as const;
</script>

<!-- Page header -->
<header class="mb-8">
  <h1 class="text-3xl font-heading text-text-light dark:text-text-dark tracking-heading mb-3">
    Usage guides
  </h1>
  <p class="text-base text-text-light dark:text-quartz leading-relaxed max-w-2xl">
    Jura Trace serves different communities with different needs. These guides provide
    practical workflows tailored to your role.
  </p>
</header>

<!-- Earth-line divider -->
<div class="earth-line mb-8" role="separator" aria-hidden="true"></div>

<!-- On-page navigation -->
<nav aria-label="On this page" class="mb-8">
  <p class="text-xs section-label uppercase tracking-wider mb-3">
    On this page
  </p>
  <ul role="list" class="space-y-1">
    {#each sections as section}
      <li>
        <a
          href="#{section.id}"
          class="
            text-sm text-flint-dark dark:text-flint-light
            hover:text-lapis dark:hover:text-lapis-light
            motion-safe:transition-colors motion-safe:duration-150
            focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis
            focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-obsidian
          "
        >
          {section.label}
        </a>
      </li>
    {/each}
  </ul>
</nav>

<!-- ─── 1. Museum and Archive Staff ──────────────────────────────────────── -->
<section
  id="museums"
  aria-labelledby="heading-museums"
  class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-6 mb-6"
>
  <h2
    id="heading-museums"
    class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-3"
  >
    Museum and archive staff
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-5">
    You manage collections of cultural heritage material (photographs, manuscripts,
    artworks) and need provenance records for them. Content Credentials record who signed
    each file and when; they do not stop copying, and many platforms remove them.
  </p>

  <!-- Recommended workflow -->
  <h3 class="text-sm font-semibold text-text-light dark:text-text-dark mb-2">
    Recommended workflow
  </h3>
  <ol class="list-decimal pl-6 space-y-2 text-sm text-text-light dark:text-quartz leading-relaxed mb-5">
    <li>
      Import your collection into Jura Trace via the
      <strong class="text-text-light dark:text-text-dark">Protect</strong> page.
    </li>
    <li>
      Add Content Credentials to each asset. This creates a cryptographic
      record of who signed the file and when. It does not prove ownership.
    </li>
    <li>
      Use batch C2PA signing for large collections: select multiple assets and apply
      credentials in a single operation.
    </li>
    <li>
      Consider configuring the database location
      (<strong class="text-text-light dark:text-text-dark">Settings → Database Location</strong>)
      to a shared network drive so multiple workstations can access the same catalogue.
    </li>
  </ol>

  <!-- Recommended mode -->
  <h3 class="text-sm font-semibold text-text-light dark:text-text-dark mb-2">
    Recommended investigation mode
  </h3>
  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-5">
    <strong class="text-text-light dark:text-text-dark">Deep</strong>: runs the full
    detector suite, including the regional detectors for composite images (regional ELA, colour temperature). Shadow consistency and splice boundary run on demand from the result.
  </p>

  <!-- Key features -->
  <h3 class="text-sm font-semibold text-text-light dark:text-text-dark mb-2">
    Key features to explore
  </h3>
  <ul class="list-disc pl-6 space-y-1 text-sm text-text-light dark:text-quartz leading-relaxed mb-5">
    <li>C2PA signing with institution name and timestamp</li>
    <li>Configurable database location for shared-network deployments</li>
    <li>PDF trust reports suitable for accession records and audit trails</li>
  </ul>

  <!-- Tips callout -->
  <div class="bg-obsidian/5 dark:bg-obsidian/50 rounded border border-border-light dark:border-border-dark p-4 mt-4">
    <p class="text-xs section-label uppercase tracking-wider mb-2">
      Tips
    </p>
    <ul class="list-disc pl-5 space-y-2 text-sm text-text-light dark:text-quartz leading-relaxed">
      <li>
        Export trust reports as PDFs for your accession records. Each report includes the
        full fingerprint and signing authority.
      </li>
      <li>
        Back up your database regularly: it holds all perceptual fingerprints and
        verification history. The default location is shown under
        <strong class="text-text-light dark:text-text-dark">Settings → Database Location</strong>.
      </li>
    </ul>
  </div>
</section>

<!-- ─── 2. Journalists and Fact-Checkers ─────────────────────────────────── -->
<section
  id="journalists"
  aria-labelledby="heading-journalists"
  class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-6 mb-6"
>
  <h2
    id="heading-journalists"
    class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-3"
  >
    Journalists and fact-checkers
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-5">
    You verify images received from sources or found online.
    You need to assess authenticity quickly and document your findings clearly. Each
    analysis is saved so you can cite it in your records.
  </p>

  <!-- Recommended workflow -->
  <h3 class="text-sm font-semibold text-text-light dark:text-text-dark mb-2">
    Recommended workflow
  </h3>
  <ol class="list-decimal pl-6 space-y-2 text-sm text-text-light dark:text-quartz leading-relaxed mb-5">
    <li>
      Receive an image or URL from a source.
    </li>
    <li>
      Drop the file on the
      <strong class="text-text-light dark:text-text-dark">Verify</strong> page, or
      paste the URL in the URL tab.
    </li>
    <li>
      Start with <strong class="text-text-light dark:text-text-dark">Quick</strong>
      mode for a first assessment (approximately 15 seconds for images).
    </li>
    <li>
      If results are inconclusive, re-run in
      <strong class="text-text-light dark:text-text-dark">Deep</strong> mode for full
      forensic analysis across all detectors.
    </li>
    <li>
      Review the verdict, trust score, and individual detector findings. Pay particular
      attention to the Signal Agreement dashboard: it shows which detectors agree and
      which diverge.
    </li>
    <li>
      Check C2PA credentials: if present, verify the claim generator and signing
      authority. A valid manifest shows the file has not changed since it was signed. It
      tells you more when the signer is on a trust list.
    </li>
    <li>
      Use reverse image search to find where else an image appears. It sends the image
      to Google under your own key, so it can reveal your investigation to Google. Do not
      use it for images from sources you need to protect.
    </li>
    <li>
      Export a PDF trust report or ZIP case file for your records. Both formats include
      the full evidence bundle.
    </li>
  </ol>

  <!-- Recommended mode -->
  <h3 class="text-sm font-semibold text-text-light dark:text-text-dark mb-2">
    Recommended investigation mode
  </h3>
  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-5">
    <strong class="text-text-light dark:text-text-dark">Quick</strong> for initial
    triage.
    <strong class="text-text-light dark:text-text-dark">Deep</strong> for stories
    requiring full analysis before publication.
  </p>

  <!-- Key features -->
  <h3 class="text-sm font-semibold text-text-light dark:text-text-dark mb-2">
    Key features to explore
  </h3>
  <ul class="list-disc pl-6 space-y-1 text-sm text-text-light dark:text-quartz leading-relaxed mb-5">
    <li>URL verification: paste a link without downloading the file first</li>
    <li>Result levels: High Trust, Uncertain, Low Trust, Inconclusive</li>
    <li>Signal Agreement dashboard: per-detector consensus at a glance</li>
    <li>PDF trust reports and ZIP case export for editorial records</li>
    <li>Reverse image search with your own Google key, confirmed before every search</li>
  </ul>

  <!-- Tips callout -->
  <div class="bg-obsidian/5 dark:bg-obsidian/50 rounded border border-border-light dark:border-border-dark p-4 mt-4">
    <p class="text-xs section-label uppercase tracking-wider mb-2">
      Tips
    </p>
    <ul class="list-disc pl-5 space-y-2 text-sm text-text-light dark:text-quartz leading-relaxed">
      <li>
        <strong class="text-text-light dark:text-text-dark">"Uncertain" is a common
        result</strong>. It does not mean fake. It means the automated analysis
        cannot make a confident determination. Always apply editorial judgement alongside
        the forensic result.
      </li>
      <li>
        Missing or inconsistent EXIF metadata is common in manipulated images, but also
        in legitimate web-distributed content. Treat it as a signal, not a conclusion.
      </li>
      <li>
        The trust score is a forensic indicator. It is not proof of fabrication or
        authenticity. Use it to prioritise further investigation, not to end it.
      </li>
      <li>
        Be aware of source protection when using reverse image search. The confirmation
        before each search says exactly what is sent to Google.
      </li>
    </ul>
  </div>
</section>

<!-- ─── 3. Content Creators ───────────────────────────────────────────────── -->
<section
  id="creators"
  aria-labelledby="heading-creators"
  class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-6 mb-6"
>
  <h2
    id="heading-creators"
    class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-3"
  >
    Content creators
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-5">
    You create original photographs or illustrations and want to record your
    authorship before publishing. Content Credentials record your claim inside
    the file. Many platforms remove that record when they compress an upload; an optional
    invisible watermark adds a random ID that can stay in the picture when it does.
  </p>

  <!-- Recommended workflow -->
  <h3 class="text-sm font-semibold text-text-light dark:text-text-dark mb-2">
    Recommended workflow
  </h3>
  <ol class="list-decimal pl-6 space-y-2 text-sm text-text-light dark:text-quartz leading-relaxed mb-5">
    <li>
      Import your finished work into Jura Trace via the
      <strong class="text-text-light dark:text-text-dark">Protect</strong> page.
    </li>
    <li>
      Optionally add an invisible
      <a href="/help/protect#watermarking" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline">watermark</a>
      first: a random ID that carries no name. Leave it off if the picture must not be
      traceable to you or to a source.
    </li>
    <li>
      Add Content Credentials. This records your name as signer and a timestamp
      in the file.
    </li>
    <li>
      Publish the signed version.
    </li>
    <li>
      Keep the original file and your Jura Trace database as your provenance record.
      The database holds the perceptual fingerprint of every protected asset.
    </li>
  </ol>

  <!-- Recommended mode -->
  <h3 class="text-sm font-semibold text-text-light dark:text-text-dark mb-2">
    Recommended investigation mode
  </h3>
  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-5">
    Not applicable. This workflow is centred on the
    <strong class="text-text-light dark:text-text-dark">Protect</strong> section.
    If you want to confirm your credentials are intact after publishing, run a
    <strong class="text-text-light dark:text-text-dark">Quick</strong> check
    on the published version.
  </p>

  <!-- Key features -->
  <h3 class="text-sm font-semibold text-text-light dark:text-text-dark mb-2">
    Key features to explore
  </h3>
  <ul class="list-disc pl-6 space-y-1 text-sm text-text-light dark:text-quartz leading-relaxed mb-5">
    <li>C2PA signing with creator name and timestamp</li>
    <li>A library with perceptual fingerprints for near-duplicate detection</li>
    <li>PDF reports of what was checked, to keep with your files</li>
  </ul>

  <!-- Tips callout -->
  <div class="bg-obsidian/5 dark:bg-obsidian/50 rounded border border-border-light dark:border-border-dark p-4 mt-4">
    <p class="text-xs section-label uppercase tracking-wider mb-2">
      Tips
    </p>
    <ul class="list-disc pl-5 space-y-2 text-sm text-text-light dark:text-quartz leading-relaxed">
      <li>
        Sign immediately after final editing; do not sign work-in-progress. The
        credential captures the exact state of the file at the moment of signing.
      </li>
      <li>
        Your perceptual fingerprints often still match after a picture is resized or
        recompressed, so you can compare a copy you find with your original.
      </li>
      <li>
        Your perceptual hashes are stored locally and can be used to find near-duplicates.
        If you later encounter your work being reused without authorisation, the fingerprint
        provides a basis for a similarity comparison.
      </li>
      <li>
        Consider running a Quick check on your published work periodically
        to confirm that C2PA credentials remain intact across the platforms where you
        distribute it.
      </li>
    </ul>
  </div>
</section>

<!-- ─── 4. Researchers and Analysts ──────────────────────────────────────── -->
<section
  id="researchers"
  aria-labelledby="heading-researchers"
  class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-6 mb-6"
>
  <h2
    id="heading-researchers"
    class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-3"
  >
    Researchers and analysts
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-5">
    You conduct systematic analysis of media content: misinformation research, digital
    forensics, or content authenticity studies. You need detailed, reproducible results
    with full visibility into each detector's methodology. Jura Trace exposes every layer
    of the analysis pipeline, giving you the strata of evidence needed to support
    rigorous academic or professional work.
  </p>

  <!-- Recommended workflow -->
  <h3 class="text-sm font-semibold text-text-light dark:text-text-dark mb-2">
    Recommended workflow
  </h3>
  <ol class="list-decimal pl-6 space-y-2 text-sm text-text-light dark:text-quartz leading-relaxed mb-5">
    <li>
      Import your corpus into Jura Trace via the
      <strong class="text-text-light dark:text-text-dark">Protect</strong> page to
      register all items and generate perceptual fingerprints.
    </li>
    <li>
      Run verification in
      <strong class="text-text-light dark:text-text-dark">Deep</strong> mode for
      maximum signal coverage. This includes the regional detectors needed for
      composite analysis.
    </li>
    <li>
      Review the Signal Agreement dashboard to understand detector consensus. It shows
      which detectors flag an item and how they compare.
    </li>
    <li>
      Examine individual detector outputs. For composite images, look at regional ELA
      and colour temperature, and run shadow consistency and splice boundary on demand
      from the result. Each looks for differences between parts of the image.
    </li>
    <li>
      Use the Inspection Checklist for structured visual review alongside the automated
      analysis. It provides eight visual cues to look for manually.
    </li>
    <li>
      Export a ZIP case file for each analysed item. This bundles all forensic maps,
      metadata, the full verdict, and the trust score together in a single portable
      archive.
    </li>
    <li>
      Use the similar asset finder to compare perceptual hashes across your corpus
      and surface near-duplicate relationships.
    </li>
  </ol>

  <!-- Recommended mode -->
  <h3 class="text-sm font-semibold text-text-light dark:text-text-dark mb-2">
    Recommended investigation mode
  </h3>
  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-5">
    <strong class="text-text-light dark:text-text-dark">Deep</strong>: runs the full
    detector suite, including the regional detectors for composite images (regional ELA, colour temperature). Shadow consistency and splice boundary run on demand from the result.
  </p>

  <!-- Key features -->
  <h3 class="text-sm font-semibold text-text-light dark:text-text-dark mb-2">
    Key features to explore
  </h3>
  <ul class="list-disc pl-6 space-y-1 text-sm text-text-light dark:text-quartz leading-relaxed mb-5">
    <li>Signal Agreement dashboard: per-detector agreement and disagreement at a glance</li>
    <li>Methodology transparency page: detector approaches, weightings, and known limitations</li>
    <li>ZIP case export: complete evidence bundle per item</li>
    <li>Per-detector detail panels including forensic heatmaps</li>
    <li>Regional checks: regional ELA and colour temperature, plus shadow consistency and splice boundary on demand</li>
    <li>False positive reporting to improve classifier performance over time</li>
  </ul>

  <!-- Tips callout -->
  <div class="bg-obsidian/5 dark:bg-obsidian/50 rounded border border-border-light dark:border-border-dark p-4 mt-4">
    <p class="text-xs section-label uppercase tracking-wider mb-2">
      Tips
    </p>
    <ul class="list-disc pl-5 space-y-2 text-sm text-text-light dark:text-quartz leading-relaxed">
      <li>
        The
        <a
          href="/help/methodology"
          class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:text-lapis/80 dark:hover:text-lapis-light/80 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-obsidian motion-safe:transition-colors"
        >How analysis works</a> page documents every detector's approach, limitations, and
        known false positive triggers. Cite it in your research methodology when
        describing the analysis pipeline.
      </li>
      <li>
        The current GBM (Gradient Boosting Machine) classifier is v4, trained on a
        corpus of over 10,000 images (balanced authentic and AI-generated, from 14
        generator families) with a cross-validation AUC-ROC of 0.9868 and authentic
        false-positive rate of 4.54%. It is combined with the UnivFD v10onnx probe
        (AUC-ROC 0.9929, authentic FP 3.87%) into an ensemble score. Be aware of
        the training-data scope when drawing conclusions about content types or
        generators outside that distribution.
      </li>
      <li>
        Use the false positive report button on verification results to flag
        incorrectly-classified items. Reports are saved on this computer. To help improve
        the model, send one by email from the report window.
      </li>
    </ul>
  </div>
</section>

<!-- ─── 5. Legal and Compliance Professionals ─────────────────────────────── -->
<section
  id="legal"
  aria-labelledby="heading-legal"
  class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-6 mb-6"
>
  <h2
    id="heading-legal"
    class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-3"
  >
    Legal and compliance professionals
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-5">
    You assess digital evidence for litigation, regulatory submissions or compliance
    investigations, and need analysis whose methods are documented.
  </p>

  <!-- Recommended workflow -->
  <h3 class="text-sm font-semibold text-text-light dark:text-text-dark mb-2">
    Recommended workflow
  </h3>
  <ol class="list-decimal pl-6 space-y-2 text-sm text-text-light dark:text-quartz leading-relaxed mb-5">
    <li>
      Receive digital evidence (photographs, documents, PDFs).
    </li>
    <li>
      Import into Jura Trace to create a fingerprint and audit trail entry.
    </li>
    <li>
      Run verification in
      <strong class="text-text-light dark:text-text-dark">Deep</strong> mode for full
      detector coverage, including the regional detectors (regional ELA, colour temperature).
    </li>
    <li>
      Review the verdict and per-detector signal scores.
    </li>
    <li>
      Export a PDF trust report with your analyst declaration (name, firm, and case reference).
    </li>
    <li>
      The methodology statement and detector versions are included in every report automatically.
    </li>
    <li>
      Archive the ZIP case export for your file.
    </li>
  </ol>

  <!-- Recommended mode -->
  <h3 class="text-sm font-semibold text-text-light dark:text-text-dark mb-2">
    Recommended investigation mode
  </h3>
  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-5">
    <strong class="text-text-light dark:text-text-dark">Deep</strong>: runs the full
    detector suite, including the regional detectors for composite images (regional ELA, colour temperature). Shadow consistency and splice boundary run on demand from the result. Use Quick only for initial triage where regional
    coverage is not yet required.
  </p>

  <!-- Key features -->
  <h3 class="text-sm font-semibold text-text-light dark:text-text-dark mb-2">
    Key features to explore
  </h3>
  <ul class="list-disc pl-6 space-y-1 text-sm text-text-light dark:text-quartz leading-relaxed mb-5">
    <li>Analyst declaration in PDF exports (name, firm, case reference)</li>
    <li>Methodology versioning: detector versions recorded with every report</li>
    <li>Raw signal scores for all detectors</li>
    <li>Activity log with each entry linked to the one before by a SHA-256 hash</li>
    <li>C2PA credential verification</li>
  </ul>

  <!-- Tips callout -->
  <div class="bg-obsidian/5 dark:bg-obsidian/50 rounded border border-border-light dark:border-border-dark p-4 mt-4">
    <p class="text-xs section-label uppercase tracking-wider mb-2">
      Tips
    </p>
    <ul class="list-disc pl-5 space-y-2 text-sm text-text-light dark:text-quartz leading-relaxed">
      <li>
        The trust score is a forensic indicator, not legal proof. Frame it accordingly
        in submissions and expert statements.
      </li>
      <li>
        "Inconclusive" means automated analysis could not make a confident determination.
        It does not mean the evidence is compromised.
      </li>
      <li>
        Export both PDF (for submissions) and ZIP (for your file) after every analysis.
      </li>
      <li>
        The
        <a
          href="/help/methodology"
          class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:text-lapis/80 dark:hover:text-lapis-light/80 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-obsidian motion-safe:transition-colors"
        >How analysis works</a> page documents every detector. Cite it in your methodology
        statement when describing the analysis pipeline used.
      </li>
    </ul>
  </div>
</section>

<!-- ─── 6. Insurance and Claims Investigation ─────────────────────────────── -->
<section
  id="insurance"
  aria-labelledby="heading-insurance"
  class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-6 mb-6"
>
  <h2
    id="heading-insurance"
    class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-3"
  >
    Insurance and claims investigation
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-5">
    You investigate potentially fraudulent claims by analysing submitted photographs and
    documents for signs of manipulation, cloning, or AI generation. Copy-move detection
    and JPEG ghost analysis are the two detectors most relevant to composite fraud images;
    both are active in Deep mode.
  </p>

  <!-- Recommended workflow -->
  <h3 class="text-sm font-semibold text-text-light dark:text-text-dark mb-2">
    Recommended workflow
  </h3>
  <ol class="list-decimal pl-6 space-y-2 text-sm text-text-light dark:text-quartz leading-relaxed mb-5">
    <li>
      Receive claims photographs from the adjuster or claimant.
    </li>
    <li>
      Import all case images via the
      <strong class="text-text-light dark:text-text-dark">Protect</strong> page for cataloguing.
    </li>
    <li>
      Switch to
      <strong class="text-text-light dark:text-text-dark">Verify → Batch</strong> tab for
      multi-image analysis.
    </li>
    <li>
      Run verification in
      <strong class="text-text-light dark:text-text-dark">Deep</strong> mode across all
      case images.
    </li>
    <li>
      Review copy-move detection and ELA results. These are the most relevant signals
      for manipulation in claims photographs.
    </li>
    <li>
      Check for JPEG ghost anomalies. These indicate regions originating from a source
      saved at a different quality setting, which is characteristic of composite images.
    </li>
    <li>
      Export per-image PDF reports with analyst declaration for the case file.
    </li>
  </ol>

  <!-- Recommended mode -->
  <h3 class="text-sm font-semibold text-text-light dark:text-text-dark mb-2">
    Recommended investigation mode
  </h3>
  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-5">
    <strong class="text-text-light dark:text-text-dark">Deep</strong>: covers copy-move
    detection, JPEG ghost, and regional analysis alongside the full forensic pipeline.
  </p>

  <!-- Key features -->
  <h3 class="text-sm font-semibold text-text-light dark:text-text-dark mb-2">
    Key features to explore
  </h3>
  <ul class="list-disc pl-6 space-y-1 text-sm text-text-light dark:text-quartz leading-relaxed mb-5">
    <li>Batch verification for multi-image case processing</li>
    <li>Copy-move detection: flags cloned regions within an image</li>
    <li>JPEG ghost analysis: reveals regions composited from a differently-compressed source</li>
    <li>Error Level Analysis (ELA)</li>
    <li>Analyst declaration in PDF reports</li>
  </ul>

  <!-- Tips callout -->
  <div class="bg-obsidian/5 dark:bg-obsidian/50 rounded border border-border-light dark:border-border-dark p-4 mt-4">
    <p class="text-xs section-label uppercase tracking-wider mb-2">
      Tips
    </p>
    <ul class="list-disc pl-5 space-y-2 text-sm text-text-light dark:text-quartz leading-relaxed">
      <li>
        Focus on copy-move detection. This catches cloned regions such as duplicated
        damage patterns, a common indicator of manipulated claims photographs.
      </li>
      <li>
        JPEG ghost reveals when a region was saved at a different compression quality;
        common in composite fraud images where genuine and manipulated areas originate
        from different source files.
      </li>
      <li>
        Pay attention to EXIF timestamps. Inconsistent dates across a set of claim
        photographs are a significant red flag alongside forensic signal findings.
      </li>
      <li>
        Results should be used as supporting evidence alongside other investigative
        findings, not as sole evidence of fraud.
      </li>
      <li>
        Export reports with your name and case reference before closing the analysis
        session.
      </li>
    </ul>
  </div>
</section>

<!-- ─── 7. Corporate Communications and Security ──────────────────────────── -->
<section
  id="corporate"
  aria-labelledby="heading-corporate"
  class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-6 mb-6"
>
  <h2
    id="heading-corporate"
    class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-3"
  >
    Corporate communications and security
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-5">
    You need to verify whether content purporting to show company executives or official
    communications is authentic, and respond rapidly to potential deepfake incidents.
    Jura Trace gives a result level and the signals behind it, to help you decide what to
    check next.
  </p>

  <!-- Recommended workflow -->
  <h3 class="text-sm font-semibold text-text-light dark:text-text-dark mb-2">
    Recommended workflow
  </h3>
  <ol class="list-decimal pl-6 space-y-2 text-sm text-text-light dark:text-quartz leading-relaxed mb-5">
    <li>
      Receive suspicious content (a social media post, forwarded image, or shared photograph).
    </li>
    <li>
      Drop the file on the
      <strong class="text-text-light dark:text-text-dark">Verify</strong> page.
    </li>
    <li>
      Use <strong class="text-text-light dark:text-text-dark">Quick</strong> mode for
      rapid triage (approximately 15 seconds). Switch to
      <strong class="text-text-light dark:text-text-dark">Deep</strong> for full analysis
      once triage indicates a concern.
    </li>
    <li>
      Review the result level and the signals behind it before you decide how to
      respond.
    </li>
    <li>
      Check C2PA credentials. Legitimate corporate content from modern production tools
      may carry provenance records you can verify.
    </li>
    <li>
      Export a PDF report for your internal communications team or board briefing.
    </li>
  </ol>

  <!-- Recommended mode -->
  <h3 class="text-sm font-semibold text-text-light dark:text-text-dark mb-2">
    Recommended investigation mode
  </h3>
  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-5">
    <strong class="text-text-light dark:text-text-dark">Quick</strong> for rapid triage
    during active incidents.
    <strong class="text-text-light dark:text-text-dark">Deep</strong> for thorough
    investigation before escalation or external disclosure.
  </p>

  <!-- Key features -->
  <h3 class="text-sm font-semibold text-text-light dark:text-text-dark mb-2">
    Key features to explore
  </h3>
  <ul class="list-disc pl-6 space-y-1 text-sm text-text-light dark:text-quartz leading-relaxed mb-5">
    <li>AI check (the AI classifier and AI image comparison) across the full image</li>
    <li>C2PA AI declaration detection: flags content declared as AI-generated by its creator tool</li>
    <li>Result levels (High Trust, Uncertain, Low Trust, Inconclusive) to frame your response</li>
    <li>Quick mode for crisis triage</li>
  </ul>

  <!-- Tips callout -->
  <div class="bg-obsidian/5 dark:bg-obsidian/50 rounded border border-border-light dark:border-border-dark p-4 mt-4">
    <p class="text-xs section-label uppercase tracking-wider mb-2">
      Tips
    </p>
    <ul class="list-disc pl-5 space-y-2 text-sm text-text-light dark:text-quartz leading-relaxed">
      <li>
        "Inconclusive" means automated analysis could not confirm authenticity. Do not
        treat it as clearance to declare the content genuine.
      </li>
      <li>
        If C2PA credentials declare AI generation (for example, content originating
        from Google Gemini), Jura Trace will flag this clearly in the credentials panel.
      </li>
      <li>
        Consider signing your own genuine corporate communications with C2PA Content
        Credentials to establish a provenance baseline. Legitimate content that carries
        verifiable credentials is harder to dispute.
      </li>
    </ul>
  </div>
</section>

<!-- ─── 8. Human Rights Documentation ────────────────────────────────────── -->
<section
  id="human-rights"
  aria-labelledby="heading-human-rights"
  class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-6 mb-6"
>
  <h2
    id="heading-human-rights"
    class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-3"
  >
    Human rights documentation
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-5">
    You document human rights abuses using photographs from conflict zones and crisis
    environments. Your evidence must be tamper-evident and its analysis
    methodology transparent for international accountability mechanisms. Jura Trace
    analyses files on this computer. Content leaves it only if you use reverse image
    search or verify a URL, so avoid both for sensitive material.
  </p>

  <!-- Recommended workflow -->
  <h3 class="text-sm font-semibold text-text-light dark:text-text-dark mb-2">
    Recommended workflow
  </h3>
  <ol class="list-decimal pl-6 space-y-2 text-sm text-text-light dark:text-quartz leading-relaxed mb-5">
    <li>
      Import field evidence into Jura Trace immediately upon receipt.
    </li>
    <li>
      Add Content Credentials to record the file's state from the point of intake.
      The timestamp records when you signed it.
    </li>
      <li>
      Run verification in
      <strong class="text-text-light dark:text-text-dark">Deep</strong> mode for full
      detector coverage, including the regional detectors for composite images (regional
      ELA, colour temperature).
    </li>
    <li>
      Review the full signal breakdown. For evidence destined for legal proceedings,
      every detector's output is part of the record.
    </li>
    <li>
      Export ZIP case files bundling all analysis outputs for submission or secure
      long-term storage.
    </li>
  </ol>

  <!-- Recommended mode -->
  <h3 class="text-sm font-semibold text-text-light dark:text-text-dark mb-2">
    Recommended investigation mode
  </h3>
  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-5">
    <strong class="text-text-light dark:text-text-dark">Deep</strong>: full detector
    suite, including the regional detectors for composite images (regional ELA, colour temperature). Shadow consistency and splice boundary run on demand from the result. Field-captured
    material with chain-of-custody requirements should always run in Deep mode.
  </p>

  <!-- Key features -->
  <h3 class="text-sm font-semibold text-text-light dark:text-text-dark mb-2">
    Key features to explore
  </h3>
  <ul class="list-disc pl-6 space-y-1 text-sm text-text-light dark:text-quartz leading-relaxed mb-5">
    <li>Content Credentials: a signed record of the file and time from the point of intake</li>
    <li>Activity log with each entry linked by a SHA-256 hash, so careless edits show</li>
    <li>Batch processing for large evidence sets</li>
    <li>Local-first: analysis needs no network. Reverse image search, if you use it, sends the image to Google</li>
    <li>ZIP case export bundling all forensic outputs</li>
  </ul>

  <!-- Tips callout -->
  <div class="bg-obsidian/5 dark:bg-obsidian/50 rounded border border-border-light dark:border-border-dark p-4 mt-4">
    <p class="text-xs section-label uppercase tracking-wider mb-2">
      Tips
    </p>
    <ul class="list-disc pl-5 space-y-2 text-sm text-text-light dark:text-quartz leading-relaxed">
      <li>
        Analysis runs on your device. Content leaves it only if you use reverse image
        search or verify a URL. Avoid both when handling evidence from hostile or
        restricted environments.
      </li>
      <li>
        The activity log links each entry to the one before with a SHA-256 hash, so a
        careless edit breaks the chain. Someone with access to the database could rebuild
        it, so keep copies of your exports elsewhere.
      </li>
      <li>
        For field deployment without internet connectivity: Jura Trace operates fully
        offline. All core forensic analysis runs on-device without any network connection.
      </li>
      <li>
        Sign evidence as early as possible in the chain of custody. The C2PA timestamp
        establishes when you attested to the evidence. Earlier is always stronger for
        accountability purposes.
      </li>
      <li>
        See
        <a
          href="/help/methodology"
          class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:text-lapis/80 dark:hover:text-lapis-light/80 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-obsidian motion-safe:transition-colors"
        >Help → How analysis works</a> for how Jura Trace's methodology aligns with the
        Berkeley Protocol on Digital Open Source Investigations.
      </li>
    </ul>
  </div>
</section>

<!-- Footer navigation -->
<div class="earth-line mt-10 mb-8" role="separator" aria-hidden="true"></div>
<nav aria-label="Help section navigation" class="flex flex-wrap gap-4 text-sm">
  <a
    href="/help"
    class="text-flint-dark dark:text-flint-light hover:text-lapis dark:hover:text-lapis-light motion-safe:transition-colors motion-safe:duration-150 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-obsidian"
  >
    ← Help home
  </a>
  <a
    href="/help/methodology"
    class="text-flint-dark dark:text-flint-light hover:text-lapis dark:hover:text-lapis-light motion-safe:transition-colors motion-safe:duration-150 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-obsidian"
  >
    How analysis works →
  </a>
</nav>
