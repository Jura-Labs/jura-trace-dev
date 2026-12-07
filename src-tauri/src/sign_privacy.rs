//! Removing location and camera serial numbers from a copy before signing
//! (W48-17, Paul 7 Dec 2026).
//!
//! Signing keeps every metadata field by default, because evidence teams
//! may rely on the signed copy carrying its location. A signer who chooses
//! to leave them out gets a copy in which these values are blanked:
//!
//! * the EXIF GPS block (every GPS tag but `GPSVersionID`);
//! * the camera body serial number (EXIF `BodySerialNumber`, DNG
//!   `CameraSerialNumber`), the lens serial number and the camera owner's
//!   name;
//! * the maker note, where camera makers keep their own serial numbers;
//! * the same properties in XMP (`exif:GPS*` and any other `GPS*` property,
//!   `aux:SerialNumber`, `aux:LensSerialNumber`, `aux:OwnerName`,
//!   `exifEX:BodySerialNumber`, `exifEX:LensSerialNumber`,
//!   `exifEX:CameraOwnerName`).
//!
//! Values are overwritten in place, at the same length: EXIF values become
//! zero bytes and the GPS block becomes empty; XMP properties become
//! spaces. No
//! segment, chunk or offset moves, so pixels, colour profile, capture time,
//! camera model and any existing Content Credentials are left exactly as
//! they were. PNG chunk checksums are recomputed for the chunks changed.
//!
//! JPEG, PNG, WebP and TIFF are handled. Anything else is returned
//! untouched. The original file on disk is never changed: the caller signs
//! a temporary copy.

/// What [`scrub`] blanked. Both false means the bytes are unchanged.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Removed {
    /// A GPS value was present and is now blank.
    pub location: bool,
    /// A serial number, owner name or maker note was present and is now blank.
    pub camera_serial: bool,
}

impl Removed {
    pub fn any(&self) -> bool {
        self.location || self.camera_serial
    }
    fn merge(&mut self, other: Removed) {
        self.location |= other.location;
        self.camera_serial |= other.camera_serial;
    }
}

const TAG_EXIF_IFD: u16 = 0x8769;
const TAG_GPS_IFD: u16 = 0x8825;
const TAG_XMP: u16 = 0x02BC;
const TAG_MAKER_NOTE: u16 = 0x927C;
/// EXIF `CameraOwnerName`, `BodySerialNumber`, `LensSerialNumber` and DNG
/// `CameraSerialNumber`.
const SERIAL_TAGS: [u16; 4] = [0xA430, 0xA431, 0xA435, 0xC62F];

/// XMP property names (after the prefix) that are blanked. Any property
/// whose name starts with `GPS`, in any case, is blanked as well.
const XMP_SERIAL_NAMES: [&str; 5] = [
    "SerialNumber",
    "BodySerialNumber",
    "LensSerialNumber",
    "OwnerName",
    "CameraOwnerName",
];

/// Blank location and camera serial values in an image file's bytes.
pub fn scrub(bytes: &mut [u8]) -> Removed {
    if bytes.starts_with(&[0xFF, 0xD8]) {
        scrub_jpeg(bytes)
    } else if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        scrub_png(bytes)
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        scrub_webp(bytes)
    } else if bytes.starts_with(b"II*\0") || bytes.starts_with(b"MM\0*") {
        scrub_tiff(bytes)
    } else {
        Removed::default()
    }
}

// ---------------------------------------------------------------- JPEG

