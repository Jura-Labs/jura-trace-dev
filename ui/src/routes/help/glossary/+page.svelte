<script lang="ts">
  import PageHeader from '$lib/components/ui/PageHeader.svelte';
  import { onMount } from 'svelte';

  // Letters that have at least one entry — used to render the jump bar.
  const activeLetters = new Set(['A', 'C', 'D', 'E', 'F', 'G', 'I', 'J', 'L', 'M', 'N', 'P', 'Q', 'R', 'S', 'T', 'V', 'W']);

  // All 26 letters rendered in the bar; inactive ones are dimmed and non-interactive.
  const alphabet = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ'.split('');

  // Smooth-scroll to a letter section anchor.
  // scrollIntoView with smooth behaviour is used for compatibility with Tauri's WebView.
  function scrollToLetter(letterId: string) {
    const el = document.getElementById(letterId);
    if (el) {
      el.scrollIntoView({ behavior: 'smooth', block: 'start' });
    }
  }
</script>

<!-- Page header -->
<PageHeader title="Glossary" description="Technical terms used throughout Jura Trace, explained in plain language." />

<div class="earth-line mb-6" role="separator" aria-hidden="true"></div>

<!--
  Alphabet jump bar — sticky, only active letters are interactive.
  Semi-transparent obsidian background lets content scroll underneath
  while keeping the bar legible.
-->
<nav
  aria-label="Jump to letter"
  class="sticky top-0 z-10 -mx-1 px-1 py-2 mb-8
         bg-surface-light/95 dark:bg-obsidian/95
         backdrop-blur-sm
         border-b border-border-light dark:border-border-dark"
