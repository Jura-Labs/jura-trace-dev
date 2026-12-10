// SPDX-License-Identifier: AGPL-3.0-or-later

//! PDF internal provenance analysis.
//!
//! Parses a PDF file's Info dictionary, cross-reference table structure,
//! page tree, and annotation layer to extract provenance signals:
//! producer software, creator application, creation and modification dates,
//! incremental save history, digital signatures, redaction annotations,
//! and PDF/A compliance.
//!
//! Uses the `lopdf` crate for PDF object parsing. All fields are optional
//! and degrade gracefully when parsing fails.

use lopdf::{Document, Object};
use serde::{Deserialize, Serialize};

/// Provenance signals extracted from a PDF file.
///
/// All string fields use `Option<String>` — absent metadata is `None`.
/// The `summary` field is always populated with a human-readable overview.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PdfProvenance {
    /// Producing software (e.g. "Adobe PDF Library 15.0", "Microsoft Word",
    /// "LaTeX with hyperref").
    pub producer: Option<String>,
    /// The application that created the original document (before PDF export),
    /// e.g. "Microsoft Word 2019", "Pages 12.0".
    pub creator: Option<String>,
    /// PDF creation date as recorded in the Info dictionary (raw string).
    pub creation_date: Option<String>,
    /// Last modification date (raw string). Different from creation date
    /// when the document has been edited after initial export.
    pub mod_date: Option<String>,
    /// Number of pages.
    pub page_count: u32,
    /// Whether the file contains at least one digital signature dictionary
    /// (`/Type /Sig`).
    pub has_digital_signature: bool,
    /// Whether the end of the file holds more than one cross-reference
    /// section. This does NOT show that the file was edited after it was
    /// made: Office writes two sections in a single save (a hybrid-reference
    /// file), and a linearized file has two by design. Shown as a neutral
    /// note, never as a finding. Requires a scan of the file's last bytes.
    pub has_incremental_saves: bool,
    /// Whether the document contains at least one redaction annotation
    /// (`/Subtype /Redact`).
    pub has_redaction_annotations: bool,
    /// PDF version string from the file header (e.g. "1.4", "1.7", "2.0").
    pub pdf_version: String,
    /// Whether the document declares PDF/A conformance via an `OutputIntents`
    /// entry in the Document Catalog that references an ICC profile with a
    /// `GTS_PDFA1` or `GTS_PDFA` key.
    pub is_pdf_a: bool,
    /// Number of distinct font names embedded in the document.
    pub embedded_font_count: u32,
    /// Human-readable provenance summary for the UI panel.
    pub summary: String,
    /// Info dictionary Title. Display only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Info dictionary Author. Personal data: shown on the result screen
    /// only. Never logged, and never written to the database or a history
    /// row (the result is not stored there).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    /// What the PDF's XMP packet (catalog `/Metadata`) records. `None` when
    /// the file has no XMP packet or it could not be read. Display only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub xmp: Option<PdfXmp>,
    /// Number of redaction annotations (`/Subtype /Redact`): areas marked
    /// for redaction and not yet applied. Counting stops at
    /// [`MAX_REDACTION_MARKS`]. Display only.
    #[serde(default)]
    pub redaction_mark_count: u32,
    /// True when counting stopped at the cap, so there may be more.
    #[serde(default)]
    pub redaction_marks_capped: bool,
    /// Filled signatures (a dictionary with `/ByteRange` and `/Contents`,
    /// whether or not it has `/Type /Sig`), with what each covers. No
    /// certificate or digest is checked. At most [`MAX_SIGNATURES`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub signatures: Vec<PdfSignature>,
    /// True when listing stopped at the cap, so there may be more.
    #[serde(default)]
    pub signatures_capped: bool,
    /// Signature fields with no value: boxes waiting for a signer. These
    /// are not signatures.
    #[serde(default)]
    pub empty_signature_fields: u32,
}

/// What a PDF's XMP packet records. Every value is what the file states.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PdfXmp {
    /// `xmp:CreatorTool`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub creator_tool: Option<String>,
    /// `pdf:Producer`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub producer: Option<String>,
    /// `xmp:CreateDate` (ISO 8601 text, as written).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub create_date: Option<String>,
    /// `xmp:ModifyDate`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modify_date: Option<String>,
    /// `xmp:MetadataDate`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metadata_date: Option<String>,
    /// `xmpMM:DocumentID`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub document_id: Option<String>,
    /// `xmpMM:InstanceID`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance_id: Option<String>,
    /// `dc:title` (first entry).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// `dc:creator` (first entry). Personal data, as `author` above.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    /// `xmpMM:History` entries, at most [`MAX_XMP_HISTORY`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub history: Vec<crate::metadata::XmpHistoryEvent>,
    /// True when the history was longer than the cap.
    #[serde(default)]
    pub history_capped: bool,
}

/// One filled signature and the bytes it covers, read from `/ByteRange`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PdfSignature {
    /// True for a document time-stamp (`/Type /DocTimeStamp` or
    /// `/SubFilter /ETSI.RFC3161`), which names no signer.
    pub is_time_stamp: bool,
    /// `/Name` in the signature dictionary, as the file states. Not taken
    /// from a certificate, and not checked. A person's name: shown on the
    /// result screen only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signer_name: Option<String>,
    /// `/M`, the signing time the file states (raw PDF date).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signing_time: Option<String>,
    /// The byte the signed part ends at. `None` when `/ByteRange` could not
    /// be read as four whole numbers that fit the file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub covered_up_to: Option<u64>,
    /// The file's length in bytes.
    pub file_len: u64,
    /// True when the signed part reaches the end of the file.
    pub covers_whole_file: bool,
    /// Saved sections (`%%EOF` markers) after the signed part. A later
    /// signature or time-stamp is a common, ordinary reason for these.
    /// Counting stops at [`MAX_LATER_SAVES`].
    pub later_saves: u32,
    /// True when counting stopped at the cap.
    #[serde(default)]
    pub later_saves_capped: bool,
}

/// Caps that keep the work bounded on a large or hostile PDF.
pub const MAX_REDACTION_MARKS: u32 = 200;
pub const MAX_SIGNATURES: usize = 50;
pub const MAX_LATER_SAVES: u32 = 50;
pub const MAX_XMP_HISTORY: usize = 50;
/// The XMP packet is read up to this size (inflated). Real packets are a
/// few kilobytes; a larger one is left unread.
pub const MAX_XMP_BYTES: usize = 1 << 20;

/// The most one object or cross-reference stream in a PDF may inflate to
/// while it is loaded (v1.3.0 security review). Real object streams are far
/// smaller.
pub const MAX_PDF_STREAM_BYTES: usize = 16 << 20;