fn scrub_jpeg(b: &mut [u8]) -> Removed {
    const EXIF_ID: &[u8] = b"Exif\0\0";
    const XMP_ID: &[u8] = b"http://ns.adobe.com/xap/1.0/\0";
    const XMP_EXT_ID: &[u8] = b"http://ns.adobe.com/xmp/extension/\0";
    let mut removed = Removed::default();
    let mut i = 2;
    while i + 4 <= b.len() {
        if b[i] != 0xFF {
            break;
        }
        let marker = b[i + 1];
        // Fill bytes and markers without a length.
        if marker == 0xFF {
            i += 1;
            continue;
        }
        if marker == 0x01 || (0xD0..=0xD7).contains(&marker) {
            i += 2;
            continue;
        }
        // Start of scan or end of image: metadata comes before these.
        if marker == 0xDA || marker == 0xD9 {
            break;
        }
        let len = u16::from_be_bytes([b[i + 2], b[i + 3]]) as usize;
        if len < 2 || i + 2 + len > b.len() {
            break;
        }
        let start = i + 4;
        let end = i + 2 + len;
        if marker == 0xE1 {
            let seg = &mut b[start..end];
            if seg.starts_with(EXIF_ID) {
                removed.merge(scrub_tiff(&mut seg[EXIF_ID.len()..]));
            } else if seg.starts_with(XMP_ID) {
                removed.merge(scrub_xmp(&mut seg[XMP_ID.len()..]));
            } else if seg.starts_with(b"XMP\0") {
                // An old writers' variant of the XMP identifier, which
                // readers such as exiftool still accept.
                if let Some(at) = find(seg, b"<") {
                    removed.merge(scrub_xmp(&mut seg[at..]));
                }
            } else if seg.starts_with(XMP_EXT_ID) {
                // GUID (32), full length (4), offset (4), then a part of
                // the extended packet.
                let skip = XMP_EXT_ID.len() + 40;
                if seg.len() > skip {
                    removed.merge(scrub_xmp(&mut seg[skip..]));
                }
            }
        }
        i = end;
    }
    removed
}

// ---------------------------------------------------------------- PNG

fn scrub_png(b: &mut [u8]) -> Removed {
    let mut removed = Removed::default();
    let mut i = 8;
    while i + 12 <= b.len() {
        let len = u32::from_be_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]) as usize;
        let data_start = i + 8;
        let Some(data_end) = data_start.checked_add(len) else {
            break;
        };
        if data_end + 4 > b.len() {
            break;
        }
        let kind = [b[i + 4], b[i + 5], b[i + 6], b[i + 7]];
        let here = match &kind {
            b"eXIf" => scrub_tiff(&mut b[data_start..data_end]),
            b"iTXt" => scrub_png_itxt(&mut b[data_start..data_end]),
            _ => Removed::default(),
        };
        if here.any() {
            let crc = crc32fast::hash(&b[i + 4..data_end]);
            b[data_end..data_end + 4].copy_from_slice(&crc.to_be_bytes());
            removed.merge(here);
        }
        if &kind == b"IEND" {
            break;
        }
        i = data_end + 4;
    }
    removed
}

/// An uncompressed iTXt chunk holding XMP. A compressed one is left alone.
fn scrub_png_itxt(data: &mut [u8]) -> Removed {
    const KEY: &[u8] = b"XML:com.adobe.xmp\0";
    if !data.starts_with(KEY) || data.len() < KEY.len() + 2 {
        return Removed::default();
    }
    let compressed = data[KEY.len()] != 0;
    if compressed {
        return Removed::default();
    }
    // Skip the compression flag and method, then the language tag and the
    // translated keyword, each ended by a zero byte.
    let mut p = KEY.len() + 2;
    for _ in 0..2 {
        match data[p..].iter().position(|&c| c == 0) {
            Some(z) => p += z + 1,
            None => return Removed::default(),
        }
    }
    scrub_xmp(&mut data[p..])
}

// ---------------------------------------------------------------- WebP

fn scrub_webp(b: &mut [u8]) -> Removed {
    let mut removed = Removed::default();
    let mut i = 12;
    while i + 8 <= b.len() {
        let size = u32::from_le_bytes([b[i + 4], b[i + 5], b[i + 6], b[i + 7]]) as usize;
        let start = i + 8;
        let Some(end) = start.checked_add(size) else {
            break;
        };
        if end > b.len() {
            break;
        }
        match &b[i..i + 4] {
            b"EXIF" => {
                let chunk = &mut b[start..end];
                // Some writers keep the JPEG "Exif\0\0" prefix.
                let off = if chunk.starts_with(b"Exif\0\0") { 6 } else { 0 };
                removed.merge(scrub_tiff(&mut chunk[off..]));
            }
            b"XMP " => removed.merge(scrub_xmp(&mut b[start..end])),
            _ => {}
        }
        i = end + (size & 1);
    }
    removed
}

// ---------------------------------------------------------------- TIFF / EXIF

#[derive(Clone, Copy)]
struct Tiff {
    le: bool,
}

