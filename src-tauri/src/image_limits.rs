// SPDX-License-Identifier: AGPL-3.0-or-later

//! The size an image may have before Jura Trace refuses to open it.
//!
//! One function, three callers: the Check pipeline (which the app, the
//! local API and the command line all share), the import into Protect and
//! the on-demand checks. Only the file header is read, so a file that
//! claims to be 50,000 by 50,000 pixels is refused without decoding it.
//!
//! The total is Pillow's own limit (twice `Image.MAX_IMAGE_PIXELS`), above
//! which the analysis engine already fails. A file whose header cannot be
//! read is not refused here: it goes on exactly as before.

use std::path::Path;

/// Longest side, in pixels. Over this, an image is refused.
pub const MAX_SIDE_PX: u32 = 20_000;

/// Largest total, in pixels (width times height). Over this, an image is
/// refused.
pub const MAX_PIXELS: u64 = 178_956_970;

/// The refusal for an image of this size, or `None` when it is within the
/// limits.
pub fn refusal_for_size(width: u32, height: u32) -> Option<String> {
    let pixels = u64::from(width) * u64::from(height);
    let over_side = width > MAX_SIDE_PX || height > MAX_SIDE_PX;
    if !over_side && pixels <= MAX_PIXELS {
        return None;
    }
    let megapixels = pixels as f64 / 1_000_000.0;
    let size = if megapixels < 10.0 {
        format!("{megapixels:.1}")
    } else {
        format!("{megapixels:.0}")
    };
    let mut message = format!(
        "This image is too large to check ({width} \u{d7} {height}, {size} megapixels). \
         Jura Trace checks images up to 179 megapixels"
    );
    if over_side && pixels <= MAX_PIXELS {
        message.push_str(" and 20,000 pixels on a side");
    }
    message.push('.');
    Some(message)
}

/// The short reason an image of this size is skipped in a batch, in plain
/// words, or `None` when it is within the limits. The side limit is named
/// first because it is the plainer of the two to act on.
pub fn skip_reason_for_size(width: u32, height: u32) -> Option<String> {
    let pixels = u64::from(width) * u64::from(height);
    if width > MAX_SIDE_PX || height > MAX_SIDE_PX {
        Some("Too large to check: over 20,000 pixels on one side".to_string())
    } else if pixels > MAX_PIXELS {
        Some("Too large to check: over 179 megapixels in total".to_string())
    } else {
        None
    }
}

/// The skip reason for the image at `path`, read from its header alone.
/// `None` when it is within the limits or when the header cannot be read.
pub fn skip_reason_for_path(path: &Path) -> Option<String> {
    let (width, height) = crate::metadata::get_image_dimensions(path)?;
    skip_reason_for_size(width, height)
}