/// Analyse a PDF file and return its provenance signals.
///
/// Returns `None` only when the file cannot be opened or is not a valid PDF.
/// All individual fields degrade gracefully — a partially parseable PDF still
/// returns a `PdfProvenance` with whatever could be extracted.
pub fn analyse_pdf(path: &std::path::Path) -> Option<PdfProvenance> {
    // Document::load reads the whole file into memory. The pipeline refuses
    // larger PDFs before this runs; this keeps the cap for any other caller.
    let len = std::fs::metadata(path).ok()?.len();
    if len > crate::format_router::MAX_PDF_BYTES {
        log::warn!("PDF of {len} bytes is over the size cap; provenance not read");
        return None;
    }
    // lopdf::Document::load returns Err for non-PDF / corrupt files.
    // Object and cross-reference streams are inflated while loading, with no
    // limit by default: a 1 MB file took the app to 1.4 GB in testing
    // (9 Dec 2026). Cap each at MAX_PDF_STREAM_BYTES: lopdf stops inflating
    // a stream at the cap and leaves that stream's objects out.
    let doc = Document::load_with_options(
        path,
        lopdf::LoadOptions::with_max_decompressed_size(MAX_PDF_STREAM_BYTES),
    )
    .ok()?;

    let producer = extract_info_string(&doc, b"Producer");
    let creator = extract_info_string(&doc, b"Creator");
    let creation_date = extract_info_string(&doc, b"CreationDate");
    let mod_date = extract_info_string(&doc, b"ModDate");

    let page_count = count_pages(&doc);
    let has_digital_signature = detect_signatures(&doc);
    let has_incremental_saves = detect_incremental_saves(path);
    let has_redaction_annotations = detect_redactions(&doc);
    let pdf_version = extract_version(path);
    let is_pdf_a = detect_pdf_a(&doc);
    let embedded_font_count = count_embedded_fonts(&doc);
    let title = extract_info_string(&doc, b"Title").filter(|s| !s.is_empty());
    let author = extract_info_string(&doc, b"Author").filter(|s| !s.is_empty());
    let xmp = read_xmp(&doc);
    let (redaction_mark_count, redaction_marks_capped) = count_redaction_marks(&doc);
    let (signatures, signatures_capped, empty_signature_fields) = read_signatures(&doc, path, len);
    // A filled signature with no `/Type /Sig` is still a signature.
    let has_digital_signature = has_digital_signature || !signatures.is_empty();

    let summary = build_summary(
        producer.as_deref(),
        creator.as_deref(),
        page_count,
        has_digital_signature,
        has_incremental_saves,
        has_redaction_annotations,
        is_pdf_a,
        embedded_font_count,
    );

    Some(PdfProvenance {
        producer,
        creator,
        creation_date,
        mod_date,
        page_count,
        has_digital_signature,
        has_incremental_saves,
        has_redaction_annotations,
        pdf_version,
        is_pdf_a,
        embedded_font_count,
        summary,
        title,
        author,
        xmp,
        redaction_mark_count,
        redaction_marks_capped,
        signatures,
        signatures_capped,
        empty_signature_fields,
    })
}

// ── XMP, redaction marks and signatures (display only) ───────────────────────

/// Read the XMP packet from the catalog's `/Metadata` stream.
///
/// The stream is inflated with a size limit, so a crafted stream cannot
/// take memory. `None` when there is no packet, it is over the limit, or it
/// holds none of the fields read here.
fn read_xmp(doc: &Document) -> Option<PdfXmp> {
    let catalog = doc.catalog().ok()?;
    let stream = catalog.get_deref(b"Metadata", doc).ok()?.as_stream().ok()?;
    let bytes = stream.get_plain_content_with_limit(MAX_XMP_BYTES).ok()?;
    parse_pdf_xmp(&bytes)
}

/// Parse the fields shown for a PDF out of an XMP packet. The older `xap:`
/// and `xapMM:` prefixes are read when the current ones are absent.
fn parse_pdf_xmp(bytes: &[u8]) -> Option<PdfXmp> {
    use crate::metadata::{extract_dc_creator, extract_xmp_field, extract_xmp_history};
    let packet = String::from_utf8_lossy(bytes);
    let packet = packet.as_ref();
    let field = |names: &[&str]| names.iter().find_map(|n| extract_xmp_field(packet, n));
    let mut history = extract_xmp_history(packet);
    let history_capped = history.len() > MAX_XMP_HISTORY;
    history.truncate(MAX_XMP_HISTORY);
    let xmp = PdfXmp {
        creator_tool: field(&["xmp:CreatorTool", "xap:CreatorTool"]),
        producer: field(&["pdf:Producer"]),
        create_date: field(&["xmp:CreateDate", "xap:CreateDate"]),
        modify_date: field(&["xmp:ModifyDate", "xap:ModifyDate"]),
        metadata_date: field(&["xmp:MetadataDate", "xap:MetadataDate"]),
        document_id: field(&["xmpMM:DocumentID", "xapMM:DocumentID"]),
        instance_id: field(&["xmpMM:InstanceID", "xapMM:InstanceID"]),
        title: first_list_item(packet, "dc:title"),
        author: extract_dc_creator(packet),
        history,
        history_capped,
    };
    if xmp == PdfXmp::default() {
        None
    } else {
        Some(xmp)
    }
}

/// The first `rdf:li` inside `<name>...</name>`, with XML tags removed.
fn first_list_item(packet: &str, name: &str) -> Option<String> {
    let start = packet.find(&format!("<{name}"))?;
    let tail = &packet[start..];
    let end = tail.find(&format!("</{name}>"))?;
    let section = &tail[..end];
    let li = section.find("<rdf:li")?;
    let after = &section[li..];
    let value_start = after.find('>')? + 1;
    let close = after[value_start..].find("</rdf:li>")?;
    let value = after[value_start..value_start + close].trim();
    if value.is_empty() || value.contains('<') {
        return None;
    }
    Some(
        value
            .replace("&amp;", "&")
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&quot;", "\"")
            .replace("&apos;", "'"),
    )
}

/// Count redaction annotations, stopping at the cap.
fn count_redaction_marks(doc: &Document) -> (u32, bool) {
    let mut count = 0u32;
    for obj in doc.objects.values() {
        let Ok(dict) = obj.as_dict() else { continue };
        if matches!(dict.get(b"Subtype"), Ok(Object::Name(n)) if n == b"Redact") {
            if count == MAX_REDACTION_MARKS {
                return (count, true);
            }
            count += 1;
        }
    }
    (count, false)
}

