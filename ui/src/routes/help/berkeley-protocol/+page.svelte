<script lang="ts">
  import PageHeader from '$lib/components/ui/PageHeader.svelte';
  // No reactive state required — this is a static compliance reference page.
  // All content is authored directly; no Tauri IPC calls are made.
</script>

<!--
  Help — International Evidence Standards (Berkeley Protocol alignment)
  ======================================================================
  Maps Jura Trace capabilities to the Berkeley Protocol on Digital Open
  Source Investigations (2022). Written for human rights documentation
  coordinators who need to brief legal teams on the tool's evidentiary
  design.

  Audience: documentation coordinators, legal teams, compliance officers.
  Style: Sanctuary theme, Georgia serif headings, Tailwind utility classes.
  British spelling throughout. No emojis.
-->

<!-- ── Page header ──────────────────────────────────────────────────── -->
<PageHeader title="International evidence standards" description="This page compares Jura Trace's features with the Berkeley Protocol on Digital Open Source Investigations, to help legal teams judge whether it suits their work. It is not a certification." />

<!-- Earth-line divider -->
<div class="earth-line mb-8" role="separator" aria-hidden="true"></div>

<!-- ── Table of contents ─────────────────────────────────────────────── -->
<nav aria-label="Page contents" class="mb-10">
  <p class="text-xs section-label mb-3">
    On this page
  </p>
  <ol class="space-y-1 text-sm">
    <li>
      <a href="#what-is-the-protocol"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        1. What is the Berkeley Protocol?
      </a>
    </li>
    <li>
      <a href="#alignment-overview"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        2. Overview
      </a>
    </li>
    <li>
      <a href="#chain-of-custody"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        3. Chain of custody
      </a>
    </li>
    <li>
      <a href="#content-integrity"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        4. Content integrity
      </a>
    </li>
    <li>
      <a href="#methodology-documentation"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        5. Methodology documentation
      </a>
    </li>
    <li>
      <a href="#analyst-accountability"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        6. Analyst accountability
      </a>
    </li>
    <li>
      <a href="#privacy-and-security"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        7. Privacy and security
      </a>
    </li>
    <li>
      <a href="#preservation-of-evidence"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        8. Preservation of original evidence
      </a>
    </li>
    <li>
      <a href="#recommended-workflow"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        9. Recommended workflow for human rights documentation
      </a>
    </li>
    <li>
      <a href="#disclaimer"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        10. Important disclaimer
      </a>
    </li>
  </ol>
</nav>

<!-- ══════════════════════════════════════════════════════════════════
     1. What is the Berkeley Protocol?
     ══════════════════════════════════════════════════════════════════ -->
<section id="what-is-the-protocol" class="mb-12" aria-labelledby="what-is-the-protocol-heading">
  <h2
    id="what-is-the-protocol-heading"
    class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4"
  >
    1. What is the Berkeley Protocol?
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    The Berkeley Protocol on Digital Open Source Investigations was published jointly by the
    United Nations Human Rights Office and the Human Rights Center at UC Berkeley School of
    Law. First edition 2020, updated edition 2022. It provides a comprehensive methodological framework for collecting,
    preserving, and analysing digital information for accountability purposes. The Protocol
    drew on the expertise of international lawyers, investigators, technologists, and
    civil society practitioners to establish a baseline of good practice applicable across
    diverse institutional contexts.
  </p>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    The Protocol is used by international criminal tribunals, United Nations investigative
    mechanisms, national human rights commissions, and civil society organisations
    worldwide. It addresses the full lifecycle of digital evidence: from collection and
    preservation through analysis, documentation, and submission to legal proceedings.
    Its standards apply whether the evidence is a photograph, a video, a document, or
    a social media post.
  </p>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    Four areas of the Protocol are directly relevant to how Jura Trace is designed:
    chain of custody, content integrity, methodology documentation and analyst
    accountability. The Protocol's provisions on privacy, security and evidence
    preservation also matter for organisations working in sensitive contexts.
  </p>

  <!-- Callout: external resource -->
  <div
    class="rounded border border-border-light dark:border-border-dark bg-white dark:bg-graphite p-4"
    role="note"
  >
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
      <strong class="text-text-light dark:text-text-dark">Full text of the Protocol.</strong>
      The Berkeley Protocol is freely available at the UN Human Rights Office website and
      the Human Rights Center at UC Berkeley School of Law. Jura Trace recommends that
      every organisation using the tool for human rights documentation read the Protocol
      directly and apply their own institutional compliance assessment.
    </p>
  </div>