impl Tiff {
    fn u16(&self, b: &[u8], at: usize) -> Option<u16> {
        let s = b.get(at..at + 2)?;
        Some(if self.le {
            u16::from_le_bytes([s[0], s[1]])
        } else {
            u16::from_be_bytes([s[0], s[1]])
        })
    }
    fn u32(&self, b: &[u8], at: usize) -> Option<u32> {
        let s = b.get(at..at + 4)?;
        Some(if self.le {
            u32::from_le_bytes([s[0], s[1], s[2], s[3]])
        } else {
            u32::from_be_bytes([s[0], s[1], s[2], s[3]])
        })
    }
}

fn type_size(t: u16) -> usize {
    match t {
        1 | 2 | 6 | 7 => 1,
        3 | 8 => 2,
        4 | 9 | 11 | 13 => 4,
        5 | 10 | 12 => 8,
        _ => 0,
    }
}

/// Where an IFD entry's value lies, as a range of `b`.
fn entry_value(t: Tiff, b: &[u8], entry: usize) -> Option<std::ops::Range<usize>> {
    let typ = t.u16(b, entry + 2)?;
    let count = t.u32(b, entry + 4)? as usize;
    let size = type_size(typ).checked_mul(count)?;
    let start = if size <= 4 {
        entry + 8
    } else {
        t.u32(b, entry + 8)? as usize
    };
    let end = start.checked_add(size)?;
    (end <= b.len()).then_some(start..end)
}

/// Zero a range; true if anything in it was not already zero.
fn blank(b: &mut [u8], r: std::ops::Range<usize>) -> bool {
    let had = b[r.clone()].iter().any(|&c| c != 0);
    b[r].fill(0);
    had
}

fn scrub_tiff(b: &mut [u8]) -> Removed {
    let t = match b.get(0..4) {
        Some(b"II*\0") => Tiff { le: true },
        Some(b"MM\0*") => Tiff { le: false },
        _ => return Removed::default(),
    };
    let mut removed = Removed::default();
    let mut seen = Vec::new();
    let mut next = t.u32(b, 4).unwrap_or(0) as usize;
    // IFD0, IFD1 (the thumbnail) and on, each visited once.
    while next != 0 && seen.len() < 16 && !seen.contains(&next) {
        seen.push(next);
        let Some(after) = scrub_ifd(t, b, next, true, &mut removed, &mut seen) else {
            break;
        };
        next = after;
    }
    removed
}

/// Scrub one IFD; returns the offset of the next IFD in the chain.
fn scrub_ifd(
    t: Tiff,
    b: &mut [u8],
    at: usize,
    top_level: bool,
    removed: &mut Removed,
    seen: &mut Vec<usize>,
) -> Option<usize> {
    let n = t.u16(b, at)? as usize;
    let entries = at + 2;
    if entries + n * 12 + 4 > b.len() {
        return None;
    }
    for k in 0..n {
        let e = entries + k * 12;
        let tag = t.u16(b, e)?;
        match tag {
            TAG_GPS_IFD if top_level => {
                let gps = t.u32(b, e + 8)? as usize;
                if gps != 0 && !seen.contains(&gps) {
                    seen.push(gps);
                    if blank_gps_ifd(t, b, gps) {
                        removed.location = true;
                    }
                }
            }
            TAG_EXIF_IFD if top_level => {
                let exif = t.u32(b, e + 8)? as usize;
                if exif != 0 && !seen.contains(&exif) {
                    seen.push(exif);
                    scrub_ifd(t, b, exif, false, removed, seen);
                }
            }
            TAG_XMP => {
                if let Some(r) = entry_value(t, b, e) {
                    removed.merge(scrub_xmp(&mut b[r]));
                }
            }
            TAG_MAKER_NOTE => {
                if let Some(r) = entry_value(t, b, e) {
                    if blank(b, r) {
                        removed.camera_serial = true;
                    }
                }
            }
            tag if SERIAL_TAGS.contains(&tag) => {
                if let Some(r) = entry_value(t, b, e) {
                    if blank(b, r) {
                        removed.camera_serial = true;
                    }
                }
            }
            _ => {}
        }
    }
    Some(t.u32(b, entries + n * 12)? as usize)
}

