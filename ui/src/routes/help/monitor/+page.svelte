<script lang="ts">
  import PageHeader from '$lib/components/ui/PageHeader.svelte';
  // No reactive state needed — this is a static help page.
  // Section IDs are used for deep linking from contextual help buttons.
</script>

<!-- ── Page header ────────────────────────────────────────────────── -->
<PageHeader title="Understanding History" description="History shows what this computer has protected and checked, and your Watched Locations. Everything shown is kept on this computer." />

<!-- Earth-line divider -->
<div class="earth-line mb-8" role="separator" aria-hidden="true"></div>

<!-- ── Table of contents ───────────────────────────────────────────── -->
<nav aria-label="Page contents" class="mb-10">
  <p class="text-xs section-label mb-3">
    On this page
  </p>
  <ol class="space-y-1 text-sm">
    <li>
      <a href="#what-monitor-does"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        1. What the History page does
      </a>
    </li>
    <li>
      <a href="#the-dashboard"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        2. The History screen
      </a>
    </li>
    <li>
      <a href="#the-audit-trail"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        3. The activity log
      </a>
    </li>
    <li>
      <a href="#hash-chain-integrity"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        4. The hash chain
      </a>
    </li>
    <li>
      <a href="#filtering-and-searching"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        5. Filtering
      </a>
    </li>
    <li>
      <a href="#ai-training"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        6. What Jura Trace cannot detect: AI training
      </a>
    </li>
    <li>
      <a href="#watched-locations"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        7. Watched Locations
      </a>
    </li>
    <li>
      <a href="#best-practices"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        8. Best practices
      </a>
    </li>
  </ol>
</nav>

<!-- ══════════════════════════════════════════════════════════════════
     1. What the History page does
     ══════════════════════════════════════════════════════════════════ -->
<section id="what-monitor-does" class="mb-12" aria-labelledby="heading-what-monitor-does">
  <h2 id="heading-what-monitor-does" class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    1. What the History page does
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    The History page is the observational layer of Jura Trace. While Protect and Check are active
    operations, the History page gives you a view of what has already happened across your entire
    collection and over time. It answers four questions at a glance:
  </p>

  <ul class="space-y-3 mb-6">
    <li class="flex gap-3 text-sm text-text-light dark:text-quartz leading-relaxed">
      <span class="text-lapis dark:text-lapis-light mt-0.5 flex-none font-semibold">→</span>
      <span>
        <strong class="text-text-light dark:text-text-dark">How much of my library is protected?</strong>
        Your files shows how many assets have been imported, fingerprinted and given Content
        Credentials.
      </span>
    </li>
    <li class="flex gap-3 text-sm text-text-light dark:text-quartz leading-relaxed">
      <span class="text-lapis dark:text-lapis-light mt-0.5 flex-none font-semibold">→</span>
      <span>
        <strong class="text-text-light dark:text-text-dark">What does my verification history show?</strong>
        Results of your checks shows how many results were High Trust, Uncertain, Low Trust and Inconclusive.
      </span>
    </li>
    <li class="flex gap-3 text-sm text-text-light dark:text-quartz leading-relaxed">
      <span class="text-lapis dark:text-lapis-light mt-0.5 flex-none font-semibold">→</span>
      <span>
        <strong class="text-text-light dark:text-text-dark">What actions were taken, and when?</strong>
        Everything that happened here lists every import, check and signing, drawn from the
        activity log in the local database.
      </span>
    </li>
    <li class="flex gap-3 text-sm text-text-light dark:text-quartz leading-relaxed">
      <span class="text-lapis dark:text-lapis-light mt-0.5 flex-none font-semibold">→</span>
      <span>
        <strong class="text-text-light dark:text-text-dark">Are my published images still carrying their Content Credentials?</strong>
        Watched Locations checks the image addresses you list and tells you if the Content
        Credentials have been removed or changed. See <a href="#watched-locations" class="text-lapis dark:text-lapis-light underline hover:no-underline">section 7</a>.
      </span>
    </li>
  </ul>

  <!-- Callout: local-first -->
  <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-4">
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
      <strong class="text-text-light dark:text-text-dark">All data is local.</strong>
      The History page reads from the database on this computer. Its figures and the activity log are
      not sent anywhere. Watched Locations downloads only the addresses you list.
    </p>
  </div>
</section>

