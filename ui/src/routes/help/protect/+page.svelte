<script lang="ts">
  import PageHeader from '$lib/components/ui/PageHeader.svelte';
  // No reactive state needed — this is a static help page.
  // Section IDs are used for deep linking from contextual help buttons.
</script>

<!-- Signing-mode notice — Jura Trace is C2PA Validator-Conformant on the
     receive side (recordId 019d8d83-..., awarded 2026-05-06, spec 2.2).
     Generator-track conformance for the signing path is a separate
     workstream under evaluation for a future release. v1.0 signs in
     Local Signing mode (per-install Bedrock CA) only. -->
<div
  role="note"
  class="rounded-lg border border-flint/30 bg-flint/10 dark:bg-flint/5 px-4 py-3 text-sm text-text-light dark:text-quartz leading-relaxed mb-6"
>
  <strong class="font-semibold">Local Signing.</strong>
  Jura Trace signs with a certificate made on this computer. Other tools will show
  the signer as 'untrusted' because it is not on the C2PA trust list. The file
  itself is fine.
</div>

<!-- ── Page header ────────────────────────────────────────────────── -->
<PageHeader title="Protecting your content" description="Protect adds Content Credentials to a copy of your file. They record who signed it and when, and show if it changes later. Many platforms remove them on upload." />

<!-- Earth-line divider -->
<div class="earth-line mb-8" role="separator" aria-hidden="true"></div>

<!-- ── Table of contents ───────────────────────────────────────────── -->
<nav aria-label="Page contents" class="mb-10">
  <p class="text-xs section-label mb-3">
    On this page
  </p>
  <ol class="space-y-1 text-sm">
    <li>
      <a href="#what-protect-does"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        1. What Protect does
      </a>
    </li>
    <li>
      <a href="#c2pa-signing"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        2. Content Credentials
      </a>
    </li>
    <li>
      <a href="#watermarking"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        3. Invisible watermark
      </a>
    </li>
    <li>
      <a href="#asset-management"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        4. Your library
      </a>
    </li>
    <li>
      <a href="#best-practices"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        5. Best practices
      </a>
    </li>
  </ol>
</nav>

<!-- ══════════════════════════════════════════════════════════════════
     1. What Protect Does
     ══════════════════════════════════════════════════════════════════ -->
