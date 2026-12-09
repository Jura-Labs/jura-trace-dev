//! The copy of an image that reverse image search sends (B3, v1.3.0).
//!
//! Reverse image search never sends the file as it is on disk. It sends a
//! copy with these removed:
//!
//! * location and camera serial numbers, blanked by
//!   [`crate::sign_privacy::scrub`] (EXIF GPS, body and lens serial numbers,
//!   owner name, maker note, and the matching XMP);
//! * Content Credentials: the C2PA manifest store in JPEG APP11 (JUMBF)
//!   segments, the PNG `caBX` chunk and the WebP `C2PA` chunk;
//! * in PNG, XMP or EXIF kept in a compressed or "Raw profile" text chunk,
//!   which `scrub` cannot read, is dropped whole.
//!
//! Removal is lossless. Segments and chunks are cut out or overwritten;
//! the compressed picture data is copied byte for byte and never decoded
//! or re-encoded. Capture time, camera make and model and the colour
//! profile stay.
//!
//! The copy is checked before it is returned: the walkers must reach the
//! start of the picture data (JPEG), `IEND` (PNG) or the end of the RIFF
//! container (WebP), and the c2pa crate must find no manifest store left.
//! Anything else is an error, and the caller sends nothing.

use crate::sign_privacy;

/// The bytes to send and whether anything was removed from them.
#[derive(Debug)]
pub struct SendCopy {
    pub bytes: Vec<u8>,
    /// True when location, a camera serial number, Content Credentials or
    /// a metadata chunk were present and are not in `bytes`.
    pub metadata_removed: bool,
}

/// Why a copy could not be made. Detail for the log only.
#[derive(Debug, PartialEq, Eq)]
pub struct StripError(pub String);

impl std::fmt::Display for StripError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

fn fail(msg: impl Into<String>) -> StripError {
    StripError(msg.into())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Format {
    Jpeg,
    Png,
    Webp,
    Tiff,
    Gif,
    Bmp,
    Ico,
}

impl Format {
    fn of(b: &[u8]) -> Option<Self> {
        if b.starts_with(&[0xFF, 0xD8]) {
            Some(Self::Jpeg)
        } else if b.starts_with(PNG_SIGNATURE) {
            Some(Self::Png)
        } else if b.len() >= 12 && &b[0..4] == b"RIFF" && &b[8..12] == b"WEBP" {
            Some(Self::Webp)
        } else if b.starts_with(b"II*\0") || b.starts_with(b"MM\0*") {
            Some(Self::Tiff)
        } else if b.starts_with(b"GIF87a") || b.starts_with(b"GIF89a") {
            Some(Self::Gif)
        } else if b.starts_with(b"BM") {
            Some(Self::Bmp)
        } else if b.starts_with(&[0, 0, 1, 0]) {
            Some(Self::Ico)
        } else {
            None
        }
    }

    /// The asset type the c2pa crate reads, or `None` when it reads no
    /// manifest from this format.
    fn c2pa_type(self) -> Option<&'static str> {
        match self {
            Self::Jpeg => Some("image/jpeg"),
            Self::Png => Some("image/png"),
            Self::Webp => Some("image/webp"),
            Self::Tiff => Some("image/tiff"),
            Self::Gif => Some("image/gif"),
            Self::Bmp | Self::Ico => None,
        }
    }
}

const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

/// Make the copy to send. Never returns the original bytes unchecked.
pub fn prepare(original: &[u8]) -> Result<SendCopy, StripError> {
    let format = Format::of(original).ok_or_else(|| fail("format not recognised"))?;
    let (mut bytes, cut) = match format {
        Format::Jpeg => strip_jpeg_c2pa(original)?,
        Format::Png => strip_png_chunks(original)?,
        Format::Webp => strip_webp_c2pa(original)?,
        Format::Gif => {
            // `scrub` does not read GIF. A GIF that carries XMP may carry a
            // location, so it is refused rather than sent with it.
            if find(original, b"XMP DataXMP").is_some() {
                return Err(fail("GIF with XMP"));
            }
            (original.to_vec(), false)
        }
        Format::Tiff | Format::Bmp | Format::Ico => (original.to_vec(), false),
    };
    let scrubbed = sign_privacy::scrub(&mut bytes);
    if let Some(kind) = format.c2pa_type() {
        if manifest_store_present(kind, &bytes)? {
            return Err(fail("a manifest store is still in the copy"));
        }
    }
    // A second, independent reader: `scrub` skips what it cannot parse, so
    // the copy is read again and refused if anything it should have
    // blanked is still filled in.
    left_in_copy(&bytes, format)?;
    Ok(SendCopy {
        bytes,
        metadata_removed: cut || scrubbed.any(),
    })
}

