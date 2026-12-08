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
//! - **Verify.** A read gives a candidate, never a finding on its own.
//!   [`check_mark`] matches it against the file's credentials and the
//!   register; a candidate that matches neither is reported without its ID.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The C2PA soft-binding algorithm name for the mark.
pub const SOFT_BINDING_ALG: &str = "com.adobe.trustmark.Q";

/// The shortest side an image needs before it is marked. The model works on
/// a 256 x 256 view; upstream TrustMark gives about 150 px as its floor.
pub const MIN_SIDE_PX: u32 = 256;

/// Below this PSNR (dB, marked copy against the source) the copy is kept but
/// the person is told to compare it with the original. The B1 spike saw a
/// minimum of 36.1 dB and 3 of 20 images under 40 dB.
pub const LOW_PSNR_DB: f64 = 38.0;

/// Below this PSNR (dB) the copy is not kept: the picture changed visibly.
/// The robustness re-run of December 2026 found a 16-bit greyscale PNG at
/// 8.4 dB that still read back, so read-back alone does not catch it.
pub const REFUSE_PSNR_DB: f64 = 30.0;

/// Added to the result message when the PSNR is under [`LOW_PSNR_DB`].
pub const LOW_PSNR_WARNING: &str = "The watermark changed this picture more than usual. \
     Compare the copy with the original before you share it.";

/// Added to the result message when only the centred square carries the
/// mark (one side more than twice the other, as in Adobe's reference).
pub const CENTRE_ONLY_WARNING: &str = "This picture is long and narrow, so the watermark \
     covers only its centre. Cropping the centre away removes it.";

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
    /// PSNR of the marked copy against the source, in dB. `None` when the
    /// Analysis Engine did not report one.
    pub psnr: Option<f64>,
    /// The PSNR is under [`LOW_PSNR_DB`]: the copy is kept, with a warning.
    pub low_psnr: bool,
    /// Only the centred square carries the mark (long, narrow picture).
    pub centre_only: bool,
    /// Whether the operation succeeded.
    pub success: bool,
    /// Human-readable status message.
    pub message: String,
}

// ===== Verify: reading and matching a mark =====

/// What Verify found about a TrustMark-Q mark in a file (B1 phase 4b).
///
/// A read gives a candidate ID. It only counts when it matches something:
/// a soft binding in the file's own Content Credentials, or an entry in this
/// computer's register. A candidate that matches neither is `notMatched`,
/// and its bits are never stored or sent anywhere: an unchecked ID from an
/// unknown file says nothing, and could identify a stranger's copy.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WatermarkCheck {
    pub state: WatermarkState,
    /// Always [`SOFT_BINDING_ALG`].
    pub algorithm: String,
    /// The mark matches a `c2pa.soft-binding` in the active manifest. Says
    /// nothing about whether that manifest is valid; read with
    /// `c2paValid`.
    pub in_manifest: bool,
    /// The register entry the mark matches, when this computer made it.
    /// Shown on screen and in the REST reply, never in exports.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub register: Option<RegisterLink>,
    /// The mark's ID, 16 hex characters. Only when matched.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mark_id: Option<String>,
    /// Bits the error correction fixed. Only when matched.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bits_corrected: Option<u32>,
    /// Why the check did not run. Only when `notRun`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub not_run_reason: Option<NotRunReason>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WatermarkState {
    /// A mark was read and matches the credentials or the register.
    Matched,
    /// A possible mark was read but matches neither. No ID is given.
    NotMatched,
    /// The reader ran and found no mark.
    NoMark,
    /// The reader did not run; see `notRunReason`.
    NotRun,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NotRunReason {
    /// The TrustMark weights are not installed.
    ModelsUnavailable,
    /// Not an image format the reader takes.
    UnsupportedFormat,
    /// The Analysis Engine is not running.
    SidecarUnavailable,
    /// The read failed, or came back in a form that cannot be used.
    ReadFailed,
}

