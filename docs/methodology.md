This page is kept in jura-trace-dev; the copy in jura-trace is updated with each release. It describes only what is switched on in v1.3.0. The methodology for an earlier version is in that version's tag.

# Jura Trace: how it works, a technical overview

*A two-page overview for journalists, funders, partners and conformance assessors. Current as of Jura Trace v1.3.0, released 13 December 2026.*

## Summary

Jura Trace shows evidence about a digital image so that a person can decide what to make of it. It reads Content Credentials (C2PA), runs 15 forensic checks, gives one reading from an AI image check, and combines these into a number out of 100 with the reasons beside it. It does not say that an image is genuine or that it is not. Everything runs on your own computer, apart from a short list of optional connections (section 5).

Jura Trace is free software under AGPL-3.0-or-later. Copyright is held by Paul Griffiths, and Jura Labs CIC publishes it with his permission ([LICENSE](https://github.com/Jura-Labs/jura-trace-dev/blob/main/LICENSE), [NOTICE](https://github.com/Jura-Labs/jura-trace-dev/blob/main/NOTICE)). The source is at [github.com/Jura-Labs/jura-trace-dev](https://github.com/Jura-Labs/jura-trace-dev). Every figure below names the file it comes from.

## 1. Content Credentials (C2PA)

**Conformance.** Jura Trace is a C2PA Validator-Conformant product: record `019d8d83-ed1c-787c-920c-8fad67b55cbe`, specification 2.2, for JPEG, PNG, TIFF and WebP. Conformance was reached on 6 May 2026 and the record has been publicly listed since 31 May 2026 ([README](https://github.com/Jura-Labs/jura-trace-dev/blob/main/README.md), [evidence bundle](https://github.com/Jura-Labs/jura-trace-dev/blob/main/docs/c2pa-conformance/evidence-bundle/README.md)). The record was awarded against an earlier build. Each later move to a new c2pa-rs version is re-checked against it before release, and the last two re-checks are written up in [`sr-34-recheck-c2pa-0.92.md`](https://github.com/Jura-Labs/jura-trace-dev/blob/main/docs/c2pa-conformance/sr-34-recheck-c2pa-0.92.md) (c2pa-rs 0.91.3 to 0.92.3, then 0.92.5).

**Trust lists bundled in the app** (`src-tauri/trust-list/`, last fetched 1 December 2026, reported in each result as `provenance.trustListFetched`; [README](https://github.com/Jura-Labs/jura-trace-dev/blob/main/src-tauri/trust-list/README.md)):

| List | Certificates | Status |
|---|---|---|
| C2PA trust list, signing | 34 | Current |
| C2PA trust list, time-stamp authorities | 24 | Current |
| Interim Trust List, anchors and end-entity allowlist | 27 and 115 | Frozen by the CAI on 1 January 2026, kept for content signed before then |

A signer on the C2PA or Interim list counts as positive evidence. A signer on neither list gets its own label, nothing is added to the score, and the result says so. Each result states which list vouches for the signer (`src-tauri/src/c2pa.rs`, `TrustSource`).

**Signing.** Jura Trace signs with Local Signing. It makes a certificate on your computer and signs with it, so other tools show the signer as not trusted. This is expected, and the signature itself is still intact. Signing sends a hash of the signature, never the file, to a time-stamp service, `http://timestamp.digicert.com`. The request goes over plain HTTP, so a network observer can see that something was signed and when, though not what. That service is not on the C2PA list of trusted time-stamp services (`src-tauri/src/c2pa.rs`, `TSA_URL`; [Protect help](https://github.com/Jura-Labs/jura-trace-dev/blob/main/ui/src/routes/help/protect/+page.svelte)).

**What a valid credential means.** The file has not changed since it was signed. It does not show that the picture is true, and a signer chooses what to declare. A credential that declares AI generation lowers the score whoever signed it. Credentials are often lost when a picture is shared, so none found tells you nothing.

**Revocation and credentials stored online.** Jura Trace does not ask certificate authorities whether a certificate has been withdrawn: no OCSP or CRL request is made in either network mode, and only a response stapled inside the file is read, offline (`src-tauri/src/c2pa.rs`, near line 2643). A withdrawn or stolen key can therefore still give a valid reading. Credentials that a file keeps online, at an address written in the file, are fetched only in Enhanced mode, and they are reported but never scored. In Standard mode the result says they were not read ([CHANGELOG](https://github.com/Jura-Labs/jura-trace-dev/blob/main/CHANGELOG.md), v1.3.0). Enhanced is the default.

## 2. Forensic checks

Jura Trace 1.3 has **15 forensic checks: 14 for images and 1 for PDFs**. In a Deep check of a JPEG, 11 image checks run automatically (8 for other image formats); 3 more are started by you and do not change the score. A PDF gets its own details check. Reading Content Credentials and the watermark lookup are provenance checks, counted apart. The app offers two modes. **Quick** runs 4 image checks: camera metadata, ELA (JPEG only), the AI classifier and the AI image comparison. It also reads Content Credentials and looks for a watermark. **Deep** runs everything in Quick, plus noise, copy-move, JPEG ghost, regional ELA, colour temperature, DCT and Fourier: 11 image checks in all (8 for a file that is not a JPEG). From a Quick or Deep result you can also start the 3 on-demand checks yourself: neighbouring pixels, shadow consistency and splice boundary. [`docs/forensic-checks.md`](https://github.com/Jura-Labs/jura-trace-dev/blob/main/docs/forensic-checks.md) gives each check in detail, with its sources and what it cannot tell you. The lineup comes from `MODE_MATRIX` in `src-tauri/src/gen_detectors.rs` and, for DCT and Fourier, `engine_detectors_expected` in `src-tauri/src/verify/pipeline.rs`.

| Group | Checks |
|---|---|
| Automatic in Deep (11) | Camera metadata, ELA, noise, copy-move, AI classifier, AI image comparison, JPEG ghost, regional ELA, colour temperature, DCT, Fourier |
| On demand (3) | Neighbouring pixels (NPR, after Tan et al., CVPR 2024), shadow consistency, splice boundary |
| PDF (1) | PDF details: producer, creation and change dates, software named, signatures, AI tools named in metadata |
| Provenance, counted apart (2) | Content Credentials, watermark |

DCT, Fourier and the three on-demand checks are shown but never change the score. For video and audio files, only Content Credentials are read. A PDF gets a band from its credentials and its own producer details, and never reaches High Trust.

## 3. The score

The score is a number from 0 to 100 that summarises what the checks found. Higher means fewer signs of editing or AI. It is not a probability and not a ruling. The bands are High Trust (70 and above), Uncertain (40 to 69) and Low Trust (under 40), plus Inconclusive when the main image checks did not run. The band comes from the number and written rules, and no language model sets it (`src-tauri/src/verify/verdict.rs`).

In short: camera metadata counts for 0.2 and the forensic reading for 0.8, adjusted for Content Credentials. The forensic reading is the lowest of the manipulation checks, the AI reading and the regional checks, so one strong sign is not averaged away. Caps then apply, for example for a declared AI source, a synthetic AI reading, or a small image, and the result names the cap that set the score. [`docs/scoring.md`](https://github.com/Jura-Labs/jura-trace-dev/blob/main/docs/scoring.md) lists every constant with its line in `src-tauri/src/verify/trust.rs`, and works five examples, including a High Trust result that is wrong.

## 4. The AI image check (B2)

The AI image check gives one reading, from 0 to 1, for how closely a still image resembles AI-generated images. It blends three sources, 0.50 the B2 probe, 0.30 GBM v4 and 0.20 image heuristics. It reads as synthetic above 0.66 and as "Looks like a camera photo" below 0.25 (`sidecar/app/services/deepfake.py`).

- **B2 probe**. Three image models (CLIP, PE-Core, Community Forensics) feed a logistic regression. Results name it `b2-probe-clip-pecore-commfor-2026-12`. SHA-256 `de7c39875aa14ad5da58f89fc3719cdd6eca92469783c2408c0a84b2a643186a`.
- **GBM v4**, a classifier on 80 forensic features, unchanged since v1.0.0. SHA-256 `512def7ec62cbeb023c5343859a15606a02742d48b1fca31df11667c0b9ba14a`.
- **Learned content gate**, which sets the AI checks aside for scans and screenshots. SHA-256 `b9d26881a69fa6ef6dd8dc96fbabb669c5db2acfe7b1c952709a7345fe140989`.

Cards: [B2 probe](https://github.com/Jura-Labs/jura-trace-dev/blob/main/docs/model-cards/b2-probe.md), [GBM v4](https://github.com/Jura-Labs/jura-trace-dev/blob/main/docs/model-cards/gbm-v4.md). Test log: [`docs/calibration/b2-sealed-exam-log.md`](https://github.com/Jura-Labs/jura-trace-dev/blob/main/docs/calibration/b2-sealed-exam-log.md).

**How well it works.** Each result below comes from one test set, was scored once on the build that ships, and is never combined with another. Flagged means put at Low Trust. The test sets are small, so every figure is indicative.

- **MNW**, an outside benchmark of AI images from 89 tool folders (about 22,250 images), used for evaluation only. About 64% were flagged overall. For tools Jura Trace had not been trained on, about 66 to 68% were flagged (the range is because some folders cannot be sorted cleanly into seen and unseen families). None was put at High Trust, partly because of a rule that holds files with no camera details and no trusted credentials below High Trust. MNW prompted two of the fixes, so it is not a blind test of those.
- **Synthbuster**, an outside benchmark of clean AI images from 8 generators: about 93% flagged (1,858 of 2,000), none at High Trust. Of the two generators not trained on, GLIDE scored 97% and DALL-E 2 57%. On RAISE camera photographs, 0.3% were flagged.
- **Our own sealed real photographs**, in 10 groups: 1.1% flagged (32 of 2,872), against 4.1% (117 of 2,872) in v1.2.0. No group was worse than v1.2.0. Stock photographs went from 30% to 9%.

## 5. Network behaviour

Models and trust lists are bundled, so a check needs no internet connection. Optional connections are listed here, and every one is recorded in Settings, Network activity (host only, never the content; 90 days, at most 5,000 rows). Enhanced is the default and Standard turns the automatic calls off (`src-tauri/src/network_mode.rs`).

| Call | Goes to | Enhanced | Standard |
|---|---|---|---|
| Update check, once a day | `juralabs.org`, with the system, architecture, install type and version | On | Off, button still works |
| Historical weather | `archive-api.open-meteo.com`, with location and date | On | Off |
| Credentials stored online | The address written in the checked file | On | Off |
| Watched Locations | Addresses you list | On | Off |
| Signing time-stamp | `timestamp.digicert.com`, a hash only, plain HTTP | On | Asked once |
| Reverse image search | Google Vision, with your own key and a confirmation for each image | Off until you add a key | Refused |

Feedback is by email only. There is no telemetry (`src-tauri/src/telemetry/mod.rs` holds no network code). Our update service counts update checks and installer downloads each day, by platform, install type and version or by installer. It records no IP address, user agent, header or identifier, so one install cannot be told apart from another, and each daily count is deleted after 100 days (`infrastructure/cloudflare-worker-updater/src/index.ts`). The web view may only reach the local app (`src-tauri/tauri.conf.json`, content security policy), and the analysis engine listens on `127.0.0.1` only. Certificate revocation is not checked (section 1).

## 6. Reproducibility

**Published:** the source (AGPL-3.0-or-later); the probe, content gate and GBM weights in `models/`; SHA-256 hashes of every model file, checked when the app loads them, with the two image-encoder hashes in [`scripts/b2-model-sha256.manifest`](https://github.com/Jura-Labs/jura-trace-dev/blob/main/scripts/b2-model-sha256.manifest) (the encoders are release assets); the training, evaluation and calibration scripts ([`train_univfd_probe.py`](https://github.com/Jura-Labs/jura-trace-dev/blob/main/scripts/train_univfd_probe.py), [`train_classifier.py`](https://github.com/Jura-Labs/jura-trace-dev/blob/main/scripts/train_classifier.py), [`evaluate_classifier.py`](https://github.com/Jura-Labs/jura-trace-dev/blob/main/scripts/evaluate_classifier.py)); the model cards and test log; three CycloneDX software bills of materials with each release; a signed build attestation and `SHA256SUMS.txt` for files built by the release workflow ([SECURITY.md](https://github.com/Jura-Labs/jura-trace-dev/blob/main/SECURITY.md#verifying-a-download)). Two caveats: some macOS files are built by hand and carry a checksum but no attestation, and the exact scoring scripts and per-file outputs for the MNW and Synthbuster runs are not yet published.

**Not published:** training images, and the sealed test lists. Training images and sealed lists are never uploaded anywhere: Jura Labs publishes weights and code only, and a sealed list stops being a test once it is public. The probe was trained partly on non-commercial and research-only data, and its weights are published under AGPL-3.0-or-later. The model card lists the sources at licence level.

## 7. Known limits

- A score is evidence, not a ruling. Low Trust and High Trust are both reasons to look closer, and a person decides.
- Camera details copied from a real photograph onto an AI image can pass the camera checks. In a development test, about 8% of such images reached High Trust, against about 15% in v1.2.0. That is not a sealed result.
- AI-edited and inpainted images were the weakest group on MNW. Images altered on purpose to fool the check, and generators released after MNW was gathered, are not covered.
- The AI check is less reliable on small images. It sets itself aside for screenshots and scans, which have not yet been measured on new test images. Darker-skinned people in camera photographs have not yet been measured for false alarms, so do not read a Low Trust result on such a photograph as evidence on its own.
- No sealed test of AI images that went through chat apps exists.
- Stock photographs are the real group most likely to be flagged (9%).
- Certificate revocation is not checked, and the signing time-stamp is not C2PA-listed.

## 8. References

- C2PA specification 2.2: <https://spec.c2pa.org/specifications/specifications/2.2/specs/C2PA_Specification.html>
- C2PA Conforming Products List: <https://spec.c2pa.org/conformance-explorer/>
- Ojha, Li and Lee (2023), "Towards Universal Fake Image Detectors that Generalize Across Generative Models", CVPR 2023: <https://arxiv.org/abs/2302.10174>
- Tan et al. (2024), "Rethinking the Up-Sampling Operations in CNN-based Generative Network for Generalizable Deepfake Detection", CVPR 2024
- Park and Owens, Community Forensics (OwensLab/commfor-model-384)
- Bammey (2023), Synthbuster, IEEE Open Journal of Signal Processing; Dang-Nguyen et al. (2015), RAISE, ACM MMSys; MNW, IEEE Intelligent Systems 2026, doi 10.1109/MIS.2026.3668398
- Berkeley Protocol on Digital Open Source Investigations: <https://www.ohchr.org/en/publications/policy-and-methodological-publications/berkeley-protocol-digital-open-source>

## 9. Contact

Questions and feedback: feedback@juralabs.org. Security reports: hello@juralabs.org (see also [SECURITY.md](https://github.com/Jura-Labs/jura-trace-dev/blob/main/SECURITY.md)). Website: <https://juralabs.org>.

*Jura Labs is a UK Community Interest Company (Companies House 17117467), an asset-locked non-profit.*