<section id="what-protect-does" class="mb-12">
  <h2 class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    1. What Protect does
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    Protect adds Content Credentials to a copy of your picture, and an invisible watermark if
    you choose. They record who signed it, when, how you say you made it and what you allow,
    and show if the file changes after signing. They do not settle who made it. You import a
    picture, and Jura Trace adds one or both of these:
  </p>

  <ul class="space-y-3 mb-6">
    <li class="flex gap-3 text-sm text-text-light dark:text-quartz leading-relaxed">
      <span class="text-lapis dark:text-lapis-light mt-0.5 flex-none font-semibold">→</span>
      <span>
        <strong class="text-text-light dark:text-text-dark font-semibold">Content Credentials:</strong>
        a signed record inside the file, made under the open C2PA standard. It records who
        signed it and what they declared, when, and a hash of the content.
      </span>
    </li>
    <li class="flex gap-3 text-sm text-text-light dark:text-quartz leading-relaxed">
      <span class="text-lapis dark:text-lapis-light mt-0.5 flex-none font-semibold">→</span>
      <span>
        <strong class="text-text-light dark:text-text-dark font-semibold">Invisible watermark (images, optional):</strong>
        a random ID hidden in the pixels of a new copy of the picture. It carries no
        name. You choose it file by file. See
        <a href="#watermarking" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline">Invisible watermark</a>.
      </span>
    </li>
  </ul>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    Alongside protection, the Protect page catalogues every imported asset in your local
    database. This catalogue records the file path, content type, perceptual fingerprints,
    and protection status, giving you a full registry of your collection without sending
    any data externally.
  </p>

  <!-- Callout: local-first -->
  <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-4">
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
      <strong class="text-text-light dark:text-text-dark">Signing happens on this computer.</strong>
      The file you sign stays on your device. The one network call when you sign is an optional
      trusted timestamp, which sends a hash of the signature to DigiCert's timestamp service,
      never the file.
    </p>
  </div>

  <div id="timestamp-limits" class="scroll-mt-24 mt-4 bg-white dark:bg-graphite rounded-lg border border-amber/30 p-4">
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-2">
      <strong class="text-text-light dark:text-text-dark">What the timestamp does not do yet.</strong>
    </p>
    <ul class="list-disc pl-5 space-y-1 text-sm text-text-light dark:text-quartz leading-relaxed">
      <li>The request goes to DigiCert over plain HTTP, not HTTPS, as is usual for timestamp services. The reply is signed, so it cannot be altered unnoticed, but anyone watching the network, such as a Wi-Fi operator, an employer or an internet provider, can see that this computer signed something and when. They cannot see what was signed. If that matters, sign without a timestamp, or sign on a network you trust.</li>
      <li>DigiCert's general timestamp service is not on the C2PA list of trusted timestamp services. Jura Trace shows the time, but other C2PA tools may show it as untrusted, and may not rely on it once your signing certificate expires.</li>
      <li>Your signing certificate is made on this computer and is not on the C2PA trust list either, so other tools show the signer as unknown in any case. Jura Labs is working towards a trust-listed signing certificate and a listed timestamp service in a later version.</li>
    </ul>
  </div>

  <!-- v1.3.0: which files can be signed, watermarked, fingerprinted or checked. -->
  <h3 id="file-types" class="scroll-mt-24 text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mt-8 mb-3">
    Which files you can protect
  </h3>
  <div class="overflow-x-auto mb-3">
    <table class="w-full text-sm border-collapse">
      <thead>
        <tr class="border-b border-border-light dark:border-border-dark">
          <th scope="col" class="text-left py-2 pr-4 text-text-light dark:text-text-dark font-semibold">File type</th>
          <th scope="col" class="text-left py-2 pr-4 text-text-light dark:text-text-dark font-semibold">Sign</th>
          <th scope="col" class="text-left py-2 pr-4 text-text-light dark:text-text-dark font-semibold">Watermark</th>
          <th scope="col" class="text-left py-2 pr-4 text-text-light dark:text-text-dark font-semibold">Fingerprint</th>
          <th scope="col" class="text-left py-2 text-text-light dark:text-text-dark font-semibold">Check</th>
        </tr>
      </thead>
      <tbody class="text-text-light dark:text-quartz">
        <tr class="border-b border-border-light/50 dark:border-border-dark/50">
          <th scope="row" class="text-left py-2 pr-4 font-normal">JPEG, PNG, TIFF and WebP</th>
          <td class="py-2 pr-4">Yes</td>
          <td class="py-2 pr-4">Yes</td>
          <td class="py-2 pr-4">Yes</td>
          <td class="py-2">Yes</td>
        </tr>
        <tr class="border-b border-border-light/50 dark:border-border-dark/50">
          <th scope="row" class="text-left py-2 pr-4 font-normal">BMP</th>
          <td class="py-2 pr-4">No</td>
          <td class="py-2 pr-4">Yes</td>
          <td class="py-2 pr-4">Yes</td>
          <td class="py-2">No</td>
        </tr>
        <tr class="border-b border-border-light/50 dark:border-border-dark/50">
          <th scope="row" class="text-left py-2 pr-4 font-normal">HEIC and AVIF</th>
          <td class="py-2 pr-4">No</td>
          <td class="py-2 pr-4">No</td>
          <td class="py-2 pr-4">Yes</td>
          <td class="py-2">Yes</td>
        </tr>
        <tr class="border-b border-border-light/50 dark:border-border-dark/50">
          <th scope="row" class="text-left py-2 pr-4 font-normal">PDF</th>
          <td class="py-2 pr-4">No</td>
          <td class="py-2 pr-4">No</td>
          <td class="py-2 pr-4">No</td>
          <td class="py-2">Yes</td>
        </tr>
        <tr class="border-b border-border-light/50 dark:border-border-dark/50">
          <th scope="row" class="text-left py-2 pr-4 font-normal">Video and audio</th>
          <td class="py-2 pr-4">No</td>
          <td class="py-2 pr-4">No</td>
          <td class="py-2 pr-4">No</td>
          <td class="py-2">No</td>
        </tr>
      </tbody>
    </table>
  </div>
  <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
    Signing follows the formats in Jura Trace's C2PA conformance listing: JPEG, PNG, TIFF and WebP.
    The Analysis Engine reads HEIC and AVIF pictures for their fingerprints, so a fingerprint waits until the engine is running.
    Protect does not take video or audio. The Check page reads Content Credentials in MP4, MOV and M4A files.
  </p>
