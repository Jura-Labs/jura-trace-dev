# Staying in control: what the standards allow for identity, how it was made, AI permissions and watermark lookup

Research note, Jura Labs CIC. 1 December 2026.

Status: evidence only. Nothing here is a decision. Every source was read on 1 December 2026. Quotes are exact, apart from quotation marks and apostrophes inside them, which are plain. Where a quote is shortened, it is cut at a sentence or clause end.

## How to read this note

Trace builds on c2pa-rs 0.92.3. Jura Trace's conformance record lists C2PA 2.2 ([Conforming Products List](https://raw.githubusercontent.com/c2pa-org/conformance-public/main/conforming-products/conforming-products-list.json)). c2pa-rs 0.92.3 names "2.2.0" as its generator version and "2.4.0" as its validator version ([spec_versions.rs](https://github.com/contentauth/c2pa-rs/blob/c2pa-v0.92.3/sdk/src/spec_versions.rs)). The generator constant is marked as unused code, and the library does not write a `specVersion` unless the caller sets one. It also ships constants for some later features, such as the 2.3 watermark actions. So "2.2" below means the baseline Trace is listed against, not a hard limit of the library. The current C2PA specification is 2.5, dated October 2026 ([2.5 version history](https://spec.c2pa.org/specifications/specifications/2.5/specs/C2PA_Specification.html#_version_history)). Each claim below carries a version tag.

