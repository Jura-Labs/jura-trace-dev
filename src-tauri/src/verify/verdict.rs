// SPDX-License-Identifier: AGPL-3.0-or-later

//! The trust band, computed once, in Rust (v1.2.0 B2a stage 2).
//!
//! Until v1.2.0 the band existed only in the frontend
//! (`ui/src/routes/verify/+page.svelte`, `trustLevel`), so the REST API, the
//! CLI and anything else reading a result had to re-implement it, and a
//! consumer that banded `overallTrust` alone would disagree with the screen
//! on exactly the files that matter most. This module is a port of that
//! frontend rule, behaviour for behaviour, and the frontend now reads the
//! field instead of deriving it.
//!
//! The rule is thresholds and caps set by people. No model output decides a
//! band except through the detector results the caps name.
//!
//! Design: `docs/design/v1.2.0-headless-api-and-cli.md` section 3.1.

use serde::{Deserialize, Serialize};

use crate::{c2pa, exif_anomaly, metadata, sidecar};

/// Scores at or above this are `trusted`, before any cap.
pub const BAND_TRUSTED_MIN: f64 = 0.7;
/// Scores at or above this, and below [`BAND_TRUSTED_MIN`], are `uncertain`.
pub const BAND_UNCERTAIN_MIN: f64 = 0.4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Band {
    /// Shown as "High Trust" / "Authentic".
    Trusted,
    /// Shown as "Uncertain" / "Review" (BL-UX-002).
    Uncertain,
    /// Shown as "Low Trust" / "Suspicious".
    Untrusted,
    /// The core image detectors did not run, so the score says little.
    /// Shown as "Inconclusive" / "Insufficient signal".
    Inconclusive,
}

impl Band {
    /// The name stored in the `verifications.verdict_band` column. The same
    /// string serde writes, so the frontend reads one vocabulary.
    pub fn as_str(self) -> &'static str {
        match self {
            Band::Trusted => "trusted",
            Band::Uncertain => "uncertain",
            Band::Untrusted => "untrusted",
            Band::Inconclusive => "inconclusive",
        }
    }
}

/// Why the band is not simply the score's own band.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Ceiling {
    /// Image content where neither ELA nor the deepfake detector ran.
    InsufficientSignal,
    /// The score alone would be `trusted`, but nothing positive supports
    /// authenticity: no camera MakerNote, no valid Content Credentials (or
    /// valid ones declaring a source other than a camera capture), no
    /// recognised camera make and model with clean EXIF.
    NoPositiveAuthenticitySignal,
    /// The score alone would be `trusted`, but the file's own Content
    /// Credential failed validation (v1.3.0, decided 30 Nov 2026). An
    /// untrusted signer is not a failure; a broken hash or signature is.
    CredentialRejected,
    /// The score alone would be `trusted`, but the file's own Content
    /// Credential leaves part of the file outside its signature, so that
    /// part could have been changed without the credential noticing
    /// (v1.3.0, decided 30 Nov 2026).
    CredentialPartlyUnsigned,
    /// The score alone would be `trusted`, but at least one check that was
    /// asked for did not finish (an error, a timeout or the analysis engine
    /// stopping), so the score was worked out without it. A check that did
    /// not run can hide what it would have found, and a file could be made
    /// to break one on purpose. High Trust needs every check to finish
    /// (Paul, 9 Dec 2026).
    ChecksDidNotFinish,
    /// The score alone would be `trusted`, but the deepfake detector
    /// returned `inconclusive`.
    DeepfakeInconclusive,
    /// The score alone would be `trusted`, but the deepfake detector
    /// returned `synthetic`.
    DeepfakeSynthetic,
    /// A PDF (B5, decided 2 December 2026). The band is set by its Content
    /// Credentials alone, not by the score: AI declared, or credentials that
    /// fail validation, give `untrusted`; valid credentials from a signer on
    /// a trust list give `uncertain` at most; anything else (none, a signer
    /// on no trust list, credentials that could not be read) gives
    /// `inconclusive`. Set on every PDF verdict, whatever the band, so a
    /// reader knows the score is not a measure of the file and shows no
    /// score ring.
    DocumentMode,
    /// A video or audio file (v1.3.0). Trace reads its Content Credentials
    /// only and runs no AI or editing check on the picture or sound, so the
    /// band follows the same rule as [`Ceiling::DocumentMode`]. Set on every
    /// such verdict, whatever the band, so a reader shows no score.
    CredentialsOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BandBoundaries {
    pub trusted: f64,
    pub uncertain: f64,
}

/// What the document rule needs about a PDF's Content Credentials. The
/// validity itself is [`VerdictInputs::c2pa_valid`].
pub struct DocumentEvidence {
    /// A manifest in the chain declares AI generation (for example a
    /// `trainedAlgorithmicMedia` source type), the XMP does, or the PDF's
    /// Producer or Creator names an AI tool.
    pub ai_declared: bool,
    /// The active manifest's signer is on the C2PA or interim trust list.
    pub signer_trusted: bool,
    /// A video or audio file rather than a PDF: same rule, reported as
    /// [`Ceiling::CredentialsOnly`].
    pub credentials_only_media: bool,
}