/// List filled signatures and count empty signature fields.
///
/// A filled signature is a dictionary with `/ByteRange` and `/Contents`;
/// `/Type` is optional in the standard, so it is not required here. A field
/// with `/FT /Sig` and no `/V` is an empty box, not a signature.
fn read_signatures(
    doc: &Document,
    path: &std::path::Path,
    file_len: u64,
) -> (Vec<PdfSignature>, bool, u32) {
    let mut signatures = Vec::new();
    let mut capped = false;
    let mut empty_fields = 0u32;
    // The end of the file is scanned once, from the earliest signed end, and
    // shared by every signature. One scan per signature would let a crafted
    // file with many signatures make the engine read the file many times.
    let mut tail: Option<TailScan> = None;
    let mut ranges: Vec<Option<u64>> = Vec::new();
    for obj in doc.objects.values() {
        let Ok(dict) = obj.as_dict() else { continue };
        if matches!(dict.get(b"FT"), Ok(Object::Name(n)) if n == b"Sig") && dict.get(b"V").is_err()
        {
            empty_fields = empty_fields.saturating_add(1);
            continue;
        }
        let (Ok(range), Ok(Object::String(..))) = (dict.get(b"ByteRange"), dict.get(b"Contents"))
        else {
            continue;
        };
        if signatures.len() == MAX_SIGNATURES {
            capped = true;
            break;
        }
        let is_time_stamp = matches!(dict.get(b"Type"), Ok(Object::Name(n)) if n == b"DocTimeStamp")
            || matches!(dict.get(b"SubFilter"), Ok(Object::Name(n)) if n == b"ETSI.RFC3161");
        let text = |key: &[u8]| match dict.get(key) {
            Ok(v @ Object::String(bytes, _)) => {
                Some(decode_info_text(v, bytes)).filter(|s| !s.is_empty())
            }
            _ => None,
        };
        let covered_up_to = signed_end(range, file_len);
        ranges.push(covered_up_to);
        signatures.push(PdfSignature {
            is_time_stamp,
            signer_name: text(b"Name"),
            signing_time: text(b"M"),
            covered_up_to,
            file_len,
            covers_whole_file: false,
            later_saves: 0,
            later_saves_capped: false,
        });
    }
    if let Some(earliest) = ranges.iter().flatten().min().copied() {
        tail = Some(scan_tail(path, earliest, file_len));
    }
    if let Some(tail) = &tail {
        for s in &mut signatures {
            let Some(end) = s.covered_up_to else { continue };
            let (saves, saves_capped, rest_is_blank) = tail.after(end);
            s.covers_whole_file = end == file_len || rest_is_blank;
            s.later_saves = saves;
            s.later_saves_capped = saves_capped;
        }
    }
    // Earliest signed part first, so the list reads in signing order.
    signatures.sort_by_key(|s| s.covered_up_to.unwrap_or(u64::MAX));
    (signatures, capped, empty_fields)
}

/// The byte a `/ByteRange` of `[a b c d]` ends at (`c + d`), when the four
/// values are whole numbers, in order, and inside the file.
fn signed_end(range: &Object, file_len: u64) -> Option<u64> {
    let values = range.as_array().ok()?;
    if values.len() != 4 {
        return None;
    }
    let mut n = [0u64; 4];
    for (slot, value) in n.iter_mut().zip(values) {
        *slot = u64::try_from(value.as_i64().ok()?).ok()?;
    }
    let [a, b, c, d] = n;
    let first_end = a.checked_add(b)?;
    let end = c.checked_add(d)?;
    if first_end > c || end > file_len {
        return None;
    }
    Some(end)
}

/// What follows a point in the file: where the `%%EOF` markers are, and
/// where the last byte that is not white space is.
struct TailScan {
    /// Offsets of `%%EOF` markers, at most [`MAX_LATER_SAVES`] + 1.
    markers: Vec<u64>,
    /// The scan stopped at the marker cap, so the file was not read to its end.
    capped: bool,
    /// Offset of the last byte that is not white space, if the scan saw one.
    last_nonblank: Option<u64>,
}

impl TailScan {
    /// For a signed part that ends at `end`: the saved sections after it,
    /// whether that count stopped at the cap, and whether everything after
    /// `end` is white space.
    fn after(&self, end: u64) -> (u32, bool, bool) {
        let count = self.markers.iter().filter(|&&m| m >= end).count() as u32;
        let capped = self.capped || count > MAX_LATER_SAVES;
        let blank = !self.capped && self.last_nonblank.is_none_or(|at| at < end);
        (count.min(MAX_LATER_SAVES), capped, blank)
    }
}

/// Read the file once from `from` to its end, noting `%%EOF` markers. The
/// read stops after [`MAX_LATER_SAVES`] + 1 markers.
fn scan_tail(path: &std::path::Path, from: u64, file_len: u64) -> TailScan {
    use std::io::{Read, Seek, SeekFrom};
    const NEEDLE: &[u8] = b"%%EOF";
    let mut scan = TailScan {
        markers: Vec::new(),
        capped: false,
        last_nonblank: None,
    };
    if from >= file_len {
        return scan;
    }
    let Ok(mut file) = std::fs::File::open(path) else {
        // Unknown, so never "the whole file".
        scan.capped = true;
        return scan;
    };
    if file.seek(SeekFrom::Start(from)).is_err() {
        scan.capped = true;
        return scan;
    }
    let mut buf = vec![0u8; 256 * 1024];
    // Bytes carried over so a marker split across two reads is still found.
    let mut carry: Vec<u8> = Vec::new();
    // File offset of carry[0].
    let mut carry_at = from;
    let mut read_at = from;
    loop {
        let read = match file.read(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(n) => n,
        };
        if let Some(i) = buf[..read].iter().rposition(|b| !b.is_ascii_whitespace()) {
            scan.last_nonblank = Some(read_at + i as u64);
        }
        read_at += read as u64;
        carry.extend_from_slice(&buf[..read]);
        let mut pos = 0;
        while pos + NEEDLE.len() <= carry.len() {
            if &carry[pos..pos + NEEDLE.len()] == NEEDLE {
                if scan.markers.len() > MAX_LATER_SAVES as usize {
                    scan.capped = true;
                    return scan;
                }
                scan.markers.push(carry_at + pos as u64);
                pos += NEEDLE.len();
            } else {
                pos += 1;
            }
        }
        // A counted marker cannot be counted again from its last four bytes.
        let keep = carry.len().min(NEEDLE.len() - 1);
        let drop = carry.len() - keep;
        carry.drain(..drop);
        carry_at += drop as u64;
    }
    scan
}

/// Saved sections after `from`, whether the count stopped at the cap, and
/// whether everything after `from` is white space.
#[cfg(test)]
fn sections_after(path: &std::path::Path, from: u64, file_len: u64) -> (u32, bool, bool) {
    scan_tail(path, from, file_len).after(from)
}

// ── Helpers ───────────────────────────────────────────────────────────────────

/// Extract a string value from the document's Info dictionary.
///
/// PDF Info dictionary values are text strings: UTF-16BE with a byte order
/// mark (Word and other Office exports write these), UTF-8 with a byte order
/// mark, or PDFDocEncoding. `lopdf::decode_text_string` reads all three.
/// Reading them as UTF-8 garbled every UTF-16 name, and the AI tool check
/// in `ai_tool_named` then missed names written that way. Malformed text
/// falls back to lossy UTF-8.
fn extract_info_string(doc: &Document, key: &[u8]) -> Option<String> {
    let info_id = doc.trailer.get(b"Info").ok()?;
    let info_ref = match info_id {
        Object::Reference(r) => *r,
        _ => return None,
    };
    let info_dict = doc.get_object(info_ref).ok()?.as_dict().ok()?;
    let value = info_dict.get(key).ok()?;
    match value {
        Object::String(bytes, _) => Some(decode_info_text(value, bytes)),
        _ => None,
    }
}