/// A matched mark's entry in the local register. Only what the person who
/// holds this computer needs to recognise the file: no path, no
/// credentials. `file_name` comes from the register itself, not from the
/// asset library, because entries outlive deleted assets.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegisterLink {
    pub mark_id: String,
    /// Base name of the marked copy when it was made.
    pub file_name: String,
    /// When the copy was marked (RFC 3339).
    pub marked_at: String,
    /// When the marked copy was signed, if it was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signed_at: Option<String>,
    /// The register keeps a copy of the credentials signed into it.
    pub has_credentials: bool,
}

impl RegisterLink {
    pub(crate) fn from_entry(entry: &crate::db::WatermarkRegisterEntry) -> Self {
        // Split on both separators: a register moved between Windows and
        // macOS must still show a base name, never a full path.
        let file_name = entry
            .marked_path
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or_default()
            .to_string();
        RegisterLink {
            mark_id: entry.mark_id.clone(),
            file_name,
            marked_at: entry.created_at.clone(),
            signed_at: entry.signed_at.clone(),
            has_credentials: entry.credentials_json.is_some(),
        }
    }
}

impl WatermarkCheck {
    /// A check that did not run.
    pub fn not_run(reason: NotRunReason) -> Self {
        Self::with_state(WatermarkState::NotRun, Some(reason))
    }

    fn with_state(state: WatermarkState, not_run_reason: Option<NotRunReason>) -> Self {
        WatermarkCheck {
            state,
            algorithm: SOFT_BINDING_ALG.into(),
            in_manifest: false,
            register: None,
            mark_id: None,
            bits_corrected: None,
            not_run_reason,
        }
    }
}

/// What a read gave, before matching.
enum Reading {
    NotRun(NotRunReason),
    NoMark,
    Candidate {
        id: MarkId,
        bits_corrected: Option<u32>,
    },
}

fn reading(read: &Result<crate::sidecar::TrustmarkReadResult, String>) -> Reading {
    match read {
        Err(_) => Reading::NotRun(NotRunReason::ReadFailed),
        Ok(r) if !r.models_available => Reading::NotRun(NotRunReason::ModelsUnavailable),
        Ok(r) => match r.candidate.as_deref() {
            None => Reading::NoMark,
            // Bits the reader should never send: treated as a failed read,
            // not as "no mark", which would be a claim.
            Some(bits) => match MarkId::from_bits(bits) {
                Some(id) => Reading::Candidate {
                    id,
                    bits_corrected: r.bits_corrected,
                },
                None => Reading::NotRun(NotRunReason::ReadFailed),
            },
        },
    }
}

/// Whether the reader ran on the file: the result is matched, notMatched or
/// noMark. Decides the `watermark` entry in `detectors_run`, which is fixed
/// before the register is looked at; the register only splits matched from
/// notMatched, so the answer does not depend on it.
pub fn mark_read_ran(read: &Result<crate::sidecar::TrustmarkReadResult, String>) -> bool {
    !matches!(reading(read), Reading::NotRun(_))
}

