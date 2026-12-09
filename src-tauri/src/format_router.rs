// SPDX-License-Identifier: AGPL-3.0-or-later

//! Content-type detection and pipeline routing.
//!
//! Classifies incoming files into a [`ContentType`] plus a MIME string via
//! [`detect`], using magic-byte detection (the `infer` crate) first and an
//! extension lookup as a fallback for formats without magic bytes. Also
//! hosts the per-detector MIME gates [`should_run_ela`] and
//! [`should_run_jpeg_ghost`], which stop JPEG-specific forensics from
//! emitting uncalibrated scores on other codecs.

use std::path::Path;

/// High-level content type classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContentType {
    Image,
    Document,
    Video,
    Audio,
    Unknown,
}

impl ContentType {
    /// String label used in the database and frontend.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Image => "image",
            Self::Document => "document",
            Self::Video => "video",
            Self::Audio => "audio",
            Self::Unknown => "unknown",
        }
    }
}

/// Result of format detection for a single file.
#[derive(Debug)]
pub struct FormatInfo {
    pub content_type: ContentType,
    pub mime_type: String,
}

/// Detect the MIME type and content category of a file.
///
/// Uses the `infer` crate (magic-byte detection) first, then falls back to
/// extension-based lookup so that formats without magic bytes (SVG, Markdown,
/// 3-D meshes, etc.) are still recognised.
pub fn detect(path: &Path) -> FormatInfo {
    // Try magic-byte detection first
    if let Some(kind) = infer::get_from_path(path).ok().flatten() {
        let mut mime = kind.mime_type().to_string();
        // A DNG is a TIFF inside, so content sniffing says `image/tiff`.
        // The extension tells them apart (v1.3.x: camera raw gets a Content
        // Credentials and camera details read only).
        if mime == "image/tiff" && has_extension(path, "dng") {
            mime = DNG_MIME.to_string();
        }
        let content_type = classify_mime(&mime);
        return FormatInfo {
            content_type,
            mime_type: mime,
        };
    }

    // Fall back to extension
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        let ext_lower = ext.to_ascii_lowercase();
        let (content_type, mime) = classify_extension(&ext_lower);
        return FormatInfo {
            content_type,
            mime_type: mime.to_string(),
        };
    }

    FormatInfo {
        content_type: ContentType::Unknown,
        mime_type: "application/octet-stream".to_string(),
    }
}

/// The largest PDF Jura Trace opens (B5). The PDF provenance check and the
/// Content Credentials reader both load the whole document into memory, so
/// a larger file is refused before either runs.
pub const MAX_PDF_BYTES: u64 = 200 * 1024 * 1024;

/// Why a file is refused before analysis, in plain English, or `None` when
/// the pipeline accepts it (B5, decided 2 December 2026).
///
/// Among documents only PDF is analysed. DOCX, ODT, EPUB, plain text, CSV,
/// spreadsheets and the rest are refused in every entry point: single and
/// bulk verify in the app, the REST API and the CLI.
pub fn document_refusal(info: &FormatInfo) -> Option<String> {
    if info.content_type == ContentType::Document && !is_pdf(info) {
        Some(format!(
            "{} is not supported. Among documents, Jura Trace reads PDF files only.",
            info.mime_type
        ))
    } else {
        None
    }
}

/// True for a PDF.
/// The MIME type Trace gives a DNG camera raw file.
pub const DNG_MIME: &str = "image/x-adobe-dng";

fn has_extension(path: &Path, want: &str) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case(want))
}

/// A camera raw file (DNG). Its Content Credentials and camera details are
/// read; the checks that look at pixels do not run on it (v1.3.x).
pub fn is_raw(info: &FormatInfo) -> bool {
    info.content_type == ContentType::Image && info.mime_type == DNG_MIME
}

pub fn is_pdf(info: &FormatInfo) -> bool {
    info.content_type == ContentType::Document && info.mime_type == "application/pdf"
}

