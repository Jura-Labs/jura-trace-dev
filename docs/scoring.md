# How Jura Trace 1.3 scores a check

Every file and line reference on this page is to the v1.3.0 source. Where this page says "the code", it means the files listed in section 6. The detector readings in the worked examples are invented for illustration. The arithmetic that turns them into a score is the real code path.

## 1. In plain words

The score is a summary of the evidence the checks found, written as a number from 0 to 100. Higher means the checks found fewer signs of editing or AI. It is not a probability that the image is real, and it is not a ruling. A person reads the score together with the findings underneath it and decides what to do. Two images with the same score can have got there for very different reasons, so the result also names any cap that set the score.

## 2. The bands

The band is worked out once, in Rust, from the unrounded score (`src-tauri/src/verify/verdict.rs:169-226`). The app, the PDF report, the REST API and the command line all read that one result.

| Band | Score | Rule | Source |
|---|---|---|---|
| High Trust | 70 to 100 | score of 0.70 or more, and no band rule below holds it down | `verdict.rs:23` |
| Uncertain | 40 to 69 | score of 0.40 or more and under 0.70 | `verdict.rs:25` |
| Low Trust | 0 to 39 | score under 0.40 | `verdict.rs:170-176` |
| Inconclusive | any score | the main image checks did not run, so the score says little | `verdict.rs:242-252` |

Three things to know about the numbers:

- The screen rounds the score to a whole number (`ui/src/lib/evidenceRows.ts:279`), but the band uses the unrounded value. A score of 0.697 shows as 70 out of 100 and is Uncertain.
- A PDF, a video or an audio file gets its band from its Content Credentials, not from a score (section 3.9).
- The AI check also gives its own reading, which is separate from the band: "Looks like a camera photo", inconclusive, or synthetic. The band and that reading can differ.

## 3. Step by step, how the score is built

The score is computed in `compute_trust_with_caps` (`src-tauri/src/verify/trust.rs:196-601`) and called from `src-tauri/src/verify/pipeline.rs:1832-1857`. Every numeric constant lives in the first 120 lines of `trust.rs`. Then the band rules in `verdict.rs` can hold a high score down to Uncertain.

### 3.1 Which checks run

The app offers two modes (lists in `ui/src/lib/generated/expectedDetectors.ts`).

| Mode | Checks that run | What enters the score |
|---|---|---|
| Quick | camera details (EXIF), ELA (JPEG only), AI classifier, AI image comparison; Content Credentials and watermark | EXIF, ELA, AI score, Content Credentials adjustment |
| Deep | Quick, plus noise, copy-move, JPEG Ghost (JPEG only), regional ELA (JPEG only), colour temperature, DCT, Fourier; the 3 on-demand checks can be started from the result | EXIF, ELA, noise, copy-move, JPEG Ghost, regional ELA, colour temperature, AI score, Content Credentials adjustment |

ELA, JPEG Ghost and segmented ELA run on JPEG files only (`src-tauri/src/format_router.rs:115-126`; `pipeline.rs:1418`, `1726`, `1738`). On other formats the result is dropped before scoring.

These never enter the score: the CLIP row (it shows the probe's own reading; the probe's score reaches the score only through the AI score in 3.3), the TrustMark watermark reader (`pipeline.rs:1963-1965`), the DCT and Fourier checks, and the three on-demand tools (neighbouring pixels, shadow consistency, splice boundary) (`trust.rs:150-153`).

### 3.2 Input 1: camera details (EXIF trust)

The EXIF check starts at 1.0 and subtracts for each finding: Info 0, Low 0.05, Medium 0.10, High 0.20, Critical 0.35, never below 0 (`src-tauri/src/exif_anomaly.rs:35-43`, `155-159`). A file with no EXIF block has one High finding. A JPEG then loses a second 0.10 for having no metadata at all, so it starts at 0.70. A PNG, WebP, AVIF or HEIC has its no EXIF finding set to Low and is not charged the second 0.10, so it starts at 0.95 (`exif_anomaly.rs:198-229`, pinned by tests at `1648` and `1673`). Its weight in the score is 0.2 (`trust.rs:20`). Camera details can be copied from one file to another, which is why they carry the smallest weight.