/// Decode one Info text string, without NUL or surrounding white space.
fn decode_info_text(value: &Object, bytes: &[u8]) -> String {
    let text = lopdf::decode_text_string(value)
        .unwrap_or_else(|_| String::from_utf8_lossy(bytes).into_owned());
    text.trim_matches(|c: char| c == '\0' || c.is_whitespace())
        .to_string()
}

/// Count the total number of pages by walking the page tree.
fn count_pages(doc: &Document) -> u32 {
    doc.get_pages().len() as u32
}

/// Search for any signature dictionary in the document objects.
///
/// A digital signature is represented as a PDF object with `/Type /Sig`.
/// We walk the object map and look for dictionaries containing this key.
fn detect_signatures(doc: &Document) -> bool {
    for (_, obj) in doc.objects.iter() {
        if let Ok(dict) = obj.as_dict() {
            if let Ok(Object::Name(type_name)) = dict.get(b"Type") {
                if type_name == b"Sig" {
                    return true;
                }
            }
        }
    }
    false
}

/// True when the last 128 KB of the file holds more than one `startxref`
/// marker, so more than one cross-reference section. This is not evidence
/// of a later save: Office writes two sections in one save, and linearized
/// files have two by design. Telling a real later save apart is not
/// attempted here.
fn detect_incremental_saves(path: &std::path::Path) -> bool {
    use std::io::Read;
    let mut file = match std::fs::File::open(path) {
        Ok(f) => f,
        Err(_) => return false,
    };
    // Scan only the last 128 KB — `startxref` entries live near the EOF.
    let file_len = file.metadata().map(|m| m.len()).unwrap_or(0);
    let scan_len = file_len.min(128 * 1024) as usize;
    let seek_pos = file_len.saturating_sub(scan_len as u64);
    if std::io::Seek::seek(&mut file, std::io::SeekFrom::Start(seek_pos)).is_err() {
        return false;
    }
    let mut buf = Vec::with_capacity(scan_len);
    if file.take(scan_len as u64).read_to_end(&mut buf).is_err() {
        return false;
    }
    // Count occurrences of b"startxref" in the tail buffer.
    let mut count = 0usize;
    let needle = b"startxref";
    let mut pos = 0;
    while pos + needle.len() <= buf.len() {
        if buf[pos..pos + needle.len()] == *needle {
            count += 1;
            if count > 1 {
                return true;
            }
        }
        pos += 1;
    }
    false
}

/// Search for redaction annotations (`/Subtype /Redact`) in the document.
fn detect_redactions(doc: &Document) -> bool {
    for (_, obj) in doc.objects.iter() {
        if let Ok(dict) = obj.as_dict() {
            if let Ok(Object::Name(subtype)) = dict.get(b"Subtype") {
                if subtype == b"Redact" {
                    return true;
                }
            }
        }
    }
    false
}

/// Extract the PDF version from the file header (`%PDF-N.N`).
///
/// Reads only the first 16 bytes of the file. Returns "unknown" on failure.
fn extract_version(path: &std::path::Path) -> String {
    use std::io::Read;
    let mut file = match std::fs::File::open(path) {
        Ok(f) => f,
        Err(_) => return "unknown".to_string(),
    };
    let mut header = [0u8; 16];
    if file.read_exact(&mut header).is_err() {
        return "unknown".to_string();
    }
    // Expected: b"%PDF-1.4\n" or b"%PDF-2.0\r"
    let header_str = String::from_utf8_lossy(&header);
    if let Some(rest) = header_str.strip_prefix("%PDF-") {
        let version = rest
            .chars()
            .take_while(|c| c.is_ascii_digit() || *c == '.')
            .collect::<String>();
        if !version.is_empty() {
            return version;
        }
    }
    "unknown".to_string()
}

/// Check whether the document declares PDF/A conformance.
///
/// PDF/A conformance is declared via an `OutputIntents` array in the
/// Document Catalog. Each entry is a dictionary with an `S` key whose
/// value is one of `/GTS_PDFA1`, `/GTS_PDFA2`, `/GTS_PDFA3`, etc.
fn detect_pdf_a(doc: &Document) -> bool {
    let catalog = match doc.catalog() {
        Ok(c) => c,
        Err(_) => return false,
    };
    let output_intents = match catalog.get(b"OutputIntents") {
        Ok(o) => o,
        Err(_) => return false,
    };
    let array = match output_intents {
        Object::Array(arr) => arr,
        _ => return false,
    };
    for item in array {
        let dict = match item {
            Object::Dictionary(d) => d,
            Object::Reference(r) => {
                if let Ok(obj) = doc.get_object(*r) {
                    if let Ok(d) = obj.as_dict() {
                        // Borrow issue: fall through to name check inline
                        if let Ok(Object::Name(s)) = d.get(b"S") {
                            if s.starts_with(b"GTS_PDFA") {
                                return true;
                            }
                        }
                    }
                }
                continue;
            }
            _ => continue,
        };
        if let Ok(Object::Name(s)) = dict.get(b"S") {
            if s.starts_with(b"GTS_PDFA") {
                return true;
            }
        }
    }
    false
}

/// Count distinct embedded font names across the document.
///
/// Walks every object looking for `/Type /Font` dictionaries and collects
/// unique `/BaseFont` names. Returns the count of distinct names found.
fn count_embedded_fonts(doc: &Document) -> u32 {
    let mut font_names = std::collections::HashSet::new();
    for (_, obj) in doc.objects.iter() {
        if let Ok(dict) = obj.as_dict() {
            if let Ok(Object::Name(type_name)) = dict.get(b"Type") {
                if type_name == b"Font" {
                    if let Ok(Object::Name(base_font)) = dict.get(b"BaseFont") {
                        font_names.insert(base_font.clone());
                    }
                }
            }
        }
    }
    font_names.len() as u32
}

/// Build a concise human-readable summary of the PDF provenance signals.
#[allow(clippy::too_many_arguments)]
fn build_summary(
    producer: Option<&str>,
    creator: Option<&str>,
    page_count: u32,
    has_digital_signature: bool,
    has_incremental_saves: bool,
    has_redaction_annotations: bool,
    is_pdf_a: bool,
    embedded_font_count: u32,
) -> String {
    let mut parts: Vec<String> = Vec::new();

    if let Some(p) = producer {
        parts.push(format!("Produced by: {p}"));
    }
    if let Some(c) = creator {
        parts.push(format!("Created with: {c}"));
    }

    if page_count > 0 {
        parts.push(format!(
            "{page_count} page{}",
            if page_count == 1 { "" } else { "s" }
        ));
    }

    if has_digital_signature {
        parts.push("Contains a digital signature.".to_string());
    }
    if has_incremental_saves {
        // Not "saved incrementally": Office and linearized files have more
        // than one section after a single save.
        parts.push("More than one saved section.".to_string());
    }
    if has_redaction_annotations {
        parts.push("Contains redaction annotations.".to_string());
    }
    if is_pdf_a {
        parts.push("PDF/A archival compliance declared.".to_string());
    }
    if embedded_font_count > 0 {
        parts.push(format!("{embedded_font_count} embedded font(s)."));
    }

    if parts.is_empty() {
        "No provenance metadata available.".to_string()
    } else {
        parts.join(" ")
    }
}

