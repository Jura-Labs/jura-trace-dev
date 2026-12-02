// SPDX-License-Identifier: AGPL-3.0-or-later

//! Invisible watermarks: Adobe TrustMark variant Q, BCH_5 (B1).
//!
//! The embedding and reading run in the sidecar
//! (`sidecar/app/services/trustmark`). This module holds what the Rust side
//! decides:
//!
//! - **The ID.** Each marked file carries a fresh random 61-bit ID
//!   ([`MarkId`]), drawn from the operating system's secure random source.
//!   Nothing the user types and nothing identifying goes into the mark
//!   (control decision 5, `docs/research/control-decisions-2026-12.md`).
//!   Exactly 61 bits are always sent: TrustMark pads shorter data with zeros,
//!   so two short IDs could collide.
//! - **The register.** The ID only means something through the local
//!   `watermark_register` table, which ties it to the asset, the hashes of
//!   the original and the marked copy, and, once signed, a copy of the
//!   credentials. The register never leaves the machine.
//! - **The order.** Mark first, then sign, so the signature covers the
//!   marked pixels. A file that already carries credentials is not marked,
//!   because writing new pixels would drop them.
//! - **Output.** A JPEG stays a JPEG; other formats come back as PNG and
//!   the caller says so.
//!
//! - **Signing.** When the file being signed is a marked copy in the
//!   register (found by its SHA-256), the manifest gets a `c2pa.soft-binding`
//!   assertion and a `c2pa.watermarked` action ([`binding_for_file`]).
//!
//! Nothing here reports a watermark as found. A read gives a candidate;
//! matching it against the credentials or the register is the verify side.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The C2PA soft-binding algorithm name for the mark.
pub const SOFT_BINDING_ALG: &str = "com.adobe.trustmark.Q";

/// The shortest side an image needs before it is marked. The model works on
/// a 256 x 256 view; upstream TrustMark gives about 150 px as its floor.
pub const MIN_SIDE_PX: u32 = 256;

/// Bits of data a TrustMark-Q BCH_5 packet carries.
pub const MARK_ID_BITS: u32 = 61;

/// Prefix of the soft-binding value: TrustMark's schema number for BCH_5.
const SOFT_BINDING_SCHEMA_PREFIX: &str = "1*";

/// Longest side of the thumbnail kept in the register, in pixels.
const THUMBNAIL_MAX_PX: u32 = 256;

/// A 61-bit watermark ID. Stored as 16 lowercase hex characters, sent to the
/// sidecar as 61 characters of `0` and `1`, most significant bit first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MarkId(u64);

impl MarkId {
    const MASK: u64 = (1u64 << MARK_ID_BITS) - 1;

    /// A fresh random ID. `uuid` v4 draws its bytes from the operating
    /// system's secure random generator (`getrandom`). Bytes 8 to 15 are
    /// used: byte 6 holds the fixed version nibble, and the two fixed
    /// variant bits at the top of byte 8 fall outside the 61-bit mask.
    pub fn random() -> Self {
        let bytes = uuid::Uuid::new_v4().into_bytes();
        let mut word = [0u8; 8];
        word.copy_from_slice(&bytes[8..16]);
        MarkId(u64::from_be_bytes(word) & Self::MASK)
    }

    /// The ID as the sidecar takes it: exactly 61 characters of 0 and 1.
    pub fn to_bits(self) -> String {
        format!("{:061b}", self.0)
    }

    /// Parse 61 characters of 0 and 1. Anything else is `None`.
    pub fn from_bits(bits: &str) -> Option<Self> {
        if bits.len() != MARK_ID_BITS as usize || !bits.bytes().all(|b| b == b'0' || b == b'1') {
            return None;
        }
        u64::from_str_radix(bits, 2).ok().map(MarkId)
    }

