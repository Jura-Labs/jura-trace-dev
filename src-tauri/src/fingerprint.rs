// SPDX-License-Identifier: AGPL-3.0-or-later

//! Perceptual fingerprinting — compute and compare image hashes.
//!
//! Supports three hash algorithms: aHash (average), dHash (difference),
//! and pHash (perceptual, via DoubleGradient). All hashes are 64-bit
//! values stored as 16-character hex strings.
//!
//! ## Triangle-filter migration note (introduced 2026-05-27)
//!
//! Hash values computed after this change are **not** comparable to those
//! computed before it. The resize filter was changed from the default
//! `Lanczos3` to `Triangle` for performance: Lanczos3 is a high-quality
//! 6-tap kernel that is expensive to evaluate; Triangle is a 2-tap bilinear
//! filter that is roughly 3× faster on the small resize targets used here
//! (8×8 and 9×9 pixels). The forensic accuracy difference is negligible
//! at these scales because both filters are working far below their
//! intended detail range.
//!
//! Existing `fingerprints` rows in the database were computed with
//! `Lanczos3`. New rows use `Triangle`. Hamming-distance comparisons
//! across the migration boundary will produce unreliable results.
//! See the migration recommendation in the `CHANGELOG.md` entry for v0.9.0.
//!
//! **Migration recommendation**: run `DELETE FROM fingerprints;` once
//! after upgrading, then re-trigger fingerprinting for all existing assets
//! via the "Re-fingerprint library" action in Settings (JTV-backlog).
//! The asset records themselves are unaffected; only the perceptual hash
//! rows must be regenerated.

use image::imageops::FilterType;
use image::DynamicImage;
use image_hasher::{HashAlg, HasherConfig};
use serde::{Deserialize, Serialize};
use std::path::Path;

// ===== Types =====

/// Supported perceptual hash algorithms.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(clippy::enum_variant_names)] // aHash/dHash/pHash are established algorithm names
pub enum HashAlgorithm {
    AHash,
    DHash,
    PHash,
}

impl HashAlgorithm {
    /// Database label for the hash_type column.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::AHash => "ahash",
            Self::DHash => "dhash",
            Self::PHash => "phash",
        }
    }
}

/// Result of computing a single perceptual hash.
#[derive(Debug, Clone)]
pub struct HashResult {
    pub algorithm: HashAlgorithm,
    pub hash_hex: String,
}

/// A fingerprint record serialised to the frontend.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Fingerprint {
    pub fingerprint_id: String,
    pub asset_id: String,
    pub hash_type: String,
    pub hash_value: String,
    pub created_at: String,
}

/// A match result from similarity search.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SimilarAsset {
    pub asset_id: String,
    pub file_name: String,
    pub hash_type: String,
    pub distance: u32,
    pub similarity: f64,
}

// ===== Hashing =====

/// Resize filter used for all perceptual hash computations.
///
/// `Triangle` (bilinear) is chosen over the previous `Lanczos3` default for
/// performance: the hash resize targets are 8×8 and 9×9 pixels, so the
/// quality advantage of Lanczos3 is negligible while Triangle is ~3× faster.
///
/// **Incompatibility**: changing this constant invalidates all existing hash
/// values stored in the `fingerprints` table. See the module-level doc comment
/// for the migration procedure.
const HASH_RESIZE_FILTER: FilterType = FilterType::Triangle;

/// Compute all three perceptual hashes for a pre-decoded [`DynamicImage`].
///
/// The image is decoded once by the caller and reused across all three
/// algorithm passes, avoiding redundant file I/O and decode work.
/// Returns an empty Vec only when image data is genuinely unprocessable
/// (the caller is responsible for handling the open/decode step).
pub fn compute_hashes_from_image(img: &DynamicImage) -> Vec<HashResult> {
    let configs = [
        (HashAlgorithm::AHash, HashAlg::Mean),
        (HashAlgorithm::DHash, HashAlg::Gradient),
        (HashAlgorithm::PHash, HashAlg::DoubleGradient),
    ];

    configs
        .iter()
        .map(|(algo, hash_alg)| {
            let hasher = HasherConfig::new()
                .hash_alg(*hash_alg)
                .hash_size(8, 8)
                .resize_filter(HASH_RESIZE_FILTER)
                .to_hasher();
            let hash = hasher.hash_image(img);
            let raw_hex: String = hash.as_bytes().iter().map(|b| format!("{b:02x}")).collect();
            // Zero-pad to 16 chars (64 bits) for consistent Hamming distance
            let hash_hex = format!("{raw_hex:0>16}");
            HashResult {
                algorithm: *algo,
                hash_hex,
            }
        })
        .collect()
}

