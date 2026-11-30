# SR-34 re-check: c2pa-rs 0.91.3 to 0.92.3

**Date**: 30 November 2026
**Conformance record**: 019d8d83-ed1c-787c-920c-8fad67b55cbe (C2PA
Validator, specification 2.2, image/jpeg, image/png, image/tiff, image/webp)
**Change under test**: Jura Trace moves from c2pa-rs 0.91.3 to 0.92.3
(feature set unchanged: `file_io` only).
**Status**: validator results unchanged on every file tested, after one fix
to how Trace registers its trust lists. The 217-image golden set has not yet
been run on this build, so this re-check is not complete. See "Open items".

## Why this re-check

The Validator conformance record was awarded against an earlier c2pa-rs.
Every move to a new c2pa-rs minor version can change validation results, so
each one is re-checked against the record before release. c2pa-rs 0.92.0
(11 November 2026) also removed every API that 0.91 marked deprecated.

## What changed in c2pa-rs

Read from the release notes for 0.91.4 to 0.92.3. The changes that can
affect a validator's results:

- **Time-stamp trust.** A time-stamp is now checked against time-stamping
  (`tsa`) trust anchors only, even when none are configured. A signer
  (`manifest`) anchor can no longer vouch for one (c2pa-rs #2817, #2951;
  on the 0.91 line from 0.91.9).