</section>

<!-- ══════════════════════════════════════════════════════════════════
     2. C2PA Provenance
     ══════════════════════════════════════════════════════════════════ -->
<section id="c2pa-signing" class="mb-12">
  <h2 class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    2. Content Credentials
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    Content Credentials are a signed record inside the file. If the file changes after
    signing, the check fails. Any application that supports the C2PA standard can read and
    check this record, including the Jura Trace Check page and tools at
    <span class="font-mono text-xs bg-graphite/60 dark:bg-graphite-light/20 px-1 py-0.5 rounded">contentcredentials.org</span>.
  </p>

  <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-3">
    How to sign a file
  </h3>

  <ol class="space-y-4 mb-6">
    <li class="flex gap-3 text-sm text-text-light dark:text-quartz leading-relaxed">
      <span class="flex-none w-6 h-6 rounded-full bg-lapis/10 dark:bg-lapis/15 text-lapis dark:text-lapis-light text-xs font-semibold flex items-center justify-center">1</span>
      <span>
        Drop files on the import area of the <strong class="text-text-light dark:text-text-dark">Protect</strong> page,
        or click it to choose files.
      </span>
    </li>
    <li class="flex gap-3 text-sm text-text-light dark:text-quartz leading-relaxed">
      <span class="flex-none w-6 h-6 rounded-full bg-lapis/10 dark:bg-lapis/15 text-lapis dark:text-lapis-light text-xs font-semibold flex items-center justify-center">2</span>
      <span>
        The file appears in your library with its format and protection status.
      </span>
    </li>
    <li class="flex gap-3 text-sm text-text-light dark:text-quartz leading-relaxed">
      <span class="flex-none w-6 h-6 rounded-full bg-lapis/10 dark:bg-lapis/15 text-lapis dark:text-lapis-light text-xs font-semibold flex items-center justify-center">3</span>
      <span>
        Choose <strong class="text-text-light dark:text-text-dark">Sign</strong> beside the file, fill in the panel and choose
        <strong class="text-text-light dark:text-text-dark">Sign</strong> again. To sign several files at once, select them and choose
        <strong class="text-text-light dark:text-text-dark">Add Credentials to Selected</strong>, or <strong class="text-text-light dark:text-text-dark">Add Credentials to All</strong>.
        Jura Trace saves a signed copy beside the original (the source file is never overwritten).
      </span>
    </li>
    <li class="flex gap-3 text-sm text-text-light dark:text-quartz leading-relaxed">
      <span class="flex-none w-6 h-6 rounded-full bg-lapis/10 dark:bg-lapis/15 text-lapis dark:text-lapis-light text-xs font-semibold flex items-center justify-center">4</span>
      <span>
        The asset status updates to <strong class="text-text-light dark:text-text-dark">Signed</strong>,
        and the details of its Content Credentials (claim generator, timestamp and file hash)
        are shown with the file.
      </span>
    </li>
  </ol>

  <div class="text-xs muted-help italic my-2" role="note">
    Visual guide: Protect page with a file selected, the signing panel open, and a signed file showing its Content Credentials.
  </div>

  <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-3 mt-6">
    The five steps at the top of the page
  </h3>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-3">
    Five numbered boxes at the top of the Protect page show where you are: 1. Choose files,
    2. Choose how to sign, 3. Review what the copy will carry, 4. Sign, and 5. Check the
    signed copy. Steps 2 and 3 are there to read. You can sign from the form below at any step.
  </p>
  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-3">
    Once you have done a step at least once, its box shows a tick and a darker border. Signing
    a copy also ticks the steps before it. The ticks are kept when you close Jura Trace. The
    step you are on keeps its blue box. Screen readers hear &ldquo;done&rdquo; after the
    step&rsquo;s name.
  </p>
  <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
    Step 5, <strong class="text-text-light dark:text-text-dark">Check the signed copy</strong>,
    opens the copy on the Check page, with its preview, so you can see its Content Credentials.
  </p>

  <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-3 mt-6">
    What gets embedded
  </h3>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    Content Credentials record the fields below. The Sign panel shows a live
    preview of these values before you sign each file.
  </p>

  <ul class="space-y-2 mb-6 text-sm text-text-light dark:text-quartz leading-relaxed">
    <li class="flex gap-2">
      <span class="text-flint-dark dark:text-flint-light flex-none">✓</span>
      <span><strong class="text-text-light dark:text-text-dark">Claim generator:</strong>
      identifies Jura Trace as the signing application, including the application version
      (sourced from <code class="font-mono text-xs">CARGO_PKG_VERSION</code> at build time).</span>
    </li>
    <li class="flex gap-2">
      <span class="text-flint-dark dark:text-flint-light flex-none">✓</span>
      <span><strong class="text-text-light dark:text-text-dark">Action:</strong>
      either <code class="font-mono text-xs">c2pa.created</code> (you authored the
      content) or <code class="font-mono text-xs">c2pa.published</code> (you are
      re-distributing pre-existing content). The Sign panel asks which applies
      before signing. When you choose <code class="font-mono text-xs">c2pa.published</code>,
      the manifest records <code class="font-mono text-xs">c2pa.opened</code> first,
      pointing at the source file, then <code class="font-mono text-xs">c2pa.published</code>,
      because C2PA requires a manifest's first action to be created or opened.
      Any existing manifest on the source file is preserved as that
      <code class="font-mono text-xs">parentOf</code> ingredient, so the upstream
      creator's signature stays in the provenance chain.</span>
    </li>
    <li class="flex gap-2">
      <span class="text-flint-dark dark:text-flint-light flex-none">✓</span>
      <span><strong class="text-text-light dark:text-text-dark">Licence + copyright:</strong>
      embedded as <code class="font-mono text-xs">stds.schema-org.CreativeWork</code> with
      <code class="font-mono text-xs">creator</code>, <code class="font-mono text-xs">copyrightNotice</code>,
      and a canonical Creative Commons URI when the selected licence has one.</span>
    </li>
    <li class="flex gap-2">
      <span class="text-flint-dark dark:text-flint-light flex-none">✓</span>
      <span><strong class="text-text-light dark:text-text-dark">AI training and data mining:</strong>
      a <code class="font-mono text-xs">cawg.training-mining</code> assertion declares whether
      the four canonical uses (generative training, inference, training, data mining) are
      allowed. Default is "Not allowed" for every licence except CC0, which is a public-domain
      waiver and cannot legally prohibit training.</span>
    </li>
    <li class="flex gap-2">
      <span class="text-flint-dark dark:text-flint-light flex-none">✓</span>
      <span><strong class="text-text-light dark:text-text-dark">How it was made:</strong>
      for <code class="font-mono text-xs">c2pa.created</code>, the Sign panel asks how
      the content was made and writes your answer as the IPTC digital source type:
      a camera or scanner (<code class="font-mono text-xs">digitalCapture</code>),
      people using software (<code class="font-mono text-xs">digitalCreation</code>),
      people with help from AI (<code class="font-mono text-xs">compositeWithTrainedAlgorithmicMedia</code>)
      or made by AI (<code class="font-mono text-xs">trainedAlgorithmicMedia</code>). For the
      two AI answers you can name the tool or model; it is written as the action's
      software agent. Nothing is pre-selected, and this is your statement: Jura Trace
      does not check it. For
      <code class="font-mono text-xs">c2pa.published</code>, no source-type is
      claimed by the publisher because the original capture is described by the
      parent ingredient instead.</span>
    </li>
    <li class="flex gap-2">
      <span class="text-flint-dark dark:text-flint-light flex-none">✓</span>
      <span><strong class="text-text-light dark:text-text-dark">Timestamp:</strong>
      a trusted time from DigiCert, if you allow it, so the signature can still be
      checked after the certificate expires. Other C2PA tools may treat this time as
      untrusted; see
      <a href="#timestamp-limits" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline">what the timestamp does not do yet</a>.</span>
    </li>
    <li class="flex gap-2">
      <span class="text-flint-dark dark:text-flint-light flex-none">✓</span>
      <span><strong class="text-text-light dark:text-text-dark">Content hash:</strong>
      a cryptographic hash of the file's pixel or media data. Any subsequent modification
      to the file will make the hash check fail.</span>
    </li>
  </ul>

  <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-3">
    Supported formats
  </h3>

  <div class="overflow-x-auto mb-4">
    <table class="w-full text-sm border-collapse">
      <thead>
        <tr class="border-b border-border-light dark:border-border-dark">
          <th class="text-left py-2 pr-4 text-text-light dark:text-text-dark font-semibold">Format</th>
          <th class="text-left py-2 pr-4 text-text-light dark:text-text-dark font-semibold">MIME type</th>
          <th class="text-left py-2 text-text-light dark:text-text-dark font-semibold">C2PA support</th>
        </tr>
      </thead>
      <tbody class="muted-help">
        <tr class="border-b border-border-light/50 dark:border-border-dark/50">
          <td class="py-2 pr-4">JPEG</td>
          <td class="py-2 pr-4 font-mono text-xs">image/jpeg</td>
          <td class="py-2 text-flint-dark dark:text-flint-light">✓</td>
        </tr>
        <tr class="border-b border-border-light/50 dark:border-border-dark/50">
          <td class="py-2 pr-4">PNG</td>
          <td class="py-2 pr-4 font-mono text-xs">image/png</td>
          <td class="py-2 text-flint-dark dark:text-flint-light">✓</td>
        </tr>
        <tr class="border-b border-border-light/50 dark:border-border-dark/50">
          <td class="py-2 pr-4">TIFF</td>
          <td class="py-2 pr-4 font-mono text-xs">image/tiff</td>
          <td class="py-2 text-flint-dark dark:text-flint-light">✓</td>
        </tr>
        <tr class="border-b border-border-light/50 dark:border-border-dark/50">
          <td class="py-2 pr-4">WebP</td>
          <td class="py-2 pr-4 font-mono text-xs">image/webp</td>
          <td class="py-2 text-flint-dark dark:text-flint-light">✓</td>
        </tr>
      </tbody>
    </table>
  </div>

  <!-- Callout: tamper evidence -->
  <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-4">
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
      <strong class="text-text-light dark:text-text-dark">Tamper evidence, not tamper prevention.</strong>
      Content Credentials do not prevent a file from being modified. They mean that any
      modification, however small, will cause the content hash to fail when the file is
      later checked. You will see a clear warning on the Check page if the hash does not
      match.
    </p>
  </div>

  <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-3 mt-6">
    Metadata preservation
  </h3>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    When C2PA signing completes, a confirmation panel appears on the Protect page to confirm
    that the original file's metadata was preserved in the signed copy. This matters because
    EXIF data (camera model, capture date, GPS coordinates, colour profile) forms part of
    the provenance record and must not be silently discarded during signing.
  </p>

  <ul class="space-y-3 mb-6 text-sm text-text-light dark:text-quartz leading-relaxed">
    <li class="flex gap-2">
      <span class="text-flint-dark dark:text-flint-light flex-none">✓</span>
      <span>The signed copy is saved alongside the original. <strong class="text-text-light dark:text-text-dark">The source file is never overwritten.</strong></span>
    </li>
    <li class="flex gap-2">
      <span class="text-flint-dark dark:text-flint-light flex-none">✓</span>
      <span>All original EXIF fields are carried through into the signed output file, unless you choose to leave the location and camera serial number out (below).</span>
    </li>
    <li class="flex gap-2">
      <span class="text-flint-dark dark:text-flint-light flex-none">✓</span>
      <span>Both the original and the signed copy remain in your care, neither is sent to any external service.</span>
    </li>
  </ul>

  <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-3 mt-6">
    Leaving out the location and camera serial number
  </h3>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    Many pictures carry where they were taken (GPS) and the serial number of the camera or lens.
    Anyone you share the signed copy with can read them, and they can point to you or to the
    people in the picture. When a picture carries them, the signing panel offers to leave them
    out of the signed copy. The switch is off unless you turn it on, because for evidence work
    the location is often the point.
  </p>

  <ul class="space-y-3 mb-6 text-sm text-text-light dark:text-quartz leading-relaxed">
    <li class="flex gap-2">
      <span class="text-flint-dark dark:text-flint-light flex-none">✓</span>
      <span>Left out: the GPS block, camera and lens serial numbers, the camera owner's name, and the maker note (where camera makers keep their own serial numbers), in EXIF and XMP.</span>
    </li>
    <li class="flex gap-2">
      <span class="text-flint-dark dark:text-flint-light flex-none">✓</span>
      <span>Kept: the pixels, capture date, camera make and model, colour profile and any Content Credentials already in the file.</span>
    </li>
    <li class="flex gap-2">
      <span class="text-flint-dark dark:text-flint-light flex-none">✓</span>
      <span>The Content Credentials record that metadata was removed (<code class="font-mono text-xs">c2pa.edited.metadata</code>). Your original file is not changed and keeps everything.</span>
    </li>
    <li class="flex gap-2">
      <span class="text-flint-dark dark:text-flint-light flex-none">!</span>
      <span>Not covered: place names typed into captions or keywords, the file name, and anything inside Content Credentials the file already had. Read these before you share.</span>
    </li>
  </ul>

  <!-- Callout: archival note -->
  <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-4">
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
      <strong class="text-text-light dark:text-text-dark">Archival workflows.</strong>
      For long-term collections, keep the original unsigned file alongside the signed copy.
      The original is the file as you received it. The signed copy records when it was
      signed and by whom.
    </p>
  </div>