/// Whether the c2pa crate finds a manifest store. "None found" and "format
/// not read" are the only answers taken as clean; any other error is
/// treated as a store that could not be removed.
fn manifest_store_present(kind: &str, bytes: &[u8]) -> Result<bool, StripError> {
    match c2pa::jumbf_io::load_jumbf_from_memory(kind, bytes) {
        Ok(store) => Ok(!store.is_empty()),
        Err(c2pa::Error::JumbfNotFound) | Err(c2pa::Error::UnsupportedType) => Ok(false),
        Err(e) => Err(fail(format!("manifest check failed: {e}"))),
    }
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

// ---------------------------------------------------------------- JPEG

/// Remove every APP11 segment that carries JUMBF (the `JP` common
/// identifier), up to the start of scan. Everything from the start of scan
/// on is copied unchanged. Fails when the segments before it cannot be
/// walked.
fn strip_jpeg_c2pa(b: &[u8]) -> Result<(Vec<u8>, bool), StripError> {
    let mut out = Vec::with_capacity(b.len());
    out.extend_from_slice(&b[..2]);
    let mut removed = false;
    let mut i = 2;
    loop {
        if i + 2 > b.len() {
            return Err(fail("JPEG ends before the picture data"));
        }
        if b[i] != 0xFF {
            return Err(fail("JPEG marker expected"));
        }
        let marker = b[i + 1];
        if marker == 0xFF {
            // Fill byte.
            out.push(0xFF);
            i += 1;
            continue;
        }
        if marker == 0x01 || (0xD0..=0xD7).contains(&marker) {
            out.extend_from_slice(&b[i..i + 2]);
            i += 2;
            continue;
        }
        if marker == 0xD9 {
            return Err(fail("JPEG ends before the picture data"));
        }
        if marker == 0xDA {
            let end = jpeg_image_end(b, i)?;
            out.extend_from_slice(&b[i..end]);
            // Anything after the end of the image (a motion photo's video,
            // another file) is not part of the picture and can carry its
            // own location, so it is not sent.
            return Ok((out, removed || end < b.len()));
        }
        if i + 4 > b.len() {
            return Err(fail("JPEG segment header cut short"));
        }
        let len = u16::from_be_bytes([b[i + 2], b[i + 3]]) as usize;
        let end = i + 2 + len;
        if len < 2 || end > b.len() {
            return Err(fail("JPEG segment runs past the end"));
        }
        if marker == 0xEB && b[i + 4..end].starts_with(b"JP") {
            removed = true;
        } else {
            out.extend_from_slice(&b[i..end]);
        }
        i = end;
    }
}

/// Where the JPEG image ends: just after the EOI marker, found by walking
/// the entropy-coded data (where 0xFF is always followed by 0x00 or a
/// restart marker) and the segments between progressive scans. A file with
/// no EOI ends at its last byte.
fn jpeg_image_end(b: &[u8], sos: usize) -> Result<usize, StripError> {
    let mut i = sos;
    loop {
        // `i` is at a marker with a length: SOS, or a table between scans.
        if i + 4 > b.len() {
            return Ok(b.len());
        }
        let len = u16::from_be_bytes([b[i + 2], b[i + 3]]) as usize;
        let seg_end = i + 2 + len;
        if len < 2 || seg_end > b.len() {
            return Err(fail("JPEG segment runs past the end"));
        }
        let is_sos = b[i + 1] == 0xDA;
        i = seg_end;
        if !is_sos {
            // A table segment: the next marker follows directly.
        } else {
            // Entropy-coded data until a real marker.
            loop {
                match b.get(i..i + 2) {
                    None => return Ok(b.len()),
                    Some([0xFF, 0x00]) => i += 2,
                    Some([0xFF, m]) if (0xD0..=0xD7).contains(m) || *m == 0xFF => i += 1,
                    Some([0xFF, _]) => break,
                    Some(_) => i += 1,
                }
            }
        }
        while b.get(i + 1) == Some(&0xFF) && b.get(i) == Some(&0xFF) {
            i += 1; // fill bytes
        }
        match b.get(i..i + 2) {
            Some([0xFF, 0xD9]) => return Ok(i + 2),
            Some([0xFF, _]) => {}
            _ => return Ok(b.len()),
        }
    }
}

/// Refuse the copy if, read again with kamadak-exif, it still has a GPS
/// value (other than the format version), a serial number or an owner
/// name; if it has EXIF that cannot be read; or if an XMP GPS property
/// still has a value.
fn left_in_copy(bytes: &[u8], format: Format) -> Result<(), StripError> {
    use exif::{Context, In, Tag, Value};
    // kamadak-exif reads these four; for the others it reports an unknown
    // format, which says nothing about what the file holds.
    let exif_read = matches!(
        format,
        Format::Jpeg | Format::Png | Format::Webp | Format::Tiff
    );
    let read = if exif_read {
        exif::Reader::new().read_from_container(&mut std::io::Cursor::new(bytes))
    } else {
        Err(exif::Error::NotFound("not read"))
    };
    match read {
        Err(exif::Error::NotFound(_)) => {}
        Err(_) => return Err(fail("EXIF in the copy could not be read")),
        Ok(ex) => {
            let filled = |v: &Value| match v {
                Value::Ascii(parts) => parts.iter().any(|p| p.iter().any(|&c| c != 0 && c != b' ')),
                Value::Undefined(d, _) | Value::Byte(d) => d.iter().any(|&c| c != 0),
                Value::Rational(r) => r.iter().any(|x| x.num != 0),
                Value::SRational(r) => r.iter().any(|x| x.num != 0),
                Value::Short(v) => v.iter().any(|&x| x != 0),
                Value::Long(v) => v.iter().any(|&x| x != 0),
                _ => true,
            };
            for f in ex.fields() {
                let gps = f.tag.context() == Context::Gps && f.tag != Tag::GPSVersionID;
                let person = matches!(
                    f.tag,
                    Tag::BodySerialNumber | Tag::LensSerialNumber | Tag::CameraOwnerName
                );
                if (gps || person) && f.ifd_num == In::PRIMARY && filled(&f.value) {
                    return Err(fail("a location or serial number is still in the copy"));
                }
            }
        }
    }
    for name in [&b"GPSLatitude"[..], b"GPSLongitude"] {
        let mut from = 0;
        while let Some(at) = find(&bytes[from..], name) {
            let after = from + at + name.len();
            let rest = &bytes[after..bytes.len().min(after + 4)];
            let value = match rest {
                [b'=', b'"', c, ..] | [b'=', b'\'', c, ..] => Some(*c),
                [b'>', c, ..] => Some(*c),
                _ => None,
            };
            if value.is_some_and(|c| !c.is_ascii_whitespace() && !b"\"'<".contains(&c)) {
                return Err(fail("an XMP location is still in the copy"));
            }
            from = after;
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- PNG

/// Whether a PNG chunk is dropped from the copy: the C2PA `caBX` chunk,
/// XMP kept compressed, and EXIF or XMP in an ImageMagick "Raw profile"
/// text chunk. `scrub` reads only `eXIf` and uncompressed XMP `iTXt`.
fn png_chunk_dropped(kind: &[u8], data: &[u8]) -> bool {
    const XMP_KEY: &[u8] = b"XML:com.adobe.xmp\0";
    if kind == b"caBX" {
        return true;
    }
    if kind == b"iTXt" && data.starts_with(XMP_KEY) {
        // Compression flag set: `scrub` cannot read it.
        return data.get(XMP_KEY.len()).is_some_and(|&c| c != 0);
    }
    if matches!(kind, b"tEXt" | b"zTXt" | b"iTXt") {
        let key = data.split(|&c| c == 0).next().unwrap_or(&[]);
        let key = String::from_utf8_lossy(key).to_ascii_lowercase();
        return key.starts_with("raw profile type")
            && !key.ends_with("icc")
            && !key.ends_with("icm");
    }
    false
}

/// Copy a PNG without the chunks [`png_chunk_dropped`] names. Fails unless
/// the walk reaches `IEND`; anything after `IEND` is copied unchanged.
fn strip_png_chunks(b: &[u8]) -> Result<(Vec<u8>, bool), StripError> {
    let mut out = Vec::with_capacity(b.len());
    out.extend_from_slice(PNG_SIGNATURE);
    let mut removed = false;
    let mut i = PNG_SIGNATURE.len();
    loop {
        if i + 12 > b.len() {
            return Err(fail("PNG ends before IEND"));
        }
        let len = u32::from_be_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]) as usize;
        let data_start = i + 8;
        let end = data_start
            .checked_add(len)
            .and_then(|e| e.checked_add(4))
            .filter(|&e| e <= b.len())
            .ok_or_else(|| fail("PNG chunk runs past the end"))?;
        let kind = &b[i + 4..i + 8];
        if png_chunk_dropped(kind, &b[data_start..end - 4]) {
            removed = true;
        } else {
            out.extend_from_slice(&b[i..end]);
        }
        if kind == b"IEND" {
            // Nothing after IEND is sent (see `jpeg_image_end`).
            return Ok((out, removed || end < b.len()));
        }
        i = end;
    }
}

// ---------------------------------------------------------------- WebP

/// Copy a WebP without its `C2PA` chunks, and lower the RIFF size by the
/// bytes removed. Fails unless the chunks fill the RIFF container exactly.
fn strip_webp_c2pa(b: &[u8]) -> Result<(Vec<u8>, bool), StripError> {
    let riff_size = u32::from_le_bytes([b[4], b[5], b[6], b[7]]) as usize;
    let riff_end = riff_size
        .checked_add(8)
        .filter(|&e| e <= b.len() && e >= 12)
        .ok_or_else(|| fail("RIFF size runs past the end"))?;
    let mut out = Vec::with_capacity(b.len());
    out.extend_from_slice(&b[..12]);
    let mut cut = 0usize;
    let mut i = 12;
    while i < riff_end {
        if i + 8 > riff_end {
            return Err(fail("WebP chunk header cut short"));
        }
        let size = u32::from_le_bytes([b[i + 4], b[i + 5], b[i + 6], b[i + 7]]) as usize;
        let end = (i + 8)
            .checked_add(size)
            .and_then(|e| e.checked_add(size & 1))
            .filter(|&e| e <= riff_end)
            .ok_or_else(|| fail("WebP chunk runs past the RIFF end"))?;
        if &b[i..i + 4] == b"C2PA" {
            cut += end - i;
        } else {
            out.extend_from_slice(&b[i..end]);
        }
        i = end;
    }
    let new_size = u32::try_from(riff_size - cut).map_err(|_| fail("RIFF size"))?;
    out[4..8].copy_from_slice(&new_size.to_le_bytes());
    // Nothing after the RIFF end is sent (see `jpeg_image_end`).
    Ok((out, cut > 0 || riff_end < b.len()))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::sign_privacy::tests::sample_tiff;

    /// A tiny manifest store: a JUMBF superbox labelled `c2pa`, with a
    /// padding box so it can be made larger than one APP11 segment.
    fn fake_store(pad: usize) -> Vec<u8> {
        let mut jumd = Vec::new();
        jumd.extend_from_slice(&[
            0x63, 0x32, 0x70, 0x61, 0x00, 0x11, 0x00, 0x10, 0x80, 0x00, 0x00, 0xAA, 0x00, 0x38,
            0x9B, 0x71,
        ]);
        jumd.push(0x03);
        jumd.extend_from_slice(b"c2pa\0");
        let mut desc = ((8 + jumd.len()) as u32).to_be_bytes().to_vec();
        desc.extend_from_slice(b"jumd");
        desc.extend_from_slice(&jumd);
        let mut free = ((8 + pad) as u32).to_be_bytes().to_vec();
        free.extend_from_slice(b"free");
        free.extend(std::iter::repeat_n(0x5A, pad));
        let mut store = ((8 + desc.len() + free.len()) as u32)
            .to_be_bytes()
            .to_vec();
        store.extend_from_slice(b"jumb");
        store.extend_from_slice(&desc);
        store.extend_from_slice(&free);
        store
    }

    fn pixels() -> image::RgbImage {
        image::RgbImage::from_fn(16, 12, |x, y| {
            image::Rgb([(x * 15) as u8, (y * 20) as u8, 90])
        })
    }

    fn encode(format: image::ImageFormat) -> Vec<u8> {
        let mut out = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgb8(pixels())
            .write_to(&mut out, format)
            .unwrap();
        out.into_inner()
    }

    pub(crate) fn has_gps_or_serial(b: &[u8]) -> bool {
        // sample_tiff's body serial and its GPS latitude rationals.
        let lat: Vec<u8> = (51u32..57).flat_map(|v| v.to_le_bytes()).collect();
        find(b, b"SN123456").is_some() || find(b, &lat).is_some()
    }

    /// JPEG with an EXIF APP1 (GPS and body serial) after SOI.
    fn jpeg_with_exif() -> Vec<u8> {
        let base = encode(image::ImageFormat::Jpeg);
        let mut payload = b"Exif\0\0".to_vec();
        payload.extend(sample_tiff());
        let mut out = base[..2].to_vec();
        out.extend_from_slice(&[0xFF, 0xE1]);
        out.extend_from_slice(&((payload.len() + 2) as u16).to_be_bytes());
        out.extend(payload);
        out.extend_from_slice(&base[2..]);
        out
    }

    fn png_chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
        let mut c = (data.len() as u32).to_be_bytes().to_vec();
        c.extend_from_slice(kind);
        c.extend_from_slice(data);
        let crc = crc32fast::hash(&c[4..]);
        c.extend_from_slice(&crc.to_be_bytes());
        c
    }

    /// PNG with an eXIf chunk (GPS and body serial) after IHDR.
    fn png_with_exif() -> Vec<u8> {
        let base = encode(image::ImageFormat::Png);
        let ihdr_end = 8 + 8 + 13 + 4;
        let mut out = base[..ihdr_end].to_vec();
        out.extend(png_chunk(b"eXIf", &sample_tiff()));
        out.extend_from_slice(&base[ihdr_end..]);
        out
    }

    /// WebP (VP8X, so an EXIF chunk is allowed) with GPS and body serial.
    fn webp_with_exif() -> Vec<u8> {
        let base = encode(image::ImageFormat::WebP);
        let chunk = |kind: &[u8], data: &[u8]| {
            let mut c = kind.to_vec();
            c.extend_from_slice(&(data.len() as u32).to_le_bytes());
            c.extend_from_slice(data);
            if data.len() % 2 == 1 {
                c.push(0);
            }
            c
        };
        let (w, h) = (16u32 - 1, 12u32 - 1);
        let mut vp8x = vec![0x08, 0, 0, 0]; // EXIF flag
        vp8x.extend_from_slice(&w.to_le_bytes()[..3]);
        vp8x.extend_from_slice(&h.to_le_bytes()[..3]);
        let mut body = b"WEBP".to_vec();
        body.extend(chunk(b"VP8X", &vp8x));
        body.extend_from_slice(&base[12..]);
        body.extend(chunk(b"EXIF", &sample_tiff()));
        let mut out = b"RIFF".to_vec();
        out.extend_from_slice(&(body.len() as u32).to_le_bytes());
        out.extend(body);
        out
    }

    fn with_store(kind: &str, b: &[u8], pad: usize) -> Vec<u8> {
        let signed = c2pa::jumbf_io::save_jumbf_to_memory(kind, b, &fake_store(pad)).unwrap();
        assert!(
            manifest_store_present(kind, &signed).unwrap(),
            "fixture carries a store"
        );
        signed
    }

    /// A JPEG with GPS, a body serial and a manifest store, for the
    /// search tests in `ris.rs`.
    pub(crate) fn signed_jpeg_with_gps() -> Vec<u8> {
        with_store("image/jpeg", &jpeg_with_exif(), 64)
    }

    pub(crate) fn has_manifest(b: &[u8]) -> bool {
        manifest_store_present("image/jpeg", b).unwrap()
    }

    pub(crate) fn decoded(b: &[u8]) -> Vec<u8> {
        image::load_from_memory(b).unwrap().to_rgba8().into_raw()
    }

    fn check_copy(kind: &str, original: &[u8]) {
        assert!(has_gps_or_serial(original), "fixture has GPS and a serial");
        let copy = prepare(original).unwrap();
        assert!(copy.metadata_removed);
        assert!(!has_gps_or_serial(&copy.bytes), "GPS or serial left");
        assert!(
            !manifest_store_present(kind, &copy.bytes).unwrap(),
            "C2PA left"
        );
        assert_eq!(find(&copy.bytes, b"c2pa\0"), None, "JUMBF label left");
        assert_eq!(decoded(&copy.bytes), decoded(original), "pixels changed");
    }

    #[test]
    fn jpeg_copy_loses_gps_serial_and_manifest_with_same_pixels() {
        check_copy(
            "image/jpeg",
            &with_store("image/jpeg", &jpeg_with_exif(), 64),
        );
    }

    #[test]
    fn jpeg_manifest_over_several_app11_segments_is_removed() {
        let signed = with_store("image/jpeg", &jpeg_with_exif(), 150_000);
        let segments = signed
            .windows(4)
            .filter(|w| w[..2] == [0xFF, 0xEB] && w[2..] != [0, 0]);
        assert!(segments.count() >= 3, "store spans several APP11 segments");
        check_copy("image/jpeg", &signed);
    }

    #[test]
    fn png_copy_loses_gps_serial_and_manifest_with_same_pixels() {
        let signed = with_store("image/png", &png_with_exif(), 64);
        assert!(find(&signed, b"caBX").is_some());
        check_copy("image/png", &signed);
        assert_eq!(find(&prepare(&signed).unwrap().bytes, b"caBX"), None);
    }

    #[test]
    fn webp_copy_loses_gps_serial_and_manifest_with_same_pixels() {
        let signed = with_store("image/webp", &webp_with_exif(), 65);
        assert!(find(&signed, b"C2PA").is_some());
        check_copy("image/webp", &signed);
        let copy = prepare(&signed).unwrap().bytes;
        assert_eq!(find(&copy, b"C2PA"), None);
        let riff = u32::from_le_bytes([copy[4], copy[5], copy[6], copy[7]]) as usize;
        assert_eq!(riff + 8, copy.len(), "RIFF size matches the copy");
    }

    #[test]
    fn clean_files_are_sent_unchanged_and_say_so() {
        for f in [
            image::ImageFormat::Jpeg,
            image::ImageFormat::Png,
            image::ImageFormat::WebP,
            image::ImageFormat::Tiff,
            image::ImageFormat::Gif,
            image::ImageFormat::Bmp,
            image::ImageFormat::Ico,
        ] {
            let b = encode(f);
            let copy = prepare(&b).unwrap_or_else(|e| panic!("{f:?}: {e}"));
            assert!(!copy.metadata_removed, "{f:?}");
            assert_eq!(copy.bytes, b, "{f:?}");
        }
    }

    #[test]
    fn png_compressed_xmp_and_raw_profiles_are_dropped() {
        let base = encode(image::ImageFormat::Png);
        let ihdr_end = 8 + 8 + 13 + 4;
        let mut b = base[..ihdr_end].to_vec();
        b.extend(png_chunk(b"iTXt", b"XML:com.adobe.xmp\0\x01\0\0\0x\x9c"));
        b.extend(png_chunk(b"zTXt", b"Raw profile type exif\0\0x\x9c"));
        b.extend(png_chunk(b"zTXt", b"Raw profile type icc\0\0x\x9c"));
        b.extend(png_chunk(b"tEXt", b"Title\0Harbour"));
        b.extend_from_slice(&base[ihdr_end..]);
        let copy = prepare(&b).unwrap();
        assert!(copy.metadata_removed);
        assert_eq!(find(&copy.bytes, b"XML:com.adobe.xmp"), None);
        assert_eq!(find(&copy.bytes, b"Raw profile type exif"), None);
        assert!(find(&copy.bytes, b"Raw profile type icc").is_some());
        assert!(find(&copy.bytes, b"Title\0Harbour").is_some());
        assert_eq!(decoded(&copy.bytes), decoded(&base));
    }

    #[test]
    fn nothing_after_the_end_of_the_image_is_sent() {
        let tail = b"ftypmp42 a motion photo video with its own GPS";
        for f in [
            image::ImageFormat::Jpeg,
            image::ImageFormat::Png,
            image::ImageFormat::WebP,
        ] {
            let clean = encode(f);
            let mut with_tail = clean.clone();
            with_tail.extend_from_slice(tail);
            let copy = prepare(&with_tail).unwrap();
            assert_eq!(copy.bytes, clean, "{f:?}");
            assert!(copy.metadata_removed, "{f:?}");
            assert_eq!(decoded(&copy.bytes), decoded(&with_tail), "{f:?}");
        }
    }

    #[test]
    fn jpeg_end_is_found_past_stuffed_bytes_and_restart_markers() {
        // SOI, SOS (len 8), entropy data with FF00 and FFD0, EOI, tail.
        let mut b = vec![0xFF, 0xD8, 0xFF, 0xDA, 0x00, 0x08, 1, 1, 0, 0, 0x3F, 0];
        b.extend_from_slice(&[0x12, 0xFF, 0x00, 0x34, 0xFF, 0xD0, 0x56, 0xFF, 0xD9]);
        let image_end = b.len();
        b.extend_from_slice(b"\xFF\xD9 trailing");
        assert_eq!(jpeg_image_end(&b, 2).unwrap(), image_end);
    }

    #[test]
    fn gps_that_scrub_could_not_blank_is_refused() {
        // A JPEG whose EXIF GPS sits where `scrub` does not look is caught
        // by the second reader. Simulated by skipping `scrub`: the check
        // runs on the untouched copy.
        let b = jpeg_with_exif();
        assert!(left_in_copy(&b, Format::Jpeg).is_err());
        let mut done = b.clone();
        crate::sign_privacy::scrub(&mut done);
        left_in_copy(&done, Format::Jpeg).unwrap();
    }

    #[test]
    fn unreadable_exif_is_refused() {
        // APP1 Exif header followed by a broken TIFF header.
        let base = encode(image::ImageFormat::Jpeg);
        let mut b = base[..2].to_vec();
        let body = b"Exif\0\0XX\0\x2A\0\0\0\x08";
        b.extend_from_slice(&[0xFF, 0xE1]);
        b.extend_from_slice(&((body.len() + 2) as u16).to_be_bytes());
        b.extend_from_slice(body);
        b.extend_from_slice(&base[2..]);
        assert!(prepare(&b).is_err());
    }

    #[test]
    fn an_xmp_location_left_in_place_is_refused() {
        let x = br#"<x:xmpmeta><rdf:Description exif:GPSLatitude="55,40.5N"/></x:xmpmeta>"#;
        assert!(left_in_copy(x, Format::Gif).is_err());
        let blanked = br#"<x:xmpmeta><rdf:Description exif:GPSLatitude="         "/></x:xmpmeta>"#;
        left_in_copy(blanked, Format::Gif).unwrap();
        let elem = b"<exif:GPSLongitude>12,34E</exif:GPSLongitude>";
        assert!(left_in_copy(elem, Format::Gif).is_err());
    }

    #[test]
    fn damaged_files_are_refused() {
        // JPEG cut inside its segments.
        let jpeg = jpeg_with_exif();
        assert!(prepare(&jpeg[..40]).is_err());
        // JPEG segment length past the end.
        let mut bad = jpeg.clone();
        bad[4..6].copy_from_slice(&0xFFF0u16.to_be_bytes());
        assert!(prepare(&bad).is_err());
        // PNG without IEND.
        let png = png_with_exif();
        assert!(prepare(&png[..png.len() - 12]).is_err());
        // WebP whose RIFF size runs past the end.
        let mut webp = webp_with_exif();
        webp[4..8].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(prepare(&webp).is_err());
        // WebP chunk running past the RIFF end.
        let mut webp = webp_with_exif();
        webp.extend_from_slice(b"JUNK");
        webp.extend_from_slice(&1000u32.to_le_bytes());
        let riff = (webp.len() - 8) as u32;
        webp[4..8].copy_from_slice(&riff.to_le_bytes());
        assert!(prepare(&webp).is_err());
        // Not an image at all.
        assert!(prepare(b"hello").is_err());
        assert!(prepare(&[]).is_err());
    }

    #[test]
    fn a_manifest_the_walkers_cannot_remove_is_refused() {
        // TIFF and GIF stores are not cut; the check after the copy refuses.
        for kind in ["image/tiff", "image/gif"] {
            let f = if kind == "image/tiff" {
                image::ImageFormat::Tiff
            } else {
                image::ImageFormat::Gif
            };
            let signed = with_store(kind, &encode(f), 64);
            assert!(prepare(&signed).is_err(), "{kind}");
        }
    }

    #[test]
    fn gif_with_xmp_is_refused() {
        let mut b = encode(image::ImageFormat::Gif);
        let at = b.len() - 1;
        b.splice(at..at, *b"\x21\xFF\x0BXMP DataXMP\x01\x00");
        assert!(prepare(&b).is_err());
    }
}
