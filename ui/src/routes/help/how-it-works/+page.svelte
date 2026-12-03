<script lang="ts">
  // No reactive state required — this is a static help page.
  // Section IDs are used for deep linking from the Verify page.
</script>

<!--
  Help — How It Works (Beginner's Guide)
  =======================================
  Plain-English overview for non-technical users: museum curators, journalists,
  fact-checkers. Covers what Jura Trace checks, why two AI checks appear,
  what "Experimental" means, how the trust score is built, and when to dig deeper.

  Audience: non-technical pilot users.
  Style: Sanctuary theme, Georgia serif headings, Tailwind utility classes.
  British spelling throughout. No emojis.
-->

<article aria-labelledby="how-it-works-heading">

  <!-- ── Page heading ──────────────────────────────────────────────────── -->
  <header class="mb-10">
    <p class="text-xs section-label uppercase tracking-widest mb-2">
      Start here
    </p>
    <h1
      id="how-it-works-heading"
      class="font-heading text-3xl text-text-light dark:text-quartz mb-4 leading-tight tracking-heading"
    >
            How it works
    </h1>
    <p class="text-base text-text-light dark:text-quartz leading-relaxed max-w-2xl">
      Jura Trace checks a file in four ways: its Content Credentials, its
      camera metadata, its pixels, and signs of AI generation. This page
      explains each check and how to read the result. You do not need a
      technical background.
    </p>
    <div class="earth-line mt-6" aria-hidden="true"></div>
  </header>

  <!-- ── Table of contents ─────────────────────────────────────────────── -->
  <nav aria-label="Page contents" class="mb-10">
    <p class="text-xs section-label uppercase tracking-nav mb-3">
      On this page
    </p>
    <ol class="space-y-1 text-sm">
      {#each [
        { href: '#what-jura-trace-checks', label: '1. What Jura Trace checks' },
        { href: '#two-ai-checks',          label: '2. Why you see two AI checks' },
        { href: '#experimental',           label: '3. What "Experimental" means' },
        { href: '#trust-score',            label: '4. How the trust score is built' },
        { href: '#when-to-dig-deeper',     label: '5. When to dig deeper' },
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


  <!-- ══════════════════════════════════════════════════════════════════
       1. What Jura Trace Checks
       ══════════════════════════════════════════════════════════════════ -->
  <section id="what-jura-trace-checks" aria-labelledby="what-checks-heading" class="mb-12">

    <h2
      id="what-checks-heading"
      class="font-heading text-2xl text-text-light dark:text-quartz mb-4 leading-tight tracking-heading"
    >
            1. What Jura Trace checks
    </h2>

    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-6">
      When you drop a file into Jura Trace, it runs four kinds of check at the
      same time. Each one looks at a different part of the file, from its
      signed credentials to its pixels, so no single test decides the result.
    </p>

    <ul class="space-y-5 mb-6 list-none pl-0">

      <li class="flex gap-4">
        <span class="flex-none w-5 mt-0.5 text-lapis dark:text-lapis-light font-semibold text-sm" aria-hidden="true">→</span>
        <div>
          <h3 class="text-sm font-medium text-text-light dark:text-quartz mb-1">
                        Content Credentials
          </h3>
          <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
            Some files carry Content Credentials (the C2PA standard), a signed record of
            who created the file, when, and with what tool. Jura Trace reads that
            record and checks the signature. If the file has been changed since
            signing, the signature breaks. If there is no record, that is normal.
            Most files have none, real or AI-made, so a missing record tells you
            nothing either way.
          </p>
        </div>
      </li>

      <li class="flex gap-4">
        <span class="flex-none w-5 mt-0.5 text-lapis dark:text-lapis-light font-semibold text-sm" aria-hidden="true">→</span>
        <div>
          <h3 class="text-sm font-medium text-text-light dark:text-quartz mb-1">
            Forensic signals
          </h3>
          <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
            Real photographs usually have even camera noise and even JPEG
            compression. Editing tools
            leave traces: inconsistent JPEG compression in a spliced region,
            copy-moved patches with repeated texture, or shadows that do not
            match the light source. Jura Trace runs several detectors that look
            for these small inconsistencies in the image data itself.
          </p>
        </div>
      </li>

      <li class="flex gap-4">
        <span class="flex-none w-5 mt-0.5 text-lapis dark:text-lapis-light font-semibold text-sm" aria-hidden="true">→</span>
        <div>
          <h3 class="text-sm font-medium text-text-light dark:text-quartz mb-1">
            AI-generation detection
          </h3>
          <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
            AI image generators produce images in subtly different ways from
            cameras: characteristic frequency patterns in fine detail, distinctive
            colour statistics, and semantic compositions that differ from real
            photographs. Jura Trace runs two independent models that look for
            these patterns. The next section explains why two are used.
          </p>
        </div>
      </li>

      <li class="flex gap-4">
        <span class="flex-none w-5 mt-0.5 text-lapis dark:text-lapis-light font-semibold text-sm" aria-hidden="true">→</span>
        <div>
          <h3 class="text-sm font-medium text-text-light dark:text-quartz mb-1">
                        Camera metadata
          </h3>
          <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
            Digital files carry embedded metadata (EXIF) that records the camera
            model, lens, GPS co-ordinates, and capture time. Jura Trace checks
            this metadata for internal contradictions. For example, a file
            claiming to be from an iPhone that lacks the colour profile all
            iPhones write, or GPS co-ordinates rounded to suspicious integer
            degrees that suggest they were typed rather than captured. These
            checks are about consistency, not absolute proof.
          </p>
        </div>
      </li>

    </ul>

    <div class="bg-lapis/5 dark:bg-lapis/10 border border-lapis/20 dark:border-lapis/25 rounded-lg px-5 py-4">
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
        The checks run on your computer. Your files are sent nowhere unless you
        ask, for example for a reverse image search. Jura Trace also goes online
        to check for updates, for the weather lookup and for Watched Locations;
        you can turn this off in Settings.
      </p>
    </div>

  </section>

  <div class="earth-line mb-10" aria-hidden="true"></div>


  <!-- ══════════════════════════════════════════════════════════════════
       2. Why You See Two AI Checks
       ══════════════════════════════════════════════════════════════════ -->
  <section id="two-ai-checks" aria-labelledby="two-ai-heading" class="mb-12">

    <h2
      id="two-ai-heading"
      class="font-heading text-2xl text-text-light dark:text-quartz mb-4 leading-tight tracking-heading"
    >
            2. Why you see two AI checks
    </h2>

    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      In the results panel, you will see two separate entries under the
      AI-generation heading: <strong class="text-text-light dark:text-quartz">AI classifier</strong> and
      <strong class="text-text-light dark:text-quartz">AI image comparison</strong>. The two
      models look at the image in different ways, so one can catch what the
      other misses.
    </p>

    

    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-8">
      When both models find no sign of AI generation, the combined signal is
      stronger than either reading alone. When one flags concern and the other
      does not, the image is hard to call. That is real uncertainty, not a
      mistake in the software. The trust score accounts for that disagreement
      by treating the combined evidence more cautiously.
    </p>

    <!-- Side-by-side comparison table -->
    <h3 class="font-heading text-lg text-text-light dark:text-quartz mb-4 leading-tight tracking-heading">
            What each model looks for
    </h3>

    <div class="overflow-x-auto mb-6">
      <table
        class="w-full text-sm border-collapse"
        aria-label="Comparison of the AI classifier and the AI image comparison"
      >
        <thead>
          <tr class="border-b border-border-light dark:border-border-dark">
            <th class="text-left py-3 pr-6 font-medium text-text-light dark:text-quartz w-1/2">
                            AI classifier
            </th>
            <th class="text-left py-3 font-medium text-text-light dark:text-quartz w-1/2">
                            AI image comparison
            </th>
          </tr>
        </thead>
        <tbody class="divide-y divide-border-light dark:divide-border-dark">
          <tr>
            <td class="py-3 pr-6 align-top">
              <p class="text-xs section-label uppercase tracking-widest mb-1">What it looks for</p>
              <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
                Low-level image artefacts. JPEG compression patterns, noise
                distribution and colour channel statistics: 80 measurements in
                all, taken from the pixel data.
              </p>
            </td>
            <td class="py-3 align-top">
              <p class="text-xs section-label uppercase tracking-widest mb-1">What it looks for</p>
              <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
                High-level semantic patterns. What the image depicts and whether
                the overall composition, textures, and spatial relationships match
                the signature of AI-generated imagery rather than real-world
                photography.
              </p>
            </td>
          </tr>
          <tr>
            <td class="py-3 pr-6 align-top">
              <p class="text-xs section-label uppercase tracking-widest mb-1">When it helps most</p>
              <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
                Detecting AI images that have been re-saved, re-compressed, or
                shared through social media. The pixel-level traces survive
                moderate processing.
              </p>
            </td>
            <td class="py-3 align-top">
              <p class="text-xs section-label uppercase tracking-widest mb-1">When it helps most</p>
              <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
                Detecting AI images where pixel-level artefacts have been
                smoothed away. The semantic pattern remains even when individual
                pixel statistics have been normalised.
              </p>
            </td>
          </tr>
          <tr>
            <td class="py-3 pr-6 align-top">
              <p class="text-xs section-label uppercase tracking-widest mb-1">Known limitations</p>
              <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
                May be less reliable on images from very recent AI generators not
                yet represented in the training data, or on heavily cropped images
                where the pixel-feature sample is small.
              </p>
            </td>
            <td class="py-3 align-top">
              <p class="text-xs section-label uppercase tracking-widest mb-1">Known limitations</p>
              <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
                May score some older diffusion-model images (e.g. early Stable
                Diffusion) with lower confidence, and can be uncertain on
                content types far from its training distribution (e.g. scanned
                documents, technical diagrams).
              </p>
            </td>
          </tr>
          <tr>
            <td class="py-3 pr-6 align-top">
              <p class="text-xs section-label uppercase tracking-widest mb-1">Accuracy on photographs</p>
              <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
                <span class="tabular-nums">4.5%</span> false-positive rate
                (real photographs incorrectly flagged as AI),
                <span class="tabular-nums">92.5%</span> recall on AI-generated
                content. Measured on its own training images (over 10,000), so likely optimistic.
                <a
                  href="/help/model-cards"
                  class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded"
                >Model card</a>.
              </p>
            </td>
            <td class="py-3 align-top">
              <p class="text-xs section-label uppercase tracking-widest mb-1">Accuracy on photographs</p>
              <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
                <span class="tabular-nums">3.9%</span> false-positive rate
                (real photographs incorrectly flagged as AI),
                <span class="tabular-nums">95.8%</span> recall on AI-generated
                content. Measured on a held-out part of over 50,000 samples, mostly
                re-encoded copies of training images, so likely optimistic.
                Training included copies re-saved by social media and in other
                file formats.
                <a
                  href="/help/model-cards"
                  class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded"
                >Model card</a>.
              </p>
            </td>
          </tr>
        </tbody>
      </table>
    </div>

    <div class="rounded-md border border-lapis/20 bg-lapis/[0.04] dark:bg-lapis/[0.06] p-4 mb-4">
            <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
        The figures above are for each model on its own. In practice the two
        models run together with some simpler checks, and the AI result is the
        weighted sum (0.20 × simpler checks + 0.30 × AI classifier + 0.50 × AI
        image comparison). A synthetic result needs the combined score to be
        high, not just one model.
      </p>
    </div>

    <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
      For a full account of each model's training data, accuracy figures, and
      version history, see the
      <a
        href="/help/model-cards"
        class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded"
      >Model cards</a> page.
    </p>

  </section>

  <div class="earth-line mb-10" aria-hidden="true"></div>


  <!-- ══════════════════════════════════════════════════════════════════
       3. What "Experimental" Means
       ══════════════════════════════════════════════════════════════════ -->
  <section id="experimental" aria-labelledby="experimental-heading" class="mb-12">

    <h2
      id="experimental-heading"
      class="font-heading text-2xl text-text-light dark:text-quartz mb-4 leading-tight tracking-heading"
    >
            3. What "Experimental" means
    </h2>

    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      Some results carry a small
      <span class="inline-flex items-center gap-1 align-middle">
        <span class="text-xs px-1.5 py-0.5 rounded border border-amber/40 dark:border-amber/50 text-amber-dark dark:text-amber-light bg-amber/5 dark:bg-amber/10 font-medium">Experimental</span>
      </span>
      label. It means we are still measuring how accurate that check is. JPEG
      ghost counts at half weight in the trust score. DCT Analysis and Fourier
      Analysis are shown for information and do not count.
    </p>

    

    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-6">
      In practice, an Experimental finding is always worth reading, but only JPEG
      ghost moves the trust score. Treat it as supporting evidence rather than a
      final determination. If an Experimental detector
      flags concern, check whether the other detectors corroborate it. If they
      do, take the signal seriously. If the non-Experimental detectors are all
      clear, the Experimental flag warrants curiosity but not alarm.
    </p>

    <div class="bg-amber/5 dark:bg-amber/10 border border-amber/20 dark:border-amber/25 rounded-lg px-5 py-4">
      <p class="text-sm font-medium text-text-light dark:text-quartz mb-1">What to do with an Experimental result</p>
      <ul class="space-y-1.5 text-sm muted-help">
        <li class="flex gap-2">
          <span class="text-amber-dark dark:text-amber-light flex-none mt-0.5" aria-hidden="true">→</span>
          Read the finding alongside all the other detector results, not in isolation.
        </li>
        <li class="flex gap-2">
          <span class="text-amber-dark dark:text-amber-light flex-none mt-0.5" aria-hidden="true">→</span>
          If multiple detectors agree, that agreement is meaningful regardless of which
          ones are Experimental.
        </li>
        <li class="flex gap-2">
          <span class="text-amber-dark dark:text-amber-light flex-none mt-0.5" aria-hidden="true">→</span>
          If the result is Uncertain (40% to 69%) and an Experimental detector
          is contributing to that uncertainty, consider running a deeper investigation or
          consulting the on-demand tools.
        </li>
      </ul>
    </div>

  </section>

  <div class="earth-line mb-10" aria-hidden="true"></div>


  <!-- ══════════════════════════════════════════════════════════════════
       4. How the Trust Score Is Built
       ══════════════════════════════════════════════════════════════════ -->
  <section id="trust-score" aria-labelledby="trust-score-heading" class="mb-12">

    <h2
      id="trust-score-heading"
      class="font-heading text-2xl text-text-light dark:text-quartz mb-4 leading-tight tracking-heading"
    >
            4. How the trust score is built
    </h2>

    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      Every detector that runs on a file casts a weighted vote. Detectors with
      a strong accuracy record on diverse content contribute more. JPEG ghost, which is
      still being measured (marked Experimental), counts at half weight. The votes are
      combined and clipped to a final score between 0% and 100%, where a higher
      score means the evidence is more consistent with authentic, unmanipulated
      content.
    </p>

    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
            A score of 70% to 100% is
      <strong class="text-malachite-dark dark:text-malachite-light">High Trust</strong>.
      From 40% to 69% it is
      <strong class="text-amber-dark dark:text-amber-light">Uncertain</strong>:
      the evidence is mixed, so review it yourself. From 0% to 39% it is
      <strong class="text-cinnabar-dark dark:text-cinnabar-light">Low Trust</strong>.
      <strong class="text-text-light dark:text-quartz">Inconclusive</strong> means
      the main checks could not run, so the score says little.
    </p>

    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-6">
      The trust score shows you where to look. You make the decision.
      Automated analysis can be wrong. High-quality AI images can pass, and
      unusual real photographs can fail.
    </p>

    <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
      For the exact weight assigned to each detector and the full scoring
      formula, see the
      <a
        href="/help/methodology#signal-weighting"
        class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded"
      >Signal weighting</a> section of the
      <a
        href="/help/methodology"
        class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded"
      >How analysis works</a> page.
    </p>

  </section>

  <div class="earth-line mb-10" aria-hidden="true"></div>


  <!-- ══════════════════════════════════════════════════════════════════
       5. When to Dig Deeper
       ══════════════════════════════════════════════════════════════════ -->
  <section id="when-to-dig-deeper" aria-labelledby="dig-deeper-heading" class="mb-12">

    <h2
      id="dig-deeper-heading"
      class="font-heading text-2xl text-text-light dark:text-quartz mb-4 leading-tight tracking-heading"
    >
            5. When to dig deeper
    </h2>

    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-5">
      The headline gives you a quick answer. For more, open the detector rows
      under the result, or use the on-demand tools. Do this when any of the
      following apply.
    </p>

    <ul class="space-y-4 mb-6" aria-label="Situations that warrant deeper investigation">

      <li class="flex gap-3">
        <span class="flex-none w-5 mt-0.5 text-amber-dark dark:text-amber-light font-semibold text-sm" aria-hidden="true">→</span>
        <div>
          <p class="text-sm font-medium text-text-light dark:text-quartz mb-0.5">
                        The result is Uncertain (40% to 69%)
          </p>
          <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
            An Uncertain result means the checks do not agree strongly. The
            detector rows show each check's finding, so you can see which ones
            pull the score in opposite directions.
          </p>
        </div>
      </li>

      <li class="flex gap-3">
        <span class="flex-none w-5 mt-0.5 text-amber-dark dark:text-amber-light font-semibold text-sm" aria-hidden="true">→</span>
        <div>
          <p class="text-sm font-medium text-text-light dark:text-quartz mb-0.5">
                        A single check flags something
          </p>
          <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
            A finding from a single check is worth reading even if
            the overall score is high. One strong signal can indicate a targeted
            manipulation that other detectors are not sensitive to.
          </p>
        </div>
      </li>

      <li class="flex gap-3">
        <span class="flex-none w-5 mt-0.5 text-amber-dark dark:text-amber-light font-semibold text-sm" aria-hidden="true">→</span>
        <div>
          <p class="text-sm font-medium text-text-light dark:text-quartz mb-0.5">
                        Content Credentials fail or are missing
          </p>
          <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
            If the file carries Content Credentials but they fail their check, or
            a file that claims a signed source has none, the other results
            matter more. Check whether the pixel checks and the camera metadata
            check point the same way.
          </p>
        </div>
      </li>

      <li class="flex gap-3">
        <span class="flex-none w-5 mt-0.5 text-amber-dark dark:text-amber-light font-semibold text-sm" aria-hidden="true">→</span>
        <div>
          <p class="text-sm font-medium text-text-light dark:text-quartz mb-0.5">
                        The camera metadata check flags something
          </p>
          <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
            Camera metadata findings can indicate metadata that has been manually
            written rather than captured by a device. Read the individual
            anomaly entries. Each one describes exactly which inconsistency
            was found. Consider whether the explanation is innocent
            (e.g. a file exported from editing software) or potentially
            significant.
          </p>
        </div>
      </li>

      <li class="flex gap-3">
        <span class="flex-none w-5 mt-0.5 text-amber-dark dark:text-amber-light font-semibold text-sm" aria-hidden="true">→</span>
        <div>
          <p class="text-sm font-medium text-text-light dark:text-quartz mb-0.5">
            The two AI checks disagree
          </p>
          <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
            When the AI classifier and the AI image comparison reach different
            conclusions, that disagreement is itself a signal.
            It does not mean one model is wrong. It means the image sits in an
            ambiguous region for at least one of them. The detector rows and
            the on-demand tools (neighbouring pixels, shadow consistency, splice
            boundary) can help you decide.
          </p>
        </div>
      </li>

    </ul>

    <div class="bg-lapis/5 dark:bg-lapis/10 border border-lapis/20 dark:border-lapis/25 rounded-lg px-5 py-4">
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
        The on-demand tools (Neighbouring pixels, Shadow consistency and Splice
        boundary) do not run automatically and do not affect the trust score.
        You can start them from the results when the main results are unclear
        and you need more evidence.
      </p>
    </div>

  </section>


  <!-- ── Next steps ─────────────────────────────────────────────────── -->
  <section aria-labelledby="next-steps-heading" class="mb-4">
    <div class="earth-line mb-8" aria-hidden="true"></div>
    <h2
      id="next-steps-heading"
      class="font-heading text-xl text-text-light dark:text-quartz mb-4 leading-tight tracking-heading"
    >
            Next steps
    </h2>
    <ul class="space-y-2 text-sm muted-help">
      <li class="flex gap-2">
        <span class="text-lapis dark:text-lapis-light flex-none" aria-hidden="true">→</span>
        <span><a href="/help/verify" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">Checking a file</a>: how to check a file, step by step.</span>
      </li>
      <li class="flex gap-2">
        <span class="text-lapis dark:text-lapis-light flex-none" aria-hidden="true">→</span>
        <span><a href="/help/methodology" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">How analysis works</a>: how the score is worked out, the weight of each check, and known limits.</span>
      </li>
      <li class="flex gap-2">
        <span class="text-lapis dark:text-lapis-light flex-none" aria-hidden="true">→</span>
        <span><a href="/help/model-cards" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">Model cards</a>: what the two AI models were trained on, how accurate they are, and when they change.</span>
      </li>
      <li class="flex gap-2">
        <span class="text-lapis dark:text-lapis-light flex-none" aria-hidden="true">→</span>
        <span><a href="/help/glossary" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">Glossary</a>: definitions of terms such as C2PA, EXIF, ELA and perceptual hashing.</span>
      </li>
    </ul>
  </section>

</article>