</section>

<!-- ══════════════════════════════════════════════════════════════════
     3. Invisible Watermark (TrustMark-Q, B1 phase 5)
     Survival details live only in WatermarkAbout.svelte, which shows them
     in the app, so this page cannot drift from the watermark test re-run.
     ══════════════════════════════════════════════════════════════════ -->
<section id="watermarking" class="mb-12">
  <h2 class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    3. Invisible watermark
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    Protect can hide an invisible watermark in a picture. Jura Trace uses Adobe's open
    TrustMark method. The watermark is a random ID that carries no name, no organisation and
    no other details. Anyone with the open TrustMark reader can read the ID; the ID itself
    says nothing about who added it.
  </p>

  <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-3">
    How it works
  </h3>

  <ul class="space-y-2 mb-6 text-sm text-text-light dark:text-quartz leading-relaxed">
    <li class="flex gap-2">
      <span class="text-lapis dark:text-lapis-light flex-none font-semibold">→</span>
      <span><strong class="text-text-light dark:text-text-dark">A new copy.</strong>
      The watermark goes into a new copy saved beside the original, which is not changed.
      JPEG stays JPEG; other formats are saved as PNG.</span>
    </li>
    <li class="flex gap-2">
      <span class="text-lapis dark:text-lapis-light flex-none font-semibold">→</span>
      <span><strong class="text-text-light dark:text-text-dark">A local register.</strong>
      This computer's watermark register links the ID to the file and keeps a small
      thumbnail of the marked copy. Nothing is sent anywhere.</span>
    </li>
    <li class="flex gap-2">
      <span class="text-lapis dark:text-lapis-light flex-none font-semibold">→</span>
      <span><strong class="text-text-light dark:text-text-dark">Mark first, then sign.</strong>
      Add the watermark before you add Content Credentials. The credentials then record the
      watermark. A file that already has Content Credentials cannot be watermarked, because
      new pixels would remove them.</span>
    </li>
    <li class="flex gap-2">
      <span class="text-lapis dark:text-lapis-light flex-none font-semibold">→</span>
      <span><strong class="text-text-light dark:text-text-dark">Your choice, file by file.</strong>
      Nothing is marked unless you ask. Leave the watermark off if a published picture must
      not be traceable to you or to a source.</span>
    </li>
  </ul>

  <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-3">
    What Jura Trace says
  </h3>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    Jura Trace reports a watermark only when it matches the file's own Content Credentials or this
    computer's register. A match never changes the combined signal score. For a register match,
    Jura Trace shows the file beside the register's thumbnail so you can compare them, because
    someone could copy a watermark onto a different picture. Heavy editing, cropping or deliberate removal can take
    a watermark out, so a missing watermark tells you nothing.
  </p>

  <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-4">
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
      <strong class="text-text-light dark:text-text-dark">Back up the database.</strong>
      The register lives in the local database. Without it, a watermark can only be matched
      through the file's own Content Credentials.
    </p>
  </div>