    /// The soft-binding value written into the manifest: the UTF-8 text
    /// `1*` followed by the 61 bits. This follows Adobe's `<schema>*<bits>`
    /// convention, where 1 is BCH_5 in TrustMark's schema table (Paul,
    /// 1 December 2026). No Adobe example shows BCH_5, so the register keeps
    /// the ID itself and this form is derived from it.
    pub fn soft_binding_value(self) -> Vec<u8> {
        format!("{SOFT_BINDING_SCHEMA_PREFIX}{}", self.to_bits()).into_bytes()
    }

    /// Parse a soft-binding value. Only the exact form
    /// [`MarkId::soft_binding_value`] writes is accepted.
    #[allow(dead_code)] // used by the verify-side match
    pub fn from_soft_binding_value(value: &[u8]) -> Option<Self> {
        std::str::from_utf8(value)
            .ok()?
            .strip_prefix(SOFT_BINDING_SCHEMA_PREFIX)
            .and_then(Self::from_bits)
    }

    /// The stored form: 16 lowercase hex characters.
    pub fn to_hex(self) -> String {
        format!("{:016x}", self.0)
    }

    /// Parse the stored form.
    #[allow(dead_code)] // used by the phase 4 match
    pub fn from_hex(hex: &str) -> Option<Self> {
        if hex.len() != 16 {
            return None;
        }
        u64::from_str_radix(hex, 16)
            .ok()
            .filter(|v| *v <= Self::MASK)
            .map(MarkId)
    }
}

/// Result returned after marking an asset.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WatermarkResult {
    /// Absolute path to the marked copy.
    pub output_path: String,
    /// The mark's ID, 16 hex characters, as kept in the register.
    pub mark_id: String,
    /// The copy is in a different format from the original (always PNG
    /// then), and so probably larger.
    pub format_changed: bool,
    /// Whether the operation succeeded.
    pub success: bool,
    /// Human-readable status message.
    pub message: String,
}

/// Result returned after attempting to extract a watermark. Kept for the
/// REST route's documented shape; the route answers 503 until phase 4.
#[allow(dead_code)]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtractResult {
    /// The extracted payload as a lowercase hex string, or `None`.
    pub extracted_hex: Option<String>,
    /// Whether the extracted payload matches a reference, when one was given.
    pub matches: Option<bool>,
    /// Extraction confidence in [0, 1].
    pub confidence: f64,
    /// Human-readable status message.
    pub message: String,
}

// ===== Format support =====

/// Return `true` if the MIME type can be marked. These are the raster
/// formats the sidecar's image library opens. JPEG stays JPEG; the others
/// are written as PNG.
pub fn supports_watermarking(mime_type: &str) -> bool {
    matches!(
        mime_type,
        "image/jpeg" | "image/png" | "image/tiff" | "image/webp" | "image/bmp"
    )
}

/// The path for a marked copy: `_wm` added to the stem, with the extension
/// for the format the sidecar wrote (`"jpeg"` or `"png"`). When that file
/// exists already, a number is added (`photo_wm-2.jpg`), so nothing is
/// overwritten.
pub fn watermark_output_path(source: &Path, format: &str) -> PathBuf {
    let stem = source.file_stem().unwrap_or_default().to_string_lossy();
    let ext = if format == "jpeg" { "jpg" } else { "png" };
    let first = source.with_file_name(format!("{stem}_wm.{ext}"));
    if !first.exists() {
        return first;
    }
    (2..)
        .map(|n| source.with_file_name(format!("{stem}_wm-{n}.{ext}")))
        .find(|p| !p.exists())
        .expect("an unused name exists")
}

// ===== Marking an asset =====

/// Refusal when a file already carries Content Credentials. Marking writes
/// new pixels, which would drop them; mark first, then sign.
pub const WATERMARK_AFTER_SIGNING: &str =
    "This file already has Content Credentials. Add the watermark before signing: \
     marking writes new pixels, which would remove the credentials.";