</section>

<!-- ══════════════════════════════════════════════════════════════════
     2. Alignment Overview
     ══════════════════════════════════════════════════════════════════ -->
<section id="alignment-overview" class="mb-12" aria-labelledby="alignment-overview-heading">
  <h2
    id="alignment-overview-heading"
    class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4"
  >
    2. Overview
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-6">
    The table below summarises how Jura Trace's features relate to the Protocol's key
    areas. Detailed explanations for each area follow in subsequent sections.
    References are to the numbered paragraphs of the 2022 edition (HR/PUB/20/2).
  </p>

  <div class="overflow-x-auto mb-6">
    <table class="w-full text-sm border-collapse" aria-label="Berkeley Protocol alignment summary">
      <thead>
        <tr class="border-b border-border-light dark:border-border-dark">
          <th class="text-left py-2 pr-6 font-semibold text-text-light dark:text-text-dark">Protocol area</th>
          <th class="text-left py-2 pr-6 font-semibold text-text-light dark:text-text-dark">Where in the Protocol</th>
          <th class="text-left py-2 font-semibold text-text-light dark:text-text-dark">Jura Trace capability</th>
        </tr>
      </thead>
      <tbody class="divide-y divide-border-light dark:divide-border-dark">
        <tr>
          <td class="py-2.5 pr-6 text-text-light dark:text-text-dark font-medium">Chain of custody</td>
          <td class="py-2.5 pr-6 tabular-nums muted-help">VI.D, para. 167</td>
          <td class="py-2.5 muted-help">Activity log with each entry linked to the one before by a SHA-256 hash</td>
        </tr>
        <tr>
          <td class="py-2.5 pr-6 text-text-light dark:text-text-dark font-medium">Content integrity</td>
          <td class="py-2.5 pr-6 tabular-nums muted-help">Paras 155(h), 160</td>
          <td class="py-2.5 muted-help">Content Credentials, perceptual hashing</td>
        </tr>
        <tr>
          <td class="py-2.5 pr-6 text-text-light dark:text-text-dark font-medium">Methodology documentation</td>
          <td class="py-2.5 pr-6 tabular-nums muted-help">Paras 25, 210(b)</td>
          <td class="py-2.5 muted-help">15 forensic checks documented in-app (14 for images, 1 for PDFs; 3 of the image checks are started by you); combined signal score formula fully disclosed</td>
        </tr>
        <tr>
          <td class="py-2.5 pr-6 text-text-light dark:text-text-dark font-medium">Analyst accountability</td>
          <td class="py-2.5 pr-6 tabular-nums muted-help">Paras 25, 30, 210(e)</td>
          <td class="py-2.5 muted-help">Analyst declaration in PDF export; a pipeline designed to give the same result for the same file</td>
        </tr>
        <tr>
          <td class="py-2.5 pr-6 text-text-light dark:text-text-dark font-medium">Privacy and security</td>
          <td class="py-2.5 pr-6 tabular-nums muted-help">Chapter IV; paras 61 to 63</td>
          <td class="py-2.5 muted-help">Analysis on this computer; no telemetry; optional online features listed in section 7</td>
        </tr>
        <tr>
          <td class="py-2.5 pr-6 text-text-light dark:text-text-dark font-medium">Preservation of original evidence</td>
          <td class="py-2.5 pr-6 tabular-nums muted-help">Paras 168, 169</td>
          <td class="py-2.5 muted-help">Original files never modified; signing creates a new file; metadata preserved</td>
        </tr>
      </tbody>
    </table>
  </div>
</section>

<!-- ══════════════════════════════════════════════════════════════════
     3. Chain of Custody
     ══════════════════════════════════════════════════════════════════ -->