/// Match a read against the file's active manifest and the register.
///
/// `lookup` is called at most once, with the candidate's 16-hex ID, and
/// only when there is a candidate. The pipeline passes a register lookup
/// while it holds the state lock; without the lock it passes `|_| None`,
/// which leaves a manifest-only result.
pub fn check_mark(
    read: Result<crate::sidecar::TrustmarkReadResult, String>,
    manifest: Option<&crate::c2pa::ManifestInfo>,
    lookup: impl FnOnce(&str) -> Option<crate::db::WatermarkRegisterEntry>,
) -> WatermarkCheck {
    let (id, bits_corrected) = match reading(&read) {
        Reading::NotRun(reason) => return WatermarkCheck::not_run(reason),
        Reading::NoMark => return WatermarkCheck::with_state(WatermarkState::NoMark, None),
        Reading::Candidate { id, bits_corrected } => (id, bits_corrected),
    };
    let in_manifest = manifest.is_some_and(|m| {
        crate::c2pa::soft_binding_values(m, SOFT_BINDING_ALG)
            .iter()
            .any(|v| MarkId::from_soft_binding_value(v) == Some(id))
    });
    let hex = id.to_hex();
    let register = lookup(&hex)
        .filter(|e| e.mark_id == hex)
        .map(|e| RegisterLink::from_entry(&e));
    if !in_manifest && register.is_none() {
        return WatermarkCheck::with_state(WatermarkState::NotMatched, None);
    }
    WatermarkCheck {
        state: WatermarkState::Matched,
        algorithm: SOFT_BINDING_ALG.into(),
        in_manifest,
        register,
        mark_id: Some(hex),
        bits_corrected,
        not_run_reason: None,
    }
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

    if asset.mime_type == "application/pdf" {
        return Err(AppError::Validation(
            crate::c2pa::PDF_SIGNING_REFUSAL.into(),
        ));
    }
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

    if is_refused_psnr(embed.psnr) {
        log::error!(
            "Watermark PSNR {:?} dB under {REFUSE_PSNR_DB} for asset {asset_id}",
            embed.psnr
        );
        let _ = std::fs::remove_file(&output);
        return Err(AppError::Validation(
            "Adding the watermark changed this picture too much, so the copy was not kept.".into(),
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

    let low_psnr = is_low_psnr(embed.psnr);
    if low_psnr {
        log::warn!(
            "Watermark PSNR {:?} dB under {LOW_PSNR_DB} for asset {asset_id}",
            embed.psnr
        );
    }
    Ok(WatermarkResult {
        output_path: output_str,
        mark_id: entry.mark_id,
        format_changed: embed.converted,
        psnr: embed.psnr,
        low_psnr,
        centre_only: embed.centre_only,
        success: true,
        message: result_message(embed.converted, low_psnr, embed.centre_only),
    })
}

/// The PSNR is known and under [`REFUSE_PSNR_DB`]: the copy is not kept.
pub fn is_refused_psnr(psnr: Option<f64>) -> bool {
    matches!(psnr, Some(db) if db < REFUSE_PSNR_DB)
}

/// The PSNR is known and under [`LOW_PSNR_DB`].
pub fn is_low_psnr(psnr: Option<f64>) -> bool {
    matches!(psnr, Some(db) if db < LOW_PSNR_DB)
}

/// The message shown on Protect after marking: what happened, then each
/// warning that applies, in order.
pub fn result_message(converted: bool, low_psnr: bool, centre_only: bool) -> String {
    let mut parts = vec!["Watermark added."];
    if converted {
        parts.push("The copy is saved as PNG, so it may be larger than the original.");
    }
    if low_psnr {
        parts.push(LOW_PSNR_WARNING);
    }
    if centre_only {
        parts.push(CENTRE_ONLY_WARNING);
    }
    parts.join(" ")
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
    fn psnr_threshold_is_strict_and_ignores_missing_values() {
        assert!(is_low_psnr(Some(36.1)));
        assert!(is_low_psnr(Some(37.99)));
        assert!(!is_low_psnr(Some(LOW_PSNR_DB)));
        assert!(is_refused_psnr(Some(8.4)));
        assert!(!is_refused_psnr(Some(REFUSE_PSNR_DB)));
        assert!(!is_refused_psnr(None));
        assert!(!is_low_psnr(Some(46.9)));
        assert!(!is_low_psnr(None));
    }

    #[test]
    fn result_message_adds_each_warning_in_order() {
        assert_eq!(result_message(false, false, false), "Watermark added.");
        assert_eq!(
            result_message(true, false, false),
            "Watermark added. The copy is saved as PNG, so it may be larger than the original."
        );
        assert_eq!(
            result_message(false, true, false),
            format!("Watermark added. {LOW_PSNR_WARNING}")
        );
        assert_eq!(
            result_message(false, false, true),
            format!("Watermark added. {CENTRE_ONLY_WARNING}")
        );
        let all = result_message(true, true, true);
        let png = all.find("PNG").unwrap();
        let psnr = all.find(LOW_PSNR_WARNING).unwrap();
        let centre = all.find(CENTRE_ONLY_WARNING).unwrap();
        assert!(png < psnr && psnr < centre, "{all}");
    }

    #[test]
    fn warnings_read_as_single_sentences_without_dashes() {
        assert_eq!(
            LOW_PSNR_WARNING,
            "The watermark changed this picture more than usual. Compare the copy with the original before you share it."
        );
        assert_eq!(
            CENTRE_ONLY_WARNING,
            "This picture is long and narrow, so the watermark covers only its centre. Cropping the centre away removes it."
        );
    }

    #[test]
    fn embed_result_reads_old_and_new_sidecars() {
        let old: crate::sidecar::TrustmarkEmbedResult =
            serde_json::from_str(r#"{"image_base64":"AA==","format":"jpeg","converted":false}"#)
                .unwrap();
        assert_eq!(old.psnr, None);
        assert!(!old.centre_only);
        let new: crate::sidecar::TrustmarkEmbedResult = serde_json::from_str(
            r#"{"image_base64":"AA==","format":"png","converted":true,"psnr":36.5,"centre_only":true}"#,
        )
        .unwrap();
        assert_eq!(new.psnr, Some(36.5));
        assert!(new.centre_only);
    }

    #[test]
    fn random_ids_differ() {
        let a: std::collections::HashSet<_> = (0..1000).map(|_| MarkId::random()).collect();
        assert_eq!(a.len(), 1000);
    }

    // ── check_mark ──────────────────────────────────────────────────────

    use crate::sidecar::TrustmarkReadResult;

    fn read_of(candidate: Option<String>) -> Result<TrustmarkReadResult, String> {
        Ok(TrustmarkReadResult {
            models_available: true,
            candidate,
            bits_corrected: Some(2),
        })
    }

    fn entry_for(id: MarkId) -> crate::db::WatermarkRegisterEntry {
        crate::db::WatermarkRegisterEntry {
            mark_id: id.to_hex(),
            asset_id: "a1".into(),
            source_sha256: "0".repeat(64),
            marked_sha256: "1".repeat(64),
            marked_path: "/Users/someone/Pictures/photo_wm.jpg".into(),
            algorithm: SOFT_BINDING_ALG.into(),
            created_at: "2026-12-02T10:00:00+00:00".into(),
            credentials_json: Some("{}".into()),
            signed_at: Some("2026-12-02T10:05:00+00:00".into()),
        }
    }

    #[test]
    fn register_link_shows_only_the_base_name() {
        let id = MarkId::from_bits(&"1".repeat(61)).unwrap();
        let mut entry = entry_for(id);
        assert_eq!(RegisterLink::from_entry(&entry).file_name, "photo_wm.jpg");
        entry.marked_path = r"C:\Users\someone\Pictures\photo_wm.png".into();
        assert_eq!(RegisterLink::from_entry(&entry).file_name, "photo_wm.png");
    }

    /// A manifest with one TrustMark-Q soft binding for `id`, in the json_b64
    /// form the reader gives.
    fn manifest_binding(id: MarkId) -> crate::c2pa::ManifestInfo {
        use base64::Engine;
        let b64 = base64::engine::general_purpose::STANDARD.encode(id.soft_binding_value());
        let binding = serde_json::json!({
            "alg": SOFT_BINDING_ALG,
            "blocks": [{ "scope": {}, "value": format!("b64'{b64}'") }],
        });
        serde_json::from_value(serde_json::json!({
            "assertions": [{ "label": "c2pa.soft-binding", "value": binding.to_string() }],
            "isValid": true,
        }))
        .unwrap()
    }

    /// Every state, with the `detectors_run` rule checked against it: the
    /// reader ran exactly when the state is not notRun.
    fn check(
        read: Result<TrustmarkReadResult, String>,
        manifest: Option<&crate::c2pa::ManifestInfo>,
        lookup: impl FnOnce(&str) -> Option<crate::db::WatermarkRegisterEntry>,
    ) -> WatermarkCheck {
        let ran = mark_read_ran(&read);
        let c = check_mark(read, manifest, lookup);
        assert_eq!(ran, c.state != WatermarkState::NotRun, "{c:?}");
        assert_eq!(c.algorithm, SOFT_BINDING_ALG);
        c
    }

    fn assert_no_details(c: &WatermarkCheck) {
        assert!(!c.in_manifest && c.register.is_none());
        assert!(c.mark_id.is_none() && c.bits_corrected.is_none());
    }

    #[test]
    fn check_without_weights_is_not_run() {
        let read = Ok(TrustmarkReadResult {
            models_available: false,
            candidate: None,
            bits_corrected: None,
        });
        let c = check(read, None, |_| panic!("no lookup"));
        assert_eq!(c.state, WatermarkState::NotRun);
        assert_eq!(c.not_run_reason, Some(NotRunReason::ModelsUnavailable));
        assert_no_details(&c);
    }

    #[test]
    fn check_after_a_failed_read_is_not_run() {
        let c = check(Err("HTTP 400".into()), None, |_| panic!("no lookup"));
        assert_eq!(c.state, WatermarkState::NotRun);
        assert_eq!(c.not_run_reason, Some(NotRunReason::ReadFailed));
        assert_no_details(&c);
    }

    #[test]
    fn check_with_no_candidate_is_no_mark() {
        let c = check(read_of(None), None, |_| panic!("no lookup"));
        assert_eq!(c.state, WatermarkState::NoMark);
        assert_eq!(c.not_run_reason, None);
        assert_no_details(&c);
    }

    #[test]
    fn malformed_bits_are_a_failed_read_not_no_mark() {
        for bad in ["0101", &"1".repeat(62), &format!("{}2", "0".repeat(60))] {
            let c = check(read_of(Some(bad.to_string())), None, |_| {
                panic!("no lookup")
            });
            assert_eq!(c.state, WatermarkState::NotRun, "{bad}");
            assert_eq!(c.not_run_reason, Some(NotRunReason::ReadFailed));
            assert_no_details(&c);
        }
    }

    #[test]
    fn a_mark_in_the_manifest_only_matches() {
        let id = MarkId::random();
        let m = manifest_binding(id);
        let c = check(read_of(Some(id.to_bits())), Some(&m), |_| None);
        assert_eq!(c.state, WatermarkState::Matched);
        assert!(c.in_manifest);
        assert!(c.register.is_none());
        assert_eq!(c.mark_id.as_deref(), Some(id.to_hex().as_str()));
        assert_eq!(c.bits_corrected, Some(2));
    }

    #[test]
    fn a_mark_in_the_register_only_matches() {
        let id = MarkId::random();
        let mut asked = None;
        let c = check(read_of(Some(id.to_bits())), None, |h| {
            asked = Some(h.to_string());
            Some(entry_for(id))
        });
        assert_eq!(asked, Some(id.to_hex()));
        assert_eq!(c.state, WatermarkState::Matched);
        assert!(!c.in_manifest);
        let r = c.register.unwrap();
        assert_eq!(r.mark_id, id.to_hex());
        assert_eq!(r.file_name, "photo_wm.jpg");
        assert_eq!(r.marked_at, "2026-12-02T10:00:00+00:00");
        assert_eq!(r.signed_at.as_deref(), Some("2026-12-02T10:05:00+00:00"));
        assert!(r.has_credentials);
    }

    #[test]
    fn a_mark_in_both_matches_both() {
        let id = MarkId::random();
        let m = manifest_binding(id);
        let c = check(read_of(Some(id.to_bits())), Some(&m), |_| {
            Some(entry_for(id))
        });
        assert_eq!(c.state, WatermarkState::Matched);
        assert!(c.in_manifest && c.register.is_some());
        let json = serde_json::to_string(&c).unwrap();
        assert!(json.contains(r#""state":"matched""#), "{json}");
        assert!(json.contains(r#""inManifest":true"#), "{json}");
        // The register link carries no path and no credentials.
        assert!(!json.contains("/Users/"), "{json}");
        assert!(!json.contains("credentialsJson"), "{json}");
    }

    #[test]
    fn a_candidate_that_matches_nothing_gives_no_id() {
        let id = MarkId::random();
        // The manifest binds another mark, and the register answers with an
        // entry for another ID: neither counts.
        let other = MarkId(id.0 ^ 1);
        let m = manifest_binding(other);
        let c = check(read_of(Some(id.to_bits())), Some(&m), |_| {
            Some(entry_for(other))
        });
        assert_eq!(c.state, WatermarkState::NotMatched);
        assert_no_details(&c);
        let json = serde_json::to_string(&c).unwrap();
        assert!(json.contains(r#""state":"notMatched""#), "{json}");
        assert!(!json.contains(&id.to_hex()), "{json}");
        assert!(!json.contains(&id.to_bits()), "{json}");
        assert!(
            !json.contains("markId") && !json.contains("bitsCorrected"),
            "{json}"
        );
        // No run of 16 hex digits and no run of 61 bits anywhere.
        let hexish = json
            .as_bytes()
            .windows(16)
            .any(|w| w.iter().all(u8::is_ascii_hexdigit));
        assert!(!hexish, "{json}");
    }

    #[test]
    fn a_register_match_survives_deleting_the_asset() {
        use crate::db::{AssetRow, Database};
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open(&dir.path().join("t.db")).unwrap();
        let marked = dir.path().join("holiday_wm.jpg");
        db.insert_asset(&AssetRow {
            asset_id: "a1".into(),
            file_path: dir.path().join("holiday.jpg").to_string_lossy().into(),
            file_name: "holiday.jpg".into(),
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
        })
        .unwrap();
        let id = MarkId::random();
        let mut entry = entry_for(id);
        entry.marked_path = marked.to_string_lossy().into();
        entry.credentials_json = None;
        entry.signed_at = None;
        db.register_watermark(&entry, None).unwrap();
        db.delete_asset("a1").unwrap();
        assert!(db.get_asset_by_id("a1").unwrap().is_none());

        let c = check(read_of(Some(id.to_bits())), None, |h| {
            db.get_watermark_entry(h).unwrap()
        });
        assert_eq!(c.state, WatermarkState::Matched);
        let r = c.register.unwrap();
        assert_eq!(r.file_name, "holiday_wm.jpg");
        assert!(!r.has_credentials && r.signed_at.is_none());
    }

    #[test]
    fn not_run_serialises_with_its_reason_only() {
        let c = WatermarkCheck::not_run(NotRunReason::UnsupportedFormat);
        let v = serde_json::to_value(&c).unwrap();
        assert_eq!(
            v,
            serde_json::json!({
                "state": "notRun",
                "algorithm": SOFT_BINDING_ALG,
                "inManifest": false,
                "notRunReason": "unsupportedFormat",
            })
        );
        let back: WatermarkCheck = serde_json::from_value(v).unwrap();
        assert_eq!(back, c);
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
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("samples/camera-photo.jpg"),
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
            res.psnr.is_some_and(|db| db > LOW_PSNR_DB),
            "{:?}",
            res.psnr
        );
        assert!(!res.low_psnr && !res.centre_only);
        assert_eq!(res.message, "Watermark added.");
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

        // Verify's match, with the manifest as the pipeline reads it from the
        // signed file: in the credentials and in the register.
        let chain = crate::c2pa::read_manifest_chain(&signed, false)
            .unwrap()
            .expect("signed file has credentials");
        let verify = |db: &Database| {
            check_mark(sidecar.trustmark_read(&signed), Some(&chain.active), |h| {
                db.get_watermark_entry(h).unwrap()
            })
        };
        let c = verify(&db);
        assert_eq!(c.state, WatermarkState::Matched, "{c:?}");
        assert!(c.in_manifest);
        assert_eq!(c.mark_id.as_deref(), Some(res.mark_id.as_str()));
        let link = c.register.expect("register link");
        assert_eq!(link.file_name, "photo_wm.jpg");
        assert!(link.has_credentials && link.signed_at.is_some());
        // The unmarked original has no mark.
        let original_check = check_mark(sidecar.trustmark_read(&photo), None, |h| {
            db.get_watermark_entry(h).unwrap()
        });
        assert_eq!(original_check.state, WatermarkState::NoMark);

        // A file that already has credentials is refused.
        db.insert_asset(&row("a2", &signed)).unwrap();
        let err = watermark_asset(&db, &sidecar, "a2").unwrap_err();
        assert!(
            format!("{err:?}").contains("Content Credentials"),
            "{err:?}"
        );

        // Deleting the asset keeps the register entry, so the match stays.
        db.delete_asset("a1").unwrap();
        let c = verify(&db);
        assert_eq!(c.state, WatermarkState::Matched);
        assert_eq!(c.register.unwrap().file_name, "photo_wm.jpg");
    }
}
