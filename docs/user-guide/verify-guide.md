---
title: "Check guide: Jura Trace"
description: "A guide to checking files with Jura Trace: investigation modes, the combined signal score, forensic signals, Content Credentials, video analysis and exporting results."
last-updated: 25 March 2026
status: published
---

# Check guide

The Check page of Jura Trace looks at a file and gives you a structured picture of its technical history. It runs a set of forensic checks, each looking at a different aspect of the file, and combines the findings into a combined signal score out of 100 and a band. This guide explains what each part of the analysis means, how to interpret the results, and what the analysis cannot tell you.

---

## Table of Contents

1. [Investigation modes](#investigation-modes)
2. [The combined signal score and the band](#the-combined-signal-score-and-the-band)
3. [Metadata analysis](#metadata-analysis)
4. [Forensic signals](#forensic-signals)
5. [Content Credentials](#content-credentials-in-a-check)
6. [Video and audio](#video-and-audio)
7. [PDF documents](#pdf-documents)
8. [Exporting results](#exporting-results)
9. [Investigate further](#investigate-further)
10. [Limitations and honest disclaimers](#limitations-and-honest-disclaimers)

---

## Investigation modes

Every check starts with choosing an investigation mode. The mode controls which detectors run and how much processing time the analysis takes.

| Mode | Analysis depth | Approximate time | When to use |
|---|---|---|---|
| Standard | Core pipeline only | 3–10 seconds | Quick triage — initial assessment of whether a file warrants closer attention |
| Deep | All detectors, including region-based analysis | 30–60 seconds | When you plan to act on the result — write a story, publish, include in a report, or submit to a formal record |

**Standard mode** runs the essential checks: EXIF metadata analysis, Error Level Analysis (a technique that reveals compression inconsistencies), noise analysis, copy-move detection, perceptual fingerprinting, and the Content Credentials check.

**Deep mode** adds four region-based forensic detectors that identify composite images — cases where different parts of an image originate from different sources. It also runs the full deepfake classification pipeline, including the trained AI classifier. Every analysis (Standard or Deep) writes a hash-chained audit-log entry to your local database; if the result will be cited in a formal record or legal document, run Deep mode and export the ZIP case file alongside the audit-log entry.

For video files, the mode also determines how many frames are sampled for deepfake analysis: 6 frames (Standard) or 20 frames (Deep).

---

## The combined signal score and the band

After a check, Jura Trace shows four rows (Content Credentials, Signs of editing, Signs of AI, File details), a combined signal score and a band.

### Combined signal score

One number from 0 to 100, from the automatic checks and the camera details. Higher means fewer signs of editing or AI were found. It does not decide for you.

Some findings hold the score down whatever the other checks say. For example, when two regional checks flag the same image the score is held at 55 or below, and a small image is held at 55 or below because the checks see less in it. The result says when this has happened.

### Bands

- **High Trust**: 70 or more, with at least one positive sign (such as camera details or valid Content Credentials) and no strong concern.
- **Uncertain**: 40 to 69, or mixed results. Look at the rows to see why.
- **Low Trust**: below 40. Several checks found something.
- **Inconclusive**: there was too little to go on, for example a screenshot or a file the checks could not read.

An Inconclusive result does not mean anything is wrong with the file. It means the checks cannot say either way.

If Content Credentials say AI was used, the Signs of AI row is flagged and the score is held low, whatever the detectors say.

The band is a starting point for your own judgement, not a replacement for it.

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

Metadata flags count towards the combined signal score, but none decides the result on its own. A photograph that has been professionally edited will often have several flags that are entirely legitimate.

---

## Forensic signals

The forensic signals section shows the output of each individual detector. In Standard mode you will see the core signals; Deep mode adds the regional detectors.

[Screenshot: Forensic signals panel showing a list of detectors with scores and status badges]

### Core detectors

**Error Level Analysis (ELA)** — re-compresses the image at a known quality level and examines the difference between the re-compressed version and the original. Areas that have been copied, pasted, or edited at a different time often show a different error level from the surrounding image. A high ELA score or clearly delineated regions in the ELA heatmap are a signal of potential manipulation.

**Noise Analysis** — examines the distribution of random pixel-level variation (noise) across the image. Unedited camera images have consistent noise patterns. Composited images, where sections have been pasted from different sources, often show abrupt noise changes at the boundaries. The noise heatmap visualises this variation across the image.

**Copy-Move Detection** — looks for regions within the image that have been duplicated and moved to another position. This is a common technique in image manipulation, used to cover up or duplicate elements. Matched regions are highlighted in the visualisation.

**Deepfake and AI Detection** — an ensemble of two trained classifiers. GBM v4 (Gradient Boosting Machine) uses 80 features covering noise statistics, spectral patterns, texture descriptors and demosaic coherence, and was trained on 10,712 images (cross-validation AUC-ROC 0.9868; false positives on camera photos 4.54% and AI recall 92.52%, both measured on its training images). The AI image probe runs in parallel. From v1.3.0 it is the B2 probe, a logistic regression on image features from three encoders (CLIP ViT-B/32, PE-Core-B16 and Community Forensics ViT-S/16), trained on the v10 training set plus images from 2026 generators; its results will be published with v1.3.0. It replaces the v10onnx probe (CLIP features only) used in v1.0.0 to v1.2.0. The model cards in `docs/model-cards/` give the detail. Their ensemble score drives the verdict.

The AI check gives one of three readings. A high score is flagged as patterns often seen in AI images. A low score reads "Looks like a camera photo". A score in between reads Inconclusive. The reading feeds the Signs of AI row.

**JPEG Ghost Analysis** — analyses the image at multiple compression quality levels and looks for regions that appear to originate from a different compression history. A region that was copied from a JPEG file and pasted into another JPEG file will typically show a characteristic "ghost" at certain quality levels. Counts towards the combined signal score at half the weight of ELA, noise, and copy-move pending empirical calibration.

### Regional detectors (Deep mode only)

**Segmented ELA** — divides the image into an 8×8 grid and runs Error Level Analysis on each region independently. This reveals inconsistencies between regions that might not be visible in a whole-image analysis — for example, a sky that was generated separately from the foreground.

**Colour Temperature** — analyses the colour balance of different regions and checks for consistency. Composited images often have visible colour temperature shifts at region boundaries, even after attempts to colour-correct the composite.

When Segmented ELA and Colour Temperature both flag the same image, the combined signal score is held at 55 or below, reflecting that multiple independent signals pointing to the same conclusion is a stronger finding than any one signal alone.

### On-demand investigation tools (Expert View)

Three detectors were demoted from the automatic scoring pipeline in April 2026 after a forensic audit rated their discriminative power too low to contribute reliably, but they remain available as manual investigation tools in Expert View. They do **not** count towards the combined signal score.

**Neighbouring Pixel Relationships (NPR)** — examines the statistical relationships between adjacent pixels. Demoted because the Tan et al. AAAI 2024 paper on which the signal is based uses NPR features as input to a learned classifier rather than a standalone threshold, and the UnivFD probe already encodes upsampling artefacts at a higher level of abstraction.

**Shadow Consistency** — estimates the direction of the dominant light source in each region. Demoted because the gradient-weighted estimate is noisy on textured scenes; the canonical Kee-O'Brien-Farid 2013 shadow-constraint technique requires user-placed shadow/object point pairs and is better suited as a manual ROI tool.

**Splice Boundary Detection** — runs three edge-detection signals (JPEG grid alignment, noise boundaries, feathering). Demoted because the three-signal fusion is heuristic stacking without published validation, and in production the detector never set a suspicious flag.

---

## Content Credentials in a check

When Jura Trace checks a file, it looks for embedded Content Credentials (a C2PA manifest). The result appears in the Content Credentials row and card.

[Screenshot: C2PA credential panel showing status, signing date, and claim generator]

### Credential status

**Signature valid**: the credentials are present and the file matches what was signed. The file has not changed since signing. The row also says whether the signer is on a trust list.

**Signature valid, signer not on a trust list** (amber): the file has not been altered since signing, but no trust list vouches for the signer. Anyone can put any name in a self-signed certificate, so the panel shows "Name in the certificate" rather than "Issued by", and who signed cannot be confirmed.

**Signature failed**: the credentials are present, but the file or the credentials changed after signing. That can be deliberate editing, or the file being saved again, compressed or stripped by a platform.

**Not found**: no Content Credentials were found. This is the most common result, because most files have never been signed. It tells you nothing either way.

### AI declaration detection

Some generative AI tools embed a C2PA credential that explicitly declares the content is AI-generated. When Jura Trace finds such a credential, it says so in the results, flags the Signs of AI row and **holds the combined signal score low**, even if the credential itself is valid.

This is correct and deliberate behaviour. A valid credential on an AI image says that AI was used. It is not a sign that what the image shows is real. The band reflects this.

This is one case where a valid credential goes with a Low Trust band. A valid credential tells you what was signed. It does not tell you that what was signed was real.

### What a valid credential does and does not show

A valid credential shows that the file you are looking at has not changed since it was signed with Jura Trace (or another C2PA-compatible tool). Who signed it is confirmed only when the signer is on a trust list. It does not show:
- That the content depicts what it claims to depict
- That the events shown occurred
- That the file was not manipulated before it was signed

### Watermark check (images)

Since v1.3.0, Jura Trace looks for an invisible TrustMark watermark of the kind the Protect page adds. The watermark is a random ID that carries no name. Jura Trace reports it only when it matches the file's own Content Credentials or this computer's watermark register, and it never shows the ID itself.

- **Matched**: the row says where the match came from. A register match shows the file beside the register's thumbnail so you can compare them, because someone could copy a watermark onto a different picture.
- **Possible watermark, not linked**: something was read, but it matches neither the credentials nor the register.
- **No watermark found**: watermarks can be lost through heavy cropping, editing or deliberate removal, so a missing watermark tells you nothing.
- **Not checked**: the reader is not installed, the Analysis Engine was not running, or the picture could not be read.

The watermark check never changes the combined signal score or the band.

---

## Video and audio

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

Jura Trace analyses PDF files read only, in a document mode. PDFs are accepted in single and batch checks, the `jura` command line and the REST API. Other document types (DOCX, TXT, CSV, RTF, Office spreadsheets and presentations) are refused, and so are PDFs over 200 MB.

**What runs on a PDF:**
- A check of the file's structure.
- Its recorded history: the software it names as its producer and creator, the dates it gives, whether it has more than one saved section, whether it has signature fields or redaction marks, whether it declares PDF/A, and how many fonts it embeds. Anyone who edits a PDF can change these fields, so treat them as leads, not proof.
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

**Content Credentials in PDF files.** Jura Trace reads Content Credentials in a PDF and checks their signature. Jura Trace is a C2PA Conformant Validator for JPEG, PNG, TIFF and WebP. That listing does not cover PDF. So what a PDF result says about Content Credentials is a reading of the file, without the conformance listing behind it.

**File details for a PDF.** A PDF has no camera details. The File details row shows what the PDF records about itself: the software it names as its creator and producer, the dates it gives for when it was created and last changed, its PDF version and its number of pages. The file states these details itself and they are easy to change. They do not change the band. The PDF details may say the file has more than one saved section. Microsoft Office and other tools often write more than one in a single save, so this alone says nothing about editing, and Jura Trace does not flag it.

The PDF details also show, without changing the band or flagging anything:

- **Title and author.** The author is a person's name stored in the file. It is shown on the result screen and left out of the PDF report.
- **The XMP record.** A PDF can record its details in two places: its document information and an XMP record. Jura Trace shows both, with any history the XMP record lists. When the two disagree on the software, or give dates more than one day apart, the result says so in one sentence.
- **Redaction marks.** The text under a redaction mark that is not yet applied may still be in the file. Jura Trace counts these marks and does not read what is under them.
- **Signatures.** The signer name and signing time the file states, and how much of the file each signature covers, with the number of later saves added after signing. Jura Trace does not check who the signer is or whether their certificate is trusted.

---

## Exporting results

Jura Trace gives you two ways to export the results of a check.

### PDF report

Click **'Export PDF'** on the results page to make a formatted PDF report. The report contains:

- The file name, format, and analysis date
- The combined signal score out of 100 and the band
- The investigation mode used
- A summary of each detector's findings
- The full metadata flag list
- The Content Credentials status

The PDF report is designed to be attached to editorial decisions, institutional acquisition records, or case files. It includes a note that the report was generated by Jura Trace and the version number.

[Screenshot: Example PDF report showing header, band, and signal summary]

### ZIP Case Export

Click **'Export case'** to generate a ZIP archive containing:

- The PDF report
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

The 'Investigate further' section also links to relevant in-app resources: the Methodology page (which explains each detector in plain language) and the in-app help for the Check page.

---

## Limitations and honest disclaimers

Jura Trace is a forensic tool, not an oracle. Understanding its limitations is essential to using it responsibly.

**A clean result does not mean the file is real.**
A score of 90 in the High Trust band means the checks found no sign of editing or AI. It does not mean the events shown happened, that the file was made when or where it is said to have been, or that the source can be trusted. These checks tell you about the file's technical history, not about the world it shows.

**AI-generated images are improving rapidly.**
The deepfake classifier was trained on a corpus of images from tools available up to early 2026. New generative models may produce images that show fewer of the technical signatures the classifier looks for. Detection accuracy will be lower for images generated by tools that post-date the training corpus.

**Compression erases evidence.**
Heavy JPEG compression, social media processing, and screen-capture re-encoding all degrade the forensic signals that detectors rely on. A heavily compressed image may get an Inconclusive band, not because nothing is wrong with it, but because the evidence has worn away. When possible, work from the highest-quality copy available.

**The regional detectors do not run in Standard mode.**
If you need to detect composite images — where different regions of an image come from different sources — you must use Deep mode. Standard mode is not sufficient for this use case.

**Metadata can be fabricated.**
EXIF data can be written or rewritten by any image editing application. Realistic EXIF data does not show that a photograph is real. It only shows that EXIF data is present.

**C2PA does not solve everything.**
As described above, a valid C2PA credential shows that the file has not changed since it was signed. It does not show that what the content shows is true, and signing an AI-generated image creates a valid credential for that AI-generated image.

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