>
  <ul
    role="list"
    class="flex flex-wrap gap-x-1 gap-y-1"
    aria-label="Alphabet index"
  >
    {#each alphabet as letter}
      {@const active = activeLetters.has(letter)}
      <li>
        {#if active}
          <button
            type="button"
            onclick={() => scrollToLetter(`letter-${letter}`)}
            class="
              inline-flex items-center justify-center w-7 h-7 rounded
              text-sm font-medium
              text-flint-dark dark:text-flint-light
              hover:text-lapis dark:hover:text-lapis-light
              hover:bg-lapis/5 dark:hover:bg-lapis/10
              motion-safe:transition-colors motion-safe:duration-150
              focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis
              focus-visible:ring-offset-1 focus-visible:ring-offset-white dark:focus-visible:ring-offset-obsidian
            "
            aria-label="Jump to letter {letter}"
          >{letter}</button>
        {:else}
          <button
            type="button"
            disabled
            aria-disabled="true"
            class="inline-flex items-center justify-center w-7 h-7 rounded text-sm
                   text-flint-dark dark:text-flint-light opacity-40 select-none cursor-default"
            aria-label="Letter {letter}, no entries"
          >{letter}</button>
        {/if}
      </li>
    {/each}
  </ul>
</nav>

<!-- Definition list, grouped by first letter -->
<div class="space-y-10">

  <!-- ══════════ A ══════════ -->
  <section aria-labelledby="letter-A">
    <h2
      id="letter-A"
      class="text-2xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4 scroll-mt-16"
    >A</h2>
    <dl class="space-y-5">

      <div>
        <dt
          id="term-sidecar"
          class="font-medium text-base text-text-light dark:text-text-dark scroll-mt-20"
        >Analysis Engine</dt>
        <dd class="mt-1 text-sm text-text-light dark:text-quartz leading-relaxed max-w-prose">
          The forensic analysis service that runs alongside the Jura Trace desktop
          application on a local loopback port chosen at startup. It runs the heavy
          checks: error level analysis, noise analysis, the copy-move check, the AI
          classifier and AI image comparison, JPEG ghost, regional ELA and colour
          temperature, plus the on-demand tools (neighbouring pixels, shadow consistency,
          splice boundary). Jura Trace still opens when the Analysis Engine is not
          running, but forensic checks are skipped and the result is usually Inconclusive.
        </dd>
      </div>

      <div>
        <dt
          id="term-ahash"
          class="font-medium text-base text-text-light dark:text-text-dark scroll-mt-20"
        >aHash <span class="font-normal muted-help">(Average Hash)</span></dt>
        <dd class="mt-1 text-sm text-text-light dark:text-quartz leading-relaxed max-w-prose">
          A perceptual hashing algorithm that reduces an image to an 8×8 greyscale grid and
          compares the average brightness of each cell. Fast to compute and effective for
          near-duplicate detection. Jura Trace computes aHash alongside dHash and pHash to
          build a three-signal fingerprint for every registered asset.
        </dd>
      </div>

      <div>
        <dt
          id="term-api-key"
          class="font-medium text-base text-text-light dark:text-text-dark scroll-mt-20"
        >API key</dt>
        <dd class="mt-1 text-sm text-text-light dark:text-quartz leading-relaxed max-w-prose">
          A key that lets a script or the <code class="font-mono text-xs">jura</code> command
          line use the local
          <a href="#term-rest-api" class="text-lapis dark:text-lapis-light underline decoration-lapis/30 hover:decoration-lapis dark:decoration-lapis-light/30 dark:hover:decoration-lapis-light">REST API</a>.
          Made in Settings, API keys, and shown once, when it is created. Keys start
          with <code class="font-mono text-xs">jt_</code>.
        </dd>
      </div>

      <div>
        <dt
          id="term-authentic"
          class="font-medium text-base text-text-light dark:text-text-dark scroll-mt-20"
        >Looks like a camera photo <span class="font-normal muted-help">(AI check reading)</span></dt>
        <dd class="mt-1 text-sm text-text-light dark:text-quartz leading-relaxed max-w-prose">
          The AI check's own reading when its score is low enough to look like a camera photo.
          It is not the headline result, and it does not mean the content is genuine. It
          means the AI check found no strong signs of AI generation, within the limits of
          current methods.
        </dd>
      </div>

    </dl>
  </section>

  <!-- ══════════ C ══════════ -->
  <section aria-labelledby="letter-C">
    <h2
      id="letter-C"
      class="text-2xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4 scroll-mt-16"
    >C</h2>
    <dl class="space-y-5">

      <div>
        <dt
          id="term-c2pa"
          class="font-medium text-base text-text-light dark:text-text-dark scroll-mt-20"
        >C2PA <span class="font-normal muted-help">(Coalition for Content Provenance and Authenticity)</span></dt>
        <dd class="mt-1 text-sm text-text-light dark:text-quartz leading-relaxed max-w-prose">
          An open technical standard for embedding cryptographic provenance metadata
          (provenance manifests) directly into digital files. Supported by Adobe, Microsoft,
          and major camera manufacturers. C2PA manifests record who created or edited a
          file, when, and with what tools. Jura Trace can both sign assets with new C2PA
          provenance manifests and check the integrity of existing manifests.
        </dd>
      </div>

      <div>
        <dt
          id="term-certificate-authority"
          class="font-medium text-base text-text-light dark:text-text-dark scroll-mt-20"
        >Certificate authority</dt>
        <dd class="mt-1 text-sm text-text-light dark:text-quartz leading-relaxed max-w-prose">
          An organisation that issues the certificates used to sign Content Credentials, and so
          vouches for the signer's name. In
          <a href="#term-local-signing" class="text-lapis dark:text-lapis-light underline decoration-lapis/30 hover:decoration-lapis dark:decoration-lapis-light/30 dark:hover:decoration-lapis-light">Local Signing</a>
          the certificate authority is made on your own computer, so it vouches only for
          that install. Signers whose certificate authority is on the
          <a href="#term-trust-list" class="text-lapis dark:text-lapis-light underline decoration-lapis/30 hover:decoration-lapis dark:decoration-lapis-light/30 dark:hover:decoration-lapis-light">trust list</a>
          are shown as trusted.
        </dd>
      </div>

      <div>
        <dt
          id="term-clip"
          class="font-medium text-base text-text-light dark:text-text-dark scroll-mt-20"
        >CLIP <span class="font-normal muted-help">(Contrastive Language-Image Pre-training)</span></dt>
        <dd class="mt-1 text-sm text-text-light dark:text-quartz leading-relaxed max-w-prose">
          A neural network trained to understand images and text jointly. Jura Trace uses an
          open-source implementation (open_clip ViT-B/32) as one of three image encoders
          feeding the AI image comparison, a classifier trained on labelled real and AI-generated
          images. CLIP also draws the experimental zero-shot label bars, which compare the
          image with fixed text descriptions and do not count towards the score. The image
          encoder ships with the installer, so nothing needs downloading.
        </dd>
      </div>

      <div>
        <dt
          id="term-composite"
          class="font-medium text-base text-text-light dark:text-text-dark scroll-mt-20"
        >Composite</dt>
        <dd class="mt-1 text-sm text-text-light dark:text-quartz leading-relaxed max-w-prose">
          An image created by combining elements from multiple source images. Composite
          detection is the purpose of Jura Trace's two regional detectors, segmented ELA
          and colour temperature, which run in Deep mode. When both flag the same image,
          the combined signal score is capped at 55 whatever the other signals say.
        </dd>
      </div>

      <div>
        <dt
          id="term-c2pa-provenance"
          class="font-medium text-base text-text-light dark:text-text-dark scroll-mt-20"
        >C2PA provenance manifest</dt>
        <dd class="mt-1 text-sm text-text-light dark:text-quartz leading-relaxed max-w-prose">
          The cryptographic provenance metadata embedded in a file under the open
          <a
            href="https://c2pa.org/"
            target="_blank"
            rel="noopener noreferrer"
            class="text-lapis dark:text-lapis-light underline hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded"
          >C2PA (Coalition for Content Provenance and Authenticity)</a>
          standard. A C2PA provenance manifest contains information about the creator,
          creation date, editing tools, and any subsequent modifications. Each
          edit by a C2PA-aware tool adds a signed entry to the file's history. Jura Trace signs with a C2PA
          provenance manifest and checks manifests from other signers including Adobe,
          BBC, Canon, Leica, Microsoft, and Nikon.
          <span class="block mt-2 text-xs muted-help">
            See also:
            <a href="#term-content-credentials" class="text-lapis dark:text-lapis-light underline decoration-lapis/30 hover:decoration-lapis dark:decoration-lapis-light/30 dark:hover:decoration-lapis-light">Content Credentials</a>,
            the name Jura Trace uses for the same record.
          </span>
        </dd>
      </div>

      <div>
        <dt
          id="term-conformant-signing"
          class="font-medium text-base text-text-light dark:text-text-dark scroll-mt-20"
        >Conformant Signing</dt>
        <dd class="mt-1 text-sm text-text-light dark:text-quartz leading-relaxed max-w-prose">
          Signing with a certificate from a certificate authority on the C2PA trust list, so
          other tools show the signer as trusted. It is planned for a later release and is
          not available yet. See
          <a href="/help/bedrock-signing" class="text-lapis dark:text-lapis-light underline decoration-lapis/30 hover:decoration-lapis dark:decoration-lapis-light/30 dark:hover:decoration-lapis-light">Signing modes</a>.
        </dd>
      </div>

      <div>
        <dt
          id="term-content-credentials"
          class="font-medium text-base text-text-light dark:text-text-dark scroll-mt-20"
        >Content Credentials</dt>
        <dd class="mt-1 text-sm text-text-light dark:text-quartz leading-relaxed max-w-prose">
          A signed record inside a file, made under the open C2PA standard. It says who
          signed the file, when, and what they declared about how it was made or changed.
          If the file changes after signing, the check fails. Jura Trace reads Content
          Credentials when you check a file, and adds them to a copy of your file on the
          Protect page. Many platforms remove them on upload, so a missing record says
          nothing about the file.
        </dd>
      </div>

      <div>
        <dt
          id="term-copy-move"
          class="font-medium text-base text-text-light dark:text-text-dark scroll-mt-20"
        >Copy-move detection</dt>
        <dd class="mt-1 text-sm text-text-light dark:text-quartz leading-relaxed max-w-prose">
          A forensic technique that searches for duplicated regions within a single image.
          Clone-stamp tools and copy-paste manipulation leave regions that are identical
          (or near-identical) to other parts of the same image. Jura Trace detects these
          matches and highlights suspected clone regions in a visualisation overlay.
        </dd>
      </div>

    </dl>
  </section>

  <!-- ══════════ D ══════════ -->
  <section aria-labelledby="letter-D">
    <h2
      id="letter-D"
      class="text-2xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4 scroll-mt-16"
    >D</h2>
    <dl class="space-y-5">

      <div>
        <dt
          id="term-deep-mode"
          class="font-medium text-base text-text-light dark:text-text-dark scroll-mt-20"
        >Deep mode</dt>
        <dd class="mt-1 text-sm text-text-light dark:text-quartz leading-relaxed max-w-prose">
          The check depth that runs every automatic check: Quick mode plus
          noise analysis, the copy-move check, JPEG ghost, the regional checks
          (regional ELA and colour temperature), DCT and Fourier. That is 11 image checks
          for a JPEG and 8 for other image formats, because ELA, JPEG ghost and regional
          ELA run on JPEG files only. DCT and Fourier are shown and do not change the
          score. More thorough than Quick mode. Typical analysis time: 30 to 60
          seconds depending on file size.
        </dd>
      </div>

      <div>
        <dt
          id="term-deepfake"
          class="font-medium text-base text-text-light dark:text-text-dark scroll-mt-20"
        >Deepfake</dt>
        <dd class="mt-1 text-sm text-text-light dark:text-quartz leading-relaxed max-w-prose">
          Synthetic or manipulated media created using artificial intelligence. The term
          originally referred to face-swapped video but now broadly covers AI-generated
          images, video, and audio. Jura Trace's AI check combines two trained models (see
          <a href="#term-gbm" class="text-lapis dark:text-lapis-light underline decoration-lapis/30 hover:decoration-lapis dark:decoration-lapis-light/30 dark:hover:decoration-lapis-light">GBM</a>)
          into one score from 0 to 1. The AI check runs on still images only.
        </dd>
      </div>

      <div>
        <dt
          id="term-dhash"
          class="font-medium text-base text-text-light dark:text-text-dark scroll-mt-20"
        >dHash <span class="font-normal muted-help">(Difference Hash)</span></dt>
        <dd class="mt-1 text-sm text-text-light dark:text-quartz leading-relaxed max-w-prose">
          A perceptual hashing algorithm that compares adjacent pixel brightness differences
          rather than absolute values. More sensitive to structural changes (such as
          cropping or content removal) than aHash. Used alongside aHash and pHash in
          Jura Trace's fingerprinting system.
        </dd>
      </div>

    </dl>
  </section>

  <!-- ══════════ E ══════════ -->
  <section aria-labelledby="letter-E">
    <h2
      id="letter-E"
      class="text-2xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4 scroll-mt-16"
    >E</h2>
    <dl class="space-y-5">

      <div>
        <dt
          id="term-ela"
          class="font-medium text-base text-text-light dark:text-text-dark scroll-mt-20"
        >ELA <span class="font-normal muted-help">(Error Level Analysis)</span></dt>
        <dd class="mt-1 text-sm text-text-light dark:text-quartz leading-relaxed max-w-prose">
          A forensic technique that re-compresses an image at a known quality level and
          measures the difference between the re-compressed and original versions. Regions
          with a different compression history (such as content pasted from another source
          image) appear as bright patches in the ELA map because they have not yet reached
          the same error floor as the rest of the image. Jura Trace offers both whole-image
          ELA and segmented ELA for regional analysis. Both run on JPEG files only.
        </dd>
      </div>

      <div>
        <dt
          id="term-exif"
          class="font-medium text-base text-text-light dark:text-text-dark scroll-mt-20"
        >EXIF <span class="font-normal muted-help">(Exchangeable Image File Format)</span></dt>
        <dd class="mt-1 text-sm text-text-light dark:text-quartz leading-relaxed max-w-prose">
          Metadata embedded in image files by cameras and editing software. Includes camera
          make and model, capture date and time, GPS coordinates, resolution, exposure
          settings, and software modification history. Jura Trace evaluates 12 EXIF anomaly
          rules, looking for inconsistencies such as a software timestamp that predates the
          camera's capture timestamp, or GPS coordinates that conflict with other metadata.
        </dd>
      </div>

    </dl>
  </section>

  <!-- ══════════ F ══════════ -->
  <section aria-labelledby="letter-F">
    <h2
      id="letter-F"
      class="text-2xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4 scroll-mt-16"
    >F</h2>
    <dl class="space-y-5">

      <div>
        <dt
          id="term-fingerprint"
          class="font-medium text-base text-text-light dark:text-text-dark scroll-mt-20"
        >Fingerprint</dt>
        <dd class="mt-1 text-sm text-text-light dark:text-quartz leading-relaxed max-w-prose">
          A compact numerical representation of an image's visual content, computed using
          perceptual hashing. See
          <a href="#term-perceptual-hash" class="text-lapis dark:text-lapis-light underline decoration-lapis/30 hover:decoration-lapis dark:decoration-lapis-light/30 dark:hover:decoration-lapis-light">Perceptual hash</a>.
          Jura Trace stores three fingerprint variants (aHash, dHash, pHash) per asset to
          support robust near-duplicate matching even after an asset has been resized,
          compressed, or lightly edited.
        </dd>
      </div>

    </dl>
  </section>

  <!-- ══════════ G ══════════ -->
  <section aria-labelledby="letter-G">
    <h2
      id="letter-G"
      class="text-2xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4 scroll-mt-16"
    >G</h2>
    <dl class="space-y-5">

      <div>
        <dt
          id="term-gbm"
          class="font-medium text-base text-text-light dark:text-text-dark scroll-mt-20"
        >GBM <span class="font-normal muted-help">(Gradient Boosted Machine)</span></dt>
        <dd class="mt-1 text-sm text-text-light dark:text-quartz leading-relaxed max-w-prose">
          The machine learning classifier at the centre of Jura Trace's AI detection
          ensemble. Current version is <strong>GBM v4</strong>, trained on an
          80-feature vector extracted from the forensic signal pipeline using a
          corpus of over 10,000 images (balanced camera photos and AI-generated from 14
          generator families). Achieves a cross-validation AUC-ROC of 0.9868 with
          a false-positive rate on real photographs of 4.54% at a 0.5 threshold, measured on its training images.
          Combined with the AI image comparison (a probe on CLIP, PE-Core and Community Forensics
          features) into an ensemble score. Degrades gracefully: analysis continues with heuristic scoring
          alone if the model file is not present.
        </dd>
      </div>

    </dl>
  </section>

  <!-- ══════════ I ══════════ -->
  <section aria-labelledby="letter-I">
    <h2
      id="letter-I"
      class="text-2xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4 scroll-mt-16"
    >I</h2>
    <dl class="space-y-5">

      <div>
        <dt
          id="term-inconclusive"
          class="font-medium text-base text-text-light dark:text-text-dark scroll-mt-20"
        >Inconclusive <span class="font-normal muted-help">(result and AI check reading)</span></dt>
        <dd class="mt-1 text-sm text-text-light dark:text-quartz leading-relaxed max-w-prose">
          Two separate things. As a result headline, Inconclusive means the main checks
          could not run: neither ELA nor the AI check ran on the image, for example
          because the Analysis Engine was not available, so the score says little. As the
          AI check's own reading, inconclusive
          means its score fell between its two thresholds. That caps
          the combined signal score at 55 and the result cannot be High Trust. Neither means
          manipulation is suspected.
        </dd>
      </div>

      <div>
        <dt
          id="term-interim-trust-list"
          class="font-medium text-base text-text-light dark:text-text-dark scroll-mt-20"
        >Interim Trust List</dt>
        <dd class="mt-1 text-sm text-text-light dark:text-quartz leading-relaxed max-w-prose">
          An older list of accepted Content Credentials signers, kept by the Content
          Authenticity Initiative before the official
          <a href="#term-trust-list" class="text-lapis dark:text-lapis-light underline decoration-lapis/30 hover:decoration-lapis dark:decoration-lapis-light/30 dark:hover:decoration-lapis-light">C2PA trust list</a>
          existed. It closed to new entries in January 2026 but is still needed to check
          credentials signed before then, so Jura Trace ships it alongside the C2PA trust
          list. Signers on either list are trusted, and the credentials panel says which
          list a signer is on.
        </dd>
      </div>

    </dl>
  </section>

  <!-- ══════════ J ══════════ -->
  <section aria-labelledby="letter-J">
    <h2
      id="letter-J"
      class="text-2xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4 scroll-mt-16"
    >J</h2>
    <dl class="space-y-5">

      <div>
        <dt
          id="term-jura-cli"
          class="font-medium text-base text-text-light dark:text-text-dark scroll-mt-20"
        ><code class="font-mono">jura</code> <span class="font-normal muted-help">(command line)</span></dt>
        <dd class="mt-1 text-sm text-text-light dark:text-quartz leading-relaxed max-w-prose">
          A command-line tool included with every installer since v1.2.0.
          <code class="font-mono text-xs">jura verify</code> checks files, folders, patterns
          such as <code class="font-mono text-xs">*.jpg</code>, or a web address,
          <code class="font-mono text-xs">jura sign</code> adds Content Credentials,
          and <code class="font-mono text-xs">jura auth</code> stores an
          <a href="#term-api-key" class="text-lapis dark:text-lapis-light underline decoration-lapis/30 hover:decoration-lapis dark:decoration-lapis-light/30 dark:hover:decoration-lapis-light">API key</a>.
          It talks to the local
          <a href="#term-rest-api" class="text-lapis dark:text-lapis-light underline decoration-lapis/30 hover:decoration-lapis dark:decoration-lapis-light/30 dark:hover:decoration-lapis-light">REST API</a>,
          and its exit codes are designed for scripts.
        </dd>
      </div>

      <div>
        <dt
          id="term-jpeg-ghost"
          class="font-medium text-base text-text-light dark:text-text-dark scroll-mt-20"
        >JPEG ghost</dt>
        <dd class="mt-1 text-sm text-text-light dark:text-quartz leading-relaxed max-w-prose">
          A forensic technique that detects double JPEG compression. When a region from one
          JPEG is pasted into another and the combined image is re-saved, the spliced region
          retains artefacts from its original compression quality level. Comparing the image
          against a sweep of re-compression qualities reveals these hidden strata, like
          reading the compressed layers in rock to identify past events. Runs on JPEG
          files in Deep mode, at half the weight of ELA in the combined signal score, because it
          has not yet been tested against a real-world splice benchmark.
        </dd>
      </div>

    </dl>
  </section>

  <!-- ══════════ L ══════════ -->
  <section aria-labelledby="letter-L">
    <h2
      id="letter-L"
      class="text-2xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4 scroll-mt-16"
    >L</h2>
    <dl class="space-y-5">

      <div>
        <dt
          id="term-lbp"
          class="font-medium text-base text-text-light dark:text-text-dark scroll-mt-20"
        >LBP <span class="font-normal muted-help">(Local Binary Pattern)</span></dt>
        <dd class="mt-1 text-sm text-text-light dark:text-quartz leading-relaxed max-w-prose">
          A texture descriptor that encodes the relationship between each pixel and its
          immediate neighbours as a binary string. Natural photographs have characteristic
          LBP distributions; AI-generated images often produce measurably different ones.
          LBP block variance is one of the three highest-weighted features in Jura Trace's
          GBM classifier.
        </dd>
      </div>

      <div>
        <dt
          id="term-local-signing"
          class="font-medium text-base text-text-light dark:text-text-dark scroll-mt-20"
        >Local Signing <span class="font-normal muted-help">(formerly Sovereign mode)</span></dt>
        <dd class="mt-1 text-sm text-text-light dark:text-quartz leading-relaxed max-w-prose">
          How Jura Trace signs files today. On first use it makes its own certificate
          authority on your computer and signs with it, with no account and no outside
          service. The signer name is the one you set, and nobody else has checked it. Other
          tools show the signer as untrusted, because the certificate is not on the C2PA
          trust list. The file and its record are still fine. See
          <a href="/help/bedrock-signing" class="text-lapis dark:text-lapis-light underline decoration-lapis/30 hover:decoration-lapis dark:decoration-lapis-light/30 dark:hover:decoration-lapis-light">Signing modes</a>.
        </dd>
      </div>

    </dl>
  </section>

  <!-- ══════════ M ══════════ -->
  <section aria-labelledby="letter-M">
    <h2
      id="letter-M"
      class="text-2xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4 scroll-mt-16"
    >M</h2>
    <dl class="space-y-5">

      <div>
        <dt
          id="term-manifest"
          class="font-medium text-base text-text-light dark:text-text-dark scroll-mt-20"
        >Manifest</dt>
        <dd class="mt-1 text-sm text-text-light dark:text-quartz leading-relaxed max-w-prose">
          In C2PA terminology, the cryptographic record embedded in a file that describes
          its provenance: who created it, when, with what tools, and what edits were made.
          A manifest is cryptographically signed so that any subsequent modification to the
          file invalidates the signature. Jura Trace displays manifest details (including
          the claim generator, signing timestamp, and individual assertions) in the C2PA
          panel on the Check page.
        </dd>
      </div>

    </dl>
  </section>

  <!-- ══════════ N ══════════ -->
  <section aria-labelledby="letter-N">
    <h2
      id="letter-N"
      class="text-2xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4 scroll-mt-16"
    >N</h2>
    <dl class="space-y-5">

      <div>
        <dt
          id="term-network-modes"
          class="font-medium text-base text-text-light dark:text-text-dark scroll-mt-20"
        >Network modes <span class="font-normal muted-help">(Standard and Enhanced)</span></dt>
        <dd class="mt-1 text-sm text-text-light dark:text-quartz leading-relaxed max-w-prose">
          The setting in Settings, Network access. Enhanced, the default, allows the
          automatic update check, weather lookup, scheduled Watched Locations checks,
          reverse image search and fetching Content Credentials that a file keeps
          online. Standard turns these off. In either mode,
          checking for updates by hand and checking a web address still connect out,
          and in Standard mode signing adds a trusted timestamp only if you choose it.
          Analysis itself always runs on your computer.
        </dd>
      </div>

      <div>
        <dt
          id="term-noise-analysis"
          class="font-medium text-base text-text-light dark:text-text-dark scroll-mt-20"
        >Noise analysis</dt>
        <dd class="mt-1 text-sm text-text-light dark:text-quartz leading-relaxed max-w-prose">
          Examination of the random grain pattern in an image, produced by a camera's image
          sensor. Natural photographs have a consistent, spatially uniform noise signature.
          AI-generated images often exhibit unnaturally smooth regions, inconsistent noise
          across the frame, or noise patterns that differ from natural sensor characteristics.
          Jura Trace maps per-block noise variance and flags anomalous blocks in a heatmap
          overlay.
        </dd>
      </div>

      <div>
        <dt
          id="term-npr"
          class="font-medium text-base text-text-light dark:text-text-dark scroll-mt-20"
        >NPR <span class="font-normal muted-help">(Neighbouring Pixel Relationships)</span></dt>
        <dd class="mt-1 text-sm text-text-light dark:text-quartz leading-relaxed max-w-prose">
          A forensic technique that analyses the statistical relationships between adjacent
          pixels. Natural photographs captured through a lens and sensor have characteristic
          NPR patterns: spatial correlations that AI generation tends to disrupt. Jura Trace
          computes horizontal/vertical correlation, differential variance ratio, and
          high-frequency energy ratio to produce a single NPR anomaly score. An on-demand
          investigation tool, run from the result's Signs of editing card; it does not contribute to the combined signal score.
        </dd>
      </div>

    </dl>
  </section>

  <!-- ══════════ P ══════════ -->
  <section aria-labelledby="letter-P">
    <h2
      id="letter-P"
      class="text-2xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4 scroll-mt-16"
    >P</h2>
    <dl class="space-y-5">

      <div>
        <dt
          id="term-pdf-analysis"
          class="font-medium text-base text-text-light dark:text-text-dark scroll-mt-20"
        >PDF analysis</dt>
        <dd class="mt-1 text-sm text-text-light dark:text-quartz leading-relaxed max-w-prose">
          How Jura Trace checks a PDF. It reads the file's structure and recorded history
          (the software that made it, whether it has more than one saved section, signature fields,
          redaction marks) and its Content Credentials, if it has any. The image checks do
          not run. No score is shown: the band comes from the Content Credentials and from
          whether the file names an AI tool as the software that made it, and a file that
          does is put at Low Trust. Jura Trace never changes the file. See
          <a href="/help/verify#document-analysis" class="text-lapis dark:text-lapis-light underline decoration-lapis/30 hover:decoration-lapis dark:decoration-lapis-light/30 dark:hover:decoration-lapis-light">Checking a file</a>.
        </dd>
      </div>

      <div>
        <dt
          id="term-perceptual-hash"
          class="font-medium text-base text-text-light dark:text-text-dark scroll-mt-20"
        >Perceptual hash <span class="font-normal muted-help">(pHash)</span></dt>
        <dd class="mt-1 text-sm text-text-light dark:text-quartz leading-relaxed max-w-prose">
          A fingerprinting technique that creates a compact numerical representation of an
          image's visual content. Unlike cryptographic hashes (where a single changed pixel
          produces a completely different hash), perceptual hashes remain similar when an
          image is resized, compressed, colour-corrected, or lightly edited. Jura Trace
          computes three perceptual hash variants per asset: aHash, dHash, and pHash.
          Comparing hashes between assets enables near-duplicate matching across your
          collection.
        </dd>
      </div>

      <div>
        <dt
          id="term-provenance"
          class="font-medium text-base text-text-light dark:text-text-dark scroll-mt-20"
        >Provenance</dt>
        <dd class="mt-1 text-sm text-text-light dark:text-quartz leading-relaxed max-w-prose">
          The documented history of a piece of content: who created it, how it has been
          modified, and where it has been. In Jura Trace, provenance comes mainly from C2PA
          records, which show changes made in tools that write them.
        </dd>
      </div>

    </dl>
  </section>

  <!-- ══════════ Q ══════════ -->
  <section aria-labelledby="letter-Q">
    <h2
      id="letter-Q"
      class="text-2xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4 scroll-mt-16"
    >Q</h2>
    <dl class="space-y-5">

      <div>
        <dt
          id="term-quick-mode"
          class="font-medium text-base text-text-light dark:text-text-dark scroll-mt-20"
        >Quick mode</dt>
        <dd class="mt-1 text-sm text-text-light dark:text-quartz leading-relaxed max-w-prose">
          The default check depth. Runs 4 image checks: camera metadata, error level
          analysis (JPEG only), the AI classifier and the AI image comparison. It also
          reads Content Credentials and looks for a watermark.
          Typically completes in about 15 seconds. Use Deep mode to add noise analysis,
          the copy-move check, JPEG ghost, the regional checks, DCT and Fourier when
          investigating possible composite images. Not to be confused with Standard network mode (see
          <a href="#term-network-modes" class="text-lapis dark:text-lapis-light underline decoration-lapis/30 hover:decoration-lapis dark:decoration-lapis-light/30 dark:hover:decoration-lapis-light">Network modes</a>).
        </dd>
      </div>

    </dl>
  </section>

  <!-- ══════════ R ══════════ -->
  <section aria-labelledby="letter-R">
    <h2
      id="letter-R"
      class="text-2xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4 scroll-mt-16"
    >R</h2>
    <dl class="space-y-5">

      <div>
        <dt
          id="term-reverse-image-search"
          class="font-medium text-base text-text-light dark:text-text-dark scroll-mt-20"
        >Reverse image search</dt>
        <dd class="mt-1 text-sm text-text-light dark:text-quartz leading-relaxed max-w-prose">
          Looks for other web pages that show the image you are checking, using Google Cloud
          Vision with your own API key. It works only in Enhanced network mode, and Jura
          Trace asks before each search. The image itself is sent to Google. Set it up in
          Settings, Reverse image search.
        </dd>
      </div>

      <div>
        <dt
          id="term-rest-api"
          class="font-medium text-base text-text-light dark:text-text-dark scroll-mt-20"
        >REST API</dt>
        <dd class="mt-1 text-sm text-text-light dark:text-quartz leading-relaxed max-w-prose">
          A web interface that runs on your own computer at
          <code class="font-mono text-xs">127.0.0.1:8300</code>, used by the
          <a href="#term-jura-cli" class="text-lapis dark:text-lapis-light underline decoration-lapis/30 hover:decoration-lapis dark:decoration-lapis-light/30 dark:hover:decoration-lapis-light"><code class="font-mono text-xs">jura</code> command line</a>
          and by your own scripts. It uses the same analysis as the app, needs an
          <a href="#term-api-key" class="text-lapis dark:text-lapis-light underline decoration-lapis/30 hover:decoration-lapis dark:decoration-lapis-light/30 dark:hover:decoration-lapis-light">API key</a>,
          and is not reachable from other machines by default.
          <code class="font-mono text-xs">jura-trace-api</code> runs it without the app
          window.
        </dd>
      </div>

      <div>
        <dt
          id="term-result"
          class="font-medium text-base text-text-light dark:text-text-dark scroll-mt-20"
        ><span id="term-verdict"></span>Result</dt>
        <dd class="mt-1 text-sm text-text-light dark:text-quartz leading-relaxed max-w-prose">
          Two things in Jura Trace. The overall result is shown as a headline with the
          result name and a plain next step: High Trust (70 and above), Uncertain (40 to
          69), Low Trust (below 40) or
          <a href="#term-inconclusive" class="text-lapis dark:text-lapis-light underline decoration-lapis/30 hover:decoration-lapis dark:decoration-lapis-light/30 dark:hover:decoration-lapis-light">Inconclusive</a>
          (when the main checks did not run). A high score
          is shown as Uncertain when the file's own Content Credentials fail, when a
          check that was asked for did not finish, when no positive sign was found, or
          when the AI reading is inconclusive or synthetic, and the result says why.
          Separately, the AI check gives its own
          reading (<a href="#term-authentic" class="text-lapis dark:text-lapis-light underline decoration-lapis/30 hover:decoration-lapis dark:decoration-lapis-light/30 dark:hover:decoration-lapis-light">Looks like a camera photo</a>,
          Inconclusive or
          <a href="#term-synthetic" class="text-lapis dark:text-lapis-light underline decoration-lapis/30 hover:decoration-lapis dark:decoration-lapis-light/30 dark:hover:decoration-lapis-light">Synthetic</a>)
          which feeds into the overall result.
          Consider both together.
        </dd>
      </div>

      <div>
        <dt
          id="term-revocation"
          class="font-medium text-base text-text-light dark:text-text-dark scroll-mt-20"
        >Revocation <span class="font-normal muted-help">(OCSP and CRL)</span></dt>
        <dd class="mt-1 text-sm text-text-light dark:text-quartz leading-relaxed max-w-prose">
          A certificate authority can withdraw (revoke) a signing certificate, and
          publishes that through OCSP (a live status check) or a CRL (a published list).
          Jura Trace never contacts certificate authorities, in either network mode. When a
          credential carries an OCSP response stored at signing, Jura Trace checks it on your
          computer and the result says what it found. Otherwise revocation is not checked, and
          the result says so, as information, not as a warning.
        </dd>
      </div>

    </dl>
  </section>

  <!-- ══════════ S ══════════ -->
  <section aria-labelledby="letter-S">
    <h2
      id="letter-S"
      class="text-2xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4 scroll-mt-16"
    >S</h2>
    <dl class="space-y-5">

      <div>
        <dt
          id="term-segmented-ela"
          class="font-medium text-base text-text-light dark:text-text-dark scroll-mt-20"
        >Segmented ELA</dt>
        <dd class="mt-1 text-sm text-text-light dark:text-quartz leading-relaxed max-w-prose">
          An enhanced version of Error Level Analysis that divides the image into an 8×8
          grid and analyses each region independently. Localised manipulation that a
          whole-image ELA might average out (for example, a small pasted element in a
          scene) becomes visible when the grid approach isolates it. One of the two
          regional detectors that contribute to composite image detection in Deep mode.
          Runs on JPEG files only.
        </dd>
      </div>

      <div>
        <dt
          id="term-shadow-consistency"
          class="font-medium text-base text-text-light dark:text-text-dark scroll-mt-20"
        >Shadow consistency</dt>
        <dd class="mt-1 text-sm text-text-light dark:text-quartz leading-relaxed max-w-prose">
          A forensic technique that analyses light direction across different image regions
          using gradient-weighted calculations. In a genuine photograph, shadows and
          highlights point toward the same light source throughout the frame. Composited
          images often contain elements from different source photographs, so shadows in
          different regions can point in conflicting directions. An on-demand
          investigation tool, run from the result's Signs of editing card; it does not contribute to the combined signal score.
        </dd>
      </div>

      <div>
        <dt
          id="term-signer"
          class="font-medium text-base text-text-light dark:text-text-dark scroll-mt-20"
        ><span id="term-issuer"></span>Signer (and issuer)</dt>
        <dd class="mt-1 text-sm text-text-light dark:text-quartz leading-relaxed max-w-prose">
          The person or organisation whose certificate signed a file's
          <a href="#term-content-credentials" class="text-lapis dark:text-lapis-light underline decoration-lapis/30 hover:decoration-lapis dark:decoration-lapis-light/30 dark:hover:decoration-lapis-light">Content Credentials</a>.
          When the credentials are valid and the signer is on a
          <a href="#term-trust-list" class="text-lapis dark:text-lapis-light underline decoration-lapis/30 hover:decoration-lapis dark:decoration-lapis-light/30 dark:hover:decoration-lapis-light">trust list</a>, the result names
          them under "Issued by". Otherwise it shows the name under "Name in the certificate", because
          anyone can make a certificate with any name in it. A signer on no trust list
          adds nothing to the score.
        </dd>
      </div>

      <div>
        <dt
          id="term-splice-boundary"
          class="font-medium text-base text-text-light dark:text-text-dark scroll-mt-20"
        >Splice boundary</dt>
        <dd class="mt-1 text-sm text-text-light dark:text-quartz leading-relaxed max-w-prose">
          A forensic technique that examines edges within an image for three distinct
          manipulation signals: JPEG compression grid discontinuities, noise level changes
          at boundaries, and feathering artefacts consistent with soft-selection pasting.
          Genuine photographs show smooth, continuous edge characteristics; spliced images
          often have abrupt transitions in one or more of these signals. An on-demand
          investigation tool, run from the result's Signs of editing card; it does not contribute to the combined signal score.
        </dd>
      </div>

      <div>
        <dt
          id="term-synthetic"
          class="font-medium text-base text-text-light dark:text-text-dark scroll-mt-20"
        >Synthetic <span class="font-normal muted-help">(AI check reading)</span></dt>
        <dd class="mt-1 text-sm text-text-light dark:text-quartz leading-relaxed max-w-prose">
          The AI check's own reading when its score is above the synthetic
          threshold. It caps the combined signal score at 25, 35 or 45 depending on confidence,
          and the result cannot be High Trust. It suggests the image was made or heavily
          altered by AI. It does not identify the specific tool used, and it is a
          statistical signal, not proof.
        </dd>
      </div>

    </dl>
  </section>

  <!-- ══════════ T ══════════ -->
  <section aria-labelledby="letter-T">
    <h2
      id="letter-T"
      class="text-2xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4 scroll-mt-16"
    >T</h2>
    <dl class="space-y-5">

      <div>
        <dt
          id="term-trust-list"
          class="font-medium text-base text-text-light dark:text-text-dark scroll-mt-20"
        >Trust list</dt>
        <dd class="mt-1 text-sm text-text-light dark:text-quartz leading-relaxed max-w-prose">
          A list of certificate authorities whose certificates are accepted as evidence of
          a legitimate Content Credentials signer, kept by the C2PA. Jura Trace ships a
          copy of the C2PA trust list, together with the older
          <a href="#term-interim-trust-list" class="text-lapis dark:text-lapis-light underline decoration-lapis/30 hover:decoration-lapis dark:decoration-lapis-light/30 dark:hover:decoration-lapis-light">Interim Trust List</a>,
          and checks signers against them on your computer. The credentials panel says
          when the list was fetched, so a signer added after that date shows as not
          trusted. Certificates made by Jura Trace in Local Signing are not on the
          trust list.
        </dd>
      </div>

      <div>
        <dt
          id="term-trust-score"
          class="font-medium text-base text-text-light dark:text-text-dark scroll-mt-20"
        >Combined signal score</dt>
        <dd class="mt-1 text-sm text-text-light dark:text-quartz leading-relaxed max-w-prose">
          A number from 0 to 100. Higher means the checks found fewer signs of editing or AI. It is built from forensic signal analysis
          (primary), EXIF metadata consistency (corroborating, 20% weight because EXIF is
          trivially editable) and a C2PA provenance adjustment, then limited by caps: a
          composite-evidence cap at 55 when both regional detectors agree, an AI
          detection cap, a low-resolution cap at 55 for small images, and caps when the
          file's own metadata declares AI. Since v1.3.0 the result says which cap set
          the score.
          Full breakdown on the
          <a href="/help/methodology#scoring-formula" class="text-lapis dark:text-lapis-light underline decoration-lapis/30 hover:decoration-lapis dark:decoration-lapis-light/30 dark:hover:decoration-lapis-light">methodology page</a>.
          A high combined signal score means few anomalies were detected; a low score means
          multiple detectors raised concerns or a ceiling has been applied. The combined signal score is a summary of the checks. It does not tell you a file is real. The
          <a href="#term-result" class="text-lapis dark:text-lapis-light underline decoration-lapis/30 hover:decoration-lapis dark:decoration-lapis-light/30 dark:hover:decoration-lapis-light">Result</a>
          is the headline to read first.
        </dd>
      </div>

      <div>
        <dt
          id="term-trustmark"
          class="font-medium text-base text-text-light dark:text-text-dark scroll-mt-20"
        >TrustMark</dt>
        <dd class="mt-1 text-sm text-text-light dark:text-quartz leading-relaxed max-w-prose">
          An open invisible watermarking method published by Adobe under the MIT licence.
          Jura Trace uses its Q variant to hide a random 61-bit ID in a picture and to read
          it back. Anyone with the open TrustMark reader can read the ID; the ID itself says
          nothing about who added it. See
          <a href="#term-watermark" class="text-lapis dark:text-lapis-light underline decoration-lapis/30 hover:decoration-lapis dark:decoration-lapis-light/30 dark:hover:decoration-lapis-light">Watermark (invisible)</a>.
        </dd>
      </div>

    </dl>
  </section>

  <!-- ══════════ V ══════════ -->
  <section aria-labelledby="letter-V">
    <h2
      id="letter-V"
      class="text-2xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4 scroll-mt-16"
    >V</h2>
    <dl class="space-y-5">

      <div>
        <dt
          id="term-verification-record"
          class="font-medium text-base text-text-light dark:text-text-dark scroll-mt-20"
        >Examination Record</dt>
        <dd class="mt-1 text-sm text-text-light dark:text-quartz leading-relaxed max-w-prose">
          A signed record of the checks run on a file, saved as a ZIP from the Check page
          (since v1.2.0). The HOW-TO-CHECK.txt file inside explains how anyone can confirm
          with OpenSSL, without Jura Trace, that it has not been altered. It is signed in
          Local Signing with a key made on your computer, so it shows the record is
          unchanged, not who made it.
        </dd>
      </div>

    </dl>
  </section>

  <!-- ══════════ W ══════════ -->
  <section aria-labelledby="letter-W">
    <h2
      id="letter-W"
      class="text-2xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4 scroll-mt-16"
    >W</h2>
    <dl class="space-y-5">

      <div>
        <dt
          id="term-watermark"
          class="font-medium text-base text-text-light dark:text-text-dark scroll-mt-20"
        >Watermark (invisible)</dt>
        <dd class="mt-1 text-sm text-text-light dark:text-quartz leading-relaxed max-w-prose">
          A random ID hidden in the pixels of a picture, added on the Protect page with the
          open <a href="#term-trustmark" class="text-lapis dark:text-lapis-light underline decoration-lapis/30 hover:decoration-lapis dark:decoration-lapis-light/30 dark:hover:decoration-lapis-light">TrustMark</a>
          method (since v1.3.0). The ID carries no name. This computer's watermark register
          links it to the file, and when you mark first and then sign, the Content
          Credentials record it too. Jura Trace reports a watermark only when it matches one of
          those two. Watermarks can be lost through heavy cropping, editing or deliberate
          removal, so a missing watermark tells you nothing. A watermark never changes the
          combined signal score.
        </dd>
      </div>

      <div>
        <dt
          id="term-watched-locations"
          class="font-medium text-base text-text-light dark:text-text-dark scroll-mt-20"
        >Watched Locations</dt>
        <dd class="mt-1 text-sm text-text-light dark:text-quartz leading-relaxed max-w-prose">
          Addresses of images you have published, listed on the History tab. While Jura
          Trace is open and Network access is set to Enhanced, it fetches each address
          hourly, daily or weekly and tells you if the image's Content Credentials have been
          removed or changed. Check now checks an address straight away, in either mode. It
          checks only the addresses on the list. It is not a reverse image search.
        </dd>
      </div>

      <div>
        <dt
          id="term-weather-context"
          class="font-medium text-base text-text-light dark:text-text-dark scroll-mt-20"
        >Weather context</dt>
        <dd class="mt-1 text-sm text-text-light dark:text-quartz leading-relaxed max-w-prose">
          An optional manual corroboration lookup available on the Check page when an
          image carries both GPS coordinates and a capture timestamp in its EXIF data.
          Retrieves historical weather conditions (temperature, precipitation, cloud cover)
          for the image's GPS location and date from the Open-Meteo public archive. The
          lookup requires Enhanced network mode (the default, see
          <a href="#term-network-modes" class="text-lapis dark:text-lapis-light underline decoration-lapis/30 hover:decoration-lapis dark:decoration-lapis-light/30 dark:hover:decoration-lapis-light">Network modes</a>) and makes a
          single outbound request to the Open-Meteo API. Weather Context is informational
          only: it does not contribute to the combined signal score. Use it to cross-reference
          whether the conditions visible in the image are consistent with the historical
          record for that place and time.
        </dd>
      </div>

    </dl>
  </section>

</div>

<!-- Footer -->
<div class="earth-line mt-10 mb-6" role="separator" aria-hidden="true"></div>
<p class="text-xs muted-help leading-relaxed">
  Jura Trace analyses files on this computer. Reverse image search, weather lookup and URL
  checks connect out only when you ask; see
  <a href="#term-network-modes" class="text-lapis dark:text-lapis-light underline decoration-lapis/30 hover:decoration-lapis dark:decoration-lapis-light/30 dark:hover:decoration-lapis-light">Network modes</a>.
  See
  <a href="/help/methodology" class="text-lapis dark:text-lapis-light underline decoration-lapis/30 hover:decoration-lapis dark:decoration-lapis-light/30 dark:hover:decoration-lapis-light">How analysis works</a>
  for a full account of each detector's methodology and known limitations.
</p>