### 3.3 Input 2: the AI score

This is computed in the analysis engine (`sidecar/app/services/deepfake.py`), as a number from 0 to 1 where higher means more like AI images.

1. Three sources are scored: a set of image heuristics, GBM v4 (80 forensic features, unchanged since v1.0.0), and the B2 probe (`univfd_probe_b2.joblib`, which reads each image with three models: CLIP, PE-Core and Community Forensics).
2. They are blended (`deepfake.py:1205-1221`):

   | Sources available | Blend |
   |---|---|
   | heuristic, GBM and probe | 0.20 heuristic, 0.30 GBM, 0.50 probe |
   | heuristic and probe (no GBM) | 0.30 heuristic, 0.70 probe |
   | heuristic and GBM (no probe) | 0.35 heuristic, 0.65 GBM; or 0.70 and 0.30 if they differ by more than 0.4; if the file has camera EXIF and the GBM is the higher, at most heuristic plus 0.10 |
   | heuristic alone | the heuristic |

   On any file that is not a JPEG, the GBM reading is raised to at least 0.30 first, because it was trained on JPEG features (`deepfake.py:1176`).
3. W1 probe floor (`deepfake.py:696-703`, `1237-1243`). When the B2 probe reads 0.90 or more, the file is 2.5 megapixels or smaller (rounded to two places), it has no colour (ICC) profile and it has no camera EXIF, the blended score is raised to at least 0.67. The floor only raises the score. It is off when the B2 file is not in use, because it was chosen on B2 scores only (`deepfake.py:706-717`).
4. Camera adjustments, after the floor (`deepfake.py:1271`, `1289-1297`). If the file has camera EXIF and the heuristic reads under 0.5, the blend is capped at 0.66. If a vendor MakerNote was found and the heuristic is under 0.75, the blend is lowered by 0.25 times the MakerNote confidence (1.0 for a recognised vendor with a full MakerNote, 0.7 with a short one, 0.4 for an unrecognised vendor, 0.3 with no make).
5. The reading (`deepfake.py:696-697`, `1355-1360`). Above 0.66 is synthetic. Below 0.25 is "Looks like a camera photo". Anything between is inconclusive. An invisible Stable Diffusion watermark found in the pixels forces synthetic at high confidence (`deepfake.py:1344-1356`).
6. The confidence is high above 0.70 or below 0.20, otherwise medium above 0.66 or below 0.30, otherwise low (`deepfake.py:1304-1310`).

"Has camera EXIF" is tested in the app as an EXIF block with at least four populated fields (`pipeline.rs:1312-1315`). The MakerNote confidence comes from `src-tauri/src/metadata.rs:594-627`. Two other tests of "camera metadata" exist elsewhere: the content gate (3.6) needs both a make and a model, and the engine's own fallback needs either one (`sidecar/app/api/forensics.py:66-84`). Two other results can reach the score directly. A file under 128 pixels on a side gets an AI score of 0 (`deepfake.py:918-933`). A file the engine's own screenshot pre-check calls a screenshot with confidence above 0.70, and that shows no AI-like texture, gets 0.15 with a low confidence "Looks like a camera photo" reading (`deepfake.py:483`, `957`, `1047`). Those two count in full, unlike the content gate in 3.6, which sets the AI score aside.

The probe's own row uses its own lines, 0.60 and 0.35 (`sidecar/app/services/clip_detector.py:123-124`). The AI score and the band use 0.66 and 0.25.

In `compute_trust` the AI score becomes `1 minus the AI score` and is called the AI trust.

### 3.4 Input 3: the other forensic checks

Manipulation group (`trust.rs:343-407`). Each check gives a trust of `1 minus its score`. They are averaged with these weights:

| Check | Weight | Source |
|---|---|---|
| ELA | 1.0 | `trust.rs:344-346` |
| Noise | 1.0 | `trust.rs:347-349` |
| Copy-move | 1.0 | `trust.rs:350-352` |
| JPEG Ghost | 0.5 times max(quality / 100, 0.3), so 0.15 to 0.5; 0.5 if the quality is unknown | `trust.rs:96`, `103`, `353-373` |