/// AI tool names looked for in a PDF's Producer and Creator fields.
///
/// Narrower than the Content Credentials list in `c2pa.rs`: names such as
/// "Canva" or "Copilot" also appear on PDFs made without any AI image tool,
/// so they are left out here. A match is what the file states about itself,
/// like the XMP CreatorTool check for images, and can be forged either way.
const PDF_AI_TOOLS: &[(&str, &str)] = &[
    ("openai", "OpenAI"),
    ("chatgpt", "ChatGPT (OpenAI)"),
    ("gpt-image", "GPT Image (OpenAI)"),
    ("dall-e", "DALL-E (OpenAI)"),
    ("dall·e", "DALL-E (OpenAI)"),
    ("midjourney", "Midjourney"),
    ("stable diffusion", "Stable Diffusion"),
    ("ideogram", "Ideogram"),
    ("nano banana", "Nano Banana (Google)"),
];

/// The AI tool named in the PDF's Producer or Creator field, if any, with
/// the field it was found in.
pub fn ai_tool_named(p: &PdfProvenance) -> Option<(&'static str, String)> {
    for (field, value) in [("Producer", &p.producer), ("Creator", &p.creator)] {
        let Some(v) = value else { continue };
        let lower = v.to_lowercase();
        if let Some((_, name)) = PDF_AI_TOOLS.iter().find(|(pat, _)| lower.contains(pat)) {
            return Some((field, (*name).to_string()));
        }
    }
    None
}

// ── Tests ─────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    /// A small PDF whose one object stream inflates to `inflated` bytes.
    fn object_stream_bomb(inflated: usize) -> Vec<u8> {
        let mut st = lopdf::Stream::new(lopdf::Dictionary::new(), vec![b'0'; inflated]);
        st.compress().expect("compress");
        let data = st.content;
        let mut out = b"%PDF-1.7\n".to_vec();
        let mut offs = Vec::new();
        let objs: Vec<Vec<u8>> = vec![
            b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n".to_vec(),
            b"2 0 obj\n<< /Type /Pages /Kids [] /Count 0 >>\nendobj\n".to_vec(),
            [
                format!(
                    "3 0 obj\n<< /Type /ObjStm /N 1 /First 4 /Filter /FlateDecode /Length {} >>\nstream\n",
                    data.len()
                )
                .into_bytes(),
                data,
                b"\nendstream\nendobj\n".to_vec(),
            ]
            .concat(),
        ];
        for o in objs {
            offs.push(out.len());
            out.extend(o);
        }
        let xref = out.len();
        out.extend(b"xref\n0 4\n0000000000 65535 f \n");
        for o in offs {
            out.extend(format!("{o:010} 00000 n \n").into_bytes());
        }
        out.extend(
            format!("trailer\n<< /Size 4 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").into_bytes(),
        );
        out
    }

    #[test]
    fn object_stream_over_the_cap_is_skipped_not_inflated() {
        let dir = tempfile::tempdir().unwrap();
        let big = dir.path().join("bomb.pdf");
        std::fs::write(&big, object_stream_bomb(MAX_PDF_STREAM_BYTES + (1 << 20))).unwrap();
        assert!(
            std::fs::metadata(&big).unwrap().len() < 200_000,
            "the bomb is small on disk"
        );
        // Loads (the oversized stream is skipped); memory was measured end
        // to end: 1.4 GB before the cap on a 1 GB stream.
        assert!(analyse_pdf(&big).is_some());
        // The same shape under the cap still loads.
        let small = dir.path().join("ok.pdf");
        std::fs::write(&small, object_stream_bomb(1 << 20)).unwrap();
        assert!(analyse_pdf(&small).is_some());
    }

    /// A one-page PDF whose Info dictionary holds these entries.
    fn pdf_with_info(entries: Vec<(&str, Object)>) -> Vec<u8> {
        use lopdf::{dictionary, Dictionary};
        let mut doc = Document::with_version("1.7");
        let pages_id = doc.new_object_id();
        let page_id = doc.add_object(dictionary! { "Type" => "Page", "Parent" => pages_id });
        doc.objects.insert(
            pages_id,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Kids" => vec![page_id.into()],
                "Count" => 1,
            }),
        );
        let catalog_id = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
        let mut info = Dictionary::new();
        for (key, value) in entries {
            info.set(key, value);
        }
        let info_id = doc.add_object(info);
        doc.trailer.set("Root", catalog_id);
        doc.trailer.set("Info", info_id);
        let mut out = Vec::new();
        doc.save_to(&mut out).expect("save PDF");
        out
    }

    /// Text as UTF-16BE with a byte order mark, as Word writes Info strings.
    fn utf16be(text: &str) -> Object {
        let mut bytes = vec![0xFE, 0xFF];
        for unit in text.encode_utf16() {
            bytes.extend_from_slice(&unit.to_be_bytes());
        }
        Object::String(bytes, lopdf::StringFormat::Hexadecimal)
    }

    fn analyse_bytes(bytes: &[u8]) -> PdfProvenance {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("info.pdf");
        std::fs::write(&path, bytes).unwrap();
        analyse_pdf(&path).expect("the PDF loads")
    }

    #[test]
    fn utf16_producer_is_decoded_and_its_ai_tool_is_found() {
        // Before the repair this read as two replacement characters and
        // letters separated by NUL, and the AI tool check missed it.
        let p = analyse_bytes(&pdf_with_info(vec![
            ("Producer", utf16be("OpenAI ChatGPT export \u{2713}")),
            ("Creator", utf16be("Microsoft\u{ae} Word for Microsoft 365")),
        ]));
        assert_eq!(
            p.producer.as_deref(),
            Some("OpenAI ChatGPT export \u{2713}")
        );
        assert_eq!(
            p.creator.as_deref(),
            Some("Microsoft\u{ae} Word for Microsoft 365")
        );
        assert_eq!(
            ai_tool_named(&p),
            Some(("Producer", "OpenAI".to_string())),
            "an AI tool named in a UTF-16 Producer is found"
        );
        assert!(!p.summary.contains('\0') && !p.summary.contains('\u{fffd}'));
    }

    #[test]
    fn utf16_word_producer_names_no_ai_tool() {
        let p = analyse_bytes(&pdf_with_info(vec![(
            "Producer",
            utf16be("Microsoft\u{ae} Word for Microsoft 365"),
        )]));
        assert_eq!(
            p.producer.as_deref(),
            Some("Microsoft\u{ae} Word for Microsoft 365")
        );
        assert_eq!(ai_tool_named(&p), None);
    }

    #[test]
    fn pdfdoc_and_plain_info_strings_are_decoded() {
        // Byte AE is the registered sign in PDFDocEncoding; it is not UTF-8.
        let p = analyse_bytes(&pdf_with_info(vec![
            (
                "Producer",
                Object::String(b"Microsoft\xae Word".to_vec(), lopdf::StringFormat::Literal),
            ),
            ("Creator", Object::string_literal("Example Writer 2.0")),
            (
                "CreationDate",
                Object::string_literal("D:20250303091500+01'00'"),
            ),
        ]));
        assert_eq!(p.producer.as_deref(), Some("Microsoft\u{ae} Word"));
        assert_eq!(p.creator.as_deref(), Some("Example Writer 2.0"));
        assert_eq!(p.creation_date.as_deref(), Some("D:20250303091500+01'00'"));
    }

    #[test]
    fn malformed_utf16_falls_back_and_does_not_fail() {
        // A lone high surrogate: not valid UTF-16.
        let bad = Object::String(
            vec![0xFE, 0xFF, 0xD8, 0x00, 0x00, 0x41],
            lopdf::StringFormat::Hexadecimal,
        );
        let p = analyse_bytes(&pdf_with_info(vec![("Producer", bad)]));
        assert!(p.producer.is_some());
    }

    // ── XMP, redaction marks and signatures ──────────────────────────────

    /// A one-page PDF. `extra` adds objects and may change the catalog.
    fn pdf_with(extra: impl FnOnce(&mut Document, &mut lopdf::Dictionary)) -> Vec<u8> {
        use lopdf::dictionary;
        let mut doc = Document::with_version("1.7");
        let pages_id = doc.new_object_id();
        let page_id = doc.add_object(dictionary! { "Type" => "Page", "Parent" => pages_id });
        doc.objects.insert(
            pages_id,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Kids" => vec![page_id.into()],
                "Count" => 1,
            }),
        );
        let mut catalog = dictionary! { "Type" => "Catalog", "Pages" => pages_id };
        extra(&mut doc, &mut catalog);
        let catalog_id = doc.add_object(catalog);
        doc.trailer.set("Root", catalog_id);
        let mut out = Vec::new();
        doc.save_to(&mut out).expect("save PDF");
        out
    }

    const XMP: &str = r#"<?xpacket begin="" id="W5M0MpCehiHzreSzNTczkc9d"?>