<!-- ══════════════════════════════════════════════════════════════════
     2. The History screen (anchor id kept as #the-dashboard for old links)
     ══════════════════════════════════════════════════════════════════ -->
<section id="the-dashboard" class="mb-12" aria-labelledby="heading-the-dashboard">
  <h2 id="heading-the-dashboard" class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    2. The History screen
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-6">
    The History screen has three panels, plus Watched Locations. Each reads from the local
    database and updates as you add assets or check files. Home also lists your last five
    checks under Recent checks. Choose <strong class="text-text-light dark:text-text-dark">See all history</strong>
    there to open this screen with the checks listed.
  </p>

  <div class="space-y-6">

    <div>
      <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-2">
        Your files
      </h3>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-3">
        A summary of your library. It shows three counts:
      </p>
      <ul class="space-y-2 text-sm text-text-light dark:text-quartz leading-relaxed mb-3">
        <li class="flex gap-2">
          <span class="text-flint-dark dark:text-flint-light flex-none">✓</span>
          <span>
            <strong class="text-text-light dark:text-text-dark">Assets:</strong>
            the total number of files registered in your local database.
          </span>
        </li>
        <li class="flex gap-2">
          <span class="text-flint-dark dark:text-flint-light flex-none">✓</span>
          <span>
            <strong class="text-text-light dark:text-text-dark">Signed:</strong>
            files you have given Content Credentials.
          </span>
        </li>
        <li class="flex gap-2">
          <span class="text-flint-dark dark:text-flint-light flex-none">✓</span>
          <span>
            <strong class="text-text-light dark:text-text-dark">Fingerprinted:</strong>
            files with perceptual fingerprints, used to find near-duplicates.
          </span>
        </li>
      </ul>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
        The difference between assets and signed files shows assets
        that are in your library but do not yet have Content Credentials. Use this
        as a prompt to complete protection for any outstanding items.
      </p>
    </div>

    <div>
      <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-2">
        Results of your checks
      </h3>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-3">
        A bar showing how the results of your checks are spread. It uses the four bands:
      </p>
      <div class="overflow-x-auto mb-3">
        <table class="w-full text-sm border-collapse">
          <thead>
            <tr class="border-b border-border-light dark:border-border-dark">
              <th class="text-left py-2 pr-4 text-text-light dark:text-text-dark font-semibold">Result</th>
              <th class="text-left py-2 text-text-light dark:text-text-dark font-semibold">Meaning</th>
            </tr>
          </thead>
          <tbody class="muted-help">
            <tr class="border-b border-border-light/50 dark:border-border-dark/50">
              <td class="py-2 pr-4 font-semibold text-malachite-dark dark:text-malachite-light">High Trust</td>
              <td class="py-2">A score of 70 or more, with at least one positive sign and no strong concerns.</td>
            </tr>
            <tr class="border-b border-border-light/50 dark:border-border-dark/50">
              <td class="py-2 pr-4 font-semibold text-amber-dark dark:text-amber-light">Uncertain</td>
              <td class="py-2">A score of 40 to 69, or mixed signals. Review the file yourself.</td>
            </tr>
            <tr class="border-b border-border-light/50 dark:border-border-dark/50">
              <td class="py-2 pr-4 font-semibold text-cinnabar-dark dark:text-cinnabar-light">Low Trust</td>
              <td class="py-2">A score below 40. Several checks raised concerns.</td>
            </tr>
            <tr>
              <td class="py-2 pr-4 font-semibold text-text-light dark:text-quartz">Inconclusive</td>
              <td class="py-2">The main checks could not run, so the score says little.</td>
            </tr>
          </tbody>
        </table>
      </div>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
        Checks made before Jura Trace kept the band are counted apart, as No band kept.
        A high proportion of Uncertain results often
        indicates a library of highly compressed or heavily processed images. Consider running those files through the
        Check page on Deep mode for a more thorough analysis.
      </p>
    </div>

    <div>
      <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-2">
        Everything that happened here
      </h3>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
        A list of logged actions, newest first.
        Each entry is one plain sentence, such as
        &ldquo;Signed photo.jpg as Sam Lee&rdquo;, with its time. A check shows the result it
        gave: the band in words and the score, such as 61 out of 100. The latest check has an
        <strong class="text-text-light dark:text-text-dark">Open result</strong> link while its
        result is still open on the Check page. A signed file has a
        <strong class="text-text-light dark:text-text-dark">Show in Protect</strong> link, or
        says it is no longer in your Protect library. Technical values sit under Details. It is drawn directly from the activity log
        in the local database. See <a href="#the-audit-trail" class="text-lapis dark:text-lapis-light underline decoration-lapis/30 hover:decoration-lapis">The activity log</a>
        for a full description of what gets recorded.
      </p>
    </div>

  </div>
</section>

<!-- ══════════════════════════════════════════════════════════════════
     3. The Audit Trail
     ══════════════════════════════════════════════════════════════════ -->
<section id="the-audit-trail" class="mb-12" aria-labelledby="heading-the-audit-trail">
  <h2 id="heading-the-audit-trail" class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    3. The activity log
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    Every significant action in Jura Trace is written to the activity log in your local
    database. Each entry is linked to the one before it (see The hash chain).
  </p>

  <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-3">
    What gets recorded
  </h3>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-3">
    The following action types are logged automatically. You do not need to take any
    additional steps to enable logging.
  </p>

  <div class="space-y-4 mb-6">

    <div>
      <h4 class="text-sm font-semibold text-text-light dark:text-text-dark mb-1">
        Protect actions
      </h4>
      <ul class="space-y-1 text-sm text-text-light dark:text-quartz leading-relaxed">
        <li class="flex gap-2">
          <span class="text-lapis dark:text-lapis-light flex-none">→</span>
          <span><strong class="text-text-light dark:text-text-dark">Asset import:</strong> file path, detected format, perceptual fingerprints, and timestamp.</span>
        </li>
        <li class="flex gap-2">
          <span class="text-lapis dark:text-lapis-light flex-none">→</span>
          <span><strong class="text-text-light dark:text-text-dark">C2PA signing:</strong> output file path, manifest claim generator, content hash, and timestamp.</span>
        </li>
      </ul>
    </div>

    <div>
      <h4 class="text-sm font-semibold text-text-light dark:text-text-dark mb-1">
        Check actions
      </h4>
      <ul class="space-y-1 text-sm text-text-light dark:text-quartz leading-relaxed">
        <li class="flex gap-2">
          <span class="text-lapis dark:text-lapis-light flex-none">→</span>
          <span><strong class="text-text-light dark:text-text-dark">File check:</strong> file path, investigation mode, combined signal score, verdict, and timestamp.</span>
        </li>
        <li class="flex gap-2">
          <span class="text-lapis dark:text-lapis-light flex-none">→</span>
          <span><strong class="text-text-light dark:text-text-dark">Web address check:</strong> the URL submitted (with any query strings redacted for privacy), verdict, and timestamp.</span>
        </li>
        <li class="flex gap-2">
          <span class="text-lapis dark:text-lapis-light flex-none">→</span>
          <span><strong class="text-text-light dark:text-text-dark">Batch check:</strong> file count, individual verdicts, and completion timestamp.</span>
        </li>
      </ul>
    </div>

    <div>
      <h4 class="text-sm font-semibold text-text-light dark:text-text-dark mb-1">
        Database changes
      </h4>
      <ul class="space-y-1 text-sm text-text-light dark:text-quartz leading-relaxed">
        <li class="flex gap-2">
          <span class="text-lapis dark:text-lapis-light flex-none">→</span>
          <span><strong class="text-text-light dark:text-text-dark">Asset deletion:</strong> asset ID, file name, and timestamp of removal from the library.</span>
        </li>
        <li class="flex gap-2">
          <span class="text-lapis dark:text-lapis-light flex-none">→</span>
          <span><strong class="text-text-light dark:text-text-dark">Database relocation:</strong> old path, new path, and timestamp.</span>
        </li>
      </ul>
    </div>

  </div>

  <!-- Callout: what is not recorded -->
  <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-4">
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
      <strong class="text-text-light dark:text-text-dark">Privacy note:</strong>
      The activity log records file paths and actions, not file contents. The full pixel data,
      media data, or document text of any file is never written to the database.
      URL query strings are redacted before logging.
    </p>
  </div>
</section>

<!-- ══════════════════════════════════════════════════════════════════
     4. Hash Chain Integrity
     ══════════════════════════════════════════════════════════════════ -->
<section id="hash-chain-integrity" class="mb-12" aria-labelledby="heading-hash-chain">
  <h2 id="heading-hash-chain" class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    4. The hash chain
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    The activity log links each entry to the one before with a SHA-256 hash, so a careless edit
    breaks the chain. Someone with access to the database could rebuild it, so keep copies
    elsewhere.
  </p>

  <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-3">
    How the chain works
  </h3>

  <ol class="space-y-4 mb-6">
    <li class="flex gap-3 text-sm text-text-light dark:text-quartz leading-relaxed">
      <span class="flex-none w-6 h-6 rounded-full bg-lapis/10 dark:bg-lapis/15 text-lapis dark:text-lapis-light text-xs font-semibold flex items-center justify-center">1</span>
      <span>
        When the first log entry is written, Jura Trace computes a SHA-256 hash of its
        content and stores that hash alongside the entry.
      </span>
    </li>
    <li class="flex gap-3 text-sm text-text-light dark:text-quartz leading-relaxed">
      <span class="flex-none w-6 h-6 rounded-full bg-lapis/10 dark:bg-lapis/15 text-lapis dark:text-lapis-light text-xs font-semibold flex items-center justify-center">2</span>
      <span>
        Each subsequent entry includes the hash of the entry immediately before it. The
        new entry's own hash is then computed over both its content and that prior hash.
      </span>
    </li>
    <li class="flex gap-3 text-sm text-text-light dark:text-quartz leading-relaxed">
      <span class="flex-none w-6 h-6 rounded-full bg-lapis/10 dark:bg-lapis/15 text-lapis dark:text-lapis-light text-xs font-semibold flex items-center justify-center">3</span>
      <span>
        To check the chain, Jura Trace replays it from the first entry to the last,
        recomputing each hash and comparing it to the stored value. A mismatch at any point
        indicates that the log has been modified.
      </span>
    </li>
  </ol>

  <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-3">
    Checking the chain
  </h3>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    The chain is checked when you restore a backup in Settings. A separate check is not yet
    in the app.
  </p>

  <!-- Callout: intended use -->
  <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-4">
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
      <strong class="text-text-light dark:text-text-dark">Using the chain as evidence.</strong>
      The hash chain shows careless edits to the activity log, not deliberate ones by
      someone with access to the database. If you need to show your verification history
      (for example, in a dispute or institutional review), export the reports from the Check page
      and keep copies somewhere else.
    </p>
  </div>
</section>

<!-- ══════════════════════════════════════════════════════════════════
     5. Filtering and Searching
     ══════════════════════════════════════════════════════════════════ -->
<section id="filtering-and-searching" class="mb-12" aria-labelledby="heading-filtering">
  <h2 id="heading-filtering" class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    5. Filtering
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    Use the filters above the list (All, Check, Files, Sign, Search, Export) to show one kind of activity.
    Each row is one sentence. Where there is more to look up, such as where a signed copy was saved, open Details.
  </p>
  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    You can also search by file name, choose a result (such as Uncertain) to list the checks that gave it,
    and set a From and To date. Both days are included. Today, Last 7 days and Last 30 days fill in the dates
    for you. These work together with the filters above, and
    Clear filters removes them. The list shows 10 rows to a page; use Previous and Next to move between pages,
    or choose 20 or 50 rows per page. Jura Trace remembers your choice. A line such as
    &ldquo;Showing 11 to 20 of 64&rdquo; says where you are in the list.
  </p>

</section>

<!-- ══════════════════════════════════════════════════════════════════
     6. AI Training Detection Limitation
     ══════════════════════════════════════════════════════════════════ -->
<section id="ai-training" class="mb-12" aria-labelledby="heading-ai-training">
  <h2 id="heading-ai-training" class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    6. What Jura Trace cannot detect: AI training
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    Jura Trace can tell you when Content Credentials are removed at addresses you list. It
    cannot detect whether your content has been used to train an AI model. This distinction
    matters, and it deserves a clear explanation.
  </p>

  <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-3">
    Why watermarks and Content Credentials do not survive AI training
  </h3>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    When an image is used to train a generative model, the model does not preserve or
    transmit the image itself. Instead, it adjusts billions of internal numerical weights
    in response to the visual features it sees: shapes, textures, colours, compositional
    patterns. The training process:
  </p>

  <ul class="space-y-3 mb-6 text-sm text-text-light dark:text-quartz leading-relaxed">
    <li class="flex gap-3">
      <span class="text-lapis dark:text-lapis-light flex-none font-semibold mt-0.5">→</span>
      <span>
        Discards all file-level metadata, including Content Credentials, EXIF data, and any
        embedded rights information. The model sees only decoded pixel values.
      </span>
    </li>
    <li class="flex gap-3">
      <span class="text-lapis dark:text-lapis-light flex-none font-semibold mt-0.5">→</span>
      <span>
        Does not preserve invisible watermarks. A watermark is read from one picture.
        Training turns many pictures into model weights, and augmentation (resize, crop,
        colour jitter) changes each picture first, so no watermark carries through to what
        the model makes.
      </span>
    </li>
    <li class="flex gap-3">
      <span class="text-lapis dark:text-lapis-light flex-none font-semibold mt-0.5">→</span>
      <span>
        Produces no output that can be traced back to a specific source image. An image
        generated by a trained model reflects the statistical aggregate of many inputs,
        not the fingerprint of any single one.
      </span>
    </li>
  </ul>

  <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-3">
    What Jura Trace can and cannot detect
  </h3>

  <div class="overflow-x-auto mb-6">
    <table class="w-full text-sm border-collapse">
      <thead>
        <tr class="border-b border-border-light dark:border-border-dark">
          <th class="text-left py-2 pr-4 text-text-light dark:text-text-dark font-semibold">Scenario</th>
          <th class="text-left py-2 text-text-light dark:text-text-dark font-semibold">Can Jura Trace detect it?</th>
        </tr>
      </thead>
      <tbody class="muted-help">
        <tr class="border-b border-border-light/50 dark:border-border-dark/50">
          <td class="py-2 pr-4">Republication of the original file on a website</td>
          <td class="py-2 text-flint-dark dark:text-flint-light">✗ Not searched for: Watched Locations checks only the image addresses you list</td>
        </tr>
        <tr class="border-b border-border-light/50 dark:border-border-dark/50">
          <td class="py-2 pr-4">Content Credentials removed or changed at an address you list</td>
          <td class="py-2 text-flint-dark dark:text-flint-light">✓ Via Watched Locations: an alert on the History tab</td>
        </tr>
        <tr class="border-b border-border-light/50 dark:border-border-dark/50">
          <td class="py-2 pr-4">Metadata stripping before redistribution</td>
          <td class="py-2 text-flint-dark dark:text-flint-light">✓ Jura Trace shows the Content Credentials are missing from a file you open</td>
        </tr>
        <tr class="border-b border-border-light/50 dark:border-border-dark/50">
          <td class="py-2 pr-4">Use of your image to train an AI model</td>
          <td class="py-2 text-flint-dark dark:text-flint-light">✗ Not detectable: no traceable signal survives</td>
        </tr>
        <tr class="border-b border-border-light/50 dark:border-border-dark/50">
          <td class="py-2 pr-4">Style transfer producing a visual derivative</td>
          <td class="py-2 text-flint-dark dark:text-flint-light">✗ Style alone cannot be fingerprinted</td>
        </tr>
        <tr>
          <td class="py-2 pr-4">AI-generated image that resembles your content</td>
          <td class="py-2 text-flint-dark dark:text-flint-light">Not supported in this release</td>
        </tr>
      </tbody>
    </table>
  </div>

  <!-- Callout: honest limitation -->
  <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-4">
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
      <strong class="text-text-light dark:text-text-dark">An honest limitation.</strong>
      No current technology can reliably detect whether a specific image was included in
      a model's training data. Research in this area (including membership inference
      attacks) remains an active and unsettled field. Jura Trace will incorporate
      advances in this space as they mature and become reliable enough to present to
      users as meaningful evidence.
    </p>
  </div>
