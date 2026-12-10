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
}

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
    })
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