<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
<rdf:Description rdf:about="" xmlns:xmp="http://ns.adobe.com/xap/1.0/" xmlns:pdf="http://ns.adobe.com/pdf/1.3/"
 xmlns:xmpMM="http://ns.adobe.com/xap/1.0/mm/" xmlns:dc="http://purl.org/dc/elements/1.1/"
 xmlns:stEvt="http://ns.adobe.com/xap/1.0/sType/ResourceEvent#">
<xmp:CreatorTool>Example Layout 20.0</xmp:CreatorTool>
<pdf:Producer>Example PDF Library 17.0</pdf:Producer>
<xmp:CreateDate>2025-03-03T09:15:00+01:00</xmp:CreateDate>
<xmp:ModifyDate>2025-06-10T10:10:10Z</xmp:ModifyDate>
<xmp:MetadataDate>2025-06-10T10:10:10Z</xmp:MetadataDate>
<xmpMM:DocumentID>uuid:11111111-2222-3333-4444-555555555555</xmpMM:DocumentID>
<xmpMM:InstanceID>uuid:66666666-7777-8888-9999-000000000000</xmpMM:InstanceID>
<dc:title><rdf:Alt><rdf:li xml:lang="x-default">Quarterly report &amp; notes</rdf:li></rdf:Alt></dc:title>
<dc:creator><rdf:Seq><rdf:li>Test Author</rdf:li></rdf:Seq></dc:creator>
<xmpMM:History><rdf:Seq>
<rdf:li stEvt:action="created" stEvt:softwareAgent="Example Layout 20.0" stEvt:when="2025-03-03T09:15:00+01:00"/>
<rdf:li stEvt:action="saved" stEvt:softwareAgent="Example Editor 3" stEvt:when="2025-06-10T10:10:10Z"/>
</rdf:Seq></xmpMM:History>
</rdf:Description></rdf:RDF></x:xmpmeta><?xpacket end="w"?>"#;

    fn pdf_with_xmp(xmp: &[u8], compress: bool) -> Vec<u8> {
        use lopdf::{dictionary, Stream};
        pdf_with(|doc, catalog| {
            let mut stream = Stream::new(
                dictionary! { "Type" => "Metadata", "Subtype" => "XML" },
                xmp.to_vec(),
            );
            if compress {
                stream.compress().unwrap();
            }
            let id = doc.add_object(stream);
            catalog.set("Metadata", id);
            let info = doc.add_object(dictionary! {
                "Producer" => Object::string_literal("Other PDF Writer 2.1"),
                "Creator" => Object::string_literal("Example Layout 20.0"),
                "Title" => Object::string_literal("Quarterly report & notes"),
                "Author" => Object::string_literal("Test Author"),
                "CreationDate" => Object::string_literal("D:20250303091500+01'00'"),
                "ModDate" => Object::string_literal("D:20250304164210+01'00'"),
            });
            doc.trailer.set("Info", info);
        })
    }

    #[test]
    fn xmp_fields_are_read_beside_the_info_dictionary() {
        for compress in [false, true] {
            let p = analyse_bytes(&pdf_with_xmp(XMP.as_bytes(), compress));
            assert_eq!(p.title.as_deref(), Some("Quarterly report & notes"));
            assert_eq!(p.author.as_deref(), Some("Test Author"));
            let x = p.xmp.expect("the XMP packet is read");
            assert_eq!(x.creator_tool.as_deref(), Some("Example Layout 20.0"));
            // Differs from the Info Producer ("Other PDF Writer 2.1"): both are kept.
            assert_eq!(x.producer.as_deref(), Some("Example PDF Library 17.0"));
            assert_eq!(p.producer.as_deref(), Some("Other PDF Writer 2.1"));
            assert_eq!(x.create_date.as_deref(), Some("2025-03-03T09:15:00+01:00"));
            assert_eq!(x.modify_date.as_deref(), Some("2025-06-10T10:10:10Z"));
            assert_eq!(x.metadata_date.as_deref(), Some("2025-06-10T10:10:10Z"));
            assert_eq!(
                x.document_id.as_deref(),
                Some("uuid:11111111-2222-3333-4444-555555555555")
            );
            assert_eq!(
                x.instance_id.as_deref(),
                Some("uuid:66666666-7777-8888-9999-000000000000")
            );
            assert_eq!(x.title.as_deref(), Some("Quarterly report & notes"));
            assert_eq!(x.author.as_deref(), Some("Test Author"));
            assert_eq!(x.history.len(), 2);
            assert_eq!(x.history[1].action, "saved");
            assert_eq!(x.history[1].software_agent, "Example Editor 3");
            assert!(!x.history_capped);
        }
    }

    #[test]
    fn a_pdf_with_no_xmp_has_none_and_old_prefixes_are_read() {
        let p = analyse_bytes(&pdf_with_info(vec![(
            "Producer",
            Object::string_literal("Example"),
        )]));
        assert!(p.xmp.is_none());
        assert!(p.title.is_none() && p.author.is_none());
        let old = br#"<x:xmpmeta><rdf:Description xap:CreatorTool="Old Tool 5" xapMM:DocumentID="uuid:abc"/></x:xmpmeta>"#;
        let x = parse_pdf_xmp(old).unwrap();
        assert_eq!(x.creator_tool.as_deref(), Some("Old Tool 5"));
        assert_eq!(x.document_id.as_deref(), Some("uuid:abc"));
        assert!(parse_pdf_xmp(b"<x:xmpmeta></x:xmpmeta>").is_none());
    }

    #[test]
    fn an_oversized_xmp_stream_is_left_unread() {
        // Inflates to more than the cap; small on disk.
        let big = vec![b' '; MAX_XMP_BYTES + 1024];
        let p = analyse_bytes(&pdf_with_xmp(&big, true));
        assert!(p.xmp.is_none());
    }

    #[test]
    fn xmp_history_is_capped() {
        let mut xmp = String::from("<x:xmpmeta><xmpMM:History><rdf:Seq>");
        for i in 0..(MAX_XMP_HISTORY + 5) {
            xmp.push_str(&format!(
                r#"<rdf:li stEvt:action="saved" stEvt:softwareAgent="Tool {i}"/>"#
            ));
        }
        xmp.push_str("</rdf:Seq></xmpMM:History></x:xmpmeta>");
        let x = parse_pdf_xmp(xmp.as_bytes()).unwrap();
        assert_eq!(x.history.len(), MAX_XMP_HISTORY);
        assert!(x.history_capped);
    }

    #[test]
    fn redaction_marks_are_counted_up_to_the_cap() {
        use lopdf::dictionary;
        let with_marks = |n: u32| {
            pdf_with(|doc, _| {
                for _ in 0..n {
                    doc.add_object(dictionary! { "Type" => "Annot", "Subtype" => "Redact" });
                }
                doc.add_object(dictionary! { "Type" => "Annot", "Subtype" => "Link" });
            })
        };
        let p = analyse_bytes(&with_marks(3));
        assert_eq!(
            (p.redaction_mark_count, p.redaction_marks_capped),
            (3, false)
        );
        assert!(p.has_redaction_annotations);
        let p = analyse_bytes(&with_marks(0));
        assert_eq!(
            (p.redaction_mark_count, p.redaction_marks_capped),
            (0, false)
        );
        assert!(!p.has_redaction_annotations);
        let p = analyse_bytes(&with_marks(MAX_REDACTION_MARKS + 7));
        assert_eq!(
            (p.redaction_mark_count, p.redaction_marks_capped),
            (MAX_REDACTION_MARKS, true)
        );
    }

    /// A PDF with one filled signature whose `/ByteRange` covers the whole
    /// file, as a signer writes it. `typed` adds `/Type /Sig`.
    fn signed_pdf(typed: bool) -> Vec<u8> {
        use lopdf::dictionary;
        // Ten-digit placeholders, replaced below without changing the length.
        let bytes = pdf_with(|doc, _| {
            let mut sig = dictionary! {
                "Filter" => "Adobe.PPKLite",
                "SubFilter" => "adbe.pkcs7.detached",
                "ByteRange" => vec![0.into(), 1111111111i64.into(), 2222222222i64.into(), 3333333333i64.into()],
                "Contents" => Object::String(vec![0u8; 64], lopdf::StringFormat::Hexadecimal),
                "Name" => Object::string_literal("Test Signer"),
                "M" => Object::string_literal("D:20250305101500+01'00'"),
            };
            if typed {
                sig.set("Type", "Sig");
            }
            let sig_id = doc.add_object(sig);
            doc.add_object(dictionary! { "FT" => "Sig", "T" => Object::string_literal("Signature1"), "V" => sig_id });
        });
        // Bytes map one to one to chars in Latin-1, so offsets stay true.
        let text: String = bytes.iter().map(|&b| b as char).collect();
        // The signed part leaves out the /Contents value, as a real one does.
        let gap_start = text.find("/Contents").expect("contents") + "/Contents".len();
        let gap_end = gap_start + text[gap_start..].find('>').expect("hex end") + 1;
        let len = bytes.len();
        let fixed = text
            .replace("1111111111", &format!("{gap_start:010}"))
            .replace("2222222222", &format!("{gap_end:010}"))
            .replace("3333333333", &format!("{:010}", len - gap_end));
        let fixed: Vec<u8> = fixed.chars().map(|c| c as u8).collect();
        assert_eq!(fixed.len(), len);
        fixed
    }

    /// Append one saved section (an incremental update) to a PDF.
    fn with_later_save(mut bytes: Vec<u8>) -> Vec<u8> {
        let text: String = bytes.iter().map(|&b| b as char).collect();
        let prev: usize = text[text.rfind("startxref").unwrap() + 9..]
            .split_whitespace()
            .next()
            .unwrap()
            .parse()
            .unwrap();
        let root = {
            let at = text.rfind("/Root").unwrap() + 5;
            text[at..].split_whitespace().next().unwrap().to_string()
        };
        let obj_at = bytes.len() + 1;
        let body = "\n900 0 obj\n<< /Note (added later) >>\nendobj\n";
        let xref_at = bytes.len() + body.len();
        let update = format!(
            "{body}xref\n900 1\n{obj_at:010} 00000 n \ntrailer\n<< /Size 901 /Root {root} 0 R /Prev {prev} >>\nstartxref\n{xref_at}\n%%EOF\n"
        );
        bytes.extend_from_slice(update.as_bytes());
        bytes
    }

    #[test]
    fn a_signature_that_covers_the_whole_file_says_so() {
        for typed in [true, false] {
            let bytes = signed_pdf(typed);
            let p = analyse_bytes(&bytes);
            assert_eq!(
                p.signatures.len(),
                1,
                "a signature with no /Type is still read"
            );
            let s = &p.signatures[0];
            assert!(s.covers_whole_file);
            assert_eq!(s.covered_up_to, Some(bytes.len() as u64));
            assert_eq!(s.file_len, bytes.len() as u64);
            assert_eq!(s.later_saves, 0);
            assert_eq!(s.signer_name.as_deref(), Some("Test Signer"));
            assert_eq!(s.signing_time.as_deref(), Some("D:20250305101500+01'00'"));
            assert!(!s.is_time_stamp);
            assert!(p.has_digital_signature);
            assert_eq!(p.empty_signature_fields, 0);
        }
    }

    #[test]
    fn saves_after_signing_are_counted() {
        let signed = signed_pdf(true);
        let signed_len = signed.len() as u64;
        let once = with_later_save(signed);
        let twice = with_later_save(once.clone());
        let p = analyse_bytes(&once);
        let s = &p.signatures[0];
        assert!(!s.covers_whole_file);
        assert_eq!(s.covered_up_to, Some(signed_len));
        assert_eq!(s.file_len, once.len() as u64);
        assert_eq!((s.later_saves, s.later_saves_capped), (1, false));
        let p = analyse_bytes(&twice);
        assert_eq!(p.signatures[0].later_saves, 2);
    }

    #[test]
    fn an_empty_signature_box_is_not_a_signature() {
        use lopdf::dictionary;
        let p = analyse_bytes(&pdf_with(|doc, _| {
            doc.add_object(
                dictionary! { "FT" => "Sig", "T" => Object::string_literal("Sign here") },
            );
        }));
        assert!(p.signatures.is_empty());
        assert_eq!(p.empty_signature_fields, 1);
        assert!(
            !p.has_digital_signature,
            "an empty box does not read as signed"
        );
    }

    #[test]
    fn a_byte_range_that_does_not_fit_the_file_is_not_trusted() {
        use lopdf::dictionary;
        let range = |v: Vec<Object>| {
            analyse_bytes(&pdf_with(|doc, _| {
                doc.add_object(dictionary! {
                    "ByteRange" => v,
                    "Contents" => Object::String(vec![0u8; 8], lopdf::StringFormat::Hexadecimal),
                    "SubFilter" => "ETSI.RFC3161",
                });
            }))
        };
        // Past the end of the file, negative, out of order, too few, too large to add.
        for bad in [
            vec![0.into(), 10.into(), 20.into(), 99_999_999.into()],
            vec![0.into(), 10.into(), (-5).into(), 10.into()],
            vec![0.into(), 50.into(), 20.into(), 10.into()],
            vec![0.into(), 10.into()],
            vec![0.into(), 10.into(), i64::MAX.into(), i64::MAX.into()],
        ] {
            let p = range(bad);
            let s = &p.signatures[0];
            assert_eq!(s.covered_up_to, None);
            assert!(!s.covers_whole_file);
            assert_eq!(s.later_saves, 0);
            assert!(s.is_time_stamp);
            assert!(s.signer_name.is_none());
        }
    }

    #[test]
    fn many_signatures_share_one_scan_of_the_file() {
        use lopdf::dictionary;
        // Fifty signatures with a byte range of nothing. Each would have had
        // its own read of the whole file; they now share one.
        let bytes = pdf_with(|doc, _| {
            for _ in 0..(MAX_SIGNATURES + 5) {
                doc.add_object(dictionary! {
                    "ByteRange" => vec![0.into(), 0.into(), 0.into(), 0.into()],
                    "Contents" => Object::String(vec![0u8; 8], lopdf::StringFormat::Hexadecimal),
                });
            }
        });
        let p = analyse_bytes(&bytes);
        assert_eq!(p.signatures.len(), MAX_SIGNATURES);
        assert!(p.signatures_capped);
        for s in &p.signatures {
            assert_eq!(s.covered_up_to, Some(0));
            assert!(!s.covers_whole_file);
            assert_eq!((s.later_saves, s.later_saves_capped), (1, false));
        }
        // One scan answers for every signed end.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t.bin");
        std::fs::write(&path, b"aaaa%%EOF\nbbbb%%EOF\n  \n").unwrap();
        let tail = scan_tail(&path, 0, 22);
        assert_eq!(tail.after(0), (2, false, false));
        assert_eq!(tail.after(10), (1, false, false));
        assert_eq!(tail.after(19), (0, false, true));
    }

    #[test]
    fn section_markers_split_across_reads_are_counted_once() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tail.bin");
        // Markers placed so one straddles the 256 KB read boundary.
        let mut bytes = vec![b'x'; 256 * 1024 - 2];
        bytes.extend_from_slice(b"%%EOF");
        bytes.extend_from_slice(&vec![b'y'; 1000]);
        bytes.extend_from_slice(b"%%EOF\n");
        std::fs::write(&path, &bytes).unwrap();
        assert_eq!(
            sections_after(&path, 0, bytes.len() as u64),
            (2, false, false)
        );
        // Only white space after the signed part counts as the end of the file.
        std::fs::write(&path, b"abc\r\n \n").unwrap();
        assert_eq!(sections_after(&path, 3, 7), (0, false, true));
        // The cap stops the count.
        let many = b"%%EOF\n".repeat(MAX_LATER_SAVES as usize + 3);
        std::fs::write(&path, &many).unwrap();
        assert_eq!(
            sections_after(&path, 0, many.len() as u64),
            (MAX_LATER_SAVES, true, false)
        );
    }

    fn prov(producer: Option<&str>, creator: Option<&str>) -> PdfProvenance {
        PdfProvenance {
            producer: producer.map(str::to_string),
            creator: creator.map(str::to_string),
            creation_date: None,
            mod_date: None,
            page_count: 1,
            has_digital_signature: false,
            has_incremental_saves: false,
            has_redaction_annotations: false,
            pdf_version: "1.7".into(),
            is_pdf_a: false,
            embedded_font_count: 0,
            summary: String::new(),
            title: None,
            author: None,
            xmp: None,
            redaction_mark_count: 0,
            redaction_marks_capped: false,
            signatures: Vec::new(),
            signatures_capped: false,
            empty_signature_fields: 0,
        }
    }

    #[test]
    fn ai_tool_named_in_producer_or_creator() {
        let p = prov(Some("OpenAI ChatGPT PDF export"), None);
        assert_eq!(ai_tool_named(&p), Some(("Producer", "OpenAI".to_string())));
        let p = prov(Some("Skia/PDF m120"), Some("GPT-Image-2"));
        assert_eq!(
            ai_tool_named(&p),
            Some(("Creator", "GPT Image (OpenAI)".to_string()))
        );
    }

    #[test]
    fn ordinary_and_canva_pdfs_name_no_ai_tool() {
        for (producer, creator) in [
            (
                Some("Microsoft® Word for Microsoft 365"),
                Some("Microsoft® Word"),
            ),
            (Some("Canva"), Some("Canva")),
            (Some("Skia/PDF m120 Google Docs Renderer"), None),
            (None, None),
        ] {
            assert_eq!(
                ai_tool_named(&prov(producer, creator)),
                None,
                "{producer:?}"
            );
        }
    }

    #[test]
    fn build_summary_full() {
        let s = build_summary(
            Some("Adobe PDF Library"),
            Some("Microsoft Word"),
            5,
            true,
            true,
            false,
            true,
            3,
        );
        assert!(s.contains("Adobe PDF Library"), "producer in summary");
        assert!(s.contains("Microsoft Word"), "creator in summary");
        assert!(s.contains("5 pages"), "page count in summary");
        assert!(s.contains("digital signature"), "signature in summary");
        assert!(
            s.contains("More than one saved section."),
            "saved sections in summary"
        );
        assert!(
            !s.contains("edit rounds") && !s.contains("Incrementally"),
            "the summary does not say the file was edited"
        );
        assert!(s.contains("PDF/A"), "pdfa in summary");
        assert!(s.contains("3 embedded font"), "fonts in summary");
    }

    #[test]
    fn build_summary_zero_pages_no_metadata() {
        // page_count=0 is skipped; with no other signals the fallback message fires.
        let s = build_summary(None, None, 0, false, false, false, false, 0);
        assert!(
            s.contains("No provenance"),
            "fallback message when all signals absent"
        );
    }

    #[test]
    fn build_summary_single_page() {
        let s = build_summary(None, None, 1, false, false, false, false, 0);
        assert!(s.contains("1 page"), "singular page");
        assert!(!s.contains("1 pages"), "should not pluralise");
    }
}
