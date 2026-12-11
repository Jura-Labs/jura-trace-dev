# Model card: B2 AI image probe (CLIP, PE-Core and Community Forensics features)

Documentation version 0.2 (draft), 9 December 2026. Describes the probe
in Jura Trace v1.3.0. Results name this card as their evaluation
reference (`threshold_basis`). It replaces the v10onnx probe described in
[v10onnx.md](v10onnx.md); the other detection model,
[GBM v4](gbm-v4.md), is unchanged.

Structured like the v10onnx card, following NIST's public-facing AI
documentation zero draft (July 2026) and NIST AI 300-1 initial public
draft, Table 2. It is not an attestation of conformity to that draft.

## 1. Identifying descriptors

| Field | Value | Source |
|---|---|---|
| Name | B2 AI image probe | |
| Version identifier in results | `b2-probe-clip-pecore-commfor-2026-12` | `sidecar/app/services/clip_detector.py` (`_B2_MODEL_VERSION`) |
| Shipped files | `univfd_probe_b2.joblib` (probe), `pe-core-b16-224-features-fp16.onnx`, `commfor-vits16-384-features-fp16.onnx` (encoders); the CLIP encoder is shared with v10onnx | `models/`; encoders from the `model-assets-b2-v1` release |
| SHA-256 of the probe | `de7c39875aa14ad5da58f89fc3719cdd6eca92469783c2408c0a84b2a643186a` | pinned in `clip_detector.py` (`_B2_PROBE_SHA256`) |
| SHA-256 of the encoders | see `scripts/b2-model-sha256.manifest` | also pinned in `clip_detector.py` (`_B2_ENCODERS`) |
| Trained | 3 December 2026 | |
| Developer | Jura Labs CIC | |
| Point of contact | feedback@juralabs.org | |
| Lineage | v10onnx (11 May 2026), then B2 (BL-DET-001) | |

## 2. Intended use

Unchanged from v10onnx: one score from 0 to 1 for how closely a still image
resembles AI-generated images. It is one input to the verification result,
never a verdict on its own. People read it next to the provenance (C2PA)
result and the other checks and make the decision themselves.

It is blended exactly as v10onnx was: 0.50 probe, 0.30 GBM v4, 0.20
heuristic, and the same thresholds (probe synthetic above 0.60, authentic
below 0.35; trust bands 0.70 and 0.40).

**Learned content gate (new in v1.3.0).** A second small model,
`content_gate.joblib` (SHA-256
`b9d26881a69fa6ef6dd8dc96fbabb669c5db2acfe7b1c952709a7345fe140989`), reads
the same CLIP embedding. When the existing checks call an image a
photograph and it has no camera EXIF, the gate can route it to "document"
(scans) or "screenshot". The AI checks are then set aside for that image,
as they already were for screenshots, and the app says so
(`sidecar/app/services/content_type.py`).

**Out of scope.** Video, audio, text. Deciding whether a document is
genuine: a document made with an AI image tool looks the same to this
check. Images edited by hand rather than generated.

## 3. Usage rights

The probe and gate are Jura Labs CIC's, released under the AGPL-3.0 with
the app. The two encoders are third-party, used unchanged except for
conversion (full notices in `THIRD-PARTY-LICENSES.txt`):

| Encoder | Licence | Source |
|---|---|---|
| CLIP ViT-B/32 (OpenCLIP, LAION-2B) | MIT | as in v10onnx |
| PE-Core-B16-224, image tower (Meta) | Apache-2.0 | timm/vit_pe_core_base_patch16_224.fb rev 0f9fb1ee |
| Community Forensics ViT-S/16-384 (Park and Owens, University of Michigan) | MIT, fine-tuned from an Apache-2.0 timm model | OwensLab/commfor-model-384 rev 6076002bf0 |

Residual risk, stated: the encoders were trained by their authors on
large image sets that include web-scraped pairs (CLIP, PE-Core) and real
photographs under non-commercial terms (Community Forensics: LAION,
ImageNet, CelebA, FFHQ). None of those images ship with Jura Trace.

## 4. Design

Each image is encoded three times and the features joined into one vector
of 1,664 numbers: CLIP (512, bicubic resize to 224), PE-Core (768, bicubic
to 224) and Community Forensics (384, bilinear to 440 then a 384 centre
crop). A StandardScaler and a logistic regression (C = 0.0005) turn the
vector into the score. The encoders run as fp16 ONNX on onnxruntime, on
the user's own computer; nothing is sent anywhere.

Precision: fp16 was checked against the training features on 325 images
(JPEG, PNG, WebP, HEIC, TIFF): cosine similarity at least 0.9998 for every
encoder, largest probe difference 0.004, no image crossing 0.60. int8 was
rejected (probe differences up to 0.27).

Cost: about 219 MB more on disk (about 212 MB more in a compressed
installer). Added time per image for the two encoders, median of 30 runs,
4 threads, 4 December 2026:

| Machine | PE-Core | Community Forensics | Added per image |
|---|---|---|---|
| Apple M4 (macOS) | 49 ms | 43 ms | about 0.1 s |
| GitHub Linux runner, x86-64, 4 vCPU | 127 ms | 124 ms | about 0.25 s |
| GitHub Windows runner, x86-64, 4 vCPU | 170 ms | 162 ms | about 0.33 s |

