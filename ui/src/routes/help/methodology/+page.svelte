<script lang="ts">
  import PageHeader from '$lib/components/ui/PageHeader.svelte';
  // No reactive state required — this is a static transparency page.
  // All content is authored directly; no Tauri IPC calls are made.
</script>

<!--
  Help — Methodology Transparency Page
  =====================================
  "How Analysis Works" explains every forensic detector, the trust scoring
  formula, investigation modes, and the known limitations of automated analysis.

  Audience: all users — from museum curators to technical investigators.
  Style: Sanctuary theme, Georgia serif headings, Tailwind utility classes.
  British spelling throughout. No emojis. Native <details>/<summary> for
  keyboard-accessible detector disclosures.
-->

<article aria-labelledby="methodology-heading">

  <!-- ── Page heading ──────────────────────────────────────────────────── -->
  <PageHeader title="How analysis works" id="methodology-heading" description="Jura Trace runs several checks on an image and turns them into a combined signal score and a band. No single check decides the result: the weakest group of checks sets the score, and caps can hold it down. This page explains each detector, how scores are computed, and the known limitations of automated analysis." />
  <div class="earth-line mb-8" aria-hidden="true"></div>

  <!-- ── Table of contents ─────────────────────────────────────────────── -->
  <nav aria-label="Page contents" class="mb-10">
    <p class="text-xs section-label mb-3">Contents</p>
    <ol class="space-y-1 text-sm">
      {#each [
        { href: '#trust-score',         label: 'Combined signal score' },
        { href: '#investigation-modes', label: 'Investigation modes' },
        { href: '#detector-reference',  label: 'Detector reference' },
        { href: '#limitations',         label: 'What a check cannot show' },
        { href: '#signal-weighting',    label: 'Signal weighting' },
      ] as item}
        <li>
          <a
            href={item.href}
            class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none
                   focus-visible:ring-2 focus-visible:ring-lapis rounded"
          >
            {item.label}
          </a>
        </li>
      {/each}
    </ol>
  </nav>

  <!-- ── 1. Combined signal score ────────────────────────────────────────────────── -->
  <section aria-labelledby="trust-score-heading" class="mb-12" id="trust-score">

    <h2
      id="trust-score-heading"
      class="font-heading text-2xl text-text-light dark:text-quartz mb-4 leading-tight tracking-heading"
    >
            Combined signal score
    </h2>

    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-6">
      Every analysis produces a combined signal score between 0 and 100. The score sums up how far the checks found signs of editing or AI. Higher means fewer signs were found. The stronger and more consistent the
      signals, the higher the score.
    </p>

    <!-- Trust levels -->
    <h3 class="font-heading text-lg text-text-light dark:text-quartz mb-3 mt-6 leading-tight">
            Trust levels
    </h3>

    <div class="overflow-x-auto mb-6">
      <table class="w-full text-sm border-collapse" aria-label="Trust level thresholds">
        <thead>
          <tr class="border-b border-border-light dark:border-border-dark">
            <th class="text-left py-2 pr-6 font-medium text-text-light dark:text-quartz">Level</th>
            <th class="text-left py-2 pr-6 font-medium text-text-light dark:text-quartz">Score range</th>
            
            <th class="text-left py-2 font-medium text-text-light dark:text-quartz">Meaning</th>
          </tr>
        </thead>
        <tbody class="divide-y divide-border-light dark:divide-border-dark">
          <tr>
            <td class="py-2.5 pr-6">
              <span class="inline-flex items-center gap-1.5">
                <span class="w-2 h-2 rounded-full bg-malachite dark:bg-malachite-light flex-shrink-0" aria-hidden="true"></span>
                <span class="text-text-light dark:text-quartz font-medium">High Trust</span>
              </span>
            </td>
            <td class="py-2.5 pr-6 tabular-nums muted-help">70 to 100</td>
            <td class="py-2.5 muted-help">No check flagged anything, and at least one positive sign was found, such as camera details or valid credentials (see below).</td>
          </tr>
          <tr>
            <td class="py-2.5 pr-6">
              <span class="inline-flex items-center gap-1.5">
                <span class="w-2 h-2 rounded-full bg-amber dark:bg-amber-light flex-shrink-0" aria-hidden="true"></span>
                <span class="text-text-light dark:text-quartz font-medium">Uncertain</span>
              </span>
            </td>
            <td class="py-2.5 pr-6 tabular-nums muted-help">40 to 69</td>
            
            <td class="py-2.5 muted-help">Some signals raised concerns, or no positive sign was found. Human review is recommended.</td>
          </tr>
          <tr>
            <td class="py-2.5 pr-6">
              <span class="inline-flex items-center gap-1.5">
                <span class="w-2 h-2 rounded-full bg-cinnabar dark:bg-cinnabar-light flex-shrink-0" aria-hidden="true"></span>
                <span class="text-text-light dark:text-quartz font-medium">Low Trust</span>
              </span>
            </td>
            <td class="py-2.5 pr-6 tabular-nums muted-help">0 to 39</td>
            
            <td class="py-2.5 muted-help">Strong signals point to manipulation or AI generation.</td>
          </tr>
          <tr>
            <td class="py-2.5 pr-6">
              <span class="inline-flex items-center gap-1.5">
                <span class="w-2 h-2 rounded-full bg-flint dark:bg-flint-light flex-shrink-0" aria-hidden="true"></span>
                <span class="text-text-light dark:text-quartz font-medium">Inconclusive</span>
              </span>
            </td>
            <td class="py-2.5 pr-6 tabular-nums muted-help">Any score</td>
            
            <td class="py-2.5 muted-help">Neither ELA nor AI detection ran on the image (for example, the analysis engine was not available), so the score says little.</td>
          </tr>
        </tbody>
      </table>
    </div>

    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      The band, not the raw number, is what the app shows, what the PDF report
      prints and what the REST API returns. It is worked out in one place, so the
      screen, the report, the API and the <code class="font-mono text-xs">jura</code>
      command line always agree. The headline in the app shows the band name
      (High Trust, Uncertain, Low Trust or Inconclusive) and a plain next step.
    </p>

    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      The band is worked out from the unrounded score, and the number on screen is
      rounded to a whole number. So a score just under a boundary can show the
      boundary's number and still sit in the band below it: a score from 69.5 to
      69.99 shows as 70 out of 100 and is Uncertain, and a score from 39.5 to 39.99
      shows as 40 out of 100 and is Low Trust.
    </p>

    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-2">
      <span class="font-medium">When a high score is still shown as Uncertain.</span>
      A score of 70 or more is moved down to Uncertain, and the result says why,
      in any of these cases (checked in this order):
    </p>
    <ul class="space-y-1.5 text-sm muted-help mb-6 pl-4 list-disc list-inside">
      <li>the file's Content Credentials failed their check (the file or the signature no longer matches). A signer who is not on a trust list does not count as a failure;</li>
      <li>the file's own Content Credentials leave part of the file outside their signature, so that part could have been changed without the credentials noticing;</li>
      <li>a check that was asked for did not finish, so part of the evidence is missing;</li>
      <li>nothing positive was found. Positive means one of: a camera maker's note (MakerNote) in the metadata, valid Content Credentials that do not declare AI from a signer on a trust list or from this computer's own signing, or a known camera make and model with the exposure details a camera records (exposure time, aperture, ISO, focal length and capture time) and clean metadata;</li>
      <li>AI detection returned "inconclusive"; or</li>
      <li>AI detection returned "synthetic".</li>
    </ul>

    <!-- Scoring formula -->
    <h3 id="scoring-formula" class="font-heading text-lg text-text-light dark:text-quartz mb-3 mt-6 leading-tight scroll-mt-20">
            Scoring formula
    </h3>

    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      The combined signal score is built from the steps below, in order. Steps 4 to 7 are
      caps: each one can hold the score down whatever the earlier steps give.
      The full algorithm is open source under AGPL-3.0-or-later.
    </p>

    <ol class="space-y-3 text-sm muted-help mb-6 pl-4 list-decimal list-inside">
      <li>
        <span class="font-medium text-text-light dark:text-quartz">Forensic signal analysis (primary).</span>
        Three groups are scored separately and the lowest of the three is used,
        so a single strong negative signal cannot be averaged away by clean
        results elsewhere. The groups are: manipulation signals (ELA, noise
        analysis, copy-move detection and JPEG Ghost, combined as a weighted
        average, see
        <a href="#signal-weighting" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline">Signal weighting</a>);
        AI detection (the AI classifier and the AI image comparison, kept separate so
        clean manipulation results cannot dilute it); and regional signals
        (segmented ELA and colour temperature, Deep mode only). This is the
        dominant contributor to the score.
      </li>
      <li>
        <span class="font-medium text-text-light dark:text-quartz">EXIF metadata consistency (corroborating, capped at 20% weight).</span>
        Comes from the metadata check: 12 basic rules, 5 checks for metadata that
        looks typed in or made by software, and 2 checks for metadata that
        declares an AI tool. See Camera metadata below.
        Weighted at 20% because EXIF is trivially edited by any free tool and
        is stripped by most social-media platforms. A clean EXIF block cannot
        rescue a low forensic-combined signal score.
      </li>
      <li>
        <span class="font-medium text-text-light dark:text-quartz">Content Credentials adjustment.</span>
        When valid Content Credentials are present and their signer
        is on a C2PA trust list, the score receives a +0.10 uplift (10 points, capped at
        100). Valid credentials from a self-signed certificate, including
        Local Signing, add nothing: they do not say who signed. When the credentials or the
        file's XMP metadata declares AI generation (IPTC <code class="font-mono text-xs">trainedAlgorithmicMedia</code>),
        the score is reduced by 0.25 instead. A self-declared origin is the
        strongest provenance signal we recognise.
      </li>
      <li>
        <span class="font-medium text-text-light dark:text-quartz">Composite-evidence cap (maximum 55).</span>
        When both regional detectors (segmented ELA and colour temperature) flag anomalies in the same image, the score is capped at 55.
        Two independent regional detectors agreeing is a strong indicator of
        compositing that overrides clean whole-image analysis. (Shadow
        consistency and splice boundary are available as on-demand
        investigation tools but do not contribute to this cap.)
      </li>
      <li>
        <span class="font-medium text-text-light dark:text-quartz">AI-detection cap.</span>
        When the AI-detection ensemble returns a "synthetic" verdict, the score is capped at 25 for high confidence, 35 for medium and 45 for low.
        An "inconclusive" verdict caps the score at 55.
        This stops a clean EXIF block or unrelated Content Credentials from
        lifting the score when AI detection has already flagged the content.
      </li>
      <li>
        <span class="font-medium text-text-light dark:text-quartz">Low-resolution cap (maximum 55).</span>
        When an image's shorter edge is under 768 pixels, or it has fewer than 1 million pixels in total, the score is capped at 55.
        Below that size the AI-detection models and the regional checks work
        outside the range they were tested on, so a high score would claim
        more confidence than the analysis can support.
      </li>
      <li>
        <span class="font-medium text-text-light dark:text-quartz">Self-declared AI caps.</span>
        When Content Credentials or XMP metadata declare the file to be AI-generated (<code class="font-mono text-xs">trainedAlgorithmicMedia</code>), the score is capped at 25.
        When they declare a real photograph with AI-generated parts (<code class="font-mono text-xs">compositeWithTrainedAlgorithmicMedia</code>, as written by tools such as generative fill), the score is capped at 55.
        This is disclosure, not condemnation.
      </li>
    </ol>

    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      <span class="font-medium">The result says which cap set the score.</span>
      When a cap holds the score down, the result names it in a
      plain sentence, for example &ldquo;Capped at 55 because this image is
      small&rdquo;. The same line appears in the PDF report, in the REST API
      (<code class="font-mono text-xs">scoreCaps</code>) and in the
      <code class="font-mono text-xs">jura</code> command line. A capped score
      can be the same for very different images, so read it alongside the AI
      check's own finding, which the result shows first.
    </p>

    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      <span class="font-medium">Screenshots and documents.</span>
      A content-type check runs first. When it classes an image as a screenshot
      or a document, the AI-detection result is set to neutral (no opinion) in
      the score, and the AI-detection cap (step 5) does not apply, because both
      AI models were trained on photographs only. The AI-detection
      result does not move the band either: a screenshot scoring 70 or more is
      not held to Uncertain because the AI check was inconclusive.
    </p>

    <p class="text-xs muted-help mb-6 italic">
      No single weighting ratio captures the full calculation. The
      headline 20% EXIF / 80% forensic ratio describes only step 2 above.
      The caps in steps 4 to 7 can each hold the score between 25 and 55,
      whatever the weighted sum. An image whose Content Credentials declare
      it AI-generated, for example, lands at or below 25 however clean its
      EXIF is.
    </p>

    <!-- Document mode (B5): the band rule is pinned by helpNumbers.test.ts -->
    <h3 id="document-mode" class="font-heading text-lg text-text-light dark:text-quartz mb-3 mt-6 leading-tight scroll-mt-20">
            Document mode (PDF)
    </h3>

    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      A PDF is analysed read only, in single and batch checks, the
      <code class="font-mono text-xs">jura</code> command line and the REST API
      (see
      <a href="/help/format-support" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline">Format support</a>).
      Jura Trace checks the file's structure and its recorded history (the PDF
      details check, the one forensic check for PDFs), and reads
      its Content Credentials if it has any. The image checks above do not run,
      and images inside the PDF are not examined. Other document types, such as
      DOCX, TXT and CSV, are refused.
    </p>

    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      Jura Trace shows no score for a PDF, on the screen or in the report. A number
      is kept with the stored result, but it does not set the band. The band comes
      from its Content Credentials, and from
      whether the file names an AI tool as the software that made it. Nothing
      else about the file moves it:
    </p>

    <div class="overflow-x-auto mb-4">
      <table class="w-full text-sm border-collapse" aria-label="How the band is set for a PDF">
        <thead>
          <tr class="border-b border-border-light dark:border-border-dark">
            <th class="text-left py-2 pr-6 font-medium text-text-light dark:text-quartz">Content Credentials</th>
            <th class="text-left py-2 font-medium text-text-light dark:text-quartz">Band</th>
          </tr>
        </thead>
        <tbody class="divide-y divide-border-light dark:divide-border-dark">
          <tr>
            <td class="py-2.5 pr-6 muted-help">Declare AI generation, or fail validation. A declaration of AI generation in the file's XMP metadata counts too, and so does a Producer or Creator field that names an AI tool such as ChatGPT</td>
            <td class="py-2.5 text-cinnabar-dark dark:text-cinnabar-light font-medium">Low Trust</td>
          </tr>
          <tr>
            <td class="py-2.5 pr-6 muted-help">Valid, from a signer on a C2PA trust list</td>
            <td class="py-2.5 text-amber-dark dark:text-amber-light font-medium">Uncertain</td>
          </tr>
          <tr>
            <td class="py-2.5 pr-6 muted-help">Anything else: none, valid from a signer on no trust list, or could not be read</td>
            <td class="py-2.5 text-flint-dark dark:text-flint-light font-medium">Inconclusive</td>
          </tr>
        </tbody>
      </table>
    </div>

    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      A declaration of AI generation, or credentials that fail validation, give
      Low Trust even when the signer is on a trust list. A PDF never reaches High
      Trust, and a signer on no trust list adds nothing. Signature fields in the
      PDF are listed, but Jura Trace does not check the signature, so they do not
      move the band. A PDF with more than one set of Content Credentials cannot be
      read yet, and the result says so. Jura Trace is a C2PA Conformant Validator
      for JPEG, PNG, TIFF and WebP. That listing does not cover PDF.
    </p>

    <p id="receipts" class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4 scroll-mt-20">
      <strong class="font-medium">Receipts, invoices and other documents.</strong>
      AI image tools can now make a receipt or invoice that looks real. Jura
      Trace can show that a file declares an AI tool, through its Content
      Credentials or its metadata. It cannot show that a receipt is genuine. A
      screenshot, a print or a photo of the screen removes Content Credentials
      and metadata. When an image looks like a scanned page, Jura Trace turns
      off its AI-image detector, because that detector is not reliable on
      documents, and an AI-made receipt looks the same to that check. Jura Trace
      does not read the text on a receipt or check its totals. Matching the
      receipt to the card payment, and asking the shop, are still the checks
      that decide.
    </p>

    <!-- Not legal proof callout -->
    <div
      class="rounded border border-border-light dark:border-border-dark bg-white dark:bg-graphite px-4 py-3 text-sm text-text-light dark:text-quartz leading-relaxed"
      role="note"
    >
      <span class="font-medium text-text-light dark:text-quartz">Important: </span>
      The combined signal score is a confidence indicator, not legal proof. A score of 100 means no check found anything to flag. It does not mean the content is real. See
      <a href="#limitations" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline">What a check cannot show</a>
      below.
    </div>

  </section>


  <!-- ── 2. Investigation Modes ─────────────────────────────────────────── -->
  <section aria-labelledby="investigation-modes-heading" class="mb-12" id="investigation-modes">

    <h2
      id="investigation-modes-heading"
      class="font-heading text-2xl text-text-light dark:text-quartz mb-4 leading-tight tracking-heading"
    >
            Investigation modes
    </h2>

    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-6">
      Choose a mode before you start. Quick is faster and suits routine checks.
      Deep adds seven more checks, five that count in the score and two (DCT and
      Fourier) that are shown but do not change it, and suits a file you have a
      specific concern about.
    </p>

    <div class="overflow-x-auto mb-4">
      <table class="w-full text-sm border-collapse" aria-label="Investigation modes comparison">
        <thead>
          <tr class="border-b border-border-light dark:border-border-dark">
            <th class="text-left py-2 pr-6 font-medium text-text-light dark:text-quartz">Mode</th>
            <th class="text-left py-2 pr-6 font-medium text-text-light dark:text-quartz">Typical time</th>
            <th class="text-left py-2 pr-6 font-medium text-text-light dark:text-quartz">Checks that run</th>
            <th class="text-left py-2 font-medium text-text-light dark:text-quartz">Best for</th>
          </tr>
        </thead>
        <tbody class="divide-y divide-border-light dark:divide-border-dark">
          <tr>
            <td class="py-2.5 pr-6 font-medium text-text-light dark:text-quartz">Quick</td>
            <td class="py-2.5 pr-6 tabular-nums muted-help">~15 s</td>
            <td class="py-2.5 pr-6 muted-help">4 image checks: camera metadata, ELA (JPEG only), AI classifier, AI image comparison. Content Credentials and the watermark are read too</td>
            <td class="py-2.5 muted-help">Routine triage and quick first checks</td>
          </tr>
          <tr>
            <td class="py-2.5 pr-6 font-medium text-text-light dark:text-quartz">Deep</td>
            <td class="py-2.5 pr-6 tabular-nums muted-help">~60 s</td>
            <td class="py-2.5 pr-6 muted-help">Everything in Quick, plus noise analysis, copy-move check, JPEG ghost (JPEG only), regional ELA (JPEG only), colour temperature, DCT and Fourier: 11 image checks for a JPEG, 8 for other image formats</td>
            <td class="py-2.5 muted-help">Investigating specific concerns or disputed content</td>
          </tr>
        </tbody>
      </table>
    </div>

    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      Noise analysis, copy-move check, JPEG ghost, the regional checks
      (regional ELA and colour temperature), DCT and Fourier run in Deep mode
      only. Quick mode leaves those sections blank. ELA, regional ELA and JPEG ghost rely on
      JPEG compression blocks, so they run on JPEG files only, in either mode.
    </p>

    <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
      The REST API and the <code class="font-mono text-xs">jura</code> command
      line call these two modes <code class="font-mono text-xs">standard</code> and
      <code class="font-mono text-xs">deep</code>. They also accept a
      <code class="font-mono text-xs">quick</code> mode, which
      reads only the EXIF metadata and Content Credentials and does not call the
      analysis engine, and <code class="font-mono text-xs">archival</code>, which
      runs exactly what Deep runs. The on-demand tools (neighbouring pixels, shadow
      consistency, splice boundary) can be started from the results in
      either mode.
    </p>

  </section>


  <!-- ── 3. Detector Reference ──────────────────────────────────────────── -->
  <section aria-labelledby="detector-reference-heading" class="mb-12" id="detector-reference">

    <h2
      id="detector-reference-heading"
      class="font-heading text-2xl text-text-light dark:text-quartz mb-2 leading-tight tracking-heading"
    >
            Detector reference
    </h2>

    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      Expand each detector to learn what it measures, how it works, and when it
      may produce false positives. All detectors run locally on your device.
      No data is transmitted externally.
    </p>

    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-6">
      Jura Trace has 15 forensic checks: 14 for images and 1 for PDFs. The entries
      below cover the <strong class="text-text-light dark:text-quartz font-medium">automatic checks</strong>
      that feed the combined signal score, in the modes shown in each entry's
      <em>Active in modes</em> line, with Content Credentials, which is provenance
      and counted apart from the 15. Video deepfake analysis is
      listed last for reference only: it is
      <strong class="text-text-light dark:text-quartz font-medium">not in this release</strong>.
      DCT analysis and Fourier analysis run in Deep mode and are shown in the
      results for information only. They are explained on the
      <a href="/help/forensic-detectors" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline">Detector reference</a> page.
      These detectors run on still images only. MP4, MOV and M4A files are read
      for Content Credentials only, and PDFs take document mode (see
      <a href="#document-mode" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline">Document mode</a>). Below the automatic detectors, a separate panel
      lists the three
      <strong class="text-text-light dark:text-quartz font-medium">on-demand investigation tools</strong>:
      you can start them from the results when the
      automatic signals are ambiguous or when a specific question needs a targeted
      probe. The on-demand tools do not contribute to the numeric combined signal score.
    </p>

    <!--
      Current count (v1.3, BL-DOC-009): 15 forensic checks, 14 for images and
      1 for PDFs, as docs/forensic-checks.md counts them and
      ui/src/lib/helpCounts.test.ts checks against engine_detectors_expected.
      The notes below are the history of the lineup.

      Detector lineup after Sprint 28 tech-debt audit (April 2026) and the
      S28 follow-up Option 2 reconciliation (April 2026):

      Automatic (in trust scoring) — 10 detectors at v1.0, matching the
      Rust detectors_run writer vocabulary in src-tauri/src/lib.rs and the
      TypeScript DETECTOR_ID_LABELS map in ui/src/lib/detectorLabels.ts
      (modulo `transcription` which is preprocessing infrastructure, not
      a forensic detector, and so lives only in detectorLabels for DB
      recording purposes):
        1. EXIF Anomaly
        2. C2PA Provenance
        3. ELA
        4. Noise Analysis
        5. Copy-Move
        6. AI Generation (AI classifier + AI image comparison)
        7. JPEG Ghost (0.5× weight — S28-4)
        8. Segmented ELA
        9. Colour Temperature
        10. AI image comparison (blends into the AI score)

      Watermark Extraction was the 11th automatic detector through rc.x
      (DWT-DCT-SVD), deferred on 2026-05-21 and later removed. From v1.3.0
      (B1 phase 5, V1_SHOW_WATERMARK=true) the TrustMark-Q watermark check
      runs on images as a provenance lookup, not a detector: it is listed
      in detectors_run as `watermark` but is not counted here and never
      changes the combined signal score. See /help/verify#watermark.

      Under evaluation (NOT in v1.0 trust scoring):
        Video Deepfake — dropped from v1.0 on 2 May 2026 pending Global
        Majority device calibration. Under evaluation for a future
        release once Sora / Runway Gen-3 / HeyGen / Synthesia recall
        and platform-forwarded robustness are published. The detector
        entry remains in the reference below for transparency with an
        "Under evaluation" tag.

      On-demand investigation tools (NOT in trust scoring):
        NPR — demoted S28-3 (April 2026)
        Shadow Consistency — demoted April 2026
        Splice Boundary — demoted April 2026

      Removed entirely (scoring detectors):
        Chromatic Aberration — S28-1 (April 2026), audit 1/5 accuracy
        Diffusion artefacts — S28-2 (April 2026), superseded by UnivFD probe (now v9)
        Seasonal indicators — Sprint 27 April 2026, pseudoscience
        Weather scoring detector — Sprint 27 April 2026, was browser-mock only
          (NOTE: a manual Weather Context lookup IS live in Enhanced mode via
           fetch_weather_context / Open-Meteo; it does not feed the combined signal score.
           Documented on the Check help page §10.)
    -->

    <h3 class="font-heading text-lg text-text-light dark:text-quartz mb-3 mt-2 tracking-heading">
      Automatic detectors
    </h3>

    <div class="space-y-2">

      <!-- 1. EXIF Anomaly Detection -->
      <details class="group rounded border border-border-light dark:border-border-dark bg-white dark:bg-graphite">
        <summary
          class="flex items-center justify-between gap-3 px-4 py-3 cursor-pointer list-none
                 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-lapis rounded"
        >
          <span class="flex items-center gap-3">
            <span class="text-xs font-mono tabular-nums muted-help w-5 flex-shrink-0" aria-hidden="true">01</span>
            <span class="font-medium text-sm text-text-light dark:text-quartz">Camera metadata</span>
          </span>
          <span class="flex-shrink-0 text-xs muted-help select-none">
            <span class="hidden group-open:inline">Close</span>
            <span class="group-open:hidden">Details</span>
          </span>
        </summary>
        <div class="px-4 pb-4 pt-3 border-t border-border-light dark:border-border-dark">
          <dl class="space-y-3 text-sm">
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">What it measures</dt>
              <dd class="muted-help leading-relaxed">
                Consistency of the metadata embedded in a file at the time of capture, including camera model, GPS coordinates, timestamps, software tags, and resolution values.
              </dd>
            </div>
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">How it works</dt>
              <dd class="muted-help leading-relaxed">
                Applies consistency rules to the file's EXIF data: checking whether timestamps are plausible, whether GPS data matches declared location, whether a software editor tag has been added after capture, and whether resolution values are internally consistent. A further set of injection-detection sub-checks looks for fabricated or reconstructed metadata blocks: programmatic imaging libraries in the Software field (Pillow, ImageMagick, OpenCV), canonical template timestamps, GPS at exact integer degrees, cameras whose firmware always writes a MakerNote but where none is present, and iPhones declaring an sRGB colour space without a MakerNote. The XMP packet is also parsed for AI-provenance fields (<code class="text-xs text-text-light dark:text-quartz">Iptc4xmpExt:DigitalSourceType</code>, the IPTC ground-truth AI declaration, and <code class="text-xs text-text-light dark:text-quartz">xmp:CreatorTool</code>, generator name and version), so files that self-declare AI origin are flagged directly. The <code class="text-xs text-text-light dark:text-quartz">xmpMM:History</code> edit-history stack is parsed to surface timestamped edit lineage: if manipulation tool signatures (clone stamp, content-aware fill, healing brush, generative fill) appear in the history, a High-severity finding is raised; a compound signal also fires when a phone-captured image shows multiple save actions from a desktop editor.
              </dd>
            </div>
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">What a positive finding means</dt>
              <dd class="muted-help leading-relaxed">
                One or more metadata fields are missing, inconsistent, or contain signatures associated with editing software or scripted pipelines. This may indicate the metadata was stripped, altered, or fabricated after the original capture.
              </dd>
            </div>
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">Known false positive triggers</dt>
              <dd class="muted-help leading-relaxed">
                Intentional EXIF stripping for privacy (common before sharing images online), CMS or social media platforms that remove or rewrite metadata, and screenshots (which lack camera data by design). The injection sub-checks can also fire on legitimate scientific or archival workflows that re-encode images through Pillow or ImageMagick, on timer-triggered or time-lapse rigs that produce round-second timestamps, on third-party iPhone camera apps that write sRGB intentionally, and on images that have been through Google Photos, WhatsApp or similar platforms which strip MakerNote data. XMP provenance is a self-declaration: a file can assert <code class="text-xs text-text-light dark:text-quartz">digitalCapture</code> in its XMP even if the pixels were in fact generated, and an AI-generated file whose XMP packet has been stripped will never trigger the XMP checks. A file that does not say it was made with AI tells you nothing either way. The multi-save history compound check only triggers on phone-vendor captures with three or more save actions from a desktop editor. Multiple saves from Photoshop on a DSLR capture is a normal RAW workflow and does not trigger.
              </dd>
            </div>
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">Active in modes</dt>
              <dd class="muted-help">Quick &#183; Deep</dd>
            </div>
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">Known limitations</dt>
              <dd class="muted-help leading-relaxed">
                Limited to metadata embedded at capture time. Cannot detect modifications to the image content itself, only inconsistencies in the surrounding metadata. A file with no EXIF metadata still lowers the metadata part of the combined signal score, although the finding says this is common for shared copies; PNG, WebP, AVIF and HEIC files lose less, because those formats rarely carry it. The injection-detection sub-checks (programmatic library, template timestamp, integer GPS, MakerNote absence, iPhone sRGB) fire only on JPEG files with EXIF metadata present; stripped metadata produces no injection signal. XMP AI-provenance checks rely on self-declared metadata: a file can assert <code class="text-xs text-text-light dark:text-quartz">digitalCapture</code> in XMP even if the pixels were generated, and an AI-generated file whose XMP has been stripped will never trigger the XMP checks. The <code class="text-xs text-text-light dark:text-quartz">xmpMM:History</code> edit-history parser reads standard Photoshop history entries, which record application-level saves but do not record tool-level detail; Class H fires on non-standard history entries that do carry manipulation tool names.
              </dd>
            </div>
          </dl>
        </div>
      </details>

      <!-- 2. C2PA Provenance -->
      <details class="group rounded border border-border-light dark:border-border-dark bg-white dark:bg-graphite">
        <summary
          class="flex items-center justify-between gap-3 px-4 py-3 cursor-pointer list-none
                 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-lapis rounded"
        >
          <span class="flex items-center gap-3">
            <span class="text-xs font-mono tabular-nums muted-help w-5 flex-shrink-0" aria-hidden="true">02</span>
            <span class="font-medium text-sm text-text-light dark:text-quartz">Content Credentials</span>
          </span>
          <span class="flex-shrink-0 text-xs muted-help select-none">
            <span class="hidden group-open:inline">Close</span>
            <span class="group-open:hidden">Details</span>
          </span>
        </summary>
        <div class="px-4 pb-4 pt-3 border-t border-border-light dark:border-border-dark">
          <dl class="space-y-3 text-sm">
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">What it measures</dt>
              <dd class="muted-help leading-relaxed">
                Whether the file carries a cryptographically signed provenance record: a digital certificate of origin created at the point of capture or production, following the Coalition for Content Provenance and Authenticity (C2PA) open standard.
              </dd>
            </div>
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">How it works</dt>
              <dd class="muted-help leading-relaxed">
                Reads the embedded Content Credentials and checks their signature. If valid, extracts the claim generator field to detect whether a known AI creation tool signed the credentials. An AI-generated image signed by its creator will carry valid credentials. Those credentials are then read as saying AI was used, not as a sign of where a camera photo came from.
              </dd>
            </div>
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">What a positive finding means</dt>
              <dd class="muted-help leading-relaxed">
                Valid credentials mean the file has not changed since signing. Invalid or absent credentials mean this standard tells you nothing about the file. It does not mean the content is false.
              </dd>
            </div>
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">Known false positive triggers</dt>
              <dd class="muted-help leading-relaxed">
                Most existing images and documents do not carry C2PA credentials. Absence of credentials is not a negative finding: it simply means this standard tells you nothing about the file.
              </dd>
            </div>
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">Active in modes</dt>
              <dd class="muted-help">Quick &#183; Deep</dd>
            </div>
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">Known limitations</dt>
              <dd class="muted-help leading-relaxed">
                When you sign with Jura Trace (Local Signing), the certificate is made on your computer. Other C2PA tools, such as Adobe's Content Authenticity site, will find the credentials valid but will not show the signer as trusted. Institutional trust requires a certificate from a C2PA Trust List authority. The trust lists ship with the app and are read on your computer; the credentials panel says when they were fetched, so a signer added after that date shows as not trusted. It also says whether a trusted signer is on the C2PA trust list or the older Interim Trust List, which closed in January 2026. Jura Trace does not contact certificate authorities to check whether a signing certificate has been revoked, in either network mode. When a credential carries a certificate status response stored at signing, it is checked on your computer; otherwise the result says revocation was not checked.
              </dd>
            </div>
          </dl>
        </div>
      </details>

      <!-- 3. Error Level Analysis -->
      <details class="group rounded border border-border-light dark:border-border-dark bg-white dark:bg-graphite">
        <summary
          class="flex items-center justify-between gap-3 px-4 py-3 cursor-pointer list-none
                 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-lapis rounded"
        >
          <span class="flex items-center gap-3">
            <span class="text-xs font-mono tabular-nums muted-help w-5 flex-shrink-0" aria-hidden="true">03</span>
            <span class="font-medium text-sm text-text-light dark:text-quartz">Error level analysis (ELA)</span>
          </span>
          <span class="flex-shrink-0 text-xs muted-help select-none">
            <span class="hidden group-open:inline">Close</span>
            <span class="group-open:hidden">Details</span>
          </span>
        </summary>
        <div class="px-4 pb-4 pt-3 border-t border-border-light dark:border-border-dark">
          <dl class="space-y-3 text-sm">
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">What it measures</dt>
              <dd class="muted-help leading-relaxed">
                Differences in compression error across regions of an image. Every time a JPEG image is saved, it loses a predictable amount of information. ELA amplifies those differences to reveal regions that have been saved a different number of times from the rest of the image.
              </dd>
            </div>
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">How it works</dt>
              <dd class="muted-help leading-relaxed">
                Re-compresses the image at a known quality level and subtracts the result from the original. In an unedited image, error levels are uniform across the frame. Regions pasted in from another source, or edited after the original compression, show higher error levels than the surrounding image and appear brighter in the ELA heatmap.
              </dd>
            </div>
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">What a positive finding means</dt>
              <dd class="muted-help leading-relaxed">
                Uneven error levels suggest one or more regions were modified after the original file was created, or were composited from a source with a different compression history.
              </dd>
            </div>
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">Known false positive triggers</dt>
              <dd class="muted-help leading-relaxed">
                High-detail areas (foliage, fabric, hair) naturally produce higher ELA values. Multiple rounds of social media recompression can produce uniform but elevated error levels across the whole image, reducing sensitivity. ELA runs on JPEG files only, so PNG, TIFF, WebP, HEIC and AVIF files get no ELA reading.
              </dd>
            </div>
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">Active in modes</dt>
              <dd class="muted-help">Quick &#183; Deep (JPEG files only)</dd>
            </div>
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">Known limitations</dt>
              <dd class="muted-help leading-relaxed">
                Unreliable on multiply-compressed JPEG images. Social media platforms compress images multiple times, creating ELA artefacts indistinguishable from manipulation. ELA's effective contribution is tempered in trust scoring to reflect this limitation; see the Signal Weighting table below for the current weight in `compute_trust`.
              </dd>
            </div>
          </dl>
        </div>
      </details>

      <!-- 4. Noise Analysis -->
      <details class="group rounded border border-border-light dark:border-border-dark bg-white dark:bg-graphite">
        <summary
          class="flex items-center justify-between gap-3 px-4 py-3 cursor-pointer list-none
                 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-lapis rounded"
        >
          <span class="flex items-center gap-3">
            <span class="text-xs font-mono tabular-nums muted-help w-5 flex-shrink-0" aria-hidden="true">04</span>
            <span class="font-medium text-sm text-text-light dark:text-quartz">Noise analysis</span>
          </span>
          <span class="flex-shrink-0 text-xs muted-help select-none">
            <span class="hidden group-open:inline">Close</span>
            <span class="group-open:hidden">Details</span>
          </span>
        </summary>
        <div class="px-4 pb-4 pt-3 border-t border-border-light dark:border-border-dark">
          <dl class="space-y-3 text-sm">
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">What it measures</dt>
              <dd class="muted-help leading-relaxed">
                The distribution and consistency of noise grain across the image. Cameras introduce a characteristic noise pattern at the sensor level. AI-generated images often lack this natural grain distribution.
              </dd>
            </div>
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">How it works</dt>
              <dd class="muted-help leading-relaxed">
                Divides the image into blocks and measures variance within each block. Compares the variance distribution across blocks against expected natural camera noise patterns. Blocks with significantly higher or lower noise than their neighbours are flagged as anomalous.
              </dd>
            </div>
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">What a positive finding means</dt>
              <dd class="muted-help leading-relaxed">
                Unnaturally uniform noise across the image may indicate AI generation. Localised noise anomalies between regions may indicate compositing from sources with different sensor noise profiles.
              </dd>
            </div>
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">Known false positive triggers</dt>
              <dd class="muted-help leading-relaxed">
                Heavily sharpened images, images with applied noise reduction, screenshots, and illustrations all have non-camera-like noise profiles and may trigger this detector without indicating manipulation.
              </dd>
            </div>
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">Active in modes</dt>
              <dd class="muted-help">Deep</dd>
            </div>
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">Known limitations</dt>
              <dd class="muted-help leading-relaxed">
                May flag unedited images with deliberate grain (film scans, night photography, high-ISO captures) Cannot distinguish artistic noise from manipulation-related noise inconsistency.
              </dd>
            </div>
          </dl>
        </div>
      </details>

      <!-- 5. Copy-Move Detection -->
      <details class="group rounded border border-border-light dark:border-border-dark bg-white dark:bg-graphite">
        <summary
          class="flex items-center justify-between gap-3 px-4 py-3 cursor-pointer list-none
                 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-lapis rounded"
        >
          <span class="flex items-center gap-3">
            <span class="text-xs font-mono tabular-nums muted-help w-5 flex-shrink-0" aria-hidden="true">05</span>
            <span class="font-medium text-sm text-text-light dark:text-quartz">Copy-move check</span>
          </span>
          <span class="flex-shrink-0 text-xs muted-help select-none">
            <span class="hidden group-open:inline">Close</span>
            <span class="group-open:hidden">Details</span>
          </span>
        </summary>
        <div class="px-4 pb-4 pt-3 border-t border-border-light dark:border-border-dark">
          <dl class="space-y-3 text-sm">
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">What it measures</dt>
              <dd class="muted-help leading-relaxed">
                Whether any region of an image has been duplicated from another part of the same image: a technique commonly used to clone out unwanted content or replicate objects.
              </dd>
            </div>
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">How it works</dt>
              <dd class="muted-help leading-relaxed">
                Extracts SIFT (Scale-Invariant Feature Transform) descriptors from image patches and performs nearest-neighbour self-matching with Lowe's ratio test. Matched pairs that are spatially separated but visually similar are filtered through RANSAC geometric verification and DBSCAN clustering to identify coherent clone regions.
              </dd>
            </div>
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">What a positive finding means</dt>
              <dd class="muted-help leading-relaxed">
                One or more regions appear to have been copied from elsewhere in the same image. This is a reliable indicator of manual editing with a clone stamp or healing brush tool. SIFT detects clones even when the copied region has been rotated or scaled before pasting.
              </dd>
            </div>
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">Known false positive triggers</dt>
              <dd class="muted-help leading-relaxed">
                Images with naturally repeating patterns (wallpaper, tiling, fabric, crowd scenes) may produce false matches, though Lowe's ratio test and RANSAC geometric verification significantly reduce these. Very small images or images with few distinguishable features are also more susceptible.
              </dd>
            </div>
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">Active in modes</dt>
              <dd class="muted-help">Deep</dd>
            </div>
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">Known limitations</dt>
              <dd class="muted-help leading-relaxed">
                Detection requires that the cloned region contains enough gradient structure for SIFT keypoints. Flat, low-texture regions (plain skies, smooth walls) may not yield enough keypoints to detect copying even when a forgery is present. Performance also degrades on heavily compressed images where keypoints are destroyed. Clones in images below approximately 128&times;128 pixels are not attempted.
              </dd>
            </div>
          </dl>
        </div>
      </details>

      <!-- 6. AI Generation Detection -->
      <details class="group rounded border border-border-light dark:border-border-dark bg-white dark:bg-graphite">
        <summary
          class="flex items-center justify-between gap-3 px-4 py-3 cursor-pointer list-none
                 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-lapis rounded"
        >
          <span class="flex items-center gap-3">
            <span class="text-xs font-mono tabular-nums muted-help w-5 flex-shrink-0" aria-hidden="true">06</span>
            <span class="font-medium text-sm text-text-light dark:text-quartz">AI classifier</span>
          </span>
          <span class="flex-shrink-0 text-xs muted-help select-none">
            <span class="hidden group-open:inline">Close</span>
            <span class="group-open:hidden">Details</span>
          </span>
        </summary>
        <div class="px-4 pb-4 pt-3 border-t border-border-light dark:border-border-dark">
          <dl class="space-y-3 text-sm">
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">What it measures</dt>
              <dd class="muted-help leading-relaxed">
                Statistical patterns in the image that distinguish AI-generated imagery from photographs taken with a real camera. AI generation models leave characteristic fingerprints in noise, texture, and spectral distributions.
              </dd>
            </div>
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">How it works</dt>
              <dd class="muted-help leading-relaxed">
                Extracts an 84-feature vector across six feature classes: <strong>noise statistics</strong> (LSB randomness, LSB entropy, LF/HF ratio, anisotropy); <strong>spectral decay patterns</strong>; <strong>Local Binary Pattern (LBP) texture descriptors</strong>; <strong>Grey-Level Co-occurrence Matrix (GLCM) contrast measures</strong>; <strong>demosaic inter-channel coherence</strong>; and <strong>PRNU sensor pattern consistency</strong>. The PRNU class measures spatial autocorrelation of the noise residual following the Lukáš/Fridrich/Goljan 2006 PRNU framework, which exposes asymmetric horizontal-vertical noise patterns that distinguish diffusion-model outputs from real camera sensor noise. The PRNU asymmetry signal surfaces in the Check page list of checks when it triggers. The AI classifier was trained on the first 80 of these features; the four added since (LF/HF ratio, noise anisotropy mean and spread, and demosaic inter-channel coherence) are extracted but not used by the shipped model. A gradient boosting classifier (GBM, trained on over 10,000 images from 14 generator families, cross-validation AUC&#8209;ROC 0.9868, false-positive rate on real photographs 4.54% at a 0.5 threshold, measured on its training images) assigns a probability score. This is combined with the AI image comparison into one AI score. The AI image comparison is a logistic regression classifier on 1,664 image features from three encoders, CLIP ViT&#8209;B/32, PE&#8209;Core&#8209;B16 and Community Forensics ViT&#8209;S/16, trained on the v10 training set (which includes platform-forwarded and PNG, TIFF, WebP and HEIC copies) plus images from 2026 generators. Its v1.3.0 test results, for the AI check as a whole, are on the Model cards page. A combined AI score above 0.66 counts as a synthetic reading, and one below 0.25 as looking like a camera photo.
              </dd>
            </div>
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">What a positive finding means</dt>
              <dd class="muted-help leading-relaxed">
                The statistical properties of the image are more consistent with AI generation than camera capture. Higher-confidence findings indicate multiple independent features pointing in the same direction.
              </dd>
            </div>
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">Known false positive triggers</dt>
              <dd class="muted-help leading-relaxed">
                Heavily processed photographs, CGI renders, composite illustrations, and images that have undergone multiple rounds of compression may exhibit AI-like statistical properties. Real photographs wrongly flagged as AI: 4.54% for the AI classifier, measured on its training images, so likely optimistic. The v1.3.0 test results for the AI check as a whole are on the Model cards page. Review every result.
              </dd>
            </div>
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">Active in modes</dt>
              <dd class="muted-help">Quick &#183; Deep</dd>
            </div>
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">Known limitations</dt>
              <dd class="muted-help leading-relaxed">
                The AI classifier was trained on over 10,000 images across 14 generator families; it shipped in v1.0.0 (June 2026) and is unchanged since. The AI image comparison is new in v1.3.0 and replaces the v10onnx probe used from v1.0.0 to v1.2.0. Either may underperform on outputs from generators not represented in its training data, and generators released after their training may be missed. Minimum image size: 128&#215;128 pixels. See the <a href="/help/model-cards#univfd-probe" class="text-lapis dark:text-lapis-light underline hover:no-underline">model card</a>. See also the <a href="/help/model-cards#gbm-classifier" class="text-lapis dark:text-lapis-light underline hover:no-underline">AI classifier model card</a> for full training data documentation. The AI classifier&#8217;s confidence is calibrated for JPEG inputs; on other formats (PNG, TIFF, WebP, AVIF) its contribution is floored to a wider uncertainty band and the AI image comparison carries the primary signal, so AI images in those formats may get an &#8220;Uncertain&#8221; result rather than a confident one. On screenshots and documents AI detection is set to neutral. From v1.3.0 a small trained check on the CLIP features can also mark an image that the other checks call a photograph, and that has no camera metadata, as a scan or a screenshot; the app then says so (see <a href="#scoring-formula" class="text-lapis dark:text-lapis-light underline hover:no-underline">Scoring formula</a>).
              </dd>
            </div>
          </dl>
        </div>
      </details>

      <!-- 7. JPEG Ghost -->
      <details class="group rounded border border-border-light dark:border-border-dark bg-white dark:bg-graphite">
        <summary
          class="flex items-center justify-between gap-3 px-4 py-3 cursor-pointer list-none
                 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-lapis rounded"
        >
          <span class="flex items-center gap-3">
            <span class="text-xs font-mono tabular-nums muted-help w-5 flex-shrink-0" aria-hidden="true">07</span>
            <span class="font-medium text-sm text-text-light dark:text-quartz">JPEG ghost</span>
          </span>
          <span class="flex-shrink-0 text-xs muted-help select-none">
            <span class="hidden group-open:inline">Close</span>
            <span class="group-open:hidden">Details</span>
          </span>
        </summary>
        <div class="px-4 pb-4 pt-3 border-t border-border-light dark:border-border-dark">
          <dl class="space-y-3 text-sm">
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">What it measures</dt>
              <dd class="muted-help leading-relaxed">
                Evidence of double compression: the signature left when a region of an image was previously saved as a JPEG at a different quality level before being composited into the final file.
              </dd>
            </div>
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">How it works</dt>
              <dd class="muted-help leading-relaxed">
                Re-compresses the image at multiple quality levels and measures the deviation from the original in each block. Regions that show a minimum deviation at an unexpected quality level (different from the rest of the image) are flagged as potential JPEG ghosts, indicating they carry a different compression history from the surrounding content.
              </dd>
            </div>
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">What a positive finding means</dt>
              <dd class="muted-help leading-relaxed">
                Part of the image appears to have been saved at a different JPEG quality setting from the rest, consistent with being spliced in from a separately compressed source.
              </dd>
            </div>
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">Known false positive triggers</dt>
              <dd class="muted-help leading-relaxed">
                Overlaid graphics or watermarks added in a different application, images assembled from multiple sources for legitimate purposes (collages, contact sheets), and very low-quality JPEG files where compression dominates the signal.
              </dd>
            </div>
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">Active in modes</dt>
              <dd class="muted-help">Deep (JPEG files only)</dd>
            </div>
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">Known limitations</dt>
              <dd class="muted-help leading-relaxed">
                Only applicable to JPEG files. Produces no signal on PNG, WebP, TIFF, or other non-JPEG formats. The detector section is greyed out for non-JPEG inputs. Quality-adaptive weight applied: the effective trust-score contribution scales with a rough quality band worked out from file size per pixel (<code class="text-xs">effective_weight = 0.5 × max(band / 100, 0.3)</code>) to mitigate a structural blind spot on platform-forwarded content (Twitter/WhatsApp re-encoding wipes differential ghost signatures entirely, so at those quality levels the signal looks the same as an unedited file).
              </dd>
            </div>
            <div id="jpeg-ghost-calibration">
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">Weight calibration status</dt>
              <dd class="muted-help leading-relaxed">
                JPEG Ghost contributes to the combined signal score at a base weight of 0.5, half the weight of 1.0 given to each of ELA, noise analysis and copy-move detection. This weight is a carefully considered estimate. It has not been formally tested against real-world splice forgeries, because the current test images do not include the type of double-compression examples needed for that test. For the technical detail, see
                <code class="font-mono text-xs bg-gray-100 dark:bg-graphite-light px-1 py-0.5 rounded">docs/calibration/s28-jpeg-ghost-weight.md</code> in the source repository.
              </dd>
            </div>
          </dl>
        </div>
      </details>

      <!-- 8. Segmented ELA -->
      <details class="group rounded border border-border-light dark:border-border-dark bg-white dark:bg-graphite">
        <summary
          class="flex items-center justify-between gap-3 px-4 py-3 cursor-pointer list-none
                 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-lapis rounded"
        >
          <span class="flex items-center gap-3">
            <span class="text-xs font-mono tabular-nums muted-help w-5 flex-shrink-0" aria-hidden="true">08</span>
            <span class="font-medium text-sm text-text-light dark:text-quartz">Regional ELA</span>
          </span>
          <span class="flex-shrink-0 text-xs muted-help select-none">
            <span class="hidden group-open:inline">Close</span>
            <span class="group-open:hidden">Details</span>
          </span>
        </summary>
        <div class="px-4 pb-4 pt-3 border-t border-border-light dark:border-border-dark">
          <dl class="space-y-3 text-sm">
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">What it measures</dt>
              <dd class="muted-help leading-relaxed">
                Regional variation in compression error levels across a grid of image segments. Where standard ELA analyses the whole image uniformly, Segmented ELA examines whether specific regions are inconsistent with their neighbours: the forensic equivalent of reading the strata in individual rock layers rather than the whole formation at once.
              </dd>
            </div>
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">How it works</dt>
              <dd class="muted-help leading-relaxed">
                Divides the image into an 8&#215;8 grid (64 cells) and runs ELA independently on each cell. Applies cluster analysis to identify groups of cells with anomalously high error levels compared to the rest of the image.
              </dd>
            </div>
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">What a positive finding means</dt>
              <dd class="muted-help leading-relaxed">
                Specific regions show compression error levels inconsistent with adjacent areas, suggesting those regions may have been added from a differently compressed source.
              </dd>
            </div>
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">Known false positive triggers</dt>
              <dd class="muted-help leading-relaxed">
                Images with highly varied content types within a single frame (a person against a smooth background, text overlaid on a photograph) naturally produce regional ELA variation. Intentionally added text, logos, or watermarks will flag strongly.
              </dd>
            </div>
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">Active in modes</dt>
              <dd class="muted-help">Deep (JPEG files only)</dd>
            </div>
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">Known limitations</dt>
              <dd class="muted-help leading-relaxed">
                Grid-based analysis divides images into 8&#215;8 cells. Artefacts in a single cell may indicate localised compression differences rather than deliberate manipulation. Consider alongside other regional detectors.
              </dd>
            </div>
          </dl>
        </div>
      </details>

      <!-- 9. Colour Temperature -->
      <details class="group rounded border border-border-light dark:border-border-dark bg-white dark:bg-graphite">
        <summary
          class="flex items-center justify-between gap-3 px-4 py-3 cursor-pointer list-none
                 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-lapis rounded"
        >
          <span class="flex items-center gap-3">
            <span class="text-xs font-mono tabular-nums muted-help w-5 flex-shrink-0" aria-hidden="true">09</span>
            <span class="font-medium text-sm text-text-light dark:text-quartz">Colour temperature</span>
          </span>
          <span class="flex-shrink-0 text-xs muted-help select-none">
            <span class="hidden group-open:inline">Close</span>
            <span class="group-open:hidden">Details</span>
          </span>
        </summary>
        <div class="px-4 pb-4 pt-3 border-t border-border-light dark:border-border-dark">
          <dl class="space-y-3 text-sm">
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">What it measures</dt>
              <dd class="muted-help leading-relaxed">
                Whether the colour temperature (the warm or cool quality of the light) is consistent across different segments of the image. Elements photographed under different lighting conditions carry different colour casts even after global white balance adjustments.
              </dd>
            </div>
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">How it works</dt>
              <dd class="muted-help leading-relaxed">
                Converts the image to the CIELAB perceptual colour space and segments it into regions. Analyses the warm/cool balance (the a and b channels) of each segment. Significant divergence between segments (particularly between foreground and background) is treated as an inconsistency indicator.
              </dd>
            </div>
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">What a positive finding means</dt>
              <dd class="muted-help leading-relaxed">
                Different regions appear to have been captured under different lighting conditions. Combined with other regional signals, this increases confidence in a composite manipulation finding.
              </dd>
            </div>
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">Known false positive triggers</dt>
              <dd class="muted-help leading-relaxed">
                Images with naturally warm foreground and cool background (outdoor portrait photography, golden-hour scenes), intentional colour grading, and images that mix daylight and artificial light sources will show natural colour temperature inconsistencies.
              </dd>
            </div>
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">Active in modes</dt>
              <dd class="muted-help">Deep</dd>
            </div>
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">Known limitations</dt>
              <dd class="muted-help leading-relaxed">
                Assumes single-illuminant scenes. Mixed lighting conditions (e.g. tungsten + daylight, indoor/outdoor transitions) produce false positives. Results are most meaningful for outdoor scenes with consistent natural light.
              </dd>
            </div>
          </dl>
        </div>
      </details>

      <!-- 10. CLIP Detection -->
      <details class="group rounded border border-border-light dark:border-border-dark bg-white dark:bg-graphite">
        <summary
          class="flex items-center justify-between gap-3 px-4 py-3 cursor-pointer list-none
                 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-lapis rounded"
        >
          <span class="flex items-center gap-3">
            <span class="text-xs font-mono tabular-nums muted-help w-5 flex-shrink-0" aria-hidden="true">10</span>
            <span class="font-medium text-sm text-text-light dark:text-quartz">
              AI image comparison
            </span>
          </span>
          <span class="flex-shrink-0 text-xs muted-help select-none">
            <span class="hidden group-open:inline">Close</span>
            <span class="group-open:hidden">Details</span>
          </span>
        </summary>
        <div class="px-4 pb-4 pt-3 border-t border-border-light dark:border-border-dark">
          <dl class="space-y-3 text-sm">
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">What it measures</dt>
              <dd class="muted-help leading-relaxed">
                How closely the image resembles AI-generated images, judged from what three trained image encoders see in it rather than from low-level pixel statistics. The score shown is the AI image comparison&#8217;s, the same score that feeds the AI check.
              </dd>
            </div>
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">How it works</dt>
              <dd class="muted-help leading-relaxed">
                Passes the image through three image encoders, OpenCLIP ViT&#8209;B/32, PE&#8209;Core&#8209;B16 and Community Forensics ViT&#8209;S/16, joins their features (1,664 numbers) and scores them with a trained logistic regression, the AI image comparison. It is trained, not zero-shot. Above 0.60 reads as likely AI-generated and below 0.35 as likely a camera photograph. The encoders ship with every installer and load on first use. Separately, the CLIP encoder&#8217;s image features are compared with five fixed text descriptions (zero-shot); that comparison only draws the experimental label bars, and becomes the score only if the probe cannot load. Since v1.2.0 the CLIP text encoder is no longer shipped: it only ever encoded a fixed set of text descriptions, whose results now ship precomputed, and scores are unchanged.
              </dd>
            </div>
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">What a positive finding means</dt>
              <dd class="muted-help leading-relaxed">
                What the image shows is closer to AI images than to camera photos. This is a complementary signal that operates at a different level of abstraction to the statistical detectors.
              </dd>
            </div>
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">Known false positive triggers</dt>
              <dd class="muted-help leading-relaxed">
                Highly stylised or artistic photography, heavily post-processed images, macro photography, and subjects statistically over-represented in AI training datasets may produce elevated AI probability scores.
              </dd>
            </div>
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">Active in modes</dt>
              <dd class="muted-help">Quick &#183; Deep (skipped if the model is missing)</dd>
            </div>
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">Known limitations</dt>
              <dd class="muted-help leading-relaxed">
                The v1.3.0 test results are for the AI check as a whole and are on the model card. Non-photographic content (paintings, digital illustrations) may still trigger false positives. Requires the CLIP ViT&#8209;B/32 vision encoder, which ships with the installer; the check is skipped if it is missing. If either of the other two encoders is missing or damaged, the probe reports itself unavailable rather than falling back to an older model. See the <a href="/help/model-cards#univfd-probe" class="text-lapis dark:text-lapis-light underline hover:no-underline">model card</a> for full documentation.
              </dd>
            </div>
            <div id="clip-detection">
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">Note: class probabilities are currently experimental</dt>
              <dd class="muted-help leading-relaxed">
                The class probability bars in the results are not reliable yet: they show about 20% for every class, whatever the image. Ignore them. The AI image comparison score is the one that counts.
              </dd>
            </div>
          </dl>
        </div>
      </details>

      <!-- 12. Video Deepfake Analysis -->
      <details class="group rounded border border-border-light dark:border-border-dark bg-white dark:bg-graphite">
        <summary
          class="flex items-center justify-between gap-3 px-4 py-3 cursor-pointer list-none
                 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-lapis rounded"
        >
          <span class="flex items-center gap-3">
            <span class="text-xs font-mono tabular-nums muted-help w-5 flex-shrink-0" aria-hidden="true">11</span>
            <span class="font-medium text-sm text-text-light dark:text-quartz">Video deepfake analysis</span>
            <span
              class="inline-flex items-center px-2 py-0.5 rounded-full text-xs font-medium bg-lapis/10 text-lapis dark:text-lapis-light border border-lapis/20"
            >
              Under evaluation
            </span>
          </span>
          <span class="flex-shrink-0 text-xs muted-help select-none">
            <span class="hidden group-open:inline">Close</span>
            <span class="group-open:hidden">Details</span>
          </span>
        </summary>
        <div class="px-4 pb-4 pt-3 border-t border-border-light dark:border-border-dark">
          <p class="text-xs muted-help leading-relaxed mb-3 italic">
            Not available in this release. The methodology below describes
            the intended implementation for reference.
          </p>
          <dl class="space-y-3 text-sm">
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">What it measures</dt>
              <dd class="muted-help leading-relaxed">
                Whether a video file contains AI-generated or manipulated content, assessed frame by frame and across the temporal sequence. Temporal analysis catches inconsistencies between frames that would be invisible in a single-frame check.
              </dd>
            </div>
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">How it works</dt>
              <dd class="muted-help leading-relaxed">
                Extracts evenly-spaced frames (6 in Quick mode, 20 in Deep) and runs the full AI classifier on each frame. Three temporal consistency signals are then computed across the frame sequence: noise drift, spectral drift, and LBP texture drift. The overall score aggregates as: 50% mean frame score + 30% worst-case frame score + 20% temporal drift score.
              </dd>
            </div>
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">What a positive finding means</dt>
              <dd class="muted-help leading-relaxed">
                Either individual frames exhibit AI-generation patterns, or the statistical properties of the video change over time in ways inconsistent with natural camera footage. High temporal drift alongside clean individual frames can indicate a face swap added to footage that was otherwise unedited.
              </dd>
            </div>
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">Known false positive triggers</dt>
              <dd class="muted-help leading-relaxed">
                Video with intentional visual effects or colour grading transitions, footage assembled from multiple clips with different camera settings, and heavily compressed video (especially at low bitrates) can all produce temporal drift signals unrelated to manipulation.
              </dd>
            </div>
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">Active in modes</dt>
              <dd class="muted-help">None in this release. MP4 and MOV files are read for Content Credentials only.</dd>
            </div>
            <div>
              <dt class="font-medium text-text-light dark:text-quartz mb-0.5">Known limitations</dt>
              <dd class="muted-help leading-relaxed">
                Analyses a sample of frames (6 in Quick, 20 in Deep), not every frame. Manipulation confined to un-sampled frames may be missed. Temporal consistency signals (noise drift, spectral drift, LBP drift) require sufficient frame count for meaningful measurement. Requires FFmpeg for frame extraction.
              </dd>
            </div>
          </dl>
        </div>
      </details>


      <!-- On-demand investigation tools — visually distinct block -->
      <div
        class="mt-8 rounded-lg border border-border-light dark:border-border-dark bg-white dark:bg-graphite p-4"
        aria-labelledby="on-demand-heading"
      >
        <h3
          id="on-demand-heading"
          class="font-heading text-lg text-text-light dark:text-quartz mb-1 tracking-heading"
        >
          On-demand investigation tools
        </h3>

        <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
          You can start these tools from the results when
          the automatic signals are ambiguous or a specific question needs a targeted
          probe. They are <strong class="font-medium text-text-light dark:text-quartz">not</strong>
          part of the automatic pipeline and do not contribute to the numeric combined signal score.
        </p>

        <div class="space-y-2">

        <!-- On-demand: NPR -->
        <details class="group rounded border border-border-light dark:border-border-dark bg-white dark:bg-graphite">
          <summary
            class="flex items-center justify-between gap-3 px-4 py-3 cursor-pointer list-none
                   focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-lapis rounded"
          >
            <span class="flex items-center gap-3">
                <span class="font-medium text-sm text-text-light dark:text-quartz">Neighbouring pixels (NPR)</span>
            </span>
            <span class="flex-shrink-0 text-xs muted-help select-none">
              <span class="hidden group-open:inline">Close</span>
              <span class="group-open:hidden">Details</span>
            </span>
          </summary>
          <div class="px-4 pb-4 pt-3 border-t border-border-light dark:border-border-dark">
            <dl class="space-y-3 text-sm">
              <div>
                <dt class="font-medium text-text-light dark:text-quartz mb-0.5">What it measures</dt>
                <dd class="muted-help leading-relaxed">
                  How adjacent pixels relate to one another. Natural photographs have characteristic correlation patterns between neighbouring pixels, arising from optical blur, sensor interpolation, and scene continuity. AI generators produce pixels through a fundamentally different process that disturbs these relationships.
                </dd>
              </div>
              <div>
                <dt class="font-medium text-text-light dark:text-quartz mb-0.5">How it works</dt>
                <dd class="muted-help leading-relaxed">
                  Computes horizontal and vertical pixel correlation coefficients, the variance of pixel differences, and high-frequency energy ratios. These values are compared with the same measurements from camera photos.
                </dd>
              </div>
              <div>
                <dt class="font-medium text-text-light dark:text-quartz mb-0.5">What a positive finding means</dt>
                <dd class="muted-help leading-relaxed">
                  Pixel relationship statistics deviate significantly from natural camera output. This is a complementary AI-detection signal that is independent of ELA and noise analysis.
                </dd>
              </div>
              <div>
                <dt class="font-medium text-text-light dark:text-quartz mb-0.5">Known false positive triggers</dt>
                <dd class="muted-help leading-relaxed">
                  Heavily upscaled images, images with strong sharpening filters, and artwork or illustrations all exhibit non-photographic pixel relationships and will typically trigger this detector.
                </dd>
              </div>
              <div>
                <dt class="font-medium text-text-light dark:text-quartz mb-0.5">Active in modes</dt>
                <dd class="muted-help">On-demand investigation tool (not part of the automatic pipeline)</dd>
              </div>
              <div>
                <dt class="font-medium text-text-light dark:text-quartz mb-0.5">Known limitations</dt>
                <dd class="muted-help leading-relaxed">
                  The Tan et al. (CVPR 2024) framework uses NPR features as input to a trained classifier rather than as a standalone threshold; a hand-tuned NPR statistic is partly redundant with the AI checks, which encodes upsampling artefacts at a higher level of abstraction via CLIP features. It stays available for manual investigation of pixel-relationship patterns. Also computationally intensive and less effective on highly compressed content where pixel neighbour relationships are already disrupted by quantisation.
                </dd>
              </div>
            </dl>
          </div>
        </details>

        <!-- On-demand: Shadow Consistency -->
        <details class="group rounded border border-border-light dark:border-border-dark bg-white dark:bg-graphite">
          <summary
            class="flex items-center justify-between gap-3 px-4 py-3 cursor-pointer list-none
                   focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-lapis rounded"
          >
            <span class="flex items-center gap-3">
              <span class="font-medium text-sm text-text-light dark:text-quartz">Shadow consistency</span>
            </span>
            <span class="flex-shrink-0 text-xs muted-help select-none">
              <span class="hidden group-open:inline">Close</span>
              <span class="group-open:hidden">Details</span>
            </span>
          </summary>
          <div class="px-4 pb-4 pt-3 border-t border-border-light dark:border-border-dark">
            <dl class="space-y-3 text-sm">
              <div>
                <dt class="font-medium text-text-light dark:text-quartz mb-0.5">What it measures</dt>
                <dd class="muted-help leading-relaxed">
                  Whether the implied direction of light is consistent across different regions of the image. In a single unedited photograph, shadows and highlights all point away from the same light source. Composite images (where elements were photographed under different lighting conditions) frequently fail this check.
                </dd>
              </div>
              <div>
                <dt class="font-medium text-text-light dark:text-quartz mb-0.5">How it works</dt>
                <dd class="muted-help leading-relaxed">
                  Divides the image into regions and computes a gradient-weighted estimate of light direction (expressed as an angle) for each region. Compares estimated light directions across regions. Significant angular disagreement (weighted by the strength of the gradient signal) is treated as evidence of inconsistent lighting.
                </dd>
              </div>
              <div>
                <dt class="font-medium text-text-light dark:text-quartz mb-0.5">What a positive finding means</dt>
                <dd class="muted-help leading-relaxed">
                  Different parts of the image appear to have been lit from different directions, suggesting elements were photographed or generated separately and composited together.
                </dd>
              </div>
              <div>
                <dt class="font-medium text-text-light dark:text-quartz mb-0.5">Known false positive triggers</dt>
                <dd class="muted-help leading-relaxed">
                  Scenes with multiple artificial light sources (studio setups, concert photography, street scenes at night), reflective surfaces, and images with strong background/foreground separation can legitimately show regional lighting inconsistencies.
                </dd>
              </div>
              <div>
                <dt class="font-medium text-text-light dark:text-quartz mb-0.5">Active in modes</dt>
                <dd class="muted-help">On-demand investigation tool (not part of the automatic pipeline)</dd>
              </div>
              <div>
                <dt class="font-medium text-text-light dark:text-quartz mb-0.5">Known limitations</dt>
                <dd class="muted-help leading-relaxed">
                  The gradient-weighted light direction estimate is noisy on textured scenes and cluttered backgrounds, and in testing it added noise to the score without telling real and edited images apart reliably. The canonical shadow-constraint technique (Kee, O'Brien &amp; Farid 2013) requires user-placed shadow/object point pairs and is a better fit as a manual tool than an automatic detector. You can start it from the results to inspect light direction.
                </dd>
              </div>
            </dl>
          </div>
        </details>

        <!-- On-demand: Splice Boundary -->
        <details class="group rounded border border-border-light dark:border-border-dark bg-white dark:bg-graphite">
          <summary
            class="flex items-center justify-between gap-3 px-4 py-3 cursor-pointer list-none
                   focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-lapis rounded"
          >
            <span class="flex items-center gap-3">
              <span class="font-medium text-sm text-text-light dark:text-quartz">Splice boundary</span>
            </span>
            <span class="flex-shrink-0 text-xs muted-help select-none">
              <span class="hidden group-open:inline">Close</span>
              <span class="group-open:hidden">Details</span>
            </span>
          </summary>
          <div class="px-4 pb-4 pt-3 border-t border-border-light dark:border-border-dark">
            <dl class="space-y-3 text-sm">
              <div>
                <dt class="font-medium text-text-light dark:text-quartz mb-0.5">What it measures</dt>
                <dd class="muted-help leading-relaxed">
                  The physical boundary where one image region ends and another begins: the cut edge produced when elements are composited. Three independent edge signals are combined to localise these boundaries.
                </dd>
              </div>
              <div>
                <dt class="font-medium text-text-light dark:text-quartz mb-0.5">How it works</dt>
                <dd class="muted-help leading-relaxed">
                  Analyses three signals simultaneously: (1) JPEG DCT grid discontinuities, abrupt changes in the compression block pattern at potential splice points; (2) noise level changes, sudden shifts in noise grain across a boundary; (3) feathering artefacts, the soft-edge signature left by selection tools and layer masking. Agreement between multiple signals at the same location substantially increases confidence.
                </dd>
              </div>
              <div>
                <dt class="font-medium text-text-light dark:text-quartz mb-0.5">What a positive finding means</dt>
                <dd class="muted-help leading-relaxed">
                  One or more signals detected an anomalous edge inconsistent with natural image content. When regional ELA flags the same region, this is the highest-confidence composite manipulation signal Jura Trace can produce.
                </dd>
              </div>
              <div>
                <dt class="font-medium text-text-light dark:text-quartz mb-0.5">Known false positive triggers</dt>
                <dd class="muted-help leading-relaxed">
                  Hard vignettes, image borders, intentionally added frames or decorative edges, and embedded watermarks or logos all create artificial boundaries that can trigger this detector. Cropped images may show strong grid discontinuities at the crop boundary.
                </dd>
              </div>
              <div>
                <dt class="font-medium text-text-light dark:text-quartz mb-0.5">Active in modes</dt>
                <dd class="muted-help">On-demand investigation tool (not part of the automatic pipeline)</dd>
              </div>
              <div>
                <dt class="font-medium text-text-light dark:text-quartz mb-0.5">Known limitations</dt>
                <dd class="muted-help leading-relaxed">
                  The three-signal fusion (JPEG grid alignment, noise asymmetry, feathering) has no published validation, and in testing the detector never flagged an image, so it added noise to the score without adding value. You can start it from the results for manual inspection.
                </dd>
              </div>
            </dl>
          </div>
        </details>

        </div><!-- /on-demand space-y-2 -->
      </div><!-- /on-demand investigation tools wrapper -->

    </div><!-- /detector list -->
  </section>


  <!-- ── 4. What a Check Cannot Show ──────────────────────────────────────── -->
  <section aria-labelledby="limitations-heading" class="mb-12" id="limitations">

    <h2
      id="limitations-heading"
      class="font-heading text-2xl text-text-light dark:text-quartz mb-4 leading-tight tracking-heading"
    >
            What a check cannot show
    </h2>

    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-6">
      Jura Trace is a forensic aid. Like all forensic tools, it has limits. The
      following limitations apply to every analysis.
    </p>

    <ul class="space-y-5">

      <li class="flex gap-3 text-sm">
        <span
          class="flex-shrink-0 mt-0.5 w-4 text-center font-bold text-flint-dark dark:text-flint-light"
          aria-hidden="true"
        >&#215;</span>
        <div>
          <p class="font-medium text-text-light dark:text-quartz mb-1">Automated checks cannot tell you a file is real.</p>
          <p class="muted-help leading-relaxed">
            A high combined signal score means no detectors found anomalies. It does not mean the content is real. It means the checks found nothing to flag.
          </p>
        </div>
      </li>

      <li class="flex gap-3 text-sm">
        <span
          class="flex-shrink-0 mt-0.5 w-4 text-center font-bold text-flint-dark dark:text-flint-light"
          aria-hidden="true"
        >&#215;</span>
        <div>
          <p class="font-medium text-text-light dark:text-quartz mb-1">A low combined signal score may reflect legitimate processing.</p>
          <p class="muted-help leading-relaxed">
            Social media platforms, content management systems, and publishing workflows
            routinely recompress, resize, and strip metadata from images. These processes
            produce forensic artefacts that are indistinguishable from some manipulation
            signals. A low combined signal score on a file with a documented processing history is
            not necessarily evidence of tampering.
          </p>
        </div>
      </li>

      <li class="flex gap-3 text-sm">
        <span
          class="flex-shrink-0 mt-0.5 w-4 text-center font-bold text-flint-dark dark:text-flint-light"
          aria-hidden="true"
        >&#215;</span>
        <div>
          <p class="font-medium text-text-light dark:text-quartz mb-1">Scores should inform human judgement, not replace it.</p>
          <p class="muted-help leading-relaxed">
            No forensic detector has a zero false positive or false negative rate. Results
            must be interpreted by a human, in context, alongside other available evidence.
          </p>
        </div>
      </li>

      <li class="flex gap-3 text-sm">
        <span
          class="flex-shrink-0 mt-0.5 w-4 text-center font-bold text-flint-dark dark:text-flint-light"
          aria-hidden="true"
        >&#215;</span>
        <div>
          <p class="font-medium text-text-light dark:text-quartz mb-1">Jura Trace is not a legal authority.</p>
          <p class="muted-help leading-relaxed">
            Analysis results are not legal evidence and should not be presented as
            definitive findings in legal proceedings without appropriate expert
            interpretation. For evidential purposes, results should be treated as
            investigative indicators that warrant further examination by a qualified
            forensic specialist.
          </p>
        </div>
      </li>

      <li class="flex gap-3 text-sm">
        <span
          class="flex-shrink-0 mt-0.5 w-4 text-center font-bold text-flint-dark dark:text-flint-light"
          aria-hidden="true"
        >&#215;</span>
        <div>
          <p class="font-medium text-text-light dark:text-quartz mb-1">Detectors are trained on current AI generation techniques.</p>
          <p class="muted-help leading-relaxed">
            AI generation technology advances rapidly. Detectors trained on current model
            outputs may be less effective against future techniques, and a period of
            reduced sensitivity should be expected whenever a new generation technique
            becomes widespread. The AI-detection models in this release were trained
            before June 2026, so generators released since then may be missed.
          </p>
        </div>
      </li>

      <li class="flex gap-3 text-sm">
        <span
          class="flex-shrink-0 mt-0.5 w-4 text-center font-bold text-flint-dark dark:text-flint-light"
          aria-hidden="true"
        >&#215;</span>
        <div>
          <p class="font-medium text-text-light dark:text-quartz mb-1">Jura Trace does not say whether text was written by AI.</p>
          <p class="muted-help leading-relaxed">
            Independent studies up to 2026 show that the methods that can run privately
            on your own computer wrongly flag human writing far too often, or miss most
            text from current AI systems. This is worst for short, translated and
            non-English text. Provenance and source checks are more reliable. For a PDF,
            Jura Trace reads any Content Credentials, which can show who signed the file
            and whether they declared AI use.
          </p>
        </div>
      </li>

    </ul>

  </section>

  <div class="earth-line mb-10" aria-hidden="true"></div>

  <!-- ── 5. Signal Weighting ────────────────────────────────────────────── -->
  <section aria-labelledby="signal-weighting-heading" class="mb-12" id="signal-weighting">

    <h2
      id="signal-weighting-heading"
      class="font-heading text-2xl text-text-light dark:text-quartz mb-4 leading-tight tracking-heading"
    >
            Signal weighting
    </h2>

    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-6">
      When multiple detectors run simultaneously, their results are combined using
      a weighted ensemble. The weights reflect each detector's reliability as a
      manipulation indicator. Manipulation signals (ELA, noise analysis, copy-move
      check, JPEG ghost) are averaged together, regional signals (regional ELA,
      colour temperature) are averaged together, and the lowest of the three
      (manipulation, regional and AI detection) sets the score (see
      <a href="#scoring-formula" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline">Scoring formula</a>).
    </p>

    <div class="overflow-x-auto mb-6">
      <table class="w-full text-sm border-collapse" aria-label="Detector signal weights">
        <thead>
          <tr class="border-b border-border-light dark:border-border-dark">
            <th class="text-left py-2 pr-6 font-medium text-text-light dark:text-quartz">Detector</th>
            <th class="text-left py-2 pr-6 font-medium text-text-light dark:text-quartz">Weight</th>
            <th class="text-left py-2 font-medium text-text-light dark:text-quartz">Notes</th>
          </tr>
        </thead>
        <tbody class="divide-y divide-border-light dark:divide-border-dark">
          <tr>
            <td class="py-2.5 pr-6 text-text-light dark:text-quartz">Error level analysis</td>
            <td class="py-2.5 pr-6 tabular-nums font-medium text-text-light dark:text-quartz">1.0</td>
            <td class="py-2.5 muted-help">JPEG only. Kept at 1.0 to limit false alarms on images compressed several times</td>
          </tr>
          <tr>
            <td class="py-2.5 pr-6 text-text-light dark:text-quartz">Regional ELA</td>
            <td class="py-2.5 pr-6 tabular-nums font-medium text-text-light dark:text-quartz">1.5</td>
            <td class="py-2.5 muted-help">JPEG only, Deep mode. Regional variant; high specificity for compositing</td>
          </tr>
          <tr>
            <td class="py-2.5 pr-6 text-text-light dark:text-quartz">Colour temperature</td>
            <td class="py-2.5 pr-6 tabular-nums font-medium text-text-light dark:text-quartz">1.5</td>
            <td class="py-2.5 muted-help">Deep mode. Strong composite indicator when consistent with other regional signals</td>
          </tr>
          <tr>
            <td class="py-2.5 pr-6 text-text-light dark:text-quartz">Noise analysis</td>
            <td class="py-2.5 pr-6 tabular-nums font-medium text-text-light dark:text-quartz">1.0</td>
            <td class="py-2.5 muted-help">Deep mode. Standard weight; useful for both AI detection and compositing</td>
          </tr>
          <tr>
            <td class="py-2.5 pr-6 text-text-light dark:text-quartz">Copy-move check</td>
            <td class="py-2.5 pr-6 tabular-nums font-medium text-text-light dark:text-quartz">1.0</td>
            <td class="py-2.5 muted-help">Deep mode. Standard weight; specific to clone stamp manipulation</td>
          </tr>
          <tr>
            <td class="py-2.5 pr-6 text-text-light dark:text-quartz">JPEG ghost</td>
            <td class="py-2.5 pr-6 tabular-nums font-medium text-text-light dark:text-quartz">0.5 &#215; quality factor</td>
            <td class="py-2.5 muted-help">JPEG only, Deep mode. Weight is 0.5 × max(quality / 100, 0.3), so heavily compressed JPEGs count for less; not yet tested against a real-world splice benchmark</td>
          </tr>
          <tr>
            <td class="py-2.5 pr-6 text-text-light dark:text-quartz">Shadow consistency</td>
            <td class="py-2.5 pr-6 tabular-nums muted-help italic">On-demand</td>
            <td class="py-2.5 muted-help">On-demand: investigation tool only, does not contribute to combined signal score</td>
          </tr>
          <tr>
            <td class="py-2.5 pr-6 text-text-light dark:text-quartz">Splice boundary</td>
            <td class="py-2.5 pr-6 tabular-nums muted-help italic">On-demand</td>
            <td class="py-2.5 muted-help">On-demand: investigation tool only, does not contribute to combined signal score</td>
          </tr>
          <tr>
            <td class="py-2.5 pr-6 text-text-light dark:text-quartz">AI classifier and AI image comparison</td>
            <td class="py-2.5 pr-6 muted-help italic">Independent</td>
            <td class="py-2.5 muted-help">Combined via worst-case with the manipulation and regional scores; not pooled into the weighted sum</td>
          </tr>
        </tbody>
      </table>
    </div>

    <!-- Concordance check -->
    <h3 class="font-heading text-lg text-text-light dark:text-quartz mb-3 mt-6 leading-tight">
            Agreement check
    </h3>

    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      When ELA and the AI check both find nothing, but noise analysis or
      copy-move flags something, Jura Trace gives those two findings less
      weight.
    </p>

    <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
      This logic is based on the observation that mixed signals alongside a clean
      ELA result are most commonly caused by codec artefacts and heavy
      recompression rather than genuine manipulation. This reduces false
      positives in these cases while preserving sensitivity when the primary
      detectors also fire. Because ELA runs on JPEG files only, the check applies
      to JPEG files.
    </p>

  </section>

  <!-- ── Footer navigation ──────────────────────────────────────────────── -->
  <nav
    aria-label="Help section navigation"
    class="pt-6 mt-4 border-t border-border-light dark:border-border-dark"
  >
    <div class="flex items-center justify-between gap-4 text-sm">
      <a
        href="/help/verify"
        class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none
               focus-visible:ring-2 focus-visible:ring-lapis rounded"
      >
                &#8592; Checking a file
      </a>
      <a
        href="/help/glossary"
        class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none
               focus-visible:ring-2 focus-visible:ring-lapis rounded"
      >
        Glossary &#8594;
      </a>
    </div>
  </nav>

</article>