/// Compute all three perceptual hashes for an image file.
///
/// Opens and decodes the file once, then delegates to
/// [`compute_hashes_from_image`] so the decoded image is reused across all
/// three algorithm passes. Returns an empty Vec if the image cannot be decoded
/// (SVG, corrupt, etc.).
pub fn compute_hashes(path: &Path) -> Vec<HashResult> {
    let img = match image::open(path) {
        Ok(img) => img,
        Err(e) => {
            log::warn!("Cannot compute hashes for {}: {e}", path.display());
            return vec![];
        }
    };
    compute_hashes_from_image(&img)
}

/// Compute only a pHash for a file on disk.
///
/// Lighter than `compute_hashes` when only the pHash is needed. Still
/// requires a full image decode but skips the aHash and dHash computations.
pub fn compute_phash(path: &Path) -> Option<String> {
    let img = match image::open(path) {
        Ok(img) => img,
        Err(e) => {
            log::warn!("Cannot compute pHash for {}: {e}", path.display());
            return None;
        }
    };
    Some(compute_phash_from_image(&img))
}

/// Compute a pHash (`DoubleGradient`, 8×8, the configuration of
/// `compute_hashes`) from an image that is already decoded, as a
/// 16-character zero-padded hex string. Used by the embedded-preview check
/// in the verify pipeline, which decodes the main image once.
pub fn compute_phash_from_image(img: &image::DynamicImage) -> String {
    let hasher = HasherConfig::new()
        .hash_alg(HashAlg::DoubleGradient)
        .hash_size(8, 8)
        .resize_filter(HASH_RESIZE_FILTER)
        .to_hasher();
    let hash = hasher.hash_image(img);
    let raw_hex: String = hash.as_bytes().iter().map(|b| format!("{b:02x}")).collect();
    format!("{raw_hex:0>16}")
}

// ===== Comparison =====

/// Compute the Hamming distance between two hex-encoded 64-bit hashes.
///
/// Lower distance = more similar. Identical images return 0.
/// Maximum distance is 64 (every bit differs).
pub fn hamming_distance(hash_a: &str, hash_b: &str) -> Result<u32, String> {
    let a =
        u64::from_str_radix(hash_a, 16).map_err(|e| format!("Invalid hex hash '{hash_a}': {e}"))?;
    let b =
        u64::from_str_radix(hash_b, 16).map_err(|e| format!("Invalid hex hash '{hash_b}': {e}"))?;
    Ok((a ^ b).count_ones())
}

/// Check if a content type supports perceptual fingerprinting.
pub fn supports_fingerprinting(content_type: &str) -> bool {
    content_type == "image"
}

/// Formats the `image` crate does not read. The Analysis Engine decodes
/// them to PNG for fingerprinting (v1.3.0).
pub fn needs_engine_decode(mime_type: &str) -> bool {
    matches!(mime_type, "image/heic" | "image/heif" | "image/avif")
}

/// The Analysis Engine's decoder: PNG bytes for a picture, or `None` when
/// the engine is not running.
pub type EngineDecode<'a> = Option<&'a dyn Fn(&Path) -> Result<Vec<u8>, String>>;

/// Why a picture could not be opened for fingerprinting.
#[derive(Debug, PartialEq, Eq)]
pub enum OpenError {
    /// A HEIC or AVIF picture and the Analysis Engine is not running yet.
    /// Not a failure: the picture is fingerprinted once the engine is up.
    EngineNotRunning,
    /// The picture could not be read.
    Failed(String),
}