/// Zero every value in the GPS IFD and its entries, keeping only
/// `GPSVersionID` (which readers expect in a GPS IFD and which says nothing
/// about place).
fn blank_gps_ifd(t: Tiff, b: &mut [u8], at: usize) -> bool {
    const GPS_VERSION_ID: u16 = 0x0000;
    let Some(n) = t.u16(b, at) else {
        return false;
    };
    let n = n as usize;
    let entries = at + 2;
    if entries + n * 12 > b.len() {
        return false;
    }
    let mut had = false;
    let mut version = None;
    for k in 0..n {
        let e = entries + k * 12;
        if t.u16(b, e) == Some(GPS_VERSION_ID) && version.is_none() {
            let mut v = [0u8; 12];
            v.copy_from_slice(&b[e..e + 12]);
            version = Some(v);
            continue;
        }
        had = true;
        if let Some(r) = entry_value(t, b, e) {
            blank(b, r);
        }
    }
    b[entries..entries + n * 12].fill(0);
    let kept: u16 = match version {
        Some(v) if n > 0 => {
            b[entries..entries + 12].copy_from_slice(&v);
            1
        }
        _ => 0,
    };
    let count = if t.le {
        kept.to_le_bytes()
    } else {
        kept.to_be_bytes()
    };
    b[at..at + 2].copy_from_slice(&count);
    had
}

// ---------------------------------------------------------------- XMP

fn is_name_byte(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_' || c == b'-' || c == b'.'
}

fn wants_blank(name: &[u8]) -> (bool, bool) {
    // `exif:GPSLatitude`, and drone makers' own `drone-dji:GpsLatitude`.
    let location = name.len() >= 3 && name[..3].eq_ignore_ascii_case(b"gps");
    let serial = XMP_SERIAL_NAMES.iter().any(|n| n.as_bytes() == name);
    (location, serial)
}