- **Signer trust.** Claim signers are checked against `manifest` anchors
  only. Certificate key usage rules are enforced (#2972). The configured
  EKU list is honoured, and the built-in EKU list is kept by default
  (#2755, #2854).
- **Data hash.** A `c2pa.hash.data` exclusion that does not match the
  manifest store's real location is rejected with
  `assertion.dataHash.mismatch` (#2653). Box-hash manifests with a
  truncated box list, or with data after the last box, are rejected
  (#2668, #2949).
- **Time-stamps and OCSP.** The time-stamp `genTime` is the attested time
  (#2816). Time-stamp signed attributes are verified as encoded (#2815).
  RFC 3161 time-stamps with a SHA-1 message imprint are ignored (#2830).
  OCSP responses with a future `thisUpdate`, stale responses without a
  trusted time-stamp, and unusable stapled responses are handled
  differently (#2820, #2821, #2822, #2921).
- **Status reporting.** `claimSignature.validated` is no longer reported
  once the signing credential has been rejected (#2852).
  `claimSignature.insideValidity` is no longer reported together with
  `claimSignature.outsideValidity` (#2853). An expired CA certificate is
  reported as `claimSignature.outsideValidity` (#2819).
- **CAWG identity.** The CAWG interim certificate policy and its
  31 March 2027 cutoff are enforced (#3024). Mismatch reporting for
  identity assertions changed (#2713).
- **JSON reports.** CBOR byte strings and numeric arrays are kept as they
  are in JSON output (#2672, #2998). A hash inside an assertion's JSON can
  now appear as an array of numbers or as `b64'...'` instead of a base64
  string.
- **Signing.** Under the Edit intent, an actions assertion that is not
  marked as created is written among the gathered assertions, and a
  separate created actions assertion is made for the `c2pa.opened` action
  (#2720, #2782). OCSP stapling at signing is opt-in; nothing is fetched by
  default.

## Changes to Jura Trace

1. **Deprecated calls.** A build of Jura Trace on 0.91.3 with deprecation
   warnings on (all targets, `api` and `cli` features on top of the
   defaults) gave no warnings. Trace called none of the APIs 0.92 removes.
   The build on 0.92.3 needed no API change, with the default features and
   with `api` and `cli`.
2. **Time-stamp trust anchors.** Trace passed all four vendored trust
   lists (175 certificates) to c2pa-rs as one `manifest` anchor. On 0.92
   that left no `tsa` anchor, so every time-stamp read `timeStamp.untrusted`.
   For the Google Pixel test vector, whose signing certificate has expired,
   this turned a valid manifest into an invalid one
   (`signingCredential.expired` and `signingCredential.untrusted`). Trace
   now also registers the C2PA TSA trust list and the interim trust list's
   anchors as a `tsa` anchor. The `manifest` anchor is unchanged, so signer
   trust is checked against the same 175 certificates as before. The
   interim anchors are needed because Trace's own signatures are
   time-stamped by DigiCert's public TSA, whose root is on the interim
   list, not the C2PA TSA list.
3. **Published mode.** Trace's own actions assertion is now marked as
   created. Without that, 0.92 wrote two actions assertions for a
   published file (`c2pa.opened` in one, `c2pa.published` in the other).
   With it, the file has one actions assertion with `c2pa.opened` then
   `c2pa.published`, as before. The assertion, and the parent ingredient
   it points to, are now listed among the claim's created assertions
   rather than its gathered ones. Validation of files Trace signs is
   unchanged: the same status codes, before and after, for a created file,
   a published unsigned file and a published signed file.

## What was tested

| Test | 0.91.3 | 0.92.3 |
|---|---|---|
| Rust library tests | 624 passed | 624 passed (after the fixes below) |
| Integration tests (API, headless API) | 34 passed, 1 ignored; 5 passed | 34 passed, 1 ignored; 5 passed |
| C2PA module tests, of the above | 96 passed | 96 passed |
| Clippy, `-D warnings`, default and `api,cli` features, all targets | not re-run | clean |
| `cargo audit` | passes (1 dated ignore) | passes (same ignore, same warnings) |

Before the two fixes, four library tests failed on 0.92.3: the Google
Pixel trust test (time-stamp untrusted) and three Published-mode tests
(`c2pa.published` was no longer in the first actions assertion). After
them, all pass. Two trust-configuration tests were rewritten for the new
layout: one now checks that there is a `manifest` anchor with all 175
certificates and a `tsa` anchor with the time-stamping certificates, and
the other (renamed `manifest_anchor_matches_the_legacy_setting`) checks
that the `manifest` anchor is still exactly what the pre-v1.3.0 setting
produced.

The C2PA module tests include the test vectors in `test-vectors/` (OpenAI,
Google Pixel with an expired certificate, c2pa-rs reference PNG, tampered,
stripped, unsigned, and Trace-signed JPEG and PNG), the BL-C2PA-004
unsigned-bytes calibration on Trace-signed JPEG, PNG, TIFF and WebP files,
and the Published-mode action tests.

Two further checks were run locally and are not in the test suite:

- The two exclusion layouts from BL-C2PA-004 were rebuilt on both versions.
  Trace flags both as leaving part of the image unsigned, on 0.91.3 and on
  0.92.3. c2pa-rs 0.92.3, like 0.91.3, reports only the informational
  `assertion.dataHash.additionalExclusionsPresent` for the second layout,
  so Trace's own check is still needed.
- The bytes excluded by the data hash, and the size of the manifest store,
  were recorded for every signed file below. They are identical on both
  versions, so the JSON path Trace reads them from did not change.

## Validation output, before and after

Twenty files: the 8 test vectors, the 8 files of the conformance evidence
bundle (signed and unsigned, in JPEG, PNG, TIFF and WebP) and the 4 images
of the public sample pack. For each, the c2pa-rs validation state, the
active manifest's success, informational and failure codes, each
ingredient's codes, and Trace's own `isValid`, `validAtSigning` and
`unsignedBytes` were compared.

| File | c2pa-rs state | Trace `isValid` | Changed |
|---|---|---|---|
| c2pa_rs_reference.png | Invalid | true | ingredient codes, see 1 |
| openai_generated.png | Trusted | true | informational code, see 2 |
| pixel_expired_cert.jpg | Trusted | true | no |
| tampered.jpg | Invalid | false | no |
| valid_jpeg.jpg | Valid | true | no |
| valid_png.png | Valid | true | no |
| stripped.jpg, unsigned.jpg | no manifest | | no |
| evidence bundle, signed JPEG, PNG, TIFF, WebP | Invalid | false | no |
| evidence bundle, unsigned sources | no manifest | | no |
| sample pack, ai-generated-openai.png | Trusted | true | informational code, see 2 |
| sample pack, jura-trace-signed.jpg | Valid | true | no |
| sample pack, authentic.jpg, resaved-uncertain.jpg | no manifest | | no |

The signed evidence-bundle files were already invalid on 0.91.3, as they
have been since c2pa-rs 0.90 (`assertion.action.malformed`: their
`c2pa.created` action has no `digitalSourceType`). That is recorded in the
bundle's README and is not a result of this change.

Every validation state, every `isValid`, `validAtSigning` and
`unsignedBytes` value, and every failure code is the same on both versions.
Three differences remain, each a deliberate change in c2pa-rs:

1. **c2pa_rs_reference.png**, one ingredient: `claimSignature.validated`
   is no longer reported, because that ingredient's signing credential is
   rejected (`signingCredential.invalid`). c2pa-rs #2852. The active
   manifest and Trace's result are unchanged.
2. **OpenAI image** (test vector and sample pack): a new informational
   `signingCredential.ocsp.skipped`. Trace does not fetch OCSP responses,
   so revocation is not checked. c2pa-rs now says so for this file, as it
   already did for the others.
3. **Assertion JSON**: hashes inside some assertions are shown as an array
   of numbers or as `b64'...'` instead of a base64 string (c2pa-rs #2672,
   #2998). The values are the same; only their JSON form changed. This
   affects the raw assertion view, not any validation result.

The explanation strings were compared too. Apart from the codes above, the
only change is that a trusted time-stamp's explanation now names the trust
anchor `system_tsa_anchors` instead of `system_anchors`. Trace's interface
reads explanation text in one place, to tell a data hash exclusion failure
from other failures, and that wording ("data hash exclusion does not match
the manifest location in the asset") is the same in both versions.

## Open items

- **The 217-image golden set has not been run on this build.** Until it
  has, and matches the 0.91.3 results, this re-check is not complete and
  the conformance claim is not re-confirmed.
- **CAWG identity display.** Since c2pa-rs 0.91 no CAWG identity issuer is
  trusted by default, so a CAWG identity assertion will read
  `cawg.ica.untrusted_issuer` (informational) or
  `cawg.x509.credential.untrusted` (a failure code). c2pa-rs scopes CAWG
  failures to the identity assertion and does not let them make the
  manifest invalid. Trace's own validity rule treats any failure code other
  than `signingCredential.untrusted` and `signingCredential.expired` as
  invalid, so a manifest with an unchecked CAWG identity could read as
  invalid in Trace while c2pa-rs reads it as valid. This was found by
  reading the code; none of the files above carries a CAWG identity
  assertion, so it has not been seen on a real file. A decision is needed
  on what Trace shows: "not checked" rather than "untrusted", and whether
  CAWG codes should be kept out of the manifest's validity.
- **Which certificates are trusted for what.** The `manifest` anchor
  still contains the C2PA TSA list, so a claim signer that chains only to
  a time-stamping root is still reported as trusted, and the `tsa` anchor
  contains the whole interim list, including signer roots. That keeps
  results identical to 0.91.3, but it is not the separation c2pa-rs now
  aims for (its validator test cases include a signer on the TSA list
  only and a TSA on the wrong list). Whether to split the lists strictly
  needs a decision and a re-run of these checks.
- **Not yet checked.** A file signed on 0.92.3 read by the shipped 0.91.3
  build; signing with a time-stamp requested while offline (0.92 changed
  time-stamp retries and added a default HTTP timeout); the third-party
  licence list for the three crates the upgrade adds (`constant_time_eq`,
  `curve25519-dalek` 5.1.0, `fiat-crypto`).
- **Pre-existing difference, not changed here.** For c2pa_rs_reference.png
  c2pa-rs reports the manifest as Invalid because of a failure in an
  ingredient, while Trace's `isValid`, which looks at the active manifest
  only, is true. This was the same on 0.91.3.