/// Open a picture for fingerprinting. JPEG, PNG, TIFF, WebP and BMP are read
/// here; HEIC and AVIF are sent to the Analysis Engine through `decode`,
/// which returns PNG bytes, or is `None` when the engine is not running. The
/// fingerprints are then made from the same pixels as for any other copy.
pub fn open_for_fingerprint(
    path: &Path,
    mime_type: &str,
    decode: EngineDecode<'_>,
) -> Result<DynamicImage, OpenError> {
    if !needs_engine_decode(mime_type) {
        return image::open(path).map_err(|e| OpenError::Failed(e.to_string()));
    }
    let decode = decode.ok_or(OpenError::EngineNotRunning)?;
    let png = decode(path).map_err(OpenError::Failed)?;
    image::load_from_memory_with_format(&png, image::ImageFormat::Png)
        .map_err(|e| OpenError::Failed(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    // ── Hamming distance ────────────────────────────────────────────

    #[test]
    fn hamming_distance_identical() {
        assert_eq!(
            hamming_distance("0000000000000000", "0000000000000000").unwrap(),
            0
        );
        assert_eq!(
            hamming_distance("ffffffffffffffff", "ffffffffffffffff").unwrap(),
            0
        );
    }

    #[test]
    fn hamming_distance_one_bit() {
        assert_eq!(
            hamming_distance("0000000000000000", "0000000000000001").unwrap(),
            1
        );
    }

    #[test]
    fn hamming_distance_max() {
        assert_eq!(
            hamming_distance("0000000000000000", "ffffffffffffffff").unwrap(),
            64
        );
    }

    #[test]
    fn hamming_distance_invalid_hex() {
        assert!(hamming_distance("zzzzzzzzzzzzzzzz", "0000000000000000").is_err());
    }

    // ── Supports fingerprinting ─────────────────────────────────────

    #[test]
    fn supports_image() {
        assert!(supports_fingerprinting("image"));
    }

    #[test]
    fn rejects_non_image_types() {
        assert!(!supports_fingerprinting("document"));
        assert!(!supports_fingerprinting("video"));
        assert!(!supports_fingerprinting("audio"));
        assert!(!supports_fingerprinting("unknown"));
        assert!(!supports_fingerprinting("unknown"));
    }

    // ── Algorithm metadata ──────────────────────────────────────────

    #[test]
    fn algorithm_labels() {
        assert_eq!(HashAlgorithm::AHash.as_str(), "ahash");
        assert_eq!(HashAlgorithm::DHash.as_str(), "dhash");
        assert_eq!(HashAlgorithm::PHash.as_str(), "phash");
    }

    #[test]
    fn three_algorithm_variants() {
        let algos = [
            HashAlgorithm::AHash,
            HashAlgorithm::DHash,
            HashAlgorithm::PHash,
        ];
        assert_eq!(algos.len(), 3);
    }

    // ── Hash computation ────────────────────────────────────────────

    #[test]
    fn compute_hashes_missing_file() {
        let result = compute_hashes(Path::new("/nonexistent/image.jpg"));
        assert!(result.is_empty());
    }

    #[test]
    fn compute_hashes_valid_image() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.png");
        let img = image::RgbImage::from_fn(64, 64, |x, y| {
            image::Rgb([(x * 4) as u8, (y * 4) as u8, 128])
        });
        img.save(&path).unwrap();

        let hashes = compute_hashes(&path);
        assert_eq!(hashes.len(), 3);
        for h in &hashes {
            assert_eq!(
                h.hash_hex.len(),
                16,
                "Expected 16 hex chars, got {}",
                h.hash_hex.len()
            );
            assert!(
                u64::from_str_radix(&h.hash_hex, 16).is_ok(),
                "Invalid hex: {}",
                h.hash_hex
            );
        }
    }

    #[test]
    fn same_image_produces_identical_hashes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.png");
        let img = image::RgbImage::from_fn(64, 64, |x, y| {
            image::Rgb([(x * 4) as u8, (y * 4) as u8, 128])
        });
        img.save(&path).unwrap();

        let h1 = compute_hashes(&path);
        let h2 = compute_hashes(&path);
        for (a, b) in h1.iter().zip(h2.iter()) {
            assert_eq!(a.hash_hex, b.hash_hex);
        }
    }

    // ── open_for_fingerprint (v1.3.0) ───────────────────────────────

    #[test]
    fn engine_decode_formats() {
        for m in ["image/heic", "image/heif", "image/avif"] {
            assert!(needs_engine_decode(m), "{m}");
        }
        for m in [
            "image/jpeg",
            "image/png",
            "image/tiff",
            "image/webp",
            "image/bmp",
        ] {
            assert!(!needs_engine_decode(m), "{m}");
        }
    }

    #[test]
    fn heic_waits_for_the_engine_and_then_matches_its_png() {
        let dir = tempfile::tempdir().unwrap();
        let png_path = dir.path().join("p.png");
        let img = image::RgbImage::from_fn(96, 64, |x, y| {
            image::Rgb([(x * 2) as u8, (y * 3) as u8, (x ^ y) as u8])
        });
        img.save(&png_path).unwrap();
        let heic = dir.path().join("p.heic");
        std::fs::write(&heic, b"stand-in bytes; the engine is faked below").unwrap();

        // No engine: waiting, not a failure.
        assert_eq!(
            open_for_fingerprint(&heic, "image/heic", None).err(),
            Some(OpenError::EngineNotRunning)
        );

        // The engine returns the PNG; the hashes match the PNG's own.
        let png_bytes = std::fs::read(&png_path).unwrap();
        let decode = move |_: &Path| -> Result<Vec<u8>, String> { Ok(png_bytes.clone()) };
        let opened = open_for_fingerprint(&heic, "image/heic", Some(&decode)).unwrap();
        let a: Vec<String> = compute_hashes_from_image(&opened)
            .into_iter()
            .map(|h| h.hash_hex)
            .collect();
        let b: Vec<String> = compute_hashes(&png_path)
            .into_iter()
            .map(|h| h.hash_hex)
            .collect();
        assert!(!a.is_empty());
        assert_eq!(a, b);

        // An engine error is a failure.
        let refuse = |_: &Path| -> Result<Vec<u8>, String> { Err("415".into()) };
        assert_eq!(
            open_for_fingerprint(&heic, "image/avif", Some(&refuse)).err(),
            Some(OpenError::Failed("415".into()))
        );
    }

    // ── compute_phash_from_image ─────────────────────────────────────

    #[test]
    fn phash_from_bytes_valid_png() {
        // Build a small PNG in-memory and encode it to bytes.
        let img = image::RgbImage::from_fn(32, 32, |x, y| {
            image::Rgb([(x * 8) as u8, (y * 8) as u8, 64])
        });
        let mut buf = Vec::new();
        img.write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png)
            .unwrap();

        let h = compute_phash_from_image(&image::load_from_memory(&buf).unwrap());
        assert_eq!(h.len(), 16, "Expected 16 hex chars, got {}", h.len());
        assert!(
            u64::from_str_radix(&h, 16).is_ok(),
            "Hash is not valid hex: {h}"
        );
    }

    #[test]
    fn phash_from_bytes_deterministic() {
        let img = image::RgbImage::from_fn(32, 32, |x, y| {
            image::Rgb([(x * 8) as u8, (y * 8) as u8, 64])
        });
        let mut buf = Vec::new();
        img.write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png)
            .unwrap();

        let decoded = image::load_from_memory(&buf).unwrap();
        let h1 = compute_phash_from_image(&decoded);
        let h2 = compute_phash_from_image(&decoded);
        assert_eq!(h1, h2, "Same bytes must produce the same hash");
    }

    #[test]
    fn phash_from_bytes_matches_file_phash() {
        // Hash from file path and from in-memory bytes must agree.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("thumb.png");
        let img = image::RgbImage::from_fn(64, 64, |x, y| {
            image::Rgb([(x * 4) as u8, (y * 4) as u8, 200])
        });
        img.save(&path).unwrap();

        let file_hashes = compute_hashes(&path);
        let phash_from_file = file_hashes
            .iter()
            .find(|h| h.algorithm == HashAlgorithm::PHash)
            .map(|h| h.hash_hex.clone())
            .unwrap();

        let bytes = std::fs::read(&path).unwrap();
        let phash_from_bytes = compute_phash_from_image(&image::load_from_memory(&bytes).unwrap());

        assert_eq!(
            phash_from_file, phash_from_bytes,
            "pHash from file and from bytes must match"
        );
    }
}
