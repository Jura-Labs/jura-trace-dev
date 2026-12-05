---
title: "Verify Workflow Guide — Jura Trace"
description: "A complete guide to verifying digital content with Jura Trace — investigation modes, trust scores, forensic signals, C2PA credentials, video analysis, and exporting results."
last-updated: 25 March 2026
status: published
---

# Verify Workflow Guide

The VERIFY section of Jura Trace analyses a file and gives you a structured picture of its technical integrity. It runs a layered pipeline of forensic detectors — each one examining a different aspect of the file — and combines the findings into a trust score and a three-way verdict. This guide explains what each part of the analysis means, how to interpret the results, and what the analysis cannot tell you.

---

## Table of Contents

1. [Investigation modes](#investigation-modes)
2. [Trust scores and verdicts](#trust-scores-and-verdicts)
3. [Metadata analysis](#metadata-analysis)
4. [Forensic signals](#forensic-signals)
5. [C2PA provenance](#c2pa-provenance-in-verification)
6. [Video and audio verification](#video-and-audio-verification)
7. [PDF documents](#pdf-documents)
8. [Exporting results](#exporting-results)
9. [Investigate further](#investigate-further)
10. [Limitations and honest disclaimers](#limitations-and-honest-disclaimers)

---

## Investigation modes

Every verification starts with choosing an investigation mode. The mode controls which detectors run and how much processing time the analysis takes.

| Mode | Analysis depth | Approximate time | When to use |
|---|---|---|---|
| Standard | Core pipeline only | 3–10 seconds | Quick triage — initial assessment of whether a file warrants closer attention |
| Deep | All detectors, including region-based analysis | 30–60 seconds | When you plan to act on the result — write a story, publish, include in a report, or submit to a formal record |

**Standard mode** runs the essential checks: EXIF metadata analysis, Error Level Analysis (a technique that reveals compression inconsistencies), noise analysis, copy-move detection, perceptual fingerprinting, and C2PA credential verification.

**Deep mode** adds four region-based forensic detectors that identify composite images — cases where different parts of an image originate from different sources. It also runs the full deepfake classification pipeline, including the trained AI classifier. Every analysis (Standard or Deep) writes a hash-chained audit-log entry to your local database; if the result will be cited in a formal record or legal document, run Deep mode and export the ZIP case file alongside the audit-log entry.

For video files, the mode also determines how many frames are sampled for deepfake analysis: 6 frames (Standard) or 20 frames (Deep).

---

## Trust scores and verdicts

After analysis, Jura Trace presents a trust score and a verdict.

### Trust score

The trust score is a number from 0 to 100. It represents how consistent the file's technical signals are with an unmanipulated, authentic source.

- A score of 80–100 indicates few or no red flags.
- A score of 50–79 indicates some anomalies that may warrant closer examination.
- A score below 50 indicates significant concerns.

The score is calculated by combining the findings from all detectors that ran, weighted by the investigation mode. Detectors that fire multiple red flags amplify each other — the scoring applies a composite amplification penalty when several regional detectors flag the same file simultaneously.

### Verdicts

Jura Trace returns one of three verdicts:

**Authentic** — the evidence is consistent with a genuine, unmanipulated file. The trust score is typically above 70 and no individual detector has raised a significant flag.

**Inconclusive** — the evidence is mixed. Some detectors found anomalies; others found none. This often occurs with heavily compressed images, files that have been resaved multiple times, or files where the ML analysis service was unavailable. An inconclusive result does not mean the file is fake — it means the available evidence cannot support a firm conclusion.

**Synthetic** — the evidence strongly suggests the file was generated or significantly manipulated by AI. This may be triggered by a high deepfake score, the detection of an AI watermark embedded by a generative model, a valid C2PA credential explicitly stating the file is AI-generated, or several forensic detectors firing simultaneously.

A verdict is the starting point for your judgement, not a substitute for it.

---

## Metadata analysis

The metadata analysis section appears in all investigation modes. It examines the file's EXIF data (a standardised block of technical information embedded in most image files) for internal inconsistencies.

[Screenshot: Metadata analysis section showing flags list and trust contribution]

### Common metadata flags

**Missing camera data**: the file has no record of a camera model or lens. Camera originals usually carry it. Shared copies usually do not, because messaging apps and social platforms remove it, so its absence is not by itself a sign of AI.

**Timestamp inconsistency** — the date embedded in the EXIF data does not match the file's modification date, or internal timestamps are mutually inconsistent.

**GPS data stripped** — location information is absent from an image where it would be expected (e.g. a press photograph where other metadata is present and intact).

**Software field present** — the EXIF data records that the image was processed by specific software (e.g. Adobe Photoshop, GIMP, Stable Diffusion). This is a flag, not a finding — many legitimate photographs pass through editing software.

**Fields populated / fields total** — the proportion of EXIF fields that contain values. A very low proportion can suggest the metadata was created or reconstructed rather than captured by a camera, or that a messaging app or platform removed it.

Metadata flags contribute to the trust score but are not individually determinative. A photograph that has been professionally edited will often have several flags that are entirely legitimate.

---

## Forensic signals

The forensic signals section shows the output of each individual detector. In Standard mode you will see the core signals; Deep mode adds the regional detectors.

[Screenshot: Forensic signals panel showing a list of detectors with scores and status badges]

### Core detectors

**Error Level Analysis (ELA)** — re-compresses the image at a known quality level and examines the difference between the re-compressed version and the original. Areas that have been copied, pasted, or edited at a different time often show a different error level from the surrounding image. A high ELA score or clearly delineated regions in the ELA heatmap are a signal of potential manipulation.

**Noise Analysis** — examines the distribution of random pixel-level variation (noise) across the image. Authentic camera images have consistent noise patterns. Composited images, where sections have been pasted from different sources, often show abrupt noise changes at the boundaries. The noise heatmap visualises this variation across the image.

**Copy-Move Detection** — looks for regions within the image that have been duplicated and moved to another position. This is a common technique in image manipulation, used to cover up or duplicate elements. Matched regions are highlighted in the visualisation.

**Deepfake and AI Detection** — an ensemble of two trained classifiers. GBM v4 (Gradient Boosting Machine) uses 80 features covering noise statistics, spectral patterns, texture descriptors and demosaic coherence, and was trained on 10,712 images (cross-validation AUC-ROC 0.9868; authentic false positives 4.54% and AI recall 92.52%, both measured on its training images). The UnivFD v10onnx probe runs in parallel as a logistic regression on CLIP ViT-B/32 embeddings, trained on 50,710 images including platform-forwarded and multi-format copies (AUC-ROC 0.9929, authentic false positives 3.87%, recall 95.77%). The probe's figures come from a test set drawn from the same image sources and generators as its training data, so they are likely optimistic, and generators released in 2026 have not been measured. The model cards in `docs/model-cards/` give the detail. Their ensemble score drives the verdict.

The verdict reflects the probability that the image was generated or significantly manipulated by AI. A score above 0.58 returns a 'Synthetic' classification; below 0.25 returns 'Authentic'; between 0.25 and 0.58 returns 'Inconclusive'.

**JPEG Ghost Analysis** — analyses the image at multiple compression quality levels and looks for regions that appear to originate from a different compression history. A region that was copied from a JPEG file and pasted into another JPEG file will typically show a characteristic "ghost" at certain quality levels. Contributes to the trust score at half the weight of ELA, noise, and copy-move pending empirical calibration.

### Regional detectors (Deep mode only)

**Segmented ELA** — divides the image into an 8×8 grid and runs Error Level Analysis on each region independently. This reveals inconsistencies between regions that might not be visible in a whole-image analysis — for example, a sky that was generated separately from the foreground.

**Colour Temperature** — analyses the colour balance of different regions and checks for consistency. Composited images often have visible colour temperature shifts at region boundaries, even after attempts to colour-correct the composite.

When Segmented ELA and Colour Temperature fire simultaneously, the trust score receives a composite amplification penalty, reflecting that multiple independent signals pointing to the same conclusion is a stronger finding than any one signal alone.

### On-demand investigation tools (Expert View)

Three detectors were demoted from the automatic scoring pipeline in April 2026 after a forensic audit rated their discriminative power too low to contribute reliably, but they remain available as manual investigation tools in Expert View. They do **not** contribute to the numeric trust score.

**Neighbouring Pixel Relationships (NPR)** — examines the statistical relationships between adjacent pixels. Demoted because the Tan et al. AAAI 2024 paper on which the signal is based uses NPR features as input to a learned classifier rather than a standalone threshold, and the UnivFD probe already encodes upsampling artefacts at a higher level of abstraction.

**Shadow Consistency** — estimates the direction of the dominant light source in each region. Demoted because the gradient-weighted estimate is noisy on textured scenes; the canonical Kee-O'Brien-Farid 2013 shadow-constraint technique requires user-placed shadow/object point pairs and is better suited as a manual ROI tool.

**Splice Boundary Detection** — runs three edge-detection signals (JPEG grid alignment, noise boundaries, feathering). Demoted because the three-signal fusion is heuristic stacking without published validation, and in production the detector never set a suspicious flag.

---

## C2PA provenance in verification

When Jura Trace analyses a file, it automatically checks for an embedded C2PA provenance manifest. The result appears in the credentials section of the results page.

[Screenshot: C2PA credential panel showing status, signing date, and claim generator]

### Credential status

**Valid** — the credential is present and the file's content matches the signed hash. The file has not been altered since signing.

**Valid, signer not on a trust list** (amber seal): the file has not been altered since signing, but no trust list vouches for the signer. Anyone can put any name in a self-signed certificate, so the panel shows "Name in the certificate" rather than "Issued by", and who signed cannot be confirmed.

**Invalid** — the credential is present but the content has been altered since signing. This could indicate deliberate manipulation, but it could also mean the file was re-saved, compressed, or had its metadata stripped by a platform.

**Not present** — no C2PA credential was found. This is the most common result — the majority of files in circulation have never been signed.

### AI declaration detection

Some generative AI tools embed a C2PA credential that explicitly declares the content is AI-generated. When Jura Trace finds such a credential, it reports this clearly in the results — and this declaration **lowers the trust score**, even if the credential itself is valid.

This is correct and deliberate behaviour. A valid C2PA credential on an AI-generated image is evidence that the content is synthetic, not evidence that it is authentic. The verdict will reflect this accordingly.

This is one case where a valid credential produces a 'Synthetic' verdict. A valid credential is evidence of what was signed; it is not a guarantee that what was signed was real.

### What a valid credential does and does not show

A valid credential shows that the file you are looking at has not changed since it was signed with Jura Trace (or another C2PA-compatible tool). Who signed it is confirmed only when the signer is on a trust list. It does not show:
- That the content depicts what it claims to depict
- That the events shown occurred
- That the file was not manipulated before it was signed

### Watermark check (images)

Since v1.3.0, Verify looks for an invisible TrustMark watermark of the kind the Protect page adds. The watermark is a random ID that carries no name. Verify reports it only when it matches the file's own Content Credentials or this computer's watermark register, and it never shows the ID itself.

- **Matched**: the row says where the match came from. A register match shows the file beside the register's thumbnail so you can compare them, because someone could copy a watermark onto a different picture.
- **Possible watermark, not linked**: something was read, but it matches neither the credentials nor the register.
- **No watermark found**: watermarks can be lost through heavy cropping, editing or deliberate removal, so a missing watermark proves nothing.
- **Not run**: the reader is not installed, the Analysis Engine was not running, or the picture could not be read.

The watermark check never changes the trust score or the verdict.

---

## Video and audio verification

Jura Trace supports MP4 and MOV video files, and MP3 and WAV audio files. Video and audio analysis requires FFmpeg to be installed on your system.

### Video metadata

For every video file, Jura Trace extracts and displays:
- Codec (e.g. H.264, H.265/HEVC, AV1)
- Resolution and aspect ratio
- Frame rate
- Duration
- Audio track information (codec, sample rate, channels, bitrate)

This information can reveal inconsistencies — for example, a video that claims to be original camera footage but has a codec or bitrate consistent with re-encoding.

### Video deepfake analysis

Jura Trace samples frames from the video at even intervals and runs the full deepfake pipeline on each frame. The number of frames depends on the investigation mode (6 for Standard, 20 for Deep).

The frame timeline shows each sampled frame with a colour-coded deepfake score badge:
- Green: score below 0.30 (no significant concern)
- Amber: score 0.30–0.65 (inconclusive)
- Red: score above 0.65 (strong synthetic signal)

[Screenshot: Video frame timeline showing sampled frames with score badges]

Click any frame to expand the accordion and see its individual forensic signals, classifier score, and heatmap.

### Temporal consistency signals

In addition to per-frame scores, Jura Trace calculates three temporal signals by comparing how metrics change across frames:

- **Noise drift** — whether the noise pattern is consistent across frames. Edited or AI-generated videos often show noise that varies more than a real camera recording would.
- **Spectral drift** — whether the frequency characteristics of the image change in ways inconsistent with natural camera variation.
- **LBP drift** — whether the texture patterns across frames are consistent.

The final video deepfake score combines the per-frame results with the temporal signals: 50% weight on the mean per-frame score, 30% on the highest individual frame score, and 20% on the temporal consistency signals.

### Audio analysis

For audio files and the audio tracks in video files, Jura Trace reports codec, sample rate, channel configuration, and bitrate. Audio deepfake detection (voice cloning, AI speech synthesis) is planned for a future release.

---

## PDF documents

Jura Trace analyses PDF files read only, in a document mode. PDFs are accepted in single and bulk verify, the `jura` command line and the REST API. Other document types (DOCX, TXT, CSV, RTF, Office spreadsheets and presentations) are refused, and so are PDFs over 200 MB.

**What runs on a PDF:**
- A check of the file's structure.
- Its recorded history: the software it names as its producer and creator, the dates it gives, whether it was saved more than once, whether it has signature fields or redaction marks, whether it declares PDF/A, and how many fonts it embeds. Anyone who edits a PDF can change these fields, so treat them as leads, not proof.
- Its Content Credentials, if it has any.

**What does not run on a PDF:**
- The image checks (ELA, noise, copy-move, the AI checks, JPEG Ghost, CLIP and the others).
- The watermark check.
- Images inside the PDF are not examined.

**No score.** A PDF gets a band but no score. The band comes from its Content Credentials alone:

| Content Credentials | Band |
|---|---|
| Declare AI generation, or fail validation. A declaration of AI generation in the file's XMP metadata counts too | Low Trust |
| Valid, from a signer on a C2PA trust list | Uncertain |
| Anything else: none, valid from a signer on no trust list, or could not be read | Inconclusive |

A PDF never reaches High Trust. A signer on no trust list adds nothing.

**Limits:**
- Signature fields in the PDF are listed, but Jura Trace does not check the signature.
- A PDF with more than one set of Content Credentials cannot be read yet. The result says the credentials could not be read.
- Jura Trace never signs or watermarks PDF files.
- Jura Trace is a C2PA Conformant Validator for JPEG, PNG, TIFF and WebP. That listing does not cover PDF.

---

## Exporting results

Jura Trace gives you two ways to export your verification results.

### PDF Trust Report

Click **'Export PDF'** on the results page to generate a formatted Trust Report. The report contains:

- The file name, format, and analysis date
- The overall trust score and verdict
- The investigation mode used
- A summary of each detector's findings
- The full metadata flag list
- The C2PA credential status

The Trust Report is designed to be attached to editorial decisions, institutional acquisition records, or case files. It includes a note that the report was generated by Jura Trace and the version number.

[Screenshot: Example PDF Trust Report showing header, verdict, and signal summary]

### ZIP Case Export

Click **'Export case'** to generate a ZIP archive containing:

- The PDF Trust Report
- A JSON file with the full structured results data (all scores, all detector outputs, all metadata)
- A copy of the analysed file (optional — you can deselect this)
- The ELA heatmap, noise heatmap, and copy-move visualisation as separate image files
- For video: the frame thumbnails and timeline data

The ZIP export is designed for analysts who need to share findings with colleagues, retain evidence, or import results into another system. The JSON file contains all the raw data that the PDF summarises.

---

## Investigate further

At the bottom of the results page, Jura Trace offers reverse image search links.

Clicking a reverse image search link opens your default web browser and submits the image to a search engine. This allows you to check whether the image appears elsewhere online — which may reveal the original source, earlier uses, or context that contradicts the claims being made about it.

> **Important — privacy note**: Reverse image search sends the image (or a thumbnail of it) to an external search engine. This is the only action in Jura Trace that transmits data outside your device. It is opt-in: you must click the link to trigger it. If you are working with sensitive material — images from a conflict zone, identifying information, legal evidence — consider whether reverse image search is appropriate before clicking.

Jura Trace does not control what the search engines do with your submission. Check the privacy policies of the search engines you use.

The 'Investigate further' section also links to relevant in-app resources: the Methodology page (which explains each detector in plain language) and the in-app help for the VERIFY section.

---

## Limitations and honest disclaimers

Jura Trace is a forensic tool, not an oracle. Understanding its limitations is essential to using it responsibly.

**A clean result is not proof of authenticity.**
A trust score of 90 and an 'Authentic' verdict means the file shows no technical signs of manipulation. It does not mean the events depicted occurred, that the file was captured when or where it is claimed, or that the original source is trustworthy. Forensic analysis tells you about the technical history of a file — not about the world it depicts.

**AI-generated images are improving rapidly.**
The deepfake classifier was trained on a corpus of images from tools available up to early 2026. New generative models may produce images that show fewer of the technical signatures the classifier looks for. Detection accuracy will be lower for images generated by tools that post-date the training corpus.

**Compression erases evidence.**
Heavy JPEG compression, social media processing, and screen-capture re-encoding all degrade the forensic signals that detectors rely on. A heavily compressed image may return an 'Inconclusive' verdict not because it is authentic, but because the evidence has been eroded. When possible, work from the highest-quality copy available.

**The regional detectors do not run in Standard mode.**
If you need to detect composite images — where different regions of an image come from different sources — you must use Deep mode. Standard mode is not sufficient for this use case.

**Metadata can be fabricated.**
EXIF data can be written or rewritten by any image editing application. The presence of realistic-looking EXIF data does not confirm a photograph is genuine — it confirms that EXIF data is present.

**C2PA does not solve everything.**
As described above, a valid C2PA credential shows that the file has not changed since it was signed. It does not show that the content is authentic, and signing an AI-generated image creates a valid credential for that AI-generated image.

**The system is not deterministic across formats.**
Different file formats, codecs, and quality settings produce different baseline characteristics. A finding that is unusual for a camera JPEG might be normal for a WebP exported from a browser. Jura Trace accounts for this where possible, but results should always be interpreted in the context of the file's origin.

**Results should inform judgement, not replace it.**
These tools are designed to support — not supplant — the judgement of the person using them. A trained journalist, archivist, or fact-checker brings contextual knowledge that no automated system can replicate. Use the results as one layer of evidence alongside your own assessment.

---

## Related guides

- [Getting Started with Jura Trace](./getting-started.md) — installation and first steps
- [Protect Workflow Guide](./protect-guide.md) — embedding C2PA credentials and watermarks
- [Architecture overview](../ARCHITECTURE.md) — technical detail on how the pipeline works
- In-app Methodology — available from the '?' menu inside Jura Trace; explains every detector in plain language with its accuracy, limitations, and the investigation modes in which it runs
