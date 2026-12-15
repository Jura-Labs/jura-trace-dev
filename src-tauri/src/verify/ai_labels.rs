//! AI labels a file declares about itself (BL-LBL-001, v1.3.1 WS-06a).
//!
//! Two kinds of declaration are read:
//!
//! - the Chinese implicit label (GB 45438-2025 Annex E, TC260-PG-20259A):
//!   a small JSON object with `Label`, `ContentProducer`, `ProduceID` and
//!   so on, stored in a PNG text chunk keyed `AIGC`, in EXIF `UserComment`,
//!   or in XMP under the namespace `http://www.tc260.org.cn/ns/AIGC/1.0/`;
//! - the IPTC 2025.1 AI fields in XMP (`Iptc4xmpExt:AISystemUsed`,
//!   `AISystemVersionUsed`, `AIPromptInformation`, `AIPromptWriterName`).
//!
//! **Report only.** Nothing here feeds the score, the band, the caps,
//! `metadataFlags`, `aiGenerator` or the detector lists. The pipeline calls
//! [`read_path`] after the verdict is fixed and stores the answer in
//! `declaredAiLabels`, a key left out of the result when nothing is found.
//! A missing key never means the file has no label: files over the import
//! limit are not read, and reading stops when the per-file work budget is
//! used up.
//! A label is unsigned and anyone can add or remove one, so it is never
//! evidence about what the picture shows, and its absence tells you nothing.
//!
//! **A separate read path.** This module walks the file itself. It does not
//! use `metadata.rs` (whose XMP scan feeds `digitalSourceType`, which feeds
//! scores) and does not change how anything else is read.
//!
//! **Masking.** Provider codes can embed a national ID, phone or passport
//! number (TC260-PG-20252A). They are masked here, in the parser, before
//! anything leaves this module: the output types have no field that can
//! hold a raw code, content numbers and integrity codes are reported as
//! present (with a length) only, and the prompt writer's name is reported
//! as present only. Raw values are compared inside the module (for "labels
//! disagree" and "shared by the maker") and dropped. Nothing is logged.
//!
//! **Hostile input.** Every length is checked against the bytes that are
//! there, decompression stops at a cap, and the number of labels, chunks
//! and segments is bounded. Any failure means "nothing found", never an
//! error or a panic.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::Read;

/// The XMP namespace of the Chinese label (TC260-PG-20259A §6 a).
pub(crate) const TC260_NS: &str = "http://www.tc260.org.cn/ns/AIGC/1.0/";
/// The IPTC Extension namespace, which holds the 2025.1 AI fields.
pub(crate) const IPTC_EXT_NS: &str = "http://iptc.org/std/Iptc4xmpExt/2008-02-29/";

/// Files larger than this are not read for labels (the import limit).
const MAX_FILE_BYTES: u64 = 200 * 1024 * 1024;
/// A label value larger than this is reported as too large, not parsed.
const MAX_LABEL_BYTES: usize = 64 * 1024;
/// An XMP packet (after decompression or reassembly) is capped here.
const MAX_XMP_BYTES: usize = 4 * 1024 * 1024;
/// An EXIF block handed to the EXIF parser is capped here.
const MAX_EXIF_BYTES: usize = 16 * 1024 * 1024;
/// At most this many labels are reported for one file.
const MAX_LABELS: usize = 16;
/// At most this many PNG chunks or JPEG segments are walked.
const MAX_CHUNKS: usize = 100_000;
/// At most this many XMP packets are read from a file of another type.
const MAX_XMP_PACKETS: usize = 8;
/// Bytes of brace scanning and inflating allowed for one file.
const WORK_BUDGET: usize = 64 * 1024 * 1024;
/// At most this many wanted XMP elements are read from one packet.
const MAX_XMP_PROPERTIES: usize = 64;
/// IPTC text values longer than this are cut (in characters).
const MAX_IPTC_TEXT: usize = 200;

// ── Output types ─────────────────────────────────────────────────────────

/// What the file declares about AI, for `declaredAiLabels` (v1.3.1).
/// Built only when a Chinese label or an IPTC AI field is found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeclaredAiLabels {
    /// Chinese AI labels (GB 45438-2025), one per place one was found.
    pub labels: Vec<AiLabel>,
    /// More than one label was found. The standard allows one per file.
    pub more_than_one_label: bool,
    /// Two labels give a different label value, maker or content number.
    pub labels_disagree: bool,
    /// The IPTC 2025.1 AI fields, when any is present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub iptc_ai_fields: Option<IptcAiFields>,
}

/// One Chinese AI label, as the file states it. Provider codes are masked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiLabel {
    /// Always `cnGb45438`.
    pub scheme: String,
    /// Where it was found.
    pub found_in: LabelCarrier,
    /// Where it was found, in plain words.
    pub found_in_text: String,
    /// `false` when the place holds an AI label that could not be read.
    pub readable: bool,
    /// The `Label` value: `"1"`, `"2"` or `"3"`. Any other value is not
    /// copied; see `otherLabelValue`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label_value: Option<String>,
    /// A `Label` value that is not 1, 2 or 3: its length only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub other_label_value: Option<HiddenValue>,
    /// What the label value says, in plain words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label_says: Option<String>,
    /// The maker (`ContentProducer`), masked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_producer: Option<ProviderCode>,
    /// The sharing platform (`ContentPropagator`), masked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_propagator: Option<ProviderCode>,
    /// `true` when the platform fields repeat the maker's, so no sharing
    /// platform has rewritten the label (Annex E note 1). `None` when the
    /// label has no platform fields.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shared_by_maker: Option<bool>,
    /// The maker's content number (`ProduceID`): present, and its length.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub produce_id: Option<HiddenValue>,
    /// The platform's content number (`PropagateID`): present, and its length.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub propagate_id: Option<HiddenValue>,
    /// The maker's integrity code (`ReservedCode1`). Trace cannot read or
    /// check it, so only its presence and length are given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reserved_code1: Option<HiddenValue>,
    /// The platform's integrity code (`ReservedCode2`), as above.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reserved_code2: Option<HiddenValue>,
    /// Anything unusual about this label.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<LabelNote>,
}

/// Where a label or field was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LabelCarrier {
    /// PNG `tEXt` chunk keyed `AIGC` (TC260-PG-20259A Annex B.2).
    PngText,
    /// PNG `zTXt` chunk keyed `AIGC`.
    PngCompressedText,
    /// PNG `iTXt` chunk keyed `AIGC`.
    PngInternationalText,
    /// A PNG chunk whose type is `AIGC` (a literal reading of Annex B.2).
    PngAigcChunk,
    /// A PNG text chunk with another keyword that holds a label.
    PngOtherText,
    /// EXIF `UserComment` (Annex B.1).
    ExifUserComment,
    /// EXIF `ImageDescription`.
    ExifImageDescription,
    /// EXIF `XPComment`.
    ExifXpComment,
    /// XMP, the TC260 namespace (TC260-PG-20259A §6).
    Xmp,
    /// XMP, a property in another namespace whose name contains `AIGC`.
    XmpOtherNamespace,
    /// A JPEG comment segment.
    JpegComment,
    /// A JPEG APPn segment that is not EXIF or XMP.
    JpegAppSegment,
}

impl LabelCarrier {
    fn plain_words(self) -> &'static str {
        match self {
            Self::PngText => "PNG text chunk named AIGC",
            Self::PngCompressedText => "PNG compressed text chunk named AIGC",
            Self::PngInternationalText => "PNG international text chunk named AIGC",
            Self::PngAigcChunk => "PNG chunk of type AIGC",
            Self::PngOtherText => "PNG text chunk with another name",
            Self::ExifUserComment => "EXIF UserComment",
            Self::ExifImageDescription => "EXIF ImageDescription",
            Self::ExifXpComment => "EXIF XPComment",
            Self::Xmp => "XMP, TC260 AIGC property",
            Self::XmpOtherNamespace => "XMP, a property in another namespace",
            Self::JpegComment => "JPEG comment",
            Self::JpegAppSegment => "JPEG application segment",
        }
    }

    /// Places the standard names. Anything else gets an `unusualLocation` note.
    fn is_standard(self) -> bool {
        matches!(
            self,
            Self::PngText
                | Self::PngCompressedText
                | Self::PngInternationalText
                | Self::ExifUserComment
                | Self::Xmp
        )
    }
}

/// Something unusual about one label.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LabelNote {
    /// The label sits somewhere the standard does not name.
    UnusualLocation,
    /// The `Label` value is not 1, 2 or 3.
    NotAStandardLabelValue,
    /// A value uses characters outside the set the standard allows
    /// (printable ASCII without space, `"` and `\`).
    CharactersOutsideStandardSet,
    /// The value is too large to read.
    TooLarge,
    /// The value is not a JSON object with label fields.
    NotReadable,
}

/// A provider code (`ContentProducer`, `ContentPropagator`), masked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderCode {
    /// The value to show. For a code, the identity digits are `*`.
    pub shown: String,
    /// `true` when part or all of the value is hidden.
    pub masked: bool,
    /// What the value looks like.
    pub form: ProviderCodeForm,
    /// For a standard code: who the provider is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject: Option<ProviderSubject>,
    /// For a standard code: the kind of service.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub service: Option<ProviderService>,
    /// Characters in the value as written.
    pub length: usize,
}

/// What a provider value looks like.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ProviderCodeForm {
    /// A 27-character code in the TC260-PG-20252A layout. The 18 identity
    /// characters are hidden.
    StandardCode,
    /// The name of an AI tool or platform on the built-in list. Shown.
    Name,
    /// Anything else, a name not on the list included. Fully hidden (one
    /// `*` per character, at most 32).
    Other,
}

/// The provider kind a standard code declares (position 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ProviderSubject {
    Organisation,
    Individual,
}

/// The service kind a standard code declares (position 23).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ProviderService {
    Generation,
    Propagation,
}

/// A value shown only when it passes a fixed rule, otherwise by length.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownValue {
    /// The value, when the rule allows it to be shown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shown: Option<String>,
    /// Characters in the value as written.
    pub length: usize,
}

impl ShownValue {
    fn new(raw: &str, rule: fn(&str) -> Option<String>) -> Self {
        Self {
            shown: rule(raw),
            length: raw.trim().chars().count(),
        }
    }
}

/// A value reported by presence and length only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HiddenValue {
    /// Characters in the value as written.
    pub length: usize,
}

/// The IPTC 2025.1 AI fields (IPTC Photo Metadata Standard 2025.1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IptcAiFields {
    /// Always `xmp`.
    pub found_in: LabelCarrier,
    /// `Iptc4xmpExt:AISystemUsed`. Shown only when it is a name on the
    /// built-in list of AI tools; otherwise its length only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ai_system_used: Option<ShownValue>,
    /// `Iptc4xmpExt:AISystemVersionUsed`. Shown only when it is a plain
    /// version number; otherwise its length only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ai_system_version_used: Option<ShownValue>,
    /// `Iptc4xmpExt:AIPromptInformation`: present, and its length. The
    /// prompt is free text, so it is not copied into the result.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ai_prompt_information: Option<HiddenValue>,
    /// `Iptc4xmpExt:AIPromptWriterName`: present, and its length. A
    /// person's name, so it is not copied into the result.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ai_prompt_writer_name: Option<HiddenValue>,
}

// ── Entry points ─────────────────────────────────────────────────────────