/// Mark an asset: the body of the `embed_watermark_asset` command. See that
/// command for the steps. The original file is never changed.
pub fn watermark_asset(
    db: &crate::db::Database,
    sidecar: &crate::sidecar::SidecarClient,
    asset_id: &str,
) -> Result<WatermarkResult, crate::error::AppError> {
    use crate::error::AppError;
    use base64::Engine;
    use sha2::{Digest, Sha256};

    let asset = db
        .get_asset_by_id(asset_id)?
        .ok_or_else(|| AppError::Validation(format!("Asset not found: {asset_id}")))?;

    if !supports_watermarking(&asset.mime_type) {
        return Err(AppError::Validation(format!(
            "Watermarks are not supported for {} ({})",
            asset.content_type, asset.mime_type
        )));
    }
    if asset.watermarked {
        return Err(AppError::Validation(
            "This file already has a watermark.".into(),
        ));
    }
    if asset.c2pa_signed {
        return Err(AppError::Validation(WATERMARK_AFTER_SIGNING.into()));
    }

    let source = PathBuf::from(&asset.file_path);
    if !source.exists() {
        // Generic message: do not echo the stored path back to the frontend
        // (same hardening as sign_asset).
        return Err(AppError::Validation("Source file not found".into()));
    }
    // Below this the model's 256 px view is mostly upscaled noise and the
    // mark does not hold reliably (upstream gives about 150 px as a floor).
    if let Ok((w, h)) = image::image_dimensions(&source) {
        if w.min(h) < MIN_SIDE_PX {
            return Err(AppError::Validation(format!(
                "This image is too small for a watermark. The shorter side must be at least {} pixels.",
                MIN_SIDE_PX
            )));
        }
    }
    // Credentials from another tool are not in the asset flags.
    if matches!(crate::c2pa::read_manifest(&source, false), Ok(Some(_))) {
        return Err(AppError::Validation(WATERMARK_AFTER_SIGNING.into()));
    }

    // A fresh ID, never one already in the register.
    let id = loop {
        let id = MarkId::random();
        if !db.watermark_id_exists(&id.to_hex())? {
            break id;
        }
    };
    let bits = id.to_bits();

    let engine_error = |e: String| {
        log::error!("Watermark via sidecar failed for asset {asset_id}: {e}");
        if e.contains("503") {
            AppError::Sidecar(
                "The watermark files are not installed in this copy of Jura Trace.".into(),
            )
        } else {
            AppError::Sidecar(
                "The Analysis Engine could not add the watermark. Check that it is running in Settings.".into(),
            )
        }
    };
    let embed = sidecar
        .trustmark_embed(&source, &bits)
        .map_err(engine_error)?;
    let marked = base64::engine::general_purpose::STANDARD
        .decode(&embed.image_base64)
        .map_err(|e| AppError::Internal(format!("Bad watermark response: {e}")))?;

    let output = watermark_output_path(&source, &embed.format);
    std::fs::write(&output, &marked).map_err(|e| {
        log::error!("Cannot write marked copy {}: {e}", output.display());
        AppError::FileSystem("Cannot write the watermarked copy".into())
    })?;

    // Read the saved copy back. Keep it only when the ID comes out intact.
    let read_back = sidecar.trustmark_read(&output);
    if !matches!(&read_back, Ok(r) if r.candidate.as_deref() == Some(bits.as_str())) {
        log::error!("Watermark read-back failed for asset {asset_id}: {read_back:?}");
        let _ = std::fs::remove_file(&output);
        return Err(AppError::Validation(
            "The watermark could not be read back from the copy, so the copy was not kept. \
             Very small or very plain images may not hold a watermark."
                .into(),
        ));
    }

    let hex = |bytes: &[u8]| -> String {
        Sha256::digest(bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    };
    let source_sha256 = match &asset.sha256_hash {
        Some(h) => h.clone(),
        None => hex(&std::fs::read(&source)
            .map_err(|_| AppError::FileSystem("Source file not readable".into()))?),
    };
    let output_str = output.to_string_lossy().to_string();
    let entry = crate::db::WatermarkRegisterEntry {
        mark_id: id.to_hex(),
        asset_id: asset_id.to_string(),
        source_sha256,
        marked_sha256: hex(&marked),
        marked_path: output_str.clone(),
        algorithm: SOFT_BINDING_ALG.into(),
        created_at: chrono::Utc::now().to_rfc3339(),
        credentials_json: None,
        signed_at: None,
    };
    let thumbnail = make_thumbnail(&marked);
    if thumbnail.is_none() {
        log::warn!("No register thumbnail for asset {asset_id}");
    }
    if let Err(e) = db.register_watermark(&entry, thumbnail.as_deref()) {
        let _ = std::fs::remove_file(&output);
        return Err(e.into());
    }

    let algo_meta = serde_json::json!({
        "algorithm": SOFT_BINDING_ALG,
        "schema": "BCH_5",
        "via": "sidecar",
    });
    let _ = db.log_action(
        "watermark",
        "asset",
        asset_id,
        Some(&serde_json::json!({ "output": output_str, "markId": entry.mark_id }).to_string()),
        None,
        Some(&algo_meta.to_string()),
    );
    log::info!("Watermark added to asset {asset_id} -> {output_str}");

    let message = if embed.converted {
        "Watermark added. The copy is saved as PNG, so it may be larger than the original."
    } else {
        "Watermark added."
    };
    Ok(WatermarkResult {
        output_path: output_str,
        mark_id: entry.mark_id,
        format_changed: embed.converted,
        success: true,
        message: message.into(),
    })
}

/// A small JPEG of the marked copy for the register, at most
/// [`THUMBNAIL_MAX_PX`] on its longer side. Built from decoded pixels, so no
/// EXIF or other metadata is kept. `None` when the image cannot be decoded.
fn make_thumbnail(image_bytes: &[u8]) -> Option<Vec<u8>> {
    let img = image::load_from_memory(image_bytes).ok()?;
    let thumb = img.thumbnail(THUMBNAIL_MAX_PX, THUMBNAIL_MAX_PX).to_rgb8();
    let mut out = std::io::Cursor::new(Vec::new());
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 80)
        .encode_image(&thumb)
        .ok()?;
    Some(out.into_inner())
}