</section>

<!-- ══════════════════════════════════════════════════════════════════
     4. Asset Management
     ══════════════════════════════════════════════════════════════════ -->
<section id="asset-management" class="mb-12">
  <h2 class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    4. Your library
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    Every file you import into the Protect page is catalogued in the local SQLite database.
    This library is your record of protected assets.
  </p>

  <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-3">
    What gets recorded
  </h3>

  <ul class="space-y-2 mb-6 text-sm text-text-light dark:text-quartz leading-relaxed">
    <li class="flex gap-2">
      <span class="text-lapis dark:text-lapis-light flex-none font-semibold">→</span>
      <span><strong class="text-text-light dark:text-text-dark">File path and name:</strong>
      the location of the asset on your device at the time of import.</span>
    </li>
    <li class="flex gap-2">
      <span class="text-lapis dark:text-lapis-light flex-none font-semibold">→</span>
      <span><strong class="text-text-light dark:text-text-dark">Content type:</strong>
      detected from the file's magic bytes (not just the extension), so the format is
      always accurate.</span>
    </li>
    <li class="flex gap-2">
      <span class="text-lapis dark:text-lapis-light flex-none font-semibold">→</span>
      <span><strong class="text-text-light dark:text-text-dark">Perceptual fingerprints:</strong>
      three hash values are computed: aHash (average hash), dHash (difference hash), and
      pHash (perceptual hash). These fingerprints let Jura Trace identify near-duplicate
      or modified copies of an asset during a check.</span>
    </li>
    <li class="flex gap-2">
      <span class="text-lapis dark:text-lapis-light flex-none font-semibold">→</span>
      <span><strong class="text-text-light dark:text-text-dark">Protection status:</strong>
      whether the asset has Content Credentials or a watermark, and the date of the
      operation.</span>
    </li>
  </ul>

  <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-3">
    Filtering and browsing
  </h3>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    Use the filters above the list to show one file type or one status (signed, or
    fingerprinted and not signed).
  </p>