| Tag | Meaning |
|---|---|
| [2.2] | In [C2PA 2.2](https://spec.c2pa.org/specifications/specifications/2.2/specs/C2PA_Specification.html) (May 2025), the version Trace is listed against. |
| [2.3], [2.4], [2.5] | Arrived in that later version, per the [2.5 version history](https://spec.c2pa.org/specifications/specifications/2.5/specs/C2PA_Specification.html#_version_history). Not in 2.2. |
| Spec recommends | Guidance text. It does not show that any tool does it. |
| Source shows | Read in a validator's published source code. For Verify this is the public repository at commit `a09c33de` (23 June 2026), not the live site. |
| Unconfirmed | We could not find a primary source. Also listed under Open questions. |

## Short answers

1. A certificate on the C2PA trust list names the signing product, not the organisation that uses it. The standards route for "who" is a CAWG identity assertion. For an organisation that means an X.509 certificate, and c2pa-rs 0.92.3 can write it.
2. C2PA 2.2 already carries "how it was made" through `digitalSourceType` on actions, with `softwareAgent` for the tool or model. A dedicated `c2pa.ai-disclosure` assertion with a model name field exists only from 2.4.
3. `c2pa.training-mining` was removed from C2PA in 2.0. The live assertion is CAWG's `cawg.training-mining`, with `cawg.` entry keys. Trace still writes the old label. The public Verify code displays neither.
4. TrustMark-Q is on the C2PA soft binding algorithm list as `com.adobe.trustmark.Q`. The list names no lookup service for it. An organisation may run its own repository, but nothing would send other validators to it.
5. In the public Verify code, a viewer of a Local Signing file sees a warning that the issuer is not recognised, the signer name and date, an AI sentence or "This is captured media.", the tool name, and the actions. Organisation identity from CAWG, AI permissions and the watermark binding are not displayed.

## 1. Organisation identity

### 1a. X.509 certificate on the C2PA trust list

**Who the certificate names.** The C2PA Certificate Policy (conformance programme v0.2) says: "The subject of the certificate SHALL be the specific Generator Product, created by the Subscriber, that is issued a certificate for signing C2PA Claims" ([C2PA Certificate Policy](https://raw.githubusercontent.com/c2pa-org/conformance-public/main/docs/v0.2/C2PA%20Certificate%20Policy.md), "The Use of Meaningful Names"). The name must "match the corresponding record for the Generator Product as listed on the C2PA Conforming Products List" (same section). Certificates "SHALL NOT uniquely identify the instance of the Generator Product to which they are issued" (same document, "Anonymity").

So a trust-list certificate would let validators show "Jura Trace" as a conformant signer. It would not show the name of the charity or newsroom that used Trace.

C2PA says this itself. "Since version 2.0 of the Content Credentials specification, the C2PA organization has focussed on representing 'machine' identity" and "Organizations wanting to assert their identity in C2PA Manifests should use the CAWG's Organizational Identity Profile for Content Credentials" ([Human and Organizational Identity Recommendation](https://spec.c2pa.org/specifications/specifications/2.4/identity/identity.html)).

**Who issues.** The live [C2PA trust list](https://raw.githubusercontent.com/c2pa-org/conformance-public/main/trust-list/C2PA-TRUST-LIST.pem) holds roots or issuing CAs from Google, SSL.com, Trufo, vivo, Xiaomi, DigiCert, Adobe, Irdeto, Tauth, Huawei, Huanyu Trust, Snowball, Encypher, TrustAsia, Whole Earth Labs (RealReel), Castlabs, NETLOCK, Samsung, Aretiico (GB) and Verimago. Several of these are device makers that issue to their own products.

**Process.**

| Step | Evidence |
|---|---|
| Apply to the C2PA Conformance Program as a Generator Product. | [C2PA conformance page](https://c2pa.org/conformance/); [Conformance Program v0.2](https://raw.githubusercontent.com/c2pa-org/conformance-public/main/docs/v0.2/C2PA%20Conformance%20Program.md) |
| Meet the Generator Product Security Requirements for an assurance level. "Two Assurance Levels are currently in operation, Assurance Level 1 and Assurance Level 2." | [Conformance Program v0.2](https://raw.githubusercontent.com/c2pa-org/conformance-public/main/docs/v0.2/C2PA%20Conformance%20Program.md), "Assurance Levels"; [Security Requirements v0.2](https://raw.githubusercontent.com/c2pa-org/conformance-public/main/docs/v0.2/C2PA%20Generator%20Product%20Security%20Requirements.md) |
| Receive a "Notice of Conformance - Generator Product" letter. The CA "SHALL receive and verify this letter before issuing" a production certificate. | [C2PA Certificate Policy](https://raw.githubusercontent.com/c2pa-org/conformance-public/main/docs/v0.2/C2PA%20Certificate%20Policy.md) |
| Enrol with a CA on the trust list. Level 1 leaf certificates last at most 366 days. | Same policy, "Assurance Level 1" profile |

Jura Trace is on the [Conforming Products List](https://raw.githubusercontent.com/c2pa-org/conformance-public/main/conforming-products/conforming-products-list.json) today as a `validatorProduct` only (record `019d8d83-ed1c-787c-920c-8fad67b55cbe`). A generator listing would be a second application. On 1 December 2026 the list held 326 generator products (315 at maximum level 1, 11 at level 2) and 40 validator products.

**Cost.**

| Item | Cost | Source |
|---|---|---|
| Conformance programme application and listing | None. "There is no application fee" and "no fee for adding applicant records to the CA Trust List or the Conforming Products List". | [Conformance Program v0.2](https://raw.githubusercontent.com/c2pa-org/conformance-public/main/docs/v0.2/C2PA%20Conformance%20Program.md), "Conformance Program Fee Schedule" |
| CA fees | Set by each CA. "The CA MAY levy reasonable fees for services rendered under this CP". | [C2PA Certificate Policy](https://raw.githubusercontent.com/c2pa-org/conformance-public/main/docs/v0.2/C2PA%20Certificate%20Policy.md), "Fees" |
| SSL.com free tier | "1 free Level 1 certificate, valid for 1 year" plus 2,500 timestamps a year. "You need to apply with a valid C2PA conformance record ID." | [SSL.com C2PA page](https://www.ssl.com/products/content-authenticity/content-credentials/c2pa/) |
| SSL.com Premium | "$500 per Level 1 certificate". | Same page |
| Other CAs | Unconfirmed. | |

SSL.com's own pages disagree on the free tier's start month (May or June 2026) and on the timestamp allowance (2,500 on the product page, "up to 10,000" in its [announcement article](https://www.ssl.com/article/free-c2pa-claim-signing-certificates-why-ssl-is-giving-away-trust/)). Check before relying on either.

**What this means for Local Signing.** Trace's per-install CA is not on the trust list, so validators report `signingCredential.untrusted`. The public Verify source turns that code into the state "Unrecognized" and a warning banner: "The Content Credential issuer couldn't be recognized. This file may not come from where it claims to." ([validationResult.ts](https://github.com/contentauth/verify-site/blob/a09c33de417c4ed8f6ab4c621f0f802168dc910f/src/lib/selectors/validationResult.ts), [DetailedInfo.svelte](https://github.com/contentauth/verify-site/blob/a09c33de417c4ed8f6ab4c621f0f802168dc910f/src/routes/verify/components/DetailedInfo/DetailedInfo.svelte), [en-US.json](https://github.com/contentauth/verify-site/blob/a09c33de417c4ed8f6ab4c621f0f802168dc910f/locales/en-US.json)). The rest of the manifest is still displayed below the banner. It is hidden only when the state is invalid. Source shows.

### 1b. CAWG identity assertion (`cawg.identity`)

The [CAWG identity assertion](https://cawg.io/identity/1.3/) is at version 1.3, ratified 17 August 2026. A 1.4 draft and three 1.3 drafts (governance, vc-vp, vlei) are listed on [cawg.io](https://cawg.io/) and are not final. The bare URL cawg.io/identity/ still redirected to 1.2 on 1 December 2026.

**Credential types in the ratified text.** Version 1.3 defines two ([section 8](https://cawg.io/identity/1.3/#_credentials_signatures_and_validation_methods)).

| `sig_type` | What it is | Who signs | Fits an organisation? |
|---|---|---|---|
| `cawg.x509.cose` | An X.509 certificate and COSE signature. "to have an organizational or individual identity described by the certificate associated with the list of referenced assertions" ([8.2](https://cawg.io/identity/1.3/#_x_509_certificates_and_cose_signatures)). | The named actor, with its own key. | Yes. This is the route C2PA points organisations to. |
| `cawg.identity_claims_aggregation` | A W3C verifiable credential from a third party, the identity claims aggregator, that restates verified signals ([8.1](https://cawg.io/identity/1.3/#_identity_claims_aggregation)). | The aggregator, not the named actor. | Only through an aggregator service. |

Aggregated signals can be of five types: `cawg.document_verification`, `cawg.web_site`, `cawg.affiliation`, `cawg.social_media` and `cawg.crypto_wallet` ([8.1](https://cawg.io/identity/1.3/#_identity_claims_aggregation), "Verified identity type"). For `cawg.web_site`, "The named actor has proven control over a specific domain to the identity claims aggregator." Methods include `cawg.dns_record`, `cawg.uri_file_verification`, `cawg.email`, `cawg.uri_meta_tag_verification` and `cawg.federated_login` (same section).

The spec is clear that a creator cannot issue an aggregation credential for itself: "An identity claims aggregation claim does not support a named actor using their own credential to directly issue their own signature for an identity assertion" ([8.1](https://cawg.io/identity/1.3/#_identity_claims_aggregation)).

Other credential types (verifiable presentations, vLEI) exist only as drafts. Unconfirmed whether or when they will be ratified.

**The Organizational Identity Profile.** [Version 1.0](https://cawg.io/organizational-identity-profile/1.0/), ratified 5 February 2026, is short. An implementation must:

- "Support the C2PA Content Credentials Specification, version 2.2 or 2.3."
- "Support the cawg.x509.cose signature type in the CAWG Identity Assertion, version 1.2."
- "Support the CAWG Metadata Assertion, version 1.1."

It also says an organisation's own assertions must be gathered assertions, and that the implementation "MUST reference every such assertion using the referenced assertions mechanism" so the organisation takes "responsibility for the content contained in such assertions" ([profile, section 3](https://cawg.io/organizational-identity-profile/1.0/#_assertion_types_and_references)). The profile pins C2PA 2.2 or 2.3, which matches what Trace writes.

**Which X.509 certificates count as trusted.** This is the key practical point.

The permanent rule accepts the document signing key usage but names no trust anchors yet: "The list of accepted EKUs MUST include id-kp-documentSigning (1.3.6.1.5.5.7.3.36). No certificate policy or trust anchors are required for id-kp-documentSigning at this time." ([8.2.4](https://cawg.io/identity/1.3/#_trust_model_for_x_509_certificates)).

An interim rule fills the gap, and it expires. A validator must accept a certificate as trusted when all of these hold ([8.2.4.1, under the same heading](https://cawg.io/identity/1.3/#_trust_model_for_x_509_certificates)):

- "The time of validation is on or before 31 March 2027 or a trusted time stamp establishes that the identity assertion was issued on or before 31 March 2027."
- "The EKU id-kp-emailProtection (1.3.6.1.5.5.7.3.4) is used."
- The certificate carries a CA/Browser Forum S/MIME policy that is organisation-validated, sponsor-validated or individual-validated (multipurpose or strict). "This list does not include Mailbox-validated or 'legacy' certificate purpose OIDs."
- It chains to "The Mozilla Root Store with the Email (S/MIME) Trust Bit Enabled" or to "The IPTC Origin Verified News Publishers List".

The same clause and date are in [identity 1.2](https://cawg.io/identity/1.2/), the version the profile pins.

In plain terms: until 31 March 2027, an organisation-validated S/MIME certificate from a mainstream public CA is a trusted CAWG identity under the spec. The generator must also include a trusted time stamp ("An identity assertion generator MUST include a valid time stamp", same section). Mailbox-validated certificates, the kind usually offered free, are excluded.

What follows the interim rule is a [CAWG Certificate Policy](https://cawg.io/certificate-policy/1.0-draft/), still "Version 1.0 Draft 26 October 2026", with open editor notes and "Identifier: TBD". It says certificates "MUST only be issued by certification authorities that have successfully passed the CAWG conformance program, as documented through their inclusion in the CAWG trust list". Whether a CAWG trust list exists yet: unconfirmed.

**Does the identity still count when the claim signer is untrusted?** Under the spec, yes. Validation only needs the manifest to be well formed: "Validation of the C2PA Manifest MUST be completed with a finding that the manifest is at least well-formed" before a validator reports on an identity assertion ([7.1](https://cawg.io/identity/1.3/#_validation_method)). The trust decision on the named actor is separate, with three outcomes: "Trusted", "Well-formed" and "Revoked" ([9.3](https://cawg.io/identity/1.3/#_trust_scenarios_in_identity_assertion)). So a Local Signing manifest can, by the spec, carry a trusted organisation identity. What validators then display is a separate matter (see "What validators display" below).

**Costs and providers.**

| Route | Who | Cost | Notes |
|---|---|---|---|
| CAWG X.509 certificate | SSL.com | "CAWG OV $99.00/yr", "CAWG IV-OV $69.00/yr", "CAWG IV $49.00/yr" | [SSL.com CAWG page](https://www.ssl.com/products/content-authenticity/content-credentials/cawg/). SSL.com describes these as "compatible with the IPTC Verified News Publisher Trust List" ([C2PA page](https://www.ssl.com/products/content-authenticity/content-credentials/c2pa/)). Which key usage and policy these certificates carry: unconfirmed. |
| Organisation-validated S/MIME certificate from another public CA | Any CA in the Mozilla email root store | Unconfirmed | Trusted under the interim rule only, to 31 March 2027. |
| IPTC Origin Verified News Publishers List | IPTC plus a partner CA | Unconfirmed | News publishers only. Two steps: "Applying to the IPTC for a Verified News Publisher Credential or proof, and applying to a certificate authority" ([IPTC application procedure](https://iptc.org/media-provenance/iptc-media-provenance-policy-overview/iptc-verified-news-publisher-list-application-procedure/)). |
| Identity claims aggregation | Adobe Content Authenticity | Free ("a free app") | Adobe's app attaches a "verified name (powered by Verified on LinkedIn) and links to social media accounts (Behance, Instagram, LinkedIn and X)" ([Adobe blog, 24 April 2025](https://blog.adobe.com/en/publish/2025/04/24/adobe-content-authenticity-now-public-beta-helps-creators-secure-attribution)). Adobe's page does not name the mechanism. The c2pa-rs test fixtures are aggregation credentials issued by `did:web:connected-identities.identity-stage.adobe.com`, described in the source as "the Adobe connected-identities fixtures" ([identity/tests/mod.rs](https://github.com/contentauth/c2pa-rs/blob/c2pa-v0.92.3/sdk/src/identity/tests/mod.rs)), so Adobe does run an aggregator. Whether it covers organisations or domains, and whether another signing tool can use it: unconfirmed. |
| Run your own aggregator | The organisation | Hosting only | Technically allowed (issuer key published by a DID such as `did:web`). But validators treat unknown issuers as untrusted. c2pa-rs: "The default value is empty, meaning that **no** ICA issuer is trusted" ([cawg-identity.md](https://github.com/contentauth/c2pa-rs/blob/c2pa-v0.92.3/docs/cawg-identity.md)). |

**Is any route free for a nonprofit?** We found none that shows a verified organisation. The free routes are Adobe's app (individual names and social accounts, in Adobe's tool) and SSL.com's free C2PA certificate (names the product, needs generator conformance). No nonprofit discount was found on any page read. Unconfirmed either way.

### What validators display

| Validator | X.509 identity | Aggregated identity | Basis |
|---|---|---|---|
| CAWG guidance | "Consideration should be given to displaying organizational identity" at the first disclosure level. Labels such as "Verified by [credential issuer]". Unverified names "must not display a verification symbol". | "Verified by [Identity Provider]" style phrases, with platform icons for social accounts. | Spec recommends. [CAWG UX guidance 1.0](https://cawg.io/ux-guidance/1.0/) |
| c2pa-rs 0.92.3 | Reports status codes: `cawg.x509.credential.trusted` or `cawg.x509.credential.untrusted` ([identity 1.3, 8.2.2](https://cawg.io/identity/1.3/#_x_509_certificates_and_cose_signatures)). It is a library and has no display. | Reports `cawg.ica.credential_valid`, or `cawg.ica.untrusted_issuer` when the issuer is not on the caller's allow list. | Source shows. [cawg-identity.md](https://github.com/contentauth/c2pa-rs/blob/c2pa-v0.92.3/docs/cawg-identity.md), [settings/mod.rs](https://github.com/contentauth/c2pa-rs/blob/c2pa-v0.92.3/sdk/src/settings/mod.rs) |
| contentcredentials.org Verify, public code | Nothing. The string "cawg" does not appear anywhere under `src`. The side panel shows "Issued by" (from the claim signing certificate), with a "Conformant" or "Legacy trust" badge when the certificate earns one. | Nothing. Display strings for "Produced by" and "Social media accounts" exist in the locale file, but no component under `src` uses them. | Source shows. [verify-site at commit a09c33de](https://github.com/contentauth/verify-site/tree/a09c33de417c4ed8f6ab4c621f0f802168dc910f); [IssuedBySection.svelte](https://github.com/contentauth/verify-site/blob/a09c33de417c4ed8f6ab4c621f0f802168dc910f/src/routes/verify/components/DetailedInfo/AboutSection/IssuedBySection.svelte); [en-US.json](https://github.com/contentauth/verify-site/blob/a09c33de417c4ed8f6ab4c621f0f802168dc910f/locales/en-US.json) |
| Adobe Content Authenticity Inspect | Unconfirmed. | Unconfirmed. Adobe's help pages refused automated reading. | Not read |

The deployed Verify site may differ from the public repository. We did not load a test file into it. Unconfirmed.

### What c2pa-rs 0.92.x can write

Read from the 0.92.3 source at tag `c2pa-v0.92.3`.

- **X.509: yes.** `X509CredentialHolder` and `AsyncX509CredentialHolder` implement the credential holder traits with `sig_type` `cawg.x509.cose` ([x509_credential_holder.rs](https://github.com/contentauth/c2pa-rs/blob/c2pa-v0.92.3/sdk/src/identity/x509/x509_credential_holder.rs)). There is a `cawg_x509_signer` settings block and a working example ([settings/mod.rs](https://github.com/contentauth/c2pa-rs/blob/c2pa-v0.92.3/sdk/src/settings/mod.rs), [cawg_identity.rs](https://github.com/contentauth/c2pa-rs/blob/c2pa-v0.92.3/sdk/examples/cawg_identity.rs)).
- **Identity claims aggregation: validate only.** The module has a signature verifier and credential types but no credential holder ([claim_aggregation/mod.rs](https://github.com/contentauth/c2pa-rs/blob/c2pa-v0.92.3/sdk/src/identity/claim_aggregation/mod.rs)). An application could implement the public `CredentialHolder` trait itself ([credential_holder.rs](https://github.com/contentauth/c2pa-rs/blob/c2pa-v0.92.3/sdk/src/identity/builder/credential_holder.rs)), but an aggregator service would still have to issue the credential.
- **Interim trust rule: implemented.** The settings comments describe the six S/MIME policy OIDs and the 31 March 2027 cut-off ([settings/mod.rs](https://github.com/contentauth/c2pa-rs/blob/c2pa-v0.92.3/sdk/src/settings/mod.rs)).
- **Caveats.** The module doc says it "Implements a subset of the CAWG identity assertion specification" and links version 1.1. The `identity` module is public but marked `#[doc(hidden)]` ([lib.rs](https://github.com/contentauth/c2pa-rs/blob/c2pa-v0.92.3/sdk/src/lib.rs)). Three optional fields are not supported: `expected_partial_claim`, `expected_claim_generator`, `expected_countersigners` ([cawg-identity.md](https://github.com/contentauth/c2pa-rs/blob/c2pa-v0.92.3/docs/cawg-identity.md)).

## 2. How it was made

### The IPTC vocabulary

Source: [IPTC Digital Source Type NewsCodes](https://cv.iptc.org/newscodes/digitalsourcetype/), read from the [JSON form](https://cv.iptc.org/newscodes/digitalsourcetype/?format=json&lang=en-GB). Release date in the file: 23 October 2024. Twenty terms, three retired. Every IRI is `http://cv.iptc.org/newscodes/digitalsourcetype/` plus the code below. Note the scheme is `http`, not `https`.

| Code | Name | Definition (exact) |
|---|---|---|
| `digitalCapture` | Digital capture sampled from real life | The media was captured from a real-life source using a digital camera or digital recording device |
| `computationalCapture` | Multi-frame computational capture sampled from real life | The media is the result of capturing multiple frames from a real-life source using a digital camera or digital recording device, then automatically merging them into a single frame using digital signal processing techniques and/or non-generative AI. Includes High Dynamic Range (HDR) processing common in smartphone camera apps. |
| `negativeFilm` | Digitised from a transparent negative | The media was digitised from a negative on film or other transparent medium |
| `positiveFilm` | Digitised from a transparent positive | The media was digitised from a positive on a transparency or other transparent medium |
| `print` | Digitised from a non-transparent medium | The media was digitised from a non-transparent medium such as a photographic print |
| `humanEdits` | Human-edited media | Augmentation, correction or enhancement by one or more humans using non-generative tools |
| `compositeWithTrainedAlgorithmicMedia` | Edited using Generative AI | Augmentation, correction or enhancement using a Generative AI model, such as with inpainting or outpainting operations |
| `algorithmicallyEnhanced` | Algorithmically-altered media | Modification or correction by algorithm without changing the main content of the media, initiated or configured by a human, such as sharpening or applying noise reduction |
| `digitalCreation` | Digital creation | Media created by a human using non-generative tools |
| `dataDrivenMedia` | Data-driven media | Digital media representation of data via human programming or creativity |
| `trainedAlgorithmicMedia` | Created using Generative AI | Digital media created algorithmically using an Artificial Intelligence model trained on captured content |
| `algorithmicMedia` | Pure algorithmic media | Media created purely by an algorithm not based on any sampled training data, e.g. an image created by software using a mathematical formula |
| `screenCapture` | Screen capture | A capture of the contents of the screen of a computer or mobile device |
| `virtualRecording` | Virtual event recording | Live recording of virtual event based on Generative AI and/or captured elements |
| `composite` | Composite of elements | Mix or composite of several elements, any of which may or may not be generative AI |
| `compositeCapture` | Composite of captured elements | Mix or composite of several elements that are all captures of real life |
| `compositeSynthetic` | Composite including generative AI elements | Mix or composite of several elements, at least one of which is Generative AI |
| `minorHumanEdits` | Retired 17 September 2024 | Use "humanEdits" instead. |
| `digitalArt` | Retired 17 September 2024 | Use "digitalCreation" instead. |
| `softwareImage` | Retired 14 June 2022 | Use more specific terms instead. |

C2PA adds two values of its own: `http://c2pa.org/digitalsourcetype/empty` and `http://c2pa.org/digitalsourcetype/trainedAlgorithmicData` ([2.2](https://spec.c2pa.org/specifications/specifications/2.2/specs/C2PA_Specification.html#_digital_source_type)). [2.2]

c2pa-rs 0.92.3 has a `DigitalSourceType` enum with these IRIs ([actions.rs](https://github.com/contentauth/c2pa-rs/blob/c2pa-v0.92.3/sdk/src/assertions/actions.rs)).

### How C2PA expects it

| Rule | Version | Source |
|---|---|---|
| A manifest has an actions assertion. For a file made from nothing, the first action is `c2pa.created`. "a corresponding digitalSourceType field, with an appropriate value, shall be recorded with the c2pa.created action". | [2.2] | [2.2, Actions](https://spec.c2pa.org/specifications/specifications/2.2/specs/C2PA_Specification.html#_mandatory_presence_of_at_least_one_actions_assertion) |
| For a file opened from an existing one, the first action is `c2pa.opened` with a `parentOf` ingredient. "No digitalSourceType field is required in conjunction with a c2pa.opened action." | [2.2] | Same section |
| "An action may include a digitalSourceType key, whose value shall be one of the terms defined by the IPTC or a C2PA specific value". So later edit actions can each carry their own value. | [2.2] | [2.2, Digital Source Type](https://spec.c2pa.org/specifications/specifications/2.2/specs/C2PA_Specification.html#_digital_source_type) |
| `softwareAgent` names "The software or hardware used to perform the action". In version 2 actions it is a map with `name`, optional `version`, `operating_system` and custom keys. "These fields are useful for when the softwareAgent is not the same program as the claim generator." | [2.2] | [2.2, SoftwareAgent](https://spec.c2pa.org/specifications/specifications/2.2/specs/C2PA_Specification.html#_softwareagent) |
| A model can also be described as an `inputTo` ingredient with `dataTypes` such as `c2pa.types.generator` and `c2pa.types.model.*`, a `description` and an `informationalURI`. The spec's example is "Joe's private generative AI model". | [2.2] | [2.2 specification](https://spec.c2pa.org/specifications/specifications/2.2/specs/C2PA_Specification.html), ingredient examples |
| The mandatory actions assertion must be a created assertion, not a gathered one. | [2.4] | [2.5 version history](https://spec.c2pa.org/specifications/specifications/2.5/specs/C2PA_Specification.html#_version_history) |
| An ingredient with no manifest of its own may carry a `digitalSourceType`. | [2.4] | Same |
| `c2pa.ai-disclosure` assertion. Required `modelType`. Optional `modelName` ("human-readable name of the AI model used"), `modelIdentifier` ("a URI, PURL, etc."), `contentProfile.humanOversightLevel` and `scientificDomain`. | [2.4] | [2.5, AI Disclosure](https://spec.c2pa.org/specifications/specifications/2.5/specs/C2PA_Specification.html#_ai_disclosure) |

There is no `c2pa.ai` field or assertion in 2.2. The string "ai-disclosure" does not occur in the 2.2 text.

`humanOversightLevel` has three values: `fully_autonomous`, `prompt_guided` and `human_validated`. The 2.5 text pairs them with source types: `trainedAlgorithmicMedia` with `prompt_guided` is "AI generation guided by human prompts", and `compositeWithTrainedAlgorithmicMedia` with `human_validated` is "AI edits applied and reviewed/approved by a human editor prior to release". For `digitalCreation` it says "No trained model invoked; AI Model Disclosure assertion is not attached" ([2.5, AI Disclosure](https://spec.c2pa.org/specifications/specifications/2.5/specs/C2PA_Specification.html#_ai_disclosure)). [2.4]

The spec's own example for `softwareAgent` names the application ("Joe's Photo Editor"), not a model ([2.2, Digital Source Type](https://spec.c2pa.org/specifications/specifications/2.2/specs/C2PA_Specification.html#_digital_source_type) and the example after it). Putting a model name and version there is allowed by the schema. Whether the C2PA intends it for model names: unconfirmed.

### Which values fit Paul's three statements

| Statement | Action | `digitalSourceType` | Where the model goes |
|---|---|---|---|
| Camera or human only | `c2pa.created` | `digitalCapture`. Use `computationalCapture` for a phone's multi-frame photo. Use `digitalCreation` for work drawn by a person with non-generative tools. | None |
| Human edits to a photo, no AI | `c2pa.edited` or a more specific action | `humanEdits`. Use `algorithmicallyEnhanced` for automatic sharpening or noise reduction. | None |
| Edited with AI help, model X | `c2pa.edited` or similar | `compositeWithTrainedAlgorithmicMedia` ("Edited using Generative AI"). Use `compositeSynthetic` when AI-made elements were combined with others. | `softwareAgent` name and version on that action [2.2]. Or an `inputTo` ingredient [2.2]. Or `c2pa.ai-disclosure` `modelName` [2.4]. |
| AI-generated, model X | `c2pa.created` | `trainedAlgorithmicMedia` ("Created using Generative AI") | Same three options |

The C2PA conformance programme's own signal rubrics use the same reading. `trainedAlgorithmicMedia` on `c2pa.created` is "Fully GenAI Media". `compositeWithTrainedAlgorithmicMedia` on `c2pa.created` is "Partly GenAI Creation". `digitalCapture` or `computationalCapture` is "Captured Media". `digitalCreation` is "Non-GenAI digital creation". The generative AI set for later actions is `trainedAlgorithmicMedia`, `compositeWithTrainedAlgorithmicMedia`, `compositeSynthetic` and `trainedAlgorithmicData` ([asset rubric composables](https://github.com/c2pa-org/conformance-public/tree/main/asset-rubrics/composables), [globals-signals.yml](https://raw.githubusercontent.com/c2pa-org/conformance-public/main/asset-rubrics/composables/globals-signals.yml), dated 6 August 2026).

### Three limits to state honestly

1. **Trace did not watch the file being made.** Actions in created assertions are statements by the claim signer. Under Local Signing that is the per-install certificate. So "camera only" in a Trace manifest is the user's declaration, recorded by Trace. It is not evidence from the camera.
2. **Organisation-attested statements go a different way.** The Organizational Identity Profile wants the organisation's assertions gathered and referenced by its identity assertion ([profile, section 3](https://cawg.io/organizational-identity-profile/1.0/#_assertion_types_and_references)). From 2.4 the mandatory actions assertion must be a created assertion ([2.5 version history](https://spec.c2pa.org/specifications/specifications/2.5/specs/C2PA_Specification.html#_version_history)). How an organisation should attest "how it was made" under both rules: unconfirmed. The CAWG metadata assertion can carry `Iptc4xmpExt:DigitalSourceType` as organisation-supplied metadata ([CAWG metadata 1.1](https://cawg.io/metadata/1.1/) mentions the field).
3. **Signing someone else's file.** If the file already has a manifest, the 2.2 rule is `c2pa.opened` with a `parentOf` ingredient, and no new source type claim. Trace already separates "created" from "published" for this reason (`src-tauri/src/c2pa.rs`, `SignAction`).

### How validators display these

| Validator | What it shows | Basis |
|---|---|---|
| C2PA UX guidance | Source disclosures "should objectively describe the core processes involved in the creation of an asset" and should be "clear and distinct to avoid confusion, particularly when describing whether an asset was fully generated or partially edited using a generative AI tool". They "could be displayed as part of L1". | Spec recommends. [C2PA UX Recommendations 2.2](https://spec.c2pa.org/specifications/specifications/2.2/ux/UX_Recommendations.html) |
| Verify, public code | AI detection looks at actions whose `digitalSourceType` contains "algorithmicmedia". That matches `trainedAlgorithmicMedia`, `compositeWithTrainedAlgorithmicMedia` and `algorithmicMedia`. It does not match `compositeSynthetic`. | Source shows. [generativeInfo.ts](https://github.com/contentauth/verify-site/blob/a09c33de417c4ed8f6ab4c621f0f802168dc910f/src/lib/selectors/generativeInfo.ts) |
| Verify, public code | Content summary: "This image was generated with an AI tool." or "This image combines multiple pieces of content. At least one was generated with an AI tool." An ingredient with a `c2pa.types.model` data type gives "This image was generated with a custom model." | Source shows. [ContentSummarySection.svelte](https://github.com/contentauth/verify-site/blob/a09c33de417c4ed8f6ab4c621f0f802168dc910f/src/routes/verify/components/DetailedInfo/ContentSummarySection/ContentSummarySection.svelte), [en-US.json](https://github.com/contentauth/verify-site/blob/a09c33de417c4ed8f6ab4c621f0f802168dc910f/locales/en-US.json) |
| Verify, public code | A line "AI tool used" shows the `softwareAgent` name of the AI action. It is shown when the signer is not on the official trust list, which is Trace's case. | Source shows. [ProcessSection.svelte](https://github.com/contentauth/verify-site/blob/a09c33de417c4ed8f6ab4c621f0f802168dc910f/src/routes/verify/components/DetailedInfo/ProcessSection/ProcessSection.svelte) |
| Verify, public code | Content summary "This is captured media." appears only when the manifest has exactly one action, that action is `c2pa.created`, and its source type contains `digitalCapture`, `compositeCapture` or `computationalCapture`. | Source shows. [asset.ts](https://github.com/contentauth/verify-site/blob/a09c33de417c4ed8f6ab4c621f0f802168dc910f/src/lib/asset.ts), [ContentSummarySection.svelte](https://github.com/contentauth/verify-site/blob/a09c33de417c4ed8f6ab4c621f0f802168dc910f/src/routes/verify/components/DetailedInfo/ContentSummarySection/ContentSummarySection.svelte) |
| Verify, public code | No summary sentence for `humanEdits`, `digitalCreation` or `algorithmicallyEnhanced`. Those files show the action list only. `c2pa.ai-disclosure` is not read. | Source shows. Same files |

So a model name written into `softwareAgent.name` is the one form the public Verify code would surface to a viewer today. Note the captured media rule: a second action in the manifest, such as a watermark action, would stop that sentence appearing.

## 3. AI use permissions

### Status of `c2pa.training-mining`

It is not in C2PA 2.x at all. The 2.0 change list (January 2024) says: "Removed the 'Training & Data Mining' assertion" ([2.2 version history](https://spec.c2pa.org/specifications/specifications/2.2/specs/C2PA_Specification.html#_version_history), [2.5 version history](https://spec.c2pa.org/specifications/specifications/2.5/specs/C2PA_Specification.html#_version_history)). It was removed, not deprecated. The same list removed "the deprecated Exif, IPTC and Schema.org metadata assertions".

### The replacement: `cawg.training-mining`

[CAWG Training and Data Mining Assertion 1.1](https://cawg.io/training-and-data-mining/1.1/), ratified 16 May 2025. Its normative reference is C2PA 2.2.

- Label: "A training and data mining assertion SHALL have a label of cawg.training-mining."
- Renaming: the C2PA 1.4 definition "used labels with the prefix c2pa. for the assertion itself and for the pre-defined training-mining-map entries" and "the labels have been changed to cawg. in this specification."

| Entry key | Meaning (exact) |
|---|---|
| `cawg.data_mining` | Can any text or data content be extracted from the asset for purposes of determining "patterns, trends, and correlations." |
| `cawg.ai_inference` | Can the asset be used as input to a trained AI/ML model for the purposes of inferring a result. |
| `cawg.ai_generative_training` | Can the asset be used as training data to an AI/ML model that could generate assets. |
| `cawg.ai_training` | Can the asset be used as data to train non-generative AI/ML models, such as those used for classification, object detection, etc. |

Fields, from the CDDL ([section 3.2](https://cawg.io/training-and-data-mining/1.1/#_schema_and_example)):

```
training-mining-map = {
    "entries"    : $training-mining-entries-map
    ? "metadata" : $assertion-metadata-map
}
training-mining-map-entry = {
    "use": $training-mining-choice,
    ? "constraint_info": tstr .size (1..max-tstr-length)
}
```

`use` is one of `allowed`, `notAllowed` or `constrained`. "In the absence of additional information, constrained shall be treated as equivalent to notAllowed." Custom entry keys are allowed, but "Labels beginning with the prefix cawg. are reserved".

One wrinkle in the spec: the prose calls the text field `constraints_info`, the CDDL calls it `constraint_info`. The CDDL is the schema, so `constraint_info` is the safer reading. Unconfirmed which CAWG intends.

The spec frames this as information, not enforcement. It "enables a human actor to provide a C2PA Manifest Consumer information about whether an asset with C2PA metadata may be used as part of a data mining or AI/ML training workflow" ([1.1](https://cawg.io/training-and-data-mining/1.1/)).

### What tools do with it

| Tool | Behaviour | Basis |
|---|---|---|
| Trace today | Writes label `c2pa.training-mining` with keys `c2pa.ai_generative_training`, `c2pa.ai_inference`, `c2pa.ai_training`, `c2pa.data_mining`. This is the removed 1.x form. The code comment cites "C2PA 2.1 §18.18" for it. That does not match the published 2.1 text, where 18.18 is "Font Information" and the string "training-mining" does not occur ([C2PA 2.1](https://spec.c2pa.org/specifications/specifications/2.1/specs/C2PA_Specification.html)). Trace also writes `stds.schema-org.CreativeWork`, which the 2.2 text lists as deprecated. | `src-tauri/src/c2pa.rs` in this repository (`training_mining_for_license` and the manifest builder) |
| c2pa-rs 0.92.3 | Its own CAWG example writes `cawg.training-mining` with `cawg.` keys, as a plain JSON assertion. | Source shows. [cawg_identity.rs](https://github.com/contentauth/c2pa-rs/blob/c2pa-v0.92.3/sdk/examples/cawg_identity.rs) |
| Verify, public code | A selector looks only for the label `c2pa.training-mining` and the four `c2pa.` keys, and sets a flag if any is `notAllowed`. It does not look for `cawg.training-mining`. No component under `src` reads that flag, so nothing is displayed. The strings "AI model usage" and "Do not use my content to train AI models" exist in the locale file but are not used by any component. | Source shows. [doNotTrain.ts](https://github.com/contentauth/verify-site/blob/a09c33de417c4ed8f6ab4c621f0f802168dc910f/src/lib/selectors/doNotTrain.ts), [asset.ts](https://github.com/contentauth/verify-site/blob/a09c33de417c4ed8f6ab4c621f0f802168dc910f/src/lib/asset.ts), [DetailedInfo.svelte](https://github.com/contentauth/verify-site/blob/a09c33de417c4ed8f6ab4c621f0f802168dc910f/src/routes/verify/components/DetailedInfo/DetailedInfo.svelte), [en-US.json](https://github.com/contentauth/verify-site/blob/a09c33de417c4ed8f6ab4c621f0f802168dc910f/locales/en-US.json) |

This is an awkward gap. The label the current standard defines is not the one the public Verify code looks for. The one it looks for is no longer in any current C2PA standard. And at this commit neither reaches the screen. We found no validator that displays `cawg.training-mining` to a viewer. Unconfirmed for the live site and for Adobe's tools.

### Coming next

A [CAWG Consent Assertion](https://cawg.io/consent/1.0-draft/) is listed as "Version 1.0 Draft 12 July 2026". CAWG describes it as letting "a creator or rights holder to express machine-readable declarations of permitted and prohibited use for a digital asset" ([CAWG specifications](https://cawg.io/specs/)). The published draft is an "Initial placeholder document" with no schema. Whether it will replace the training and data mining assertion: unconfirmed.

## 4. Watermark lookup

### The soft binding assertion

| Point | Version | Source |
|---|---|---|
| A soft binding is "A content identifier that is either (a) not statistically unique, such as a fingerprint, or (b) embedded as an invisible watermark in the identified digital content." | [2.5] wording | [2.5, section 2.3.14](https://spec.c2pa.org/specifications/specifications/2.5/specs/C2PA_Specification.html#_soft_binding) |
| "A soft binding assertion shall have a label of c2pa.soft-binding." | [2.2] | [2.2, Soft Binding](https://spec.c2pa.org/specifications/specifications/2.2/specs/C2PA_Specification.html#soft_binding_assertion) |
| Fields: `alg` (text), `blocks` (one or more, each with a `scope` and a `value`), optional `pad`, `pad2`, `name`, `alg-params`, `bindingMetadata`, `metadata`. `url` is "Unused and deprecated". Inside `scope`, `extent` is deprecated in favour of `region` and `timespan`. | [2.5] wording | [2.5, section 16.3.7](https://spec.c2pa.org/specifications/specifications/2.5/specs/C2PA_Specification.html#soft_binding_assertion) |
| `value` is a CBOR byte string "describing, in algorithm specific format, the value of the soft binding". | [2.5] wording | Same |
| The algorithm must be on the list. "All soft bindings shall be generated using one of the algorithms listed in the soft binding algorithm list". | [2.2] | [2.2, section 9.3](https://spec.c2pa.org/specifications/specifications/2.2/specs/C2PA_Specification.html#_soft_bindings) |
| That rule was relaxed "from normative (shall) to recommended (should)". | [2.4] | [2.5 version history](https://spec.c2pa.org/specifications/specifications/2.5/specs/C2PA_Specification.html#_version_history) |
| Adding a watermark is recorded with an action. In 2.2 it is `c2pa.watermarked`, and "a soft binding assertion shall also be included". | [2.2] | [2.2, Watermarking](https://spec.c2pa.org/specifications/specifications/2.2/specs/C2PA_Specification.html#_watermarking) |
| `c2pa.watermarked` is deprecated in favour of `c2pa.watermarked.bound` and `c2pa.watermarked.unbound`. | [2.3] | [2.5, Watermarking](https://spec.c2pa.org/specifications/specifications/2.5/specs/C2PA_Specification.html#_watermarking) |
| The bound action "should reference one or more of these corresponding soft binding assertions using the relatedAssertions field". | [2.4] | Same |
| "A Durable Content Credential is a Content Credential for which there exists one or more soft bindings that enable its discovery in a manifest repository." | [2.2] | [2.2, section 2.4.1](https://spec.c2pa.org/specifications/specifications/2.2/specs/C2PA_Specification.html#_durable_content_credential) |

c2pa-rs 0.92.3 has a typed `SoftBinding` assertion whose block `value` is bytes, constants for `c2pa.watermarked.bound` and `c2pa.watermarked.unbound`, and a `soft_binding.soft_binding_algorithms` setting ("List of soft binding algorithms to validate against") ([soft_binding.rs](https://github.com/contentauth/c2pa-rs/blob/c2pa-v0.92.3/sdk/src/assertions/soft_binding.rs), [actions.rs](https://github.com/contentauth/c2pa-rs/blob/c2pa-v0.92.3/sdk/src/assertions/actions.rs), [settings/mod.rs](https://github.com/contentauth/c2pa-rs/blob/c2pa-v0.92.3/sdk/src/settings/mod.rs), [docs.rs](https://docs.rs/c2pa/0.92.3/c2pa/assertions/struct.SoftBinding.html)).

### The algorithm list and TrustMark

The list lives at [sbal.c2pa.org](https://sbal.c2pa.org), which redirects to a JSON file. The submission repository is [c2pa-org/softbinding-algorithm-list](https://github.com/c2pa-org/softbinding-algorithm-list). On 1 December 2026 it had 83 entries.

| Identifier | `alg` | Type | Media | Entered | Resolution APIs listed |
|---|---|---|---|---|---|
| 4 | `com.adobe.trustmark.Q` | watermark | image | 17 May 2024 | None |
| 5 | `com.adobe.trustmark.C` | watermark | image | 17 May 2024 | None |
| 13 | `com.adobe.trustmark.P` | watermark | image | 5 February 2025 | None |
| 55 | `com.adobe.trustmark.F` | watermark | image | 14 October 2026 | None |

So Trace's intended `alg` is `com.adobe.trustmark.Q`.

**Payload format.** The list does not define one. The spec says: "The format of alg-params and value fields are algorithm specific and described via a human readable information page referenced by informationalUrl" ([2.5, Soft Binding Algorithm List](https://spec.c2pa.org/specifications/specifications/2.5/specs/C2PA_Specification.html#_soft_binding_algorithm_list)). For TrustMark that page is the [adobe/trustmark](https://github.com/adobe/trustmark/) repository.

What that repository shows:

- TrustMark carries 100 raw bits. `BCH_5` gives "61 bits (+ 35 ECC bits)". Version bits hold the schema: 0 is `BCH_SUPER`, 1 is `BCH_5`, 2 is `BCH_4`, 3 is `BCH_3` ([README](https://raw.githubusercontent.com/adobe/trustmark/main/README.md), [python/CONFIG.md](https://raw.githubusercontent.com/adobe/trustmark/main/python/CONFIG.md)).
- "To create a soft binding, TrustMark encodes a random identifier via one of the encoding types in the data schema" ([c2pa/README.md](https://raw.githubusercontent.com/adobe/trustmark/main/c2pa/README.md)).
- Adobe's only worked example writes the block value as text: the schema number, an asterisk, then the bits as "0" and "1" characters, for example `"2*0000001001..."` ([c2pa_watermark_example.py](https://raw.githubusercontent.com/adobe/trustmark/main/c2pa/c2pa_watermark_example.py), [manifest.json](https://raw.githubusercontent.com/adobe/trustmark/main/c2pa/manifest.json)). The example uses `BCH_4`, so the leading number there is 2. For `BCH_5` the same convention would give `1*` and 61 bits.

Two cautions on that example. It writes a text string where the spec schema says byte string. And it uses the `c2pa.watermarked` action, deprecated since 2.3. We found no normative statement of the TrustMark `value` format beyond this example. Unconfirmed.

**Signpost use.** TrustMark has a second C2PA role. With `BCH_SUPER` the payload can be "an integer identifier that describes the co-present watermark", taken from the algorithm list identifiers ([c2pa/README.md](https://raw.githubusercontent.com/adobe/trustmark/main/c2pa/README.md)). Not needed for Trace's design, but it explains the numeric identifiers.

### The resolution API and manifest repositories

**What it is.** "The soft binding resolution API is a Web API providing a standard way of retrieving C2PA Manifest stores from a soft binding resolution API endpoint given a soft binding value, a manifest identifier, or an asset. It also offers a standard API for manifest repositories with API endpoints to store C2PA Manifests and link them to soft binding identifiers." ([Soft Binding API, 2.5](https://spec.c2pa.org/specifications/specifications/2.5/softbinding/Decoupled.html)). It arrived as a supplementary specification in 2.2 ([2.5 version history](https://spec.c2pa.org/specifications/specifications/2.5/specs/C2PA_Specification.html#_version_history)). The table below is the 2.5 shape. Store, receipt and discovery routes were added in 2.4 and 2.5.

| Group | Routes | Notes |
|---|---|---|
| Query | `GET /matches/byBinding`, `POST /matches/byBinding`, `POST /matches/byContent`, `POST /matches/byReference` | "All services implementing the Soft Binding Resolution API shall implement at least one of the query routes." ([route overview](https://spec.c2pa.org/specifications/specifications/2.5/softbinding/Decoupled.html#_route_overview)) |
| Fetch | `GET /manifests/{activeManifestId}`, plus receipt routes | "All services implementing the Soft Binding Resolution API shall implement this route." |
| Store | `POST /manifests`, `POST /bindings`, `PUT /bindings`, `DELETE /manifests/{activeManifestId}` | Publishing routes [2.4] |
| Service | `GET /services/supportedAlgorithms`, `/services/status`, `/services/capabilities`, `GET /.well-known/c2pa-soft-binding-resolution` | Discovery endpoints [2.5] |

A `c2pa.repository-receipt` assertion can record "proof that a C2PA Manifest has been ingested by a C2PA Manifest Repository" ([2.5, Repository Receipt](https://spec.c2pa.org/specifications/specifications/2.5/specs/C2PA_Specification.html#_repository_receipt)). [2.4]

**Matching rule.** If a manifest is found in a repository, "the matcher shall ensure that all soft binding assertions in the located manifest match the soft bindings used to perform the discovery" ([2.5, Soft Binding Resolution API](https://spec.c2pa.org/specifications/specifications/2.5/specs/C2PA_Specification.html#_soft_binding_resolution_api)). The API document also suggests a cross-check: store a fingerprint in the manifest and compare it with the query image, which "mitigates the possibility of attacking the watermarking system to spoof (e.g., transfer) a watermark from one asset to another" ([Soft Binding API](https://spec.c2pa.org/specifications/specifications/2.5/softbinding/Decoupled.html)). That matters for TrustMark. Adobe's FAQ says the software "may be used to decode the watermark from one image and encode it in another" ([TrustMark FAQ](https://raw.githubusercontent.com/adobe/trustmark/main/FAQ.md)).

**Who runs repositories today.** Fifteen of the 83 list entries name a resolution API. The operators are Trufo, aiwatermark.com, Deepmark, BlockFact, Monolith, AIDR Studio, Etchv, OTTXP (Koltheia), Art Koffee and Jeevo ([live list](https://sbal.c2pa.org)). None is for TrustMark. We did not test whether any endpoint responds.

Adobe runs a "Content Credentials cloud". Verify's strings say publishing to it "makes Content Credentials recoverable", and Verify offers "Search for possible matches" based on "visual similarity" ([en-US.json](https://github.com/contentauth/verify-site/blob/a09c33de417c4ed8f6ab4c621f0f802168dc910f/locales/en-US.json)). The Verify build takes a manifest recovery base URL from configuration ([vite.config.js](https://github.com/contentauth/verify-site/blob/a09c33de417c4ed8f6ab4c621f0f802168dc910f/vite.config.js)). Whether that service speaks the C2PA resolution API, whether it resolves TrustMark values, and whether third-party signers can publish to it: unconfirmed.

**Can an organisation self-host one?** Yes, by the spec. One of its own use cases is a private repository: "The manifest is placed within a manifest repository maintained internally by Acme Corp" (UC5, [Soft Binding API](https://spec.c2pa.org/specifications/specifications/2.5/softbinding/Decoupled.html#_use_cases)). Another has a reader's software "interrogate well-known manifest repositories (e.g., from major news organizations, vendors of watermarking/tools)" (UC1).

Discovery is the hard part. There are three routes, and none works for a small organisation using TrustMark today.

| Discovery route | Position |
|---|---|
| The `softBindingResolutionApis` field on the algorithm's list entry | Only the algorithm owner can change an entry. A pull request "shall be submitted by an individual affiliated with the company owning the submitted proprietary algorithm or a maintainer of the submitted open source algorithm or its fork" ([list README](https://raw.githubusercontent.com/c2pa-org/softbinding-algorithm-list/main/README.md)). For TrustMark that is Adobe. |
| Federated lookup | A distributed ledger key-value store that maps a soft binding value to a repository endpoint ([Federated Lookup](https://spec.c2pa.org/specifications/specifications/2.5/softbinding/Decoupled.html#_federated_lookup)). No TrustMark entry points to one. Whether any is live: unconfirmed. |
| Validator configuration | A validator can be told which repositories to ask. That works inside Trace and for anyone who configures the same address. It does not reach other tools. |

So a self-hosted repository can make Trace-to-Trace lookup work. It would not make contentcredentials.org or another validator find the manifest.

## 5. What an ordinary viewer sees today

This is based on the public Verify code only, at commit `a09c33de` (23 June 2026), for a file signed in Local Signing mode. The viewer sees an orange warning banner saying the issuer could not be recognised. Below it the manifest is still shown: the signer name from the per-install certificate under "Issued by" (no "Conformant" badge), the signing date if the time stamp is accepted, the app name, the action list, any ingredients and camera metadata. If a generative AI source type is present there is one summary sentence and an "AI tool used" line with the `softwareAgent` name. If the only action is `c2pa.created` with a capture source type, the summary reads "This is captured media." Everything else stays in the raw manifest, as far as that code shows: the CAWG identity assertion and any organisation name in it, both training and data mining labels, `humanEdits` and similar non-AI source types as anything more than an action, `compositeSynthetic`, `c2pa.ai-disclosure`, and the `c2pa.soft-binding` assertion with its watermark ID. The live site and Adobe's Inspect tool may show more. We could not confirm either. ([verify-site at commit a09c33de](https://github.com/contentauth/verify-site/tree/a09c33de417c4ed8f6ab4c621f0f802168dc910f), [DetailedInfo.svelte](https://github.com/contentauth/verify-site/blob/a09c33de417c4ed8f6ab4c621f0f802168dc910f/src/routes/verify/components/DetailedInfo/DetailedInfo.svelte), [ProcessSection.svelte](https://github.com/contentauth/verify-site/blob/a09c33de417c4ed8f6ab4c621f0f802168dc910f/src/routes/verify/components/DetailedInfo/ProcessSection/ProcessSection.svelte), [asset.ts](https://github.com/contentauth/verify-site/blob/a09c33de417c4ed8f6ab4c621f0f802168dc910f/src/lib/asset.ts), [en-US.json](https://github.com/contentauth/verify-site/blob/a09c33de417c4ed8f6ab4c621f0f802168dc910f/locales/en-US.json))

## Open questions

Things we could not confirm from a primary source on 1 December 2026.

**Identity**

1. What the deployed contentcredentials.org Verify site shows for a `cawg.identity` assertion, and whether the live site matches the public repository at all. The public source has no CAWG code. A test file loaded into the live site would settle it.
2. What Adobe Content Authenticity Inspect shows for X.509 and aggregated identities. Adobe's help pages refused automated reading.
3. Whether a validator that shows CAWG identity will show a trusted organisation when the claim signer is `signingCredential.untrusted`. The spec allows it. No display evidence either way.
4. Which key usage and certificate policy SSL.com's CAWG certificates carry, and so whether they stay trusted after 31 March 2027.
5. What replaces the interim S/MIME rule after 31 March 2027. The CAWG Certificate Policy is a draft with no identifier, and we found no CAWG trust list.
6. Prices for organisation-validated S/MIME certificates from CAs other than SSL.com, and any nonprofit discount.
7. Cost and eligibility detail for the IPTC Origin Verified News Publishers List.
8. Whether Adobe's identity claims aggregator covers organisations or domains, and whether a third-party signing tool can use it.
9. Whether the identity 1.3 drafts (vc-vp, vlei, governance) or 1.4 will add a route suited to small organisations, and when.
10. Whether c2pa-rs 0.92.3 follows identity 1.2 or 1.3 in full. Its module doc links 1.1 and says "subset".
11. Which specification version a Trace manifest is treated as by other validators. c2pa-rs 0.92.3 does not write a `specVersion` by default.

**How it was made**

12. Whether C2PA intends `softwareAgent` to name an AI model, or only the application.
13. How an organisation should attest "how it was made" under the Organizational Identity Profile once actions must be created assertions (2.4 onward). The profile pins 2.2 and 2.3 only. A 1.1 draft of the profile exists and was not read.
14. How validators treat a `c2pa.ai-disclosure` assertion (2.4) inside a claim written as 2.2.
15. What any validator shows for `humanEdits` or `digitalCreation`. The public Verify code has a sentence for capture types only, and only for single-action manifests.

**AI permissions**

16. Whether any validator displays `cawg.training-mining`, or the old `c2pa.` label. The public Verify code computes a flag from the old label and never displays it.
17. Whether the field is `constraint_info` (CDDL) or `constraints_info` (prose) in CAWG's intent.
18. What the CAWG Consent Assertion will contain and whether it supersedes training and data mining. The draft is a placeholder.

**Watermark lookup**

19. The normative format of the TrustMark soft binding `value`. Adobe's example uses a text string of the form schema, asterisk, bits. The spec says byte string.
20. Whether Adobe's Content Credentials cloud implements the C2PA resolution API, resolves TrustMark values, or accepts manifests from third-party signers.
21. Whether Adobe would add a third-party resolver to the TrustMark list entries, or whether C2PA would accept a separate entry for a fork.
22. Whether any federated lookup store is live.
23. Whether the fifteen listed resolution endpoints respond. None was tested.