/// Remove location and serial properties from an XMP packet by turning
/// each whole attribute or element into spaces, at the same length, so the
/// packet stays well formed and no reader sees a blank value as 0, 0.
fn scrub_xmp(x: &mut [u8]) -> Removed {
    let mut removed = Removed::default();
    let mut i = 0;
    while i < x.len() {
        if x[i] != b':' {
            i += 1;
            continue;
        }
        // The prefix before the colon must be a name that starts a tag or
        // an attribute.
        let mut p = i;
        while p > 0 && is_name_byte(x[p - 1]) {
            p -= 1;
        }
        if p == i || p == 0 {
            i += 1;
            continue;
        }
        let before = x[p - 1];
        let mut q = i + 1;
        while q < x.len() && is_name_byte(x[q]) {
            q += 1;
        }
        let (loc, ser) = wants_blank(&x[i + 1..q]);
        if !(loc || ser) {
            i = q.max(i + 1);
            continue;
        }
        let mut changed = false;
        if before.is_ascii_whitespace() {
            // An attribute: prefix:Name="value". The whole attribute
            // becomes spaces, which XML allows between attributes.
            let mut v = q;
            while v < x.len() && x[v].is_ascii_whitespace() {
                v += 1;
            }
            if v < x.len() && x[v] == b'=' {
                v += 1;
                while v < x.len() && x[v].is_ascii_whitespace() {
                    v += 1;
                }
                if v < x.len() && (x[v] == b'"' || x[v] == b'\'') {
                    let quote = x[v];
                    if let Some(w) = x[v + 1..]
                        .iter()
                        .position(|&c| c == quote)
                        .map(|o| v + 1 + o)
                    {
                        changed = x[v + 1..w].iter().any(|c| !c.is_ascii_whitespace());
                        x[p..=w].fill(b' ');
                        q = w + 1;
                    }
                }
            }
        } else if before == b'<' {
            // An element: <prefix:Name ...>content</prefix:Name>, or
            // <prefix:Name .../>. The whole element becomes spaces, which
            // RDF/XML ignores between properties.
            let Some(gt) = x[q..].iter().position(|&c| c == b'>').map(|o| q + o) else {
                break;
            };
            let end = if x[gt - 1] == b'/' {
                Some(gt + 1)
            } else {
                let mut close = b"</".to_vec();
                close.extend_from_slice(&x[p..q]);
                find(&x[gt + 1..], &close).and_then(|o| {
                    let c = gt + 1 + o;
                    x[c..].iter().position(|&ch| ch == b'>').map(|e| c + e + 1)
                })
            };
            if let Some(end) = end {
                changed = true;
                x[p - 1..end].fill(b' ');
                q = end;
            }
        }
        if changed {
            removed.location |= loc;
            removed.camera_serial |= ser;
        }
        i = q.max(i + 1);
    }
    removed
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A little-endian TIFF block: IFD0 with Make, an Exif pointer and a
    /// GPS pointer; the Exif IFD with a body serial and a lens serial; the
    /// GPS IFD with latitude ref and latitude.
    pub(crate) fn sample_tiff() -> Vec<u8> {
        let mut b = vec![0u8; 400];
        b[0..4].copy_from_slice(b"II*\0");
        b[4..8].copy_from_slice(&8u32.to_le_bytes());
        let put16 =
            |b: &mut Vec<u8>, at: usize, v: u16| b[at..at + 2].copy_from_slice(&v.to_le_bytes());
        let put32 =
            |b: &mut Vec<u8>, at: usize, v: u32| b[at..at + 4].copy_from_slice(&v.to_le_bytes());
        let entry = |b: &mut Vec<u8>, at: usize, tag: u16, typ: u16, count: u32, val: u32| {
            b[at..at + 2].copy_from_slice(&tag.to_le_bytes());
            b[at + 2..at + 4].copy_from_slice(&typ.to_le_bytes());
            b[at + 4..at + 8].copy_from_slice(&count.to_le_bytes());
            b[at + 8..at + 12].copy_from_slice(&val.to_le_bytes());
        };
        // IFD0 at 8: 3 entries.
        put16(&mut b, 8, 3);
        entry(&mut b, 10, 0x010F, 2, 6, 200); // Make "Canon\0" at 200
        entry(&mut b, 22, TAG_EXIF_IFD, 4, 1, 60);
        entry(&mut b, 34, TAG_GPS_IFD, 4, 1, 120);
        put32(&mut b, 46, 0);
        b[200..206].copy_from_slice(b"Canon\0");
        // Exif IFD at 60: 2 entries.
        put16(&mut b, 60, 2);
        entry(&mut b, 62, 0xA431, 2, 9, 220); // "SN123456\0"
        entry(&mut b, 74, 0xA435, 2, 4, u32::from_le_bytes(*b"L77\0"));
        put32(&mut b, 86, 0);
        b[220..229].copy_from_slice(b"SN123456\0");
        // GPS IFD at 120: 2 entries.
        put16(&mut b, 120, 2);
        entry(&mut b, 122, 0x0001, 2, 2, u32::from_le_bytes(*b"N\0\0\0"));
        entry(&mut b, 134, 0x0002, 5, 3, 240); // 3 rationals at 240
        put32(&mut b, 146, 0);
        for k in 0..6 {
            put32(&mut b, 240 + k * 4, 51 + k as u32);
        }
        b
    }

    #[test]
    fn tiff_block_loses_gps_and_serials_but_keeps_make() {
        let mut b = sample_tiff();
        let r = scrub_tiff(&mut b);
        assert!(r.location && r.camera_serial);
        assert_eq!(&b[200..206], b"Canon\0", "camera make kept");
        assert!(b[220..229].iter().all(|&c| c == 0), "body serial blanked");
        assert_eq!(&b[82..86], &[0, 0, 0, 0], "inline lens serial blanked");
        assert_eq!(
            &b[120..122],
            &[0, 0],
            "GPS IFD now empty (no version tag here)"
        );
        assert!(b[240..264].iter().all(|&c| c == 0), "latitude blanked");
        // A second pass finds nothing left.
        assert!(!scrub_tiff(&mut b).any());
    }

    #[test]
    fn jpeg_exif_and_xmp_are_scrubbed_at_the_same_length() {
        let tiff = sample_tiff();
        let xmp = br#"<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF><rdf:Description exif:GPSLatitude="51,30.5N" aux:SerialNumber="12345" tiff:Model="X100"><exif:GPSLongitude>0,7.5W</exif:GPSLongitude></rdf:Description></rdf:RDF></x:xmpmeta>"#;
        let mut j = vec![0xFF, 0xD8];
        let mut app1 = b"Exif\0\0".to_vec();
        app1.extend_from_slice(&tiff);
        j.extend_from_slice(&[0xFF, 0xE1]);
        j.extend_from_slice(&((app1.len() + 2) as u16).to_be_bytes());
        j.extend_from_slice(&app1);
        let mut xseg = b"http://ns.adobe.com/xap/1.0/\0".to_vec();
        xseg.extend_from_slice(xmp);
        j.extend_from_slice(&[0xFF, 0xE1]);
        j.extend_from_slice(&((xseg.len() + 2) as u16).to_be_bytes());
        j.extend_from_slice(&xseg);
        j.extend_from_slice(&[0xFF, 0xDA, 0, 2, 1, 2, 3, 0xFF, 0xD9]);
        let len = j.len();
        let r = scrub(&mut j);
        assert!(r.location && r.camera_serial);
        assert_eq!(j.len(), len);
        let s = String::from_utf8_lossy(&j);
        assert!(!s.contains("51,30.5N") && !s.contains("12345") && !s.contains("0,7.5W"));
        assert!(s.contains(r#"tiff:Model="X100""#), "other XMP kept");
        assert!(
            !s.contains("GPSLongitude") && !s.contains("GPSLatitude"),
            "properties gone"
        );
        assert!(s.contains("<rdf:Description") && s.contains("</rdf:Description>"));
        assert!(
            j.ends_with(&[0xFF, 0xDA, 0, 2, 1, 2, 3, 0xFF, 0xD9]),
            "scan data untouched"
        );
    }

    #[test]
    fn png_exif_chunk_is_scrubbed_and_crc_fixed() {
        let tiff = sample_tiff();
        let mut p = b"\x89PNG\r\n\x1a\n".to_vec();
        let push = |p: &mut Vec<u8>, kind: &[u8], data: &[u8]| {
            p.extend_from_slice(&(data.len() as u32).to_be_bytes());
            let mut c = kind.to_vec();
            c.extend_from_slice(data);
            p.extend_from_slice(&c);
            p.extend_from_slice(&crc32fast::hash(&c).to_be_bytes());
        };
        push(&mut p, b"IHDR", &[0; 13]);
        push(&mut p, b"eXIf", &tiff);
        push(&mut p, b"IEND", &[]);
        let r = scrub(&mut p);
        assert!(r.location && r.camera_serial);
        // Every chunk's CRC is right after scrubbing.
        let mut i = 8;
        while i < p.len() {
            let len = u32::from_be_bytes(p[i..i + 4].try_into().unwrap()) as usize;
            let crc = u32::from_be_bytes(p[i + 8 + len..i + 12 + len].try_into().unwrap());
            assert_eq!(crc, crc32fast::hash(&p[i + 4..i + 8 + len]));
            i += 12 + len;
        }
    }

    #[test]
    fn webp_exif_chunk_is_scrubbed() {
        let tiff = sample_tiff();
        let mut w = b"RIFF\0\0\0\0WEBP".to_vec();
        w.extend_from_slice(b"EXIF");
        w.extend_from_slice(&(tiff.len() as u32).to_le_bytes());
        w.extend_from_slice(&tiff);
        assert!(scrub(&mut w).location);
    }

    #[test]
    fn nothing_to_remove_leaves_bytes_alone() {
        let mut j = vec![0xFF, 0xD8, 0xFF, 0xDA, 0, 2, 9, 0xFF, 0xD9];
        let before = j.clone();
        assert!(!scrub(&mut j).any());
        assert_eq!(j, before);
        let mut other = b"%PDF-1.7 GPSLatitude".to_vec();
        assert!(!scrub(&mut other).any());
    }

    #[test]
    fn drone_gps_and_old_xmp_identifier_are_scrubbed() {
        let mut x = br#"<d drone-dji:GpsLatitude="+49.92" drone-dji:FlightYaw="+1.2"/>"#.to_vec();
        assert!(scrub_xmp(&mut x).location);
        assert!(String::from_utf8_lossy(&x).contains(r#"FlightYaw="+1.2""#));

        let mut seg =
            b"XMP\0://ns.adobe.com/xap/1.0/\0<x:xmpmeta> <d aux:SerialNumber=\"3070503\"/>"
                .to_vec();
        let mut j = vec![0xFF, 0xD8, 0xFF, 0xE1];
        j.extend_from_slice(&((seg.len() + 2) as u16).to_be_bytes());
        j.append(&mut seg);
        j.extend_from_slice(&[0xFF, 0xD9]);
        assert!(scrub(&mut j).camera_serial);
        assert!(!String::from_utf8_lossy(&j).contains("3070503"));
    }

    #[test]
    fn xmp_lookalike_names_are_kept() {
        let mut x = br#"<d xmlns:a="u" a:CameraModelName="GPS" a:SerialNumberX="1"/>"#.to_vec();
        assert!(!scrub_xmp(&mut x).any());
    }
}