/// Read the file at `path` for AI labels. `None` when none was found, when
/// it cannot be read, or when it is larger than the import limit. `None`
/// never means the file has no label: reading also stops when the file's
/// work budget is used up.
///
/// `checked_sha256` is the lowercase hex SHA-256 the pipeline took of the
/// file it checked. The bytes read here are hashed and compared with it,
/// so the label always comes from the same file that was checked: if the
/// file changed in between, or the pipeline has no hash, the answer is
/// `None`.
pub(crate) fn read_path(
    path: &std::path::Path,
    checked_sha256: Option<&str>,
) -> Option<DeclaredAiLabels> {
    #[cfg(test)]
    if FORCE_PANIC.with(std::cell::Cell::get) {
        panic!("forced panic in the AI label reader (test only)");
    }
    let file = std::fs::File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    if len > MAX_FILE_BYTES {
        return None;
    }
    let mut bytes = Vec::with_capacity(len as usize);
    file.take(MAX_FILE_BYTES).read_to_end(&mut bytes).ok()?;
    let read_sha256 = format!("{:x}", <sha2::Sha256 as sha2::Digest>::digest(&bytes));
    if !checked_sha256.is_some_and(|h| h.eq_ignore_ascii_case(&read_sha256)) {
        return None;
    }
    read_bytes(&bytes)
}

/// Read file bytes for AI labels. `None` when there are none.
pub(crate) fn read_bytes(bytes: &[u8]) -> Option<DeclaredAiLabels> {
    let mut found = Found::new();
    if bytes.starts_with(PNG_SIGNATURE) {
        walk_png(bytes, &mut found);
    } else if bytes.starts_with(&[0xFF, 0xD8]) {
        walk_jpeg(bytes, &mut found);
    } else {
        // TIFF, WebP, HEIF/AVIF, GIF and others: EXIF through the
        // container reader, XMP by its packet markers.
        match exif_reader().read_from_container(&mut std::io::Cursor::new(bytes)) {
            Ok(exif) => read_exif(&exif, &mut found),
            Err(exif::Error::PartialResult(partial)) => {
                read_exif(&partial.into_inner().0, &mut found)
            }
            Err(_) => {}
        }
        scan_xmp_packets(bytes, &mut found);
    }
    found.finish()
}

#[cfg(test)]
thread_local! {
    /// Makes [`read_path`] panic on this thread, to test that a parser
    /// panic drops the field and never the check.
    pub(crate) static FORCE_PANIC: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

// ── Collection ───────────────────────────────────────────────────────────

/// A parsed label with its raw values. Never leaves this module, and has
/// no `Debug` so a raw value cannot reach a log by accident.
struct RawLabel {
    carrier: LabelCarrier,
    readable: bool,
    label: Option<String>,
    producer: Option<String>,
    produce_id: Option<String>,
    reserved1: Option<String>,
    propagator: Option<String>,
    propagate_id: Option<String>,
    reserved2: Option<String>,
    notes: Vec<LabelNote>,
}

impl RawLabel {
    fn unreadable(carrier: LabelCarrier, note: LabelNote) -> Self {
        Self {
            carrier,
            readable: false,
            label: None,
            producer: None,
            produce_id: None,
            reserved1: None,
            propagator: None,
            propagate_id: None,
            reserved2: None,
            notes: vec![note],
        }
    }
}

#[derive(Default)]
struct RawIptc {
    system: Option<String>,
    version: Option<String>,
    prompt: Option<usize>,
    writer: Option<usize>,
}

struct Found {
    labels: Vec<RawLabel>,
    iptc: RawIptc,
    xmp_packets: usize,
    /// Bytes still allowed for brace scanning and inflating in this file.
    budget: usize,
}

impl Found {
    fn new() -> Self {
        Self {
            labels: Vec::new(),
            iptc: RawIptc::default(),
            xmp_packets: 0,
            budget: WORK_BUDGET,
        }
    }

    fn push(&mut self, label: RawLabel) {
        if !self.full() {
            self.labels.push(label);
        }
    }

    /// The label cap is reached: later labels are not parsed at all.
    fn full(&self) -> bool {
        self.labels.len() >= MAX_LABELS
    }

    fn finish(self) -> Option<DeclaredAiLabels> {
        let iptc = self.iptc;
        let iptc_ai_fields = (iptc.system.is_some()
            || iptc.version.is_some()
            || iptc.prompt.is_some()
            || iptc.writer.is_some())
        .then(|| IptcAiFields {
            found_in: LabelCarrier::Xmp,
            ai_system_used: iptc.system.map(|v| ShownValue::new(&v, known_ai_name)),
            ai_system_version_used: iptc.version.map(|v| ShownValue::new(&v, plain_version)),
            ai_prompt_information: iptc.prompt.map(|length| HiddenValue { length }),
            ai_prompt_writer_name: iptc.writer.map(|length| HiddenValue { length }),
        });
        if self.labels.is_empty() && iptc_ai_fields.is_none() {
            return None;
        }
        let readable: Vec<&RawLabel> = self.labels.iter().filter(|l| l.readable).collect();
        let labels_disagree = readable.split_first().is_some_and(|(first, rest)| {
            rest.iter().any(|l| {
                norm_label(&l.label) != norm_label(&first.label)
                    || norm_label(&l.producer) != norm_label(&first.producer)
                    || norm_label(&l.produce_id) != norm_label(&first.produce_id)
            })
        });
        let labels: Vec<AiLabel> = self.labels.into_iter().map(present).collect();
        Some(DeclaredAiLabels {
            more_than_one_label: labels.len() > 1,
            labels_disagree,
            labels,
            iptc_ai_fields,
        })
    }
}

fn norm_label(v: &Option<String>) -> Option<&str> {
    v.as_deref().map(str::trim)
}

/// Turn a raw label into the output form. Raw values stop here.
fn present(raw: RawLabel) -> AiLabel {
    let mut notes = raw.notes;
    if !raw.carrier.is_standard() && !notes.contains(&LabelNote::UnusualLocation) {
        notes.insert(0, LabelNote::UnusualLocation);
    }
    let (label_value, label_says) = match raw.label.as_deref().map(str::trim) {
        Some(v @ ("1" | "2" | "3")) => (Some(v.to_string()), Some(label_meaning(v).to_string())),
        Some(_) => {
            notes.push(LabelNote::NotAStandardLabelValue);
            (None, Some("not a standard label value".to_string()))
        }
        None => (None, None),
    };
    let other_label_value = label_value.is_none().then(|| hidden(&raw.label)).flatten();
    let all = [
        &raw.label,
        &raw.producer,
        &raw.produce_id,
        &raw.reserved1,
        &raw.propagator,
        &raw.propagate_id,
        &raw.reserved2,
    ];
    if all
        .iter()
        .any(|v| v.as_deref().is_some_and(|s| !in_standard_set(s)))
    {
        notes.push(LabelNote::CharactersOutsideStandardSet);
    }
    notes.dedup();
    let platform_given = non_empty(&raw.propagator) || non_empty(&raw.propagate_id);
    let shared_by_maker = platform_given.then(|| {
        same_or_empty(&raw.propagator, &raw.producer)
            && same_or_empty(&raw.propagate_id, &raw.produce_id)
    });
    AiLabel {
        scheme: "cnGb45438".to_string(),
        found_in: raw.carrier,
        found_in_text: raw.carrier.plain_words().to_string(),
        readable: raw.readable,
        label_value,
        other_label_value,
        label_says,
        content_producer: raw.producer.as_deref().and_then(mask_provider),
        content_propagator: raw.propagator.as_deref().and_then(mask_provider),
        shared_by_maker,
        produce_id: hidden(&raw.produce_id),
        propagate_id: hidden(&raw.propagate_id),
        reserved_code1: hidden(&raw.reserved1),
        reserved_code2: hidden(&raw.reserved2),
        notes,
    }
}

fn label_meaning(v: &str) -> &'static str {
    match v {
        "1" => "made by AI",
        "2" => "may have been made by AI",
        _ => "suspected of being made by AI",
    }
}

fn non_empty(v: &Option<String>) -> bool {
    v.as_deref().is_some_and(|s| !s.trim().is_empty())
}

fn same_or_empty(platform: &Option<String>, maker: &Option<String>) -> bool {
    !non_empty(platform) || platform.as_deref().map(str::trim) == maker.as_deref().map(str::trim)
}

fn hidden(v: &Option<String>) -> Option<HiddenValue> {
    v.as_deref()
        .filter(|s| !s.trim().is_empty())
        .map(|s| HiddenValue {
            length: s.trim().chars().count(),
        })
}

/// GB 45438-2025 Annex E j): code positions 0x21, 0x23 to 0x5B, 0x5D to 0x7E.
fn in_standard_set(s: &str) -> bool {
    s.bytes()
        .all(|b| b == 0x21 || (0x23..=0x5B).contains(&b) || (0x5D..=0x7E).contains(&b))
}

/// Names of AI tools, AI companies and platforms that may be shown as
/// written in a label's maker or platform field, or in IPTC
/// `AISystemUsed`. Matched case-insensitively and exactly, after trimming.
/// Anything not on this list is hidden and reported by its length only,
/// because a free-text field can hold a person's name or an email address
/// (Paul's rule: no personal data in the result). Add a name only for a
/// tool, platform or company, never a person. The Chinese names are the
/// services and companies in the BL-LBL-001 research (section 1.6, which
/// generators write the label) plus their makers; the others are widely
/// used image generators and their makers.
const KNOWN_AI_NAMES: &[&str] = &[
    // Chinese generators and platforms (BL-LBL-001 research, 1.6)
    "kling",
    "kling ai",
    "kuaishou",
    "jimeng",
    "doubao",
    "dreamina",
    "seedream",
    "bytedance",
    "douyin",
    "capcut",
    "qwen",
    "qwen-image",
    "tongyi",
    "tongyi wanxiang",
    "wanxiang",
    "wan",
    "alibaba",
    "alibaba cloud",
    "hunyuan",
    "hunyuanimage",
    "yuanbao",
    "tencent",
    "tencent hunyuan",
    "baidu",
    "ernie",
    "ernie bot",
    "wenxin",
    "zhipu",
    "cogview",
    "sensetime",
    "xiaohongshu",
    "wechat",
    "weibo",
    // Other generators
    "openai",
    "chatgpt",
    "dall-e",
    "dall-e 3",
    "gpt-image-1",
    "midjourney",
    "adobe firefly",
    "firefly",
    "stable diffusion",
    "stability ai",
    "flux",
    "black forest labs",
    "imagen",
    "gemini",
    "google",
    "ideogram",
    "leonardo",
    "runway",
    "meta ai",
    "grok",
];

/// `v` if it is on [`KNOWN_AI_NAMES`].
fn known_ai_name(v: &str) -> Option<String> {
    let t = v.trim();
    KNOWN_AI_NAMES
        .iter()
        .any(|n| n.eq_ignore_ascii_case(t))
        .then(|| t.to_string())
}

/// `v` if it is a plain version number: digits and dots with an optional
/// letter at the end, at most 16 characters (`2`, `2.1`, `3.0.1b`).
fn plain_version(v: &str) -> Option<String> {
    let t = v.trim();
    let b = t.as_bytes();
    let body = match b.last() {
        Some(c) if c.is_ascii_alphabetic() => &b[..b.len() - 1],
        _ => b,
    };
    let ok = !t.is_empty()
        && t.len() <= 16
        && body.first().is_some_and(u8::is_ascii_digit)
        && body.last().is_some_and(u8::is_ascii_digit)
        && body.iter().all(|c| c.is_ascii_digit() || *c == b'.')
        && !t.contains("..");
    ok.then(|| t.to_string())
}