If ELA and the AI score both read clean (trust above 0.7) and some other manipulation check reads under 0.3, a concordance boost pulls the average up by half the gap, scaled by the share of disagreeing checks (`trust.rs:392-413`). This stops codec effects on AVIF and WebP from sinking a file that two main checks agree on.

Regional group (`trust.rs:437-454`). Segmented ELA and colour temperature each have weight 1.5 (`trust.rs:31`) and are averaged. Since v1.3.0 colour temperature counts only when segmented ELA also ran. On its own (every non-JPEG file) it is shown and recorded but does not change the score (`trust.rs:437`).

### 3.5 Putting the inputs together

1. The forensic trust is the lowest of three numbers: the manipulation group, the AI trust and the regional group, using whichever ones exist (`trust.rs:415-461`). A single strong sign cannot be averaged away by clean results elsewhere.
2. Base score = 0.2 times EXIF trust + 0.8 times forensic trust + the Content Credentials adjustment, at most 1.0 (`trust.rs:20`, `25`, `463-472`).
3. If no forensic check produced a number at all, the base is EXIF trust plus the adjustment (`trust.rs:470`). The band is then Inconclusive (3.8).

### 3.6 The content gate for scans and screenshots

Photograph models were trained on photographs, so screenshots and scans cause false alarms. Two checks decide whether the AI score is used.

1. Rules (`sidecar/app/services/content_type.py:470-640`). Scores for screenshot, document, artwork and photograph are worked out. A non-photograph category must reach 0.55 to win (`content_type.py:576`). A listed screen size counts only beside a sign in the pixels (under 5,000 colours, or straight-edged interface lines) or a screenshot-tool tag (`content_type.py:491-492`). A file with a camera make and model is a photograph (unless it carries art software).
2. Learned gate (`content_type.py:316-367`, `370-386`). It runs only when the rules said photograph and the file has no camera make and model. It reads the CLIP embedding and routes to "screenshot" or "document" when the chance of "not a photograph" is 0.3576 or more. The file is checked against a SHA-256 before it loads, and the gate is skipped if the file is absent.

When the file is routed to screenshot or document, `ai_detection_suitable` is false. Then the AI score is pinned to 0.5 (the AI trust is 0.5), and the AI verdict and confidence are dropped, so the AI ceilings (3.7) do not apply and the AI reading does not hold the band down (`trust.rs:288-312`; `verdict.rs:196-209`). The result says the AI checks were set aside and why.

The arithmetic consequence: the forensic trust is at most 0.5, so a set aside file scores at most 0.2 times EXIF trust + 0.4, plus 0.10 with a trusted credential. That is 0.60 at best, or 0.70 with a trusted credential and flawless EXIF. In practice these files are Uncertain or Low Trust. The gate has not yet been measured on new screenshots and scans (`docs/model-cards/b2-probe.md`, section 2).

### 3.7 Content Credentials, caps and ceilings

Content Credentials (C2PA) adjust the base score (`trust.rs:314-322`; `pipeline.rs:1142-1154`):