/// The `verdict` block on every [`super::types::VerificationResult`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Verdict {
    pub band: Band,
    /// The same number as `overallTrust`.
    pub score: f64,
    /// `null` when the band is the score's own band. `documentMode` on every
    /// PDF: the band comes from Content Credentials and no score is shown.
    pub ceiling_applied: Option<Ceiling>,
    pub band_boundaries: BandBoundaries,
}

/// The parts of a verification result the band depends on.
pub struct VerdictInputs<'a> {
    pub overall_trust: f64,
    pub detectors_run: &'a [&'a str],
    /// Ids of the checks that were asked for and did not finish (A5).
    pub failed_detectors: &'a [String],
    pub exif_analysis: Option<&'a exif_anomaly::ExifAnalysis>,
    pub image_metadata: Option<&'a metadata::ImageMetadata>,
    pub c2pa_valid: Option<bool>,
    pub c2pa_manifest: Option<&'a c2pa::ManifestInfo>,
    pub c2pa_chain: Option<&'a c2pa::ManifestChain>,
    pub deepfake_result: Option<&'a sidecar::DeepfakeResult>,
    /// False for screenshots and documents, where the AI check is
    /// unreliable and is already left out of the score (BL-SILENT-002).
    /// Its verdict then does not cap the band either (Paul, 1 Dec 2026).
    pub ai_detection_suitable: bool,
    /// `Some` for a PDF, which takes the document rule (B5) instead of the
    /// score's band and the image caps.
    pub document: Option<DocumentEvidence>,
}

/// The band for a PDF (B5): Content Credentials decide it, the score does not.
fn document_band(c2pa_valid: Option<bool>, d: &DocumentEvidence) -> Band {
    if d.ai_declared || c2pa_valid == Some(false) {
        Band::Untrusted
    } else if c2pa_valid == Some(true) && d.signer_trusted {
        Band::Uncertain
    } else {
        Band::Inconclusive
    }
}

pub fn compute_verdict(i: &VerdictInputs<'_>) -> Verdict {
    let raw = if i.overall_trust >= BAND_TRUSTED_MIN {
        Band::Trusted
    } else if i.overall_trust >= BAND_UNCERTAIN_MIN {
        Band::Uncertain
    } else {
        Band::Untrusted
    };

    let (band, ceiling_applied) = if let Some(d) = &i.document {
        let ceiling = if d.credentials_only_media {
            Ceiling::CredentialsOnly
        } else {
            Ceiling::DocumentMode
        };
        (document_band(i.c2pa_valid, d), Some(ceiling))
    } else if insufficient_signal(i) {
        (Band::Inconclusive, Some(Ceiling::InsufficientSignal))
    } else if let (Band::Trusted, Some(c)) = (raw, credential_ceiling(i)) {
        // Before the positive-signal check, so a file with a camera
        // MakerNote and a broken credential gives the credential as the
        // reason, whatever the forensic scores.
        (Band::Uncertain, Some(c))
    } else if raw == Band::Trusted && !i.failed_detectors.is_empty() {
        (Band::Uncertain, Some(Ceiling::ChecksDidNotFinish))
    } else if raw == Band::Trusted && !has_positive_authenticity_signal(i) {
        (Band::Uncertain, Some(Ceiling::NoPositiveAuthenticitySignal))
    } else {
        let deepfake_verdict = i
            .deepfake_result
            .filter(|_| i.ai_detection_suitable)
            .and_then(|d| d.verdict_level.as_deref())
            .unwrap_or("");
        match (raw, deepfake_verdict) {
            (Band::Trusted, "inconclusive") => {
                (Band::Uncertain, Some(Ceiling::DeepfakeInconclusive))
            }
            (Band::Trusted, "synthetic") => (Band::Uncertain, Some(Ceiling::DeepfakeSynthetic)),
            _ => (raw, None),
        }
    };

    Verdict {
        band,
        score: i.overall_trust,
        ceiling_applied,
        band_boundaries: BandBoundaries {
            trusted: BAND_TRUSTED_MIN,
            uncertain: BAND_UNCERTAIN_MIN,
        },
    }
}

/// The cap for the file's own Content Credential, if it failed.
///
/// Only the active manifest counts: `c2pa_valid` is `Some(false)` when it
/// failed validation or leaves part of the file unsigned, and `None` when
/// the file has no credentials (which is no evidence either way and caps
/// nothing). Ingredient manifests are not considered here.
fn credential_ceiling(i: &VerdictInputs<'_>) -> Option<Ceiling> {
    if i.c2pa_valid != Some(false) {
        return None;
    }
    if i.c2pa_manifest.is_some_and(|m| m.unsigned_bytes.is_some()) {
        Some(Ceiling::CredentialPartlyUnsigned)
    } else {
        Some(Ceiling::CredentialRejected)
    }
}