/// Should ELA run on this MIME type?
///
/// ELA is JPEG-DCT-specific: it works by re-saving an image at a known
/// quality and measuring the residual energy. On non-JPEG codecs there
/// is no quantisation residual to recover, so the score is uncalibrated
/// noise. This includes PNG (lossless), WebP / AVIF / HEIC (different
/// codec families that re-quantise uniformly on encode), TIFF (typically
/// lossless), and BMP/GIF (no DCT at all).
///
/// Returning `false` here causes `verify_content_inner` to drop the
/// ELA score before it reaches `compute_trust`, preventing uncalibrated
/// noise from contributing to the trust verdict.
pub fn should_run_ela(mime: &str) -> bool {
    mime == "image/jpeg"
}

/// Should JPEG Ghost run on this MIME type?
///
/// Same JPEG-only constraint as ELA — the technique relies on detecting
/// regions that have been compressed at a different JPEG quality than
/// the surrounding image. On non-JPEG codecs there is no ghost to find.
pub fn should_run_jpeg_ghost(mime: &str) -> bool {
    mime == "image/jpeg"
}

/// Classify a MIME string into a content type.
fn classify_mime(mime: &str) -> ContentType {
    if mime.starts_with("image/") {
        ContentType::Image
    } else if mime.starts_with("video/") {
        ContentType::Video
    } else if mime.starts_with("audio/") {
        ContentType::Audio
    } else if matches!(
        mime,
        "application/pdf"
            | "application/epub+zip"
            | "application/rtf"
            | "application/msword"
            | "application/vnd.ms-excel"
            | "application/vnd.ms-powerpoint"
            | "application/vnd.openxmlformats-officedocument.wordprocessingml.document"
            | "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"
            | "application/vnd.openxmlformats-officedocument.presentationml.presentation"
            | "application/vnd.oasis.opendocument.text"
            | "application/vnd.oasis.opendocument.spreadsheet"
            | "application/vnd.oasis.opendocument.presentation"
    ) {
        // Office and e-book formats count as documents so that
        // `document_refusal` names them, rather than letting them through
        // as unknown content (B5).
        ContentType::Document
    } else {
        ContentType::Unknown
    }
}