Older laptops will be slower than the runners.

Failure behaviour: if the probe file is present but either encoder is
missing or fails its hash, the probe reports itself unavailable rather
than falling back to v10onnx. If the probe file itself is missing or fails
its hash, the v10onnx probe is used, and the floor below stays off.

**Floor for small stripped files (new in v1.3.0, W1).** When the B2 probe
scores 0.90 or more, and the file has no camera EXIF, is at most 2.5
megapixels and has no ICC profile, the blended score is raised to at least
0.67, just above the synthetic line of the combined AI score, 0.66 (0.60
above 0.58 before the
v1.3.0 dry run of 11 December 2026). It only raises, and the camera caps still apply after it. It answers
a measured weakness: on development data the GBM and the heuristic held 57
to 62% of an unseen family's messaging-size copies under the synthetic line
while the probe scored about 0.86. The cost accepted on 9 December 2026: 6
more of 300 shared stock photos at Low Trust. The floor is off when the
v10onnx probe is in use, because it was chosen on B2 scores
(`_probe_is_b2` in `deepfake.py`).

## 5. Training

Training data: 83,110 images (38,575 real, 44,535 AI). They are the v10
training split, JPEG quality 75 copies of its real images, and AI images
from 2026 generators (each as published and as a JPEG quality 75 copy).
No new real photographs were added. The detailed list of sources is held
back while permissions from some image providers are confirmed; it will be
added here. No training images are published.

What can be said now:

- The 150 prompts used for the sealed exam (section 6) were never used in
  training, for any generator.
- The sealed exam is therefore prompt-held-out. It is **not** a test of
  generators the probe has never seen.
- Candidate choice used only development data (a separate 250-prompt
  holdout and DeepShield), never the sealed exam.

## 6. Evaluation

"Caught" means the app put the AI image at Low Trust (band `untrusted`).
All figures are for the whole app (probe, GBM, heuristic, content gate),
deep mode, against v1.2.0 on the same images. App-level figures for
v1.2.0 are from 2 December 2026.

> **Superseded before release.** The figures in this section are from the
> build frozen on 4 December 2026. v1.3.0 is held for fixes to the blend
> and to the screen-size rule, followed by one new sealed run on generator
> families held out of training. This section will be replaced by that
> run's figures; do not quote these as v1.3.0 results.

**Sealed exam, run once on the frozen build (4 December 2026).**
150 prompts per generator. Figures cover 17 generators: one generator
whose terms bar testing on its output is left out of published figures,
though it is in the training data.

| | v1.2.0 | v1.3.0 (B2) |
|---|---|---|
| AI images caught, originals (2,550), mean per generator | 84.7% | 94.7% |
| Generators at 95% or more | 1 of 17 | 9 of 17 |
| Lowest generator | 63% | 84.0% |
| Photorealistic AI images after JPEG quality 75, 1080 px (578), mean | 62.2% | 93.3% |
| Lowest generator after compression | 44% | 76.5% |
| AI images rated Trusted | 0 | 0 |

The last row is not the detector's work alone. An image with no camera
details and no Content Credentials from a trust-listed signer is held at
Uncertain however its AI checks score (the no-positive-sign rule), so an
AI image cannot reach Trusted that way. The new sealed run will give the
count of AI images that scored 70% or more and were held at Uncertain by
that rule.

Real photographs at JPEG quality 75 (development images, not sealed):
phone 0 of 20 and social media 0 of 22 at Low Trust (v1.2.0: 0 and 0);
stock 4 of 23 (5); scans 3 of 20 (14).

The probe on its own scored higher (about 97% on originals); the blend with
the other checks costs about 2 to 3 points. The content gate routed 44 of
the 3,312 sealed AI images from all 18 generators (1.3%) to
"document" or "screenshot", and those ended Uncertain. Both are recorded
as known costs; neither was tuned after the exam.

**DeepShield (outside data, not used for training).** 60 images per
platform per class, before and after sharing on Facebook, Telegram and X.

| | v1.2.0 | v1.3.0 |
|---|---|---|
| AI images caught (240) | 86% | 97.5% |
| Real photos at Low Trust (240) | 2 | 0 |

**Golden set (217 images).** 3 results changed, all towards the expected
result; all 60 AI images still at Low Trust. With the content gate, real
scans at Low Trust fell from 12 of 20 to 3 of 20.

**Limits of these figures.** Small groups (34 photorealistic images per
generator after compression) move several points with a few images. The
2026 images come from one benchmark. Generators released after December
2026 are not covered. Stock photographs remain the most likely real
images to be flagged. High Trust depends partly on camera details, which
can be copied from a real photo into an AI image: on a development test of
AI images given copied camera details, about 8% reached High Trust in
v1.3.0, against about 15% in v1.2.0.

## 7. Maintenance and monitoring

Same process as v10onnx. The sealed exam set has now been used for its
one app-level scoring; the next probe needs a new sealed set.

## 8. Governance

Evaluation protocol: BL-DET-001 (development set, fixed checkpoints, one
sealed scoring per final candidate, every scoring logged). Release
decision: Paul Griffiths, director, Jura Labs CIC.