/// Image content where neither `ela` nor `deepfake` ran: the sidecar was
/// unreachable, or the mode did not ask for them. Non-image content never
/// trips this, because those detectors are not expected for it.
fn insufficient_signal(i: &VerdictInputs<'_>) -> bool {
    let ran = |id: &str| i.detectors_run.contains(&id);
    if i.detectors_run.is_empty() {
        // The frontend fell back to counting result slots here and needed
        // four; a result with no detectors recorded has none.
        return true;
    }
    let is_image_content =
        i.exif_analysis.is_some() || ran("ela") || ran("deepfake") || ran("exif_anomaly");
    is_image_content && !ran("ela") && !ran("deepfake")
}

fn has_positive_authenticity_signal(i: &VerdictInputs<'_>) -> bool {
    // (a) A vendor MakerNote, which AI generators almost never synthesise.
    if i.exif_analysis
        .is_some_and(|e| e.camera_authenticity_bonus > 0.5)
    {
        return true;
    }
    // (b) Valid Content Credentials that declare no source type, or declare
    // camera captures and nothing else, from a signer that counts (B1): one
    // on a trust list, as the score already requires, or this install
    // itself. Any other self-signed credential counts for nothing: anyone
    // can make a certificate and attach it to an AI image (Paul, decision
    // F1, 5 December 2026). The AI caps still apply after this.
    if i.c2pa_valid == Some(true)
        && signer_counts_as_evidence(i)
        && !declares_non_capture_source_type(i)
    {
        return true;
    }
    // (c) A recognised camera make, a model, the exposure record a camera
    // writes, and no high-severity EXIF finding (added 22 May 2026 for
    // phone photos with no MakerNote; most budget Android phones never
    // write one). Since v1.3.0 (Paul, 7 Dec 2026) make and model alone are
    // not enough: two fields typed with exiftool met that. Copying a whole
    // EXIF block from a real photo still passes this, as it passes (a).
    if let (Some(exif), Some(meta)) = (i.exif_analysis, i.image_metadata) {
        let has_model = meta
            .camera_model
            .as_deref()
            .is_some_and(|m| !m.trim().is_empty());
        let has_exposure_record = has_camera_exposure_record(meta);
        let has_severe_finding = exif.findings.iter().any(|f| {
            matches!(
                f.severity,
                exif_anomaly::Severity::High | exif_anomaly::Severity::Critical
            )
        });
        if exif.is_known_camera_make && has_model && has_exposure_record && !has_severe_finding {
            return true;
        }
    }
    false
}

/// The exposure record a camera writes with every capture: exposure time,
/// aperture, ISO, focal length and capture time, each present and not
/// blank. Used by route (c) of the positive-signal check.
fn has_camera_exposure_record(meta: &metadata::ImageMetadata) -> bool {
    let filled = |v: &Option<String>| v.as_deref().is_some_and(|s| !s.trim().is_empty());
    filled(&meta.exposure_time)
        && filled(&meta.f_number)
        && meta.iso.is_some_and(|n| n > 0)
        && filled(&meta.focal_length)
        && filled(&meta.datetime_original)
}

/// Whether the active manifest's signer can make valid Content Credentials
/// positive evidence (B1): it chains to the C2PA or interim trust list, or
/// this install made it with its own local CA.
fn signer_counts_as_evidence(i: &VerdictInputs<'_>) -> bool {
    let active = i.c2pa_manifest.or(i.c2pa_chain.map(|c| &c.active));
    active.is_some_and(|m| {
        m.signed_by_this_install
            || matches!(
                m.trust_source,
                Some(c2pa::TrustSource::C2paTrustList) | Some(c2pa::TrustSource::InterimTrustList)
            )
    })
}

/// The declared source types that leave valid Content Credentials counting
/// as positive evidence: a camera capture, plain or computational (what a
/// phone camera that merges several exposures declares). Decided 2 October
/// 2026. Until then any declared type, these included, stopped them
/// counting.
const CAPTURE_SOURCE_TYPES: [&str; 2] = ["digitalCapture", "computationalCapture"];

