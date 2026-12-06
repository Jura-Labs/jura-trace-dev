---
title: "Protect Workflow Guide — Jura Trace"
description: "A complete guide to protecting your digital assets with C2PA provenance signing, invisible watermarking, and batch operations in Jura Trace."
last-updated: 25 March 2026
status: published
---

# Protect Workflow Guide

The PROTECT section of Jura Trace gives you tools to embed lasting, verifiable provenance into your digital files. Once protected, a file carries a tamper-evident record of its origins — a provenance chain that travels with it no matter where it is shared, published, or downloaded. This guide explains how each protection method works, when to use it, and what it cannot do.

---

## Table of Contents

1. [C2PA provenance signing](#c2pa-provenance-signing)
2. [Invisible watermarking](#invisible-watermarking)
3. [Batch watermarking](#batch-watermarking)
4. [Asset catalogue and fingerprinting](#asset-catalogue-and-fingerprinting)
5. [Best practices](#best-practices)
6. [Limitations](#limitations)

---

## C2PA provenance signing

### What is C2PA?

C2PA stands for the Coalition for Content Provenance and Authenticity (C2PA), an open industry standard for embedding tamper-evident provenance information directly inside a file. It is the same standard used by Adobe Photoshop, the BBC, and Microsoft to mark the origins of digital content.

When you sign a file with Jura Trace, a C2PA Content Credential is embedded into the file itself — not stored in a separate sidecar file, not held on a server. The credential travels with the file.

### What gets embedded

A C2PA credential records:

- A cryptographic hash of the file's content at the moment of signing. If any pixel, frame, or byte is later changed, this hash will no longer match, and the credential will be reported as invalid.
- The date and time of signing.
- The claim generator — the application and version that created the credential (Jura Trace, version number).
- Any assertions you choose to add: creator name, organisation, copyright notice, or a description.

The credential does **not** contain your name or contact details unless you explicitly enter them. It does not track who has opened or shared the file.

### Supported formats for C2PA signing

| Format | File types | Notes |
|---|---|---|
| Images | JPEG, PNG, WebP, TIFF | Most common archive and web formats |
| Video | MP4 (H.264/H.265), MOV (QuickTime) | Requires FFmpeg for video metadata |
| Audio | WAV, MP3 | Requires FFmpeg for audio metadata |

Jura Trace does not sign or watermark PDF files. It can read a PDF's Content Credentials on the Check page (see the [Check workflow guide](./verify-guide.md#pdf-documents)).

> **Note**: 3D model support (GLB, OBJ) is planned for a future release and is not yet available.

### How to sign a file

1. Open **PROTECT** from the navigation bar.
2. Drag your file into the import area, or click 'Browse'.
3. Review the metadata panel. Jura Trace reads the file's existing EXIF metadata (camera model, creation date, location) and displays it. You can add a creator name, organisation, or description.
4. Click **'Sign with C2PA'**.
5. Choose where to save the protected file. The original is never overwritten.

[Screenshot: PROTECT page showing the metadata panel and Sign with C2PA button]

The signed file will have `-protected` added to its filename by default. When someone later verifies this file with Jura Trace (or any other C2PA-compatible tool), they will see the credential and whether it remains valid.

### What "valid" and "invalid" mean

- **Valid credential** — the file has not been altered since signing. The content matches the signed hash.
- **Invalid credential** — the file has been modified since signing, or the credential has been tampered with. This does not necessarily mean deliberate manipulation — converting a JPEG to PNG, re-saving at a different quality, or stripping metadata can all invalidate a credential.
- **No credential** — the file was never signed, or the credential was removed.

A valid credential proves the file matches its signed version. It does not prove the signed version was authentic — someone could sign an AI-generated image and create a valid credential for it. See [Limitations](#limitations) below.

---

## Invisible watermarking

Since v1.3.0, Protect can hide an invisible watermark in a picture. Watermarking is optional and you choose it file by file.

### How it works

Jura Trace uses Adobe's open TrustMark method (variant Q). It hides a random 61-bit ID in the pixels of a new copy of the picture. The ID is a random number that carries no name, no organisation and no other details. Anyone with the open TrustMark reader can read it, and every copy of the marked file carries the same one.

This computer's watermark register links the ID to the file and keeps a small thumbnail of the marked copy. The register lives in your local database and is never sent anywhere.

### Mark first, then sign

Add the watermark before you add Content Credentials, then sign the marked copy. The credentials then record the watermark, and the register keeps a copy of them. A file that already has Content Credentials cannot be watermarked, because new pixels would remove them.

### How to add a watermark

1. Open **PROTECT** and import an image.
2. Open the asset and click **Watermark**.
3. Read the panel. Tick the box only if the picture does not need to stay untraceable to you or to a source.
4. Click **Embed Watermark**.

The marked copy is saved beside the original, which is not changed. JPEG stays JPEG; other formats are saved as PNG, which may be larger. If the watermark changed the picture more than usual, or the picture is long and narrow so only the centre is marked, Protect says so.

### What Jura Trace reports

Jura Trace reports a watermark only when it matches the file's own Content Credentials or this computer's register. A register match shows the file beside the register's thumbnail so you can compare them, because someone could copy a watermark onto a different picture. A watermark never changes the trust score.

### Supported formats for watermarking

Images only: JPEG, PNG, WebP, TIFF and BMP. Video and audio cannot be watermarked.

---

## Batch watermarking

1. In the asset library, select the images you want to mark.
2. Click **Watermark Selected**. Images that are already marked or already signed are left out.
3. Read the panel, tick the box, and click **Begin Watermarking**.

A progress bar shows how many files have been processed. You can stop after the current file; files already processed keep their watermarks and the rest are unchanged. When the batch completes, a summary lists any files that failed or need a second look.

### Batch C2PA signing

> **Note**: Batch C2PA signing is planned for a future release. Currently, C2PA signing must be done one file at a time.

---

## Asset catalogue and fingerprinting

Every file you import into PROTECT is added to your asset catalogue — a local database of your protected assets.

### What the catalogue records

For each asset, Jura Trace stores:

- The file's original path and filename
- The file's format and content type
- Three perceptual fingerprints (aHash, dHash, pHash) — these capture the visual content of an image in a compact form, allowing Jura Trace to recognise if a near-identical copy appears later, even after cropping, colour adjustment, or format conversion
- Whether a watermark was added; the watermark register holds its ID and a thumbnail
- The date and time the asset was added

### What fingerprinting is for

A perceptual fingerprint is different from a cryptographic hash. A cryptographic hash changes completely if even one pixel is altered. A perceptual fingerprint compares the visual content — so a JPEG and a PNG of the same image will have nearly identical fingerprints, even though their cryptographic hashes are different.

This allows Jura Trace to detect near-duplicate copies of your assets, even when those copies have been modified slightly to avoid detection. If you verify a file later and its fingerprint matches one in your catalogue, Jura Trace will report this in the verification results.

### Accessing the catalogue

The catalogue is available from the PROTECT section. You can search by filename, filter by date, and view the protection history of any asset. You can also export a CSV of your catalogue for record-keeping.

---

## Best practices

### For museums and archives

- Sign new digital acquisitions with C2PA at the point of ingest. This establishes an unbroken provenance chain from the moment the file enters your system.
- Consider a watermark for files that will be made available for public download or licensed for external use. Add it before you sign.
- Keep your local database backed up. The watermark register lives there. Without it, a watermark can only be matched through the file's own Content Credentials.
- Use Deep mode when verifying files received from external sources. Every analysis writes a hash-chained audit-log entry to your local database that can be referenced in acquisition records.

### For journalists and documentary makers

- Sign all original source material at the point of receipt. A C2PA credential on your copy of an image or video establishes when and how you received it.
- Leave the watermark off any picture that must not be traceable to you or to a source. For other pictures you publish, a watermark added before signing can help you recognise your copy later.
- Remember that a C2PA credential proves the file was not altered after signing. It does not prove the content is true or that it was captured in the circumstances claimed.

### For independent creators and photographers

- A watermark on work you publish online is not visible to viewers. If a copy turns up without credit, Jura Trace on this computer can match it to your register, as long as the watermark has not been lost.
- Sign files before sharing with clients or publishers. If a dispute arises about the original content, the C2PA credential provides evidence.

---

## Limitations

Understanding what Jura Trace cannot do is as important as understanding what it can.

**C2PA credentials do not prove the content is authentic.**
A credential proves the file has not been altered since signing. Anyone can sign a file — including an AI-generated image. A valid credential means you are looking at an unmodified copy of what was signed; it does not mean what was signed was real.

**C2PA credentials can be stripped.**
The credential is embedded in the file's metadata. Most image editors, social media platforms, and messaging apps strip metadata when processing or compressing images. A stripped credential is not the same as an invalid one — it simply means the credential is no longer present. The watermark provides a secondary signal that does not depend on metadata.

**Watermarks can be lost.**
In our tests a watermark usually survived saving again as a JPEG, resizing, flipping left to right and trimming about a tenth off each edge. It was often lost when a picture was cropped further, rotated or captured in a screenshot, and AI editing or deliberate removal can take it out, so a missing watermark proves nothing. Someone could also copy the ID onto a different picture, which is why Verify shows the two pictures side by side.

**The watermark ID alone does not identify you.**
The ID is a random number. It only means something on a computer whose register holds it, or in Content Credentials that record it.

**Video and audio cannot be watermarked.**
These formats are supported for C2PA signing and forensic verification, but not for watermarking.