/// Mask a provider value. Raw values never leave this function unmasked
/// except a name on [`KNOWN_AI_NAMES`].
fn mask_provider(raw: &str) -> Option<ProviderCode> {
    let v = raw.trim();
    if v.is_empty() {
        return None;
    }
    let length = v.chars().count();
    let b = v.as_bytes();
    let is_code = b.len() == 27
        && b[0] == b'0'
        && b[1] == b'0'
        && (b[2] == b'1' || b[2] == b'2')
        && (b'1'..=b'4').contains(&b[3])
        && b.iter()
            .all(|c| c.is_ascii_digit() || c.is_ascii_uppercase());
    if is_code {
        let subject = Some(if b[2] == b'1' {
            ProviderSubject::Organisation
        } else {
            ProviderSubject::Individual
        });
        let service = match b[22] {
            b'1' => Some(ProviderService::Generation),
            b'2' => Some(ProviderService::Propagation),
            _ => None,
        };
        let shown = format!("{}{}{}", &v[..4], "*".repeat(18), &v[22..]);
        return Some(ProviderCode {
            shown,
            masked: true,
            form: ProviderCodeForm::StandardCode,
            subject,
            service,
            length,
        });
    }
    if let Some(name) = known_ai_name(v) {
        return Some(ProviderCode {
            shown: name,
            masked: false,
            form: ProviderCodeForm::Name,
            subject: None,
            service: None,
            length,
        });
    }
    // Fully hidden: even a few characters of a phone or ID number are too
    // many without a known layout to say which characters are safe.
    let shown = "*".repeat(length.min(32));
    Some(ProviderCode {
        shown,
        masked: true,
        form: ProviderCodeForm::Other,
        subject: None,
        service: None,
        length,
    })
}

// ── Label value parser ───────────────────────────────────────────────────

/// Parse a label value from a place that is meant to hold one (a keyed
/// chunk, `UserComment`, an `AIGC` XMP property). A value that is there but
/// cannot be read is reported as unreadable, without its contents.
fn parse_keyed(text: &str, carrier: LabelCarrier, found: &mut Found) {
    let t = trim_value(text);
    if t.is_empty() || found.full() {
        return;
    }
    if t.len() > MAX_LABEL_BYTES {
        found.push(RawLabel::unreadable(carrier, LabelNote::TooLarge));
        return;
    }
    match parse_json_label(t, false) {
        Some(label) => found.push(with_carrier(label, carrier)),
        None => {
            // The whole value is not one object: look for one inside it.
            let mut any = false;
            for obj in json_objects(t, &mut found.budget) {
                if let Some(label) = parse_json_label(obj, false) {
                    found.push(with_carrier(label, carrier));
                    any = true;
                }
            }
            if !any {
                found.push(RawLabel::unreadable(carrier, LabelNote::NotReadable));
            }
        }
    }
}

/// Look for a label inside text that may hold anything (a comment, an
/// unknown segment, a description, a generator's workflow). Only an object
/// that is plainly a label counts (see `parse_json_label`, `strict`), and
/// nothing is reported as unreadable here: ordinary JSON that happens to
/// say "AIGC" and "label" is not a label.
fn scan_text(text: &str, carrier: LabelCarrier, found: &mut Found) {
    if found.full() || !mentions_label(text) {
        return;
    }
    for obj in json_objects(text, &mut found.budget) {
        if let Some(label) = parse_json_label(obj, true) {
            found.push(with_carrier(label, carrier));
        }
    }
}

fn has_ci(text: &str, needle: &str) -> bool {
    text.as_bytes()
        .windows(needle.len())
        .any(|w| w.eq_ignore_ascii_case(needle.as_bytes()))
}

/// Text that may hold a label: worth looking for one.
fn mentions_label(text: &str) -> bool {
    has_ci(text, "ContentProducer") || (has_ci(text, "AIGC") && has_ci(text, "\"Label\""))
}

/// Text that names the label's own wrapper and fields: if no label can be
/// read from it, it is reported as unreadable.
fn names_label(text: &str) -> bool {
    has_ci(text, "\"AIGC\"") && (has_ci(text, "ContentProducer") || has_ci(text, "ProduceID"))
}

fn with_carrier(mut label: RawLabel, carrier: LabelCarrier) -> RawLabel {
    label.carrier = carrier;
    label
}

fn trim_value(text: &str) -> &str {
    text.trim_matches(|c: char| c == '\0' || c.is_whitespace())
}

/// Parse one JSON object as a label, with or without the `{"AIGC":{...}}`
/// wrapper. `None` when it is not JSON or has no label field.
///
/// `strict` is for places that may hold any JSON: there the object must
/// carry the `AIGC` wrapper, or a `Label` together with a maker field
/// (`ContentProducer` or `ProduceID`).
fn parse_json_label(text: &str, strict: bool) -> Option<RawLabel> {
    let value: serde_json::Value = serde_json::from_str(text.trim()).ok()?;
    let obj = value.as_object()?;
    let inner = obj
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("AIGC"))
        .map(|(_, v)| v);
    let unwrapped;
    let fields = match inner {
        Some(serde_json::Value::Object(o)) => o,
        Some(serde_json::Value::String(s)) if s.len() <= MAX_LABEL_BYTES => {
            unwrapped = serde_json::from_str::<serde_json::Value>(s).ok()?;
            unwrapped.as_object()?
        }
        Some(_) => return None,
        None => obj,
    };
    let mut label = RawLabel::unreadable(LabelCarrier::Xmp, LabelNote::NotReadable);
    label.notes.clear();
    let mut any = false;
    for (key, value) in fields {
        let text = match value {
            serde_json::Value::String(s) => s.clone(),
            serde_json::Value::Number(n) => n.to_string(),
            _ => continue,
        };
        let norm: String = key
            .chars()
            .filter(|c| !matches!(c, '_' | '-' | ' '))
            .flat_map(char::to_lowercase)
            .collect();
        let slot = match norm.as_str() {
            "label" => &mut label.label,
            "contentproducer" | "producer" => &mut label.producer,
            "produceid" | "producerid" => &mut label.produce_id,
            "reservedcode1" => &mut label.reserved1,
            "contentpropagator" | "propagator" => &mut label.propagator,
            "propagateid" | "propagatorid" => &mut label.propagate_id,
            "reservedcode2" => &mut label.reserved2,
            _ => continue,
        };
        if slot.is_none() {
            *slot = Some(text);
            any = true;
        }
    }
    if !any {
        return None;
    }
    if strict
        && inner.is_none()
        && !(label.label.is_some() && (label.producer.is_some() || label.produce_id.is_some()))
    {
        return None;
    }
    label.readable = true;
    Some(label)
}

/// The top-level `{...}` objects in `text`, found by brace matching that
/// skips braces inside JSON strings. At most 16, each at most
/// [`MAX_LABEL_BYTES`]. An unterminated or oversized object does not end
/// the search: the next `{` is tried, so a stray brace in binary data does
/// not hide a label after it. Every byte looked at is charged to the
/// file's work budget, which bounds the time a file of braces can take.
fn json_objects<'a>(text: &'a str, budget: &mut usize) -> Vec<&'a str> {
    let b = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while out.len() < 16 && *budget > 0 {
        let Some(off) = b[i.min(b.len())..].iter().position(|&c| c == b'{') else {
            break;
        };
        let start = i + off;
        let mut depth = 0usize;
        let mut in_str = false;
        let mut esc = false;
        let mut end = None;
        let mut j = start;
        while j < b.len() && j - start <= MAX_LABEL_BYTES && *budget > 0 {
            *budget -= 1;
            let c = b[j];
            if in_str {
                if esc {
                    esc = false;
                } else if c == b'\\' {
                    esc = true;
                } else if c == b'"' {
                    in_str = false;
                }
            } else if c == b'"' {
                in_str = true;
            } else if c == b'{' {
                depth += 1;
            } else if c == b'}' {
                depth -= 1;
                if depth == 0 {
                    end = Some(j);
                    break;
                }
            }
            j += 1;
        }
        match end {
            Some(e) => {
                out.push(&text[start..=e]);
                i = e + 1;
            }
            None => i = start + 1,
        }
    }
    out
}

// ── PNG ──────────────────────────────────────────────────────────────────

const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

fn walk_png(bytes: &[u8], found: &mut Found) {
    let mut pos = PNG_SIGNATURE.len();
    for _ in 0..MAX_CHUNKS {
        // length (4) + type (4) + crc (4)
        let Some(header) = bytes.get(pos..pos + 8) else {
            return;
        };
        let len = u32::from_be_bytes([header[0], header[1], header[2], header[3]]) as usize;
        let kind = &header[4..8];
        let start = pos + 8;
        let Some(end) = start.checked_add(len) else {
            return;
        };
        let Some(data) = bytes.get(start..end) else {
            return; // truncated or a length larger than the file
        };
        match kind {
            b"tEXt" => {
                if let Some((key, text)) = split_keyword(data) {
                    if text.len() > MAX_XMP_BYTES {
                        too_large_text(key, LabelCarrier::PngText, found);
                    } else {
                        png_text(key, &latin1(text), LabelCarrier::PngText, found);
                    }
                }
            }
            b"zTXt" => {
                if let Some((key, rest)) = split_keyword(data) {
                    // compression method (must be 0), then zlib data
                    if rest.first() == Some(&0) {
                        png_compressed(key, &rest[1..], LabelCarrier::PngCompressedText, found);
                    }
                }
            }
            b"iTXt" => png_itxt(data, found),
            b"eXIf" => {
                if let Some(exif) = exif_from_raw(data) {
                    read_exif(&exif, found);
                }
            }
            b"IEND" => return,
            k if k.eq_ignore_ascii_case(b"AIGC") => {
                if data.len() > MAX_LABEL_BYTES {
                    found.push(RawLabel::unreadable(
                        LabelCarrier::PngAigcChunk,
                        LabelNote::TooLarge,
                    ));
                } else {
                    parse_keyed(
                        &String::from_utf8_lossy(data),
                        LabelCarrier::PngAigcChunk,
                        found,
                    );
                }
            }
            _ => {}
        }
        pos = end + 4; // skip the CRC
    }
}

/// Keyword (1 to 79 Latin-1 bytes) and the rest, split at the first NUL.
fn split_keyword(data: &[u8]) -> Option<(&[u8], &[u8])> {
    let nul = data.iter().take(80).position(|&b| b == 0)?;
    Some((&data[..nul], &data[nul + 1..]))
}

fn latin1(bytes: &[u8]) -> String {
    bytes.iter().map(|&b| b as char).collect()
}

/// A text chunk too large to read: reported only when its keyword says it
/// is a label.
fn too_large_text(key: &[u8], carrier: LabelCarrier, found: &mut Found) {
    if is_aigc_keyword(key) || keyword_mentions_aigc(key) {
        found.push(RawLabel::unreadable(carrier, LabelNote::TooLarge));
    }
}

fn is_aigc_keyword(key: &[u8]) -> bool {
    key.eq_ignore_ascii_case(b"AIGC")
}

fn keyword_mentions_aigc(key: &[u8]) -> bool {
    key.windows(4).any(|w| w.eq_ignore_ascii_case(b"AIGC"))
}

const XMP_KEYWORD: &[u8] = b"XML:com.adobe.xmp";

fn png_text(key: &[u8], text: &str, carrier: LabelCarrier, found: &mut Found) {
    if key == XMP_KEYWORD {
        read_xmp(text, found);
    } else if is_aigc_keyword(key) {
        if text.len() > MAX_LABEL_BYTES {
            found.push(RawLabel::unreadable(carrier, LabelNote::TooLarge));
        } else {
            parse_keyed(text, carrier, found);
        }
    } else if keyword_mentions_aigc(key) {
        // Annex E a) asks only that the name contain "AIGC".
        parse_keyed(text, LabelCarrier::PngOtherText, found);
    } else if text.len() <= MAX_XMP_BYTES {
        scan_text(text, LabelCarrier::PngOtherText, found);
    }
}