<section id="chain-of-custody" class="mb-12" aria-labelledby="chain-of-custody-heading">
  <h2
    id="chain-of-custody-heading"
    class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4"
  >
    3. Chain of custody <span class="text-base font-normal muted-help ml-2">chapter VI.D, para. 167</span>
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    The Protocol describes chain of custody as a record, in date order, of everyone who
    has held an item, and of its control, transfer, analysis and disposal, with dates and
    times. It says that once an item is collected, its chain of custody should be kept
    through a proper digital preservation system.
  </p>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-5">
    Jura Trace keeps an activity log in the local SQLite database. Every consequential
    action (file import, signing,
    checking, and export) writes an entry to the log. Each
    entry records:
  </p>

  <ul class="space-y-3 mb-6">
    <li class="flex gap-3 text-sm text-text-light dark:text-quartz leading-relaxed">
      <span class="text-lapis dark:text-lapis-light mt-0.5 flex-none font-semibold">→</span>
      <span><strong class="text-text-light dark:text-text-dark">Action type:</strong> what operation was performed on the file.</span>
    </li>
    <li class="flex gap-3 text-sm text-text-light dark:text-quartz leading-relaxed">
      <span class="text-lapis dark:text-lapis-light mt-0.5 flex-none font-semibold">→</span>
      <span><strong class="text-text-light dark:text-text-dark">Timestamp:</strong> date and time of the operation, recorded in UTC.</span>
    </li>
    <li class="flex gap-3 text-sm text-text-light dark:text-quartz leading-relaxed">
      <span class="text-lapis dark:text-lapis-light mt-0.5 flex-none font-semibold">→</span>
      <span><strong class="text-text-light dark:text-text-dark">Operator:</strong> not recorded. Jura Trace has no user accounts, so note who did the work in your own records.</span>
    </li>
    <li class="flex gap-3 text-sm text-text-light dark:text-quartz leading-relaxed">
      <span class="text-lapis dark:text-lapis-light mt-0.5 flex-none font-semibold">→</span>
      <span><strong class="text-text-light dark:text-text-dark">SHA-256 hash chain link:</strong> each entry includes a hash that incorporates the previous entry's hash. A careless edit to a past entry breaks the chain. Someone with access to the database could rebuild it, so keep copies of your exports elsewhere.</span>
    </li>
  </ul>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-5">
    The chain is checked when you restore a backup in Settings. A separate check is not
    yet in the app.
  </p>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-5">
    PDF trust reports generated by Jura Trace include the analysis timestamp, the
    pipeline version, and an optional analyst declaration. This creates a human-readable
    chain of custody record suitable for attachment to legal submissions.
  </p>

  <!-- Callout: audit integrity command -->
  <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-4">
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
      <strong class="text-text-light dark:text-text-dark">Before any legal submission.</strong>
      Export the PDF report and ZIP for each file, and keep copies outside this computer
      alongside your evidence bundle.
    </p>
  </div>
</section>

<!-- ══════════════════════════════════════════════════════════════════
     4. Content Integrity
     ══════════════════════════════════════════════════════════════════ -->
<section id="content-integrity" class="mb-12" aria-labelledby="content-integrity-heading">
  <h2
    id="content-integrity-heading"
    class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4"
  >
    4. Content integrity <span class="text-base font-normal muted-help ml-2">paras 155(h) and 160</span>
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    The Protocol says a hash value should be added to an item when it is collected
    (para. 155(h)). It calls the ability to show that an item is unchanged since
    collection "authenticity": the item stays unaltered, or any change to it is
    documented (para. 160).
  </p>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-5">
    Jura Trace gives you complementary ways to record a file's state when you collect it.
  </p>

  <div class="space-y-5 mb-6">

    <div>
      <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-2">
        Content Credentials
      </h3>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
        Content Credentials (the C2PA standard) are a signed record inside the file. They
        record the signer name, the time of signing, and a hash of the content at the
        moment of signing. Any later change to the file (even a single byte) breaks the
        hash, which Jura Trace reports when you check the file. C2PA
        is an open standard used by camera makers, news agencies, and
        content platforms worldwide.
      </p>
    </div>

    <div>
      <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-2">
        Perceptual hashing
      </h3>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
        In addition to cryptographic hashing, Jura Trace generates three perceptual hash
        values for each image: aHash (average hash), dHash (difference
        hash), and pHash (discrete cosine transform hash). Perceptual hashes remain
        stable under minor format changes (such as recompression or metadata stripping)
        that would break a cryptographic hash. They enable near-duplicate detection: if
        a manipulated version of a file is submitted, the perceptual distance from the
        registered original can be computed and reported.
      </p>
    </div>

  </div>

  <!-- Callout: combined use -->
  <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-4">
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
      <strong class="text-text-light dark:text-text-dark">Best practice.</strong>
      For the strongest integrity record, use both together: add Content Credentials at
      acquisition and register the file's fingerprint in the local database. Each works
      independently, so if one is stripped the other remains.
    </p>
  </div>
