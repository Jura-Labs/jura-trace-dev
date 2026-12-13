<script lang="ts">
  import PageHeader from '$lib/components/ui/PageHeader.svelte';
  // No reactive state required — static transparency page.
</script>

<!--
  Help — Model Cards
  ==================
  TRIED Pillar 2: "factsheets, similar to model cards and datasheets"
  Documents the GBM deepfake classifier and the AI image probe (B2, and v10onnx before it) with
  training data, performance metrics, known failure modes, and version history.

  Sanctuary theme. British spelling. No emojis. WCAG 2.2 AA.
-->

<article aria-labelledby="model-cards-heading">

  <!-- ── Page heading ──────────────────────────────────────────────────── -->
  <PageHeader title="Model cards" id="model-cards-heading" />
  <p class="-mt-4 mb-8 text-sm text-text-light dark:text-quartz leading-relaxed max-w-prose">
      Jura Trace uses two machine learning models to judge whether an image is
      AI-generated: the AI classifier (a gradient boosting model, GBM) and the AI
      image comparison (a probe on image features from three encoders, CLIP,
      PE-Core and Community Forensics, in the manner of UnivFD in the research). This page says what they were trained on, how accurate they are,
      where they fail and when they change. It follows the
      <a href="https://arxiv.org/abs/1810.03993" target="_blank" rel="noopener noreferrer"
         class="text-lapis dark:text-lapis-light underline hover:no-underline">model card</a>
      format.
    </p>
  <div class="earth-line mb-8" aria-hidden="true"></div>

  <!-- ── Table of contents ─────────────────────────────────────────────── -->
  <nav aria-label="Page contents" class="mb-10">
    <p class="text-xs section-label mb-3">Contents</p>
    <ol class="space-y-1 text-sm">
      {#each [
        { href: '#gbm-classifier',     label: 'AI classifier' },
        { href: '#univfd-probe',        label: 'AI image comparison' },
        { href: '#device-coverage',     label: 'Device coverage' },
        { href: '#update-schedule',     label: 'Update schedule' },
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

  <!-- ══════════════════════════════════════════════════════════════════ -->
  <!-- GBM Deepfake Classifier                                          -->
  <!-- ══════════════════════════════════════════════════════════════════ -->
  <section aria-labelledby="gbm-heading" class="mb-14" id="gbm-classifier">
    <h2
      id="gbm-heading"
      class="font-heading text-2xl text-text-light dark:text-quartz mb-6 leading-tight tracking-heading"
    >
            AI classifier
    </h2>

    <!-- Overview -->
    <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-6 mb-6">
      <dl class="grid grid-cols-1 sm:grid-cols-2 gap-x-8 gap-y-4 text-sm">
        <div>
          <dt class="font-medium text-text-light dark:text-quartz">Model type</dt>
          <dd class="muted-help">Gradient Boosting Machine (GBM)</dd>
        </div>
        <div>
          <dt class="font-medium text-text-light dark:text-quartz">Framework</dt>
          <dd class="muted-help">scikit-learn GradientBoostingClassifier</dd>
        </div>
        <div>
          <dt class="font-medium text-text-light dark:text-quartz">File</dt>
          <dd class="text-flint-dark dark:text-flint-light font-mono text-xs">models/deepfake_classifier.joblib</dd>
        </div>
        <div>
          <dt class="font-medium text-text-light dark:text-quartz">File size</dt>
          <dd class="muted-help">474 KB</dd>
        </div>
        <div>
          <dt class="font-medium text-text-light dark:text-quartz">Shipped in</dt>
          <dd class="muted-help">v1.0 (22 June 2026)</dd>
        </div>
        <div>
          <dt class="font-medium text-text-light dark:text-quartz">Model build</dt>
          <dd class="muted-help">v1.0 launch build</dd>
        </div>
      </dl>
      <p class="text-xs muted-help leading-relaxed mt-4 italic">
        Performance metrics and training-corpus figures below describe the v1.0 launch
        build retrained in the run-up to release. Earlier development-time builds
        are not documented here; the figures on this page are the build that ships.
      </p>
    </div>

    <!-- Purpose -->
    <h3 class="font-medium text-base text-text-light dark:text-quartz mb-2">Purpose</h3>
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-6">
      The AI classifier analyses 80 hand-crafted statistical features of an
      image (noise, frequency content, colour, local texture and compression
      traces). It produces a probability
      score indicating how likely an image is to be AI-generated. This score runs
      as one half of the AI check, alongside the AI image comparison;
      the combined output feeds the final trust assessment.
    </p>

    <!-- Training data -->
    <h3 class="font-medium text-base text-text-light dark:text-quartz mb-2">Training data</h3>
    <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-5 mb-6">
      <dl class="space-y-3 text-sm">
        <div>
          <dt class="font-medium text-text-light dark:text-quartz">Total images</dt>
          <dd class="muted-help">10,712 (5,727 camera photos, 4,985 AI-generated)</dd>
        </div>
        <div>
          <dt class="font-medium text-text-light dark:text-quartz">Camera photo sources</dt>
          <dd class="muted-help">Real camera DCIM photos, Wikimedia Commons photographs (curated, non-art).</dd>
        </div>
        <div>
          <dt class="font-medium text-text-light dark:text-quartz">AI-generated sources (approximately 14 generator families)</dt>
          <dd class="muted-help">Diverse imagery across the diffusion and GAN landscape spanning commercial and open-weights model families. Specific generator names are withheld from public documentation. Per-generator recall was not recorded when this model was trained; its training and evaluation metadata is in <code>model-card-gbm.json</code>, attached to each release.</dd>
        </div>
        <div>
          <dt class="font-medium text-text-light dark:text-quartz">Feature vector</dt>
          <dd class="muted-help">80 features (the pipeline extracts 84; this model uses 80), in these groups:
            <ul class="list-disc pl-4 mt-1 space-y-0.5">
              <li>Spectral decay and frequency-band energy</li>
              <li>Noise residual statistics and autocorrelation</li>
              <li>Per-channel colour statistics, correlations and saturation</li>
              <li>Local binary patterns and grey-level co-occurrence texture</li>
              <li>DCT coefficient statistics and Benford divergence</li>
              <li>JPEG blocking strength</li>
              <li>Edge and Laplacian sharpness, and multi-scale gradients</li>
              <li>Cross-channel noise correlation</li>
              <li>VAE grid-energy ratio and chromatic aberration trend</li>
              <li>Least-significant-bit randomness and entropy</li>
              <li>Demosaicing peaks</li>
            </ul>
          </dd>
        </div>
      </dl>
    </div>

    <!-- Performance -->
    <h3 class="font-medium text-base text-text-light dark:text-quartz mb-2">Performance metrics</h3>
    <div class="overflow-x-auto mb-6">
      <table class="w-full text-sm border-collapse">
        <thead>
          <tr class="border-b border-border-light dark:border-border-dark">
            <th class="py-2 pr-4 text-left font-medium text-text-light dark:text-quartz">Metric</th>
            <th class="py-2 pr-4 text-left font-medium text-text-light dark:text-quartz">Value</th>
          </tr>
        </thead>
        <tbody class="muted-help">
          <tr class="border-b border-border-light/50 dark:border-border-dark/50">
            <td class="py-2 pr-4">AUC-ROC (5-fold cross-validation)</td>
            <td class="py-2 pr-4 font-mono">0.9868</td>
          </tr>
          <tr class="border-b border-border-light/50 dark:border-border-dark/50">
            <td class="py-2 pr-4">False positive rate on camera photos (threshold 0.5, measured on the training images)</td>
            <td class="py-2 pr-4 font-mono">4.54%</td>
          </tr>
          <tr class="border-b border-border-light/50 dark:border-border-dark/50">
            <td class="py-2 pr-4">AI detection rate (recall; threshold 0.5, measured on the training images)</td>
            <td class="py-2 pr-4 font-mono">92.52%</td>
          </tr>
          <tr class="border-b border-border-light/50 dark:border-border-dark/50">
            <td class="py-2 pr-4">Thresholds for the AI check's reading (applied to the combined AI score)</td>
            <td class="py-2 pr-4 font-mono">AI score (0 to 1) above 0.66: synthetic; below 0.25: looks like a camera photo</td>
          </tr>
          <tr>
            <td class="py-2 pr-4">Cross-validation folds</td>
            <td class="py-2 pr-4 font-mono">5 (stratified)</td>
          </tr>
        </tbody>
      </table>
    </div>
    <p class="text-xs muted-help leading-relaxed -mt-3 mb-6 italic">
      Only the AUC-ROC is measured out of sample. The false positive rate and
      recall come from a check run over the same images the model was trained
      on, so they are likely optimistic. The AI classifier has no separate held-out test set.
    </p>

    <!-- Known limitations -->
    <h3 class="font-medium text-base text-text-light dark:text-quartz mb-2">Known limitations</h3>
    <ul class="list-disc pl-5 space-y-2 text-sm text-text-light dark:text-quartz leading-relaxed mb-6">
      <li><strong>Minimum image size:</strong> Images below 128&times;128 pixels produce unreliable results. A guard prevents analysis of very small images.</li>
      <li><strong>Wildlife and macro photography:</strong> The <code>wikimedia_photos</code> category shows a 24.80% FP rate (n=254), driven largely by wildlife and insect macro photography. Additional iNaturalist photographs are being added to the training corpus to address this.</li>
      <li><strong>High-end camera photos:</strong> Images from DJI drones and Sony DSC cameras show a 10.32% FP rate. MakerNote EXIF data provides a partial mitigation at inference time.</li>
      <li><strong>Generator coverage:</strong> May underperform on content from generators released after April 2026 that were not represented in the training set. See <a href="#update-schedule" class="text-lapis dark:text-lapis-light underline hover:no-underline">Update schedule</a>.</li>
      <li><strong>Compression sensitivity:</strong> Heavy JPEG compression or multiple re-compression cycles degrade the feature vector quality, reducing reliability.</li>
      <li><strong>Global Majority device coverage:</strong> Device-specific false-positive rates for individual Global Majority handset families (Tecno, Infinix, Samsung A-series, Xiaomi, Redmi, Realme C) have not been individually characterised at this release. See the <a href="#device-coverage" class="text-lapis dark:text-lapis-light underline hover:no-underline">Device coverage</a> section for details.</li>
    </ul>

    <!-- Release history -->
    <h3 class="font-medium text-base text-text-light dark:text-quartz mb-2">Release history</h3>
    <div class="overflow-x-auto">
      <table class="w-full text-sm border-collapse">
        <thead>
          <tr class="border-b border-border-light dark:border-border-dark">
            <th class="py-2 pr-4 text-left font-medium text-text-light dark:text-quartz">Release</th>
            <th class="py-2 pr-4 text-left font-medium text-text-light dark:text-quartz">Date</th>
            <th class="py-2 pr-4 text-left font-medium text-text-light dark:text-quartz">Notes</th>
          </tr>
        </thead>
        <tbody class="muted-help">
          <tr>
            <td class="py-2 pr-4 font-mono">v1.0 launch build</td>
            <td class="py-2 pr-4">22 June 2026</td>
            <td class="py-2 pr-4">First public release. Corpus of over 10,000 images across 14 AI-generator families with the metrics shown above.</td>
          </tr>
          <tr>
            <td class="py-2 pr-4 font-mono">v1.3.0</td>
            <td class="py-2 pr-4">v1.3.0</td>
            <td class="py-2 pr-4">Same file, not retrained. Now blended with the B2 probe in place of v10onnx. From v1.3.0, when the AI image probe is very sure (0.90 or more) about a small file (2.5 megapixels or less) with no camera metadata and no colour profile, the AI score is at least 0.67, so the older checks can no longer hold it under the line.</td>
          </tr>
        </tbody>
      </table>
      <p class="text-xs muted-help leading-relaxed mt-3 italic">
        Development-time iterations between March and June 2026 are not documented here.
        How retraining is decided is described in the Update schedule section below.
      </p>
    </div>
  </section>


  <!-- ══════════════════════════════════════════════════════════════════ -->
  <!-- UnivFD Linear Probe                                               -->
  <!-- ══════════════════════════════════════════════════════════════════ -->
  <section aria-labelledby="univfd-heading" class="mb-14" id="univfd-probe">
    <h2
      id="univfd-heading"
      class="font-heading text-2xl text-text-light dark:text-quartz mb-6 leading-tight tracking-heading"
    >
            AI image comparison
    </h2>

    <!-- Current probe: B2 (v1.3.0). Facts from sidecar/app/services/clip_detector.py
         and docs/model-cards/b2-probe.md. Figures from the one v1.3.0 sealed scoring;
         keep them identical to b2-probe.md section 6. -->
    <h3 class="font-medium text-lg text-text-light dark:text-quartz mb-3">Current: B2 probe (from v1.3.0)</h3>
    <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-6 mb-6">
      <dl class="grid grid-cols-1 sm:grid-cols-2 gap-x-8 gap-y-4 text-sm">
        <div>
          <dt class="font-medium text-text-light dark:text-quartz">Model type</dt>
          <dd class="muted-help">StandardScaler and Logistic Regression (C=0.0005)</dd>
        </div>
        <div>
          <dt class="font-medium text-text-light dark:text-quartz">Image encoders</dt>
          <dd class="muted-help">CLIP ViT-B/32 (open_clip, laion2b_s34b_b79k); PE-Core-B16-224 (Meta); Community Forensics ViT-S/16-384 (Park and Owens)</dd>
        </div>
        <div>
          <dt class="font-medium text-text-light dark:text-quartz">Features</dt>
          <dd class="muted-help">1,664 (512 + 768 + 384), joined</dd>
        </div>
        <div>
          <dt class="font-medium text-text-light dark:text-quartz">Encoder format</dt>
          <dd class="muted-help">fp16 ONNX, run on your own computer</dd>
        </div>
        <div>
          <dt class="font-medium text-text-light dark:text-quartz">File</dt>
          <dd class="text-flint-dark dark:text-flint-light font-mono text-xs">models/univfd_probe_b2.joblib</dd>
        </div>
        <div>
          <dt class="font-medium text-text-light dark:text-quartz">Version in results</dt>
          <dd class="text-flint-dark dark:text-flint-light font-mono text-xs">b2-probe-clip-pecore-commfor-2026-12</dd>
        </div>
        <div>
          <dt class="font-medium text-text-light dark:text-quartz">Training data</dt>
          <dd class="muted-help">The v10 training set, JPEG quality 75 copies of its real images, and images from 2026 generators. No new real photographs. The detailed list of sources will be added to the model card.</dd>
        </div>
        <div>
          <dt class="font-medium text-text-light dark:text-quartz">Performance</dt>
          <dd class="muted-help">Tested once, under rules fixed before scoring, on the build that ships. No test image was used to train or tune Jura Trace. On MNW, a public benchmark of AI images from Microsoft, Northwestern University and WITNESS, no AI image was put at High Trust. About two-thirds of AI images from tools it had never seen were put at Low Trust (about 66 to 68%, a range because some folders cannot be sorted cleanly into seen and unseen), and the rest were left Uncertain, a prompt to look closer. About 1 in 8 got an AI check reading of "Looks like a camera photo" and was kept below High Trust by a rule, not by the detector. MNW is not a blind test of two fixes it prompted. On RAISE, a research collection of camera photographs, 0.3% of real photographs were put at Low Trust. These are camera originals with full camera details, an easier test than photos that have been edited or shared. On Synthbuster, a standard lab benchmark of clean AI images from 8 well-known generators (Firefly left out because of provider terms), about 93% were put at Low Trust and none at High Trust. It includes generator families Trace was trained on (DALL-E 3, Midjourney, Stable Diffusion); of the two it was never trained on, GLIDE scored about 97% and DALL-E 2 about 57%. Synthbuster: Bammey, IEEE Open Journal of Signal Processing, 2023. RAISE: Dang-Nguyen et al., ACM MMSys 2015, http://mmlab.science.unitn.it/RAISE/ (non-commercial, must be cited, not redistributed). On our own sealed test of about 2,900 real photographs in 10 groups, 1.1% were put at Low Trust (4.1% in v1.2.0), and no group is worse than v1.2.0. Stock photographs 9% (30% in v1.2.0); copies sent through Signal, Telegram and WhatsApp under 1%; phone, low-end Android, news event and chat-app original photographs none. These groups are kinds of photo, not groups of people. Each result comes from one test set and is never combined with another. The test sets are small, so the figures are indicative. They cannot be set beside accuracy figures published for other tools, which use different images and different measures. Whole app, deep mode, one scoring. Per-tool rates, counts, limits and the MNW citation (IEEE Intelligent Systems 2026, doi 10.1109/MIS.2026.3668398) are in <code>docs/model-cards/b2-probe.md</code>.</dd>
        </div>
        <div class="sm:col-span-2">
          <dt class="font-medium text-text-light dark:text-quartz">Next release</dt>
          <dd class="muted-help">Jura Trace v1.3.1 will train the AI image comparison on a larger training set, which will help its performance.</dd>
        </div>
      </dl>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed mt-4">
        Each image is encoded three times and the features joined into one vector,
        which the probe turns into a score from 0 to 1. The score is blended with
        GBM v4 and the heuristic signals. The line for a synthetic reading is
        0.66 (the previous probe&#8217;s was lower).
        From v1.3.0, when the AI image probe is very sure (0.90 or more) about
        a small file (2.5 megapixels or less) with no camera metadata and no
        colour profile, the AI score is at least 0.67, so the older checks can
        no longer hold it under the line. If the
        probe file is present but either extra
        encoder is missing or fails its check, the probe reports itself unavailable
        rather than falling back to the previous probe. A second small model,
        <code>content_gate.joblib</code>, reads the CLIP features and can mark an
        image without camera metadata as a scan or a screenshot, so the AI checks
        are set aside for it. Full detail: <code>docs/model-cards/b2-probe.md</code>.
      </p>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed mt-3">
        Not yet measured for v1.3.0: screenshots and scans on new test images,
        AI images that have been through phone and chat-app processing, and
        false alarms on camera photos of people with darker skin.
        No model was retrained for the fixes made after 3 December 2026.
      </p>
    </div>

    <h3 class="font-medium text-lg text-text-light dark:text-quartz mb-3">Previous: UnivFD v10onnx probe (v1.0.0 to v1.2.0)</h3>
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      Kept for the record. The figures below describe v10onnx, not the probe in
      v1.3.0. Full detail: <code>docs/model-cards/v10onnx.md</code>.
    </p>

    <!-- Overview -->
    <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-6 mb-6">
      <dl class="grid grid-cols-1 sm:grid-cols-2 gap-x-8 gap-y-4 text-sm">
        <div>
          <dt class="font-medium text-text-light dark:text-quartz">Model type</dt>
          <dd class="muted-help">Logistic Regression on CLIP embeddings</dd>
        </div>
        <div>
          <dt class="font-medium text-text-light dark:text-quartz">Base model</dt>
          <dd class="muted-help">CLIP ViT-B/32 (open_clip, laion2b_s34b_b79k)</dd>
        </div>
        <div>
          <dt class="font-medium text-text-light dark:text-quartz">Approach</dt>
          <dd class="muted-help">UnivFD (Ojha et al. 2023): linear probe on frozen CLIP features</dd>
        </div>
        <div>
          <dt class="font-medium text-text-light dark:text-quartz">Embedding dimension</dt>
          <dd class="text-flint-dark dark:text-flint-light font-mono">512</dd>
        </div>
        <div>
          <dt class="font-medium text-text-light dark:text-quartz">File</dt>
          <dd class="text-flint-dark dark:text-flint-light font-mono text-xs">models/univfd_probe.joblib</dd>
        </div>
        <div>
          <dt class="font-medium text-text-light dark:text-quartz">File size</dt>
          <dd class="muted-help">4.8 KB</dd>
        </div>
        <div>
          <dt class="font-medium text-text-light dark:text-quartz">Shipped in</dt>
          <dd class="muted-help">v1.0.0 (22 June 2026) to v1.2.0</dd>
        </div>
        <div>
          <dt class="font-medium text-text-light dark:text-quartz">Model build</dt>
          <dd class="muted-help">v1.0 launch build (multi-format: JPEG / PNG / TIFF / WebP / HEIC)</dd>
        </div>
      </dl>
      <p class="text-xs muted-help leading-relaxed mt-4 italic">
        Performance metrics and training-corpus figures below describe the v1.0 launch
        build retrained in the run-up to release. Earlier development-time builds
        are not documented here; these figures are for that build, not the v1.3.0 probe.
      </p>
    </div>

    <!-- Purpose -->
    <h3 class="font-medium text-base text-text-light dark:text-quartz mb-2">Purpose</h3>
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-6">
      The AI image comparison is a small classifier (4.8 KB) that reads the image
      through CLIP, a large model trained on image and text pairs. The method comes
      from Ojha et al. (2023). How well this build works on generators it was not
      trained on has not been measured.
    </p>

    <!-- Training data -->
    <h3 class="font-medium text-base text-text-light dark:text-quartz mb-2">Training data</h3>
    <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-5 mb-6">
      <dl class="space-y-3 text-sm">
        <div>
          <dt class="font-medium text-text-light dark:text-quartz">Total samples</dt>
          <dd class="muted-help">over 50,000 (training corpus includes platform-forwarded re-saves at Q=75/85/2× plus multi-format augmentation across PNG, TIFF, WebP and HEIC)</dd>
        </div>
        <div>
          <dt class="font-medium text-text-light dark:text-quartz">Camera photo sources</dt>
          <dd class="muted-help">Real camera DCIM photos, Wikimedia Commons photographs (curated, non-art).</dd>
        </div>
        <div>
          <dt class="font-medium text-text-light dark:text-quartz">AI-generated sources (approximately 14 generator families)</dt>
          <dd class="muted-help">Diverse imagery across the diffusion and GAN landscape spanning commercial and open-weights model families. Specific generator names are withheld from public documentation; recall by generator family is reported in <code>model-card-univfd.json</code>, attached to each release.</dd>
        </div>
        <div>
          <dt class="font-medium text-text-light dark:text-quartz">Regularisation</dt>
          <dd class="muted-help">C=0.5 (L2), class_weight=balanced, solver=lbfgs, max_iter=1000</dd>
        </div>
      </dl>
    </div>

    <!-- Performance -->
    <h3 class="font-medium text-base text-text-light dark:text-quartz mb-2">Performance metrics</h3>
    <div class="overflow-x-auto mb-6">
      <table class="w-full text-sm border-collapse">
        <thead>
          <tr class="border-b border-border-light dark:border-border-dark">
            <th class="py-2 pr-4 text-left font-medium text-text-light dark:text-quartz">Metric</th>
            <th class="py-2 pr-4 text-left font-medium text-text-light dark:text-quartz">Value</th>
          </tr>
        </thead>
        <tbody class="muted-help">
          <tr class="border-b border-border-light/50 dark:border-border-dark/50">
            <td class="py-2 pr-4">AUC-ROC (held-out test set)</td>
            <td class="py-2 pr-4 font-mono">0.9929</td>
          </tr>
          <tr class="border-b border-border-light/50 dark:border-border-dark/50">
            <td class="py-2 pr-4">False positive rate on camera photos</td>
            <td class="py-2 pr-4 font-mono">3.87%</td>
          </tr>
          <tr class="border-b border-border-light/50 dark:border-border-dark/50">
            <td class="py-2 pr-4">AI detection rate (recall)</td>
            <td class="py-2 pr-4 font-mono">95.77%</td>
          </tr>
          <tr>
            <td class="py-2 pr-4">Held-out test set</td>
            <td class="py-2 pr-4 font-mono">5,633 images (10%, stratified)</td>
          </tr>
        </tbody>
      </table>
    </div>
    <p class="text-xs muted-help leading-relaxed -mt-3 mb-6 italic">
      The test set was split by file, not by source image, so most test images
      are re-encoded copies of images used in training, and it comes from the
      same generators as the training data. The figures are therefore likely to
      be optimistic, and generators released in 2026 have not been measured.
    </p>

    <!-- Known limitations -->
    <h3 class="font-medium text-base text-text-light dark:text-quartz mb-2">Known limitations</h3>
    <ul class="list-disc pl-5 space-y-2 text-sm text-text-light dark:text-quartz leading-relaxed mb-6">
      <li><strong>CLIP dependency:</strong> Requires the open_clip ViT-B/32 model (~350 MB). When CLIP is not installed, the probe is unavailable and gracefully skipped.</li>
      <li><strong>Non-photographic content:</strong> Paintings, digital illustrations, and stylised artwork can produce false positives. Wikimedia art/illustrations were removed from the training corpus after analysis showed a high false positive rate on that source.</li>
      <li><strong>Wildlife and macro photography:</strong> The <code>wikimedia_photos</code> subset (wildlife, insect macro) is the top FP source. iNaturalist photographs are being added to the camera photo corpus to address this.</li>
      <li><strong>High-end camera photos:</strong> Images from DJI drones and Sony DSC cameras with very clean noise profiles are occasionally flagged. MakerNote EXIF data provides a partial mitigation at inference time.</li>
      <li><strong>Generator coverage:</strong> Trained on 14 generator families up to April 2026. New generators may produce outputs that fall outside the learned decision boundary. See <a href="#update-schedule" class="text-lapis dark:text-lapis-light underline hover:no-underline">Update schedule</a>.</li>
      <li><strong>Professional stock photos:</strong> Polished, edited stock photographs with no camera details are the real photos most often read as AI-like. In v1.3.0 the line for the AI check was raised from 0.58 to 0.66 to reduce this, but some stock photos still show as Low Trust. A Low Trust result on a professional photo is a reason to look closer, not proof that AI made it.</li>
      <li><strong>Small images:</strong> On small copies (around 640 pixels on the long side), the AI check finds fewer AI images than on full-size files, because some measures have little to work with. On development copies made at that size, it found about 60% of AI images, against about 75% at full size. This was measured on copies made for testing, not on images shared by real apps. A small image that is not flagged has been checked less thoroughly.</li>
      <li><strong>Copied camera details:</strong> High Trust depends partly on camera details, and those can be copied from a real photo into an AI image. An AI image carrying copied camera details can reach High Trust.</li>
      <li><strong>Demographic bias:</strong> A CLIP-proxy demographic audit was run in April 2026 on an earlier probe, v9, and has not been re-run on v10onnx or on the v1.3.0 AI image comparison, so these figures do not describe either. On v9: dark-skin proxy group FP rate 7.8% vs 4.1% overall (1.9&times; ratio, below the 2&times; failure threshold but notable). Light-skin FP 5.0%. No-people FP 3.1%. Full results in the fairness documentation. Audit uses CLIP text-image similarity as a computational proxy, not human-annotated ground truth.</li>
      <li><strong>Global Majority device coverage:</strong> Device-specific false-positive rates for individual Global Majority handset families have not been individually characterised at this release. See the <a href="#device-coverage" class="text-lapis dark:text-lapis-light underline hover:no-underline">Device coverage</a> section for details.</li>
    </ul>

    <!-- Release history -->
    <h3 class="font-medium text-base text-text-light dark:text-quartz mb-2">Release history</h3>
    <div class="overflow-x-auto">
      <table class="w-full text-sm border-collapse">
        <thead>
          <tr class="border-b border-border-light dark:border-border-dark">
            <th class="py-2 pr-4 text-left font-medium text-text-light dark:text-quartz">Release</th>
            <th class="py-2 pr-4 text-left font-medium text-text-light dark:text-quartz">Date</th>
            <th class="py-2 pr-4 text-left font-medium text-text-light dark:text-quartz">Notes</th>
          </tr>
        </thead>
        <tbody class="muted-help">
          <tr>
            <td class="py-2 pr-4 font-mono">v1.0 launch build</td>
            <td class="py-2 pr-4">22 June 2026</td>
            <td class="py-2 pr-4">First public release. Multi-format training across JPEG / PNG / TIFF / WebP / HEIC with the metrics shown above.</td>
          </tr>
          <tr>
            <td class="py-2 pr-4 font-mono">B2 probe</td>
            <td class="py-2 pr-4">v1.3.0</td>
            <td class="py-2 pr-4">Replaces v10onnx. Adds PE-Core and Community Forensics features to CLIP. Figures in the Performance field above.</td>
          </tr>
        </tbody>
      </table>
      <p class="text-xs muted-help leading-relaxed mt-3 italic">
        Development-time iterations between March and June 2026 are not documented here.
        How retraining is decided is described in the Update schedule section below.
      </p>
    </div>
  </section>


  <!-- ══════════════════════════════════════════════════════════════════ -->
  <!-- Device Coverage                                                   -->
  <!-- ══════════════════════════════════════════════════════════════════ -->
  <section aria-labelledby="device-coverage-heading" class="mb-14" id="device-coverage">
    <h2
      id="device-coverage-heading"
      class="font-heading text-2xl text-text-light dark:text-quartz mb-4 leading-tight tracking-heading"
    >
            Device coverage
    </h2>

    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-6">
      Jura Trace analyses photographs from camera phones and digital cameras.
      The false-positive rate (the rate at which a camera photo is
      incorrectly flagged as AI-generated) varies across device categories. This section
      states what is known, what is validated, and where the current coverage
      falls short. If you are using Jura Trace in field work or human-rights
      documentation with devices common in the Global Majority, read this section
      before drawing conclusions from combined signal scores.
    </p>

    <!-- What EXIF / MakerNote does for device coverage -->
    <h3 class="font-medium text-base text-text-light dark:text-quartz mb-2">How device recognition works</h3>
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      Jura Trace includes two independent mechanisms that help camera photos
      receive a fair assessment:
    </p>
    <ul class="list-disc pl-5 space-y-2 text-sm text-text-light dark:text-quartz leading-relaxed mb-6">
      <li>
        <strong>Camera maker's note.</strong> When a photograph carries a MakerNote
        (a block of data the camera's own software writes into the metadata), the
        score gets a positive adjustment. AI generators do not synthesise MakerNotes.
        This adjustment partially offsets the tendency of the classifiers to
        produce higher AI-probability scores for high-quality computational photography output.
      </li>
      <li>
        <strong>Recognised-vendor list.</strong> A list of 36 camera manufacturers is
        used as a softer signal when MakerNote data has been stripped (which happens
        routinely when images are shared via messaging platforms). Of those 36 vendors,
        11 are brands whose primary market is in Africa, South and South-East Asia, and
        Latin America: Samsung, Huawei, Xiaomi, Oppo, Vivo, OnePlus, Realme, Tecno,
        Infinix, Itel, and Honor. Many budget phones from these makers never write a
        MakerNote. When the camera Make field matches one of these vendors, the Model
        field is filled, the exposure details a camera records with every photo are
        present (exposure time, aperture, ISO, focal length and capture time) and no
        other anomaly indicators are present, the result is not held to Uncertain for
        lack of a positive sign. Since v1.3.0 the Make and Model fields alone are not
        enough, because they are easy to type into any file. Metadata copied in full
        from a real photograph can still pass this check, as it can pass the MakerNote
        check.
      </li>
    </ul>

    <!-- Validated FP rates -->
    <h3 class="font-medium text-base text-text-light dark:text-quartz mb-2">False-positive rates by device category</h3>
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-3">
      The following figures are the AI classifier alone, at a threshold of 0.5, from a
      check run over its own training images in April 2026, so they are likely
      optimistic. They do not include the AI image comparison, the metadata checks or
      the maker's note adjustment.
    </p>
    <div class="overflow-x-auto mb-6">
      <table class="w-full text-sm border-collapse">
        <thead>
          <tr class="border-b border-border-light dark:border-border-dark">
            <th class="py-2 pr-4 text-left font-medium text-text-light dark:text-quartz">Device category</th>
            <th class="py-2 pr-4 text-left font-medium text-text-light dark:text-quartz">Example devices</th>
            <th class="py-2 pr-4 text-left font-medium text-text-light dark:text-quartz">False alarm rate (AI classifier)</th>
            <th class="py-2 pr-4 text-left font-medium text-text-light dark:text-quartz">Validation status</th>
          </tr>
        </thead>
        <tbody class="muted-help">
          <tr class="border-b border-border-light/50 dark:border-border-dark/50">
            <td class="py-2 pr-4">Consumer smartphone</td>
            <td class="py-2 pr-4">Google Pixel, Apple iPhone</td>
            <td class="py-2 pr-4 font-mono">8.81%</td>
            <td class="py-2 pr-4">Measured on training images (26 of 295)</td>
          </tr>
          <tr class="border-b border-border-light/50 dark:border-border-dark/50">
            <td class="py-2 pr-4">High-end camera / drone</td>
            <td class="py-2 pr-4">DJI Mavic/Mini, Sony DSC</td>
            <td class="py-2 pr-4 font-mono">10.32%</td>
            <td class="py-2 pr-4">Measured on training images (13 of 126)</td>
          </tr>
          <tr>
            <td class="py-2 pr-4">Global Majority handset</td>
            <td class="py-2 pr-4">Tecno, Infinix, Samsung A-series, Xiaomi Redmi, Realme C</td>
            <td class="py-2 pr-4 font-mono">Not yet individually characterised</td>
            <td class="py-2 pr-4 font-medium text-text-light dark:text-quartz">Gap (see note below)</td>
          </tr>
        </tbody>
      </table>
    </div>

    <!-- The coverage gap — stated plainly -->
    <div
      class="rounded-lg border border-border-light dark:border-border-dark bg-white dark:bg-graphite p-4 mb-6"
      role="note"
      aria-label="Coverage gap notice"
    >
      <p class="text-sm font-medium text-text-light dark:text-quartz mb-1">Coverage gap at v1.0</p>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
        The training corpus collected for v1.0 contains approximately 1,000 fewer photographs
        from Global Majority handsets than the target set for this device category (the shortfall
        is in the Tecno, Infinix, Samsung A-series, Xiaomi, and Realme families specifically).
        The classifiers recognise the camera vendors listed above, and the maker's
        note adjustment applies when a MakerNote is present. However, a per-device-family
        false-positive rate at the resolution of "Tecno Camon" or "Xiaomi Redmi Note" has
        not been measured and cannot be stated at this release.
      </p>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed mt-2">
        For v1.3.0, the whole app was scored once on a few hundred photographs
        from low-end Android phones (Tecno, Infinix, itel, Samsung Galaxy A and
        Redmi) that it had never seen. None was put at Low Trust, the same as
        v1.2.0. This is one figure for the group, not a rate per phone model,
        and the group is small, so it is indicative. [CONFIRM: C6 brands
        actually in the slice. The result note does not list them.]
      </p>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed mt-2">
        In practice, this means: if you check a photograph taken on one of these devices and
        the result is "Uncertain" or lower, you should not rely on that result alone as
        evidence of AI generation. Use the detector rows under the result to understand which signals drove the assessment, and
        apply the same scrutiny you would apply to any automated tool whose accuracy on
        your specific device class has not been published.
      </p>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed mt-2">
        Addressing this gap is an open priority. A future retraining cycle will include
        an expanded corpus of Global Majority handset photographs collected under
        explicit consent, and per-device-family FP rates will be published in this
        section when that work is complete.
      </p>
    </div>

    <!-- What does validate -->
    <h3 class="font-medium text-base text-text-light dark:text-quartz mb-2">What the models do validate</h3>
    <ul class="list-disc pl-5 space-y-2 text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      <li>
        <strong>Generator families.</strong> Both classifiers are trained
        on approximately 14 AI-generator families spanning commercial closed-source
        and open-weights diffusion and GAN models; the v1.3.0 AI image comparison
        adds images from 2026 generators. On MNW, a public benchmark of AI
        images that sets a higher, real-world bar, the whole app
        put about two-thirds of AI images from tools it had never seen at Low
        Trust (about 66 to 68%), and about 59% of those from families in its
        training. None reached High Trust. These shares are indicative, and
        MNW is not a blind test of two fixes it prompted. A test on whole
        generator families held out of training is planned for a later
        release.
      </li>
      <li>
        <strong>Platform-forwarded images.</strong> The v10 training set, which the AI image comparison also uses, includes
        re-compressed variants simulating WhatsApp (Q=85), Twitter (Q=75), and
        cross-platform forwarding chains (Q=85 then Q=75). This is especially relevant
        for field contexts where photographs are shared via messaging apps before anyone checks them.
      </li>
      <li>
        <strong>Multi-format robustness.</strong> The v10 training set, which the AI
        image comparison also uses, includes JPEG, PNG, TIFF, WebP and HEIC variants, so
        that AI-detection confidence stays similar across file formats. This matters
        because some social-platform workflows convert photographs between formats
        before anyone checks them.
      </li>
    </ul>

    <p class="text-xs muted-help leading-relaxed italic">
      False alarm rates above are the AI classifier's by-source check at threshold 0.5,
      run over its training images, not the combined result.
    </p>
  </section>

  <div class="earth-line mb-14" aria-hidden="true"></div>

  <!-- ══════════════════════════════════════════════════════════════════ -->
  <!-- Update Schedule                                                   -->
  <!-- ══════════════════════════════════════════════════════════════════ -->
  <section aria-labelledby="update-heading" class="mb-14" id="update-schedule">
    <h2
      id="update-heading"
      class="font-heading text-2xl text-text-light dark:text-quartz mb-6 leading-tight tracking-heading"
    >
            Update schedule
    </h2>

    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      AI image generators evolve rapidly. Models trained today may not detect
      outputs from generators released six months from now. Jura Trace's
      approach to keeping the classifiers current:
    </p>

    <ul class="list-disc pl-5 space-y-2 text-sm text-text-light dark:text-quartz leading-relaxed mb-6">
      <li><strong>Targeted retraining:</strong> Both classifiers are retrained when meaningful new training data has accumulated: typically a combination of newly released AI generators, expanded Global Majority device coverage, and corrected false-positive cases reported by users. We do not retrain on a fixed quarterly clock; the decision is driven by data availability and signal drift.</li>
      <li><strong>New generator coverage:</strong> When major new generators are released or existing generators receive significant updates, training samples from those generators are incorporated in the next retraining cycle.</li>
      <li><strong>Model distribution:</strong> Updated model weights are distributed via the application's auto-update mechanism. Users are notified when newer models are available.</li>
      <li><strong>Next release:</strong> Jura Trace v1.3.1 will give the AI image comparison access to a larger training set, which will help its performance.</li>
      <li><strong>Transparency:</strong> This page is updated with each retraining cycle to reflect the current training data composition, performance metrics, and known limitations.</li>
    </ul>
  </section>

</article>