fn png_compressed(key: &[u8], zdata: &[u8], carrier: LabelCarrier, found: &mut Found) {
    // Check the caps before inflating, not after.
    let is_xmp = key == XMP_KEYWORD;
    if (is_xmp && found.xmp_packets >= MAX_XMP_PACKETS) || (!is_xmp && found.full()) {
        return;
    }
    let natural = if is_xmp {
        MAX_XMP_BYTES
    } else {
        MAX_LABEL_BYTES
    };
    let cap = natural.min(found.budget);
    if cap == 0 {
        return;
    }
    let inflated = inflate_capped(zdata, cap);
    found.budget -= match &inflated {
        Inflated::Ok(text) => text.len().min(cap),
        _ => cap,
    };
    if cap < natural && matches!(inflated, Inflated::TooLarge) {
        return; // the file's work budget ran out: that says nothing of the value
    }
    match inflated {
        Inflated::Ok(text) => png_text(key, &text, carrier, found),
        Inflated::TooLarge if is_aigc_keyword(key) || keyword_mentions_aigc(key) => {
            found.push(RawLabel::unreadable(carrier, LabelNote::TooLarge));
        }
        Inflated::Failed if is_aigc_keyword(key) || keyword_mentions_aigc(key) => {
            found.push(RawLabel::unreadable(carrier, LabelNote::NotReadable));
        }
        _ => {}
    }
}

fn png_itxt(data: &[u8], found: &mut Found) {
    let carrier = LabelCarrier::PngInternationalText;
    let Some((key, rest)) = split_keyword(data) else {
        return;
    };
    // compression flag, compression method, language tag NUL, translated
    // keyword NUL, text
    let [flag, method, rest @ ..] = rest else {
        return;
    };
    let Some(lang_end) = rest.iter().position(|&b| b == 0) else {
        return;
    };
    let rest = &rest[lang_end + 1..];
    let Some(tk_end) = rest.iter().position(|&b| b == 0) else {
        return;
    };
    let text = &rest[tk_end + 1..];
    if *flag == 1 {
        if *method == 0 {
            png_compressed(key, text, carrier, found);
        }
    } else if text.len() > MAX_XMP_BYTES {
        too_large_text(key, carrier, found);
    } else {
        png_text(key, &String::from_utf8_lossy(text), carrier, found);
    }
}

enum Inflated {
    Ok(String),
    TooLarge,
    Failed,
}

/// Inflate zlib data, stopping at `cap` bytes of output.
fn inflate_capped(zdata: &[u8], cap: usize) -> Inflated {
    let mut out = Vec::new();
    let decoder = flate2::read::ZlibDecoder::new(zdata);
    match decoder.take(cap as u64 + 1).read_to_end(&mut out) {
        Ok(_) if out.len() > cap => Inflated::TooLarge,
        Ok(_) => Inflated::Ok(String::from_utf8_lossy(&out).into_owned()),
        Err(_) => Inflated::Failed,
    }
}

// ── JPEG ─────────────────────────────────────────────────────────────────

const JPEG_EXIF: &[u8] = b"Exif\0\0";
const JPEG_XMP: &[u8] = b"http://ns.adobe.com/xap/1.0/\0";
const JPEG_XMP_EXT: &[u8] = b"http://ns.adobe.com/xmp/extension/\0";

fn walk_jpeg(bytes: &[u8], found: &mut Found) {
    let mut pos = 2;
    let mut extended: HashMap<Vec<u8>, Vec<u8>> = HashMap::new();
    for _ in 0..MAX_CHUNKS {
        // Find the next marker, skipping fill bytes.
        let Some(&ff) = bytes.get(pos) else { break };
        if ff != 0xFF {
            break;
        }
        let mut m = pos + 1;
        while bytes.get(m) == Some(&0xFF) {
            m += 1;
        }
        let Some(&marker) = bytes.get(m) else { break };
        pos = m + 1;
        match marker {
            0xD8 | 0x01 | 0xD0..=0xD7 => continue, // no length
            0xD9 | 0xDA => break,                  // end, or image data starts
            _ => {}
        }
        let Some(lb) = bytes.get(pos..pos + 2) else {
            break;
        };
        let seg_len = u16::from_be_bytes([lb[0], lb[1]]) as usize;
        if seg_len < 2 {
            break;
        }
        let Some(payload) = bytes.get(pos + 2..pos + seg_len) else {
            break; // truncated
        };
        pos += seg_len;
        match marker {
            0xE1 if payload.starts_with(JPEG_EXIF) => {
                if let Some(exif) = exif_from_raw(&payload[JPEG_EXIF.len()..]) {
                    read_exif(&exif, found);
                }
            }
            0xE1 if payload.starts_with(JPEG_XMP) => {
                read_xmp(&String::from_utf8_lossy(&payload[JPEG_XMP.len()..]), found);
            }
            0xE1 if payload.starts_with(JPEG_XMP_EXT) => {
                collect_extended_xmp(&payload[JPEG_XMP_EXT.len()..], &mut extended);
            }
            0xE0..=0xEF => scan_text(
                &String::from_utf8_lossy(payload),
                LabelCarrier::JpegAppSegment,
                found,
            ),
            0xFE => scan_text(
                &String::from_utf8_lossy(payload),
                LabelCarrier::JpegComment,
                found,
            ),
            _ => {}
        }
    }
    let mut guids: Vec<_> = extended.into_iter().collect();
    guids.sort_by(|a, b| a.0.cmp(&b.0));
    for (_, packet) in guids.into_iter().take(MAX_XMP_PACKETS) {
        read_xmp(&String::from_utf8_lossy(&packet), found);
    }
}

/// Extended XMP: GUID (32), full length (4), offset (4), then data.
fn collect_extended_xmp(p: &[u8], parts: &mut HashMap<Vec<u8>, Vec<u8>>) {
    if p.len() < 40 {
        return;
    }
    let guid = p[..32].to_vec();
    let full = u32::from_be_bytes([p[32], p[33], p[34], p[35]]) as usize;
    let offset = u32::from_be_bytes([p[36], p[37], p[38], p[39]]) as usize;
    let data = &p[40..];
    if full > MAX_XMP_BYTES || (parts.len() >= MAX_XMP_PACKETS && !parts.contains_key(&guid)) {
        return;
    }
    let Some(end) = offset.checked_add(data.len()) else {
        return;
    };
    if end > full {
        return;
    }
    let buf = parts.entry(guid).or_insert_with(|| vec![b' '; full]);
    if buf.len() == full {
        buf[offset..end].copy_from_slice(data);
    }
}

// ── EXIF ─────────────────────────────────────────────────────────────────

fn exif_reader() -> exif::Reader {
    let mut r = exif::Reader::new();
    r.continue_on_error(true);
    r
}

fn exif_from_raw(tiff: &[u8]) -> Option<exif::Exif> {
    if tiff.len() > MAX_EXIF_BYTES {
        return None;
    }
    match exif_reader().read_raw(tiff.to_vec()) {
        Ok(e) => Some(e),
        Err(exif::Error::PartialResult(p)) => Some(p.into_inner().0),
        Err(_) => None,
    }
}

const XP_COMMENT: exif::Tag = exif::Tag(exif::Context::Tiff, 0x9C9C);

fn read_exif(exif: &exif::Exif, found: &mut Found) {
    for f in exif.fields() {
        if f.ifd_num != exif::In::PRIMARY {
            continue;
        }
        if f.tag == exif::Tag::UserComment {
            if let exif::Value::Undefined(bytes, _) = &f.value {
                let text = decode_user_comment(bytes, exif.little_endian());
                // UserComment holds many things (camera notes, generator
                // settings). It is read as a label place only when it names
                // the label's wrapper and fields; otherwise it is scanned
                // like any other text.
                if names_label(&text) {
                    parse_keyed(&text, LabelCarrier::ExifUserComment, found);
                } else {
                    scan_text(&text, LabelCarrier::ExifUserComment, found);
                }
            }
        } else if f.tag == exif::Tag::ImageDescription {
            if let exif::Value::Ascii(parts) = &f.value {
                let joined: Vec<u8> = parts.concat();
                scan_text(
                    &String::from_utf8_lossy(&joined),
                    LabelCarrier::ExifImageDescription,
                    found,
                );
            }
        } else if f.tag == XP_COMMENT {
            if let exif::Value::Byte(bytes) = &f.value {
                scan_text(&utf16(bytes, true), LabelCarrier::ExifXpComment, found);
            }
        }
    }
}

/// `UserComment`: an 8-byte character code, then the text.
fn decode_user_comment(bytes: &[u8], little_endian: bool) -> String {
    if bytes.len() < 8 {
        return String::from_utf8_lossy(bytes).into_owned();
    }
    let (code, rest) = bytes.split_at(8);
    match code {
        b"UNICODE\0" => {
            if rest.starts_with(&[0xFF, 0xFE]) {
                utf16(&rest[2..], true)
            } else if rest.starts_with(&[0xFE, 0xFF]) {
                utf16(&rest[2..], false)
            } else {
                utf16(rest, little_endian)
            }
        }
        b"ASCII\0\0\0" | b"JIS\0\0\0\0\0" | [0, 0, 0, 0, 0, 0, 0, 0] => {
            String::from_utf8_lossy(rest).into_owned()
        }
        // No character code: some writers put the text straight in.
        _ => String::from_utf8_lossy(bytes).into_owned(),
    }
}