</section>

<!-- ══════════════════════════════════════════════════════════════════
     5. Methodology Documentation
     ══════════════════════════════════════════════════════════════════ -->
<section id="methodology-documentation" class="mb-12" aria-labelledby="methodology-documentation-heading">
  <h2
    id="methodology-documentation-heading"
    class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4"
  >
    5. Methodology documentation <span class="text-base font-normal muted-help ml-2">paras 25 and 210(b)</span>
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    The Protocol says every step of an investigation, from finding material to
    reporting, should be documented consistently and clearly (para. 25). Reports should
    describe the research methods, so that others can repeat the work and judge how
    credible the findings are (para. 210(b)).
  </p>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-5">
    Jura Trace is designed with methodological transparency as a first principle. The
    analysis pipeline is fully documented within the application.
  </p>

  <ul class="space-y-3 mb-6">
    <li class="flex gap-3 text-sm text-text-light dark:text-quartz leading-relaxed">
      <span class="text-lapis dark:text-lapis-light mt-0.5 flex-none font-semibold">→</span>
      <span>
        <strong class="text-text-light dark:text-text-dark">Detector reference.</strong>
        The
        <a href="/help/methodology"
           class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:text-lapis-dark dark:hover:text-quartz focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-obsidian motion-safe:transition-colors">
          How analysis works
        </a>
        page, with the Detector reference page, documents the 15 forensic checks: what
        each one measures, how it works, its known false-positive triggers, and the
        modes in which it runs. Three of them (neighbouring pixels, shadow consistency,
        splice boundary) are started by you and inform the investigator's judgement but
        do not contribute to the numeric combined signal score. DCT and Fourier run in
        Deep mode and are shown without changing the score.
      </span>
    </li>
    <li class="flex gap-3 text-sm text-text-light dark:text-quartz leading-relaxed">
      <span class="text-lapis dark:text-lapis-light mt-0.5 flex-none font-semibold">→</span>
      <div>
        <strong class="text-text-light dark:text-text-dark">Combined signal score formula.</strong>
        The score has five parts, set out on the
        <a href="/help/methodology" class="text-lapis dark:text-lapis-light underline">methodology page</a>:
        <ul class="list-disc pl-5 mt-2 space-y-1">
          <li>Forensic signals: the main part, taken from the worst result across the pixel-level detectors.</li>
          <li>Camera metadata (EXIF): supporting evidence only, at no more than 20% weight, because EXIF is easy to edit.</li>
          <li>Content Credentials adjustment: +0.10 for valid credentials from a signer on a C2PA trust list, and -0.25 for credentials that declare AI.</li>
          <li>Composite cap: the score is capped at 0.55 when the two regional detectors agree.</li>
          <li>AI ceiling: the score is capped at 0.25, 0.35, 0.45 or 0.55, depending on the AI check's reading and confidence.</li>
        </ul>
        <span class="block mt-2">The full algorithm is published under AGPL-3.0, so anyone can
        read it in the source. Nothing in the scoring is hidden.</span>
      </div>
    </li>
    <li class="flex gap-3 text-sm text-text-light dark:text-quartz leading-relaxed">
      <span class="text-lapis dark:text-lapis-light mt-0.5 flex-none font-semibold">→</span>
      <span>
        <strong class="text-text-light dark:text-text-dark">Threshold transparency.</strong>
        The AI classifier's thresholds are published: a score above 0.66 gives Synthetic;
        0.25 to 0.66 gives Inconclusive; below 0.25 gives Looks like a camera photo. Analysts can quote
        these thresholds when explaining findings to a legal team.
      </span>
    </li>
    <li class="flex gap-3 text-sm text-text-light dark:text-quartz leading-relaxed">
      <span class="text-lapis dark:text-lapis-light mt-0.5 flex-none font-semibold">→</span>
      <span>
        <strong class="text-text-light dark:text-text-dark">Pipeline version recording.</strong>
        Every PDF trust report includes the Jura Trace version number at the time of
        analysis. This allows a reviewer to identify precisely which detector versions
        and model weights were used, and to reproduce the analysis if required.
      </span>
    </li>
  </ul>

  <!-- Callout: link to methodology -->
  <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-4">
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
      When submitting findings to legal proceedings, include a printed copy of the
      <a href="/help/methodology"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:text-lapis-dark dark:hover:text-quartz focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-obsidian motion-safe:transition-colors">
        How analysis works
      </a>
      page alongside the PDF trust report. This gives reviewers a plain-language
      explanation of every signal that contributed to the verdict.
    </p>
  </div>