/// True when any manifest in the chain (active first, then ingredients)
/// declares a `digitalSourceType` other than a camera capture, on an
/// assertion or on one of its actions. The value may be a bare name or the
/// IPTC URI; the last path segment is what is compared.
fn declares_non_capture_source_type(i: &VerdictInputs<'_>) -> bool {
    let manifests: Vec<&c2pa::ManifestInfo> = match i.c2pa_chain {
        Some(chain) => std::iter::once(&chain.active)
            .chain(chain.ingredients.iter())
            .collect(),
        None => i.c2pa_manifest.into_iter().collect(),
    };
    let is_other = |v: Option<&serde_json::Value>| {
        v.and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .is_some_and(|s| {
                !s.rsplit(['/', '#'])
                    .next()
                    .is_some_and(|name| CAPTURE_SOURCE_TYPES.contains(&name))
            })
    };
    manifests
        .iter()
        .flat_map(|m| m.assertions.iter())
        .filter_map(|a| serde_json::from_str::<serde_json::Value>(&a.value).ok())
        .any(|parsed| {
            is_other(parsed.get("digitalSourceType"))
                || is_other(
                    parsed
                        .get("schema_org")
                        .and_then(|s| s.get("digitalSourceType")),
                )
                || parsed
                    .get("actions")
                    .and_then(|a| a.as_array())
                    .is_some_and(|actions| {
                        actions
                            .iter()
                            .any(|action| is_other(action.get("digitalSourceType")))
                    })
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exif(
        bonus: f64,
        known_make: bool,
        severities: &[exif_anomaly::Severity],
    ) -> exif_anomaly::ExifAnalysis {
        let mut e = exif_anomaly::analyse(None, None, None);
        e.camera_authenticity_bonus = bonus;
        e.is_known_camera_make = known_make;
        e.findings = severities
            .iter()
            .map(|s| exif_anomaly::AnomalyFinding {
                check_id: "t".into(),
                title: "t".into(),
                description: "t".into(),
                severity: *s,
                category: "t".into(),
            })
            .collect();
        e
    }

    fn meta(model: &str) -> metadata::ImageMetadata {
        serde_json::from_value(serde_json::json!({
            "cameraModel": model, "hasMakerNote": false, "makerNoteLength": 0, "xmp": {},
            "exposureTime": "1/120", "fNumber": "f/1.8", "iso": 100,
            "focalLength": "4.7 mm", "datetimeOriginal": "2025:03:14 10:22:31"
        }))
        .unwrap()
    }

    fn deepfake(level: &str) -> sidecar::DeepfakeResult {
        serde_json::from_value(serde_json::json!({
            "score": 0.5, "suspicious": false, "confidence": "low",
            "verdictLevel": level, "signals": [], "heatmapBase64": "", "summary": ""
        }))
        .unwrap()
    }

    /// A manifest from a signer on the C2PA trust list, so that only its
    /// declarations decide whether it counts.
    fn manifest(assertion_json: &str) -> c2pa::ManifestInfo {
        signed_manifest(assertion_json, Some("c2pa-trust-list"), false)
    }

    fn signed_manifest(
        assertion_json: &str,
        trust_source: Option<&str>,
        this_install: bool,
    ) -> c2pa::ManifestInfo {
        serde_json::from_value(serde_json::json!({
            "title": null, "format": null, "claimGenerator": null,
            "assertions": [{ "label": "c2pa.actions", "value": assertion_json }],
            "isValid": true,
            "trustSource": trust_source,
            "signedByThisInstall": this_install
        }))
        .unwrap()
    }

    const IMAGE_RUN: &[&str] = &["exif_anomaly", "c2pa", "ela", "deepfake"];

    fn inputs<'a>(score: f64, ran: &'a [&'a str]) -> VerdictInputs<'a> {
        VerdictInputs {
            overall_trust: score,
            detectors_run: ran,
            failed_detectors: &[],
            exif_analysis: None,
            image_metadata: None,
            c2pa_valid: None,
            c2pa_manifest: None,
            c2pa_chain: None,
            deepfake_result: None,
            ai_detection_suitable: true,
            document: None,
        }
    }

    fn pdf_verdict(score: f64, valid: Option<bool>, ai: bool, trusted: bool) -> Verdict {
        let mut i = inputs(score, &["c2pa"]);
        i.c2pa_valid = valid;
        i.document = Some(DocumentEvidence {
            ai_declared: ai,
            signer_trusted: trusted,
            credentials_only_media: false,
        });
        compute_verdict(&i)
    }

    /// Video and audio (v1.3.0): the PDF rule, reported as credentialsOnly,
    /// and never trusted whatever the score.
    #[test]
    fn video_and_audio_band_follows_content_credentials_only() {
        let cases = [
            (Some(true), false, true, Band::Uncertain),
            (Some(true), false, false, Band::Inconclusive),
            (None, false, false, Band::Inconclusive),
            (Some(false), false, true, Band::Untrusted),
            (Some(true), true, true, Band::Untrusted),
        ];
        for (valid, ai, trusted, band) in cases {
            for score in [0.0, 0.5, 0.82, 1.0] {
                let mut i = inputs(score, &["c2pa"]);
                i.c2pa_valid = valid;
                i.document = Some(DocumentEvidence {
                    ai_declared: ai,
                    signer_trusted: trusted,
                    credentials_only_media: true,
                });
                let v = compute_verdict(&i);
                assert_eq!(
                    (v.band, v.ceiling_applied),
                    (band, Some(Ceiling::CredentialsOnly)),
                    "{valid:?} ai={ai} trusted={trusted} score={score}"
                );
            }
        }
        assert_eq!(
            serde_json::to_value(Ceiling::CredentialsOnly).unwrap(),
            serde_json::json!("credentialsOnly")
        );
    }

    #[test]
    fn pdf_band_follows_content_credentials_only() {
        let cases = [
            // (valid, AI declared, signer trusted, band)
            (Some(true), false, true, Band::Uncertain),
            (Some(true), false, false, Band::Inconclusive),
            (None, false, false, Band::Inconclusive),
            (Some(false), false, false, Band::Untrusted),
            (Some(false), false, true, Band::Untrusted),
            (Some(true), true, true, Band::Untrusted),
            (Some(true), true, false, Band::Untrusted),
            (None, true, false, Band::Untrusted),
        ];
        for (valid, ai, trusted, band) in cases {
            // The score never moves the band, high or low.
            for score in [0.0, 0.5, 0.82, 1.0] {
                let v = pdf_verdict(score, valid, ai, trusted);
                assert_eq!(
                    (v.band, v.ceiling_applied),
                    (band, Some(Ceiling::DocumentMode)),
                    "{valid:?} ai={ai} trusted={trusted} score={score}"
                );
            }
        }
    }

    #[test]
    fn pdf_is_never_trusted() {
        let v = pdf_verdict(1.0, Some(true), false, true);
        assert_ne!(v.band, Band::Trusted);
    }

    #[test]
    fn pdf_document_mode_serialises_in_camel_case() {
        assert_eq!(
            serde_json::to_value(Ceiling::DocumentMode).unwrap(),
            serde_json::json!("documentMode")
        );
    }

    #[test]
    fn score_bands_at_the_boundaries() {
        let makernote = exif(1.0, false, &[]);
        for (score, band) in [
            (0.70, Band::Trusted),
            (0.6999, Band::Uncertain),
            (0.40, Band::Uncertain),
            (0.3999, Band::Untrusted),
            (0.0, Band::Untrusted),
        ] {
            let mut i = inputs(score, IMAGE_RUN);
            i.exif_analysis = Some(&makernote);
            let v = compute_verdict(&i);
            assert_eq!(v.band, band, "score {score}");
            assert_eq!(v.ceiling_applied, None, "score {score}");
            assert_eq!(v.score, score);
        }
    }

    #[test]
    fn a_check_that_did_not_finish_caps_high_trust() {
        let makernote = exif(1.0, false, &[]);
        let failed = vec!["noise".to_string(), "dct".to_string()];
        let mut i = inputs(0.98, IMAGE_RUN);
        i.exif_analysis = Some(&makernote);
        i.failed_detectors = &failed;
        let v = compute_verdict(&i);
        assert_eq!(v.band, Band::Uncertain);
        assert_eq!(v.ceiling_applied, Some(Ceiling::ChecksDidNotFinish));
        assert_eq!(v.score, 0.98);
    }

    #[test]
    fn a_failed_check_leaves_lower_bands_alone() {
        let makernote = exif(1.0, false, &[]);
        let failed = vec!["copy_move".to_string()];
        for (score, band) in [(0.5, Band::Uncertain), (0.2, Band::Untrusted)] {
            let mut i = inputs(score, IMAGE_RUN);
            i.exif_analysis = Some(&makernote);
            i.failed_detectors = &failed;
            let v = compute_verdict(&i);
            assert_eq!(v.band, band);
            assert_eq!(v.ceiling_applied, None);
        }
    }

    #[test]
    fn checks_did_not_finish_serialises_in_camel_case() {
        assert_eq!(
            serde_json::to_value(Ceiling::ChecksDidNotFinish).unwrap(),
            serde_json::json!("checksDidNotFinish")
        );
    }

    #[test]
    fn high_score_without_positive_evidence_is_capped() {
        let v = compute_verdict(&inputs(0.9, IMAGE_RUN));
        assert_eq!(v.band, Band::Uncertain);
        assert_eq!(
            v.ceiling_applied,
            Some(Ceiling::NoPositiveAuthenticitySignal)
        );
    }

    #[test]
    fn the_cap_only_lowers_trusted() {
        let v = compute_verdict(&inputs(0.5, IMAGE_RUN));
        assert_eq!((v.band, v.ceiling_applied), (Band::Uncertain, None));
        let v = compute_verdict(&inputs(0.1, IMAGE_RUN));
        assert_eq!((v.band, v.ceiling_applied), (Band::Untrusted, None));
    }

    #[test]
    fn a_failed_credential_caps_trusted_and_says_why() {
        let makernote = exif(1.0, false, &[]);
        let mut rejected = manifest("{}");
        rejected.is_valid = false;
        let mut partly_unsigned = manifest("{}");
        partly_unsigned.unsigned_bytes = Some(5000);
        for (m, ceiling) in [
            (&rejected, Ceiling::CredentialRejected),
            (&partly_unsigned, Ceiling::CredentialPartlyUnsigned),
        ] {
            // A high score with a camera MakerNote would otherwise be
            // trusted; the credential is the reason given.
            for score in [0.75, 0.99] {
                let mut i = inputs(score, IMAGE_RUN);
                i.exif_analysis = Some(&makernote);
                i.c2pa_valid = Some(false);
                i.c2pa_manifest = Some(m);
                let v = compute_verdict(&i);
                assert_eq!(
                    (v.band, v.ceiling_applied),
                    (Band::Uncertain, Some(ceiling))
                );
            }
            // A cap only lowers: a low score keeps its own band.
            let mut i = inputs(0.2, IMAGE_RUN);
            i.c2pa_valid = Some(false);
            i.c2pa_manifest = Some(m);
            let v = compute_verdict(&i);
            assert_eq!((v.band, v.ceiling_applied), (Band::Untrusted, None));
        }
    }

    #[test]
    fn no_credentials_or_valid_ones_are_not_capped_by_this_rule() {
        let makernote = exif(1.0, false, &[]);
        let valid = manifest("{}");
        let mut i = inputs(0.8, IMAGE_RUN);
        i.exif_analysis = Some(&makernote);
        assert_eq!(compute_verdict(&i).band, Band::Trusted);
        i.c2pa_valid = Some(true);
        i.c2pa_manifest = Some(&valid);
        assert_eq!(compute_verdict(&i).band, Band::Trusted);
    }

    #[test]
    fn deepfake_inconclusive_or_synthetic_caps_trusted() {
        let makernote = exif(1.0, false, &[]);
        for (level, ceiling) in [
            ("inconclusive", Some(Ceiling::DeepfakeInconclusive)),
            ("synthetic", Some(Ceiling::DeepfakeSynthetic)),
        ] {
            let d = deepfake(level);
            let mut i = inputs(0.8, IMAGE_RUN);
            i.exif_analysis = Some(&makernote);
            i.deepfake_result = Some(&d);
            let v = compute_verdict(&i);
            assert_eq!((v.band, v.ceiling_applied), (Band::Uncertain, ceiling));
        }
        let d = deepfake("authentic");
        let mut i = inputs(0.8, IMAGE_RUN);
        i.exif_analysis = Some(&makernote);
        i.deepfake_result = Some(&d);
        assert_eq!(compute_verdict(&i).band, Band::Trusted);

        // On a screenshot or document the AI check is left out of the
        // score, so its verdict does not cap the band either.
        for level in ["inconclusive", "synthetic"] {
            let d = deepfake(level);
            let mut i = inputs(0.8, IMAGE_RUN);
            i.exif_analysis = Some(&makernote);
            i.deepfake_result = Some(&d);
            i.ai_detection_suitable = false;
            let v = compute_verdict(&i);
            assert_eq!(
                (v.band, v.ceiling_applied),
                (Band::Trusted, None),
                "{level}"
            );
        }

        // A synthetic verdict does not push a low score anywhere.
        let d = deepfake("synthetic");
        let mut i = inputs(0.2, IMAGE_RUN);
        i.deepfake_result = Some(&d);
        let v = compute_verdict(&i);
        assert_eq!((v.band, v.ceiling_applied), (Band::Untrusted, None));
    }

    #[test]
    fn image_without_ela_or_deepfake_is_inconclusive_at_any_score() {
        for score in [0.95, 0.5, 0.05] {
            let v = compute_verdict(&inputs(score, &["exif_anomaly", "c2pa"]));
            assert_eq!(v.band, Band::Inconclusive, "score {score}");
            assert_eq!(v.ceiling_applied, Some(Ceiling::InsufficientSignal));
        }
        // One of the two is enough.
        let v = compute_verdict(&inputs(0.5, &["exif_anomaly", "c2pa", "ela"]));
        assert_eq!(v.band, Band::Uncertain);
    }

    #[test]
    fn non_image_content_is_never_insufficient() {
        let v = compute_verdict(&inputs(0.5, &["c2pa"]));
        assert_eq!((v.band, v.ceiling_applied), (Band::Uncertain, None));
    }

    #[test]
    fn nothing_recorded_is_inconclusive() {
        let v = compute_verdict(&inputs(0.9, &[]));
        assert_eq!(v.band, Band::Inconclusive);
    }

    #[test]
    fn known_make_and_model_count_unless_exif_is_severe() {
        let with_model = meta("SM-G900F");
        let clean = exif(0.0, true, &[exif_anomaly::Severity::Medium]);
        let mut i = inputs(0.8, IMAGE_RUN);
        i.exif_analysis = Some(&clean);
        i.image_metadata = Some(&with_model);
        assert_eq!(compute_verdict(&i).band, Band::Trusted);

        let severe = exif(0.0, true, &[exif_anomaly::Severity::High]);
        i.exif_analysis = Some(&severe);
        assert_eq!(compute_verdict(&i).band, Band::Uncertain);

        let blank = meta("  ");
        i.exif_analysis = Some(&clean);
        i.image_metadata = Some(&blank);
        assert_eq!(compute_verdict(&i).band, Band::Uncertain);

        // Paul, 7 Dec 2026: make and model typed into a file, without the
        // exposure record a camera writes, no longer count.
        for field in [
            "exposureTime",
            "fNumber",
            "iso",
            "focalLength",
            "datetimeOriginal",
        ] {
            let mut v = serde_json::to_value(meta("SM-G900F")).unwrap();
            v[field] = serde_json::Value::Null;
            let thin: metadata::ImageMetadata = serde_json::from_value(v).unwrap();
            let mut j = inputs(0.8, IMAGE_RUN);
            j.exif_analysis = Some(&clean);
            j.image_metadata = Some(&thin);
            assert_eq!(compute_verdict(&j).band, Band::Uncertain, "missing {field}");
        }
    }

    /// B1, Paul's decision F1 (5 Dec 2026): valid credentials are positive
    /// evidence only from a trust-listed signer or from this install.
    #[test]
    fn only_trust_listed_or_own_install_signers_count_as_evidence() {
        let capture = r#"{"digitalSourceType":"digitalCapture"}"#;
        let band_for = |m: &c2pa::ManifestInfo| {
            let mut i = inputs(0.8, IMAGE_RUN);
            i.c2pa_valid = Some(true);
            i.c2pa_manifest = Some(m);
            let v = compute_verdict(&i);
            (v.band, v.ceiling_applied)
        };
        // Trust-listed signers: the C2PA list and the interim list.
        for list in ["c2pa-trust-list", "interim-trust-list"] {
            assert_eq!(
                band_for(&signed_manifest(capture, Some(list), false)),
                (Band::Trusted, None),
                "{list}"
            );
        }
        // This install's own Sovereign signature counts.
        assert_eq!(
            band_for(&signed_manifest(capture, Some("none"), true)),
            (Band::Trusted, None)
        );
        let held = (Band::Uncertain, Some(Ceiling::NoPositiveAuthenticitySignal));
        // Any other self-signed certificate does not, whatever it declares.
        assert_eq!(
            band_for(&signed_manifest(capture, Some("none"), false)),
            held
        );
        assert_eq!(band_for(&signed_manifest(capture, None, false)), held);
        // Nor does one trusted by an anchor on neither list.
        assert_eq!(
            band_for(&signed_manifest(capture, Some("other"), false)),
            held
        );
        // Another Trace install's Sovereign signature is self-signed too:
        // the pipeline leaves signedByThisInstall false for it, and it
        // counts for nothing (the certificate check is tested in c2pa.rs).
        assert_eq!(
            band_for(&signed_manifest(capture, Some("none"), false)),
            held
        );
        // Own signing never lifts an AI declaration or the AI check's verdict.
        let ai = signed_manifest(
            r#"{"digitalSourceType":"trainedAlgorithmicMedia"}"#,
            Some("none"),
            true,
        );
        assert_eq!(band_for(&ai), held);
        let own = signed_manifest(capture, Some("none"), true);
        let df = deepfake("synthetic");
        let mut i = inputs(0.8, IMAGE_RUN);
        i.c2pa_valid = Some(true);
        i.c2pa_manifest = Some(&own);
        i.deepfake_result = Some(&df);
        let v = compute_verdict(&i);
        assert_eq!(
            (v.band, v.ceiling_applied),
            (Band::Uncertain, Some(Ceiling::DeepfakeSynthetic))
        );
    }

    #[test]
    fn valid_credentials_count_unless_they_declare_a_non_capture_source() {
        let plain = manifest(r#"{"actions":[{"action":"c2pa.edited"}]}"#);
        let mut i = inputs(0.8, IMAGE_RUN);
        i.c2pa_valid = Some(true);
        i.c2pa_manifest = Some(&plain);
        assert_eq!(compute_verdict(&i).band, Band::Trusted);

        // A declared camera capture counts, as a bare name or the IPTC URI,
        // wherever it is declared.
        for declared in [
            r#"{"actions":[{"action":"c2pa.created","digitalSourceType":"http://cv.iptc.org/newscodes/digitalsourcetype/digitalCapture"}]}"#,
            r#"{"digitalSourceType":"digitalCapture"}"#,
            r#"{"schema_org":{"digitalSourceType":"digitalCapture"}}"#,
            r#"{"actions":[{"action":"c2pa.created","digitalSourceType":"http://cv.iptc.org/newscodes/digitalsourcetype/computationalCapture"}]}"#,
            r#"{"digitalSourceType":"computationalCapture"}"#,
            // The two capture types together are still only captures.
            r#"{"actions":[{"digitalSourceType":"digitalCapture"},{"digitalSourceType":"computationalCapture"}]}"#,
        ] {
            let m = manifest(declared);
            let mut i = inputs(0.8, IMAGE_RUN);
            i.c2pa_valid = Some(true);
            i.c2pa_manifest = Some(&m);
            let v = compute_verdict(&i);
            assert_eq!(
                (v.band, v.ceiling_applied),
                (Band::Trusted, None),
                "{declared}"
            );
        }

        // Anything else still does not: AI types, and types that are
        // neither AI nor a plain camera capture.
        for declared in [
            r#"{"actions":[{"action":"c2pa.created","digitalSourceType":"http://cv.iptc.org/newscodes/digitalsourcetype/trainedAlgorithmicMedia"}]}"#,
            r#"{"digitalSourceType":"trainedAlgorithmicMedia"}"#,
            r#"{"schema_org":{"digitalSourceType":"compositeWithTrainedAlgorithmicMedia"}}"#,
            r#"{"digitalSourceType":"compositeCapture"}"#,
            r#"{"digitalSourceType":"algorithmicMedia"}"#,
            r#"{"digitalSourceType":"notdigitalCapture"}"#,
            r#"{"actions":[{"digitalSourceType":"computationalCapture"},{"digitalSourceType":"trainedAlgorithmicMedia"}]}"#,
            // A capture on one action does not excuse an AI type on another.
            r#"{"actions":[{"digitalSourceType":"digitalCapture"},{"digitalSourceType":"trainedAlgorithmicMedia"}]}"#,
            // Nor a capture at the top level an AI type under schema_org.
            r#"{"digitalSourceType":"digitalCapture","schema_org":{"digitalSourceType":"trainedAlgorithmicMedia"}}"#,
        ] {
            let m = manifest(declared);
            let mut i = inputs(0.8, IMAGE_RUN);
            i.c2pa_valid = Some(true);
            i.c2pa_manifest = Some(&m);
            let v = compute_verdict(&i);
            assert_eq!(v.band, Band::Uncertain, "{declared}");
            assert_eq!(
                v.ceiling_applied,
                Some(Ceiling::NoPositiveAuthenticitySignal),
                "{declared}"
            );
        }

        // Invalid credentials never count, whatever they declare.
        let capture = manifest(r#"{"digitalSourceType":"digitalCapture"}"#);
        let mut i = inputs(0.8, IMAGE_RUN);
        i.c2pa_valid = Some(false);
        i.c2pa_manifest = Some(&capture);
        assert_eq!(compute_verdict(&i).band, Band::Uncertain);
    }

    #[test]
    fn the_chain_is_walked_into_ingredients() {
        let chain = c2pa::ManifestChain {
            active: manifest(r#"{"actions":[{"action":"c2pa.edited"}]}"#),
            ingredients: vec![manifest(
                r#"{"actions":[{"action":"c2pa.created","digitalSourceType":"trainedAlgorithmicMedia"}]}"#,
            )],
            manifest_count: 2,
        };
        let mut i = inputs(0.8, IMAGE_RUN);
        i.c2pa_valid = Some(true);
        i.c2pa_chain = Some(&chain);
        assert_eq!(compute_verdict(&i).band, Band::Uncertain);

        // A capture in the ingredient, edited since, counts.
        let chain = c2pa::ManifestChain {
            active: manifest(r#"{"actions":[{"action":"c2pa.edited"}]}"#),
            ingredients: vec![manifest(
                r#"{"actions":[{"action":"c2pa.created","digitalSourceType":"digitalCapture"}]}"#,
            )],
            manifest_count: 2,
        };
        let mut i = inputs(0.8, IMAGE_RUN);
        i.c2pa_valid = Some(true);
        i.c2pa_chain = Some(&chain);
        assert_eq!(compute_verdict(&i).band, Band::Trusted);
    }

    #[test]
    fn serialises_as_the_design_documents() {
        let v = compute_verdict(&inputs(0.55, IMAGE_RUN));
        assert_eq!(
            serde_json::to_value(&v).unwrap(),
            serde_json::json!({
                "band": "uncertain",
                "score": 0.55,
                "ceilingApplied": null,
                "bandBoundaries": { "trusted": 0.7, "uncertain": 0.4 }
            })
        );
        let v = compute_verdict(&inputs(0.9, &["exif_anomaly"]));
        assert_eq!(
            serde_json::to_value(&v).unwrap()["ceilingApplied"],
            "insufficientSignal"
        );
    }
    #[test]
    fn band_as_str_matches_its_serde_name() {
        for band in [
            Band::Trusted,
            Band::Uncertain,
            Band::Untrusted,
            Band::Inconclusive,
        ] {
            assert_eq!(serde_json::to_value(band).unwrap(), band.as_str());
        }
    }
}