fn utf16(bytes: &[u8], little_endian: bool) -> String {
    let units = bytes.chunks_exact(2).map(|c| {
        if little_endian {
            u16::from_le_bytes([c[0], c[1]])
        } else {
            u16::from_be_bytes([c[0], c[1]])
        }
    });
    char::decode_utf16(units)
        .map(|r| r.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect()
}

// ── XMP ──────────────────────────────────────────────────────────────────

/// Find XMP packets by their markers in a file of a type this module does
/// not walk (TIFF tag 700, WebP `XMP ` chunk, GIF, HEIF): the packet is
/// stored as plain text in all of them.
fn scan_xmp_packets(bytes: &[u8], found: &mut Found) {
    const OPEN: &[u8] = b"<x:xmpmeta";
    const CLOSE: &[u8] = b"</x:xmpmeta>";
    let mut from = 0;
    for _ in 0..MAX_XMP_PACKETS {
        let Some(start) = find(&bytes[from..], OPEN).map(|i| from + i) else {
            return;
        };
        let limit = (start + MAX_XMP_BYTES).min(bytes.len());
        let Some(end) = find(&bytes[start..limit], CLOSE).map(|i| start + i + CLOSE.len()) else {
            return;
        };
        read_xmp(&String::from_utf8_lossy(&bytes[start..end]), found);
        from = end;
    }
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

/// Read one XMP packet. Properties are matched by namespace URI, not by
/// prefix, in element form (with or without `rdf:Alt`) and attribute form.
fn read_xmp(packet: &str, found: &mut Found) {
    if packet.len() > MAX_XMP_BYTES || found.xmp_packets >= MAX_XMP_PACKETS {
        return;
    }
    found.xmp_packets += 1;
    // An element name whose closing tag is not in the rest of the packet:
    // it will not be there for any later copy either, so it is never
    // searched for again (linear time on a packet of unclosed tags).
    let mut unclosed: Vec<String> = Vec::new();
    let mut wanted_seen = 0usize;
    let ns = namespaces(packet);
    let tc260: Vec<&str> = prefixes_for(&ns, TC260_NS);
    let iptc: Vec<&str> = prefixes_for(&ns, IPTC_EXT_NS);
    let mut pos = 0;
    let b = packet.as_bytes();
    while let Some(lt) = packet[pos..].find('<').map(|i| pos + i) {
        let rest = &packet[lt..];
        if rest.starts_with("<!--") {
            pos = rest.find("-->").map_or(b.len(), |i| lt + i + 3);
            continue;
        }
        if rest.starts_with("<?") || rest.starts_with("<!") || rest.starts_with("</") {
            pos = rest.find('>').map_or(b.len(), |i| lt + i + 1);
            continue;
        }
        let Some(gt) = tag_end(rest).map(|i| lt + i) else {
            return;
        };
        let tag = &packet[lt + 1..gt];
        let self_closing = tag.ends_with('/');
        let tag = tag.trim_end_matches('/');
        let name_end = tag.find(|c: char| c.is_whitespace()).unwrap_or(tag.len());
        let qname = &tag[..name_end];
        // Attribute form.
        for (aname, avalue) in attributes(&tag[name_end..]) {
            if wanted_seen < MAX_XMP_PROPERTIES && is_wanted(aname, &tc260, &iptc, &ns) {
                wanted_seen += 1;
                xmp_property(aname, &unescape(avalue), &tc260, &iptc, &ns, found);
            }
        }
        // Element form.
        if !self_closing
            && !qname.is_empty()
            && wanted_seen < MAX_XMP_PROPERTIES
            && !unclosed.iter().any(|u| u == qname)
            && is_wanted(qname, &tc260, &iptc, &ns)
        {
            wanted_seen += 1;
            let close = format!("</{qname}");
            match packet[gt + 1..].find(&close) {
                Some(ci) => {
                    let inner = &packet[gt + 1..gt + 1 + ci];
                    let text = first_text(inner);
                    xmp_property(qname, &unescape(text), &tc260, &iptc, &ns, found);
                    pos = gt + 1 + ci;
                    continue;
                }
                None => unclosed.push(qname.to_string()),
            }
        }
        pos = gt + 1;
    }
}

/// The end of a tag, skipping `>` inside quoted attribute values.
fn tag_end(rest: &str) -> Option<usize> {
    let mut quote = None;
    for (i, c) in rest.char_indices().skip(1) {
        match (quote, c) {
            (None, '"' | '\'') => quote = Some(c),
            (Some(q), c) if c == q => quote = None,
            (None, '>') => return Some(i),
            _ => {}
        }
    }
    None
}

/// `name="value"` pairs of a tag.
fn attributes(s: &str) -> Vec<(&str, &str)> {
    let mut out = Vec::new();
    let mut rest = s;
    while let Some(eq) = rest.find('=') {
        let name = rest[..eq].trim();
        let after = rest[eq + 1..].trim_start();
        let Some(q) = after.chars().next().filter(|c| *c == '"' || *c == '\'') else {
            break;
        };
        let Some(close) = after[1..].find(q) else {
            break;
        };
        out.push((name, &after[1..1 + close]));
        rest = &after[1 + close + 1..];
        if out.len() > 4096 {
            break;
        }
    }
    out
}

/// Every `xmlns:prefix="uri"` and `xmlns="uri"` in the packet. Prefix
/// scoping is ignored: a prefix bound to a namespace anywhere counts.
fn namespaces(packet: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(i) = packet[from..].find("xmlns").map(|i| from + i) {
        let rest = &packet[i + 5..];
        let (prefix, after) = match rest.strip_prefix(':') {
            Some(r) => {
                let end = r
                    .find(|c: char| c == '=' || c.is_whitespace())
                    .unwrap_or(r.len());
                (r[..end].to_string(), &r[end..])
            }
            None => (String::new(), rest),
        };
        from = i + 5;
        let after = after.trim_start();
        let Some(after) = after.strip_prefix('=') else {
            continue;
        };
        let after = after.trim_start();
        let Some(q) = after.chars().next().filter(|c| *c == '"' || *c == '\'') else {
            continue;
        };
        let Some(close) = after[1..].find(q) else {
            continue;
        };
        out.push((prefix, after[1..1 + close].trim().to_string()));
        if out.len() > 1024 {
            break;
        }
    }
    out
}

fn prefixes_for<'a>(ns: &'a [(String, String)], uri: &str) -> Vec<&'a str> {
    ns.iter()
        .filter(|(_, u)| u == uri)
        .map(|(p, _)| p.as_str())
        .collect()
}

fn split_qname(qname: &str) -> (&str, &str) {
    match qname.split_once(':') {
        Some((p, l)) => (p, l),
        None => ("", qname),
    }
}

fn is_wanted(qname: &str, tc260: &[&str], iptc: &[&str], ns: &[(String, String)]) -> bool {
    let (prefix, local) = split_qname(qname);
    if prefix == "xmlns" || qname == "xmlns" {
        return false;
    }
    // The local name is tested first: it is cheap, and a packet can bind
    // many prefixes.
    (local == "AIGC" && tc260.contains(&prefix))
        || (IPTC_AI_FIELDS.contains(&local) && iptc.contains(&prefix))
        || other_ns_aigc(prefix, local, tc260, ns)
}

/// A property in another namespace whose local name contains `AIGC`
/// (Annex E a only asks that the name contain it).
fn other_ns_aigc(prefix: &str, local: &str, tc260: &[&str], ns: &[(String, String)]) -> bool {
    local
        .as_bytes()
        .windows(4)
        .any(|w| w.eq_ignore_ascii_case(b"AIGC"))
        && !prefix.is_empty()
        && !tc260.contains(&prefix)
        && ns.iter().any(|(p, _)| p == prefix)
}

const IPTC_AI_FIELDS: [&str; 4] = [
    "AISystemUsed",
    "AISystemVersionUsed",
    "AIPromptInformation",
    "AIPromptWriterName",
];

fn xmp_property(
    qname: &str,
    value: &str,
    tc260: &[&str],
    iptc: &[&str],
    ns: &[(String, String)],
    found: &mut Found,
) {
    let (prefix, local) = split_qname(qname);
    if prefix == "xmlns" || qname == "xmlns" {
        return;
    }
    if local == "AIGC" && tc260.contains(&prefix) {
        parse_keyed(value, LabelCarrier::Xmp, found);
    } else if iptc.contains(&prefix) {
        let v = trim_value(value);
        if v.is_empty() {
            return;
        }
        let iptc = &mut found.iptc;
        match local {
            "AISystemUsed" => iptc.system = iptc.system.take().or_else(|| Some(cut(v))),
            "AISystemVersionUsed" => iptc.version = iptc.version.take().or_else(|| Some(cut(v))),
            "AIPromptInformation" => iptc.prompt = iptc.prompt.or(Some(v.chars().count())),
            "AIPromptWriterName" => iptc.writer = iptc.writer.or(Some(v.chars().count())),
            _ => {}
        }
    } else if other_ns_aigc(prefix, local, tc260, ns) {
        parse_keyed(value, LabelCarrier::XmpOtherNamespace, found);
    }
}

/// Printable text, cut at [`MAX_IPTC_TEXT`] characters (kept inside the
/// module only; see `ShownValue`).
fn cut(v: &str) -> String {
    v.chars()
        .filter(|c| !c.is_control())
        .take(MAX_IPTC_TEXT)
        .collect()
}

/// The first non-empty text inside an element (so an `rdf:Alt` gives its
/// first `rdf:li`). CDATA is read as text.
fn first_text(inner: &str) -> &str {
    let mut rest = inner;
    loop {
        if let Some(cdata) = rest.strip_prefix("<![CDATA[") {
            let end = cdata.find("]]>").unwrap_or(cdata.len());
            let t = cdata[..end].trim();
            if !t.is_empty() {
                return t;
            }
            rest = cdata.get(end + 3..).unwrap_or("");
            continue;
        }
        let lt = rest.find('<').unwrap_or(rest.len());
        let t = rest[..lt].trim();
        if !t.is_empty() {
            return t;
        }
        if lt >= rest.len() {
            return "";
        }
        rest = &rest[lt..];
        if rest.starts_with("<![CDATA[") {
            continue;
        }
        match tag_end(rest) {
            Some(gt) => rest = &rest[gt + 1..],
            None => return "",
        }
    }
}