</section>

<!-- ══════════════════════════════════════════════════════════════════
     6. Analyst Accountability
     ══════════════════════════════════════════════════════════════════ -->
<section id="analyst-accountability" class="mb-12" aria-labelledby="analyst-accountability-heading">
  <h2
    id="analyst-accountability-heading"
    class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4"
  >
    6. Analyst accountability <span class="text-base font-normal muted-help ml-2">paras 25, 30 and 210(e)</span>
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    Accountability is the Protocol's first professional principle. Investigators should
    keep records of their activities and expect their methods to be questioned, including
    as a witness at trial (para. 25). Conclusions should not be exaggerated or overstated
    (para. 30), and reports should set out any gaps or uncertainties in the data or the
    analysis (para. 210(e)).
  </p>

  <div class="space-y-5 mb-6">

    <div>
      <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-2">
        Analyst declaration in PDF exports
      </h3>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
        Every PDF trust report can include an optional analyst declaration block. This
        records the analyst's name, organisation, case reference number, and the date of
        analysis. The declaration can serve as a signed statement of the investigator's
        identity and the context in which the analysis was conducted.
      </p>
    </div>

    <div>
      <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-2">
        A pipeline designed to be repeatable
      </h3>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
        Given the same file, mode and version of Jura Trace, the pipeline is designed to
        give the same result, so a reviewer can re-run it and compare.
      </p>
    </div>

    <div>
      <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-2">
        Result levels, not a yes or no
      </h3>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
        Jura Trace deliberately avoids a simple yes or no answer. The result levels
        (High Trust, Uncertain, Low Trust, Inconclusive) reflect the Protocol's principle
        that findings should not overstate what the evidence supports. An inconclusive AI
        result is common for real-world photos. Treat it as a signal for further
        investigation, not as a determination.
      </p>
    </div>

  </div>
</section>

<!-- ══════════════════════════════════════════════════════════════════
     7. Privacy and Security
     ══════════════════════════════════════════════════════════════════ -->