/// The refusal for the image at `path`, read from its header alone. `None`
/// when it is within the limits or when the header cannot be read.
pub fn refusal_for_path(path: &Path) -> Option<String> {
    let (width, height) = crate::metadata::get_image_dimensions(path)?;
    refusal_for_size(width, height)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn at_the_limit_nothing_is_refused() {
        assert_eq!(refusal_for_size(20_000, 8_947), None);
        assert_eq!(refusal_for_size(13_376, 13_378), None);
        assert_eq!(refusal_for_size(1, 1), None);
        assert_eq!(refusal_for_size(MAX_SIDE_PX, 1), None);
        assert_eq!(refusal_for_size(0, 0), None);
    }

    #[test]
    fn exactly_the_total_limit_is_allowed_and_one_over_is_refused() {
        // Twice Pillow's default limit of 89,478,485 pixels.
        assert_eq!(MAX_PIXELS, 2 * 89_478_485);
        let w = 14_000u32;
        let h = (MAX_PIXELS / u64::from(w)) as u32; // 12,782
        assert!(u64::from(w) * u64::from(h) <= MAX_PIXELS);
        assert_eq!(refusal_for_size(w, h), None);
        assert!(refusal_for_size(w, h + 1).is_some());
    }

    #[test]
    fn one_over_a_side_is_refused_even_when_the_total_is_small() {
        let msg = refusal_for_size(20_001, 100).expect("refused");
        assert!(
            msg.ends_with("up to 179 megapixels and 20,000 pixels on a side."),
            "{msg}"
        );
        assert!(refusal_for_size(100, 20_001).is_some());
    }

    #[test]
    fn the_message_names_the_size_and_the_limit() {
        assert_eq!(
            refusal_for_size(50_000, 50_000).as_deref(),
            Some(
                "This image is too large to check (50000 \u{d7} 50000, 2500 megapixels). \
                 Jura Trace checks images up to 179 megapixels."
            )
        );
        // Wider than the side limit, but small: one decimal below ten.
        assert_eq!(
            refusal_for_size(25_000, 100).as_deref(),
            Some(
                "This image is too large to check (25000 \u{d7} 100, 2.5 megapixels). \
                 Jura Trace checks images up to 179 megapixels and 20,000 pixels on a side."
            )
        );
    }

    #[test]
    fn the_message_follows_the_copy_rules() {
        let msg = refusal_for_size(50_000, 50_000).unwrap().to_lowercase();
        for banned in [
            "verif",
            "prove",
            "guarantee",
            "authentic",
            "fake",
            "\u{2014}",
            " - ",
        ] {
            assert!(!msg.contains(banned), "{msg}");
        }
    }

    #[test]
    fn skip_reasons_name_the_limit_in_plain_words() {
        assert_eq!(skip_reason_for_size(20_000, 8_947), None);
        assert_eq!(
            skip_reason_for_size(20_001, 100).as_deref(),
            Some("Too large to check: over 20,000 pixels on one side")
        );
        assert_eq!(
            skip_reason_for_size(50_000, 50_000).as_deref(),
            Some("Too large to check: over 20,000 pixels on one side")
        );
        assert_eq!(
            skip_reason_for_size(19_000, 19_000).as_deref(),
            Some("Too large to check: over 179 megapixels in total")
        );
        for reason in [
            skip_reason_for_size(20_001, 1).unwrap(),
            skip_reason_for_size(19_000, 19_000).unwrap(),
        ] {
            let lower = reason.to_lowercase();
            for banned in ["verif", "prove", "authentic", "fake", "\u{2014}", " - "] {
                assert!(!lower.contains(banned), "{reason}");
            }
        }
    }

    /// An IHDR-only PNG whose header claims `w` by `h`. Nothing follows the
    /// header, so any attempt to decode it would fail.
    pub(crate) fn write_header_only_png(path: &Path, w: u32, h: u32) {
        fn crc32(data: &[u8]) -> u32 {
            let mut crc = 0xFFFF_FFFFu32;
            for &b in data {
                crc ^= u32::from(b);
                for _ in 0..8 {
                    crc = if crc & 1 != 0 {
                        (crc >> 1) ^ 0xEDB8_8320
                    } else {
                        crc >> 1
                    };
                }
            }
            !crc
        }
        let mut ihdr = Vec::new();
        ihdr.extend_from_slice(b"IHDR");
        ihdr.extend_from_slice(&w.to_be_bytes());
        ihdr.extend_from_slice(&h.to_be_bytes());
        ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
        let mut bytes = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
        bytes.extend_from_slice(&13u32.to_be_bytes());
        bytes.extend_from_slice(&ihdr);
        bytes.extend_from_slice(&crc32(&ihdr).to_be_bytes());
        // An empty IDAT chunk: the PNG reader stops at the start of the pixel
        // data, which is as far as a header read goes.
        bytes.extend_from_slice(&0u32.to_be_bytes());
        bytes.extend_from_slice(b"IDAT");
        bytes.extend_from_slice(&crc32(b"IDAT").to_be_bytes());
        std::fs::write(path, bytes).unwrap();
    }

    #[test]
    fn a_crafted_header_is_refused_without_decoding() {
        let dir = tempfile::tempdir().unwrap();
        let png = dir.path().join("bomb.png");
        write_header_only_png(&png, 50_000, 50_000);
        let msg = refusal_for_path(&png).expect("refused from the header alone");
        assert!(msg.contains("50000 \u{d7} 50000"), "{msg}");
    }

    #[test]
    fn a_header_that_cannot_be_read_falls_through() {
        let dir = tempfile::tempdir().unwrap();
        let junk = dir.path().join("junk.png");
        std::fs::write(&junk, b"not an image at all, just text").unwrap();
        assert_eq!(refusal_for_path(&junk), None);
        assert_eq!(refusal_for_path(&dir.path().join("missing.png")), None);
    }

    #[test]
    fn a_normal_image_is_not_refused() {
        let dir = tempfile::tempdir().unwrap();
        let png = dir.path().join("ok.png");
        image::RgbImage::new(64, 48).save(&png).unwrap();
        assert_eq!(refusal_for_path(&png), None);
    }
}