/// XML entities: the five named ones and numeric references.
fn unescape(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp..];
        let Some(semi) = after.bytes().take(12).position(|b| b == b';') else {
            out.push('&');
            rest = &after[1..];
            continue;
        };
        let ent = &after[1..semi];
        let ch = match ent {
            "quot" => Some('"'),
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "apos" => Some('\''),
            _ => ent
                .strip_prefix("#x")
                .or_else(|| ent.strip_prefix("#X"))
                .and_then(|h| u32::from_str_radix(h, 16).ok())
                .or_else(|| ent.strip_prefix('#').and_then(|d| d.parse().ok()))
                .and_then(char::from_u32),
        };
        match ch {
            Some(c) => {
                out.push(c);
                rest = &after[semi + 1..];
            }
            None => {
                out.push('&');
                rest = &after[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    //! Every fixture is built here from synthetic bytes. The provider code
    //! below is made up: `SENTINEL0123456789` stands in for the 18 identity
    //! characters, so any leak of it is easy to find.
    use super::*;
    use std::io::Write;

    /// Individual provider (subject 2, citizen ID binding 1), generation
    /// service, model 0100. 27 characters.
    const CODE: &str = "0021SENTINEL012345678910100";
    const ORG_CODE: &str = "0011SENTINEL987654321020200";
    const PRODUCE_ID: &str = "PRODUCEIDSECRET123";
    const RESERVED: &str = "e862483430d978cbf828b8b24296ef9328d843a0";
    const SECRETS: [&str; 5] = [
        "SENTINEL",
        "0123456789",
        "9876543210",
        "PRODUCEIDSECRET",
        "e862483430d9",
    ];

    fn bare(label: &str) -> String {
        format!(
            r#"{{"Label":"{label}","ContentProducer":"{CODE}","ProduceID":"{PRODUCE_ID}","ReservedCode1":"{RESERVED}","ContentPropagator":"{CODE}","PropagateID":"{PRODUCE_ID}","ReservedCode2":""}}"#
        )
    }

    fn wrapped(label: &str) -> String {
        format!(r#"{{"AIGC":{}}}"#, bare(label))
    }

    // ── PNG builders ──

    fn chunk(kind: &[u8], data: &[u8]) -> Vec<u8> {
        let mut out = (data.len() as u32).to_be_bytes().to_vec();
        out.extend_from_slice(kind);
        out.extend_from_slice(data);
        let mut h = crc32fast::Hasher::new();
        h.update(kind);
        h.update(data);
        out.extend_from_slice(&h.finalize().to_be_bytes());
        out
    }

    /// A PNG with the given chunks after the image data, as a generator
    /// that adds its label last would write it.
    fn png(extra: &[Vec<u8>]) -> Vec<u8> {
        let mut out = PNG_SIGNATURE.to_vec();
        let mut ihdr = Vec::new();
        ihdr.extend_from_slice(&1u32.to_be_bytes());
        ihdr.extend_from_slice(&1u32.to_be_bytes());
        ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
        out.extend(chunk(b"IHDR", &ihdr));
        out.extend(chunk(b"IDAT", &zlib(&[0, 10, 20, 30])));
        for c in extra {
            out.extend_from_slice(c);
        }
        out.extend(chunk(b"IEND", &[]));
        out
    }

    fn zlib(data: &[u8]) -> Vec<u8> {
        let mut e = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        e.write_all(data).unwrap();
        e.finish().unwrap()
    }

    fn text(key: &str, value: &str) -> Vec<u8> {
        let mut d = key.as_bytes().to_vec();
        d.push(0);
        d.extend_from_slice(value.as_bytes());
        chunk(b"tEXt", &d)
    }

    fn ztxt(key: &str, value: &str) -> Vec<u8> {
        let mut d = key.as_bytes().to_vec();
        d.extend_from_slice(&[0, 0]);
        d.extend(zlib(value.as_bytes()));
        chunk(b"zTXt", &d)
    }

    fn itxt(key: &str, value: &str, compressed: bool) -> Vec<u8> {
        let mut d = key.as_bytes().to_vec();
        d.extend_from_slice(&[0, u8::from(compressed), 0]);
        d.extend_from_slice(b"zh\0\0");
        if compressed {
            d.extend(zlib(value.as_bytes()));
        } else {
            d.extend_from_slice(value.as_bytes());
        }
        chunk(b"iTXt", &d)
    }

    // ── EXIF and JPEG builders ──

    /// A little-endian TIFF block: IFD0 points to an Exif IFD holding one
    /// `UserComment`.
    fn tiff_user_comment(comment: &[u8]) -> Vec<u8> {
        let mut t = b"II*\0".to_vec();
        t.extend_from_slice(&8u32.to_le_bytes());
        // IFD0 at 8: one entry, ExifIFDPointer -> 26
        t.extend_from_slice(&1u16.to_le_bytes());
        t.extend_from_slice(&0x8769u16.to_le_bytes());
        t.extend_from_slice(&4u16.to_le_bytes());
        t.extend_from_slice(&1u32.to_le_bytes());
        t.extend_from_slice(&26u32.to_le_bytes());
        t.extend_from_slice(&0u32.to_le_bytes());
        // Exif IFD at 26: one entry, UserComment -> 44
        t.extend_from_slice(&1u16.to_le_bytes());
        t.extend_from_slice(&0x9286u16.to_le_bytes());
        t.extend_from_slice(&7u16.to_le_bytes());
        t.extend_from_slice(&(comment.len() as u32).to_le_bytes());
        t.extend_from_slice(&44u32.to_le_bytes());
        t.extend_from_slice(&0u32.to_le_bytes());
        assert_eq!(t.len(), 44);
        t.extend_from_slice(comment);
        t
    }

    fn ascii_comment(s: &str) -> Vec<u8> {
        let mut c = b"ASCII\0\0\0".to_vec();
        c.extend_from_slice(s.as_bytes());
        c
    }

    fn segment(marker: u8, payload: &[u8]) -> Vec<u8> {
        let mut s = vec![0xFF, marker];
        s.extend_from_slice(&((payload.len() + 2) as u16).to_be_bytes());
        s.extend_from_slice(payload);
        s
    }

    fn jpeg(segments: &[Vec<u8>]) -> Vec<u8> {
        let mut out = vec![0xFF, 0xD8];
        for s in segments {
            out.extend_from_slice(s);
        }
        out.extend(segment(0xDA, &[1, 1, 0, 0, 63, 0]));
        out.extend_from_slice(&[0x12, 0x34, 0xFF, 0x00, 0x56]);
        out.extend_from_slice(&[0xFF, 0xD9]);
        out
    }

    fn app1_exif(tiff: &[u8]) -> Vec<u8> {
        let mut p = JPEG_EXIF.to_vec();
        p.extend_from_slice(tiff);
        segment(0xE1, &p)
    }

    fn app1_xmp(packet: &str) -> Vec<u8> {
        let mut p = JPEG_XMP.to_vec();
        p.extend_from_slice(packet.as_bytes());
        segment(0xE1, &p)
    }

    /// An XMP packet as JPEG extended XMP, split over as many segments as
    /// it needs.
    fn app1_xmp_ext(packet: &str) -> Vec<u8> {
        let data = packet.as_bytes();
        let mut out = Vec::new();
        for (n, part) in data.chunks(60_000).enumerate() {
            let mut p = JPEG_XMP_EXT.to_vec();
            p.extend_from_slice(&[b'A'; 32]);
            p.extend_from_slice(&(data.len() as u32).to_be_bytes());
            p.extend_from_slice(&((n * 60_000) as u32).to_be_bytes());
            p.extend_from_slice(part);
            out.extend(segment(0xE1, &p));
        }
        out
    }

    fn xmp(body: &str, ns: &str) -> String {
        format!(
            r#"<?xpacket begin="" id="W5M0MpCehiHzreSzNTczkc9d"?><x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"><rdf:Description rdf:about="" {ns}>{body}</rdf:Description></rdf:RDF></x:xmpmeta><?xpacket end="w"?>"#
        )
    }

    fn xml_escape(s: &str) -> String {
        s.replace('&', "&amp;")
            .replace('"', "&quot;")
            .replace('<', "&lt;")
    }

    fn only(found: &Option<DeclaredAiLabels>) -> &AiLabel {
        let f = found.as_ref().expect("a label");
        assert_eq!(f.labels.len(), 1, "one label");
        &f.labels[0]
    }

    fn assert_masked(found: &Option<DeclaredAiLabels>) {
        let json = serde_json::to_string(found).unwrap();
        let debug = format!("{found:?}");
        let pretty = serde_json::to_string_pretty(found).unwrap();
        for s in SECRETS {
            assert!(!json.contains(s), "{s} in JSON: {json}");
            assert!(!debug.contains(s), "{s} in Debug: {debug}");
            assert!(!pretty.contains(s), "{s} in pretty JSON");
        }
    }

    fn assert_standard_label(l: &AiLabel, carrier: LabelCarrier) {
        assert_eq!(l.scheme, "cnGb45438");
        assert_eq!(l.found_in, carrier);
        assert!(l.readable);
        assert_eq!(l.label_value.as_deref(), Some("1"));
        assert_eq!(l.label_says.as_deref(), Some("made by AI"));
        let p = l.content_producer.as_ref().unwrap();
        assert_eq!(p.shown, "0021******************10100");
        assert!(p.masked);
        assert_eq!(p.form, ProviderCodeForm::StandardCode);
        assert_eq!(p.subject, Some(ProviderSubject::Individual));
        assert_eq!(p.service, Some(ProviderService::Generation));
        assert_eq!(p.length, 27);
        assert_eq!(l.shared_by_maker, Some(true));
        assert_eq!(l.produce_id, Some(HiddenValue { length: 18 }));
        assert_eq!(l.reserved_code1, Some(HiddenValue { length: 40 }));
        assert_eq!(l.reserved_code2, None, "an empty value is not reported");
    }

    // ── Carriers ──

    #[test]
    fn png_text_chunk_after_the_image_data() {
        let found = read_bytes(&png(&[text("AIGC", &wrapped("1"))]));
        assert_standard_label(only(&found), LabelCarrier::PngText);
        assert!(only(&found).notes.is_empty());
        assert_masked(&found);
    }

    #[test]
    fn png_text_chunk_past_64_kb() {
        // metadata.rs scans only the first 64 KB; this reader walks it all.
        let filler = text("Comment", &"x".repeat(200 * 1024));
        let found = read_bytes(&png(&[filler, text("AIGC", &wrapped("1"))]));
        assert_standard_label(only(&found), LabelCarrier::PngText);
    }

    #[test]
    fn png_compressed_and_international_text() {
        let z = read_bytes(&png(&[ztxt("AIGC", &wrapped("1"))]));
        assert_standard_label(only(&z), LabelCarrier::PngCompressedText);
        let i = read_bytes(&png(&[itxt("AIGC", &wrapped("1"), false)]));
        assert_standard_label(only(&i), LabelCarrier::PngInternationalText);
        let ic = read_bytes(&png(&[itxt("AIGC", &wrapped("1"), true)]));
        assert_standard_label(only(&ic), LabelCarrier::PngInternationalText);
        assert_masked(&z);
        assert_masked(&i);
        assert_masked(&ic);
    }

    #[test]
    fn png_exif_chunk_user_comment() {
        let tiff = tiff_user_comment(&ascii_comment(&wrapped("1")));
        let found = read_bytes(&png(&[chunk(b"eXIf", &tiff)]));
        assert_standard_label(only(&found), LabelCarrier::ExifUserComment);
        assert_masked(&found);
    }

    #[test]
    fn png_chunk_of_type_aigc() {
        let found = read_bytes(&png(&[chunk(b"AIGC", wrapped("1").as_bytes())]));
        let l = only(&found);
        assert_eq!(l.found_in, LabelCarrier::PngAigcChunk);
        assert_eq!(l.notes, vec![LabelNote::UnusualLocation]);
    }

    #[test]
    fn jpeg_user_comment_ascii_and_unicode() {
        let a = read_bytes(&jpeg(&[app1_exif(&tiff_user_comment(&ascii_comment(
            &wrapped("1"),
        )))]));
        assert_standard_label(only(&a), LabelCarrier::ExifUserComment);
        let mut u = b"UNICODE\0".to_vec();
        for unit in wrapped("1").encode_utf16() {
            u.extend_from_slice(&unit.to_le_bytes());
        }
        let b = read_bytes(&jpeg(&[app1_exif(&tiff_user_comment(&u))]));
        assert_standard_label(only(&b), LabelCarrier::ExifUserComment);
        assert_masked(&a);
        assert_masked(&b);
    }

    #[test]
    fn user_comment_without_a_label_is_ignored() {
        let c = ascii_comment("Steps: 30, Sampler: Euler a, CFG scale: 7");
        assert_eq!(
            read_bytes(&jpeg(&[app1_exif(&tiff_user_comment(&c))])),
            None
        );
    }

    #[test]
    fn xmp_matched_by_namespace_not_prefix() {
        let ns = format!(r#"xmlns:odd="{TC260_NS}""#);
        let body = format!("<odd:AIGC>{}</odd:AIGC>", xml_escape(&bare("1")));
        let found = read_bytes(&jpeg(&[app1_xmp(&xmp(&body, &ns))]));
        assert_standard_label(only(&found), LabelCarrier::Xmp);
        assert_masked(&found);
    }

    #[test]
    fn xmp_attribute_form_and_rdf_alt() {
        let ns = format!(
            r#"xmlns:TC260="{TC260_NS}" TC260:AIGC="{}""#,
            xml_escape(&bare("1"))
        );
        let attr = read_bytes(&jpeg(&[app1_xmp(&xmp("", &ns))]));
        assert_standard_label(only(&attr), LabelCarrier::Xmp);

        let ns = format!(r#"xmlns:t="{TC260_NS}""#);
        let body = format!(
            r#"<t:AIGC><rdf:Alt><rdf:li xml:lang="x-default">{}</rdf:li></rdf:Alt></t:AIGC>"#,
            xml_escape(&bare("1"))
        );
        let alt = read_bytes(&png(&[itxt("XML:com.adobe.xmp", &xmp(&body, &ns), true)]));
        assert_standard_label(only(&alt), LabelCarrier::Xmp);
    }

    #[test]
    fn tc260_prefix_bound_to_another_namespace_is_not_the_label() {
        let ns = r#"xmlns:TC260="http://example.org/other/""#;
        let body = format!("<TC260:Note>{}</TC260:Note>", xml_escape(&bare("1")));
        assert_eq!(read_bytes(&jpeg(&[app1_xmp(&xmp(&body, ns))])), None);
    }

    #[test]
    fn xmp_aigc_property_in_another_namespace_is_flagged() {
        let ns = r#"xmlns:v="http://example.org/vendor/""#;
        let body = format!("<v:AIGCLabel>{}</v:AIGCLabel>", xml_escape(&wrapped("2")));
        let found = read_bytes(&jpeg(&[app1_xmp(&xmp(&body, ns))]));
        let l = only(&found);
        assert_eq!(l.found_in, LabelCarrier::XmpOtherNamespace);
        assert_eq!(l.label_says.as_deref(), Some("may have been made by AI"));
        assert_eq!(l.notes, vec![LabelNote::UnusualLocation]);
    }

    #[test]
    fn xmp_in_a_file_of_another_type() {
        // A WebP-like container: the packet is plain text inside it.
        let ns = format!(r#"xmlns:TC260="{TC260_NS}""#);
        let body = format!("<TC260:AIGC>{}</TC260:AIGC>", xml_escape(&bare("3")));
        let mut f = b"RIFF\0\0\0\0WEBPXMP ".to_vec();
        f.extend_from_slice(xmp(&body, &ns).as_bytes());
        let found = read_bytes(&f);
        assert_eq!(
            only(&found).label_says.as_deref(),
            Some("suspected of being made by AI")
        );
    }

    #[test]
    fn jpeg_comment_and_app11_catch_all() {
        let com = read_bytes(&jpeg(&[segment(0xFE, wrapped("1").as_bytes())]));
        let l = only(&com);
        assert_eq!(l.found_in, LabelCarrier::JpegComment);
        assert_eq!(l.notes, vec![LabelNote::UnusualLocation]);
        let mut app11 = b"JP\0\0\0\0\0\x01junk ".to_vec();
        app11.extend_from_slice(wrapped("1").as_bytes());
        let app = read_bytes(&jpeg(&[segment(0xEB, &app11)]));
        assert_eq!(only(&app).found_in, LabelCarrier::JpegAppSegment);
        assert_masked(&com);
        assert_masked(&app);
    }

    // ── Parser ──

    #[test]
    fn wrapper_and_no_wrapper_and_numeric_label() {
        let w = read_bytes(&png(&[text("AIGC", &wrapped("1"))]));
        let b = read_bytes(&png(&[text("AIGC", &bare("1"))]));
        assert_eq!(w, b);
        let numeric =
            r#"{"AIGC":{"Label":1,"ContentProducer":"kling","ProduceID":"x1"}}"#.to_string();
        let n = read_bytes(&png(&[text("AIGC", &numeric)]));
        let l = only(&n);
        assert_eq!(l.label_value.as_deref(), Some("1"));
        let p = l.content_producer.as_ref().unwrap();
        assert_eq!(
            (p.shown.as_str(), p.masked, p.form),
            ("kling", false, ProviderCodeForm::Name)
        );
        assert_eq!(l.shared_by_maker, None, "no platform fields");
    }

    #[test]
    fn lower_camel_case_keys_and_a_string_wrapper() {
        let v = format!(r#"{{"aigc":"{{\"label\":\"1\",\"contentProducer\":\"{CODE}\"}}"}}"#);
        let found = read_bytes(&png(&[text("AIGC", &v)]));
        assert_eq!(only(&found).label_value.as_deref(), Some("1"));
        assert_masked(&found);
    }

    #[test]
    fn a_platform_rewrite_is_not_shared_by_the_maker() {
        let v = format!(
            r#"{{"AIGC":{{"Label":"1","ContentProducer":"{CODE}","ProduceID":"a","ContentPropagator":"{ORG_CODE}","PropagateID":"b"}}}}"#
        );
        let found = read_bytes(&png(&[text("AIGC", &v)]));
        let l = only(&found);
        assert_eq!(l.shared_by_maker, Some(false));
        let p = l.content_propagator.as_ref().unwrap();
        assert_eq!(p.shown, "0011******************20200");
        assert_eq!(p.subject, Some(ProviderSubject::Organisation));
        assert_eq!(p.service, Some(ProviderService::Propagation));
        assert_masked(&found);
    }

    #[test]
    fn other_values_are_masked_too() {
        // 29 characters, so not the standard layout; and a phone-like value.
        let v = r#"{"Label":"1","ContentProducer":"00114657840300SENTINEL0123456","ContentPropagator":"13800SENTINEL"}"#;
        let found = read_bytes(&png(&[text("AIGC", v)]));
        let l = only(&found);
        let p = l.content_producer.as_ref().unwrap();
        assert_eq!(p.form, ProviderCodeForm::Other);
        assert!(p.masked);
        assert_eq!(p.shown, "*".repeat(29), "fully hidden");
        assert_eq!(
            l.content_propagator.as_ref().unwrap().form,
            ProviderCodeForm::Other
        );
        assert_masked(&found);
    }

    #[test]
    fn two_labels_that_agree_and_two_that_disagree() {
        let tiff = tiff_user_comment(&ascii_comment(&wrapped("1")));
        let agree =
            read_bytes(&png(&[text("AIGC", &wrapped("1")), chunk(b"eXIf", &tiff)])).unwrap();
        assert_eq!(agree.labels.len(), 2);
        assert!(agree.more_than_one_label);
        assert!(!agree.labels_disagree);

        let differ = read_bytes(&png(&[
            text("AIGC", &wrapped("1")),
            ztxt("AIGC", &wrapped("3")),
        ]))
        .unwrap();
        assert!(differ.more_than_one_label);
        assert!(differ.labels_disagree);
        assert_masked(&Some(differ));
    }

    #[test]
    fn a_non_standard_value_and_characters() {
        let v = r#"{"Label":"AIGC","ContentProducer":"Kling AI"}"#;
        let found = read_bytes(&png(&[text("AIGC", v)]));
        let l = only(&found);
        assert_eq!(l.label_value, None, "a non-standard value is not copied");
        assert_eq!(l.other_label_value, Some(HiddenValue { length: 4 }));
        assert_eq!(l.content_producer.as_ref().unwrap().shown, "Kling AI");
        assert_eq!(l.label_says.as_deref(), Some("not a standard label value"));
        assert!(l.notes.contains(&LabelNote::NotAStandardLabelValue));
        assert!(
            l.notes.contains(&LabelNote::CharactersOutsideStandardSet),
            "space"
        );
    }

    #[test]
    fn an_unreadable_label_is_reported_without_its_contents() {
        let v = format!(r#"{{"AIGC":{{"Label":"1","ContentProducer":"{CODE}""#); // cut short
        let found = read_bytes(&png(&[text("AIGC", &v)]));
        let l = only(&found);
        assert!(!l.readable);
        assert_eq!(l.notes, vec![LabelNote::NotReadable]);
        assert_eq!(l.content_producer, None);
        assert_masked(&found);
    }

    #[test]
    fn iptc_ai_fields() {
        let ns = format!(r#"xmlns:Iptc4xmpExt="{IPTC_EXT_NS}""#);
        let body = "<Iptc4xmpExt:AISystemUsed>Example Model</Iptc4xmpExt:AISystemUsed>\
             <Iptc4xmpExt:AISystemVersionUsed>2.1</Iptc4xmpExt:AISystemVersionUsed>\
             <Iptc4xmpExt:AIPromptInformation>a red SENTINEL boat</Iptc4xmpExt:AIPromptInformation>\
             <Iptc4xmpExt:AIPromptWriterName>SENTINEL Person</Iptc4xmpExt:AIPromptWriterName>";
        let found = read_bytes(&jpeg(&[app1_xmp(&xmp(body, &ns))])).unwrap();
        assert!(found.labels.is_empty());
        assert!(!found.more_than_one_label);
        let i = found.iptc_ai_fields.as_ref().unwrap();
        // Not on the list of AI tool names: length only.
        assert_eq!(
            i.ai_system_used,
            Some(ShownValue {
                shown: None,
                length: 13
            })
        );
        assert_eq!(
            i.ai_system_version_used,
            Some(ShownValue {
                shown: Some("2.1".into()),
                length: 3
            })
        );
        assert_eq!(i.ai_prompt_information, Some(HiddenValue { length: 19 }));
        assert_eq!(i.ai_prompt_writer_name, Some(HiddenValue { length: 15 }));
        assert_masked(&Some(found));
    }

    #[test]
    fn iptc_fields_under_another_prefix() {
        let ns = format!(r#"xmlns:ie="{IPTC_EXT_NS}" ie:AISystemUsed="Gen &amp; Co""#);
        let found = read_bytes(&jpeg(&[app1_xmp(&xmp("", &ns))])).unwrap();
        assert_eq!(
            found.iptc_ai_fields.unwrap().ai_system_used,
            Some(ShownValue {
                shown: None,
                length: 8
            })
        );
    }

    #[test]
    fn nothing_found_is_none() {
        assert_eq!(read_bytes(&png(&[text("Comment", "hello")])), None);
        assert_eq!(read_bytes(&jpeg(&[segment(0xFE, b"hello")])), None);
        assert_eq!(read_bytes(b""), None);
        assert_eq!(read_bytes(b"GIF89a"), None);
        let ns = r#"xmlns:dc="http://purl.org/dc/elements/1.1/""#;
        assert_eq!(
            read_bytes(&jpeg(&[app1_xmp(&xmp(
                "<dc:format>image/jpeg</dc:format>",
                ns
            ))])),
            None
        );
    }

    // ── Hostile input ──

    #[test]
    fn a_chunk_longer_than_the_file_stops_the_walk() {
        let mut f = png(&[]);
        let iend = f.len() - 12;
        let mut huge = 0x7FFF_FFF0u32.to_be_bytes().to_vec();
        huge.extend_from_slice(b"tEXt");
        f.splice(iend..iend, huge);
        assert_eq!(read_bytes(&f), None);
    }

    #[test]
    fn a_decompression_bomb_is_capped() {
        let bomb = zlib(&vec![b'a'; 20 * 1024 * 1024]);
        let mut d = b"AIGC\0\0".to_vec();
        d.extend(bomb);
        let found = read_bytes(&png(&[chunk(b"zTXt", &d)]));
        let l = only(&found);
        assert!(!l.readable);
        assert_eq!(l.notes, vec![LabelNote::TooLarge]);
    }

    #[test]
    fn an_oversized_text_value_is_too_large() {
        let found = read_bytes(&png(&[text(
            "AIGC",
            &" ".repeat(10).replace(' ', "{").repeat(7000),
        )]));
        assert!(!only(&found).readable);
    }

    #[test]
    fn many_labels_are_capped() {
        let chunks: Vec<_> = (0..100).map(|_| text("AIGC", &wrapped("1"))).collect();
        assert_eq!(read_bytes(&png(&chunks)).unwrap().labels.len(), MAX_LABELS);
    }

    #[test]
    fn every_truncation_of_every_fixture_is_safe() {
        let ns = format!(r#"xmlns:TC260="{TC260_NS}""#);
        let body = format!("<TC260:AIGC>{}</TC260:AIGC>", xml_escape(&bare("1")));
        let fixtures = vec![
            png(&[text("AIGC", &wrapped("1"))]),
            png(&[
                ztxt("AIGC", &wrapped("1")),
                itxt("AIGC", &wrapped("1"), true),
            ]),
            png(&[chunk(
                b"eXIf",
                &tiff_user_comment(&ascii_comment(&wrapped("1"))),
            )]),
            jpeg(&[app1_exif(&tiff_user_comment(&ascii_comment(&wrapped("1"))))]),
            jpeg(&[
                app1_xmp(&xmp(&body, &ns)),
                segment(0xFE, wrapped("2").as_bytes()),
            ]),
        ];
        for f in fixtures {
            for n in 0..=f.len() {
                let r = read_bytes(&f[..n]);
                assert_masked(&r);
            }
            // And a few single-byte changes through the file.
            for i in (0..f.len()).step_by(7) {
                let mut g = f.clone();
                g[i] ^= 0xA5;
                assert_masked(&read_bytes(&g));
            }
        }
    }

    #[test]
    fn ordinary_json_that_mentions_aigc_and_label_is_not_a_label() {
        // A generator workflow or app data in a catch-all place.
        let workflow =
            r#"{"nodes":[{"type":"AIGC Loader","label":"AIGC","widgets":["x"]}],"links":[]}"#;
        assert_eq!(read_bytes(&png(&[text("workflow", workflow)])), None);
        let small = r#"{"label":"AIGC","id":3}"#;
        assert_eq!(read_bytes(&png(&[text("prompt", small)])), None);
        let mut app11 = b"JP\0\0\0\0\0\x01".to_vec();
        app11.extend_from_slice(small.as_bytes());
        assert_eq!(
            read_bytes(&jpeg(&[
                segment(0xEB, &app11),
                segment(0xFE, workflow.as_bytes())
            ])),
            None
        );
        let c = ascii_comment(workflow);
        assert_eq!(
            read_bytes(&jpeg(&[app1_exif(&tiff_user_comment(&c))])),
            None
        );
        // Cut short and with a big object: still nothing in a catch-all place.
        let cut = format!(r#"{{"Label":"1","ContentProducer":"{CODE}""#);
        assert_eq!(read_bytes(&png(&[text("Comment", &cut)])), None);
    }

    #[test]
    fn a_huge_text_chunk_is_not_converted() {
        let big = "a".repeat(MAX_XMP_BYTES + 10);
        assert_eq!(read_bytes(&png(&[text("Comment", &big)])), None);
        let found = read_bytes(&png(&[text("AIGC", &big)]));
        assert_eq!(only(&found).notes, vec![LabelNote::TooLarge]);
    }

    /// Hostile files must not stall a Check. Debug builds are slow, so the
    /// limit is generous; the quadratic versions took minutes.
    #[test]
    fn hostile_inputs_finish_quickly() {
        let limit = std::time::Duration::from_secs(5);
        let braces = "{".repeat(MAX_LABEL_BYTES);
        let one = png(&[text("AIGC", &braces)]);
        let t = std::time::Instant::now();
        assert!(!only(&read_bytes(&one)).readable);
        assert!(t.elapsed() < limit, "64 KB of braces: {:?}", t.elapsed());

        let many: Vec<_> = (0..300).map(|_| text("AIGC", &braces)).collect();
        let many_other: Vec<_> = (0..300)
            .map(|_| text("Comment", &format!("ContentProducer{braces}")))
            .collect();
        let t = std::time::Instant::now();
        assert_eq!(read_bytes(&png(&many)).unwrap().labels.len(), MAX_LABELS);
        assert_eq!(read_bytes(&png(&many_other)), None);
        assert!(t.elapsed() < limit, "300 chunks: {:?}", t.elapsed());

        let ns = format!(r#"xmlns:t="{TC260_NS}""#);
        let unclosed = "<t:AIGC>".repeat((MAX_XMP_BYTES - 1024) / 8);
        let packet = xmp(&unclosed, &ns);
        let t = std::time::Instant::now();
        assert_eq!(
            read_bytes(&png(&[itxt("XML:com.adobe.xmp", &packet, false)])),
            None
        );
        let packets: Vec<_> = (0..20)
            .map(|_| itxt("XML:com.adobe.xmp", &packet, true))
            .collect();
        assert_eq!(read_bytes(&png(&packets)), None);
        assert!(t.elapsed() < limit * 4, "unclosed XMP: {:?}", t.elapsed());
    }

    #[test]
    fn a_stray_brace_does_not_hide_a_label() {
        let mut app11 = b"JP\0\0\0\0\0\x01{\x01\x02 binary {junk ".to_vec();
        app11.extend_from_slice(wrapped("1").as_bytes());
        let app = read_bytes(&jpeg(&[segment(0xEB, &app11)]));
        assert_eq!(only(&app).found_in, LabelCarrier::JpegAppSegment);
        let com = format!("{{ note {{ {}", wrapped("1"));
        let c = read_bytes(&jpeg(&[segment(0xFE, com.as_bytes())]));
        assert_eq!(only(&c).found_in, LabelCarrier::JpegComment);
        // A stray brace with more than 64 KB after it, in a PNG text chunk.
        let long = format!("{{{}{}", "x".repeat(MAX_LABEL_BYTES + 100), wrapped("1"));
        let p = read_bytes(&png(&[text("Comment", &long)]));
        assert_eq!(only(&p).found_in, LabelCarrier::PngOtherText);
    }

    /// Floods of compressed chunks: the caps are checked before inflating,
    /// and inflating is charged to the file's work budget.
    #[test]
    fn compressed_floods_finish_quickly() {
        let limit = std::time::Duration::from_secs(10);
        let ns = r#"xmlns:dc="http://purl.org/dc/elements/1.1/""#;
        let packet = xmp(
            &format!("<dc:x>{}</dc:x>", " ".repeat(MAX_XMP_BYTES - 1024)),
            ns,
        );
        let one_xmp = itxt("XML:com.adobe.xmp", &packet, true);
        let aigc = ztxt("AIGC", &" ".repeat(MAX_LABEL_BYTES - 10));
        let comment = ztxt(
            "Comment",
            &format!("ContentProducer{}", " ".repeat(MAX_LABEL_BYTES - 100)),
        );
        let mut chunks = Vec::new();
        for _ in 0..2000 {
            chunks.push(one_xmp.clone());
            chunks.push(aigc.clone());
            chunks.push(comment.clone());
        }
        let f = png(&chunks);
        let t = std::time::Instant::now();
        let found = read_bytes(&f);
        assert!(t.elapsed() < limit, "compressed flood: {:?}", t.elapsed());
        // The empty AIGC chunks are not labels; nothing else is either.
        assert_eq!(found, None);
    }

    #[test]
    fn xmp_with_many_prefixes_and_tags_finishes_quickly() {
        let limit = std::time::Duration::from_secs(10);
        let mut ns = String::new();
        for i in 0..1000 {
            ns.push_str(&format!(r#" xmlns:p{i}="{TC260_NS}""#));
        }
        ns.push_str(r#" xmlns:zz="http://example.org/z/""#);
        let tags = "<zz:a>".repeat(300_000);
        let attrs = format!("<zz:b {}/>", "p1:AIGC=\"x\" ".repeat(20_000));
        let packet = xmp(&format!("{attrs}{tags}"), &ns);
        assert!(packet.len() < MAX_XMP_BYTES);
        let t = std::time::Instant::now();
        let found = read_bytes(&jpeg(&[app1_xmp_ext(&packet)]));
        assert!(
            t.elapsed() < limit,
            "many prefixes and tags: {:?}",
            t.elapsed()
        );
        // The attribute values "x" are unreadable labels, capped.
        let n = found.map_or(0, |f| f.labels.len());
        assert!(n <= MAX_LABELS);
    }

    #[test]
    fn only_listed_ai_names_are_shown() {
        for (value, shown) in [
            ("kling", true),
            ("KLING", true),
            (" Midjourney ", true),
            ("Zhang Wei", false),
            ("zhang.wei@example.com", false),
            ("klingx", false),
            ("Jane", false),
        ] {
            let v = format!(r#"{{"Label":"1","ContentProducer":"{value}"}}"#);
            let found = read_bytes(&png(&[text("AIGC", &v)]));
            let p = only(&found).content_producer.clone().unwrap();
            assert_eq!(!p.masked, shown, "{value}");
            if !shown {
                assert_eq!(p.form, ProviderCodeForm::Other);
                assert!(p.shown.chars().all(|c| c == '*'), "{value}");
                let json = serde_json::to_string(&found).unwrap();
                assert!(!json.contains(value.trim()), "{json}");
            }
        }
    }

    #[test]
    fn iptc_names_and_versions_follow_their_rules() {
        let ns = format!(r#"xmlns:I="{IPTC_EXT_NS}""#);
        for (system, version, sys_shown, ver_shown) in [
            ("Midjourney", "6.1", Some("Midjourney"), Some("6.1")),
            ("Zhang Wei", "v6", None, None),
            ("a@b.example", "2.0b", None, Some("2.0b")),
            ("firefly", "1..2", Some("firefly"), None),
            ("flux", "12345678901234567", Some("flux"), None),
        ] {
            let body = format!(
                "<I:AISystemUsed>{system}</I:AISystemUsed><I:AISystemVersionUsed>{version}</I:AISystemVersionUsed>"
            );
            let f = read_bytes(&jpeg(&[app1_xmp(&xmp(&body, &ns))])).unwrap();
            let i = f.iptc_ai_fields.unwrap();
            let s = i.ai_system_used.unwrap();
            let v = i.ai_system_version_used.unwrap();
            assert_eq!(s.shown.as_deref(), sys_shown, "{system}");
            assert_eq!(s.length, system.chars().count());
            assert_eq!(v.shown.as_deref(), ver_shown, "{version}");
        }
    }

    #[test]
    fn a_non_standard_label_value_is_not_copied() {
        let found = read_bytes(&png(&[text(
            "AIGC",
            r#"{"Label":"13800138","ContentProducer":"kling"}"#,
        )]));
        let json = serde_json::to_string(&found).unwrap();
        assert!(!json.contains("13800138"), "{json}");
        assert_eq!(
            only(&found).other_label_value,
            Some(HiddenValue { length: 8 })
        );
    }

    #[test]
    fn read_path_reads_a_file_and_skips_a_missing_one() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("a.png");
        std::fs::write(&p, png(&[text("AIGC", &wrapped("1"))])).unwrap();
        let h = sha256_of(&p);
        assert!(read_path(&p, Some(&h)).is_some());
        assert!(read_path(&p, Some(&h.to_uppercase())).is_some());
        assert_eq!(read_path(&dir.path().join("missing.png"), Some(&h)), None);
    }

    fn sha256_of(p: &std::path::Path) -> String {
        format!(
            "{:x}",
            <sha2::Sha256 as sha2::Digest>::digest(std::fs::read(p).unwrap())
        )
    }

    #[test]
    fn a_file_changed_after_the_check_gives_no_label() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("a.png");
        // The checked file has no label; it is then swapped for one that
        // has, between the pipeline's hash and the label read.
        std::fs::write(&p, png(&[text("Note", "plain")])).unwrap();
        let checked = sha256_of(&p);
        std::fs::write(&p, png(&[text("AIGC", &wrapped("1"))])).unwrap();
        assert_eq!(read_path(&p, Some(&checked)), None);
        // No hash from the pipeline: nothing to compare with, no label.
        assert_eq!(read_path(&p, None), None);
        assert!(read_path(&p, Some(&sha256_of(&p))).is_some());
    }

    #[test]
    fn json_shape() {
        let found = read_bytes(&png(&[text("AIGC", &wrapped("1"))]));
        let v = serde_json::to_value(&found).unwrap();
        assert_eq!(v["moreThanOneLabel"], false);
        assert_eq!(v["labelsDisagree"], false);
        assert!(v.get("iptcAiFields").is_none());
        let l = &v["labels"][0];
        assert_eq!(l["scheme"], "cnGb45438");
        assert_eq!(l["foundIn"], "pngText");
        assert_eq!(l["foundInText"], "PNG text chunk named AIGC");
        assert_eq!(l["labelValue"], "1");
        assert_eq!(l["contentProducer"]["form"], "standardCode");
        assert_eq!(l["contentProducer"]["subject"], "individual");
        assert_eq!(l["produceId"]["length"], 18);
        assert_eq!(l["reservedCode1"]["length"], 40);
        assert!(l.get("notes").is_none());
        // It reads back.
        let back: DeclaredAiLabels = serde_json::from_value(v).unwrap();
        assert_eq!(Some(back), found);
    }
}