| Situation | Effect |
|---|---|
| Valid, signer on the C2PA or interim trust list, no AI declared | plus 0.10 (`trust.rs:44`) |
| Valid, signer on no list (self-signed, including this install's own Local Signing) | nothing |
| Declares AI generation (credentials or XMP), from any signer | minus 0.25 (`trust.rs:50`), and see the ceiling below |
| Part of the file left outside the signature, or a manifest that cannot be read | counted as not valid (`pipeline.rs:1142-1147`) |
| Credentials stored online (Enhanced mode) | reported, never scored |

After the base score, these caps are applied. The final score is the lowest of the base and every cap that fires (`trust.rs:536-563`).

| Cap | Value | Fires when | Source |
|---|---|---|---|
| AI ceiling, synthetic, high confidence | 0.25 | the AI reading is synthetic and its confidence is high | `trust.rs:54` |
| AI ceiling, synthetic, medium | 0.35 | synthetic, medium confidence | `trust.rs:58` |
| AI ceiling, synthetic, low | 0.45 | synthetic, low confidence (the blend always gives synthetic high or medium confidence, so from the code read for this page I found no path that reaches it) | `trust.rs:64` |
| AI ceiling, inconclusive | 0.55 | the AI reading is inconclusive | `trust.rs:71` |
| Composite evidence | 0.55 | segmented ELA and colour temperature both read above 0.5 | `trust.rs:38`, `477-486` |
| Low resolution | 0.55 | the short side is under 768 pixels, or under 1,000,000 pixels in total | `trust.rs:78`, `83`, `88`, `523-534` |
| Self-declared AI | 0.25 | credentials or XMP declare `trainedAlgorithmicMedia` or a named AI tool | `trust.rs:109`, `556-561` |
| Self-declared composite | 0.55 | they declare `compositeWithTrainedAlgorithmicMedia` (real photograph with AI regions); the 0.25 wins if both are declared | `trust.rs:117`, `556-561` |

The caps act as a plain minimum, so their order does not matter. The result lists the caps that set the score (a cap is listed only when it is below the uncapped score and equals the final score; `trust.rs:575-587`). The AI ceilings apply to a still image's score only when AI checks ran and were not set aside.

### 3.8 Band rules that can hold a high score down

`compute_verdict` (`verdict.rs:169-226`) applies these in order. The first that fits wins.

1. PDF, video and audio: the band comes from Content Credentials alone (3.9).
2. Insufficient signal: an image where neither ELA nor the AI check ran, or where nothing was recorded, is Inconclusive at any score (`verdict.rs:242-252`).
3. Only when the score alone would be High Trust:
   1. The file's own credentials failed (broken hash or signature), or leave part of the file unsigned: Uncertain (`verdict.rs:228-240`). A signer who is not on a trust list is not a failure.
   2. A check that was asked for did not finish (an error, a timeout, or the analysis engine stopping): Uncertain (`verdict.rs:192-193`). The checks counted include the DCT and Fourier checks, which do not enter the score.
   3. No positive sign (`verdict.rs:194-195`, `254-299`). A positive sign is any one of: a MakerNote from a recognised vendor (confidence above 0.5); valid credentials from a signer on a trust list or this install, declaring no source other than `digitalCapture` or `computationalCapture`; or a recognised camera make and model, plus exposure time, aperture, ISO, focal length and capture time, and no High or Critical EXIF finding.
   4. The AI reading is inconclusive, or synthetic: Uncertain (`verdict.rs:196-209`).

### 3.9 When a check cannot run, and other file types

- Check failed or timed out. Its score is left out and the others are used. Any failure holds High Trust at Uncertain, and the result says "Not checked" (`pipeline.rs:1478-1496`).
- Analysis engine not answering. All its checks are listed as failed. EXIF and credentials still count. With neither ELA nor the AI check run, the band is Inconclusive.
- A file the AI check cannot read (under 128 pixels on a side) gets an AI score of 0 and the low resolution cap applies. Read such a result with care.
- Not a JPEG. ELA, JPEG Ghost and segmented ELA are absent, so the manipulation group is noise and copy-move (Deep) or empty (Quick), and the AI trust usually sets the forensic trust.
- PDF. Image checks do not run. The band comes from the credentials and the PDF's own Producer or Creator field (`verdict.rs:159-167`): AI declared, an AI tool named, or credentials that fail validation gives Low Trust; valid credentials from a trust-listed signer give Uncertain at most; anything else is Inconclusive. A PDF never reaches High Trust. A stored score exists (`trust.rs:603-617`: 0.10, 0.25, 0.50 or 0.82) but no score is shown.
- Video and audio. Content Credentials are read and no AI or editing check runs; the same band rule applies (`pipeline.rs:1819-1830`; `verdict.rs:96-100`, `179-183`).

## 4. Worked examples

In each example the detector readings are invented. Rounded to a whole number out of 100.

### Example 1: a camera photo with metadata

A 4000 by 3000 JPEG from a phone, full EXIF, vendor MakerNote, no Content Credentials. Deep check. Readings: ELA 0.10, noise 0.15, copy-move 0.05, JPEG Ghost 0.10 at quality 92, segmented ELA 0.10, colour temperature 0.10. AI sources: heuristic 0.15, GBM 0.12, probe 0.10.

1. AI score: 0.2 × 0.15 + 0.3 × 0.12 + 0.5 × 0.10 = 0.116. The MakerNote lowers it by 0.25, so it is 0. Reading: "Looks like a camera photo". AI trust 1.0.
2. Manipulation group: trust 0.90, 0.85, 0.95 and 0.90 with weights 1, 1, 1 and 0.46 (0.5 × 0.92). Weighted average 3.114 / 3.46 = 0.90.
3. Regional group: 0.90. Forensic trust = lowest of 0.90, 1.0 and 0.90 = 0.90.
4. Base = 0.2 × 1.0 + 0.8 × 0.90 = 0.92. No cap fires (a large file, a clean AI reading, no credentials).
5. Score 92 out of 100. Band rules: every check finished, and the MakerNote is a positive sign. High Trust.

### Example 2: an AI image with no metadata

A 1024 by 1024 PNG from a generator, no EXIF, no credentials. Deep check. Readings: noise 0.40, copy-move 0.10 (ELA and the regional checks do not run on PNG). AI sources: heuristic 0.55, GBM 0.70, probe 0.97.

1. AI score: 0.11 + 0.21 + 0.485 = 0.805. The floor does not change it. Above 0.66 is synthetic, above 0.70 is high confidence, so the ceiling is 0.25. AI trust 0.195.
2. Manipulation group: (0.60 + 0.90) / 2 = 0.75. No regional group. Forensic trust = 0.195.
3. EXIF trust for a PNG with no EXIF is 0.95. Base = 0.2 × 0.95 + 0.8 × 0.195 = 0.346.
4. The synthetic ceiling of 0.25 is lower, so it sets the score. The result names that cap. The file has 1,048,576 pixels, so the low resolution cap does not fire.
5. Score 25 out of 100. Low Trust.

A variant shows the W1 floor. Take a 1600 by 1000 JPEG with no EXIF and no colour profile, resaved small, where heuristic 0.14, GBM 0.15 and probe 0.93 give a blend of 0.538. With ELA 0.20, noise 0.20, copy-move 0.10, JPEG Ghost 0.20 (quality 75), segmented ELA 0.20 and colour temperature 0.20, and EXIF trust 0.70:

- Without the floor: the reading is inconclusive, ceiling 0.55, base 0.14 + 0.8 × 0.462 = 0.51. Score 51 out of 100, Uncertain.
- With the floor: probe 0.93 is at least 0.90, so the blend becomes 0.67. That is synthetic at medium confidence, ceiling 0.35. Base 0.14 + 0.8 × 0.33 = 0.40, capped to 0.35. Score 35 out of 100, Low Trust.

### Example 3: a scan set aside by the content gate

A 2480 by 3508 JPEG from a flatbed scanner, no camera make and model. The rules say photograph, and the learned gate routes it to "document". Deep check. Readings: ELA 0.30, noise 0.30, copy-move 0.10, JPEG Ghost 0.30 at quality 85, segmented ELA 0.30, colour temperature 0.30. EXIF trust 0.70.

1. The AI score is pinned to 0.5, and its verdict is dropped. AI trust 0.5. No AI ceiling.
2. Manipulation group: trust 0.70, 0.70, 0.90 and 0.70 with weights 1, 1, 1 and 0.425, so 2.5975 / 3.425 = 0.758. Regional group 0.70.
3. Forensic trust = lowest of 0.758, 0.5 and 0.70 = 0.5.
4. Base = 0.2 × 0.70 + 0.8 × 0.5 = 0.54. No cap fires.
5. Score 54 out of 100. Uncertain. The result says the AI checks were set aside. Even with flawless readings this file could not pass 0.60 without a trusted credential.

### Example 4: a credentialed file that declares AI

A 1792 by 1024 JPEG whose valid Content Credentials, from a signer on the trust list, declare `trainedAlgorithmicMedia`. Deep check, and every other check reads clean: ELA 0.10, noise 0.20, copy-move 0.05, JPEG Ghost 0.10 at quality 90, segmented ELA 0.10, colour temperature 0.10, AI score 0.20. EXIF trust 0.70.

1. AI trust 0.80. Manipulation group 3.055 / 3.45 = 0.886. Regional group 0.90. Forensic trust 0.80.
2. Because AI generation is declared, the credentials adjustment is minus 0.25, not plus 0.10. Base = 0.14 + 0.64 − 0.25 = 0.53.
3. The self-declared ceiling is 0.25 and sets the score.
4. Score 25 out of 100. Low Trust. Without the declaration the same readings give 0.88.

The rule acts on what the file says about itself, not on a detector. The AI check's own reading stays visible beside it and here would say "Looks like a camera photo". A signer chooses what it declares, so this reads the declaration as written, from any signer.

### Example 5: a high score that is still wrong

A 3000 by 2000 AI image into which the whole EXIF block of a real photo, MakerNote included, has been copied. No credentials. AI sources: heuristic 0.40, GBM 0.45, probe 0.55. Other checks read clean (ELA 0.15, noise 0.20, copy-move 0.10, JPEG Ghost 0.15, segmented ELA 0.10, colour temperature 0.10). EXIF trust 1.0.

1. Blend: 0.08 + 0.135 + 0.275 = 0.49. Without the copied metadata that is inconclusive and the ceiling would be 0.55.
2. The file now has camera EXIF and a recognised MakerNote, so the blend is lowered by 0.25 to 0.24. Under 0.25 reads "Looks like a camera photo". AI trust 0.76.
3. Forensic trust 0.76. Base = 0.2 × 1.0 + 0.8 × 0.76 = 0.81. No cap fires.
4. Band rules: the MakerNote is a positive sign. Score 81 out of 100. High Trust.

The score did what the code says, and the answer is wrong. The metadata that raised confidence was copied. The B2 model card reports that in a development test, not a sealed result, about 8 in 100 AI images with copied camera details were put at High Trust, against about 15 in 100 in v1.2.0 (`docs/model-cards/b2-probe.md:187`).

## 5. What the score cannot tell you

- It cannot tell you whether a picture is true, or whether what it shows happened. A real photograph can be staged, captioned wrongly or used out of context.
- It is not a probability. The scale has not been calibrated so that 80 means an 80 in 100 chance of anything.
- It cannot see copied camera details or Content Credentials that were attached on purpose. Metadata is one input and a copied block passes the camera checks.
- It was not designed for AI edits of real photographs, for images changed to fool it, or for generators the models have not met. The test sets behind the model card are small.
- A screenshot or scan has its AI checks set aside, and a document made with an AI image tool looks the same to this check, so the result says nothing about whether such a document is genuine.
- A small or heavily shared image weakens several checks. That is why the low resolution cap exists and why such a result is held at Uncertain at most.
- A missing watermark or missing credentials tell you nothing. Most files have neither.
- Video and audio get credentials only, and a PDF's band does not look at its content.
- Low Trust and High Trust are both reasons to look closer. A person decides.

## 6. Where to check this in the source

The source is AGPL-3.0-or-later. Every number on this page is a named constant or a short expression in these files:

| File | What it holds |
|---|---|
| `src-tauri/src/verify/trust.rs` | weights, caps, ceilings, Content Credentials adjustment, the document score |
| `src-tauri/src/verify/verdict.rs` | band lines and the rules that hold a high score down |
| `src-tauri/src/verify/pipeline.rs` | which checks run, mode names, failed checks, how inputs reach the score |
| `src-tauri/src/exif_anomaly.rs` and `src-tauri/src/metadata.rs` | EXIF trust and MakerNote confidence |
| `src-tauri/src/format_router.rs` | which formats each check runs on |
| `sidecar/app/services/deepfake.py` | the AI score blend, W1 floor, 0.66 and 0.25 lines |
| `sidecar/app/services/clip_detector.py` | the B2 probe and its own lines |
| `sidecar/app/services/content_type.py` | the content gate |
| `ui/src/lib/generated/expectedDetectors.ts` | checks per mode |
| `docs/model-cards/b2-probe.md`, `CHANGELOG.md` | what changed in v1.3.0 and how it was tested |

The thresholds and caps are set by a person and written into the code. A language model does not set them and does not decide a band (`verdict.rs:13-14`). The band comes from the number and the rules above, and the result lists the caps that held the score down.
