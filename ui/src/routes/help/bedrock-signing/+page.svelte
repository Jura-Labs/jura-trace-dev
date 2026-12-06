<script lang="ts">
  // No reactive state — static help page.
  // Section IDs are used for deep linking from Settings.
</script>

<!--
  Help — Bedrock and Conformant Signing
  =====================================
  Explains Jura Trace's two C2PA signing modes, why Bedrock is the
  default, when to switch to Conformant, and why external validators
  mark Bedrock-signed files as "untrusted".

  Sanctuary theme. British spelling. No emojis. WCAG 2.2 AA.
-->

<article aria-labelledby="bedrock-heading">

  <!-- ── Page heading ──────────────────────────────────────────────────── -->
  <header class="mb-10">
    <h1
      id="bedrock-heading"
      class="font-heading text-3xl text-text-light dark:text-quartz mb-4 leading-tight tracking-heading"
    >
      Signing modes
    </h1>
    <p class="text-base text-text-light dark:text-quartz leading-relaxed max-w-2xl">
      Jura Trace adds Content Credentials with <strong>Local Signing</strong>. It works
      offline, on your device, with no account, no data sent to Jura Labs, and no
      dependency on any external service.
      <strong>Conformant Signing</strong>, with a certificate from a C2PA-approved
      authority, is planned for a later release and is not available yet.
    </p>
    <div class="earth-line mt-6" aria-hidden="true"></div>
  </header>

  <!-- ── Quick answer: "untrusted" callout ────────────────────────────── -->
  <div
    id="untrusted"
    role="note"
    aria-label="Quick answer: the &ldquo;untrusted&rdquo; warning"
    class="mb-8 rounded-lg border border-amber/40 bg-amber/8 dark:bg-amber/5 px-5 py-4 text-sm text-amber-dark dark:text-amber-light leading-relaxed"
  >
    <p class="mb-1"><strong class="font-semibold text-text-light dark:text-quartz">Quick answer.</strong></p>
    <p>
      "Untrusted" is expected and does not mean your signature failed. In the default Local Signing
      mode, Jura Trace signs with a certificate created on your own device. The signature is
      cryptographically valid and tamper-evident: any later edit to the file breaks it. Other tools
      mark the signer "untrusted" only because that certificate is not on the shared C2PA trust list,
      not because anything is wrong with the file. Showing your signing certificate as trusted in
      other tools needs a trust-list certificate. That option (Conformant Signing) is planned for a
      future release.
    </p>
    <p class="mt-2">
      <strong class="font-semibold text-text-light dark:text-quartz">The name other tools show.</strong>
      Set your organisation in Settings, Signing Mode, and Jura Trace issues a new local
      certificate that names it, so other tools show your organisation as the signer. The name is
      your own statement: nobody has checked it. Until v1.3.0 every install's certificate named
      Jura Labs CIC; an install keeps that certificate until you set a name.
    </p>
  </div>

  <!-- ── Table of contents ────────────────────────────────────────────── -->
  <nav aria-label="Page contents" class="mb-10">
    <p class="text-xs section-label uppercase tracking-widest mb-3">
      On this page
    </p>
    <ol class="space-y-1 text-sm">
      <li><a href="#bedrock" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">What Local Signing does</a></li>
      <li><a href="#untrusted" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">The &ldquo;untrusted&rdquo; warning explained</a></li>
      <li><a href="#which-should-i-use" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">Which mode should I use?</a></li>
      <li><a href="#conformant" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">When Conformant Signing arrives</a></li>
    </ol>
  </nav>

  <!-- ── Bedrock overview ─────────────────────────────────────────────── -->
  <section aria-labelledby="bedrock-overview-heading" id="bedrock" class="mb-12">
    <h2
      id="bedrock-overview-heading"
      class="font-heading text-2xl text-text-light dark:text-quartz mb-6 leading-tight tracking-heading"
    >
      What Local Signing does
    </h2>

    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      The first time you protect a file with Jura Trace, the application generates a
      small certificate authority on your device using industry-standard ECDSA
      P-256 cryptography. That authority issues a signing certificate tied to this
      specific install of Jura Trace. Every file you protect from that point
      onwards is signed with the local certificate.
    </p>

    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      Local Signing was designed for four needs:
    </p>

    <div class="space-y-4 mb-6">

      <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-5">
        <h3 class="font-medium text-base text-text-light dark:text-quartz mb-2">Offline by default</h3>
        <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
          No network connection is required at any stage: not to generate the
          signing certificate, not to sign a file, not to verify a signature. A
          laptop in an air-gapped archive room, a camera in a conflict zone, or a
          processing station on a research vessel can protect and verify content
          with identical behaviour to a fully connected desktop.
        </p>
      </div>

      <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-5">
        <h3 class="font-medium text-base text-text-light dark:text-quartz mb-2">No shared signing authority</h3>
        <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
          Every install of Jura Trace generates its own certificate authority.
          There is no single upstream entity that can be compelled to revoke your
          signatures, no central service that can go offline and break your
          workflow, and no pooled identity that ties your institution's work to
          any other user of the software.
        </p>
      </div>

      <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-5">
        <h3 class="font-medium text-base text-text-light dark:text-quartz mb-2">No telemetry, no enrolment</h3>
        <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
          Local Signing does not transmit the certificate, the signing events, or any
          metadata about what you are protecting. The cryptographic keys live on
          your device only. There is no account to create, no support portal to
          register with, and nothing to reach out to Jura Labs about unless you
          choose to.
        </p>
      </div>

      <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-5">
        <h3 class="font-medium text-base text-text-light dark:text-quartz mb-2">Technically sound C2PA manifests</h3>
        <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
          Locally signed files carry a fully valid C2PA manifest that matches the
          structural requirements of the C2PA Technical Specification version 2.2.
          The manifest can be read and parsed by any C2PA-compatible tool worldwide,
          including Adobe Content Authenticity, the public
          <span class="font-mono">contentcredentials.org/verify</span> inspector,
          and any downstream validator implementing the specification.
        </p>
      </div>

    </div>
  </section>

  <div class="earth-line mb-12" aria-hidden="true"></div>

  <!-- ── The "untrusted" warning ──────────────────────────────────────── -->
  <section aria-labelledby="untrusted-heading" id="untrusted-detail" class="mb-12">
    <h2
      id="untrusted-heading"
      class="font-heading text-2xl text-text-light dark:text-quartz mb-6 leading-tight tracking-heading"
    >
      The &ldquo;untrusted&rdquo; warning explained
    </h2>

    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      When you open a locally signed file in an external C2PA validator (Adobe
      Inspect, contentcredentials.org/verify, or a desktop tool from another
      vendor), you will see a warning that the signing credential is
      &ldquo;untrusted&rdquo;. This warning is expected, and understanding why it
      appears is important for interpreting it correctly.
    </p>

    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      External validators maintain a curated list of certificate authorities whose
      certificates they will accept without a warning. This list is called the
      <strong>C2PA trust list</strong>. The per-install local certificate authority is not
      on that list, and cannot be, because the authority was generated on your
      device and is unique to your install. There is no mechanism by which a
      public trust list could include millions of per-install local authorities.
    </p>

    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      <strong>This does not mean the signature is broken or the manifest is
      invalid.</strong> The cryptographic signature verifies correctly. The
      assertions inside the manifest are intact. The binding between the asset
      and the manifest is sound. The validator is telling you, precisely, that
      it cannot look up the issuing authority in its configured trust list,
      which is a truthful statement about an identity decision, not a verdict on
      the integrity of the file.
    </p>

    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      For use cases where this warning is acceptable (institutional archives,
      internal workflows, Jura Trace-to-Jura Trace verification, evidence chains
      whose audit trail is separate from the cryptographic signature), Local Signing is
      the right choice. For use cases where the warning is not acceptable
      (cross-vendor interoperability, public-facing provenance display, enterprise
      procurement gates), Conformant Signing is planned but not yet available.
    </p>
  </section>

  <div class="earth-line mb-12" aria-hidden="true"></div>

  <!-- ── Which should I use ───────────────────────────────────────────── -->
  <section aria-labelledby="which-heading" id="which-should-i-use" class="mb-12">
    <h2
      id="which-heading"
      class="font-heading text-2xl text-text-light dark:text-quartz mb-6 leading-tight tracking-heading"
    >
      Which mode should I use?
    </h2>

    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-6">
      The right choice depends on what happens to your content after it leaves
      Jura Trace and who needs to verify it.
    </p>

    <div class="grid grid-cols-1 md:grid-cols-2 gap-4 mb-6">

      <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-5">
        <h3 class="font-medium text-base text-text-light dark:text-quartz mb-3">Local Signing fits when</h3>
        <ul class="list-disc pl-4 space-y-1.5 text-sm text-text-light dark:text-quartz leading-relaxed">
          <li>Your work is listed and checked inside your institution</li>
          <li>Your files are stored in an air-gapped archive or processed offline</li>
          <li>Your workflow is Jura Trace-to-Jura Trace or uses a self-hosted validator</li>
          <li>You document in hostile or low-connectivity environments</li>
          <li>You prefer a signing identity of your own, with no external dependency</li>
          <li>Your evidence chain relies on a separate institutional audit trail alongside the manifest</li>
        </ul>
      </div>

      <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-5">
        <h3 class="font-medium text-base text-text-light dark:text-quartz mb-3">Conformant Signing will fit when (planned)</h3>
        <ul class="list-disc pl-4 space-y-1.5 text-sm text-text-light dark:text-quartz leading-relaxed">
          <li>Your files will be verified by external parties using Adobe or other vendor tools</li>
          <li>Your downstream workflow includes enterprise procurement or compliance gates</li>
          <li>Your institution has been issued a C2PA trust-list certificate</li>
          <li>You want the signing identity displayed consistently across vendors</li>
          <li>You are publishing to public audiences expecting a &ldquo;verified&rdquo; badge in third-party tools</li>
          <li>You need third-party attestation of the signing identity for audit purposes</li>
        </ul>
      </div>

    </div>

    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      Local Signing is the only mode available today. When Conformant Signing arrives,
      you will not need to re-protect existing files; they keep their original
      signature.
    </p>
  </section>

  <div class="earth-line mb-12" aria-hidden="true"></div>

  <!-- ── Conformant overview ──────────────────────────────────────────── -->
  <section aria-labelledby="conformant-heading" id="conformant" class="mb-12">
    <h2
      id="conformant-heading"
      class="font-heading text-2xl text-text-light dark:text-quartz mb-6 leading-tight tracking-heading"
    >
      When Conformant Signing arrives
    </h2>

    <!-- Conformant signing is feature-flagged off (V1_SHOW_CONFORMANT_SIGNING);
         the text below describes how it will work when it is turned on. -->
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      Conformant Signing, with a certificate from a C2PA-approved authority, is planned
      for a later release and is not available yet. Instead of the per-install local
      certificate authority, Jura Trace will sign files with a certificate issued to your
      institution by an authority on the official trust list. Files signed this way will
      show without the 'untrusted' warning in validators that use the C2PA trust list.
    </p>

    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      Conformant Signing will suit you when any of the following apply:
    </p>

    <ul class="list-disc pl-5 space-y-2 text-sm text-text-light dark:text-quartz leading-relaxed mb-6">
      <li>Your institution has a formal procurement process that requires a
        certificate chain traceable to a named, recognised certificate authority.</li>
      <li>Your downstream tools accept only manifests signed with a trust-list certificate.</li>
      <li>You want the files you sign to carry an institutional identity that an
        authority has checked (museum name, press masthead, legal firm) in the cross-tool
        display, not only inside Jura Trace.</li>
      <li>Your compliance or audit framework requires third-party attestation of
        the signing identity.</li>
    </ul>

    <div class="bg-lapis/5 dark:bg-lapis/10 border border-lapis/20 dark:border-lapis/30 rounded-lg p-5 mb-4">
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
        <strong>Local and Conformant produce structurally identical manifests.</strong>
        The only difference is the root of trust: whether the signing certificate
        chains back to a public trust list or to the per-install local authority.
        You will be able to switch modes in Settings. Existing signed files will keep
        whichever signature they were signed with; new files will use the active mode.
      </p>
    </div>
    <!-- ── Obtaining a certificate ──────────────────────────────────────── -->
    <div id="obtaining-cert" class="mt-8">
      <h3
        id="obtaining-cert-heading"
        class="font-heading text-xl text-text-light dark:text-quartz mb-4 leading-tight tracking-heading"
      >
        Obtaining a Conformant certificate
      </h3>

      <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
        Conformant Signing requires a certificate issued by a certificate authority
        on the C2PA trust list. Jura Labs does not issue these certificates; your
        institution applies for one directly from an approved authority. Typical
        steps:
      </p>

      <ol class="list-decimal pl-5 space-y-2 text-sm text-text-light dark:text-quartz leading-relaxed mb-6">
        <li>Confirm the current trust list at the C2PA Conformance Explorer at
          <span class="font-mono">c2pa-org.github.io/conformance-explorer</span>.
          The list of approved authorities evolves as the programme matures.</li>
        <li>Contact an authority offering content-signing certificates for the C2PA
          programme. Pricing varies by authority and assurance level. Ask each authority for its price.</li>
        <li>Complete the identity verification required by the authority. This
          usually involves confirming the institution's legal registration,
          authorised signatories, and use of the certificate.</li>
        <li>The authority will issue a certificate file (commonly a PEM-formatted
          chain) and a corresponding private key. Store both securely: the private
          key should be protected with the same care as any other cryptographic
          secret.</li>
        <li>When Conformant Signing is available, import both files in the Signing Mode
          section of the Settings page. Jura Trace checks the certificate against the C2PA
          certificate profile and checks that the key matches the certificate
          before accepting it.</li>
      </ol>

      <div class="bg-malachite/5 dark:bg-malachite/10 border border-malachite/30 dark:border-malachite/40 rounded-lg p-5 mb-4">
        <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
          <strong>Jura Trace holds C2PA Validator-Conformant status</strong>
          (recordId <span class="font-mono text-xs">019d8d83-ed1c-787c-920c-8fad67b55cbe</span>,
          spec 2.2), awarded 6 May 2026 and listed on the C2PA Conforming Products
          List from 31 May 2026. Generator-track conformance, which would cover Conformant
          signing, is under evaluation for a future release. Neither award is required for
          Local Signing, which operates entirely outside the conformance programme's
          trust model by design.
        </p>
      </div>
    </div>

    <!-- ── Switching modes ──────────────────────────────────────────────── -->
    <div id="switching-modes" class="mt-8">
      <h3
        id="switching-heading"
        class="font-heading text-xl text-text-light dark:text-quartz mb-4 leading-tight tracking-heading"
      >
        Switching modes
      </h3>

      <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
        These controls are not in the app yet. When Conformant Signing arrives, the active
        mode will be set in the <strong>Signing Mode</strong> section of the Settings page,
        and a switch will apply to the next file you protect, with no restart.
      </p>

      <ul class="list-disc pl-5 space-y-2 text-sm text-text-light dark:text-quartz leading-relaxed mb-6">
        <li><strong>Local to Conformant:</strong> import a valid certificate and
          key. After it is checked, Jura Trace will offer to switch the active mode.</li>
        <li><strong>Conformant to Local:</strong> switch back in the same section. Your
          imported certificate will be kept, so switching back to Conformant later will not
          need a new import.</li>
        <li><strong>Removing the Conformant certificate:</strong> the certificate and key
          files will be deleted from the device and the active mode will go back to Local
          Signing.</li>
      </ul>

      <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
        Files signed in one mode retain their signature if you later switch modes.
        Changing the active mode only affects files you protect from that point
        onwards. If you want to re-sign an existing file under a different mode,
        use the Protect workflow on the original file again. Jura Trace will
        produce a new signed copy under the currently active mode.
      </p>
    </div>

  </section>

  <div class="earth-line mb-12" aria-hidden="true"></div>

  <!-- ── Related help ─────────────────────────────────────────────────── -->
  <section aria-labelledby="related-heading" class="mb-12">
    <h2
      id="related-heading"
      class="font-heading text-xl text-text-light dark:text-quartz mb-4 leading-tight tracking-heading"
    >
      Related help
    </h2>

    <ul class="list-disc pl-5 space-y-2 text-sm text-text-light dark:text-quartz leading-relaxed">
      <li><a href="/help/protect" class="text-lapis dark:text-lapis-light underline hover:no-underline">Protect workflow</a>: the full Protect page covering signing and fingerprinting.</li>
      <li><a href="/help/settings" class="text-lapis dark:text-lapis-light underline hover:no-underline">Settings</a>: Settings, Signing Mode is where you set the organisation name.</li>
      <li><a href="/help/continuity" class="text-lapis dark:text-lapis-light underline hover:no-underline">Continuity promise</a>: what happens to your signed content if Jura Labs CIC ever ceases operations.</li>
      <li><a href="/help/glossary" class="text-lapis dark:text-lapis-light underline hover:no-underline">Glossary</a>: definitions of C2PA, trust list, certificate authority, and other terms used on this page.</li>
    </ul>
  </section>

</article>