<section id="privacy-and-security" class="mb-12" aria-labelledby="privacy-and-security-heading">
  <h2
    id="privacy-and-security-heading"
    class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4"
  >
    7. Privacy and security <span class="text-base font-normal muted-help ml-2">chapter IV; paras 61 to 63</span>
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    The Protocol gives a whole chapter to security (chapter IV). Investigators should
    understand the basics of cybersecurity and risk management, identify what needs
    protecting, and assess threats, risks and weak points (para. 69). They should also
    respect the right to privacy and the protection of personal data (paras 61 to 63).
  </p>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-5">
    Jura Trace's local-first design was made with these contexts in mind. It is a desktop
    application that needs no internet connection, no user account and no cloud service
    to analyse files.
  </p>

  <ul class="space-y-3 mb-6">
    <li class="flex gap-3 text-sm text-text-light dark:text-quartz leading-relaxed">
      <span class="text-lapis dark:text-lapis-light mt-0.5 flex-none font-semibold">→</span>
      <span>
        <strong class="text-text-light dark:text-text-dark">Analysis stays on the device.</strong>
        All forensic analysis (including the AI check) runs on the analyst's machine. No
        file data, metadata or results are sent anywhere during analysis. The optional
        online features are listed in the note below.
      </span>
    </li>
    <li class="flex gap-3 text-sm text-text-light dark:text-quartz leading-relaxed">
      <span class="text-lapis dark:text-lapis-light mt-0.5 flex-none font-semibold">→</span>
      <span>
        <strong class="text-text-light dark:text-text-dark">No user accounts or telemetry.</strong>
        Jura Trace does not require registration, does not collect usage analytics, and
        does not report any operational data to Jura Labs or anyone else.
      </span>
    </li>
    <li class="flex gap-3 text-sm text-text-light dark:text-quartz leading-relaxed">
      <span class="text-lapis dark:text-lapis-light mt-0.5 flex-none font-semibold">→</span>
      <span>
        <strong class="text-text-light dark:text-text-dark">Air-gapped operation supported.</strong>
        Jura Trace can operate on a machine with no network connectivity. The
        core analysis pipeline needs no external model or service.
      </span>
    </li>
    <li class="flex gap-3 text-sm text-text-light dark:text-quartz leading-relaxed">
      <span class="text-lapis dark:text-lapis-light mt-0.5 flex-none font-semibold">→</span>
      <span>
        <strong class="text-text-light dark:text-text-dark">Analysis Engine authentication.</strong>
        The Analysis Engine binds exclusively to the 127.0.0.1 loopback interface (on a
        local port chosen at startup) and requires an API key for all requests.
      </span>
    </li>
  </ul>

  <!-- Callout: URL verification caution -->
  <div
    class="rounded border border-border-light dark:border-border-dark bg-white dark:bg-graphite px-4 py-3 text-sm text-text-light dark:text-quartz leading-relaxed"
    role="note"
  >
    <span class="font-medium text-text-light dark:text-quartz">Note on online features: </span>
    URL checks download a remote file, and reverse image search sends the image to Google.
    If your security policy forbids outbound requests, use neither and set Network access
    to Standard.
  </div>
</section>

<!-- ══════════════════════════════════════════════════════════════════
     8. Preservation of Original Evidence
     ══════════════════════════════════════════════════════════════════ -->
<section id="preservation-of-evidence" class="mb-12" aria-labelledby="preservation-of-evidence-heading">
  <h2
    id="preservation-of-evidence-heading"
    class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4"
  >
    8. Preservation of original evidence <span class="text-base font-normal muted-help ml-2">paras 168 and 169</span>
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    The Protocol says a collected item should be kept in its original form as an
    evidentiary copy that is not altered (para. 168). Analysis should be done on a
    separate working copy, so the original is handled as little as possible, and any
    change to the item, including making copies, should be documented (para. 169).
  </p>

  <ul class="space-y-3 mb-6">
    <li class="flex gap-2 text-sm">
      <span class="text-flint-dark dark:text-flint-light flex-none mt-0.5">✓</span>
      <span class="muted-help leading-relaxed">
        <strong class="text-text-light dark:text-text-dark">Checking never modifies the source file.</strong>
        Jura Trace only reads the file. The checks work on the bytes it has read,
        and the file on disk is not changed, renamed or moved.
      </span>
    </li>
    <li class="flex gap-2 text-sm">
      <span class="text-flint-dark dark:text-flint-light flex-none mt-0.5">✓</span>
      <span class="muted-help leading-relaxed">
        <strong class="text-text-light dark:text-text-dark">Signing creates a new file.</strong>
        When you add Content Credentials to a file, Jura Trace writes a new file
        alongside the original, appending <span class="font-mono text-xs bg-graphite/60 dark:bg-graphite-light/20 px-1 py-0.5 rounded">_c2pa</span>
        to the filename. The original remains unmodified.
      </span>
    </li>
    <li class="flex gap-2 text-sm">
      <span class="text-flint-dark dark:text-flint-light flex-none mt-0.5">✓</span>
      <span class="muted-help leading-relaxed">
        <strong class="text-text-light dark:text-text-dark">Existing metadata is preserved during signing.</strong>
        Signing preserves all existing IPTC, XMP, and EXIF metadata
        fields in the signed copy. No pre-existing provenance information is stripped
        or overwritten. The one exception is your choice: the signing panel can leave the
        location and camera serial number out of the signed copy, for sharing. Leave it off
        for the evidence copy; the original keeps everything either way.
      </span>
    </li>
  </ul>

  <!-- Callout: storage advice -->
  <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-4">
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
      <strong class="text-text-light dark:text-text-dark">Storage recommendation.</strong>
      Store original evidence files in a write-protected location (a read-only volume or
      a locked folder) before importing them into Jura Trace. This protects originals
      from changes, independent of Jura Trace's own
      non-destructive design.
    </p>
  </div>

  <!-- Callout: material from the eyeWitness app (v1.3.0, Paul 6 Dec 2026) -->
  <div id="eyewitness-material" class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-4 mt-4">
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-2">
      <strong class="text-text-light dark:text-text-dark">Material from the eyeWitness to Atrocities app.</strong>
      The eyeWitness app keeps the original footage and its capture details encrypted, and
      sends them to eyeWitness's own secure storage. What a user can share from the app is
      a copy without that metadata. Jura Trace cannot read or check eyeWitness's own record
      of a file, and a shared copy carries nothing that ties it back to that record.
    </p>
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
      If a file came from the eyeWitness app, the original and its record are held by
      eyeWitness. Ask the person who sent it, or contact eyeWitness's investigations team
      through
      <a href="https://www.eyewitness.global/connect.html" target="_blank" rel="noopener noreferrer"
         class="text-lapis dark:text-lapis-light underline hover:no-underline">eyewitness.global</a>,
      rather than relying on the copy you have. A Jura Trace result on the shared copy
      describes that copy only.
    </p>
  </div>
