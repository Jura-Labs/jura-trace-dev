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
//! Nothing here reports a watermark as found. A read gives a candidate;
//! matching it against the credentials or the register is phase 4.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The C2PA soft-binding algorithm name for the mark.
pub const SOFT_BINDING_ALG: &str = "com.adobe.trustmark.Q";

/// The shortest side an image needs before it is marked. The model works on
/// a 256 x 256 view; upstream TrustMark gives about 150 px as its floor.
pub const MIN_SIDE_PX: u32 = 256;

/// Bits of data a TrustMark-Q BCH_5 packet carries.
pub const MARK_ID_BITS: u32 = 61;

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
    #[allow(dead_code)] // used by the phase 4 match
    pub fn from_bits(bits: &str) -> Option<Self> {
        if bits.len() != MARK_ID_BITS as usize || !bits.bytes().all(|b| b == b'0' || b == b'1') {
            return None;
        }
        u64::from_str_radix(bits, 2).ok().map(MarkId)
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
    fn random_ids_differ() {
        let a: std::collections::HashSet<_> = (0..1000).map(|_| MarkId::random()).collect();
        assert_eq!(a.len(), 1000);
    }
}