/// A register entry with the soft binding to sign into its marked copy.
pub type Binding = (
    crate::db::WatermarkRegisterEntry,
    crate::c2pa::SoftBindingValue,
);

/// Whether a file could be a marked copy at all: marked copies are only
/// ever written as JPEG or PNG. Saves hashing videos and other large files
/// that cannot match.
pub fn could_be_marked_copy(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| matches!(e.to_ascii_lowercase().as_str(), "jpg" | "jpeg" | "png"))
        .unwrap_or(false)
}

/// SHA-256 of a file, lowercase hex, read in chunks.
pub fn sha256_file(path: &Path) -> std::io::Result<String> {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    std::io::copy(&mut std::fs::File::open(path)?, &mut hasher)?;
    Ok(hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

/// The register entry and soft binding for a file about to be signed, when
/// it is a marked copy this install made. Found by the SHA-256 of the exact
/// bytes, so a mark is only written into credentials that cover the pixels
/// it was embedded in: a marked copy that was edited or re-saved since no
/// longer matches, and is signed without the binding.
pub fn binding_for_file(
    db: &crate::db::Database,
    path: &Path,
) -> Result<Option<Binding>, crate::error::AppError> {
    if !could_be_marked_copy(path) {
        return Ok(None);
    }
    let sha = sha256_file(path)
        .map_err(|_| crate::error::AppError::FileSystem("Source file not readable".into()))?;
    Ok(binding_for_sha256(db, &sha)?)
}

/// [`binding_for_file`] from a hash already computed, so a caller can hash
/// before it takes a lock.
pub fn binding_for_sha256(
    db: &crate::db::Database,
    sha: &str,
) -> rusqlite::Result<Option<Binding>> {
    let Some(entry) = db.find_watermark_by_marked_sha256(sha)? else {
        return Ok(None);
    };
    let Some(id) = MarkId::from_hex(&entry.mark_id) else {
        log::error!("Register entry with a malformed ID; signing without the binding");
        return Ok(None);
    };
    let binding = crate::c2pa::SoftBindingValue {
        alg: entry.algorithm.clone(),
        value: id.soft_binding_value(),
    };
    Ok(Some((entry, binding)))
}

/// After signing a marked copy, keep a copy of its credentials in the
/// register. Failures are logged, not raised: the file is signed either way.
pub fn keep_credentials(
    db: &crate::db::Database,
    mark_id: &str,
    manifest: &crate::c2pa::ManifestInfo,
) {
    match serde_json::to_string(manifest) {
        Ok(json) => match db.attach_watermark_credentials(mark_id, &json) {
            Ok(0) => log::error!("Mark {mark_id} vanished from the register before signing ended"),
            Ok(_) => {}
            Err(e) => log::error!("Could not keep credentials in the register for {mark_id}: {e}"),
        },
        Err(e) => log::error!("Could not serialise credentials for {mark_id}: {e}"),
    }
}

// ===== Tests =====

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supports_watermarking_true_for_image_types() {
        for mime in [
            "image/jpeg",
            "image/png",
            "image/tiff",
            "image/webp",
            "image/bmp",
        ] {
            assert!(supports_watermarking(mime), "{mime}");
        }
    }

    #[test]
    fn supports_watermarking_false_for_others() {
        for mime in [
            "image/avif",
            "image/heic",
            "image/svg+xml",
            "video/mp4",
            "audio/mpeg",
            "application/pdf",
            "",
        ] {
            assert!(!supports_watermarking(mime), "{mime}");
        }
    }

    #[test]
    fn output_path_follows_the_written_format() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("photo.jpg");
        assert_eq!(
            watermark_output_path(&src, "jpeg"),
            dir.path().join("photo_wm.jpg")
        );
        assert_eq!(
            watermark_output_path(&dir.path().join("scan.tiff"), "png"),
            dir.path().join("scan_wm.png")
        );
        assert_eq!(
            watermark_output_path(&dir.path().join("noext"), "png"),
            dir.path().join("noext_wm.png")
        );
    }

    #[test]
    fn output_path_never_overwrites() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("photo.jpg");
        std::fs::write(dir.path().join("photo_wm.jpg"), b"x").unwrap();
        std::fs::write(dir.path().join("photo_wm-2.jpg"), b"x").unwrap();
        assert_eq!(
            watermark_output_path(&src, "jpeg"),
            dir.path().join("photo_wm-3.jpg")
        );
    }

    #[test]
    fn mark_ids_are_61_bits_and_round_trip() {
        for _ in 0..200 {
            let id = MarkId::random();
            let bits = id.to_bits();
            assert_eq!(bits.len(), 61);
            assert_eq!(MarkId::from_bits(&bits), Some(id));
            let hex = id.to_hex();
            assert_eq!(hex.len(), 16);
            assert_eq!(MarkId::from_hex(&hex), Some(id));
        }
    }

    #[test]
    fn mark_ids_keep_leading_zeros() {
        let id = MarkId::from_bits(&format!("{}1", "0".repeat(60))).unwrap();
        assert_eq!(id.to_bits(), format!("{}1", "0".repeat(60)));
        assert_eq!(id.to_hex(), "0000000000000001");
        let top = MarkId::from_bits(&format!("1{}", "0".repeat(60))).unwrap();
        assert_eq!(top.to_hex(), "1000000000000000");
    }

    #[test]
    fn malformed_ids_are_refused() {
        assert_eq!(MarkId::from_bits(&"1".repeat(60)), None);
        assert_eq!(MarkId::from_bits(&"1".repeat(62)), None);
        assert_eq!(MarkId::from_bits(&format!("{}2", "0".repeat(60))), None);
        assert_eq!(MarkId::from_hex("2000000000000000"), None); // 62 bits
        assert_eq!(MarkId::from_hex("abc"), None);
        assert_eq!(MarkId::from_hex("zzzzzzzzzzzzzzzz"), None);
    }

    #[test]
    fn every_one_of_the_61_bits_varies() {
        let ids: Vec<u64> = (0..1000).map(|_| MarkId::random().0).collect();
        let and = ids.iter().fold(MarkId::MASK, |a, v| a & v);
        let or = ids.iter().fold(0, |a, v| a | v);
        assert_eq!(and, 0, "a bit is always set");
        assert_eq!(or, MarkId::MASK, "a bit is never set");
    }

    #[test]
    fn soft_binding_value_is_schema_star_bits() {
        let id = MarkId::from_bits(&format!("1{}1", "0".repeat(59))).unwrap();
        let v = id.soft_binding_value();
        assert_eq!(v.len(), 63);
        assert_eq!(&v[..2], b"1*");
        assert_eq!(&v[2..], id.to_bits().as_bytes());
        assert_eq!(MarkId::from_soft_binding_value(&v), Some(id));
    }

    #[test]
    fn only_the_exact_value_form_parses() {
        let bits = MarkId::random().to_bits();
        for bad in [
            bits.clone(),                // no prefix
            format!("2*{bits}"),         // another schema
            format!("1*{}", &bits[1..]), // 60 bits
            format!("1*{bits}0"),        // 62 bits
            format!("1*{bits} "),        // trailing space
            format!(" 1*{bits}"),        // leading space
        ] {
            assert_eq!(
                MarkId::from_soft_binding_value(bad.as_bytes()),
                None,
                "{bad}"
            );
        }
        assert_eq!(MarkId::from_soft_binding_value(&[0xff, 0xfe]), None);
    }

    #[test]
    fn thumbnail_is_small_and_has_no_exif() {
        let img = image::RgbImage::from_fn(800, 400, |x, y| image::Rgb([x as u8, y as u8, 7]));
        let mut png = std::io::Cursor::new(Vec::new());
        img.write_to(&mut png, image::ImageFormat::Png).unwrap();
        let thumb = make_thumbnail(png.get_ref()).unwrap();
        let t = image::load_from_memory(&thumb).unwrap();
        assert_eq!((t.width(), t.height()), (256, 128));
        assert!(!thumb.windows(4).any(|w| w == b"Exif"));
        assert_eq!(make_thumbnail(b"not an image"), None);
    }

    #[test]
    fn random_ids_differ() {
        let a: std::collections::HashSet<_> = (0..1000).map(|_| MarkId::random()).collect();
        assert_eq!(a.len(), 1000);
    }

    /// End to end against a running sidecar with the Q weights: mark a real
    /// photo, sign the marked copy, and check the register. Run with
    /// JURA_TEST_SIDECAR_URL and JURA_SIDECAR_KEY set:
    /// `cargo test --lib live_mark_then_sign -- --ignored`
    #[test]
    #[ignore = "needs a running sidecar"]
    fn live_mark_then_sign() {
        use crate::db::{AssetRow, Database};
        let url = std::env::var("JURA_TEST_SIDECAR_URL").expect("JURA_TEST_SIDECAR_URL");
        let key = std::env::var("JURA_SIDECAR_KEY").expect("JURA_SIDECAR_KEY");
        let sidecar = crate::sidecar::SidecarClient::new(&url, &key);
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open(&dir.path().join("t.db")).unwrap();
        let photo = dir.path().join("photo.jpg");
        std::fs::copy(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("samples/authentic.jpg"),
            &photo,
        )
        .unwrap();
        let original = std::fs::read(&photo).unwrap();
        let row = |id: &str, path: &std::path::Path| AssetRow {
            asset_id: id.into(),
            file_path: path.to_string_lossy().into(),
            file_name: "photo.jpg".into(),
            content_type: "image".into(),
            mime_type: "image/jpeg".into(),
            file_size: 1,
            width: None,
            height: None,
            metadata_json: None,
            c2pa_signed: false,
            watermarked: false,
            created_at: chrono::Utc::now().to_rfc3339(),
            sha256_hash: None,
        };
        db.insert_asset(&row("a1", &photo)).unwrap();

        let res = watermark_asset(&db, &sidecar, "a1").expect("mark");
        assert!(res.success && !res.format_changed);
        assert!(
            res.output_path.ends_with("photo_wm.jpg"),
            "{}",
            res.output_path
        );
        assert_eq!(
            std::fs::read(&photo).unwrap(),
            original,
            "original untouched"
        );
        let asset = db.get_asset_by_id("a1").unwrap().unwrap();
        assert!(asset.watermarked);
        assert_eq!(asset.file_path, res.output_path);
        let entry = db.get_watermark_entry(&res.mark_id).unwrap().unwrap();
        assert_eq!(entry.algorithm, SOFT_BINDING_ALG);
        assert!(entry.credentials_json.is_none());

        // A second mark is refused.
        assert!(watermark_asset(&db, &sidecar, "a1").is_err());

        // The register has a thumbnail of the marked copy.
        let thumb = db.get_watermark_thumbnail(&res.mark_id).unwrap().unwrap();
        let t = image::load_from_memory(&thumb).unwrap();
        assert!(t.width().max(t.height()) <= THUMBNAIL_MAX_PX);

        // Sign the marked copy, as sign_asset does, and keep the credentials.
        let marked_path = std::path::Path::new(&res.output_path);
        let (found, binding) = binding_for_file(&db, marked_path).unwrap().unwrap();
        assert_eq!(found.mark_id, res.mark_id);
        // The original is not a marked copy.
        assert!(binding_for_file(&db, &photo).unwrap().is_none());
        let (cert, key) = crate::c2pa::ensure_certificate(dir.path()).unwrap();
        let signed = dir.path().join("photo_wm_signed.jpg");
        let info = crate::c2pa::sign_file_how(
            marked_path,
            &signed,
            "Test",
            None,
            crate::c2pa::SignAction::Created,
            Some(&crate::c2pa::HowMade::new(
                crate::c2pa::SourceKind::Capture,
                None,
            )),
            Some(&binding),
            &cert,
            &key,
            None,
        )
        .unwrap();
        keep_credentials(&db, &res.mark_id, &info);
        // The manifest carries the mark the pixels carry.
        let values = crate::c2pa::soft_binding_values(&info, SOFT_BINDING_ALG);
        assert_eq!(values.len(), 1);
        assert_eq!(
            MarkId::from_soft_binding_value(&values[0]),
            MarkId::from_hex(&res.mark_id)
        );
        let entry = db.get_watermark_entry(&res.mark_id).unwrap().unwrap();
        assert!(entry.credentials_json.unwrap().contains("Test"));
        // The signature covers the marked pixels: the mark reads back from the
        // signed file.
        let read = sidecar.trustmark_read(&signed).unwrap();
        assert_eq!(
            read.candidate.as_deref().and_then(MarkId::from_bits),
            MarkId::from_hex(&res.mark_id)
        );

        // A file that already has credentials is refused.
        db.insert_asset(&row("a2", &signed)).unwrap();
        let err = watermark_asset(&db, &sidecar, "a2").unwrap_err();
        assert!(
            format!("{err:?}").contains("Content Credentials"),
            "{err:?}"
        );
    }
}
