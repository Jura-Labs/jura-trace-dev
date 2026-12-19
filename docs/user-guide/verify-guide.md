---
title: "Check guide: Jura Trace"
description: "A guide to checking files with Jura Trace: Quick and Deep, the score and band, the forensic checks, Content Credentials, video files and exporting results."
last-updated: 14 December 2026
status: published
---

# Check guide

The Check page of Jura Trace looks at a file and gives you a structured picture of its technical history. It runs up to 15 forensic checks (14 for images, 1 for PDFs), each looking at a different aspect of the file, and combines the findings into a combined signal score out of 100 and a band. This guide explains what each part of the analysis means, how to interpret the results, and what the analysis cannot tell you.

---

## Table of Contents

1. [Quick and Deep](#quick-and-deep)
2. [The combined signal score and the band](#the-combined-signal-score-and-the-band)
3. [Metadata analysis](#metadata-analysis)
4. [Forensic signals](#forensic-signals)
5. [Content Credentials](#content-credentials-in-a-check)
6. [Video and audio files](#video-and-audio-files)
7. [Images that are too large](#images-that-are-too-large)
8. [Check from your file manager](#check-from-your-file-manager)
9. [PDF documents](#pdf-documents)
10. [Exporting results](#exporting-results)
11. [Investigate further](#investigate-further)
12. [Limitations and honest disclaimers](#limitations-and-honest-disclaimers)

---

## Quick and Deep

Every check runs in one of two modes.

| Mode | What runs | Approximate time | When to use |
|---|---|---|---|
| Quick | 4 image checks: camera metadata, ELA (JPEG only), the AI classifier and the AI image comparison. Also reads Content Credentials and looks for a watermark. | about 15 seconds | A first look, to decide whether a file needs more attention |
| Deep | Everything in Quick, plus noise, copy-move, JPEG ghost, regional ELA, colour temperature, DCT and Fourier: 11 image checks in all (8 for a file that is not a JPEG). From the result you can also start 3 on-demand checks: neighbouring pixels, shadow consistency and splice boundary. | about a minute | When you plan to act on the result: write a story, publish, include it in a report or a formal record |

DCT, Fourier and the 3 on-demand checks are shown but do not change the score. Every check, Quick or Deep, writes a hash-chained entry to the audit log on your computer. If the result will be cited in a formal record, run Deep and export the ZIP case file alongside it.

Each check is described, with its sources and what it cannot tell you, in [The forensic checks in Jura Trace 1.3](../forensic-checks.md).

---

## The combined signal score and the band

After a check, Jura Trace shows four rows (Content Credentials, Signs of editing, Signs of AI, File details), a combined signal score and a band.

### Combined signal score

One number from 0 to 100, from the automatic checks and the camera details. Higher means fewer signs of editing or AI were found. It does not decide for you.

Some findings hold the score down whatever the other checks say. For example, when two regional checks flag the same image the score is held at 55 or below, and a small image is held at 55 or below because the checks see less in it. The result says when this has happened.

### Bands

- **High Trust**: 70 or more, with at least one positive sign (such as camera details or valid Content Credentials) and no strong concern.
- **Uncertain**: 40 to 69, or a higher score held down by a rule (for example a check that did not finish). Look at the rows to see why.
- **Low Trust**: below 40. Several checks found something.
- **Inconclusive**: there was too little to go on, for example a screenshot or a file the checks could not read.

An Inconclusive result does not mean anything is wrong with the file. It means the checks cannot say either way.

If Content Credentials say AI was used, the Signs of AI row is flagged and the score is held low, whatever the other checks say.

The band is a starting point for your own judgement, not a replacement for it.

---

## Metadata analysis

The metadata analysis section appears in all investigation modes. It examines the file's EXIF data (a standardised block of technical information embedded in most image files) for internal inconsistencies.

[Screenshot: Metadata analysis section showing flags list and trust contribution]

### Common metadata flags

**Missing camera data**: the file has no record of a camera model or lens. Camera originals usually carry it. Shared copies usually do not, because messaging apps and social platforms remove it, so its absence is not by itself a sign of AI.

**Timestamp inconsistency**: the date embedded in the EXIF data does not match the file's modification date, or internal timestamps are mutually inconsistent.

**GPS data stripped**: location information is absent from an image where it would be expected (e.g. a press photograph where other metadata is present and intact).

**Software field present**: the EXIF data records that the image was processed by specific software (e.g. Adobe Photoshop, GIMP, Stable Diffusion). This is a flag, not a finding. Many legitimate photographs pass through editing software.

**Fields populated / fields total**: the proportion of EXIF fields that contain values. A very low proportion can suggest the metadata was created or reconstructed rather than captured by a camera, or that a messaging app or platform removed it.

Metadata flags count towards the combined signal score, but none decides the result on its own. A photograph that has been professionally edited will often have several flags that are entirely legitimate.

---

## Forensic signals

The forensic signals section shows the result of each check. Quick shows the four Quick checks; Deep adds the rest.

[Screenshot: Forensic signals panel showing a list of checks with scores and status badges]

### Checks that run in Quick and Deep

**Error Level Analysis (ELA)**: re-compresses the image at a known quality level and examines the difference between the re-compressed version and the original. Areas that have been copied, pasted, or edited at a different time often show a different error level from the surrounding image. A high ELA score or clearly delineated regions in the ELA heatmap are a signal of potential manipulation.

**Noise Analysis** (Deep): examines the distribution of random pixel-level variation (noise) across the image. Unedited camera images have consistent noise patterns. Composited images, where sections have been pasted from different sources, often show abrupt noise changes at the boundaries. The noise heatmap visualises this variation across the image.

**Copy-Move Detection** (Deep): looks for regions within the image that have been duplicated and moved to another position. This is a common technique in image manipulation, used to cover up or duplicate elements. Matched regions are highlighted in the visualisation.

**AI classifier and AI image comparison**: two trained models that look for signs of AI generation. GBM v4 is a gradient boosting classifier on 80 forensic features (noise statistics, spectral patterns, texture and demosaic coherence). The B2 probe is a logistic regression on image features from three encoders (CLIP ViT-B/32, PE-Core-B16 and Community Forensics ViT-S/16). Their results, and the tests behind them, are in the model cards in `docs/model-cards/`.

The AI check gives one of three readings. A high score is flagged as patterns often seen in AI images. A low score reads "Looks like a camera photo". A score in between reads Inconclusive. The reading feeds the Signs of AI row.

**JPEG Ghost Analysis** (Deep, JPEG only): analyses the image at multiple compression quality levels and looks for regions that appear to originate from a different compression history. A region that was copied from a JPEG file and pasted into another JPEG file will typically show a characteristic "ghost" at certain quality levels. It counts towards the score at half the weight of ELA, noise and copy-move.

### Regional checks (Deep only)

**Regional ELA**: divides the image into an 8×8 grid and runs Error Level Analysis on each region independently. This reveals inconsistencies between regions that might not be visible in a whole-image analysis (for example, a sky that was generated separately from the foreground).

**Colour Temperature**: analyses the colour balance of different regions and checks for consistency. Composited images often have visible colour temperature shifts at region boundaries, even after attempts to colour-correct the composite.

Colour temperature counts towards the score only when regional ELA also flags the image. When both flag it, the score is held at 55 or below.

**DCT and Fourier** (Deep): look at the frequency patterns of the image for signs left by resizing, re-saving or generation. They are shown but do not change the score.

### On-demand checks (from a Quick or Deep result)

These three checks are started by you from a Quick or Deep result. They do not change the score.

**Neighbouring Pixel Relationships (NPR)**: looks at how each pixel relates to its neighbours, where upsampling in many image generators leaves traces (Tan et al., CVPR 2024).

**Shadow Consistency**: estimates the direction of the main light source in each region. It is noisy on textured scenes, so treat it as a pointer for a closer look.

**Splice Boundary**: looks for edges where one picture may have been pasted into another, using JPEG grid alignment, noise boundaries and feathering. In 1.3 it does not raise a flag on its own; read its findings as notes.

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

### AI label in the file (images)

Some AI tools and apps write a label into the file's own details to say it was made with AI. China's standard for AI content labels (GB 45438-2025) asks for one, and the IPTC photo metadata standard has AI fields too. Jura Trace reads both in image files and shows what it finds in File details and in the PDF report, with the place it found it.

- Anyone can add or remove a label, so it says what the file claims and not how the image was made. Read it with the other evidence.
- China's standard has three values: made by AI, may have been made by AI, and suspected of being made by AI. The last two are guesses.
- When a file has more than one label, the row also says whether they agree.
- A label can hold a code for the maker or for the app that shared the file. Codes can contain personal details, so Jura Trace shows only how many characters a code has, never the code itself.
- When no label is found there is no row. A missing label tells you nothing: most files have none, and sharing apps often remove file details.

The label never changes the combined signal score or the band. PDF, video and audio files have no AI label row.

### What a valid credential does and does not show

A valid credential shows that the file you are looking at has not changed since it was signed with Jura Trace (or another C2PA-compatible tool). Who signed it is shown only when the signer is on a trust list. It does not show:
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

## Video and audio files

MP4 and MOV video and M4A audio are read for their Content Credentials only. Jura Trace reads and validates any Content Credentials in the file and shows a preview of a video. It does not read the video's or audio's own details, it does not examine the pictures or the sound for AI or editing, and the result says so first. There is no score. The band comes from the Content Credentials alone: credentials that declare AI generation, or that fail validation, give Low Trust; valid credentials from a signer on a C2PA trust list give Uncertain; anything else gives Inconclusive.

Most video and audio shared through messaging apps or social media arrives with its Content Credentials removed, so finding none tells you nothing about the recording itself. The C2PA conformance listing covers JPEG, PNG, TIFF and WebP, not video or audio.

The app's file picker leaves out other video and audio, such as WebM, MKV, WAV and MP3. Sent through the REST API, or named on its own on the `jura` command line, such a file is treated like MP4: no examination of the pictures or sound, and no score.

## Images that are too large

An image over 20,000 pixels on a side, or over 179 megapixels in total, is too large to check. Jura Trace reads only the image's size from the file, says it is too large, gives its size and does not check it. In a batch, the other files are still checked and the files that were too large are listed when the batch ends. An import on the Protect page skips them the same way.

## Check from your file manager

You can send JPEG, PNG, TIFF, WebP, HEIC and AVIF images to Jura Trace from the file manager. If Jura Trace is already open, the files go to that window. One file is checked straight away in your saved mode, and several go to the batch list. PDF, MP4, MOV and M4A files are not offered there, so open those from the Check page.

- **macOS:** in Finder, Control-click an image, choose Open With, then Jura Trace. You can also drop images on the Jura Trace icon in the Dock. Jura Trace does not become the default app for any file type.
- **Windows:** in File Explorer, right-click an image and choose Check with Jura Trace. On Windows 11 it is under Show more options. The entry comes with the EXE installer (the file ending in setup.exe) only for now, so an install from the MSI file does not have it. Your default app for images does not change, and uninstalling Jura Trace removes the entry.
- **Linux:** in your file manager, right-click an image, choose Open With, then Jura Trace. This comes with the .deb package. The AppImage does not add it.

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

**No score.** A PDF gets a band but no score. The band comes from its Content Credentials and from whether the file names an AI image tool as the software that made it:

| Content Credentials | Band |
|---|---|
| Declare AI generation, or fail validation. A declaration of AI generation in the file's XMP metadata counts too, and so does a PDF that names an AI image tool as its producer or creator | Low Trust |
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
- A summary of each check's findings
- The full metadata flag list
- The Content Credentials status

The PDF report is designed to be attached to editorial decisions, institutional acquisition records, or case files. It includes a note that the report was generated by Jura Trace and the version number.

[Screenshot: Example PDF report showing header, band, and signal summary]

### ZIP Case Export

Choose **Save evidence**, then **Case files (ZIP)**, to save a ZIP archive containing:

- `README.txt`
- `report.json`: the whole result, including the file's SHA-256, the Trace and engine versions, the full model hashes and the Content Credentials block
- `methodology.txt`
- `detectors-run.json`: the exact checks that ran
- a `heatmaps` folder with the pictures and a note on reading them

The ZIP does not hold the PDF report or a copy of the original file. Add them yourself if you want them in the same archive. [Keeping a check fit for a case file](case-file.md) says what each export holds.

The ZIP export is designed for analysts who need to share findings with colleagues, retain evidence, or import results into another system. `report.json` holds all the data that the PDF summarises.

---

## Investigate further

Reverse image search looks for other pages on the web that show the image you are checking. It can help you find earlier copies, where the image first appeared, or other places it has been published. It uses Google Cloud Vision with your own API key, which you add in Settings, Reverse image search.

It works only in Enhanced network mode, and only for an image file on your computer. Choose **Search with Google** under the results. Jura Trace asks you before every search and sends nothing until you choose **Send to Google and search**. The results list the pages Google found, as text. They show where else an image appears, not whether it is real, and they do not change the score.

> **Privacy note.** A search sends a copy of the image to Google, under your Google account, and Google's terms apply. Jura Trace removes the location, camera serial numbers and Content Credentials from the copy first; the picture, any caption, the time it was taken and the camera model still go. If they cannot be removed, nothing is sent. Jura Labs does not see the image. If you are working with sensitive material, such as images from a conflict zone or legal evidence, think about whether a search is appropriate. Every connection Jura Trace can make is listed in the [methodology overview](../methodology.md).

The 'Investigate further' section also links to relevant in-app resources: the Methodology page (which explains each check in plain language) and the in-app help for the Check page.

---

## Limitations and honest disclaimers

Jura Trace is a forensic tool, not an oracle. Understanding its limitations is essential to using it responsibly.

**A clean result does not mean the file is real.**
A score of 90 in the High Trust band means the checks found no sign of editing or AI. It does not mean the events shown happened, that the file was made when or where it is said to have been, or that the source can be trusted. These checks tell you about the file's technical history, not about the world it shows.

**AI-generated images are improving rapidly.**
The deepfake classifier was trained on a corpus of images from tools available up to early 2026. New generative models may produce images that show fewer of the technical signatures the classifier looks for. Detection accuracy will be lower for images generated by tools that post-date the training corpus.

**Compression erases evidence.**
Heavy JPEG compression, social media processing, and screen-capture re-encoding all degrade the signals the checks rely on. A heavily compressed image may get an Inconclusive band, not because nothing is wrong with it, but because the evidence has worn away. When possible, work from the highest-quality copy available.

**The regional checks run only in Deep.**
If you need to look for composite images, where parts of an image come from different sources, use Deep. Quick is not enough for this.

**Metadata can be fabricated.**
EXIF data can be written or rewritten by any image editing application. Realistic EXIF data does not show that a photograph is real. It only shows that EXIF data is present.

**C2PA does not solve everything.**
As described above, a valid C2PA credential shows that the file has not changed since it was signed. It does not show that what the content shows is true, and signing an AI-generated image creates a valid credential for that AI-generated image.

**The system is not deterministic across formats.**
Different file formats, codecs, and quality settings produce different baseline characteristics. A finding that is unusual for a camera JPEG might be normal for a WebP exported from a browser. Jura Trace accounts for this where possible, but results should always be interpreted in the context of the file's origin.

**Results should inform judgement, not replace it.**
These tools are designed to support the judgement of the person using them, not to replace it. A trained journalist, archivist, or fact-checker brings contextual knowledge that no automated system can replicate. Use the results as one layer of evidence alongside your own assessment.

---

## Related guides

- [Getting Started with Jura Trace](./getting-started.md): installation and first steps
- [Reading a result](./reading-a-result.md): what each result means and what to do next
- [What has been tested, and by whom](./testing-and-evidence.md): independent checks, outside benchmarks and our own tests
- [Keeping a check fit for a case file](./case-file.md): hashes, exports, the activity log and case notes
- [Protect Workflow Guide](./protect-guide.md): embedding C2PA credentials and watermarks
- [Architecture overview](../ARCHITECTURE.md): technical detail on how the pipeline works
- In-app Methodology: available from the '?' menu inside Jura Trace; explains every check in plain language, with its limits and the mode in which it runs