</section>

<!-- ══════════════════════════════════════════════════════════════════
     7. Watched Locations
     ══════════════════════════════════════════════════════════════════ -->
<section id="watched-locations" class="mb-12" aria-labelledby="heading-watched-locations">
  <h2 id="heading-watched-locations" class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    7. Watched Locations
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    Watched Locations tells you if the Content Credentials of an image you have published
    are removed or changed. Add the address of the image itself (for example
    <code>https://example.com/images/photo.jpg</code>), not the web page it appears on. If
    an address answers with a web page, the check shows an error that says so.
  </p>

  <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-3">
    When it checks
  </h3>

  <ul class="space-y-2 text-sm text-text-light dark:text-quartz leading-relaxed mb-4 ml-4 list-disc">
    <li>
      Each address is checked hourly, daily or weekly, as you choose when you add it.
      Daily is the default.
    </li>
    <li>
      Checks run only while Jura Trace is open. If the app is closed, nothing is checked,
      and the next check runs after you open it again.
    </li>
    <li>
      Scheduled checks run only when Network access is set to Enhanced. In Standard mode
      they are off, and your list is kept.
    </li>
    <li>
      <strong class="text-text-light dark:text-text-dark">Check now</strong> checks one
      address straight away. It works in Standard mode too, because you asked for it.
    </li>
  </ul>

  <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-3">
    What a check records
  </h3>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-3">
    Jura Trace downloads the file at the address, up to 50 MB, over your own connection and
    reads it on this computer. Nothing is sent anywhere else. The first check records how
    the image is now; later checks compare with the last successful one.
  </p>

  <ul class="space-y-2 text-sm text-text-light dark:text-quartz leading-relaxed mb-4 ml-4 list-disc">
    <li>
      <strong class="text-text-light dark:text-text-dark">Stripped:</strong> the image had
      valid Content Credentials at the last check and has none now.
    </li>
    <li>
      <strong class="text-text-light dark:text-text-dark">Changed:</strong> the Content
      Credentials are different from the last check.
    </li>
    <li>
      <strong class="text-text-light dark:text-text-dark">Content changed:</strong> the file
      is different, but its Content Credentials are the same as before.
    </li>
    <li>
      <strong class="text-text-light dark:text-text-dark">OK:</strong> no change since the
      last check.
    </li>
    <li>
      <strong class="text-text-light dark:text-text-dark">Error:</strong> the address could
      not be checked. Jura Trace tries again at the next scheduled time.
    </li>
  </ul>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    Stripped and Changed are alerts. The History item in the menu shows how many are waiting
    for review, and the address shows them in its list. Choose Investigate, Resolve or
    Dismiss on an alert to mark it reviewed. Alerts appear only in the app: there are no
    system notifications. Scheduled checks are not added to Check history or the activity
    log.
  </p>

  <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-3">
    Watermarks
  </h3>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    If the image carries a watermark that this computer added, or one that its own Content
    Credentials record, the check says so and names the file it is linked to. A watermark
    is shown only when it matches a picture marked on this computer or the picture's own
    Content Credentials. A missing watermark tells you nothing, and a watermark never changes
    an alert.
  </p>

  <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-4">
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
      <strong class="text-text-light dark:text-text-dark">What it does not do.</strong>
      Watched Locations checks only the addresses on your list. It is not a web search and
      cannot find copies of your image anywhere else.
    </p>
  </div>
</section>

<!-- ══════════════════════════════════════════════════════════════════
     8. Best Practices
     ══════════════════════════════════════════════════════════════════ -->
<section id="best-practices" class="mb-12" aria-labelledby="heading-best-practices">
  <h2 id="heading-best-practices" class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    8. Best practices
  </h2>

  <ul class="space-y-4">
    <li class="flex gap-3 text-sm text-text-light dark:text-quartz leading-relaxed">
      <span class="text-lapis dark:text-lapis-light mt-0.5 flex-none font-semibold">→</span>
      <span>
        <strong class="text-text-light dark:text-text-dark">Review your activity log regularly.</strong>
        A monthly review of the activity log helps you spot gaps, such as assets that have
        been imported but not yet signed, or verification sessions that were started but
        not completed.
      </span>
    </li>
    <li class="flex gap-3 text-sm text-text-light dark:text-quartz leading-relaxed">
      <span class="text-lapis dark:text-lapis-light mt-0.5 flex-none font-semibold">→</span>
      <span>
        <strong class="text-text-light dark:text-text-dark">Export Content Check Reports before sharing findings.</strong>
        When communicating verification results to a colleague, client, or institution,
        export a PDF trust report or a case ZIP from the Check page. This captures the
        full evidence package (including signal scores, the verdict, and a timestamp)
        in a shareable format.
      </span>
    </li>
    <li class="flex gap-3 text-sm text-text-light dark:text-quartz leading-relaxed">
      <span class="text-lapis dark:text-lapis-light mt-0.5 flex-none font-semibold">→</span>
      <span>
        <strong class="text-text-light dark:text-text-dark">Know what the hash chain shows.</strong>
        If you need to present your activity log in a formal context (such as a content
        dispute, a journalistic source review, or an institutional compliance check),
        remember that an intact chain shows the log has not been changed by ordinary edits
        since it was written.
      </span>
    </li>
    <li class="flex gap-3 text-sm text-text-light dark:text-quartz leading-relaxed">
      <span class="text-lapis dark:text-lapis-light mt-0.5 flex-none font-semibold">→</span>
      <span>
        <strong class="text-text-light dark:text-text-dark">Sign the files in your library.</strong>
        Aim to add Content Credentials to every asset in your library. Unsigned assets have
        no signed record to point to if questioned later. Your files on the History screen
        shows at a glance how many are signed.
      </span>
    </li>
  </ul>
</section>