/// Map file extensions to (ContentType, MIME) for formats that lack magic bytes.
fn classify_extension(ext: &str) -> (ContentType, &'static str) {
    match ext {
        // Images
        "jpg" | "jpeg" => (ContentType::Image, "image/jpeg"),
        "png" => (ContentType::Image, "image/png"),
        "gif" => (ContentType::Image, "image/gif"),
        "webp" => (ContentType::Image, "image/webp"),
        "tiff" | "tif" => (ContentType::Image, "image/tiff"),
        "dng" => (ContentType::Image, DNG_MIME),
        "bmp" => (ContentType::Image, "image/bmp"),
        "svg" => (ContentType::Image, "image/svg+xml"),
        "avif" => (ContentType::Image, "image/avif"),
        "heic" | "heif" => (ContentType::Image, "image/heic"),
        "ico" => (ContentType::Image, "image/x-icon"),

        // Documents
        "pdf" => (ContentType::Document, "application/pdf"),
        "docx" => (
            ContentType::Document,
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        ),
        "odt" => (
            ContentType::Document,
            "application/vnd.oasis.opendocument.text",
        ),
        "epub" => (ContentType::Document, "application/epub+zip"),
        "txt" => (ContentType::Document, "text/plain"),
        "rtf" => (ContentType::Document, "application/rtf"),
        "md" => (ContentType::Document, "text/markdown"),
        "csv" => (ContentType::Document, "text/csv"),
        "xlsx" => (
            ContentType::Document,
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        ),

        // Video
        "mp4" | "m4v" => (ContentType::Video, "video/mp4"),
        "mov" => (ContentType::Video, "video/quicktime"),
        "webm" => (ContentType::Video, "video/webm"),
        "avi" => (ContentType::Video, "video/x-msvideo"),
        "mkv" => (ContentType::Video, "video/x-matroska"),

        // Audio
        "wav" => (ContentType::Audio, "audio/wav"),
        "mp3" => (ContentType::Audio, "audio/mpeg"),
        "flac" => (ContentType::Audio, "audio/flac"),
        "ogg" => (ContentType::Audio, "audio/ogg"),
        "aac" => (ContentType::Audio, "audio/aac"),
        "m4a" => (ContentType::Audio, "audio/mp4"),
        "aiff" | "aif" => (ContentType::Audio, "audio/aiff"),
        "opus" => (ContentType::Audio, "audio/opus"),

        _ => (ContentType::Unknown, "application/octet-stream"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    // ── ContentType::as_str ────────────────────────────────────────

    #[test]
    fn as_str_returns_expected_labels() {
        assert_eq!(ContentType::Image.as_str(), "image");
        assert_eq!(ContentType::Document.as_str(), "document");
        assert_eq!(ContentType::Video.as_str(), "video");
        assert_eq!(ContentType::Audio.as_str(), "audio");
        assert_eq!(ContentType::Unknown.as_str(), "unknown");
    }

    // ── classify_extension ─────────────────────────────────────────

    #[test]
    fn classify_extension_images() {
        for ext in &[
            "jpg", "jpeg", "png", "gif", "webp", "tiff", "tif", "bmp", "svg", "avif", "heic", "ico",
        ] {
            let (ct, _) = classify_extension(ext);
            assert_eq!(ct, ContentType::Image, "extension {ext} should be Image");
        }
    }

    #[test]
    fn classify_extension_documents() {
        for ext in &[
            "pdf", "docx", "odt", "epub", "txt", "rtf", "md", "csv", "xlsx",
        ] {
            let (ct, _) = classify_extension(ext);
            assert_eq!(
                ct,
                ContentType::Document,
                "extension {ext} should be Document"
            );
        }
    }

    #[test]
    fn classify_extension_video() {
        for ext in &["mp4", "m4v", "mov", "webm", "avi", "mkv"] {
            let (ct, _) = classify_extension(ext);
            assert_eq!(ct, ContentType::Video, "extension {ext} should be Video");
        }
    }

    #[test]
    fn classify_extension_audio() {
        for ext in &[
            "wav", "mp3", "flac", "ogg", "aac", "m4a", "aiff", "aif", "opus",
        ] {
            let (ct, _) = classify_extension(ext);
            assert_eq!(ct, ContentType::Audio, "extension {ext} should be Audio");
        }
    }

    #[test]
    fn classify_extension_3d_and_web_fall_to_unknown() {
        // 3D and web extensions are no longer supported — they fall through to Unknown
        for ext in &[
            "stl", "obj", "gltf", "glb", "fbx", "ply", "usdz", "3mf", "dae", "html", "htm",
        ] {
            let (ct, _) = classify_extension(ext);
            assert_eq!(
                ct,
                ContentType::Unknown,
                "extension {ext} should be Unknown"
            );
        }
    }

    #[test]
    fn classify_extension_unknown() {
        let (ct, mime) = classify_extension("zzz");
        assert_eq!(ct, ContentType::Unknown);
        assert_eq!(mime, "application/octet-stream");
    }

    // ── classify_mime ──────────────────────────────────────────────

    #[test]
    fn classify_mime_image() {
        assert_eq!(classify_mime("image/jpeg"), ContentType::Image);
        assert_eq!(classify_mime("image/png"), ContentType::Image);
    }

    #[test]
    fn classify_mime_video() {
        // All standard video MIME types must route to Video
        assert_eq!(classify_mime("video/mp4"), ContentType::Video);
        assert_eq!(classify_mime("video/quicktime"), ContentType::Video);
        assert_eq!(classify_mime("video/webm"), ContentType::Video);
        assert_eq!(classify_mime("video/x-msvideo"), ContentType::Video);
        assert_eq!(classify_mime("video/x-matroska"), ContentType::Video);
    }

    #[test]
    fn classify_mime_audio() {
        // All standard audio MIME types must route to Audio
        assert_eq!(classify_mime("audio/wav"), ContentType::Audio);
        assert_eq!(classify_mime("audio/mpeg"), ContentType::Audio);
        assert_eq!(classify_mime("audio/flac"), ContentType::Audio);
        assert_eq!(classify_mime("audio/ogg"), ContentType::Audio);
        assert_eq!(classify_mime("audio/aac"), ContentType::Audio);
        assert_eq!(classify_mime("audio/mp4"), ContentType::Audio);
    }

    #[test]
    fn classify_mime_document() {
        assert_eq!(classify_mime("application/pdf"), ContentType::Document);
        assert_eq!(classify_mime("application/epub+zip"), ContentType::Document);
    }

    #[test]
    fn classify_mime_web_and_3d_fall_to_unknown() {
        // 3D and web MIME types are no longer supported — they route to Unknown
        assert_eq!(classify_mime("text/html"), ContentType::Unknown);
        assert_eq!(classify_mime("application/xhtml+xml"), ContentType::Unknown);
        assert_eq!(classify_mime("model/gltf+json"), ContentType::Unknown);
        assert_eq!(classify_mime("model/gltf-binary"), ContentType::Unknown);
    }

    #[test]
    fn classify_mime_unknown() {
        assert_eq!(classify_mime("application/zip"), ContentType::Unknown);
    }

    // ── detect() integration ───────────────────────────────────────

    #[test]
    fn detect_falls_back_to_extension() {
        let path = PathBuf::from("/tmp/nonexistent_test_file.svg");
        let info = detect(&path);
        assert_eq!(info.content_type, ContentType::Image);
        assert_eq!(info.mime_type, "image/svg+xml");
    }

    #[test]
    fn dng_is_raw_by_extension() {
        let info = detect(&PathBuf::from("/tmp/nonexistent_test_file.DNG"));
        assert_eq!(info.content_type, ContentType::Image);
        assert_eq!(info.mime_type, DNG_MIME);
        assert!(is_raw(&info));
        let tiff = detect(&PathBuf::from("/tmp/nonexistent_test_file.tif"));
        assert!(!is_raw(&tiff));
    }

    #[test]
    fn detect_unknown_for_no_extension() {
        let path = PathBuf::from("/tmp/nonexistent_test_file");
        let info = detect(&path);
        assert_eq!(info.content_type, ContentType::Unknown);
        assert_eq!(info.mime_type, "application/octet-stream");
    }

    #[test]
    fn detect_unknown_extension() {
        let path = PathBuf::from("/tmp/nonexistent_test_file.xyz123");
        let info = detect(&path);
        assert_eq!(info.content_type, ContentType::Unknown);
    }

    // ── Codec-aware detector gating (item 4 of JTV-105 truth-grid pass) ──

    #[test]
    fn codec_gate_jpeg_runs_ela_and_ghost() {
        assert!(should_run_ela("image/jpeg"));
        assert!(should_run_jpeg_ghost("image/jpeg"));
    }

    #[test]
    fn codec_gate_png_skips_ela_and_ghost() {
        assert!(!should_run_ela("image/png"));
        assert!(!should_run_jpeg_ghost("image/png"));
    }

    #[test]
    fn codec_gate_modern_lossy_codecs_skip_ela_and_ghost() {
        for mime in &["image/webp", "image/avif", "image/heic", "image/heif"] {
            assert!(!should_run_ela(mime), "{mime} must skip ELA");
            assert!(!should_run_jpeg_ghost(mime), "{mime} must skip JPEG Ghost");
        }
    }

    #[test]
    fn codec_gate_lossless_formats_skip_ela_and_ghost() {
        for mime in &["image/tiff", "image/bmp", "image/gif"] {
            assert!(!should_run_ela(mime), "{mime} must skip ELA");
            assert!(!should_run_jpeg_ghost(mime), "{mime} must skip JPEG Ghost");
        }
    }
}