</section>

<!-- ══════════════════════════════════════════════════════════════════
     5. Best Practices
     ══════════════════════════════════════════════════════════════════ -->
<section id="best-practices" class="mb-12">
  <h2 class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    5. Best practices
  </h2>

  <ul class="space-y-4 text-sm text-text-light dark:text-quartz leading-relaxed">
    <li class="flex gap-3">
      <span class="text-lapis dark:text-lapis-light flex-none font-semibold mt-0.5">→</span>
      <span>
        <strong class="text-text-light dark:text-text-dark">Watermark first, then sign.</strong>
        If you want a watermark, add it before Content Credentials, then sign the marked copy.
        Signing first rules the watermark out for that file.
      </span>
    </li>
    <li class="flex gap-3">
      <span class="text-lapis dark:text-lapis-light flex-none font-semibold mt-0.5">→</span>
      <span>
        <strong class="text-text-light dark:text-text-dark">Sign before you publish.</strong>
        Add Content Credentials to the final version of a file before it is distributed.
        If you sign a file and then edit it, the content hash will no longer match, so you
        will need to sign again after any edits.
      </span>
    </li>
    <li class="flex gap-3">
      <span class="text-lapis dark:text-lapis-light flex-none font-semibold mt-0.5">→</span>
      <span>
        <strong class="text-text-light dark:text-text-dark">Back up your database.</strong>
        The local database contains your complete asset registry and signing records.
        If you lose the database, you will still have the protected files, but the
        catalogue itself will be gone. Schedule regular backups of the database file
        to a separate location.
      </span>
    </li>
    <li class="flex gap-3">
      <span class="text-lapis dark:text-lapis-light flex-none font-semibold mt-0.5">→</span>
      <span>
        <strong class="text-text-light dark:text-text-dark">Configure the database location for institutional deployments.</strong>
        If you are deploying Jura Trace across multiple workstations sharing a network drive,
        set a shared database path in the Settings page. This ensures all workstations
        reference the same catalogue. See
        <a href="/help/settings#database" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline">
          Settings: Database location
        </a> for details.
      </span>
    </li>
  </ul>
</section>

<!-- ── Next steps ─────────────────────────────────────────────────── -->
<div class="earth-line mb-8" role="separator" aria-hidden="true"></div>

<section aria-label="Next steps" class="mb-4">
  <h2 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-3">
    Next steps
  </h2>
  <ul class="space-y-2 text-sm">
    <li>
      <a href="/help/verify"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        Checking a file
      </a>
      <span class="muted-help">: run forensic analysis on a file and read the combined signal score</span>
    </li>
    <li>
      <a href="/help/methodology"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        How analysis works
      </a>
      <span class="muted-help">: understand the detection methodology behind every signal</span>
    </li>
    <li>
      <a href="/help/settings"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        Settings
      </a>
      <span class="muted-help">: configure database location, network access and signing</span>
    </li>
  </ul>
</section>