</section>

<!-- ══════════════════════════════════════════════════════════════════
     9. Recommended Workflow
     ══════════════════════════════════════════════════════════════════ -->
<section id="recommended-workflow" class="mb-12" aria-labelledby="recommended-workflow-heading">
  <h2
    id="recommended-workflow-heading"
    class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4"
  >
    9. Recommended workflow for human rights documentation
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-6">
    The following workflow applies the Berkeley Protocol's principles to a typical Jura
    Trace investigation. These steps help you keep a consistent record; your legal team
    decides whether it meets the court's rules.
  </p>

  <ol class="space-y-4 mb-8">

    <li class="flex gap-3 text-sm text-text-light dark:text-quartz leading-relaxed">
      <span class="flex-none w-6 h-6 rounded-full bg-lapis/10 dark:bg-lapis/15
                   text-lapis dark:text-lapis-light text-xs font-semibold
                   flex items-center justify-center mt-0.5">1</span>
      <span>
        <strong class="text-text-light dark:text-text-dark">Import evidence files into Jura Trace.</strong>
        Use the Protect page to import files. Importing registers each file in the local
        database, generates a perceptual fingerprint, and creates the first activity log
        entry, establishing the start of the chain of custody.
      </span>
    </li>

    <li class="flex gap-3 text-sm text-text-light dark:text-quartz leading-relaxed">
      <span class="flex-none w-6 h-6 rounded-full bg-lapis/10 dark:bg-lapis/15
                   text-lapis dark:text-lapis-light text-xs font-semibold
                   flex items-center justify-center mt-0.5">2</span>
      <span>
        <strong class="text-text-light dark:text-text-dark">Add Content Credentials.</strong>
        Sign each file. This creates a cryptographic
        record of the signer name you set and the time of signing. The
        signed copy is written alongside the original.
      </span>
    </li>


    <li class="flex gap-3 text-sm text-text-light dark:text-quartz leading-relaxed">
      <span class="flex-none w-6 h-6 rounded-full bg-lapis/10 dark:bg-lapis/15
                   text-lapis dark:text-lapis-light text-xs font-semibold
                   flex items-center justify-center mt-0.5">3</span>
      <span>
        <strong class="text-text-light dark:text-text-dark">Run the check in Deep mode.</strong>
        Check each file in Deep mode, which adds the regional detectors (regional ELA,
        colour temperature). Quick mode suits first triage. The results are recorded in
        the activity log.
      </span>
    </li>

    <li class="flex gap-3 text-sm text-text-light dark:text-quartz leading-relaxed">
      <span class="flex-none w-6 h-6 rounded-full bg-lapis/10 dark:bg-lapis/15
                   text-lapis dark:text-lapis-light text-xs font-semibold
                   flex items-center justify-center mt-0.5">4</span>
      <span>
        <strong class="text-text-light dark:text-text-dark">Export a PDF trust report with analyst declaration.</strong>
        Generate a PDF from the results panel. Optionally complete the analyst declaration
        fields (name, organisation, case reference, and date). The PDF includes the full
        analysis record: verdict, combined signal score, all detector findings, metadata, and
        pipeline version.
      </span>
    </li>

    <li class="flex gap-3 text-sm text-text-light dark:text-quartz leading-relaxed">
      <span class="flex-none w-6 h-6 rounded-full bg-lapis/10 dark:bg-lapis/15
                   text-lapis dark:text-lapis-light text-xs font-semibold
                   flex items-center justify-center mt-0.5">5</span>
      <span>
        <strong class="text-text-light dark:text-text-dark">Export a ZIP case file.</strong>
        Use the ZIP export to bundle the heatmaps, the machine-readable result and the
        method notes. Keep the original file and PDF beside it.
      </span>
    </li>


  </ol>

  <!-- Callout: methodology page -->
  <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-4">
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
      Include a printed copy of the
      <a href="/help/methodology"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:text-lapis-dark dark:hover:text-quartz focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-obsidian motion-safe:transition-colors">
        How analysis works
      </a>
      page with every legal submission. It gives the reviewing authority a complete,
      plain-language account of the tools and methods used, directly addressing the
      Berkeley Protocol's methodology documentation requirement.
    </p>
  </div>
</section>

<!-- ══════════════════════════════════════════════════════════════════
     10. Important Disclaimer
     ══════════════════════════════════════════════════════════════════ -->
<section id="disclaimer" class="mb-12" aria-labelledby="disclaimer-heading">
  <h2
    id="disclaimer-heading"
    class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4"
  >
    10. Important disclaimer
  </h2>

  <div
    class="rounded border border-border-light dark:border-border-dark bg-white dark:bg-graphite px-4 py-4 text-sm text-text-light dark:text-quartz leading-relaxed"
    role="note"
  >
    <p class="mb-3">
      Jura Trace does not claim formal certification against the Berkeley Protocol on
      Digital Open Source Investigations. This page maps Jura Trace's design principles
      and technical capabilities to the Protocol's requirements, and is provided to
      support organisations conducting their own compliance assessments.
    </p>
    <p class="mb-3">
      The Berkeley Protocol is a methodological framework, not a certification scheme.
      Alignment with its principles is assessed by the organisations and legal bodies
      that use it, not by the developers of tools referenced in that work. Jura Labs CIC
      makes no legal representation that use of Jura Trace is sufficient, in itself, to
      satisfy any court, tribunal, or UN mechanism's evidentiary requirements.
    </p>
    <p>
      Organisations using Jura Trace for human rights documentation should
      check independently that the tool meets their specific evidentiary and
      operational requirements, consult their legal counsel, and consider the Protocol
      alongside other relevant frameworks and institutional guidelines.
    </p>
  </div>
</section>

<!-- ── Next steps ─────────────────────────────────────────────────── -->
<div class="earth-line mb-8" role="separator" aria-hidden="true"></div>

<section aria-label="Related pages" class="mb-4">
  <h2 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-3">
    Related pages
  </h2>
  <ul class="space-y-2 text-sm">
    <li>
      <a href="/help/methodology"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        How analysis works
      </a>
      <span class="muted-help">: full documentation of the 15 forensic checks, the combined signal score formula, and known limitations</span>
    </li>
    <li>
      <a href="/help/verify"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        Checking a file
      </a>
      <span class="muted-help">: step-by-step guide to submitting files for a check and reading the results</span>
    </li>
    <li>
      <a href="/help/protect"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        Protecting your content
      </a>
      <span class="muted-help">: signing and batch protection workflows</span>
    </li>
  </ul>
</section>
