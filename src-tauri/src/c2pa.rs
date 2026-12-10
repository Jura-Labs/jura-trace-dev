// SPDX-License-Identifier: AGPL-3.0-or-later

//! C2PA provenance — signing, reading, and verification.
//!
//! Reading and verification are local and make no network calls. Signing
//! with a trusted timestamp sends a hash to the time-stamp authority.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

// ===== Types =====

/// Information about a C2PA manifest embedded in a file.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManifestInfo {
    pub title: Option<String>,
    pub format: Option<String>,
    pub claim_generator: Option<String>,
    pub assertions: Vec<AssertionInfo>,
    pub is_valid: bool,
    /// True when the signing certificate has expired but a trusted timestamp
    /// and a cryptographically valid claim signature prove the signature was
    /// valid at signing time. Common for short-lived credentials such as
    /// Google Pixel Camera.
    #[serde(default)]
    pub valid_at_signing: bool,
    /// Bytes of the file that the active manifest's `c2pa.hash.data`
    /// assertion leaves out of its hash, beyond the manifest store itself
    /// (BL-C2PA-004). Set only when that gap is larger than container
    /// overhead can explain, which means part of the image is not covered
    /// by the signature and can be changed without the hash noticing.
    ///
    /// c2pa-rs reports extra exclusions only as the informational
    /// `assertion.dataHash.additionalExclusionsPresent`, and Trace's own
    /// TIFF signing produces that code legitimately, so the code alone is
    /// not the signal: the measured size is. `None` for ingredients, for
    /// box and BMFF hashes, and when every excluded byte is the manifest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unsigned_bytes: Option<u64>,
    /// Which trust list the signing certificate chains to (v1.3.0 A3,
    /// BL-C2PA-002), worked out after validation by matching the chain
    /// against each list, so it never changes a validity result. `None` for
    /// ingredients and when c2pa-rs said nothing about the signer's trust.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trust_source: Option<TrustSource>,
    /// The active manifest's signing certificate chain as PEM, kept so the
    /// verify pipeline can tell whether this install signed it. Never
    /// serialised. `None` for ingredients.
    #[serde(skip)]
    pub signer_chain_pem: Option<String>,
    /// True when this install made the credential: its signing certificate
    /// was issued by this install's own local (Sovereign) CA, checked by the
    /// CA's signature on the certificate, not by name (Paul, 5 December
    /// 2026, decision F1). Set by the verify pipeline; `false` for
    /// ingredients, for every other signer, and when the check could not be
    /// made. Independent of `trustSource`, which says whether a trust list
    /// vouches for the signer.
    #[serde(default)]
    pub signed_by_this_install: bool,
    /// True when the signer chains to the Interim Trust List only and a
    /// trusted time-stamp puts the signing on or after 1 January 2026, when
    /// that list was frozen (B7, option 1). The CAI keeps interim
    /// certificates valid for older content and asks validators to show
    /// such credentials apart. Reporting only: the signer stays trusted and
    /// nothing in the score reads this. Without a trusted time-stamp the
    /// signing time is the signer's own claim, so this stays `false`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub signed_after_interim_freeze: bool,
    /// True when the leaf signing certificate's `notAfter` is in the past at
    /// the time of this verification.  Independent of `is_valid`: a manifest
    /// can be fully valid (trusted chain + trusted timestamp) AND have a
    /// signing certificate that has since expired — this is the normal case
    /// for short-lived phone-camera certs like Google Pixel.  The UI uses
    /// this flag to render an informational L3 note explaining the
    /// "signed with a certificate that has since expired" situation without
    /// downgrading the Valid seal.
    ///
    /// `None` when the cert chain cannot be parsed (e.g. self-signed
    /// manifests from Sovereign mode that don't embed a parseable chain).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub certificate_expired: Option<bool>,
    /// Leaf signing certificate's `notBefore` in RFC 3339 / ISO 8601.
    /// Populated alongside `certificate_expired` — `None` when the chain
    /// cannot be parsed.  Surfaced at L3 so the certificate-expired
    /// disclosure carries concrete evidence (validity window + TSA time)
    /// rather than prose alone, per C2PA UX Rec v1.4 §6.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cert_not_before: Option<String>,
    /// Leaf signing certificate's `notAfter` in RFC 3339 / ISO 8601.
    /// Paired with `cert_not_before`; see that field for semantics.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cert_not_after: Option<String>,
    pub signed_at: Option<String>,
    /// Signer common name from `signature_info.common_name` (e.g. "Pixel Camera").
    #[serde(skip_serializing_if = "Option::is_none")]
    pub signed_by: Option<String>,
    /// Signer issuer from `signature_info.issuer` (e.g. "Google LLC").
    #[serde(skip_serializing_if = "Option::is_none")]
    pub signed_by_issuer: Option<String>,
    /// Individual validation checks from c2pa-rs, grouped by outcome.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub validation_checks: Vec<ValidationCheck>,
    /// Verification mode used when reading this manifest.
    ///
    /// - `"standard"` — local-only verification, no OCSP/CRL or remote manifest fetch.
    ///   This is the default air-gapped mode.
    /// - `"enhanced"` — the user allowed online checks. No OCSP/CRL fetch or
    ///   remote manifest fetch runs in this mode either (see the note below).
    ///
    /// `None` for ingredient manifests (they inherit the mode from the active manifest).
    ///
    /// **Infrastructure note**: trust-list loading is unconditional, and happens via
    /// the `c2pa::Context` built by `trust_context`.  In both modes c2pa-rs runs with
    /// `ocsp_fetch` off (its default), so nothing is fetched; it does check an OCSP
    /// response stapled in the credential, offline, and reports
    /// `signingCredential.ocsp.notRevoked` or `.revoked` (else `.ocsp.skipped`).
    /// This field only records which mode the user had selected.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verification_mode: Option<String>,
    /// Base64-encoded thumbnail image extracted from the manifest's thumbnail assertion
    /// (label prefix `c2pa.thumbnail`).  Suitable for use directly in an `<img src>`
    /// data URI on the frontend.  `None` when no thumbnail assertion is present.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thumbnail_base64: Option<String>,
    /// MIME type of the thumbnail (e.g. `"image/jpeg"`, `"image/png"`).
    /// Derived from the thumbnail assertion label suffix.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thumbnail_mime: Option<String>,
    /// The app or device that produced this content, intended for user-facing display
    /// (e.g. "Pixel Camera", "Google Photos", "Adobe Lightroom").
    ///
    /// Derived in priority order:
    /// 1. `claim_generator_info[0].name` — the most structured, tool-specific field.
    /// 2. `signature_info.common_name` — the certificate CN, often the device name.
    /// 3. `claim_generator` — the raw generator string as a last resort.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub app_or_device: Option<String>,
    /// Auto-generated plain-language content summary derived from actions and
    /// `digitalSourceType` declarations in the manifest assertions.  1-2 sentences.
    /// `None` when insufficient information is available to form a meaningful summary.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content_summary: Option<String>,
    /// True when this manifest is a C2PA **update manifest** — a metadata-only
    /// change (e.g. provenance re-binding, redaction, re-signing) that does
    /// **not** represent an edit to the underlying media asset.  Detected
    /// heuristically from the reader JSON: an update manifest has no data hash
    /// assertion (`c2pa.hash.data`, `c2pa.hash.bmff`, `c2pa.hash.boxes`,
    /// `c2pa.hash.bmff.v2`) yet still references a parent via `ingredients`.
    ///
    /// Per C2PA UX Recommendations v1.4 §6 the UI must not present update
    /// manifests as edits to the asset and must not display update-manifest
    /// thumbnails.
    #[serde(default)]
    pub is_update_manifest: bool,
    /// Redactions declared by this manifest.  Populated from two sources:
    ///
    /// 1. The `redactions` array on the manifest itself (JUMBF URIs to the
    ///    redacted assertions) — surfaced by c2pa-rs in the reader JSON.
    /// 2. `c2pa.redacted` action entries in the manifest's actions assertion,
    ///    from which the optional `reason` field is extracted.
    ///
    /// Per C2PA UX Recommendations v1.4 §6 redaction details must be shown at
    /// L3 with a rationale when available.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub redactions: Vec<RedactionRecord>,
    /// CAWG identity assertions on this manifest, and whether Trace could
    /// check them. `None` when there are none. Trace configures no list of
    /// trusted identity issuers, so an identity is reported as not checked,
    /// never as untrusted, and it never makes the manifest invalid: c2pa-rs
    /// scopes these results to the identity assertion, and so does
    /// `is_valid`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cawg_identity: Option<CawgIdentity>,
}

/// What Trace found about a manifest's CAWG identity assertions.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CawgIdentity {
    pub status: CawgIdentityStatus,
    /// Number of `cawg.identity` assertions on the manifest.
    pub assertion_count: usize,
    /// Every `cawg.*` status code c2pa-rs reported, de-duplicated.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub codes: Vec<String>,
}

/// The state of a manifest's CAWG identity assertions.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum CawgIdentityStatus {
    /// Present, but nobody Trace trusts vouched for who it names.
    NotChecked,
    /// c2pa-rs reported a failure in the identity assertion itself, such as
    /// a signature that does not match.
    Failed,
}

/// A single redaction recorded on a C2PA manifest.
///
/// `target` is the JUMBF URI of the redacted assertion (e.g.
/// `self#jumbf=/c2pa/<label>/c2pa.assertions/c2pa.training-mining`).
/// `reason` is the human-readable rationale taken from the accompanying
/// `c2pa.redacted` action entry, when present.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RedactionRecord {
    pub target: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// A single C2PA validation check result.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ValidationCheck {
    pub code: String,
    pub outcome: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub explanation: Option<String>,
}

/// A single assertion within a C2PA manifest.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssertionInfo {
    pub label: String,
    pub value: String,
}

// ===== Certificate management =====

/// The organisation named in this install's signing certificate, set in
/// Settings (v1.3.0; Paul, 1 December 2026). Stored in
/// `<data_dir>/certs/signer.json`. None when never set.
pub fn signing_organisation(data_dir: &Path) -> Option<String> {
    let raw = std::fs::read_to_string(data_dir.join("certs").join(SIGNER_FILE)).ok()?;
    let v: serde_json::Value = serde_json::from_str(&raw).ok()?;
    v.get("organisation")
        .and_then(|o| o.as_str())
        .map(str::to_string)
        .filter(|o| !o.is_empty())
}

const SIGNER_FILE: &str = "signer.json";

/// Longest organisation name kept, in characters.
pub const ORG_NAME_MAX_CHARS: usize = 64;

/// Trim an organisation name, drop control characters, and refuse an empty
/// or over-long one.
pub fn clean_organisation_name(name: &str) -> Result<String, String> {
    let cleaned: String = name.chars().filter(|c| !c.is_control()).collect();
    let cleaned = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    if cleaned.is_empty() {
        return Err("Enter the name of your organisation.".into());
    }
    if cleaned.chars().count() > ORG_NAME_MAX_CHARS {
        return Err(format!(
            "Use {ORG_NAME_MAX_CHARS} characters or fewer for the organisation name."
        ));
    }
    Ok(cleaned)
}

/// Set (or, with None, clear) the organisation this install signs as, and
/// issue a new local signing certificate that names it. The old certificate
/// and key move to `<data_dir>/certs/retired/<unix time>/`, not deleted;
/// files signed before keep the signer they were signed with.
pub fn set_signing_organisation(data_dir: &Path, name: Option<&str>) -> Result<(), String> {
    let organisation = name.map(clean_organisation_name).transpose()?;
    let certs_dir = data_dir.join("certs");
    std::fs::create_dir_all(&certs_dir)
        .map_err(|e| format!("Failed to create certs directory: {e}"))?;
    let cert_path = certs_dir.join("jura_cert.pem");
    let key_path = certs_dir.join("jura_key.pem");
    if cert_path.exists() || key_path.exists() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or_default();
        let retired = certs_dir.join("retired").join(stamp.to_string());
        std::fs::create_dir_all(&retired)
            .map_err(|e| format!("Failed to create retired certs directory: {e}"))?;
        for p in [&cert_path, &key_path] {
            if p.exists() {
                let to = retired.join(p.file_name().unwrap_or_default());
                std::fs::rename(p, &to)
                    .map_err(|e| format!("Failed to retire {}: {e}", p.display()))?;
            }
        }
    }
    let body = serde_json::json!({ "organisation": organisation });
    std::fs::write(certs_dir.join(SIGNER_FILE), body.to_string())
        .map_err(|e| format!("Failed to save the organisation name: {e}"))?;
    ensure_certificate(data_dir).map(|_| ())
}

/// Ensure a CA-signed ECDSA P-256 end-entity certificate exists for C2PA signing.
///
/// Generates a two-certificate chain (CA + end-entity) that satisfies every
/// check in the c2pa-rs `check_certificate_profile` function (§14.5.1):
///
/// - `aki_good`: end-entity cert carries an Authority Key Identifier pointing
///   to the CA's subject key.
/// - `ski_good`: only required when `is_ca()` is true; for end-entity certs
///   the flag is forced `true` by c2pa-rs, so no Subject Key Identifier is
///   needed on the EE cert.
/// - `key_usage_good`: Key Usage contains `digitalSignature`.
/// - `extended_key_usage_good`: Extended Key Usage contains `emailProtection`
///   (OID 1.3.6.1.5.5.7.3.4), which is in c2pa-rs's `valid_eku_oids.cfg`.
/// - `handled_all_critical`: no unknown critical extensions are present.
///
/// The `signcert` bytes returned contain **both** PEM blocks (EE cert then CA
/// cert), which is what `c2pa::create_signer::from_keys` expects for a chain.
///
/// On first call the chain is written to `<data_dir>/certs/`. Subsequent calls
/// load from disk.
pub fn ensure_certificate(data_dir: &Path) -> Result<(Vec<u8>, Vec<u8>), String> {
    let certs_dir = data_dir.join("certs");
    let cert_path = certs_dir.join("jura_cert.pem");
    let key_path = certs_dir.join("jura_key.pem");

    if cert_path.exists() && key_path.exists() {
        let cert =
            std::fs::read(&cert_path).map_err(|e| format!("Failed to read certificate: {e}"))?;
        let key = std::fs::read(&key_path).map_err(|e| format!("Failed to read key: {e}"))?;
        return Ok((cert, key));
    }

    std::fs::create_dir_all(&certs_dir)
        .map_err(|e| format!("Failed to create certs directory: {e}"))?;

    // --- Step 1: generate the CA key pair and self-signed CA certificate ---
    //
    // The CA cert must have `is_ca = true` so that c2pa-rs's
    // `check_certificate_profile` allows `issuer == subject` (the self-signed
    // check is `is_ca() && issuer == subject`, so a CA cert is permitted to be
    // self-signed). The CA cert carries a Subject Key Identifier so that its
    // key hash can be placed into the EE cert's Authority Key Identifier.
    let ca_key = rcgen::KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256)
        .map_err(|e| format!("Failed to generate CA key pair: {e}"))?;

    let mut ca_params = rcgen::CertificateParams::new(Vec::<String>::new())
        .map_err(|e| format!("Failed to create CA cert params: {e}"))?;
    // The organisation the user set in Settings, if any (v1.3.0). Until
    // v1.3.0 every install's certificate named "Jura Labs CIC", so a
    // charity's signed photo read "via Jura Labs CIC".
    let organisation = signing_organisation(data_dir);
    ca_params.distinguished_name.push(
        rcgen::DnType::CommonName,
        rcgen::DnValue::Utf8String("Jura Trace Local CA".to_string()),
    );
    if let Some(org) = &organisation {
        ca_params.distinguished_name.push(
            rcgen::DnType::OrganizationName,
            rcgen::DnValue::Utf8String(org.clone()),
        );
    }
    // CA needs keyCertSign so it can sign end-entity certs.
    ca_params.key_usages = vec![
        rcgen::KeyUsagePurpose::KeyCertSign,
        rcgen::KeyUsagePurpose::CrlSign,
        rcgen::KeyUsagePurpose::DigitalSignature,
    ];
    ca_params.is_ca = rcgen::IsCa::Ca(rcgen::BasicConstraints::Unconstrained);
    // Set a reasonable validity window rather than rcgen's 1975-4096 defaults.
    ca_params.not_before = time::OffsetDateTime::now_utc()
        .checked_sub(time::Duration::days(1))
        .ok_or("CA cert: time underflow")?;
    ca_params.not_after = time::OffsetDateTime::now_utc()
        .checked_add(time::Duration::days(3650)) // 10 years
        .ok_or("CA cert: time overflow")?;

    let ca_cert = ca_params
        .self_signed(&ca_key)
        .map_err(|e| format!("Failed to self-sign CA certificate: {e}"))?;

    // --- Step 2: generate the end-entity key pair and CA-signed certificate ---
    //
    // The EE cert must satisfy all five flags checked by c2pa-rs:
    //
    //   aki_good      — `use_authority_key_identifier_extension = true` causes
    //                   rcgen to embed the CA's key hash as the AKI.
    //   ski_good      — forced true for non-CA certs by c2pa-rs; no action needed.
    //   key_usage_good — `KeyUsagePurpose::DigitalSignature` sets the flag.
    //   extended_key_usage_good — `ExtendedKeyUsagePurpose::EmailProtection`
    //                   matches OID 1.3.6.1.5.5.7.3.4, which is listed in
    //                   c2pa-rs's valid_eku_oids.cfg. Without an EKU the check
    //                   falls back to `tbscert.is_ca()`, which is false for an
    //                   end-entity cert, causing the failure.
    //   handled_all_critical — no unknown critical extensions added.
    let ee_key = rcgen::KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256)
        .map_err(|e| format!("Failed to generate EE key pair: {e}"))?;

    let mut ee_params = rcgen::CertificateParams::new(vec!["jura-trace.local".to_string()])
        .map_err(|e| format!("Failed to create EE cert params: {e}"))?;
    ee_params.distinguished_name.push(
        rcgen::DnType::CommonName,
        rcgen::DnValue::Utf8String(
            organisation
                .clone()
                .unwrap_or_else(|| "Jura Trace Local Signing".to_string()),
        ),
    );
    if let Some(org) = &organisation {
        ee_params.distinguished_name.push(
            rcgen::DnType::OrganizationName,
            rcgen::DnValue::Utf8String(org.clone()),
        );
    }
    ee_params.key_usages = vec![rcgen::KeyUsagePurpose::DigitalSignature];
    ee_params.extended_key_usages = vec![rcgen::ExtendedKeyUsagePurpose::EmailProtection];
    // AKI is populated by rcgen from the issuer (CA) cert's subject key.
    ee_params.use_authority_key_identifier_extension = true;
    // Explicit non-CA so validators can distinguish from intermediate CAs.
    ee_params.is_ca = rcgen::IsCa::ExplicitNoCa;
    ee_params.not_before = time::OffsetDateTime::now_utc()
        .checked_sub(time::Duration::days(1))
        .ok_or("EE cert: time underflow")?;
    ee_params.not_after = time::OffsetDateTime::now_utc()
        .checked_add(time::Duration::days(3650)) // 10 years
        .ok_or("EE cert: time overflow")?;

    let ee_cert = ee_params
        .signed_by(&ee_key, &ca_cert, &ca_key)
        .map_err(|e| format!("Failed to sign end-entity certificate: {e}"))?;

    // --- Step 3: assemble the PEM chain and persist ---
    //
    // The signcert passed to `c2pa::create_signer::from_keys` is parsed by
    // x509_parser's `Pem::iter_from_buffer`, which reads every PEM block in
    // order. The end-entity cert must come first; the CA cert follows.
    let chain_pem = format!("{}{}", ee_cert.pem(), ca_cert.pem());
    let key_pem = ee_key.serialize_pem();

    std::fs::write(&cert_path, chain_pem.as_bytes())
        .map_err(|e| format!("Failed to write certificate chain: {e}"))?;
    std::fs::write(&key_path, key_pem.as_bytes())
        .map_err(|e| format!("Failed to write key: {e}"))?;

    // SECURITY: Restrict the private key file to owner-read/write only (0600).
    // Without this, the file inherits the process umask, which is typically
    // 0644 — meaning any other process running as the same OS user (or with
    // access to the user's home directory) can read the signing key and forge
    // C2PA provenance chains under the institution's identity.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = std::fs::metadata(&key_path)
            .map_err(|e| format!("Failed to stat key file: {e}"))?
            .permissions();
        perms.set_mode(0o600);
        std::fs::set_permissions(&key_path, perms)
            .map_err(|e| format!("Failed to set key file permissions: {e}"))?;
    }

    log::info!(
        "Generated C2PA certificate chain at {}",
        cert_path.display()
    );

    Ok((chain_pem.into_bytes(), key_pem.into_bytes()))
}

// ===== Signing =====

/// Public RFC 3161 timestamp-authority URL used by `sign_file`.
/// HTTP (not HTTPS) is correct here — the signed TSA token's integrity
/// is the trust boundary, not the transport. DigiCert's TSA accepts
/// HTTP. Surfaced as a const so the pre-seal disclosure on the protect
/// page can display it without duplicating the literal.
pub const TSA_URL: &str = "http://timestamp.digicert.com";

/// Fingerprint of the active signing certificate as colon-separated hex
/// pairs (the conventional human-comparison form).
///
/// Reads the per-install local CA's end-entity certificate from
/// `<data_dir>/certs/signing_cert.pem` via `ensure_certificate`, takes
/// the first PEM block (the EE cert, not the CA root), DER-decodes it,
/// hashes the raw certificate bytes with SHA-256, and renders as
/// `xx:xx:xx:...:xx`. Surfaced for the pre-seal disclosure block on the
/// protect page so signers can compare the embedded certificate against
/// the one they expected to use.
/// The name other tools show as the signer: the common name, then the
/// organisation, of this install's end-entity signing certificate, as
/// "CN" or "CN, O" when they differ. Read from the certificate itself, so
/// an install still on a pre-v1.3.0 certificate shows what it really says.
pub fn signing_cert_display_name(data_dir: &Path) -> Result<String, String> {
    let (cert_pem, _key_pem) = ensure_certificate(data_dir)?;
    let pem = x509_parser::pem::Pem::iter_from_buffer(&cert_pem)
        .next()
        .ok_or("No certificate in the signing chain")?
        .map_err(|e| format!("Failed to read signing certificate PEM: {e}"))?;
    let cert = pem
        .parse_x509()
        .map_err(|e| format!("Failed to parse signing certificate: {e}"))?;
    let subject = cert.subject();
    let cn = subject
        .iter_common_name()
        .next()
        .and_then(|a| a.as_str().ok())
        .map(str::to_string);
    let org = subject
        .iter_organization()
        .next()
        .and_then(|a| a.as_str().ok())
        .map(str::to_string);
    Ok(match (cn, org) {
        (Some(cn), Some(org)) if cn != org => format!("{cn}, {org}"),
        (Some(cn), _) => cn,
        (None, Some(org)) => org,
        (None, None) => "Unnamed signer".to_string(),
    })
}

pub fn signing_cert_fingerprint_hex(data_dir: &Path) -> Result<String, String> {
    let (cert_pem, _key_pem) = ensure_certificate(data_dir)?;
    let pem_str = std::str::from_utf8(&cert_pem)
        .map_err(|_| "Certificate PEM is not valid UTF-8".to_string())?;

    // Extract the first PEM block (the end-entity cert; the CA root
    // follows it in the chain).
    let begin = pem_str
        .find("-----BEGIN CERTIFICATE-----")
        .ok_or("Certificate PEM is missing BEGIN marker")?;
    let end_marker = "-----END CERTIFICATE-----";
    let end_after = pem_str[begin..]
        .find(end_marker)
        .ok_or("Certificate PEM is missing END marker")?;
    let block_end = begin + end_after + end_marker.len();
    let block = &pem_str[begin..block_end];

    // Strip headers + whitespace to get the base64 body.
    let b64: String = block
        .lines()
        .filter(|line| !line.starts_with("-----"))
        .collect::<Vec<&str>>()
        .join("");

    use std::io::Read;
    let mut decoder = base64::Base64Decoder::new(b64.as_bytes());
    let mut der = Vec::new();
    decoder
        .read_to_end(&mut der)
        .map_err(|e| format!("Failed to base64-decode certificate DER: {e}"))?;

    let mut hasher = Sha256::new();
    hasher.update(&der);
    let digest = hasher.finalize();

    Ok(digest
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect::<Vec<String>>()
        .join(":"))
}

/// Map a human-readable licence string to its canonical URI.
///
/// Returns `Some(uri)` for the five Creative Commons licences and CC0.
/// Returns `None` for `"All Rights Reserved"` and any unrecognised string.
///
/// For "All Rights Reserved" we intentionally omit the `license` URI field on
/// `stds.schema-org.CreativeWork`, because there is no standardised URI for
/// proprietary unlicenced content. We still emit the CreativeWork assertion
/// itself with `copyrightNotice` set to the human-readable label, so verifiers
/// reading creator + copyright still get useful data.
fn license_to_uri(license: &str) -> Option<&'static str> {
    match license {
        "CC BY 4.0" => Some("https://creativecommons.org/licenses/by/4.0/"),
        "CC BY-SA 4.0" => Some("https://creativecommons.org/licenses/by-sa/4.0/"),
        "CC BY-NC 4.0" => Some("https://creativecommons.org/licenses/by-nc/4.0/"),
        "CC BY-ND 4.0" => Some("https://creativecommons.org/licenses/by-nd/4.0/"),
        "CC0 1.0" => Some("https://creativecommons.org/publicdomain/zero/1.0/"),
        // "All Rights Reserved" and any unknown string: no URI emitted.
        _ => None,
    }
}

/// AI-training + data-mining usage policy keyed by `cawg.training-mining`
/// entry key, per CAWG Training and Data Mining 1.1. Returns one of `"allowed"`, `"notAllowed"`,
/// or `"constrained"` for each of the four canonical reasons.
///
/// v1.0 policy is intentionally binary: CC0 permits everything (public domain
/// cannot legally prohibit it); all other licences prohibit everything by
/// default. Per-asset override is deferred to v1.1 when the UI exposes a
/// toggle. The CC0 carve-out resolves the contradiction the Generator-track
/// audit flagged: a CC0 file with `notAllowed` on every training reason was
/// asserting a restriction the licence explicitly waives.
fn training_mining_for_license(license: &str) -> serde_json::Value {
    // Canonical reason IDs per C2PA 2.1 §18.18.
    // Entry keys per CAWG Training and Data Mining 1.1.
    const REASONS: &[&str] = &[
        "cawg.ai_generative_training",
        "cawg.ai_inference",
        "cawg.ai_training",
        "cawg.data_mining",
    ];
    let policy = if license == "CC0 1.0" {
        "allowed"
    } else {
        "notAllowed"
    };
    let mut entries = serde_json::Map::new();
    for reason in REASONS {
        entries.insert(reason.to_string(), serde_json::json!({ "use": policy }));
    }
    serde_json::Value::Object(entries)
}

/// C2PA action vocabulary surfaced to the Protect-page action selector.
///
/// Generator-track audit item #9 (2026-05-22): the previous implementation
/// hardcoded `c2pa.created` regardless of provenance, which falsified the
/// manifest for institutions publishing or re-distributing pre-existing
/// content. The selector lets the producer declare which canonical action
/// best matches their workflow.
///
/// Maps to:
/// * [`SignAction::Created`] → `c2pa.created` (the producer authored the
///   content; default).
/// * [`SignAction::Published`] → `c2pa.opened` then `c2pa.published` (the
///   producer is re-distributing pre-existing content; combined with the
///   `parentOf` ingredient added in audit item #8, this preserves the
///   upstream creator's manifest while declaring our publication event).
///   `c2pa.opened` comes first because C2PA 2.x requires it; see
///   [`sign_file`].
///
/// `digitalSourceType` is only emitted for `Created` (where we know
/// the source is a human-authored capture); `Published` omits it
/// because the original capture is described by the parent ingredient
/// rather than re-claimed by us.
#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum SignAction {
    #[default]
    Created,
    Published,
}

impl SignAction {
    /// The C2PA action label string emitted in the manifest.
    fn label(self) -> &'static str {
        match self {
            SignAction::Created => "c2pa.created",
            SignAction::Published => "c2pa.published",
        }
    }
}

/// How the signer says the content was made (Paul, 1 December 2026;
/// docs/research/control-decisions-2026-12.md). Written as the IPTC digital
/// source type on the `c2pa.created` action. It is the signer's statement,
/// recorded by Jura Trace, not something Trace observed.
///
/// There is no "not stated" choice: C2PA 2.x requires a source type on every
/// `c2pa.created` action, and c2pa-rs refuses to sign one without it.
#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SourceKind {
    /// A camera or scanner, no AI: `digitalCapture`.
    Capture,
    /// Made by people with non-generative software: `digitalCreation`.
    DigitalCreation,
    /// Made by people with help from a generative AI tool:
    /// `compositeWithTrainedAlgorithmicMedia`.
    AiAssisted,
    /// Generated by an AI tool: `trainedAlgorithmicMedia`.
    AiGenerated,
}

const IPTC_DST: &str = "http://cv.iptc.org/newscodes/digitalsourcetype/";

impl SourceKind {
    fn iptc_term(self) -> &'static str {
        match self {
            SourceKind::Capture => "digitalCapture",
            SourceKind::DigitalCreation => "digitalCreation",
            SourceKind::AiAssisted => "compositeWithTrainedAlgorithmicMedia",
            SourceKind::AiGenerated => "trainedAlgorithmicMedia",
        }
    }

    fn uses_ai(self) -> bool {
        matches!(self, SourceKind::AiAssisted | SourceKind::AiGenerated)
    }
}

/// Longest AI tool or model name kept, in characters.
pub const MODEL_NAME_MAX_CHARS: usize = 80;

/// The signer's statement of how the content was made, with the AI tool or
/// model they name, if any.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct HowMade {
    pub kind: SourceKind,
    #[serde(default)]
    pub model: Option<String>,
}

impl HowMade {
    #[cfg(test)]
    pub fn new(kind: SourceKind, model: Option<&str>) -> Self {
        Self {
            kind,
            model: model.map(str::to_string),
        }
    }

    /// The model name to write: trimmed, control characters removed, at most
    /// [`MODEL_NAME_MAX_CHARS`] characters, and only for the two AI choices.
    fn model_to_write(&self) -> Option<String> {
        if !self.kind.uses_ai() {
            return None;
        }
        let cleaned: String = self
            .model
            .as_deref()?
            .chars()
            .filter(|c| !c.is_control())
            .collect::<String>()
            .trim()
            .chars()
            .take(MODEL_NAME_MAX_CHARS)
            .collect();
        (!cleaned.trim().is_empty()).then(|| cleaned.trim().to_string())
    }
}

/// An invisible watermark the signed pixels already carry, written into the
/// manifest as a `c2pa.soft-binding` assertion with a `c2pa.watermarked`
/// action (B1 phase 4; Paul, 1 December 2026). The caller vouches that the
/// file being signed is the marked copy: `crate::watermark` finds the binding
/// by the file's hash in the watermark register.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoftBindingValue {
    /// Algorithm name from the C2PA soft-binding algorithm list.
    pub alg: String,
    /// The value, in the algorithm's own format, written as a CBOR byte string.
    pub value: Vec<u8>,
}

/// The watermark action. C2PA 2.2 names it `c2pa.watermarked`; 2.3 renamed it
/// `c2pa.watermarked.bound`. Trace's manifests follow 2.2, where its
/// conformance record is, so the 2.2 name stays until the claim moves on.
pub const WATERMARKED_ACTION: &str = "c2pa.watermarked";

/// The values of every soft-binding block for `alg` in a manifest's
/// assertions. Byte strings come back from the reader either as an array of
/// numbers or as a json_b64 `b64'...'` string; both are accepted.
pub fn soft_binding_values(info: &ManifestInfo, alg: &str) -> Vec<Vec<u8>> {
    use ::base64::Engine;
    let bytes_of = |v: &serde_json::Value| -> Option<Vec<u8>> {
        match v {
            serde_json::Value::Array(items) => items
                .iter()
                .map(|i| i.as_u64().and_then(|n| u8::try_from(n).ok()))
                .collect(),
            serde_json::Value::String(s) => {
                let inner = s.strip_prefix("b64'")?.strip_suffix('\'')?;
                ::base64::engine::general_purpose::STANDARD
                    .decode(inner)
                    .ok()
            }
            _ => None,
        }
    };
    info.assertions
        .iter()
        .filter(|a| a.label == "c2pa.soft-binding" || a.label.starts_with("c2pa.soft-binding__"))
        .filter_map(|a| serde_json::from_str::<serde_json::Value>(&a.value).ok())
        .filter(|d| d.get("alg").and_then(|v| v.as_str()) == Some(alg))
        .flat_map(|d| {
            d.get("blocks")
                .and_then(|b| b.as_array())
                .cloned()
                .unwrap_or_default()
        })
        .filter_map(|block| block.get("value").and_then(bytes_of))
        .collect()
}

/// Sign a file with a C2PA provenance manifest.
///
/// Creates a new file at `output` with an embedded C2PA manifest containing
/// the specified creator information, licence, action, and AI training opt-out.
///
/// `tsa_url` is the RFC 3161 timestamp authority, or `None` to sign without a
/// trusted timestamp. Requesting one sends a hash of the signature to that
/// host, so callers decide it from [`crate::network_mode::signing_timestamp`]
/// rather than hard-coding it (BL-CLAIM-004).
#[allow(clippy::too_many_arguments)]
#[cfg(test)]
pub fn sign_file(
    source: &Path,
    output: &Path,
    creator_name: &str,
    license: Option<&str>,
    action: SignAction,
    cert: &[u8],
    key: &[u8],
    tsa_url: Option<&str>,
) -> Result<ManifestInfo, String> {
    // Callers that do not say how the content was made keep the camera
    // statement Jura Trace wrote before v1.3.0. Production paths go through
    // `sign_file_with_active_mode` and the REST route, which pass the
    // signer's own choice.
    sign_file_how(
        source,
        output,
        creator_name,
        license,
        action,
        Some(&HowMade::new(SourceKind::Capture, None)),
        None,
        cert,
        key,
        tsa_url,
    )
}

/// [`sign_file`], with the signer's statement of how the content was made.
/// Required for [`SignAction::Created`]; ignored for `Published`, where the
/// source is described by the parent ingredient.
///
/// `soft_binding` is the watermark the source already carries, if any (see
/// [`SoftBindingValue`]).
///
/// Keeps every metadata field. Production paths call
/// [`sign_file_how_with`] with the signer's choice.
#[allow(clippy::too_many_arguments)]
#[cfg(test)]
pub fn sign_file_how(
    source: &Path,
    output: &Path,
    creator_name: &str,
    license: Option<&str>,
    action: SignAction,
    how_made: Option<&HowMade>,
    soft_binding: Option<&SoftBindingValue>,
    cert: &[u8],
    key: &[u8],
    tsa_url: Option<&str>,
) -> Result<ManifestInfo, String> {
    sign_file_how_with(
        source,
        output,
        creator_name,
        license,
        action,
        how_made,
        soft_binding,
        cert,
        key,
        tsa_url,
        false,
    )
}

/// The `c2pa.edited.metadata` action Trace records when it leaves location
/// or camera serial numbers out of a signed copy.
pub const METADATA_REMOVED_ACTION: &str = "c2pa.edited.metadata";

/// [`sign_file_how`], with the signer's choice to leave the picture's
/// location and camera serial numbers out of the signed copy (W48-17,
/// Paul 7 Dec 2026). Off by default: the copy keeps every field, as
/// evidence teams may need. On, the values are blanked in a temporary copy
/// (see [`crate::sign_privacy`]) and that copy is signed; the original file
/// is never changed. When something was removed, the credential says so
/// with a `c2pa.edited.metadata` action.
#[allow(clippy::too_many_arguments)]
pub fn sign_file_how_with(
    source: &Path,
    output: &Path,
    creator_name: &str,
    license: Option<&str>,
    action: SignAction,
    how_made: Option<&HowMade>,
    soft_binding: Option<&SoftBindingValue>,
    cert: &[u8],
    key: &[u8],
    tsa_url: Option<&str>,
    remove_location_and_serial: bool,
) -> Result<ManifestInfo, String> {
    // Every signing path comes through here: Protect, watermark signing,
    // POST /api/v1/protect/sign and `jura sign`. c2pa-rs 0.92 with the `pdf`
    // feature can write a PDF manifest, so the format is checked here
    // rather than left to the library (B5).
    if let Some(refusal) = signing_refusal(source) {
        return Err(refusal);
    }

    let file_name = source
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();

    let license_value = license.unwrap_or("All Rights Reserved");

    // Build the base assertions array, then conditionally append the schema-org
    // CreativeWork assertion when a canonical licence URI is available (JTV-120).
    //
    // Version sourced from CARGO_PKG_VERSION so manifest provenance stays
    // accurate across rc.x cuts and the v1.0.x maintenance line (was
    // hardcoded "0.9.0" until 2026-05-22). Three views of the same name +
    // version triple:
    //  - `claim_generator_info` (v2.x canonical): array of ClaimGeneratorInfoMap.
    //  - `claim_generator` (v1.x legacy): kept for backwards-compatibility with
    //    pre-v2 readers; harmless to emit alongside the new field.
    //  - `software_agent_map`: same object used inline on each action.
    const PRODUCT: &str = "Jura Trace";
    let pkg_ver = env!("CARGO_PKG_VERSION");
    let software_agent_map = serde_json::json!({
        "name": PRODUCT,
        "version": pkg_ver,
        // Optional `operating_system`: Generator-track auditors flag this as
        // a nice-to-have. Cheap to emit.
        "operating_system": std::env::consts::OS,
    });
    let claim_generator_info = serde_json::json!([
        { "name": PRODUCT, "version": pkg_ver }
    ]);
    let claim_generator = format!("{PRODUCT}/{pkg_ver}");

    // Manifest assertions, rebuilt for C2PA 2.x conformance (Generator-track
    // audit 2026-05-22):
    //   * `c2pa.actions` emits softwareAgent as a ClaimGeneratorInfoMap
    //     object (was a bare string, deprecated in v2.x) and now carries
    //     `digitalSourceType` as a per-action field (was misplaced inside
    //     stds.iptc).
    //   * `stds.schema-org.CreativeWork` always emitted with creator +
    //     copyrightNotice; licence URI added when canonical.
    //   * `cawg.training-mining` (CAWG 1.1) with licence-aware policy.
    //   * `stds.iptc` removed entirely — the only field we wrote there
    //     (DigitalSourceType) now lives inside the action, and
    //     plus:DataMining is superseded by c2pa.training-mining.
    let mut creative_work = serde_json::json!({
        "@context": "https://schema.org",
        "@type": "CreativeWork",
        "creator": creator_name,
        "copyrightNotice": license_value,
    });
    if let Some(uri) = license_to_uri(license_value) {
        creative_work["license"] = serde_json::Value::String(uri.to_string());
    }

    // Build the action object, omitting digitalSourceType when the action
    // is `c2pa.published` because the source is described by the parent
    // ingredient rather than re-claimed by the publisher (Generator-track
    // audit item #9).
    //
    // On `c2pa.created`, the source type is the signer's own choice
    // (`HowMade`). For the two AI choices, a named tool or model goes in the
    // action's `softwareAgent`, the field the C2PA examples and the public
    // Verify site use for the AI tool; Jura Trace stays named as the claim
    // generator.
    let how_made = match action {
        SignAction::Created => Some(how_made.ok_or_else(|| {
            "Say how this was made before signing: camera or scanner, software, with AI help, or AI-generated.".to_string()
        })?),
        SignAction::Published => None,
    };
    let ai_agent = how_made
        .and_then(HowMade::model_to_write)
        .map(|name| serde_json::json!({ "name": name }));
    let mut action_obj = serde_json::json!({
        "action": action.label(),
        "softwareAgent": ai_agent.unwrap_or_else(|| software_agent_map.clone()),
        "parameters": {
            "name": creator_name
        }
    });
    if let Some(how) = how_made {
        action_obj["digitalSourceType"] =
            serde_json::Value::String(format!("{IPTC_DST}{}", how.kind.iptc_term()));
    }

    // `created: true` marks this as an assertion Jura Trace itself makes, so
    // it is written to the claim's created assertions. c2pa-rs 0.92 puts an
    // unmarked actions assertion among the gathered assertions and, under the
    // Edit intent, synthesises a second, created actions assertion just for
    // `c2pa.opened`. Marked, the `c2pa.opened` that intent adds goes in front
    // of our own action in this one assertion, as it did on 0.91.
    let mut actions = vec![action_obj];

    // The signer chose to leave location and camera serials out. The
    // values are blanked in a copy with the same file name (the name can
    // reach the manifest), in a private temporary folder that is removed
    // when signing ends.
    let mut scrubbed_dir = None;
    let mut sign_source = source.to_path_buf();
    if remove_location_and_serial {
        let mut bytes =
            std::fs::read(source).map_err(|e| format!("Failed to read the file to sign: {e}"))?;
        let removed = crate::sign_privacy::scrub(&mut bytes);
        if removed.any() {
            let dir = tempfile::tempdir()
                .map_err(|e| format!("Failed to make a temporary folder for signing: {e}"))?;
            let name = if file_name.is_empty() {
                "image".to_string()
            } else {
                file_name.clone()
            };
            let copy = dir.path().join(name);
            std::fs::write(&copy, &bytes)
                .map_err(|e| format!("Failed to write the copy to sign: {e}"))?;
            let what = match (removed.location, removed.camera_serial) {
                (true, true) => "Location and camera serial numbers removed",
                (true, false) => "Location removed",
                _ => "Camera serial numbers removed",
            };
            actions.push(serde_json::json!({
                "action": METADATA_REMOVED_ACTION,
                "softwareAgent": software_agent_map.clone(),
                "description": what,
            }));
            sign_source = copy;
            scrubbed_dir = Some(dir);
        }
    }

    if soft_binding.is_some() {
        // Trace added the mark, so Trace is the agent here even when an AI
        // tool made the picture.
        actions.push(serde_json::json!({
            "action": WATERMARKED_ACTION,
            "softwareAgent": software_agent_map,
        }));
    }
    let mut assertions = vec![
        serde_json::json!({
            "label": "c2pa.actions",
            "created": true,
            "data": {
                "actions": actions
            }
        }),
        serde_json::json!({
            "label": "stds.schema-org.CreativeWork",
            "data": creative_work
        }),
        // CAWG Training and Data Mining 1.1: `c2pa.training-mining` was
        // removed in C2PA 2.0 (Paul, 1 December 2026).
        serde_json::json!({
            "label": "cawg.training-mining",
            "data": {
                "entries": training_mining_for_license(license_value)
            }
        }),
    ];
    // The soft binding, created by Trace like the actions assertion. The
    // value goes in as a json_b64 marker so c2pa-rs writes a CBOR byte
    // string, as the schema requires. The scope is empty: the mark covers the
    // whole image.
    if let Some(sb) = soft_binding {
        use ::base64::Engine;
        assertions.push(serde_json::json!({
            "label": "c2pa.soft-binding",
            "created": true,
            "data": {
                "alg": sb.alg,
                "blocks": [{
                    "scope": {},
                    "value": format!(
                        "b64'{}'",
                        ::base64::engine::general_purpose::STANDARD.encode(&sb.value)
                    ),
                }],
            }
        }));
    }

    let manifest_def = serde_json::json!({
        "claim_generator": claim_generator,
        "claim_generator_info": claim_generator_info,
        "title": file_name,
        "assertions": assertions
    });

    let mut builder = c2pa::Builder::from_context(trust_context()?)
        .with_definition(manifest_def.to_string())
        .map_err(|e| format!("Failed to create C2PA builder: {e}"))?;

    // If the source file already carries a C2PA manifest, attach it as a
    // `parentOf` ingredient so the chain of provenance is preserved across
    // re-signing. Generator-track audit item #8 (2026-05-22): without this,
    // re-signing a Pixel-Camera-signed or Adobe-signed file would discard
    // the prior signer entirely, breaking interop tests and journalist /
    // institution workflows that intentionally sign already-credentialed
    // assets. The check is best-effort: an unreadable or unsigned source
    // skips the ingredient and proceeds to sign normally.
    if let Some(fmt) = ::c2pa::format_from_path(source) {
        if let Ok(mut stream) = std::fs::File::open(source) {
            let ingredient_json = serde_json::json!({
                "title": file_name.clone(),
                "format": fmt,
                "relationship": "parentOf"
            })
            .to_string();
            // add_ingredient_from_stream silently no-ops when the source has
            // no manifest, which is what we want — both signed and unsigned
            // sources go through the same path.
            let _ = builder.add_ingredient_from_stream(ingredient_json, &fmt, &mut stream);
        }
    }

    // C2PA 2.x requires the first action to be `c2pa.created` or
    // `c2pa.opened`. Publishing pre-existing content is an edit of it, so
    // the Edit intent puts `c2pa.opened`, pointing at the parent ingredient,
    // ahead of our `c2pa.published`. When the source has no manifest there is
    // no parent yet, and the intent makes one from the source file itself.
    //
    // Until v1.2.0 Published mode wrote `c2pa.published` alone. c2pa-rs 0.90
    // signed that without checking it; 0.91 verifies after signing, rejects
    // it as `assertion.action.malformed`, and reports files signed that way
    // as invalid when it reads them.
    if action == SignAction::Published {
        builder.set_intent(c2pa::BuilderIntent::Edit);
    }

    let signer = c2pa::create_signer::from_keys(
        cert,
        key,
        c2pa::SigningAlg::Es256,
        tsa_url.map(String::from),
    )
    .map_err(|e| format!("Failed to create signer: {e}"))?;

    let signed = builder.sign_file(&*signer, &sign_source, output);
    drop(scrubbed_dir);
    // Network activity log (W48-17 P13): c2pa-rs makes the time-stamp
    // request itself, so the row's result is the signing result. When
    // signing failed, Settings says the request was attempted.
    if let Some(host) = tsa_url.and_then(crate::net_log::host_only) {
        crate::net_log::record(crate::net_log::NetEvent::new(
            crate::net_log::NetPurpose::SigningTimestamp,
            host,
            crate::net_log::StartedBy::You,
            crate::net_log::Sent::SignatureHash,
            if signed.is_ok() {
                crate::net_log::Outcome::Ok
            } else {
                crate::net_log::Outcome::Failed
            },
        ));
    }
    signed.map_err(|e| format!("Failed to sign file: {e}"))?;

    // Read back the manifest we just created. Always standard mode — signing is local-only.
    read_manifest(output, false)?
        .ok_or_else(|| "Signed file but could not read back manifest".to_string())
}

// ===== Validity derivation =====

/// Derive `(is_valid, valid_at_signing)` from the JSON returned by `c2pa::Reader::json()`.
///
/// Fully valid: no failures, or failures only contain `signingCredential.untrusted`
/// (self-signed cert — manifest is structurally sound, cert just isn't in a trust list).
///
/// Valid at signing: failures are only cert-soft (`untrusted` and/or `expired`) AND the
/// active manifest success list includes a validated timestamp plus a cryptographically
/// valid claim signature. Short-lived signing certs (e.g. Google Pixel Camera) rely on
/// this — the trusted timestamp proves the signature was issued while the cert was still
/// in its original validity window.
///
/// CAWG identity assertion failures (`cawg.x509.*`, `cawg.identity.*`) are
/// left out, as c2pa-rs leaves them out of its own validation state: they
/// concern the identity assertion, not the manifest. Trace reports them
/// separately in [`ManifestInfo::cawg_identity`].
fn derive_validity(json: &serde_json::Value) -> (bool, bool) {
    let active_results = json
        .get("validation_results")
        .and_then(|vr| vr.get("activeManifest"));
    let codes_of = |key: &str| -> Vec<String> {
        active_results
            .and_then(|am| am.get(key))
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|s| s.get("code").and_then(|c| c.as_str()).map(String::from))
                    .collect()
            })
            .unwrap_or_default()
    };
    let failure_codes: Vec<String> = codes_of("failure")
        .into_iter()
        .filter(|c| !is_cawg_identity_code(c))
        .collect();
    let success_codes = codes_of("success");

    let only_cert_soft_failures = !failure_codes.is_empty()
        && failure_codes
            .iter()
            .all(|c| c == "signingCredential.untrusted" || c == "signingCredential.expired");
    let has_expired = failure_codes
        .iter()
        .any(|c| c == "signingCredential.expired");
    let has_validated_timestamp = success_codes
        .iter()
        .any(|c| c == "timeStamp.validated" || c == "timeStamp.trusted");
    let has_valid_claim_sig = success_codes
        .iter()
        .any(|c| c == "claimSignature.validated");

    if failure_codes.is_empty() || (only_cert_soft_failures && !has_expired) {
        (true, false)
    } else if only_cert_soft_failures
        && has_expired
        && has_validated_timestamp
        && has_valid_claim_sig
    {
        (true, true)
    } else {
        (false, false)
    }
}

/// Extract validation checks from one entry in `ingredientDeltas[].validationDeltas`.
///
/// The `delta` argument is the `validationDeltas` object for a single ingredient,
/// containing optional `success`, `informational`, and `failure` arrays.
/// Resolve the validation-checks source for an ingredient manifest in a chain.
///
/// Source priority (revised 2026-04-26 after the Google Pixel Zoom Enhance
/// "Content Credential unavailable or invalid" misreport):
///
/// 1. The ingredient's own embedded `validation_results.activeManifest` block
///    — the AUTHORITATIVE source for the ingredient's own claim signature,
///    data hash, timestamp and assertion-hash outcomes.
///
/// 2. Top-level `validation_results.ingredientDeltas[]` matched by URI. The
///    URI is keyed on the PARENT manifest's label + the parent's
///    `c2pa.ingredient` assertion path (not the child's label), so the
///    matcher must search for the parent label, not the child label.
///
/// 3. Positional fallback — the nth top-level ingredient delta corresponds
///    to the nth ingredient in walk order. Last-resort only because c2pa-rs
///    occasionally emits a single summary delta (`ingredient.manifest.validated`
///    + cert-state failures) which, taken alone, drops the full success-code
///      set the user needs to see in the L3 panel.
///
/// Embedded is preferred because the delta is a c2pa-rs *summary* of the
/// ingredient's status from the parent's signing-time perspective, while the
/// embedded block is the FULL validation outcome.
fn resolve_ingredient_validation_source<'a>(
    ingredient: &'a serde_json::Value,
    parent_label: &str,
    ingredient_deltas: &[&'a serde_json::Value],
    ingredient_order: usize,
) -> Option<&'a serde_json::Value> {
    ingredient
        .get("validation_results")
        .and_then(|vr| vr.get("activeManifest"))
        .or_else(|| {
            // URI match: look for a delta whose ingredientAssertionURI references
            // this parent claim's ingredient assertion. c2pa-rs URIs are of the form
            //   self#jumbf=/c2pa/<parent_label>/c2pa.assertions/c2pa.ingredient[.vN]
            ingredient_deltas
                .iter()
                .find(|d| {
                    d.get("ingredientAssertionURI")
                        .and_then(|u| u.as_str())
                        .map(|uri| uri.contains(parent_label))
                        .unwrap_or(false)
                })
                .copied()
                .and_then(|d| d.get("validationDeltas"))
        })
        .or_else(|| {
            ingredient_deltas
                .get(ingredient_order)
                .and_then(|d| d.get("validationDeltas"))
        })
}

fn extract_validation_checks_from_delta(delta: &serde_json::Value) -> Vec<ValidationCheck> {
    let mut checks = Vec::new();
    for (outcome, key) in [
        ("pass", "success"),
        ("info", "informational"),
        ("fail", "failure"),
    ] {
        if let Some(arr) = delta.get(key).and_then(|v| v.as_array()) {
            for entry in arr {
                let code = entry
                    .get("code")
                    .and_then(|v| v.as_str())
                    .unwrap_or("unknown")
                    .to_string();
                let explanation = entry
                    .get("explanation")
                    .and_then(|v| v.as_str())
                    .map(String::from);
                checks.push(ValidationCheck {
                    code,
                    outcome: outcome.to_string(),
                    explanation,
                });
            }
        }
    }
    checks
}

/// Derive `(is_valid, valid_at_signing)` from a `validationDeltas` object within
/// an `ingredientDelta` entry.  Uses the same cert-soft logic as `derive_validity`.
fn derive_validity_from_delta(delta: &serde_json::Value) -> (bool, bool) {
    let codes_of = |key: &str| -> Vec<String> {
        delta
            .get(key)
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|s| s.get("code").and_then(|c| c.as_str()).map(String::from))
                    .collect()
            })
            .unwrap_or_default()
    };
    let failure_codes: Vec<String> = codes_of("failure")
        .into_iter()
        .filter(|c| !is_cawg_identity_code(c))
        .collect();
    let success_codes = codes_of("success");

    let only_cert_soft_failures = !failure_codes.is_empty()
        && failure_codes
            .iter()
            .all(|c| c == "signingCredential.untrusted" || c == "signingCredential.expired");
    let has_expired = failure_codes
        .iter()
        .any(|c| c == "signingCredential.expired");
    let has_validated_timestamp = success_codes
        .iter()
        .any(|c| c == "timeStamp.validated" || c == "timeStamp.trusted");
    let has_valid_claim_sig = success_codes
        .iter()
        .any(|c| c == "claimSignature.validated");

    if failure_codes.is_empty() || (only_cert_soft_failures && !has_expired) {
        (true, false)
    } else if only_cert_soft_failures
        && has_expired
        && has_validated_timestamp
        && has_valid_claim_sig
    {
        (true, true)
    } else {
        (false, false)
    }
}

/// Extract individual validation checks from the c2pa-rs JSON for display.
fn extract_validation_checks(json: &serde_json::Value) -> Vec<ValidationCheck> {
    let mut checks = Vec::new();
    let active = json
        .get("validation_results")
        .and_then(|vr| vr.get("activeManifest"));

    let Some(am) = active else {
        return checks;
    };

    for (outcome, key) in [
        ("pass", "success"),
        ("info", "informational"),
        ("fail", "failure"),
    ] {
        if let Some(arr) = am.get(key).and_then(|v| v.as_array()) {
            for entry in arr {
                let code = entry
                    .get("code")
                    .and_then(|v| v.as_str())
                    .unwrap_or("unknown")
                    .to_string();
                let explanation = entry
                    .get("explanation")
                    .and_then(|v| v.as_str())
                    .map(String::from);
                checks.push(ValidationCheck {
                    code,
                    outcome: outcome.to_string(),
                    explanation,
                });
            }
        }
    }
    checks
}

// ===== Reading helpers =====

/// Extract a base64-encoded thumbnail and its MIME type from a manifest's assertions array.
///
/// c2pa-rs serialises thumbnail assertions with labels of the form
/// `c2pa.thumbnail.claim.jpeg`, `c2pa.thumbnail.claim.png`, or
/// `c2pa.thumbnail.ingredient.jpeg` etc.  The assertion `data` field is
/// serialised as a JSON object `{ "identifier": "…", "format": "image/jpeg" }`
/// where the actual bytes live in the reader's resource store, **or** as a
/// plain base64 string in older c2pa-rs serialisations.
///
/// Because c2pa-rs 0.76 does not expose resource bytes in the JSON snapshot
/// directly, this function handles both representations:
///
/// - If `data` is an object with a `"data"` key whose value is a base64
///   string (some builds embed it inline), use that directly.
/// - If `data` is an object with only a resource reference
///   (`"identifier"` / `"format"`), record the MIME from the `"format"` key
///   and return `None` for the bytes (resource resolution requires the live
///   `Reader` handle, which is not threaded through here).
/// - If `data` is itself a base64 string, use it directly.
///
/// Returns `(Option<base64_string>, Option<mime_type>)`.
fn extract_thumbnail_from_assertions(
    assertions: &serde_json::Value,
) -> (Option<String>, Option<String>) {
    let arr = match assertions.as_array() {
        Some(a) => a,
        None => return (None, None),
    };

    for assertion in arr {
        let label = assertion
            .get("label")
            .and_then(|v| v.as_str())
            .unwrap_or("");

        if !label.starts_with("c2pa.thumbnail") {
            continue;
        }

        // Derive MIME type from the label suffix: "…jpeg" → "image/jpeg", "…png" → "image/png"
        let mime_from_label = if label.ends_with(".jpeg") || label.ends_with(".jpg") {
            Some("image/jpeg".to_string())
        } else if label.ends_with(".png") {
            Some("image/png".to_string())
        } else if label.ends_with(".webp") {
            Some("image/webp".to_string())
        } else {
            None
        };

        let data = match assertion.get("data") {
            Some(d) => d,
            None => continue,
        };

        // Case 1: data is a plain base64 string.
        if let Some(b64) = data.as_str() {
            if !b64.is_empty() {
                return (Some(b64.to_string()), mime_from_label);
            }
        }

        // Case 2: data is an object.
        if data.is_object() {
            // Sub-case A: inline base64 bytes in a "data" sub-key.
            if let Some(inner) = data.get("data").and_then(|v| v.as_str()) {
                if !inner.is_empty() {
                    let mime = mime_from_label.or_else(|| {
                        data.get("format")
                            .and_then(|v| v.as_str())
                            .map(String::from)
                    });
                    return (Some(inner.to_string()), mime);
                }
            }

            // Sub-case B: resource reference only — return MIME but no bytes.
            // The resource identifier is present but we cannot resolve it without
            // the live `Reader` handle.  Returning the MIME lets the frontend
            // know a thumbnail exists even when bytes are unavailable.
            let mime = mime_from_label.or_else(|| {
                data.get("format")
                    .and_then(|v| v.as_str())
                    .map(String::from)
            });
            if mime.is_some() {
                return (None, mime);
            }
        }
    }

    (None, None)
}

/// Derive the most user-meaningful "app or device" name from a manifest object.
///
/// Priority:
/// 1. `claim_generator_info[0].name` — structured, tool-specific (e.g. "Google Photos").
/// 2. `signature_info.common_name` — certificate CN (e.g. "Pixel Camera").
/// 3. `claim_generator` raw string, truncated at the first `/` or space followed
///    by a version number so "Jura Trace/0.9.0" becomes "Jura Trace".
fn derive_app_or_device(manifest: &serde_json::Value) -> Option<String> {
    // Priority 1: claim_generator_info[0].name
    if let Some(name) = manifest
        .get("claim_generator_info")
        .and_then(|v| v.as_array())
        .and_then(|arr| arr.first())
        .and_then(|entry| entry.get("name"))
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
    {
        return Some(name.to_string());
    }

    // Priority 2: signature_info.common_name
    if let Some(cn) = manifest
        .get("signature_info")
        .and_then(|si| si.get("common_name"))
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
    {
        return Some(cn.to_string());
    }

    // Priority 3: claim_generator, trimmed to remove version suffixes like "/0.9.0"
    if let Some(raw) = manifest
        .get("claim_generator")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
    {
        // Strip a trailing "/version" component (e.g. "Jura Trace/0.9.0" → "Jura Trace").
        let trimmed = raw.split('/').next().unwrap_or(raw).trim();
        if !trimmed.is_empty() {
            return Some(trimmed.to_string());
        }
    }

    None
}

/// Generate a plain-language content summary from the manifest's assertions.
///
/// Inspects `c2pa.actions` / `c2pa.actions.v2` assertions for:
/// - `digitalSourceType` — presence of AI declarations
/// - action verbs — `c2pa.created`, `c2pa.opened`, `c2pa.edited`, `c2pa.repackaged`
///
/// Also considers ingredient count (multiple ingredients → composite content).
///
/// Returns `None` when there is insufficient information for a meaningful sentence.
fn build_content_summary(manifest: &serde_json::Value) -> Option<String> {
    let assertions = manifest.get("assertions").and_then(|v| v.as_array())?;

    let mut has_ai = false;
    let mut has_computational_capture = false;
    let mut has_digital_capture = false;
    let mut has_digital_creation = false;
    let mut has_edited = false;
    let mut has_created = false;
    let mut actions_found = false;

    // The claim_generator_info name is used to personalise the summary where possible.
    let tool_name: Option<String> = manifest
        .get("claim_generator_info")
        .and_then(|v| v.as_array())
        .and_then(|arr| arr.first())
        .and_then(|e| e.get("name"))
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(String::from)
        .or_else(|| {
            manifest
                .get("signature_info")
                .and_then(|si| si.get("common_name"))
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .map(String::from)
        });

    for assertion in assertions {
        let label = assertion
            .get("label")
            .and_then(|v| v.as_str())
            .unwrap_or("");

        if !label.starts_with("c2pa.actions") {
            continue;
        }

        let data = match assertion.get("data") {
            Some(d) => d,
            None => continue,
        };

        let action_list = data
            .get("actions")
            .and_then(|v| v.as_array())
            .map(|a| a.as_slice())
            .unwrap_or(&[]);

        if !action_list.is_empty() {
            actions_found = true;
        }

        for action in action_list {
            let action_name = action.get("action").and_then(|v| v.as_str()).unwrap_or("");

            // Check digitalSourceType on the action object (C2PA 2.x style).
            let dst = action
                .get("digitalSourceType")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_lowercase();

            if dst.contains("trainedalgorithmicmedia") || dst.contains("compositewithtrained") {
                has_ai = true;
            } else if dst.contains("computationalcapture") {
                has_computational_capture = true;
            } else if dst.contains("digitalcapture") {
                has_digital_capture = true;
            } else if dst.ends_with("/digitalcreation") {
                has_digital_creation = true;
            }

            // Also scan the serialised action JSON for digitalSourceType buried deeper.
            let action_str = serde_json::to_string(action)
                .unwrap_or_default()
                .to_lowercase();
            if action_str.contains("trainedalgorithmicmedia") {
                has_ai = true;
            } else if action_str.contains("computationalcapture") && !has_ai {
                has_computational_capture = true;
            } else if action_str.contains("digitalcapture") && !has_ai && !has_computational_capture
            {
                has_digital_capture = true;
            }

            match action_name {
                "c2pa.created" => has_created = true,
                "c2pa.edited"
                | "c2pa.color_adjustments"
                | "c2pa.cropped"
                | "c2pa.filtered"
                | "c2pa.resized"
                | "c2pa.orientation" => has_edited = true,
                _ => {}
            }
        }
    }

    // Count ingredients for composite-content detection.
    let ingredient_count = manifest
        .get("ingredients")
        .and_then(|v| v.as_array())
        .map(|arr| arr.len())
        .unwrap_or(0);
    let is_composite = ingredient_count > 1;

    // Every sentence is the signer's own statement, attributed as such
    // (provenance review A3, 5 Dec 2026): a credential says what its signer
    // wrote, and for a signer on no trust list nobody has checked who that
    // is. Trace signs; it does not capture, so capture never names a tool.
    let using = |verb: &str| match tool_name.as_deref() {
        Some(name) => format!("{verb} {name}"),
        None => String::new(),
    };
    let mut claims: Vec<String> = Vec::new();

    if is_composite {
        claims.push("this combines several pieces of content".to_string());
    }

    if has_ai {
        claims.push("at least one part was made or changed with an AI tool".to_string());
    } else if has_computational_capture {
        claims.push(format!(
            "this was captured using computational photography{}",
            prefixed(&using("with"))
        ));
    } else if has_digital_capture {
        claims.push("this was made with a camera or scanner, without AI".to_string());
    } else if has_digital_creation {
        claims.push("this was made by people using software, without AI".to_string());
    } else if has_edited && !has_created {
        claims.push(format!(
            "this was opened and edited{}",
            prefixed(&using("in"))
        ));
    } else if has_created && !has_edited {
        claims.push(format!("this was created{}", prefixed(&using("with"))));
    } else if actions_found {
        claims.push(format!("this was processed{}", prefixed(&using("with"))));
    }

    if claims.is_empty() {
        None
    } else {
        Some(format!("The signer says {}.", claims.join(", and ")))
    }
}

/// `" " + s` for a non-empty clause, else nothing.
fn prefixed(s: &str) -> String {
    if s.is_empty() {
        String::new()
    } else {
        format!(" {s}")
    }
}

/// True for the status codes of a CAWG identity assertion that c2pa-rs keeps
/// out of the manifest's validation state (`is_tolerated_manifest_failure_code`
/// in c2pa-rs): every `cawg.x509.*` and `cawg.identity.*` code.
fn is_cawg_identity_code(code: &str) -> bool {
    code.starts_with("cawg.x509.") || code.starts_with("cawg.identity.")
}

/// CAWG status codes that only say no trusted issuer vouched for the
/// identity. Trace configures no CAWG trust list, so these mean the
/// identity was not checked, not that anything is wrong with it.
const CAWG_UNCHECKED_CODES: [&str; 2] = [
    "cawg.x509.credential.untrusted",
    "cawg.ica.untrusted_issuer",
];

/// What Trace can say about a manifest's CAWG identity assertions.
///
/// `None` when the manifest has no `cawg.identity` assertion. Otherwise
/// `NotChecked`, because Trace has no list of trusted identity issuers, or
/// `Failed` when c2pa-rs reports a CAWG failure other than an untrusted
/// issuer (for example the identity signature does not match).
fn cawg_identity_status(
    assertions: &[AssertionInfo],
    checks: &[ValidationCheck],
) -> Option<CawgIdentity> {
    let count = assertions
        .iter()
        .filter(|a| a.label.starts_with("cawg.identity"))
        .count();
    if count == 0 {
        return None;
    }
    let mut codes: Vec<String> = checks
        .iter()
        .filter(|c| c.code.starts_with("cawg."))
        .map(|c| c.code.clone())
        .collect();
    codes.sort();
    codes.dedup();
    let failed = checks.iter().any(|c| {
        c.outcome == "fail"
            && c.code.starts_with("cawg.")
            && !CAWG_UNCHECKED_CODES.contains(&c.code.as_str())
    });
    Some(CawgIdentity {
        status: if failed {
            CawgIdentityStatus::Failed
        } else {
            CawgIdentityStatus::NotChecked
        },
        assertion_count: count,
        codes,
    })
}

// ===== Reading =====

/// Extract a `ManifestInfo` from one manifest object within the full c2pa-rs JSON.
///
/// `manifest` is the JSON object for the specific manifest (e.g.
/// `json["manifests"]["urn:uuid:…"]`).  `full_json` is the entire c2pa-rs
/// reader JSON, used to derive active-manifest validity via
/// `derive_validity` and `extract_validation_checks`.
///
/// `use_full_validation = true` selects active-manifest validation from
/// `full_json`.  When `false`, `ingredient_delta` is consulted instead: if
/// it is `Some(delta)` the validity and checks are derived from the
/// per-ingredient `validationDeltas` object; if it is `None` the ingredient
/// manifest is conservatively marked valid with no checks (the fallback used
/// when c2pa-rs does not include `ingredientDeltas` for an ingredient).
fn extract_manifest_info(
    manifest: &serde_json::Value,
    full_json: &serde_json::Value,
    use_full_validation: bool,
    ingredient_delta: Option<&serde_json::Value>,
    verification_mode: Option<&str>,
) -> ManifestInfo {
    let title = manifest
        .get("title")
        .and_then(|v| v.as_str())
        .map(String::from);
    let format = manifest
        .get("format")
        .and_then(|v| v.as_str())
        .map(String::from);
    let claim_generator = manifest
        .get("claim_generator")
        .and_then(|v| v.as_str())
        .map(String::from);
    // Fallback: claim_generator_info[0].name (c2pa-rs v2 format)
    let claim_generator = claim_generator.or_else(|| {
        manifest
            .get("claim_generator_info")
            .and_then(|v| v.as_array())
            .and_then(|arr| arr.first())
            .and_then(|entry| entry.get("name"))
            .and_then(|v| v.as_str())
            .map(String::from)
    });

    let mut assertions = Vec::new();
    if let Some(arr) = manifest.get("assertions").and_then(|v| v.as_array()) {
        for a in arr {
            let label = a
                .get("label")
                .and_then(|v| v.as_str())
                .unwrap_or("unknown")
                .to_string();
            let data = a
                .get("data")
                .map(|d| serde_json::to_string_pretty(d).unwrap_or_default())
                .unwrap_or_default();
            assertions.push(AssertionInfo { label, value: data });
        }
    }

    let (is_valid, valid_at_signing, validation_checks) = if use_full_validation {
        let (v, vas) = derive_validity(full_json);
        let checks = extract_validation_checks(full_json);
        (v, vas, checks)
    } else if let Some(delta) = ingredient_delta {
        // Per-ingredient validation data provided by the caller from the
        // `ingredientDeltas` array in the c2pa-rs reader JSON.
        let (v, vas) = derive_validity_from_delta(delta);
        let checks = extract_validation_checks_from_delta(delta);
        (v, vas, checks)
    } else {
        // Conservative default: no per-ingredient delta was available.
        // Mark as valid with no checks rather than falsely flagging as invalid.
        (true, false, vec![])
    };

    let sig_info = manifest.get("signature_info");
    let signed_at = sig_info
        .and_then(|si| si.get("time"))
        .and_then(|v| v.as_str())
        .map(String::from);
    let signed_by = sig_info
        .and_then(|si| si.get("common_name"))
        .and_then(|v| v.as_str())
        .map(String::from);
    let signed_by_issuer = sig_info
        .and_then(|si| si.get("issuer"))
        .and_then(|v| v.as_str())
        .map(String::from);

    // Extract thumbnail from assertions (c2pa.thumbnail.* labels).
    let assertions_json = manifest
        .get("assertions")
        .cloned()
        .unwrap_or(serde_json::Value::Null);
    let (thumbnail_base64, thumbnail_mime) = extract_thumbnail_from_assertions(&assertions_json);

    // Derive app_or_device from claim_generator_info > signature_info.common_name > claim_generator.
    let app_or_device = derive_app_or_device(manifest);

    // Build a plain-language content summary from actions and digitalSourceType.
    let content_summary = build_content_summary(manifest);

    // Detect update manifest + redactions.
    let is_update_manifest = detect_update_manifest(manifest);
    let redactions = extract_redactions(manifest);
    let cawg_identity = cawg_identity_status(&assertions, &validation_checks);

    ManifestInfo {
        title,
        format,
        claim_generator,
        assertions,
        is_valid,
        valid_at_signing,
        unsigned_bytes: None,
        trust_source: None,
        signer_chain_pem: None,
        signed_by_this_install: false,
        signed_after_interim_freeze: false,
        // Populated in `read_manifest` / `read_manifest_chain` from the
        // typed Reader API — the reader JSON omits `cert_chain`, so the
        // info constructed here leaves this as `None` and the caller
        // overrides it once the cert chain has been parsed.
        certificate_expired: None,
        cert_not_before: None,
        cert_not_after: None,
        signed_at,
        signed_by,
        signed_by_issuer,
        validation_checks,
        verification_mode: verification_mode.map(String::from),
        thumbnail_base64,
        thumbnail_mime,
        app_or_device,
        content_summary,
        is_update_manifest,
        redactions,
        cawg_identity,
    }
}

/// Detect whether a manifest is a C2PA **update manifest** from its reader JSON.
///
/// c2pa-rs 0.79 exposes the internal `update_manifest` bool on the `Claim`
/// struct but does not surface it on the public `Manifest` type or in the
/// reader JSON.  We fall back to the spec-level heuristic: an update manifest
/// has **no** data-binding hash assertion (any of `c2pa.hash.data`,
/// `c2pa.hash.bmff`, `c2pa.hash.bmff.v2`, `c2pa.hash.boxes`) **and** has at
/// least one ingredient (the parent whose metadata is being updated).
///
/// This mirrors the invariant enforced inside c2pa-rs itself — see
/// `store.rs` guards such as `hash_assertions.is_empty() && claim.update_manifest()`.
fn detect_update_manifest(manifest: &serde_json::Value) -> bool {
    let Some(assertions) = manifest.get("assertions").and_then(|v| v.as_array()) else {
        return false;
    };

    let has_hash_assertion = assertions.iter().any(|a| {
        a.get("label")
            .and_then(|v| v.as_str())
            .map(|label| {
                label == "c2pa.hash.data"
                    || label == "c2pa.hash.bmff"
                    || label == "c2pa.hash.bmff.v2"
                    || label == "c2pa.hash.boxes"
            })
            .unwrap_or(false)
    });

    if has_hash_assertion {
        return false;
    }

    // No data hash — also require at least one ingredient so we do not
    // mis-classify a bare/malformed manifest as an update manifest.
    manifest
        .get("ingredients")
        .and_then(|v| v.as_array())
        .map(|arr| !arr.is_empty())
        .unwrap_or(false)
}

/// Collect redaction records for a manifest from both the top-level
/// `redactions` array (JUMBF URIs) and any `c2pa.redacted` action entries
/// (which may carry a `reason` string).  Each target URI yields a single
/// `RedactionRecord`; if an action with a matching `parameters.redacted`
/// URI supplies a `reason`, it is merged onto that record.
fn extract_redactions(manifest: &serde_json::Value) -> Vec<RedactionRecord> {
    use std::collections::HashMap;

    // Step 1 — seed records from the manifest's `redactions` array.
    let mut by_target: HashMap<String, Option<String>> = HashMap::new();
    let mut order: Vec<String> = Vec::new();

    if let Some(arr) = manifest.get("redactions").and_then(|v| v.as_array()) {
        for entry in arr {
            if let Some(uri) = entry.as_str() {
                if !by_target.contains_key(uri) {
                    by_target.insert(uri.to_string(), None);
                    order.push(uri.to_string());
                }
            }
        }
    }

    // Step 2 — scan actions assertions for `c2pa.redacted` action entries.
    // The action's `parameters.redacted` field is the URI of the redacted
    // assertion; `reason` (at the top level of the action) is the rationale.
    if let Some(assertions) = manifest.get("assertions").and_then(|v| v.as_array()) {
        for assertion in assertions {
            let label = assertion
                .get("label")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            if label != "c2pa.actions" && label != "c2pa.actions.v2" {
                continue;
            }
            let Some(data) = assertion.get("data") else {
                continue;
            };
            let Some(actions) = data.get("actions").and_then(|v| v.as_array()) else {
                continue;
            };
            for action in actions {
                let action_label = action.get("action").and_then(|v| v.as_str()).unwrap_or("");
                if action_label != "c2pa.redacted" {
                    continue;
                }
                let uri = action
                    .get("parameters")
                    .and_then(|p| p.get("redacted"))
                    .and_then(|v| v.as_str())
                    .map(String::from);
                let reason = action
                    .get("reason")
                    .and_then(|v| v.as_str())
                    .map(String::from);
                if let Some(target) = uri {
                    let entry = by_target.entry(target.clone()).or_insert_with(|| {
                        order.push(target.clone());
                        None
                    });
                    if entry.is_none() {
                        *entry = reason;
                    }
                }
            }
        }
    }

    order
        .into_iter()
        .map(|target| {
            let reason = by_target.remove(&target).flatten();
            RedactionRecord { target, reason }
        })
        .collect()
}

// ===== Trust list initialisation =====
//
// Vendored PEM bundles — see `src-tauri/trust-list/README.md` for provenance
// and refresh policy.  Concatenated into a single PEM blob and carried on a
// `c2pa::Context`, which every `Reader` and `Builder` is constructed from, so
// chains to the official C2PA-recognised CAs and TSAs validate correctly
// (Google Pixel, Adobe, Truepic, etc.) instead of surfacing as
// `signingCredential.untrusted`.

const C2PA_TRUST_LIST_PEM: &str = include_str!("../trust-list/C2PA-TRUST-LIST.pem");
const C2PA_TSA_TRUST_LIST_PEM: &str = include_str!("../trust-list/C2PA-TSA-TRUST-LIST.pem");
const ITL_ANCHORS_PEM: &str = include_str!("../trust-list/ITL-anchors.pem");
const ITL_ALLOWED_PEM: &str = include_str!("../trust-list/ITL-allowed.pem");
/// The signing-certificate EKUs c2pa-rs accepts by default, vendored from its
/// own `valid_eku_oids.cfg`. See [`trust_settings`] for why we pass it.
const VALID_EKU_OIDS: &str = include_str!("../trust-list/valid_eku_oids.cfg");

/// The date the two live trust lists were last fetched from upstream,
/// written by `scripts/refresh-trust-lists.sh` (v1.3.0 A2). Reported as
/// `provenance.trustListFetched` so a reader knows how current "untrusted"
/// is.
const TRUST_LIST_FETCHED_FILE: &str = include_str!("../trust-list/FETCHED");

pub fn trust_list_fetched() -> &'static str {
    TRUST_LIST_FETCHED_FILE.trim()
}

/// Which trust list vouches for a signer (v1.3.0 A3, BL-C2PA-002).
///
/// The CAI's conformance guidance asks validators to tell signers on the
/// official C2PA trust list apart from those on the Interim Trust List,
/// which closed in January 2026. Both are trusted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TrustSource {
    /// Chains to the official C2PA trust list (signing or TSA list).
    C2paTrustList,
    /// Chains to the Interim Trust List only.
    InterimTrustList,
    /// Trusted, but by an anchor on neither list.
    Other,
    /// Not trusted (`signingCredential.untrusted`).
    None,
}

/// When the CAI froze the Interim Trust List: "As of January 1, 2026, the
/// ITL has been frozen" (opensource.contentauthenticity.org, conformance,
/// trust lists). Interim certificates stay valid for content signed before.
pub const INTERIM_TRUST_LIST_FROZEN: &str = "2026-01-01T00:00:00Z";

/// The sentence shown with a credential [`signed_after_interim_freeze`]
/// marks. Neutral: the signer is still trusted.
pub const INTERIM_FREEZE_LINE: &str = "Signed after the Interim Trust List was frozen \
(1 January 2026); the CAI keeps interim certificates valid for older content and asks readers \
to show them apart.";

/// True when `m` chains to the Interim Trust List only, carries a trusted
/// time-stamp (`timeStamp.trusted` or `timeStamp.validated` passed), and
/// that time-stamp's time, `signed_at`, is on or after
/// [`INTERIM_TRUST_LIST_FROZEN`]. Reporting only (B7, option 1).
pub fn signed_after_interim_freeze(m: &ManifestInfo) -> bool {
    if m.trust_source != Some(TrustSource::InterimTrustList) {
        return false;
    }
    let trusted_time_stamp = m.validation_checks.iter().any(|c| {
        c.outcome == "pass" && (c.code == "timeStamp.trusted" || c.code == "timeStamp.validated")
    });
    if !trusted_time_stamp {
        return false;
    }
    let frozen = chrono::DateTime::parse_from_rfc3339(INTERIM_TRUST_LIST_FROZEN)
        .expect("constant is RFC 3339");
    m.signed_at
        .as_deref()
        .and_then(|t| chrono::DateTime::parse_from_rfc3339(t).ok())
        .is_some_and(|t| t >= frozen)
}

/// DER bytes of every certificate in a PEM bundle.
fn pem_ders(pem: &str) -> Vec<Vec<u8>> {
    x509_parser::pem::Pem::iter_from_buffer(pem.as_bytes())
        .filter_map(Result::ok)
        .map(|p| p.contents)
        .collect()
}

fn c2pa_list_ders() -> &'static [Vec<u8>] {
    static D: std::sync::OnceLock<Vec<Vec<u8>>> = std::sync::OnceLock::new();
    D.get_or_init(|| pem_ders(&[C2PA_TRUST_LIST_PEM, C2PA_TSA_TRUST_LIST_PEM].join("\n")))
}

fn interim_list_ders() -> &'static [Vec<u8>] {
    static D: std::sync::OnceLock<Vec<Vec<u8>>> = std::sync::OnceLock::new();
    D.get_or_init(|| pem_ders(&[ITL_ANCHORS_PEM, ITL_ALLOWED_PEM].join("\n")))
}

fn key_ids(
    cert: &x509_parser::certificate::X509Certificate<'_>,
) -> (Option<Vec<u8>>, Option<Vec<u8>>) {
    use x509_parser::extensions::ParsedExtension;
    let mut ski = None;
    let mut aki = None;
    for ext in cert.extensions() {
        match ext.parsed_extension() {
            ParsedExtension::SubjectKeyIdentifier(k) => ski = Some(k.0.to_vec()),
            ParsedExtension::AuthorityKeyIdentifier(a) => {
                aki = a.key_identifier.as_ref().map(|k| k.0.to_vec())
            }
            _ => {}
        }
    }
    (ski, aki)
}

/// True when a certificate in `chain` is on `list`, or was issued by a
/// certificate on it (same issuer name, and matching key identifiers when
/// both carry them).
fn chain_on_list(chain: &[Vec<u8>], list: &[Vec<u8>]) -> bool {
    use x509_parser::certificate::X509Certificate;
    use x509_parser::prelude::FromDer;
    let anchors: Vec<X509Certificate<'_>> = list
        .iter()
        .filter_map(|d| X509Certificate::from_der(d).ok().map(|(_, c)| c))
        .collect();
    chain.iter().any(|der| {
        if list.iter().any(|a| a == der) {
            return true;
        }
        let Ok((_, cert)) = X509Certificate::from_der(der) else {
            return false;
        };
        let (_, aki) = key_ids(&cert);
        anchors.iter().any(|a| {
            if a.subject().as_raw() != cert.issuer().as_raw() {
                return false;
            }
            match (&aki, key_ids(a).0) {
                (Some(aki), Some(ski)) => *aki == ski,
                _ => true,
            }
        })
    })
}

/// Which list vouches for this signer, from its PEM chain and the
/// validation codes c2pa-rs gave the manifest.
fn trust_source(chain_pem: &str, checks: &[ValidationCheck]) -> Option<TrustSource> {
    let has = |code: &str| checks.iter().any(|c| c.code == code);
    if !has("signingCredential.trusted") {
        return has("signingCredential.untrusted").then_some(TrustSource::None);
    }
    let chain = pem_ders(chain_pem);
    Some(if chain_on_list(&chain, c2pa_list_ders()) {
        TrustSource::C2paTrustList
    } else if chain_on_list(&chain, interim_list_ders()) {
        TrustSource::InterimTrustList
    } else {
        TrustSource::Other
    })
}

/// The local (Sovereign) CA certificates this install has signed under, as
/// DER: the CA in `<data_dir>/certs/jura_cert.pem` and the CAs of chains
/// retired by an organisation change (`certs/retired/*/jura_cert.pem`), so
/// files this install signed before the change still count as its own.
fn own_ca_ders(data_dir: &Path) -> Vec<Vec<u8>> {
    use x509_parser::certificate::X509Certificate;
    use x509_parser::prelude::FromDer;
    let certs = data_dir.join("certs");
    let mut files = vec![certs.join("jura_cert.pem")];
    if let Ok(retired) = std::fs::read_dir(certs.join("retired")) {
        files.extend(retired.flatten().map(|e| e.path().join("jura_cert.pem")));
    }
    files
        .iter()
        .filter_map(|f| std::fs::read_to_string(f).ok())
        .flat_map(|pem| pem_ders(&pem))
        .filter(|der| X509Certificate::from_der(der).is_ok_and(|(_, c)| c.is_ca()))
        .collect()
}

/// True when the leaf of `chain_pem` (the certificate c2pa-rs checked the
/// claim signature with) was issued by this install's own local CA (B1,
/// Paul's decision F1, 5 December 2026).
///
/// The test is cryptographic: the CA's public key must verify the leaf's
/// own signature. Every install's CA has the same name, and this install's
/// CA certificate is public (it is in every file it signs), so a matching
/// issuer name, key identifier, or a copy of the CA certificate appended
/// to another chain proves nothing. The CA's private key is never stored
/// after the leaf is issued, so only this install's leaf passes.
pub fn signed_by_own_ca(chain_pem: &str, data_dir: &Path) -> bool {
    use x509_parser::certificate::X509Certificate;
    use x509_parser::prelude::FromDer;
    let Some(leaf_der) = pem_ders(chain_pem).into_iter().next() else {
        return false;
    };
    let Ok((_, leaf)) = X509Certificate::from_der(&leaf_der) else {
        return false;
    };
    own_ca_ders(data_dir).iter().any(|ca_der| {
        let Ok((_, ca)) = X509Certificate::from_der(ca_der) else {
            return false;
        };
        if ca.subject().as_raw() != leaf.issuer().as_raw() {
            return false;
        }
        // Local CAs are ECDSA P-256 with SHA-256 (`ensure_certificate`).
        ring::signature::UnparsedPublicKey::new(
            &ring::signature::ECDSA_P256_SHA256_ASN1,
            ca.public_key().subject_public_key.data.as_ref(),
        )
        .verify(
            leaf.tbs_certificate.as_ref(),
            leaf.signature_value.data.as_ref(),
        )
        .is_ok()
    })
}

/// Concatenate all four trust list PEM bundles into one blob for the single
/// trust anchor that [`trust_settings`] registers.  Newline-separated so
/// individual certificates retain their `-----BEGIN/-----END` framing.
fn concatenated_trust_bundle() -> String {
    [
        C2PA_TRUST_LIST_PEM,
        C2PA_TSA_TRUST_LIST_PEM,
        ITL_ANCHORS_PEM,
        ITL_ALLOWED_PEM,
    ]
    .join("\n")
}

/// The anchors a time-stamp may chain to: the C2PA TSA trust list, plus the
/// legacy interim trust list, whose anchors include the DigiCert, GlobalSign,
/// SSL.com and Microsoft time-stamping roots.  Jura Trace's own signatures are
/// time-stamped by `timestamp.digicert.com`, which chains to the interim
/// list, not to the C2PA TSA list.  The claim-signing list and the
/// end-entity `ITL-allowed` certificates are deliberately left out: they
/// name signers, not time-stamping authorities.
fn tsa_trust_bundle() -> String {
    [C2PA_TSA_TRUST_LIST_PEM, ITL_ANCHORS_PEM].join("\n")
}

/// The parsed trust settings, built once for the whole process.
///
/// Until c2pa-rs 0.90 these settings lived in *thread-local* storage, so every
/// thread that built a `Reader` had to initialise them first and a thread that
/// forgot would silently return `signingCredential.untrusted` for every
/// well-known signer.  That failure mode was invisible: nothing errored, the
/// verdict was simply wrong.  0.90 deprecates the thread-local API in favour of
/// an explicit `Context`, so the settings are now parsed once here and every
/// entry point below constructs its `Context` from them.  There is no longer a
/// per-thread precondition to forget.
///
/// The whole bundle is registered as one `manifest` anchor under the URI
/// `system_anchors`.  That is what c2pa-rs 0.91 made of the legacy
/// `trust.trust_anchors` string this code used to set, so claim signers are
/// checked against exactly the set they were checked against before.
///
/// The time-stamping anchors ([`tsa_trust_bundle`]) are registered a second
/// time, as a `tsa` anchor under `system_tsa_anchors`.  From c2pa-rs 0.92
/// (and 0.91.9 on the stable line) a time-stamp is checked against `tsa`
/// anchors only, even when none are configured, and a `manifest` anchor can
/// no longer vouch for one.  Without this entry every time-stamp reads
/// `timeStamp.untrusted`, and a signer whose certificate has since expired
/// (Google Pixel's short-lived certificates) drops from valid to invalid.
/// Found by the SR-34 re-check on the move to 0.92.3;
/// `google_pixel_asset_chains_to_trusted_ca` pins it.
///
/// `trust.trust_config` is set to c2pa-rs's own default EKU list.  0.90
/// applied that list by default.  0.91 builds the store's trust policy with
/// `clear()`, which drops it, and only adds EKUs back from `trust_config`.
/// Without this, every signer whose certificate relies on one of those EKUs
/// fails with `signingCredential.invalid` ("certificate missing required
/// EKU"), which is what happened to OpenAI's Content Credentials.  0.92 keeps
/// the built-in list by default and treats `trust_config` as additive, so
/// the setting is now redundant there; it is kept so the result does not
/// depend on that default.
///
/// Do not remove the TSA list from the `manifest` bundle, or change which
/// certificates are in the `tsa` entry, without re-running the C2PA test
/// vectors in `docs/c2pa-conformance/test-vectors`.  Either changes which
/// signers and time-stamps chain to a trusted root.
///
/// TOML multi-line *literal* strings (triple single quotes) are used so no
/// escape processing is applied to the PEM content.
fn trust_settings() -> Result<&'static c2pa::Settings, String> {
    static SETTINGS: std::sync::OnceLock<Result<c2pa::Settings, String>> =
        std::sync::OnceLock::new();
    SETTINGS
        .get_or_init(|| {
            let bundle = concatenated_trust_bundle();
            let tsa_bundle = tsa_trust_bundle();
            let toml = format!(
                "[trust]\n\
                 trust_config = '''\n{VALID_EKU_OIDS}\n'''\n\
                 \n\
                 [[trust.anchors]]\n\
                 trust_kind = \"manifest\"\n\
                 trust_uri = \"system_anchors\"\n\
                 trust_anchors = '''\n{bundle}\n'''\n\
                 \n\
                 [[trust.anchors]]\n\
                 trust_kind = \"tsa\"\n\
                 trust_uri = \"system_tsa_anchors\"\n\
                 trust_anchors = '''\n{tsa_bundle}\n'''\n"
            );
            c2pa::Settings::new()
                .with_toml(&toml)
                .map_err(|e| format!("Failed to initialise C2PA trust settings: {e}"))
        })
        .as_ref()
        .map_err(|e| e.clone())
}

/// A fresh `c2pa::Context` carrying the trust lists.
///
/// `Context` is not `Clone` (it holds a cancellation flag and lazily
/// initialised resolver state), so one is built per operation.  That is cheap:
/// the expensive part, parsing the concatenated PEM bundle, happened once in
/// [`trust_settings`], and this only clones the parsed result.
fn trust_context() -> Result<c2pa::Context, String> {
    c2pa::Context::new()
        .with_settings(trust_settings()?.clone())
        .map_err(|e| format!("Failed to build C2PA context: {e}"))
}

/// Parsed validity window of the leaf signing certificate.
///
/// Populated from the PEM chain exposed by `SignatureInfo::cert_chain()`.
/// Both dates are RFC 3339 / ISO 8601 strings so the frontend can render
/// them directly via `Intl.DateTimeFormat` without Rust-side locale work.
pub(crate) struct LeafCertValidity {
    pub not_before_rfc3339: String,
    pub not_after_rfc3339: String,
    pub expired: bool,
}

/// Parse the leaf (first) certificate of a PEM chain and return its
/// `notBefore` / `notAfter` plus an `expired` flag.
///
/// c2pa-rs exposes the full signing chain as a concatenated PEM string via
/// `SignatureInfo::cert_chain()`; the leaf is always the first cert.  We
/// parse only the leaf because that's the signer itself — any CA expiry
/// is separately enforced by the trust-list validation pass.
///
/// Returns `None` if the chain is empty or the leaf can't be parsed (e.g.
/// Sovereign-mode self-signed manifests that embed a non-standard chain).
fn leaf_cert_validity(cert_chain_pem: &str) -> Option<LeafCertValidity> {
    use x509_parser::pem::parse_x509_pem;
    let (_, pem) = parse_x509_pem(cert_chain_pem.as_bytes()).ok()?;
    let cert = pem.parse_x509().ok()?;
    let not_before_ts = cert.validity().not_before.timestamp();
    let not_after_ts = cert.validity().not_after.timestamp();
    let now_ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_secs() as i64;
    let to_rfc3339 = |ts: i64| -> Option<String> {
        chrono::DateTime::<chrono::Utc>::from_timestamp(ts, 0).map(|dt| dt.to_rfc3339())
    };
    Some(LeafCertValidity {
        not_before_rfc3339: to_rfc3339(not_before_ts)?,
        not_after_rfc3339: to_rfc3339(not_after_ts)?,
        expired: not_after_ts < now_ts,
    })
}

/// Legacy shim retained because the leaf-cert-expiry tests assert on a
/// `Option<bool>` return.  New code should call `leaf_cert_validity` to
/// pick up `notBefore` / `notAfter` alongside the expired flag.
#[cfg(test)]
fn leaf_cert_expired(cert_chain_pem: &str) -> Option<bool> {
    leaf_cert_validity(cert_chain_pem).map(|v| v.expired)
}

/// Open a c2pa-rs `Reader` for `path`, returning `Ok(None)` when no C2PA data is present.
///
/// The `Reader` is built from a `Context` carrying the trust lists, so its
/// validation walks the official C2PA trust lists rather than returning
/// `signingCredential.untrusted` for every well-known signer.
fn open_reader(path: &Path) -> Result<Option<c2pa::Reader>, String> {
    open_reader_checked(path).map_err(|e| format!("Failed to read C2PA manifest: {}", e.detail()))
}

/// [`open_reader`], keeping why Content Credentials could not be read
/// (v1.3.0 A2). Only the typed "no manifest" errors mean the file has none:
/// no message text is matched, so a damaged manifest store is never
/// reported as an unsigned file.
fn open_reader_checked(path: &Path) -> Result<Option<c2pa::Reader>, CredentialReadError> {
    let context = trust_context().map_err(CredentialReadError::Failed)?;
    match c2pa::Reader::from_context(context).with_file(path) {
        Ok(r) => Ok(Some(r)),
        Err(e) => match classify_read_error(e) {
            None => Ok(None),
            Some(err) => Err(err),
        },
    }
}

/// Why the Content Credentials of a file other than a PDF could not be read
/// (v1.3.0 A2). Distinct from "no Content Credentials".
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CredentialReadError {
    /// The file points to a manifest stored online (an XMP
    /// `dcterms:provenance` URL) and carries none itself. Holds the URL.
    /// The verify pipeline fetches it in Enhanced mode only (v1.3.0 C3);
    /// see [`read_remote_manifest_chain`].
    Remote(String),
    /// The file carries a manifest store that could not be read: damaged,
    /// cut short or not well formed. Counts as credentials that are not
    /// valid. The detail is for the log.
    Damaged(String),
    /// Jura Trace itself could not run the check (its trust lists did not
    /// load, or the file could not be opened). Says nothing about the file.
    Failed(String),
}

impl CredentialReadError {
    /// What the result says, in plain English.
    pub fn user_message(&self) -> &'static str {
        match self {
            Self::Remote(_) => REMOTE_NOT_FETCHED,
            Self::Damaged(_) => {
                "This file carries Content Credentials that could not be read. They may have \
                 been damaged or altered, so they are treated as not valid."
            }
            Self::Failed(_) => {
                "Jura Trace could not check this file's Content Credentials, so this result \
                 cannot say whether it has any."
            }
        }
    }

    /// The address of the online manifest, for [`Self::Remote`].
    pub fn remote_manifest_url(&self) -> Option<&str> {
        match self {
            Self::Remote(url) => Some(url),
            _ => None,
        }
    }

    /// True when the file's own credentials are there but broken, which
    /// counts as credentials that are not valid.
    pub fn is_damaged(&self) -> bool {
        matches!(self, Self::Damaged(_))
    }

    fn detail(&self) -> &str {
        match self {
            Self::Remote(s) | Self::Damaged(s) | Self::Failed(s) => s,
        }
    }
}

/// A file points to Content Credentials stored online and Enhanced mode is
/// off, so they were not fetched (v1.3.0 C3, Paul's decision F3).
pub const REMOTE_NOT_FETCHED: &str = "This file points to Content Credentials stored online. \
Jura Trace fetches them only in Enhanced mode, which is off, so this result cannot say whether \
they are valid. To read them, turn on Enhanced mode in Settings and check the file again.";

/// The same, when this copy of Jura Trace runs with no settings folder (the
/// API or command line started with `--ephemeral`), so there is no Enhanced
/// mode to turn on here.
pub const REMOTE_NOT_FETCHED_NO_SETTINGS: &str = "This file points to Content Credentials stored \
online. Jura Trace fetches them only in Enhanced mode, and this copy runs without saved \
settings, so Enhanced mode is off and this result cannot say whether they are valid. To read \
them, check the file in a copy of Jura Trace that keeps its settings, with Enhanced mode on.";

/// Enhanced mode is on and the online Content Credentials could not be
/// fetched: the address did not answer, refused, was private or local, or
/// sent something too large.
pub const REMOTE_UNAVAILABLE: &str = "This file points to Content Credentials stored online, \
and Jura Trace could not fetch them, so this result cannot say whether they are valid. The \
address may be down or may have refused the request.";

/// The online Content Credentials were fetched and read. Until Paul
/// decides otherwise they are reported, not scored (v1.3.0 C3).
pub const REMOTE_READ: &str = "This file's Content Credentials are stored online. Jura Trace \
fetched them because Enhanced mode is on. In this version they are shown but do not count \
towards the score.";

/// The online Content Credentials were fetched and could not be read.
pub const REMOTE_DAMAGED: &str = "This file points to Content Credentials stored online. \
Jura Trace fetched them but could not read them. They may have been damaged or altered.";

/// Read Content Credentials fetched from the address a file points to
/// (v1.3.0 C3), validated against the file's own bytes and the same trust
/// lists as an embedded manifest. `format` is the file's MIME type.
///
/// `Ok(None)` when the fetched data holds no manifest for this file. A
/// manifest that does not parse, or does not belong to the file, comes
/// back as [`CredentialReadError::Damaged`] or as a manifest that is not
/// valid, as c2pa-rs reports it.
pub fn read_remote_manifest_chain(
    path: &Path,
    format: &str,
    manifest_bytes: &[u8],
) -> Result<Option<ManifestChain>, CredentialReadError> {
    let context = trust_context().map_err(CredentialReadError::Failed)?;
    let file = std::fs::File::open(path).map_err(|e| CredentialReadError::Failed(e.to_string()))?;
    let reader = match c2pa::Reader::from_context(context).with_manifest_data_and_stream(
        manifest_bytes,
        format,
        std::io::BufReader::new(file),
    ) {
        Ok(r) => r,
        Err(c2pa::Error::JumbfNotFound) => return Ok(None),
        Err(e) => return Err(CredentialReadError::Damaged(e.to_string())),
    };
    manifest_chain_from_reader(&reader, path, &path_ext(path), true)
        .map_err(CredentialReadError::Damaged)
}

/// Map a c2pa-rs error from reading a file other than a PDF, by error type.
/// `None` means the file has no Content Credentials: c2pa-rs found no
/// manifest store (`JumbfNotFound`), or it does not read this format at all
/// (`UnsupportedType`), which is no evidence either way.
fn classify_read_error(e: c2pa::Error) -> Option<CredentialReadError> {
    match e {
        c2pa::Error::JumbfNotFound | c2pa::Error::UnsupportedType => None,
        c2pa::Error::RemoteManifestUrl(url) => Some(CredentialReadError::Remote(url)),
        // The file could not be opened: nothing is known about it. Other
        // I/O errors (an unexpected end of data, for one) come from reading
        // a store that is cut short, and count as damage.
        c2pa::Error::IoError(e)
            if matches!(
                e.kind(),
                std::io::ErrorKind::NotFound | std::io::ErrorKind::PermissionDenied
            ) =>
        {
            Some(CredentialReadError::Failed(e.to_string()))
        }
        c2pa::Error::FileNotFound(f) => Some(CredentialReadError::Failed(f)),
        other => Some(CredentialReadError::Damaged(other.to_string())),
    }
}

/// Container overhead allowed on top of the raw manifest store when
/// comparing it with the manifest's exclusion range. A JPEG splits the store
/// across APP11 segments of at most 64 KiB, each with about 20 bytes of
/// header; PNG and WebP add one chunk header; TIFF's extra exclusions are
/// IFD pointers of a few bytes. Calibrated in
/// `trace_signed_files_have_no_unsigned_bytes`.
const EXCLUSION_OVERHEAD_FIXED: u64 = 64;
const EXCLUSION_OVERHEAD_PER_KIB: u64 = 1;

/// Measure how many bytes the active manifest's `c2pa.hash.data`
/// exclusions leave unhashed beyond the manifest store (BL-C2PA-004).
///
/// Returns `None` when there is no data hash assertion, or when the gap is
/// within container overhead. Fails closed: when exclusions are present but
/// the manifest store cannot be measured, every excluded byte counts.
fn measure_unsigned_bytes(reader: &c2pa::Reader, path: &Path) -> Option<u64> {
    measure_unsigned_bytes_as(reader, path, &path_ext(path))
}

/// [`measure_unsigned_bytes`] with the container format named by the
/// caller (`"pdf"` for a PDF, whatever its file name).
fn measure_unsigned_bytes_as(reader: &c2pa::Reader, path: &Path, ext: &str) -> Option<u64> {
    let (excluded, store_len) = data_hash_exclusion_sizes(reader, path, ext)?;
    unsigned_gap(excluded, store_len)
}

/// Bytes excluded beyond the manifest store, when that is more than
/// container overhead can explain.
fn unsigned_gap(excluded: u64, store_len: u64) -> Option<u64> {
    let allowance = EXCLUSION_OVERHEAD_FIXED + (store_len / 1024) * EXCLUSION_OVERHEAD_PER_KIB;
    let gap = excluded.saturating_sub(store_len);
    (gap > allowance).then_some(gap)
}

/// `(bytes excluded by c2pa.hash.data, bytes of the manifest store)` for the
/// active manifest, or `None` when it has no data hash or excludes nothing.
/// The store length is 0 when it cannot be read, so the caller fails closed.
fn data_hash_exclusion_sizes(reader: &c2pa::Reader, path: &Path, ext: &str) -> Option<(u64, u64)> {
    let detailed: serde_json::Value = serde_json::from_str(&reader.detailed_json()).ok()?;
    let label = reader.active_label()?;
    let store = detailed
        .get("manifests")?
        .get(label)?
        .get("assertion_store")?
        .as_object()?;

    let mut excluded: u64 = 0;
    let mut found = false;
    for (key, value) in store {
        if !key.starts_with("c2pa.hash.data") {
            continue;
        }
        found = true;
        if let Some(list) = value.get("exclusions").and_then(|v| v.as_array()) {
            for range in list {
                let length = range.get("length").and_then(|v| v.as_u64()).unwrap_or(0);
                excluded = excluded.saturating_add(length);
            }
        }
    }
    if !found || excluded == 0 {
        return None;
    }

    let store_len = std::fs::File::open(path)
        .ok()
        .and_then(|mut f| c2pa::jumbf_io::load_jumbf_from_stream(ext, &mut f).ok())
        .map(|b| b.len() as u64)
        .unwrap_or(0);
    Some((excluded, store_len))
}

/// Read a C2PA manifest from a file.
///
/// Returns `None` if the file contains no C2PA manifest (not an error).
///
/// `enhanced` controls which network mode label is recorded in the returned
/// `ManifestInfo.verification_mode` field.  When `true` the field is set to
/// `"enhanced"`; when `false` it is `"standard"`. It is a label only.
///
/// Trust-list loading is unconditional — both modes chain against the
/// official C2PA CA and TSA trust lists via the `c2pa::Context` built by
/// [`trust_context`].  No OCSP/CRL fetch runs in either mode (c2pa-rs
/// `ocsp_fetch` is off); a stapled OCSP response is checked offline.
pub fn read_manifest(path: &Path, enhanced: bool) -> Result<Option<ManifestInfo>, String> {
    let reader = match open_reader(path)? {
        Some(r) => r,
        None => return Ok(None),
    };

    let json_str = reader.json();
    let json: serde_json::Value = serde_json::from_str(&json_str)
        .map_err(|e| format!("Failed to parse manifest JSON: {e}"))?;

    let active_label = match json.get("active_manifest").and_then(|v| v.as_str()) {
        Some(l) => l.to_string(),
        None => return Ok(None),
    };

    let manifest = match json
        .get("manifests")
        .and_then(|v| v.as_object())
        .and_then(|m| m.get(&active_label))
    {
        Some(m) => m,
        None => return Ok(None),
    };

    let mode_str = if enhanced { "enhanced" } else { "standard" };
    let mut info = extract_manifest_info(manifest, &json, true, None, Some(mode_str));

    // Overlay the leaf-cert validity from the typed Reader API — the
    // reader JSON doesn't carry `cert_chain` (it's `#[serde(skip)]` in
    // c2pa-rs's `SignatureInfo`), so we have to reach into the typed
    // manifest to extract the PEM chain.  This lets L3 disclose
    // "signed with a certificate that has since expired" for short-lived
    // phone-camera credentials without contradicting the Valid seal, and
    // surface the notBefore/notAfter window as concrete evidence.
    if let Some(v) = reader
        .active_manifest()
        .and_then(|m| m.signature_info())
        .and_then(|si| leaf_cert_validity(si.cert_chain()))
    {
        info.certificate_expired = Some(v.expired);
        info.cert_not_before = Some(v.not_before_rfc3339);
        info.cert_not_after = Some(v.not_after_rfc3339);
    }
    info.unsigned_bytes = measure_unsigned_bytes(&reader, path);
    if let Some(si) = reader.active_manifest().and_then(|m| m.signature_info()) {
        info.trust_source = trust_source(si.cert_chain(), &info.validation_checks);
        info.signer_chain_pem = Some(si.cert_chain().to_string());
    }
    info.signed_after_interim_freeze = signed_after_interim_freeze(&info);

    Ok(Some(info))
}

// ===== Manifest chain =====

/// A complete C2PA provenance chain extracted from a file.
///
/// The chain captures all manifests in the store, not just the active (most
/// recent) one.  This allows the frontend to display the full history of
/// edits and re-signings that led to the current state of an asset.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManifestChain {
    /// The active (most recent) manifest.
    pub active: ManifestInfo,
    /// Ingredient manifests in chain order: the active manifest's direct
    /// parent first, then their parents, ending at the origin (oldest ancestor).
    ///
    /// Empty for single-manifest files (no provenance history recorded).
    pub ingredients: Vec<ManifestInfo>,
    /// Total number of manifest entries in the store (active + all ancestors).
    pub manifest_count: usize,
}

/// Read the full C2PA provenance chain from a file.
///
/// Returns `None` when the file contains no C2PA data.  Returns a
/// [`ManifestChain`] with an empty `ingredients` list for files that contain
/// only a single manifest (no ancestor chain recorded).
///
/// The chain is walked breadth-first: each manifest's `ingredients` array is
/// inspected for `active_manifest` references that point to other entries in
/// the manifest store. The resulting `ingredients` list is ordered from the
/// active manifest's direct parents to the oldest ancestor.
///
/// `enhanced` is the same mode flag as in [`read_manifest`] — recorded in
/// the active manifest's `verification_mode` field.  Ingredient manifests do
/// not carry a `verification_mode` (they inherit the mode from the active
/// manifest; the field is `None` for ingredients).
///
/// Trust-list loading is unconditional and shared with [`read_manifest`] via
/// [`trust_context`].  The `enhanced` flag is a label; no OCSP/CRL fetch
/// runs in either mode, and a stapled OCSP response is checked offline.
pub fn read_manifest_chain(path: &Path, enhanced: bool) -> Result<Option<ManifestChain>, String> {
    let reader = match open_reader(path)? {
        Some(r) => r,
        None => return Ok(None),
    };
    manifest_chain_from_reader(&reader, path, &path_ext(path), enhanced)
}

/// [`read_manifest_chain`] for the verify pipeline (v1.3.0 A2): a file whose
/// Content Credentials cannot be read says why, instead of reading as one
/// with none. As B5 does for PDFs with [`read_pdf_manifest_chain`].
pub fn read_manifest_chain_checked(
    path: &Path,
    enhanced: bool,
) -> Result<Option<ManifestChain>, CredentialReadError> {
    let reader = match open_reader_checked(path)? {
        Some(r) => r,
        None => return Ok(None),
    };
    // The reader opened but its report does not parse: the store is there
    // and broken.
    manifest_chain_from_reader(&reader, path, &path_ext(path), enhanced)
        .map_err(CredentialReadError::Damaged)
}

/// The lower-case extension of `path`, or `""`.
fn path_ext(path: &Path) -> String {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default()
}

/// Why Content Credentials could not be read from a PDF (B5). Distinct from
/// "no Content Credentials": a PDF in either state may still carry them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DocumentReadError {
    /// The PDF holds more than one manifest store, which c2pa-rs does not
    /// read yet.
    MultipleManifests,
    /// The PDF or its manifest store could not be read. The detail is for
    /// the log, not for the person reading the result.
    Unreadable(String),
}

impl DocumentReadError {
    /// What the result says, in plain English.
    pub fn user_message(&self) -> &'static str {
        match self {
            Self::MultipleManifests => {
                "This PDF holds more than one set of Content Credentials, which Jura Trace \
                 cannot read yet, so this result cannot say whether they are valid."
            }
            Self::Unreadable(_) => {
                "Content Credentials could not be read from this PDF, so this result \
                 cannot say whether it has any."
            }
        }
    }
}

/// Map a c2pa-rs error from reading a PDF. `None` means the PDF has no
/// Content Credentials. Only the typed "not found" error counts as that:
/// unlike [`open_reader`], no message text is matched for it, so a damaged
/// PDF is never reported as an unsigned one.
///
/// c2pa-rs 0.92 reports more than one manifest store in a PDF as
/// `NotImplemented("c2pa-rs only supports reading PDFs with one manifest")`
/// (`pdf_io.rs`). Other `NotImplemented` errors are read errors.
fn classify_document_read_error(e: c2pa::Error) -> Option<DocumentReadError> {
    match e {
        c2pa::Error::JumbfNotFound => None,
        c2pa::Error::NotImplemented(msg) if msg.contains("with one manifest") => {
            Some(DocumentReadError::MultipleManifests)
        }
        other => Some(DocumentReadError::Unreadable(other.to_string())),
    }
}

/// Read the Content Credentials of a PDF (B5). Read only: Jura Trace never
/// signs a PDF (see [`sign_file_how`]).
///
/// The format is given to c2pa-rs rather than taken from the file name, so
/// a PDF downloaded to a temp file with no extension reads the same way.
pub fn read_pdf_manifest_chain(path: &Path) -> Result<Option<ManifestChain>, DocumentReadError> {
    let context = trust_context().map_err(DocumentReadError::Unreadable)?;
    let file =
        std::fs::File::open(path).map_err(|e| DocumentReadError::Unreadable(e.to_string()))?;
    let reader = match c2pa::Reader::from_context(context).with_stream("application/pdf", file) {
        Ok(r) => r,
        Err(e) => {
            return match classify_document_read_error(e) {
                None => Ok(None),
                Some(err) => Err(err),
            }
        }
    };
    manifest_chain_from_reader(&reader, path, "pdf", false).map_err(DocumentReadError::Unreadable)
}

/// The body of [`read_manifest_chain`], for a reader already open. `ext`
/// names the container format, for measuring the manifest store.
fn manifest_chain_from_reader(
    reader: &c2pa::Reader,
    path: &Path,
    ext: &str,
    enhanced: bool,
) -> Result<Option<ManifestChain>, String> {
    let json_str = reader.json();
    let json: serde_json::Value = serde_json::from_str(&json_str)
        .map_err(|e| format!("Failed to parse manifest JSON: {e}"))?;

    let active_label = match json.get("active_manifest").and_then(|v| v.as_str()) {
        Some(l) => l.to_string(),
        None => return Ok(None),
    };

    let manifests = match json.get("manifests").and_then(|v| v.as_object()) {
        Some(m) => m,
        None => return Ok(None),
    };

    let active_manifest = match manifests.get(&active_label) {
        Some(m) => m,
        None => return Ok(None),
    };

    let manifest_count = manifests.len();
    let mode_str = if enhanced { "enhanced" } else { "standard" };
    let mut active = extract_manifest_info(active_manifest, &json, true, None, Some(mode_str));

    // Overlay the leaf-cert validity for the active manifest — same
    // reasoning as in `read_manifest`.  Ingredient manifests are left at
    // `None` because they represent historical steps whose cert lifecycle
    // is not actionable for current-state verification.
    if let Some(v) = reader
        .active_manifest()
        .and_then(|m| m.signature_info())
        .and_then(|si| leaf_cert_validity(si.cert_chain()))
    {
        active.certificate_expired = Some(v.expired);
        active.cert_not_before = Some(v.not_before_rfc3339);
        active.cert_not_after = Some(v.not_after_rfc3339);
    }
    active.unsigned_bytes = measure_unsigned_bytes_as(reader, path, ext);
    if let Some(si) = reader.active_manifest().and_then(|m| m.signature_info()) {
        active.trust_source = trust_source(si.cert_chain(), &active.validation_checks);
        active.signer_chain_pem = Some(si.cert_chain().to_string());
    }
    active.signed_after_interim_freeze = signed_after_interim_freeze(&active);

    // Build a lookup map from ingredient assertion URI → validationDeltas so
    // we can enrich ingredient manifests with their actual validation results.
    //
    // The c2pa-rs reader JSON may include:
    //   validation_results.ingredientDeltas[].ingredientAssertionURI  (string)
    //   validation_results.ingredientDeltas[].validationDeltas         (object)
    //
    // The URI typically ends with the manifest label, but the format is not
    // guaranteed to be stable.  We collect all deltas in order and also build
    // a secondary index keyed on any manifest label substring found in the URI
    // so that either strategy can match.
    let ingredient_deltas: Vec<&serde_json::Value> = json
        .get("validation_results")
        .and_then(|vr| vr.get("ingredientDeltas"))
        .and_then(|v| v.as_array())
        .map(|arr| arr.iter().collect())
        .unwrap_or_default();

    // Walk the ingredient chain breadth-first.
    // `queue` holds (manifest_json, label, insertion_index) tuples.
    let mut ingredients: Vec<ManifestInfo> = Vec::new();
    let mut queue: Vec<(&serde_json::Value, String, usize)> =
        vec![(active_manifest, active_label, 0)];
    let mut visited: std::collections::HashSet<String> = std::collections::HashSet::new();
    // Counter tracking order of ingredient discovery — used to correlate
    // with ingredient_deltas when URI matching is unavailable.
    let mut ingredient_order: usize = 0;

    while !queue.is_empty() {
        // Drain the current level before adding the next.
        let current_level = std::mem::take(&mut queue);
        for (manifest_json, label, _depth) in &current_level {
            visited.insert(label.clone());
            // Look for ingredient entries that reference a child manifest label.
            if let Some(ing_arr) = manifest_json.get("ingredients").and_then(|v| v.as_array()) {
                for ing in ing_arr {
                    // c2pa-rs exposes ingredient manifest references as
                    // `active_manifest` within each ingredient object.
                    if let Some(child_label) = ing.get("active_manifest").and_then(|v| v.as_str()) {
                        if visited.contains(child_label) {
                            continue; // guard against cycles
                        }
                        if let Some(child_manifest) = manifests.get(child_label) {
                            let matched_delta = resolve_ingredient_validation_source(
                                ing,
                                label.as_str(),
                                &ingredient_deltas,
                                ingredient_order,
                            );

                            let info = extract_manifest_info(
                                child_manifest,
                                &json,
                                false,
                                matched_delta,
                                None, // ingredients inherit mode from active manifest
                            );
                            ingredients.push(info);
                            queue.push((child_manifest, child_label.to_string(), _depth + 1));
                            ingredient_order += 1;
                        }
                    }
                }
            }
        }
    }

    Ok(Some(ManifestChain {
        active,
        ingredients,
        manifest_count,
    }))
}

// ===== Utilities =====

/// Determine the output path for a signed file.
///
/// Adds `_c2pa` before the file extension: `photo.jpg` -> `photo_c2pa.jpg`
pub fn signed_output_path(source: &Path) -> PathBuf {
    let stem = source.file_stem().unwrap_or_default().to_string_lossy();
    let ext = source.extension().map(|e| e.to_string_lossy().to_string());

    let new_name = match ext {
        Some(e) => format!("{stem}_c2pa.{e}"),
        None => format!("{stem}_c2pa"),
    };
    source.with_file_name(new_name)
}

/// The refusal for a PDF from the engine, the REST API and the CLI (B5).
/// The Protect page refuses a PDF at the drop with its own sentence, which
/// points to the Check page.
pub const PDF_SIGNING_REFUSAL: &str = "Jura Trace does not sign or watermark PDF files.";

/// The refusal for any other format Jura Trace does not sign (v1.3.0).
pub const FORMAT_SIGNING_REFUSAL: &str = "Jura Trace signs JPEG, PNG, TIFF and WebP images only.";

/// Why the file at `source` cannot be signed, or `None` when it can. The
/// format is read from the file's bytes, not its name.
pub fn signing_refusal(source: &Path) -> Option<String> {
    let info = crate::format_router::detect(source);
    if info.mime_type == "application/pdf" {
        return Some(PDF_SIGNING_REFUSAL.to_string());
    }
    if supports_signing(info.content_type.as_str(), &info.mime_type) {
        None
    } else {
        Some(FORMAT_SIGNING_REFUSAL.to_string())
    }
}

/// Whether Jura Trace signs this content type and MIME type.
///
/// v1.3.0: the four formats in Jura Trace's C2PA conformance listing, for
/// every route (Protect, `POST /api/v1/protect/sign` and `jura sign`).
/// Reading Content Credentials is not limited by this list.
///
/// c2pa-rs can also write AVIF, HEIC and HEIF, MP4 and QuickTime, and WAV
/// and MPEG audio. Those were allowed here before v1.3.0 and can return
/// once signing them has been checked for conformance.
pub fn supports_signing(content_type: &str, mime_type: &str) -> bool {
    content_type == "image"
        && matches!(
            mime_type,
            "image/jpeg" | "image/png" | "image/tiff" | "image/webp"
        )
}

/// Known AI image generator patterns in C2PA claim_generator strings.
const C2PA_AI_GENERATORS: &[(&str, &str)] = &[
    ("dall-e", "DALL-E (OpenAI)"),
    ("dall·e", "DALL-E (OpenAI)"),
    ("openai", "OpenAI"),
    ("chatgpt", "ChatGPT (OpenAI)"),
    ("adobe firefly", "Adobe Firefly"),
    ("firefly", "Adobe Firefly"),
    ("midjourney", "Midjourney"),
    ("stable diffusion", "Stable Diffusion"),
    ("stability.ai", "Stability AI"),
    ("comfyui", "ComfyUI (Stable Diffusion)"),
    ("automatic1111", "AUTOMATIC1111 (Stable Diffusion)"),
    ("invokeai", "InvokeAI"),
    ("leonardo", "Leonardo.ai"),
    ("ideogram", "Ideogram"),
    ("flux", "Flux (Black Forest Labs)"),
    ("black forest", "Black Forest Labs"),
    ("bing image creator", "Bing Image Creator (Microsoft)"),
    ("copilot", "Microsoft Copilot"),
    ("canva", "Canva AI"),
    ("gemini", "Google Gemini"),
    ("imagen", "Google Imagen"),
];

/// Check if a C2PA claim_generator string indicates an AI image generator.
///
/// Returns the human-readable name of the AI generator if detected, or `None`.
pub fn detect_ai_generator(claim_generator: &str) -> Option<String> {
    let lower = claim_generator.to_lowercase();
    for (pattern, name) in C2PA_AI_GENERATORS {
        if contains_word(&lower, pattern) {
            return Some(name.to_string());
        }
    }
    None
}

/// True when `pattern` occurs in `haystack` with no letter or digit
/// directly before or after it. "flux" matches "Flux.1" but not "Influx
/// Press"; "canva" matches "Canva" but not "canvas". Both are lowercase.
fn contains_word(haystack: &str, pattern: &str) -> bool {
    let mut from = 0;
    while let Some(pos) = haystack[from..].find(pattern) {
        let start = from + pos;
        let end = start + pattern.len();
        let before_ok = haystack[..start]
            .chars()
            .next_back()
            .is_none_or(|c| !c.is_alphanumeric());
        let after_ok = haystack[end..]
            .chars()
            .next()
            .is_none_or(|c| !c.is_alphanumeric());
        if before_ok && after_ok {
            return true;
        }
        from = start + pattern.chars().next().map_or(1, char::len_utf8);
    }
    false
}

/// The text in a `c2pa.actions` assertion that describes software or what
/// was done: every `softwareAgent` (a string, or its `name` and `version`)
/// and every `description`. Names typed by the signer, such as
/// `parameters.name`, are left out: Jura Trace writes the creator's name
/// there, and "Influx Press" is not Flux. When the value is not JSON, the
/// whole value is used.
fn actions_descriptive_text(value: &str) -> String {
    fn walk(v: &serde_json::Value, out: &mut Vec<String>) {
        match v {
            serde_json::Value::Object(map) => {
                for (key, child) in map {
                    match (key.as_str(), child) {
                        ("softwareAgent", serde_json::Value::String(s))
                        | ("description", serde_json::Value::String(s)) => out.push(s.clone()),
                        ("softwareAgent", serde_json::Value::Object(agent)) => {
                            for field in ["name", "version"] {
                                if let Some(serde_json::Value::String(s)) = agent.get(field) {
                                    out.push(s.clone());
                                }
                            }
                        }
                        ("parameters", _) => {
                            // Only a description inside parameters, never names.
                            if let Some(serde_json::Value::String(s)) = child.get("description") {
                                out.push(s.clone());
                            }
                        }
                        _ => walk(child, out),
                    }
                }
            }
            serde_json::Value::Array(items) => items.iter().for_each(|i| walk(i, out)),
            _ => {}
        }
    }
    match serde_json::from_str::<serde_json::Value>(value) {
        Ok(json) => {
            let mut out = Vec::new();
            walk(&json, &mut out);
            out.join(" \n ")
        }
        Err(_) => value.to_string(),
    }
}

/// Check if a C2PA manifest declares AI-generated content via assertions.
///
/// Scans for:
/// - `digitalSourceType` containing `"trainedAlgorithmicMedia"` (IPTC vocabulary)
/// - Action descriptions containing AI generation keywords
/// - Known AI generator names mentioned in action descriptions
///
/// The IPTC Digital Source Type vocabulary is the canonical C2PA mechanism for
/// declaring AI-generated media:
/// `http://cv.iptc.org/newscodes/digitalsourcetype/trainedAlgorithmicMedia`
///
/// This is separate from `detect_ai_generator` (which checks `claim_generator`)
/// because generators such as Google Gemini embed their declaration in the
/// `c2pa.actions` assertion body rather than in the generator string.
pub fn detect_ai_from_assertions(assertions: &[AssertionInfo]) -> Option<String> {
    for assertion in assertions {
        let lower_value = assertion.value.to_lowercase();

        // Check digitalSourceType — the primary IPTC/C2PA AI declaration mechanism.
        // The full URI contains "trainedAlgorithmicMedia"; match case-insensitively.
        //
        // IMPORTANT: `compositeWithTrainedAlgorithmicMedia` is a DIFFERENT IPTC
        // value meaning "real photograph with AI-composited regions" — not a
        // fully synthetic image.  It's detected separately by
        // `detect_composite_ai_from_assertions` and deliberately excluded here
        // so the trust ceiling for pure AI (0.25) is not applied to Pixel
        // Zoom Enhance / Magic Editor / generative fill cases, which should
        // cap at 0.55 instead.
        if lower_value.contains("trainedalgorithmicmedia")
            && !lower_value.contains("compositewithtrainedalgorithmicmedia")
        {
            return Some("AI-generated (C2PA digitalSourceType)".to_string());
        }

        // For c2pa.actions assertions, also scan the description text for AI keywords
        // and known generator names. These appear when the manifest was created by an
        // AI tool that embeds a human-readable description such as
        // "Created by Google Generative AI."
        // An explicit source type outranks name matching: a signer who says
        // "made with AI help" and names the tool must get the composite cap
        // (55), not be read as fully AI-generated (25) because the tool's
        // name is on the action (v1.3.0). So the name and keyword scan runs
        // only when no action states a source type.
        if assertion.label.contains("c2pa.actions") && !lower_value.contains("digitalsourcetype") {
            let text = actions_descriptive_text(&assertion.value).to_lowercase();
            let ai_keywords = [
                "generative ai",
                "ai-generated",
                "generated by ai",
                "synthetic media",
                "machine generated",
                "created by generative",
            ];
            for keyword in &ai_keywords {
                if contains_word(&text, keyword) {
                    return Some(format!("AI-generated (C2PA action: {keyword})"));
                }
            }

            // Cross-reference known AI generator names from the shared constant list.
            for (pattern, name) in C2PA_AI_GENERATORS {
                if contains_word(&text, pattern) {
                    return Some(format!("AI-generated (C2PA mentions {name})"));
                }
            }
        }
    }
    None
}

/// Check if a C2PA manifest declares composite AI content (real photograph
/// with AI-generated regions) via assertions.
///
/// Returns the human-readable composite AI label if detected, or `None`.
///
/// Distinguishes composite-AI (e.g. Google Pixel Zoom Enhance, Magic Editor,
/// Adobe generative fill) from fully synthetic AI (Firefly, DALL-E).  The
/// composite case sets `Iptc4xmpExt:DigitalSourceType` to
/// `compositeWithTrainedAlgorithmicMedia` — the IPTC value for a real
/// photograph whose content has been altered by AI generation.
///
/// This is the companion to [`detect_ai_from_assertions`], which
/// deliberately excludes composite cases so the 0.25 pure-AI ceiling is
/// not applied to legitimate camera captures with AI-assisted features.
/// Composite-AI gets a 0.55 ceiling via the compute_trust composite path.
pub fn detect_composite_ai_from_assertions(assertions: &[AssertionInfo]) -> Option<String> {
    for assertion in assertions {
        let lower_value = assertion.value.to_lowercase();
        if lower_value.contains("compositewithtrainedalgorithmicmedia") {
            return Some("AI-composited regions (C2PA digitalSourceType)".to_string());
        }
    }
    None
}

// ===== Conformant Signing Mode =====

/// The active signing mode for C2PA manifest creation.
///
/// `Bedrock` (default) uses the per-install `rcgen`-generated local CA chain —
/// offline-first, no phone-home. Produces structurally-valid manifests that show
/// `signingCredential.untrusted` in external validators because the root is not
/// in any public trust store. This is the Jura Labs USP.
///
/// `Conformant` uses an institution-imported certificate from a CA on the
/// C2PA trust list. Produces manifests that pass in Adobe Inspect, the
/// Content Credentials Verify site, and any conformant validator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SigningMode {
    Bedrock,
    Conformant,
}

/// Metadata describing an imported conformant certificate.
///
/// Returned by `import_conformant_certificate` and by
/// `get_conformant_certificate_info`. The frontend uses this to display
/// cert status and expiry warnings in the Settings panel.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConformantCertificateInfo {
    /// Subject Common Name of the end-entity certificate.
    pub subject_cn: String,
    /// Issuer Common Name (CA name) of the end-entity certificate.
    pub issuer_cn: String,
    /// ISO 8601 not-before timestamp.
    pub not_before: String,
    /// ISO 8601 not-after (expiry) timestamp.
    pub not_after: String,
    /// SHA-256 fingerprint of the end-entity DER bytes, lowercase hex pairs
    /// separated by colons (e.g. `"aa:bb:cc:..."`).
    pub fingerprint_sha256: String,
    /// Signing algorithm detected from the certificate (e.g. `"ECDSA-P256-SHA256"`).
    pub signing_algorithm: String,
    /// Key usage flags present on the end-entity cert.
    pub key_usage: Vec<String>,
    /// Extended key usage OID friendly names present on the end-entity cert.
    pub extended_key_usage: Vec<String>,
    /// Whether the certificate is currently valid (not_before <= now <= not_after).
    pub is_currently_valid: bool,
    /// ISO 8601 timestamp when the cert was imported into Jura Trace.
    pub imported_at: String,
}

/// On-disk shape of `<data_dir>/certs/signing_config.json`.
#[derive(Debug, Serialize, Deserialize)]
struct SigningConfig {
    active_mode: SigningMode,
    /// ISO 8601 timestamp set when a conformant cert was successfully imported.
    conformant_cert_imported_at: Option<String>,
}

impl Default for SigningConfig {
    fn default() -> Self {
        Self {
            active_mode: SigningMode::Bedrock,
            conformant_cert_imported_at: None,
        }
    }
}

// ---- internal helpers ----

fn certs_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("certs")
}

fn signing_config_path(data_dir: &Path) -> PathBuf {
    certs_dir(data_dir).join("signing_config.json")
}

fn conformant_cert_path(data_dir: &Path) -> PathBuf {
    certs_dir(data_dir).join("conformant_cert.pem")
}

fn conformant_key_path(data_dir: &Path) -> PathBuf {
    certs_dir(data_dir).join("conformant_key.pem")
}

/// Read `signing_config.json`; returns `Default` if the file is missing.
///
/// Never panics on a missing file — this is the first-run case.
fn read_signing_config(data_dir: &Path) -> Result<SigningConfig, String> {
    let path = signing_config_path(data_dir);
    if !path.exists() {
        return Ok(SigningConfig::default());
    }
    let raw = std::fs::read_to_string(&path)
        .map_err(|e| format!("Failed to read signing config: {e}"))?;
    serde_json::from_str(&raw).map_err(|e| format!("Failed to parse signing config: {e}"))
}

/// Write `signing_config.json` atomically (write to `.tmp`, then rename).
fn write_signing_config(data_dir: &Path, config: &SigningConfig) -> Result<(), String> {
    let dir = certs_dir(data_dir);
    std::fs::create_dir_all(&dir).map_err(|e| format!("Failed to create certs directory: {e}"))?;
    let path = signing_config_path(data_dir);
    let tmp = path.with_extension("tmp");
    let json = serde_json::to_string_pretty(config)
        .map_err(|e| format!("Failed to serialise signing config: {e}"))?;
    std::fs::write(&tmp, json.as_bytes())
        .map_err(|e| format!("Failed to write signing config: {e}"))?;
    std::fs::rename(&tmp, &path).map_err(|e| format!("Failed to commit signing config: {e}"))?;
    Ok(())
}

/// Format a `time::OffsetDateTime` as an ISO 8601 string suitable for IPC.
fn format_time(t: time::OffsetDateTime) -> String {
    // Use the well-known subset: YYYY-MM-DDTHH:MM:SSZ
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        t.year(),
        t.month() as u8,
        t.day(),
        t.hour(),
        t.minute(),
        t.second(),
    )
}

/// Parse the first PEM certificate block from `pem_bytes` and return its DER.
fn first_cert_der(pem_bytes: &[u8]) -> Result<Vec<u8>, String> {
    let pem_str = std::str::from_utf8(pem_bytes)
        .map_err(|_| "Certificate PEM is not valid UTF-8".to_string())?;
    // x509_parser ships with c2pa-rs transitively; use the simpler approach of
    // splitting on PEM block boundaries ourselves to stay dependency-free.
    let mut in_block = false;
    let mut b64 = String::new();
    for line in pem_str.lines() {
        let trimmed = line.trim();
        if trimmed == "-----BEGIN CERTIFICATE-----" {
            in_block = true;
            b64.clear();
            continue;
        }
        if trimmed == "-----END CERTIFICATE-----" && in_block {
            break;
        }
        if in_block {
            b64.push_str(trimmed);
        }
    }
    if b64.is_empty() {
        return Err("No valid CERTIFICATE PEM block found in file".to_string());
    }
    use std::io::Read;
    let mut decoder = base64::Base64Decoder::new(b64.as_bytes());
    let mut der = Vec::new();
    decoder
        .read_to_end(&mut der)
        .map_err(|e| format!("Failed to base64-decode certificate DER: {e}"))?;
    Ok(der)
}

// ---- public API ----

/// Import an institution-provided conformant certificate for C2PA signing.
///
/// Reads PEM files from `cert_pem_path` (chain: EE first, then intermediates,
/// then root) and `key_pem_path` (private key for the end-entity cert).
///
/// Validates that:
/// - At least one `BEGIN CERTIFICATE` block is present.
/// - The private key matches the end-entity certificate (public key comparison
///   via a round-trip sign/verify using c2pa-rs's `from_keys` builder).
/// - The cert passes c2pa-rs's `check_certificate_profile` (AKI, Key Usage,
///   Extended Key Usage, no unknown critical extensions) by attempting to
///   construct a signer — any profile error is surfaced as a validation failure.
///
/// Copies the PEM files to `<data_dir>/certs/conformant_cert.pem` and
/// `conformant_key.pem` with 0600 permissions on the key file (Unix).
///
/// Returns metadata about the imported certificate. The `is_currently_valid`
/// field reflects expiry at import time; it does not prevent a cert that has
/// not yet expired from being imported even if it will expire soon.
pub fn import_conformant_certificate(
    cert_pem_path: &Path,
    key_pem_path: &Path,
    data_dir: &Path,
) -> Result<ConformantCertificateInfo, String> {
    // --- 1. Read PEM files ---
    let cert_bytes = std::fs::read(cert_pem_path)
        .map_err(|e| format!("Failed to read certificate file: {e}"))?;
    let key_bytes =
        std::fs::read(key_pem_path).map_err(|e| format!("Failed to read key file: {e}"))?;

    // --- 2. Basic PEM sanity checks ---
    let cert_str = std::str::from_utf8(&cert_bytes)
        .map_err(|_| "Certificate file is not valid UTF-8".to_string())?;
    let key_str =
        std::str::from_utf8(&key_bytes).map_err(|_| "Key file is not valid UTF-8".to_string())?;

    if !cert_str.contains("-----BEGIN CERTIFICATE-----") {
        return Err("Certificate file does not contain a valid PEM CERTIFICATE block".to_string());
    }
    if !key_str.contains("-----BEGIN") {
        return Err("Key file does not contain a valid PEM block".to_string());
    }

    // --- 3a. Key-cert public key match ---
    //
    // Parse the private key PEM to obtain its corresponding public key bytes.
    // Then decode the first certificate's DER and verify those public key bytes
    // are present in the SubjectPublicKeyInfo field. This detects the common
    // misconfiguration where the user supplies a key from a different cert.
    let key_pair = rcgen::KeyPair::from_pem(key_str)
        .map_err(|e| format!("Failed to parse private key PEM: {e}"))?;
    let key_pubkey_raw = key_pair.public_key_raw();

    let cert_der = first_cert_der(&cert_bytes)?;
    // The ECDSA public key raw bytes (the uncompressed point) will appear
    // verbatim inside the cert DER as the BIT STRING payload of SubjectPublicKeyInfo.
    // Searching for the raw bytes as a subsequence is sufficient for P-256 keys.
    if !cert_der
        .windows(key_pubkey_raw.len())
        .any(|w| w == key_pubkey_raw)
    {
        return Err(
            "Private key does not match the certificate: public key mismatch. \
             Ensure the key file corresponds to the certificate file."
                .to_string(),
        );
    }

    // --- 3b. Validate cert profile by constructing a c2pa signer.
    //     This calls `check_certificate_profile` internally in c2pa-rs and
    //     will return an error if AKI, Key Usage, EKU, or critical-extension
    //     constraints are violated. ---
    c2pa::create_signer::from_keys(&cert_bytes, &key_bytes, c2pa::SigningAlg::Es256, None)
        .map_err(|e| format!("Certificate profile validation failed: {e}"))?;

    // --- 4. Extract cert metadata from the first PEM block ---
    // Parse using rcgen's CertificateParams::from_ca_cert_pem for metadata
    // (subject, issuer, validity, key usage, EKU, public key bytes).
    let params = rcgen::CertificateParams::from_ca_cert_pem(cert_str)
        .map_err(|e| format!("Failed to parse certificate PEM: {e}"))?;

    // Extract subject CN
    let subject_cn = params
        .distinguished_name
        .get(&rcgen::DnType::CommonName)
        .map(|v| match v {
            rcgen::DnValue::Utf8String(s) => s.clone(),
            rcgen::DnValue::PrintableString(s) => s.as_str().to_string(),
            rcgen::DnValue::TeletexString(s) => s.as_str().to_string(),
            rcgen::DnValue::UniversalString(s) => {
                String::from_utf8_lossy(s.as_bytes()).into_owned()
            }
            rcgen::DnValue::BmpString(s) => String::from_utf8_lossy(s.as_bytes()).into_owned(),
            rcgen::DnValue::Ia5String(s) => s.as_str().to_string(),
            &_ => "(unknown)".to_string(),
        })
        .unwrap_or_else(|| "(unknown)".to_string());

    // Extract issuer CN by parsing the DER directly via x509-parser.
    // rcgen's CertificateParams::from_ca_cert_pem exposes the subject DN
    // but not the issuer DN — for that we read the tbsCertificate.issuer
    // field directly. On a self-signed CA cert this equals the subject;
    // on a chain-issued EE cert it names the issuing CA. Falls back to
    // an empty string if parsing fails, which the UI treats as "hide the
    // issuer row" rather than showing an error.
    let issuer_cn = extract_issuer_cn_from_pem(cert_str).unwrap_or_default();

    // Validity window
    let not_before_str = format_time(params.not_before);
    let not_after_str = format_time(params.not_after);

    // Is currently valid?
    let now = time::OffsetDateTime::now_utc();
    let is_currently_valid = params.not_before <= now && now <= params.not_after;

    // Key usage flags
    let key_usage: Vec<String> = params
        .key_usages
        .iter()
        .map(|ku| format!("{ku:?}"))
        .collect();

    // Extended key usage
    let extended_key_usage: Vec<String> = params
        .extended_key_usages
        .iter()
        .map(|eku| match eku {
            rcgen::ExtendedKeyUsagePurpose::EmailProtection => "emailProtection".to_string(),
            rcgen::ExtendedKeyUsagePurpose::CodeSigning => "codeSigning".to_string(),
            rcgen::ExtendedKeyUsagePurpose::ServerAuth => "serverAuth".to_string(),
            rcgen::ExtendedKeyUsagePurpose::ClientAuth => "clientAuth".to_string(),
            rcgen::ExtendedKeyUsagePurpose::TimeStamping => "timeStamping".to_string(),
            rcgen::ExtendedKeyUsagePurpose::OcspSigning => "ocspSigning".to_string(),
            rcgen::ExtendedKeyUsagePurpose::Any => "any".to_string(),
            _ => "other".to_string(),
        })
        .collect();

    // Signing algorithm — c2pa-rs only supports Es256 for `from_keys`, so if the
    // signer construction succeeded above the cert must carry an ECDSA-P256 key.
    // We record this as a fixed string rather than attempting DER-level algorithm
    // inspection (which would require an explicit x509-parser dep at the call site).
    let signing_algorithm = "ECDSA-P256-SHA256".to_string();

    // --- 5. SHA-256 fingerprint of the first cert DER ---
    let der = first_cert_der(&cert_bytes)?;
    let digest = Sha256::digest(&der);
    let fingerprint_sha256 = digest
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<Vec<_>>()
        .join(":");

    // --- 6. Copy PEM files to data_dir/certs/ ---
    let dir = certs_dir(data_dir);
    std::fs::create_dir_all(&dir).map_err(|e| format!("Failed to create certs directory: {e}"))?;

    let dest_cert = conformant_cert_path(data_dir);
    let dest_key = conformant_key_path(data_dir);

    std::fs::write(&dest_cert, &cert_bytes)
        .map_err(|e| format!("Failed to write conformant certificate: {e}"))?;
    std::fs::write(&dest_key, &key_bytes)
        .map_err(|e| format!("Failed to write conformant key: {e}"))?;

    // Restrict key to owner-read/write only (0600) on Unix.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = std::fs::metadata(&dest_key)
            .map_err(|e| format!("Failed to stat conformant key file: {e}"))?
            .permissions();
        perms.set_mode(0o600);
        std::fs::set_permissions(&dest_key, perms)
            .map_err(|e| format!("Failed to set conformant key file permissions: {e}"))?;
    }

    // --- 7. Update signing_config.json with import timestamp ---
    let imported_at = format_time(now);
    let mut config = read_signing_config(data_dir)?;
    config.conformant_cert_imported_at = Some(imported_at.clone());
    write_signing_config(data_dir, &config)?;

    // Sanitise subject_cn before logging to prevent log injection via
    // crafted certificate CN fields containing newlines or ANSI codes.
    let safe_cn = subject_cn.replace(['\n', '\r', '\x00'], "?");
    log::info!(
        "Imported conformant certificate for {} at {}",
        safe_cn,
        dest_cert.display()
    );

    Ok(ConformantCertificateInfo {
        subject_cn,
        issuer_cn,
        not_before: not_before_str,
        not_after: not_after_str,
        fingerprint_sha256,
        signing_algorithm,
        key_usage,
        extended_key_usage,
        is_currently_valid,
        imported_at,
    })
}

/// Return the active signing mode.
///
/// Reads `<data_dir>/certs/signing_config.json`; returns `Bedrock` on
/// first run (file absent) or on any parse error.
pub fn get_active_signing_mode(data_dir: &Path) -> SigningMode {
    read_signing_config(data_dir)
        .map(|c| c.active_mode)
        .unwrap_or(SigningMode::Bedrock)
}

/// Persist the active signing mode.
///
/// Returns an error if Conformant mode is requested but no conformant
/// certificate has been imported.
pub fn set_active_signing_mode(data_dir: &Path, mode: SigningMode) -> Result<(), String> {
    if mode == SigningMode::Conformant && !conformant_cert_path(data_dir).exists() {
        return Err(
            "Cannot activate Conformant signing mode: no certificate has been imported. \
             Import a conformant certificate first."
                .to_string(),
        );
    }
    let mut config = read_signing_config(data_dir)?;
    config.active_mode = mode;
    write_signing_config(data_dir, &config)
}

/// Return metadata about the currently imported conformant certificate.
///
/// Returns `Ok(None)` if no certificate has been imported.
pub fn get_conformant_certificate_info(
    data_dir: &Path,
) -> Result<Option<ConformantCertificateInfo>, String> {
    let cert_path = conformant_cert_path(data_dir);
    if !cert_path.exists() {
        return Ok(None);
    }
    let cert_bytes = std::fs::read(&cert_path)
        .map_err(|e| format!("Failed to read conformant certificate: {e}"))?;
    let key_path = conformant_key_path(data_dir);
    let cert_str = std::str::from_utf8(&cert_bytes)
        .map_err(|_| "Conformant certificate is not valid UTF-8".to_string())?;

    let params = rcgen::CertificateParams::from_ca_cert_pem(cert_str)
        .map_err(|e| format!("Failed to parse stored conformant certificate: {e}"))?;

    let subject_cn = params
        .distinguished_name
        .get(&rcgen::DnType::CommonName)
        .map(|v| match v {
            rcgen::DnValue::Utf8String(s) => s.clone(),
            rcgen::DnValue::PrintableString(s) => s.as_str().to_string(),
            rcgen::DnValue::TeletexString(s) => s.as_str().to_string(),
            rcgen::DnValue::UniversalString(s) => {
                String::from_utf8_lossy(s.as_bytes()).into_owned()
            }
            rcgen::DnValue::BmpString(s) => String::from_utf8_lossy(s.as_bytes()).into_owned(),
            rcgen::DnValue::Ia5String(s) => s.as_str().to_string(),
            &_ => "(unknown)".to_string(),
        })
        .unwrap_or_else(|| "(unknown)".to_string());

    let now = time::OffsetDateTime::now_utc();
    let is_currently_valid = params.not_before <= now && now <= params.not_after;

    let key_usage: Vec<String> = params
        .key_usages
        .iter()
        .map(|ku| format!("{ku:?}"))
        .collect();

    let extended_key_usage: Vec<String> = params
        .extended_key_usages
        .iter()
        .map(|eku| match eku {
            rcgen::ExtendedKeyUsagePurpose::EmailProtection => "emailProtection".to_string(),
            rcgen::ExtendedKeyUsagePurpose::CodeSigning => "codeSigning".to_string(),
            rcgen::ExtendedKeyUsagePurpose::ServerAuth => "serverAuth".to_string(),
            rcgen::ExtendedKeyUsagePurpose::ClientAuth => "clientAuth".to_string(),
            rcgen::ExtendedKeyUsagePurpose::TimeStamping => "timeStamping".to_string(),
            rcgen::ExtendedKeyUsagePurpose::OcspSigning => "ocspSigning".to_string(),
            rcgen::ExtendedKeyUsagePurpose::Any => "any".to_string(),
            _ => "other".to_string(),
        })
        .collect();

    let signing_algorithm = "ECDSA-P256-SHA256".to_string();

    let der = first_cert_der(&cert_bytes)?;
    let digest = Sha256::digest(&der);
    let fingerprint_sha256 = digest
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<Vec<_>>()
        .join(":");

    let config = read_signing_config(data_dir)?;
    let imported_at = config.conformant_cert_imported_at.unwrap_or_else(|| {
        // Cert file exists but config has no timestamp — use file mtime as fallback.
        std::fs::metadata(&key_path)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| {
                let secs = t.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() as i64;
                time::OffsetDateTime::from_unix_timestamp(secs).ok()
            })
            .map(format_time)
            .unwrap_or_else(|| "unknown".to_string())
    });

    // Issuer CN via direct DER parsing — see import_conformant_certificate
    // for the rationale. We read the raw PEM here rather than relying on
    // rcgen's CertificateParams which only exposes the subject.
    let pem_str = std::str::from_utf8(&cert_bytes).unwrap_or("");
    let issuer_cn = extract_issuer_cn_from_pem(pem_str).unwrap_or_default();

    Ok(Some(ConformantCertificateInfo {
        subject_cn,
        issuer_cn,
        not_before: format_time(params.not_before),
        not_after: format_time(params.not_after),
        fingerprint_sha256,
        signing_algorithm,
        key_usage,
        extended_key_usage,
        is_currently_valid,
        imported_at,
    }))
}

/// Extract the Common Name from the `issuer` field of the first certificate
/// in a PEM chain. Uses x509-parser to walk the tbsCertificate.issuer RDN
/// sequence and pick out the attribute type OID 2.5.4.3 (commonName).
///
/// Returns `None` if the PEM cannot be parsed, the cert has no issuer CN
/// (pathological — every conforming X.509 issuer must have a CN), or the
/// CN value is not a valid string. Callers should treat `None` as "hide
/// the issuer row" rather than an error.
fn extract_issuer_cn_from_pem(pem_str: &str) -> Option<String> {
    use x509_parser::pem::Pem;
    use x509_parser::prelude::FromDer;

    // x509-parser provides its own PEM reader that decodes the base64
    // body and yields one `Pem` per BEGIN CERTIFICATE block. We only
    // need the first (end-entity) block for issuer extraction.
    let mut reader = std::io::Cursor::new(pem_str.as_bytes());
    let (pem, _) = Pem::read(&mut reader).ok()?;
    let (_, cert) = x509_parser::certificate::X509Certificate::from_der(&pem.contents).ok()?;

    // Iterate the issuer's CommonName attributes. The attribute value is
    // an ASN.1 DirectoryString; x509-parser decodes the common variants
    // (Utf8String, PrintableString, TeletexString) via `as_str()`.
    for rdn in cert.issuer().iter_common_name() {
        if let Ok(s) = rdn.as_str() {
            return Some(s.to_string());
        }
    }
    None
}

/// Delete the imported conformant certificate and revert the active mode to Bedrock.
///
/// No-op (returns `Ok(())`) if no certificate is present.
pub fn clear_conformant_certificate(data_dir: &Path) -> Result<(), String> {
    let cert_path = conformant_cert_path(data_dir);
    let key_path = conformant_key_path(data_dir);

    if cert_path.exists() {
        std::fs::remove_file(&cert_path)
            .map_err(|e| format!("Failed to remove conformant certificate: {e}"))?;
    }
    if key_path.exists() {
        std::fs::remove_file(&key_path)
            .map_err(|e| format!("Failed to remove conformant key: {e}"))?;
    }

    // Revert config to Bedrock regardless of what was there before.
    let config = SigningConfig {
        active_mode: SigningMode::Bedrock,
        conformant_cert_imported_at: None,
    };
    write_signing_config(data_dir, &config)?;
    log::info!("Conformant certificate cleared; reverted to Bedrock signing mode");
    Ok(())
}

/// Sign a file using whichever signing mode is currently active.
///
/// If the active mode is `Bedrock`, the per-install local CA chain is used
/// (same as calling `ensure_certificate` + `sign_file` directly).
///
/// If the active mode is `Conformant`, the imported certificate is read from
/// `<data_dir>/certs/conformant_cert.pem` and validated to be currently valid
/// (not expired, not yet-valid) before signing. If the certificate has expired
/// this function returns an error — sign with Bedrock mode or import a new cert.
///
/// Existing callers of the lower-level `sign_file` are unaffected.
#[allow(clippy::too_many_arguments)]
pub fn sign_file_with_active_mode(
    source: &Path,
    output: &Path,
    creator_name: &str,
    license: Option<&str>,
    action: SignAction,
    how_made: Option<&HowMade>,
    soft_binding: Option<&SoftBindingValue>,
    data_dir: &Path,
    tsa_url: Option<&str>,
    remove_location_and_serial: bool,
) -> Result<ManifestInfo, String> {
    let mode = get_active_signing_mode(data_dir);
    match mode {
        SigningMode::Bedrock => {
            let (cert, key) = ensure_certificate(data_dir)?;
            sign_file_how_with(
                source,
                output,
                creator_name,
                license,
                action,
                how_made,
                soft_binding,
                &cert,
                &key,
                tsa_url,
                remove_location_and_serial,
            )
        }
        SigningMode::Conformant => {
            let cert_path = conformant_cert_path(data_dir);
            let key_path = conformant_key_path(data_dir);

            if !cert_path.exists() {
                return Err(
                    "Conformant signing mode is active but no certificate has been imported."
                        .to_string(),
                );
            }

            let cert = std::fs::read(&cert_path)
                .map_err(|e| format!("Failed to read conformant certificate: {e}"))?;
            let key = std::fs::read(&key_path)
                .map_err(|e| format!("Failed to read conformant key: {e}"))?;

            // Verify the cert is still valid — refuse to sign with an expired cert.
            let cert_str = std::str::from_utf8(&cert)
                .map_err(|_| "Conformant certificate is not valid UTF-8".to_string())?;
            let params = rcgen::CertificateParams::from_ca_cert_pem(cert_str)
                .map_err(|e| format!("Failed to parse conformant certificate: {e}"))?;
            let now = time::OffsetDateTime::now_utc();
            if now > params.not_after {
                return Err(format!(
                    "Conformant certificate expired at {}. Import a new certificate or switch to Bedrock signing mode.",
                    format_time(params.not_after)
                ));
            }
            if now < params.not_before {
                return Err(format!(
                    "Conformant certificate is not yet valid (valid from {}). Import a current certificate or switch to Bedrock signing mode.",
                    format_time(params.not_before)
                ));
            }

            sign_file_how_with(
                source,
                output,
                creator_name,
                license,
                action,
                how_made,
                soft_binding,
                &cert,
                &key,
                tsa_url,
                remove_location_and_serial,
            )
        }
    }
}

// ---- base64 helper (no new deps) ----
// We need base64 decoding for the DER extraction. The `rcgen` crate does not
// re-export base64; however `c2pa` brings in `base64` transitively.
// We use a minimal manual approach here to avoid taking a new dep.

mod base64 {
    pub struct Base64Decoder<'a> {
        input: &'a [u8],
        pos: usize,
        buf: [u8; 3],
        buf_len: usize,
    }

    impl<'a> Base64Decoder<'a> {
        pub fn new(input: &'a [u8]) -> Self {
            Self {
                input,
                pos: 0,
                buf: [0u8; 3],
                buf_len: 0,
            }
        }
    }

    fn decode_char(c: u8) -> Option<u8> {
        match c {
            b'A'..=b'Z' => Some(c - b'A'),
            b'a'..=b'z' => Some(c - b'a' + 26),
            b'0'..=b'9' => Some(c - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            b'=' => None,                         // padding
            b'\n' | b'\r' | b' ' | b'\t' => None, // whitespace
            _ => None,
        }
    }

    impl std::io::Read for Base64Decoder<'_> {
        fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
            // Flush any buffered bytes first.
            if self.buf_len > 0 {
                let n = self.buf_len.min(out.len());
                out[..n].copy_from_slice(&self.buf[3 - self.buf_len..3 - self.buf_len + n]);
                self.buf_len -= n;
                return Ok(n);
            }

            // Collect 4 base64 chars (skipping whitespace/padding).
            let mut chars = [0u8; 4];
            let mut count = 0;
            let mut padding = 0u8;
            while count < 4 && self.pos < self.input.len() {
                let c = self.input[self.pos];
                self.pos += 1;
                if c == b'=' {
                    padding += 1;
                    count += 1;
                    chars[count - 1] = 0;
                } else if let Some(v) = decode_char(c) {
                    if c == b'\n' || c == b'\r' || c == b' ' || c == b'\t' {
                        continue;
                    }
                    chars[count] = v;
                    count += 1;
                }
            }
            if count == 0 {
                return Ok(0); // EOF
            }

            let b0 = (chars[0] << 2) | (chars[1] >> 4);
            let b1 = (chars[1] << 4) | (chars[2] >> 2);
            let b2 = (chars[2] << 6) | chars[3];

            let decoded = match padding {
                0 => {
                    self.buf = [b0, b1, b2];
                    3
                }
                1 => {
                    self.buf = [b0, b1, 0];
                    2
                }
                _ => {
                    self.buf = [b0, 0, 0];
                    1
                }
            };

            let n = decoded.min(out.len());
            out[..n].copy_from_slice(&self.buf[..n]);
            if decoded > n {
                // Store remainder in buf
                let rem = decoded - n;
                self.buf_len = rem;
                // Shift remaining bytes to the end of buf for next read
                for i in 0..rem {
                    self.buf[3 - rem + i] = self.buf[n + i];
                }
            }
            Ok(n)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every licence option value rendered by the UI must resolve in
    /// `license_to_uri`, with the single documented exception of
    /// "All Rights Reserved" (no canonical URI). The earlier rc.24 build
    /// silently dropped the schema-org licence assertion on the
    /// single-asset path because the dropdown emitted "CC-BY-4.0" but
    /// the lookup expected "CC BY 4.0". This test catches that class of
    /// drift between UI options and the lookup table.
    #[test]
    fn every_ui_license_option_resolves() {
        // Sourced from ui/src/routes/protect/+page.svelte single-asset and
        // batch dropdowns. Keep in lockstep with both <select> blocks.
        const UI_OPTIONS: &[&str] = &[
            "All Rights Reserved",
            "CC BY 4.0",
            "CC BY-NC 4.0",
            "CC BY-SA 4.0",
            "CC BY-ND 4.0",
            "CC0 1.0",
        ];

        for opt in UI_OPTIONS {
            if *opt == "All Rights Reserved" {
                assert!(
                    license_to_uri(opt).is_none(),
                    "All Rights Reserved is the documented None case"
                );
            } else {
                assert!(
                    license_to_uri(opt).is_some(),
                    "Licence option {opt:?} returned None from license_to_uri \
                     — UI dropdown and lookup table have drifted again"
                );
            }
        }
    }

    #[test]
    fn manifest_info_serialises_to_camel_case() {
        let info = ManifestInfo {
            title: Some("test.jpg".to_string()),
            format: Some("image/jpeg".to_string()),
            claim_generator: Some("Jura Trace/0.9.0".to_string()),
            assertions: vec![AssertionInfo {
                label: "c2pa.actions".to_string(),
                value: "{}".to_string(),
            }],
            is_valid: true,
            valid_at_signing: false,
            unsigned_bytes: None,
            trust_source: None,
            signer_chain_pem: None,
            signed_by_this_install: false,
            signed_after_interim_freeze: false,
            certificate_expired: None,
            cert_not_before: None,
            cert_not_after: None,
            signed_at: Some("2026-01-01T00:00:00Z".to_string()),
            signed_by: None,
            signed_by_issuer: None,
            validation_checks: vec![],
            verification_mode: Some("standard".to_string()),
            thumbnail_base64: None,
            thumbnail_mime: None,
            app_or_device: None,
            content_summary: None,
            is_update_manifest: false,
            redactions: vec![],
            cawg_identity: None,
        };
        let json = serde_json::to_string(&info).unwrap();
        assert!(json.contains("\"isValid\""));
        assert!(json.contains("\"claimGenerator\""));
        assert!(json.contains("\"signedAt\""));
        assert!(json.contains("\"validAtSigning\""));
        assert!(!json.contains("\"is_valid\""));
    }

    #[test]
    fn validity_fully_valid_when_no_failures() {
        let json = serde_json::json!({
            "validation_results": { "activeManifest": { "success": [], "failure": [] } }
        });
        assert_eq!(derive_validity(&json), (true, false));
    }

    #[test]
    fn validity_self_signed_untrusted_only_is_valid() {
        let json = serde_json::json!({
            "validation_results": {
                "activeManifest": {
                    "failure": [{ "code": "signingCredential.untrusted" }]
                }
            }
        });
        assert_eq!(derive_validity(&json), (true, false));
    }

    #[test]
    fn validity_pixel_expired_with_trusted_timestamp_is_valid_at_signing() {
        let json = serde_json::json!({
            "validation_results": {
                "activeManifest": {
                    "success": [
                        { "code": "timeStamp.validated" },
                        { "code": "claimSignature.validated" }
                    ],
                    "failure": [
                        { "code": "signingCredential.expired" },
                        { "code": "signingCredential.untrusted" }
                    ]
                }
            }
        });
        assert_eq!(derive_validity(&json), (true, true));
    }

    #[test]
    fn validity_expired_without_timestamp_is_invalid() {
        let json = serde_json::json!({
            "validation_results": {
                "activeManifest": {
                    "success": [{ "code": "claimSignature.validated" }],
                    "failure": [{ "code": "signingCredential.expired" }]
                }
            }
        });
        assert_eq!(derive_validity(&json), (false, false));
    }

    #[test]
    fn validity_expired_without_claim_signature_is_invalid() {
        let json = serde_json::json!({
            "validation_results": {
                "activeManifest": {
                    "success": [{ "code": "timeStamp.validated" }],
                    "failure": [{ "code": "signingCredential.expired" }]
                }
            }
        });
        assert_eq!(derive_validity(&json), (false, false));
    }

    #[test]
    fn validity_hash_mismatch_is_invalid() {
        let json = serde_json::json!({
            "validation_results": {
                "activeManifest": {
                    "success": [
                        { "code": "timeStamp.trusted" },
                        { "code": "claimSignature.validated" }
                    ],
                    "failure": [{ "code": "assertion.dataHash.mismatch" }]
                }
            }
        });
        assert_eq!(derive_validity(&json), (false, false));
    }

    #[test]
    fn signed_output_path_adds_suffix() {
        let source = Path::new("/photos/sunset.jpg");
        let output = signed_output_path(source);
        assert_eq!(output, PathBuf::from("/photos/sunset_c2pa.jpg"));
    }

    #[test]
    fn signed_output_path_no_extension() {
        let source = Path::new("/photos/readme");
        let output = signed_output_path(source);
        assert_eq!(output, PathBuf::from("/photos/readme_c2pa"));
    }

    #[test]
    fn detect_ai_generator_matches_known_patterns() {
        assert_eq!(
            detect_ai_generator("DALL-E 3/2024.1"),
            Some("DALL-E (OpenAI)".to_string())
        );
        assert_eq!(
            detect_ai_generator("Adobe Firefly 2.0"),
            Some("Adobe Firefly".to_string())
        );
        assert_eq!(
            detect_ai_generator("ChatGPT/2025"),
            Some("ChatGPT (OpenAI)".to_string())
        );
        assert_eq!(
            detect_ai_generator("Midjourney v6.1"),
            Some("Midjourney".to_string())
        );
        assert_eq!(detect_ai_generator("Jura Trace/0.2.0"), None);
        assert_eq!(detect_ai_generator("Apple Preview 11.0"), None);
        assert_eq!(detect_ai_generator("GIMP 2.10"), None);
    }

    #[test]
    fn supports_signing_images() {
        assert!(supports_signing("image", "image/jpeg"));
        assert!(supports_signing("image", "image/png"));
        assert!(supports_signing("image", "image/tiff"));
        assert!(supports_signing("image", "image/webp"));
        // Outside the conformance listing (v1.3.0).
        assert!(!supports_signing("image", "image/avif"));
        assert!(!supports_signing("image", "image/heic"));
        assert!(!supports_signing("image", "image/heif"));
    }

    #[test]
    fn supports_signing_no_video() {
        for mime in [
            "video/mp4",
            "video/quicktime",
            "video/webm",
            "video/x-msvideo",
            "video/x-matroska",
        ] {
            assert!(!supports_signing("video", mime), "{mime}");
        }
    }

    #[test]
    fn supports_signing_no_audio() {
        for mime in [
            "audio/wav",
            "audio/x-wav",
            "audio/mpeg",
            "audio/flac",
            "audio/ogg",
            "audio/mp4",
        ] {
            assert!(!supports_signing("audio", mime), "{mime}");
        }
    }

    #[test]
    fn rejects_unsupported_formats() {
        assert!(!supports_signing("document", "application/pdf"));
        assert!(!supports_signing("image", "image/gif"));
        assert!(!supports_signing("image", "image/bmp"));
        assert!(!supports_signing("unknown", "model/stl"));
    }

    #[test]
    fn detect_ai_from_assertions_digital_source_type() {
        // The canonical IPTC URI contains "trainedAlgorithmicMedia" — must fire.
        let assertions = vec![AssertionInfo {
            label: "c2pa.actions".to_string(),
            value: r#"{"actions":[{"action":"c2pa.created","digitalSourceType":"http://cv.iptc.org/newscodes/digitalsourcetype/trainedAlgorithmicMedia"}]}"#.to_string(),
        }];
        let result = detect_ai_from_assertions(&assertions);
        assert!(
            result.is_some(),
            "trainedAlgorithmicMedia should be detected"
        );
        assert!(
            result.unwrap().contains("digitalSourceType"),
            "message should mention digitalSourceType"
        );
    }

    #[test]
    fn detect_ai_from_assertions_digital_source_type_outside_actions() {
        // digitalSourceType can appear in non-actions assertions — must still fire.
        let assertions = vec![AssertionInfo {
            label: "c2pa.claim".to_string(),
            value: r#"{"digitalSourceType":"trainedAlgorithmicMedia"}"#.to_string(),
        }];
        let result = detect_ai_from_assertions(&assertions);
        assert!(
            result.is_some(),
            "trainedAlgorithmicMedia outside c2pa.actions should be detected"
        );
    }

    #[test]
    fn detect_ai_from_assertions_description_keyword_generative_ai() {
        let assertions = vec![AssertionInfo {
            label: "c2pa.actions".to_string(),
            value: r#"{"actions":[{"action":"c2pa.created","description":"Created by Google Generative AI."}]}"#.to_string(),
        }];
        let result = detect_ai_from_assertions(&assertions);
        assert!(
            result.is_some(),
            "'Generative AI' keyword should be detected"
        );
        assert!(
            result.unwrap().to_lowercase().contains("generative ai"),
            "message should name the matched keyword"
        );
    }

    #[test]
    fn detect_ai_from_assertions_generator_name_gemini() {
        let assertions = vec![AssertionInfo {
            label: "c2pa.actions".to_string(),
            value: r#"{"actions":[{"action":"c2pa.created","softwareAgent":"Google Gemini 2.0"}]}"#
                .to_string(),
        }];
        let result = detect_ai_from_assertions(&assertions);
        assert!(
            result.is_some(),
            "Known generator name 'gemini' should be detected"
        );
    }

    #[test]
    fn detect_ai_from_assertions_generator_name_dall_e() {
        let assertions = vec![AssertionInfo {
            label: "c2pa.actions".to_string(),
            value: r#"{"softwareAgent":"DALL-E 3 by OpenAI"}"#.to_string(),
        }];
        let result = detect_ai_from_assertions(&assertions);
        assert!(
            result.is_some(),
            "Known generator name 'dall-e' should be detected"
        );
    }

    #[test]
    fn detect_ai_from_assertions_no_ai_human_photo() {
        // Ordinary human-created photo — should return None.
        let assertions = vec![
            AssertionInfo {
                label: "c2pa.actions".to_string(),
                value: r#"{"actions":[{"action":"c2pa.created","softwareAgent":"Adobe Lightroom 7.0"}]}"#.to_string(),
            },
            AssertionInfo {
                label: "c2pa.rights".to_string(),
                value: r#"{"rights":"All Rights Reserved"}"#.to_string(),
            },
        ];
        assert!(
            detect_ai_from_assertions(&assertions).is_none(),
            "Normal photo assertions should return None"
        );
    }

    #[test]
    fn a_signer_name_is_not_read_as_an_ai_tool() {
        // Jura Trace writes the creator's name in parameters.name. A name that
        // contains an AI tool's name must not make the file "AI-generated".
        for creator in [
            "Influx Press",
            "Canva Community Trust",
            "Leonardo Rossi",
            "Gemini Theatre",
        ] {
            let value = format!(
                r#"{{"actions":[{{"action":"c2pa.created","softwareAgent":{{"name":"Jura Trace","version":"1.3.0"}},"parameters":{{"name":"{creator}"}},"digitalSourceType":"http://cv.iptc.org/newscodes/digitalsourcetype/digitalCapture"}}]}}"#
            );
            let assertions = vec![AssertionInfo {
                label: "c2pa.actions.v2".to_string(),
                value,
            }];
            assert!(
                detect_ai_from_assertions(&assertions).is_none(),
                "{creator} was read as an AI tool"
            );
        }
    }

    #[test]
    fn ai_tool_names_match_whole_words_only() {
        assert_eq!(detect_ai_generator("Influx Press Publisher 2.0"), None);
        assert_eq!(detect_ai_generator("Canvas Studio 4"), None);
        assert_eq!(
            detect_ai_generator("FLUX.1 [dev]"),
            Some("Flux (Black Forest Labs)".to_string())
        );
        assert_eq!(
            detect_ai_generator("Canva/1.0"),
            Some("Canva AI".to_string())
        );
    }

    #[test]
    fn a_software_agent_object_name_is_still_checked() {
        let assertions = vec![AssertionInfo {
            label: "c2pa.actions.v2".to_string(),
            value: r#"{"actions":[{"action":"c2pa.created","softwareAgent":{"name":"Adobe Firefly","version":"3"}}]}"#.to_string(),
        }];
        assert!(detect_ai_from_assertions(&assertions).is_some());
    }

    #[test]
    fn non_json_actions_values_are_still_scanned() {
        let assertions = vec![AssertionInfo {
            label: "c2pa.actions".to_string(),
            value: "created with midjourney v6".to_string(),
        }];
        assert!(detect_ai_from_assertions(&assertions).is_some());
    }

    fn sign_tiny(dir: &Path) -> ManifestInfo {
        let src = dir.join("in.jpg");
        image::RgbImage::from_fn(32, 24, |x, y| image::Rgb([x as u8 * 7, y as u8 * 9, 60]))
            .save(&src)
            .unwrap();
        let n = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let out = dir.join(format!("out-{n}.jpg"));
        let (cert, key) = ensure_certificate(dir).unwrap();
        sign_file_how(
            &src,
            &out,
            "Someone",
            None,
            SignAction::Created,
            Some(&HowMade::new(SourceKind::Capture, None)),
            None,
            &cert,
            &key,
            None,
        )
        .unwrap()
    }

    /// W48-17 P13: a time-stamp request is listed in network activity,
    /// host only; signing without one lists nothing.
    #[test]
    fn signing_lists_the_time_stamp_request_host_only() {
        let sink = crate::net_log::capture();
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("in.jpg");
        image::RgbImage::from_fn(32, 24, |x, y| image::Rgb([x as u8 * 7, y as u8 * 9, 60]))
            .save(&src)
            .unwrap();
        let (cert, key) = ensure_certificate(dir.path()).unwrap();
        let sign = |tsa: Option<&str>, out: &str| {
            sign_file_how(
                &src,
                &dir.path().join(out),
                "Someone",
                None,
                SignAction::Created,
                Some(&HowMade::new(SourceKind::Capture, None)),
                None,
                &cert,
                &key,
                tsa,
            )
        };
        sign(None, "a.jpg").unwrap();
        assert!(sink.rows.lock().unwrap().is_empty());
        // Nothing listens on port 9, so the request fails and so does signing.
        let _ = sign(Some("http://127.0.0.1:9/tsa?x=1"), "b.jpg");
        let rows = sink.rows.lock().unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(
            rows[0].purpose,
            crate::net_log::NetPurpose::SigningTimestamp
        );
        assert_eq!(rows[0].host, "127.0.0.1");
        assert_eq!(rows[0].sent, crate::net_log::Sent::SignatureHash);
    }

    fn sign_with_binding(binding: Option<&SoftBindingValue>) -> (ManifestInfo, Vec<u8>) {
        sign_with_binding_as(SignAction::Created, binding)
    }

    fn sign_with_binding_as(
        action: SignAction,
        binding: Option<&SoftBindingValue>,
    ) -> (ManifestInfo, Vec<u8>) {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("in.jpg");
        image::RgbImage::from_fn(64, 48, |x, y| image::Rgb([x as u8 * 3, y as u8 * 5, 90]))
            .save(&src)
            .unwrap();
        let out = dir.path().join("out.jpg");
        let (cert, key) = ensure_certificate(dir.path()).unwrap();
        let info = sign_file_how(
            &src,
            &out,
            "Someone",
            None,
            action,
            Some(&HowMade::new(SourceKind::AiGenerated, Some("Some Model"))),
            binding,
            &cert,
            &key,
            None,
        )
        .unwrap();
        (info, std::fs::read(&out).unwrap())
    }

    fn trustmark_binding() -> SoftBindingValue {
        SoftBindingValue {
            alg: "com.adobe.trustmark.Q".into(),
            value: format!("1*{}", "01".repeat(30) + "1").into_bytes(),
        }
    }

    #[test]
    fn soft_binding_is_written_with_the_watermark_action() {
        let binding = trustmark_binding();
        let (info, bytes) = sign_with_binding(Some(&binding));
        let failures: Vec<_> = info
            .validation_checks
            .iter()
            .filter(|c| c.outcome == "fail")
            .map(|c| c.code.clone())
            .collect();
        assert!(
            failures.iter().all(|c| c == "signingCredential.untrusted"),
            "{failures:?}"
        );
        assert!(info.is_valid);
        assert!(
            info.validation_checks.iter().any(|c| c.outcome == "pass"),
            "full validation ran"
        );
        assert_eq!(
            soft_binding_values(&info, "com.adobe.trustmark.Q"),
            vec![binding.value.clone()]
        );
        assert!(soft_binding_values(&info, "other.alg").is_empty());

        let actions = info
            .assertions
            .iter()
            .find(|a| a.label.starts_with("c2pa.actions"))
            .unwrap();
        let v: serde_json::Value = serde_json::from_str(&actions.value).unwrap();
        let names: Vec<_> = v["actions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a["action"].as_str().unwrap().to_string())
            .collect();
        assert_eq!(names, ["c2pa.created", WATERMARKED_ACTION]);
        // The AI tool made the picture; Trace added the mark.
        assert_eq!(v["actions"][0]["softwareAgent"]["name"], "Some Model");
        assert_eq!(v["actions"][1]["softwareAgent"]["name"], "Jura Trace");

        // The value is a CBOR byte string (major type 2, one length byte,
        // 0x58 0x3f for 63 bytes) and not an array of numbers: the exact
        // bytes appear in the file after that header.
        let mut needle = vec![0x58, 63];
        needle.extend_from_slice(&binding.value);
        assert!(
            bytes.windows(needle.len()).any(|w| w == needle.as_slice()),
            "soft-binding value is not a CBOR byte string"
        );
    }

    #[test]
    fn soft_binding_validates_when_publishing() {
        let binding = trustmark_binding();
        let (info, _) = sign_with_binding_as(SignAction::Published, Some(&binding));
        let failures: Vec<_> = info
            .validation_checks
            .iter()
            .filter(|c| c.outcome == "fail")
            .map(|c| c.code.clone())
            .collect();
        assert!(
            failures.iter().all(|c| c == "signingCredential.untrusted"),
            "{failures:?}"
        );
        assert!(info.is_valid);
        assert_eq!(
            soft_binding_values(&info, "com.adobe.trustmark.Q"),
            vec![binding.value]
        );
        let actions = info
            .assertions
            .iter()
            .find(|a| a.label.starts_with("c2pa.actions"))
            .unwrap();
        let v: serde_json::Value = serde_json::from_str(&actions.value).unwrap();
        let names: Vec<_> = v["actions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a["action"].as_str().unwrap().to_string())
            .collect();
        assert_eq!(names, ["c2pa.opened", "c2pa.published", WATERMARKED_ACTION]);
    }

    #[test]
    fn no_binding_means_no_watermark_claim() {
        let (info, _) = sign_with_binding(None);
        assert!(info
            .assertions
            .iter()
            .all(|a| !a.label.starts_with("c2pa.soft-binding")));
        let actions = info
            .assertions
            .iter()
            .find(|a| a.label.starts_with("c2pa.actions"))
            .unwrap();
        assert!(!actions.value.contains(WATERMARKED_ACTION));
    }

    fn signed_how(how: HowMade) -> ManifestInfo {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("in.jpg");
        let img =
            image::RgbImage::from_fn(64, 48, |x, y| image::Rgb([x as u8 * 3, y as u8 * 5, 90]));
        img.save(&src).unwrap();
        let out = dir.path().join("out.jpg");
        let (cert, key) = ensure_certificate(dir.path()).unwrap();
        sign_file_how(
            &src,
            &out,
            "Influx Press",
            Some("All Rights Reserved"),
            SignAction::Created,
            Some(&how),
            None,
            &cert,
            &key,
            None,
        )
        .unwrap()
    }

    #[test]
    fn a_new_install_does_not_sign_as_jura_labs() {
        let dir = tempfile::tempdir().unwrap();
        let info = sign_tiny(dir.path());
        assert_eq!(info.signed_by.as_deref(), Some("Jura Trace Local Signing"));
        assert_ne!(info.signed_by_issuer.as_deref(), Some("Jura Labs CIC"));
        assert_eq!(signing_organisation(dir.path()), None);
        assert_eq!(
            signing_cert_display_name(dir.path()).unwrap(),
            "Jura Trace Local Signing"
        );
    }

    #[test]
    fn setting_the_organisation_issues_a_certificate_that_names_it() {
        let dir = tempfile::tempdir().unwrap();
        let before = signing_cert_fingerprint_hex(dir.path()).unwrap();
        set_signing_organisation(dir.path(), Some("  Northfield   Community Archive ")).unwrap();
        assert_eq!(
            signing_organisation(dir.path()).as_deref(),
            Some("Northfield Community Archive")
        );
        let after = signing_cert_fingerprint_hex(dir.path()).unwrap();
        assert_ne!(before, after, "a new certificate is issued");
        let info = sign_tiny(dir.path());
        assert_eq!(
            info.signed_by.as_deref(),
            Some("Northfield Community Archive")
        );
        assert_eq!(
            signing_cert_display_name(dir.path()).unwrap(),
            "Northfield Community Archive"
        );
        // The old certificate and key are kept, not deleted.
        let retired = dir.path().join("certs").join("retired");
        let kept: Vec<_> = std::fs::read_dir(&retired).unwrap().collect();
        assert_eq!(kept.len(), 1);
        let slot = kept[0].as_ref().unwrap().path();
        assert!(slot.join("jura_cert.pem").exists());
        assert!(slot.join("jura_key.pem").exists());

        set_signing_organisation(dir.path(), None).unwrap();
        assert_eq!(signing_organisation(dir.path()), None);
        assert_eq!(
            sign_tiny(dir.path()).signed_by.as_deref(),
            Some("Jura Trace Local Signing")
        );
    }

    #[test]
    fn organisation_names_are_checked() {
        assert!(clean_organisation_name("   ").is_err());
        assert!(clean_organisation_name(&"x".repeat(65)).is_err());
        assert_eq!(clean_organisation_name("A\tB\u{7}").unwrap(), "AB");
        assert_eq!(
            clean_organisation_name("Café Ølstue").unwrap(),
            "Café Ølstue"
        );
        let dir = tempfile::tempdir().unwrap();
        assert!(set_signing_organisation(dir.path(), Some("")).is_err());
    }

    fn created_action(info: &ManifestInfo) -> serde_json::Value {
        let a = info
            .assertions
            .iter()
            .find(|a| a.label.starts_with("c2pa.actions"))
            .expect("actions assertion");
        let v: serde_json::Value = serde_json::from_str(&a.value).unwrap();
        v["actions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["action"] == "c2pa.created")
            .cloned()
            .expect("created action")
    }

    #[test]
    fn how_made_writes_the_chosen_source_type_and_model() {
        let cases = [
            (SourceKind::Capture, Some("digitalCapture"), None),
            (SourceKind::DigitalCreation, Some("digitalCreation"), None),
            (
                SourceKind::AiAssisted,
                Some("compositeWithTrainedAlgorithmicMedia"),
                Some("Adobe Firefly"),
            ),
            (
                SourceKind::AiGenerated,
                Some("trainedAlgorithmicMedia"),
                Some("Midjourney v7"),
            ),
        ];
        for (kind, term, model) in cases {
            let info = signed_how(HowMade::new(kind, model.or(Some("ignored for non-AI"))));
            let act = created_action(&info);
            match term {
                Some(t) => assert_eq!(
                    act["digitalSourceType"],
                    format!("{IPTC_DST}{t}"),
                    "{kind:?}"
                ),
                None => assert!(act.get("digitalSourceType").is_none(), "{kind:?}"),
            }
            match model {
                Some(m) => assert_eq!(act["softwareAgent"]["name"], m, "{kind:?}"),
                None => assert_eq!(act["softwareAgent"]["name"], "Jura Trace", "{kind:?}"),
            }
        }
    }

    #[test]
    fn how_made_is_read_back_as_declared() {
        let ai = signed_how(HowMade::new(SourceKind::AiGenerated, Some("Adobe Firefly")));
        assert!(detect_ai_from_assertions(&ai.assertions).is_some());
        // With AI help plus a named tool: composite only, not fully AI.
        let assisted = signed_how(HowMade::new(SourceKind::AiAssisted, Some("Adobe Firefly")));
        assert!(detect_ai_from_assertions(&assisted.assertions).is_none());
        assert!(detect_composite_ai_from_assertions(&assisted.assertions).is_some());
        let camera = signed_how(HowMade::new(SourceKind::Capture, None));
        assert!(detect_ai_from_assertions(&camera.assertions).is_none());
        assert!(detect_composite_ai_from_assertions(&camera.assertions).is_none());
    }

    #[test]
    fn the_training_permission_uses_the_cawg_label() {
        let info = signed_how(HowMade::new(SourceKind::Capture, None));
        let tm = info
            .assertions
            .iter()
            .find(|a| a.label.starts_with("cawg.training-mining"))
            .expect("cawg.training-mining assertion");
        let v: serde_json::Value = serde_json::from_str(&tm.value).unwrap();
        assert_eq!(
            v["entries"]["cawg.ai_generative_training"]["use"],
            "notAllowed"
        );
        assert!(!info
            .assertions
            .iter()
            .any(|a| a.label.starts_with("c2pa.training-mining")));
    }

    #[test]
    fn model_names_are_trimmed_capped_and_only_kept_for_ai() {
        let long = "x".repeat(200);
        let h = HowMade::new(SourceKind::AiGenerated, Some(&long));
        assert_eq!(
            h.model_to_write().unwrap().chars().count(),
            MODEL_NAME_MAX_CHARS
        );
        let h = HowMade::new(SourceKind::AiAssisted, Some("  Gemini\n 2.5  "));
        assert_eq!(h.model_to_write().as_deref(), Some("Gemini 2.5"));
        assert_eq!(
            HowMade::new(SourceKind::AiAssisted, Some("   ")).model_to_write(),
            None
        );
        assert_eq!(
            HowMade::new(SourceKind::Capture, Some("Firefly")).model_to_write(),
            None
        );
    }

    #[test]
    fn detect_ai_from_assertions_empty_slice() {
        assert!(
            detect_ai_from_assertions(&[]).is_none(),
            "Empty assertions should return None"
        );
    }

    // ---- ManifestChain walk: the AI signal can live in an ingredient ----
    //
    // Regression case: Google Gemini-generated image opened in a downstream
    // tool (news-graphic overlay generator) produces a 3-manifest chain. The
    // active manifest declares only c2pa.opened + c2pa.edited (visible
    // chyron added) + c2pa.converted; the trainedAlgorithmicMedia signal
    // lives in the DEEPEST ingredient. Before the 2026-05-21 fix the verify
    // pipeline only ran detect_ai_from_assertions on the active manifest
    // and silently missed Gemini outputs that had been re-edited.
    //
    // These tests exercise the iterator pattern the pipeline now uses:
    //   std::iter::once(&chain.active).chain(chain.ingredients.iter())
    fn empty_manifest(label: &str) -> ManifestInfo {
        ManifestInfo {
            title: Some(label.to_string()),
            format: None,
            claim_generator: None,
            assertions: vec![],
            is_valid: true,
            valid_at_signing: false,
            unsigned_bytes: None,
            trust_source: None,
            signer_chain_pem: None,
            signed_by_this_install: false,
            signed_after_interim_freeze: false,
            certificate_expired: None,
            cert_not_before: None,
            cert_not_after: None,
            signed_at: None,
            signed_by: None,
            signed_by_issuer: None,
            validation_checks: vec![],
            verification_mode: None,
            thumbnail_base64: None,
            thumbnail_mime: None,
            app_or_device: None,
            content_summary: None,
            is_update_manifest: false,
            redactions: vec![],
            cawg_identity: None,
        }
    }

    fn ai_assertion() -> AssertionInfo {
        AssertionInfo {
            label: "c2pa.actions.v2".to_string(),
            value: r#"{"actions":[{"action":"c2pa.created","digitalSourceType":"http://cv.iptc.org/newscodes/digitalsourcetype/trainedAlgorithmicMedia","description":"Created by Google Generative AI."}]}"#.to_string(),
        }
    }

    #[test]
    fn chain_walk_finds_ai_signal_in_deepest_ingredient() {
        // Active manifest is clean (only edit actions); AI signal in deepest ingredient.
        let active = empty_manifest("active (chyron overlay)");
        let mut mid = empty_manifest("middle (Google edit)");
        mid.assertions.push(AssertionInfo {
            label: "c2pa.actions.v2".to_string(),
            value:
                r#"{"actions":[{"action":"c2pa.edited","description":"Added visible watermark"}]}"#
                    .to_string(),
        });
        let mut deepest = empty_manifest("deepest (Gemini generation)");
        deepest.assertions.push(ai_assertion());

        let chain = ManifestChain {
            active,
            ingredients: vec![mid, deepest],
            manifest_count: 3,
        };

        // Same iterator pattern used in lib.rs verify_content_inner.
        let result = std::iter::once(&chain.active)
            .chain(chain.ingredients.iter())
            .find_map(|m| detect_ai_from_assertions(&m.assertions));

        assert!(
            result.is_some(),
            "Chain walk should surface AI signal from ingredient even when active manifest is clean"
        );
    }

    #[test]
    fn chain_walk_returns_none_for_clean_chain() {
        let chain = ManifestChain {
            active: empty_manifest("active"),
            ingredients: vec![empty_manifest("ingredient")],
            manifest_count: 2,
        };
        let result = std::iter::once(&chain.active)
            .chain(chain.ingredients.iter())
            .find_map(|m| detect_ai_from_assertions(&m.assertions));
        assert!(result.is_none(), "Clean chain should return no AI signal");
    }

    #[test]
    fn chain_walk_active_signal_wins_over_ingredient() {
        // Active has AI, ingredient also has AI. First match (active) wins.
        let mut active = empty_manifest("active");
        active.assertions.push(ai_assertion());
        let mut ing = empty_manifest("ingredient");
        ing.assertions.push(ai_assertion());

        let chain = ManifestChain {
            active,
            ingredients: vec![ing],
            manifest_count: 2,
        };
        let result = std::iter::once(&chain.active)
            .chain(chain.ingredients.iter())
            .find_map(|m| detect_ai_from_assertions(&m.assertions));
        assert!(
            result.is_some(),
            "Chain walk should detect AI in either position"
        );
    }

    // ---- extract_thumbnail_from_assertions tests ----

    #[test]
    fn thumbnail_extracted_from_claim_jpeg_label_with_inline_data() {
        let assertions = serde_json::json!([
            {
                "label": "c2pa.thumbnail.claim.jpeg",
                "data": "/9j/4AAQ"  // fake base64 snippet
            }
        ]);
        let (b64, mime) = extract_thumbnail_from_assertions(&assertions);
        assert_eq!(b64.as_deref(), Some("/9j/4AAQ"));
        assert_eq!(mime.as_deref(), Some("image/jpeg"));
    }

    #[test]
    fn thumbnail_extracted_from_claim_png_label_with_object_data_field() {
        let assertions = serde_json::json!([
            {
                "label": "c2pa.thumbnail.claim.png",
                "data": {
                    "data": "iVBORw0KGgo=",
                    "format": "image/png"
                }
            }
        ]);
        let (b64, mime) = extract_thumbnail_from_assertions(&assertions);
        assert_eq!(b64.as_deref(), Some("iVBORw0KGgo="));
        assert_eq!(mime.as_deref(), Some("image/png"));
    }

    #[test]
    fn thumbnail_resource_reference_returns_mime_only() {
        // When data has an identifier but no inline bytes, we return the MIME but no base64.
        let assertions = serde_json::json!([
            {
                "label": "c2pa.thumbnail.claim.jpeg",
                "data": {
                    "identifier": "self#jumbf=…/c2pa.thumbnail.claim.jpeg",
                    "format": "image/jpeg"
                }
            }
        ]);
        let (b64, mime) = extract_thumbnail_from_assertions(&assertions);
        assert!(
            b64.is_none(),
            "resource-ref thumbnail should not return base64"
        );
        assert_eq!(mime.as_deref(), Some("image/jpeg"));
    }

    #[test]
    fn thumbnail_skips_non_thumbnail_assertions() {
        let assertions = serde_json::json!([
            { "label": "c2pa.actions", "data": { "actions": [] } },
            { "label": "c2pa.rights", "data": "AAAA" }
        ]);
        let (b64, mime) = extract_thumbnail_from_assertions(&assertions);
        assert!(b64.is_none());
        assert!(mime.is_none());
    }

    #[test]
    fn thumbnail_ingredient_label_also_matched() {
        let assertions = serde_json::json!([
            { "label": "c2pa.thumbnail.ingredient.jpeg", "data": "ABCD" }
        ]);
        let (b64, mime) = extract_thumbnail_from_assertions(&assertions);
        assert_eq!(b64.as_deref(), Some("ABCD"));
        assert_eq!(mime.as_deref(), Some("image/jpeg"));
    }

    // ---- derive_app_or_device tests ----

    #[test]
    fn app_or_device_prefers_claim_generator_info_name() {
        let manifest = serde_json::json!({
            "claim_generator_info": [{ "name": "Google Photos" }],
            "signature_info": { "common_name": "Pixel Camera" },
            "claim_generator": "Google/C2PA-SDK/1.0"
        });
        assert_eq!(
            derive_app_or_device(&manifest).as_deref(),
            Some("Google Photos")
        );
    }

    #[test]
    fn app_or_device_falls_back_to_signature_common_name() {
        let manifest = serde_json::json!({
            "signature_info": { "common_name": "Pixel Camera" },
            "claim_generator": "Google/C2PA-SDK/1.0"
        });
        assert_eq!(
            derive_app_or_device(&manifest).as_deref(),
            Some("Pixel Camera")
        );
    }

    #[test]
    fn app_or_device_strips_version_from_claim_generator() {
        let manifest = serde_json::json!({
            "claim_generator": "Jura Trace/0.9.0"
        });
        assert_eq!(
            derive_app_or_device(&manifest).as_deref(),
            Some("Jura Trace")
        );
    }

    #[test]
    fn app_or_device_returns_none_when_no_fields() {
        let manifest = serde_json::json!({});
        assert!(derive_app_or_device(&manifest).is_none());
    }

    // ---- build_content_summary tests ----

    #[test]
    fn content_summary_computational_capture_with_tool_name() {
        let manifest = serde_json::json!({
            "claim_generator_info": [{ "name": "Pixel Camera" }],
            "assertions": [{
                "label": "c2pa.actions",
                "data": {
                    "actions": [{
                        "action": "c2pa.created",
                        "digitalSourceType": "http://cv.iptc.org/newscodes/digitalsourcetype/computationalCapture"
                    }]
                }
            }]
        });
        let summary = build_content_summary(&manifest);
        assert!(summary.is_some());
        let s = summary.unwrap();
        assert!(
            s.contains("computational"),
            "summary should mention computational photography"
        );
        assert!(s.contains("Pixel Camera"), "summary should name the tool");
        assert!(s.starts_with("The signer says"), "{s}");
    }

    #[test]
    fn content_summary_ai_generation_detected() {
        let manifest = serde_json::json!({
            "assertions": [{
                "label": "c2pa.actions",
                "data": {
                    "actions": [{
                        "action": "c2pa.created",
                        "digitalSourceType": "http://cv.iptc.org/newscodes/digitalsourcetype/trainedAlgorithmicMedia"
                    }]
                }
            }]
        });
        let summary = build_content_summary(&manifest);
        assert!(summary.is_some());
        assert!(summary.unwrap().to_lowercase().contains("ai"));
    }

    #[test]
    fn content_summary_composite_content_mentions_multiple_pieces() {
        let manifest = serde_json::json!({
            "assertions": [{
                "label": "c2pa.actions",
                "data": { "actions": [{ "action": "c2pa.edited" }] }
            }],
            "ingredients": [
                { "title": "A.jpg" },
                { "title": "B.jpg" }
            ]
        });
        let summary = build_content_summary(&manifest);
        assert!(summary.is_some());
        let s = summary.unwrap();
        assert!(
            s.to_lowercase().contains("multiple") || s.to_lowercase().contains("combines"),
            "summary should mention multiple/combines: {s}"
        );
    }

    #[test]
    fn content_summary_jura_trace_created_and_signed() {
        let manifest = serde_json::json!({
            "claim_generator_info": [{ "name": "Jura Trace" }],
            "assertions": [{
                "label": "c2pa.actions",
                "data": {
                    "actions": [{ "action": "c2pa.created" }]
                }
            }]
        });
        let summary = build_content_summary(&manifest);
        assert_eq!(
            summary.as_deref(),
            Some("The signer says this was created with Jura Trace.")
        );
    }

    /// Provenance review A3: other signers' claims are attributed, never
    /// stated as fact, and a camera claim never names the signing tool.
    #[test]
    fn content_summary_attributes_every_claim_to_the_signer() {
        let capture = serde_json::json!({
            "claim_generator_info": [{ "name": "Example Newsroom" }],
            "assertions": [{
                "label": "c2pa.actions",
                "data": { "actions": [{
                    "action": "c2pa.created",
                    "digitalSourceType": "http://cv.iptc.org/newscodes/digitalsourcetype/digitalCapture"
                }] }
            }]
        });
        assert_eq!(
            build_content_summary(&capture).as_deref(),
            Some("The signer says this was made with a camera or scanner, without AI.")
        );

        let composite_ai = serde_json::json!({
            "assertions": [{
                "label": "c2pa.actions",
                "data": { "actions": [{
                    "action": "c2pa.edited",
                    "digitalSourceType": "http://cv.iptc.org/newscodes/digitalsourcetype/trainedAlgorithmicMedia"
                }] }
            }],
            "ingredients": [{ "title": "A.jpg" }, { "title": "B.jpg" }]
        });
        assert_eq!(
            build_content_summary(&composite_ai).as_deref(),
            Some(
                "The signer says this combines several pieces of content, and at least one \
                 part was made or changed with an AI tool."
            )
        );

        let edited = serde_json::json!({
            "claim_generator_info": [{ "name": "Photo Editor" }],
            "assertions": [{
                "label": "c2pa.actions",
                "data": { "actions": [{ "action": "c2pa.edited" }] }
            }]
        });
        assert_eq!(
            build_content_summary(&edited).as_deref(),
            Some("The signer says this was opened and edited in Photo Editor.")
        );
    }

    #[test]
    fn content_summary_none_when_no_actions() {
        let manifest = serde_json::json!({
            "assertions": [
                { "label": "c2pa.rights", "data": { "rights": "All Rights Reserved" } }
            ]
        });
        // No actions assertion — should return None.
        let summary = build_content_summary(&manifest);
        assert!(
            summary.is_none(),
            "no actions assertion should yield None summary, got: {summary:?}"
        );
    }

    #[test]
    fn read_manifest_missing_file_returns_error() {
        let result = read_manifest(Path::new("/nonexistent/file.jpg"), false);
        assert!(result.is_err());
    }

    /// BL-CLAIM-004 option 3: a Standard-mode user who answered "no
    /// timestamp" gets a valid seal with no signing time, and nothing is sent
    /// to a TSA. `None` must reach the signer; if it did not, c2pa would
    /// request a timestamp and `signed_at` would be set.
    #[test]
    fn sign_without_timestamp_is_valid_and_carries_no_signing_time() {
        let tmp = tempfile::tempdir().expect("create tempdir");
        let data_dir = tmp.path().join("data");
        let (cert, key) = ensure_certificate(&data_dir).expect("ensure_certificate");
        let source_path = tmp.path().join("untimestamped.png");
        image::RgbImage::new(32, 32)
            .save(&source_path)
            .expect("save PNG");
        let output_path = signed_output_path(&source_path);

        let signed = sign_file(
            &source_path,
            &output_path,
            "Test User",
            None,
            SignAction::Created,
            &cert,
            &key,
            None,
        )
        .expect("signing without a TSA must succeed");
        assert!(
            signed.signed_at.is_none(),
            "no TSA, so no signing time: {:?}",
            signed.signed_at
        );

        let read = read_manifest(&output_path, false)
            .expect("read back")
            .expect("manifest present");
        assert!(
            read.is_valid,
            "an untimestamped seal must still validate: {:?}",
            read.validation_checks
        );
        assert!(
            read.signed_at.is_none(),
            "read-back signing time: {:?}",
            read.signed_at
        );
    }

    /// A JPEG with an EXIF block that carries GPS and a body serial.
    fn jpeg_with_gps_and_serial(path: &Path) {
        let mut jpg = Vec::new();
        image::RgbImage::from_pixel(32, 32, image::Rgb([90, 120, 150]))
            .write_to(
                &mut std::io::Cursor::new(&mut jpg),
                image::ImageFormat::Jpeg,
            )
            .expect("encode JPEG");
        let mut app1 = b"Exif\0\0".to_vec();
        app1.extend_from_slice(&crate::sign_privacy::tests::sample_tiff());
        let mut out = jpg[..2].to_vec();
        out.extend_from_slice(&[0xFF, 0xE1]);
        out.extend_from_slice(&((app1.len() + 2) as u16).to_be_bytes());
        out.extend_from_slice(&app1);
        out.extend_from_slice(&jpg[2..]);
        std::fs::write(path, out).expect("write JPEG");
    }

    fn exif_has(path: &Path, tag: ::exif::Tag) -> bool {
        let file = std::fs::File::open(path).expect("open");
        let exif = ::exif::Reader::new()
            .read_from_container(&mut std::io::BufReader::new(file))
            .expect("EXIF present");
        exif.get_field(tag, ::exif::In::PRIMARY)
            .map(|f| match &f.value {
                ::exif::Value::Ascii(v) => v.iter().any(|s| s.iter().any(|&c| c != 0)),
                ::exif::Value::Rational(v) => v.iter().any(|r| r.num != 0),
                _ => true,
            })
            .unwrap_or(false)
    }

    /// W48-17 (Paul, 7 Dec 2026): by default the signed copy keeps GPS and
    /// the camera serial; with the choice made, they are blanked, the
    /// credential records it and still validates, and the original is
    /// unchanged.
    #[test]
    fn signed_copy_keeps_or_leaves_out_location_and_serial() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let data_dir = tmp.path().join("data");
        let (cert, key) = ensure_certificate(&data_dir).expect("cert");
        let source = tmp.path().join("field.jpg");
        jpeg_with_gps_and_serial(&source);
        let original = std::fs::read(&source).unwrap();
        assert!(exif_has(&source, ::exif::Tag::GPSLatitude));
        assert!(exif_has(&source, ::exif::Tag::BodySerialNumber));
        let how = HowMade::new(SourceKind::Capture, None);

        let kept = tmp.path().join("kept.jpg");
        let info = sign_file_how_with(
            &source,
            &kept,
            "T",
            None,
            SignAction::Created,
            Some(&how),
            None,
            &cert,
            &key,
            None,
            false,
        )
        .expect("sign, keeping");
        assert!(
            exif_has(&kept, ::exif::Tag::GPSLatitude),
            "default keeps GPS"
        );
        assert!(
            exif_has(&kept, ::exif::Tag::BodySerialNumber),
            "default keeps serial"
        );
        let actions = info
            .assertions
            .iter()
            .find(|a| a.label.starts_with("c2pa.actions"))
            .unwrap();
        assert!(!actions.value.contains(METADATA_REMOVED_ACTION));

        let cleaned = tmp.path().join("cleaned.jpg");
        let info = sign_file_how_with(
            &source,
            &cleaned,
            "T",
            None,
            SignAction::Created,
            Some(&how),
            None,
            &cert,
            &key,
            None,
            true,
        )
        .expect("sign, leaving out");
        assert!(
            !exif_has(&cleaned, ::exif::Tag::GPSLatitude),
            "GPS left out"
        );
        assert!(
            !exif_has(&cleaned, ::exif::Tag::BodySerialNumber),
            "serial left out"
        );
        assert!(exif_has(&cleaned, ::exif::Tag::Make), "camera make kept");
        assert!(info.is_valid, "{:?}", info.validation_checks);
        assert_eq!(
            info.title.as_deref(),
            Some("field.jpg"),
            "temporary name not leaked"
        );
        let actions = info
            .assertions
            .iter()
            .find(|a| a.label.starts_with("c2pa.actions"))
            .unwrap();
        assert!(
            actions.value.contains(METADATA_REMOVED_ACTION),
            "{}",
            actions.value
        );
        let read = read_manifest(&cleaned, false).unwrap().unwrap();
        assert!(read.is_valid, "{:?}", read.validation_checks);
        assert_eq!(
            std::fs::read(&source).unwrap(),
            original,
            "original unchanged"
        );

        // Published, over the cleaned copy's own credential: still valid.
        let republished = tmp.path().join("republished.jpg");
        let info = sign_file_how_with(
            &cleaned,
            &republished,
            "T",
            None,
            SignAction::Published,
            None,
            None,
            &cert,
            &key,
            None,
            true,
        )
        .expect("publish");
        assert!(info.is_valid, "{:?}", info.validation_checks);
    }

    /// Integration test: generate certificates, create a test PNG, sign it, read back the manifest.
    #[test]
    fn sign_and_read_back_png_integration() {
        let tmp = tempfile::tempdir().expect("create tempdir");
        let data_dir = tmp.path().join("data");

        // Step 1: Generate certificates
        let (cert, key) = ensure_certificate(&data_dir).expect("ensure_certificate should succeed");

        // Verify cert + key are non-empty PEM
        let cert_str = std::str::from_utf8(&cert).expect("cert should be UTF-8");
        let key_str = std::str::from_utf8(&key).expect("key should be UTF-8");
        assert!(
            cert_str.contains("BEGIN CERTIFICATE"),
            "cert PEM should contain BEGIN CERTIFICATE"
        );
        assert!(
            key_str.contains("BEGIN PRIVATE KEY"),
            "key PEM should contain BEGIN PRIVATE KEY"
        );
        // Chain should have two certs (EE + CA)
        assert_eq!(
            cert_str.matches("BEGIN CERTIFICATE").count(),
            2,
            "chain should contain exactly 2 certificates"
        );

        // Step 2: Create a minimal test PNG using the image crate
        let source_path = tmp.path().join("test_image.png");
        let img = image::RgbImage::new(64, 64);
        img.save(&source_path).expect("save test PNG");

        let output_path = signed_output_path(&source_path);

        // Step 3: Sign the file
        let manifest_info = sign_file(
            &source_path,
            &output_path,
            "Test User",
            Some("CC BY 4.0"),
            SignAction::Created,
            &cert,
            &key,
            Some(TSA_URL),
        );

        match &manifest_info {
            Ok(info) => {
                eprintln!("[TEST] sign_file succeeded:");
                eprintln!("  title: {:?}", info.title);
                eprintln!("  format: {:?}", info.format);
                eprintln!("  claim_generator: {:?}", info.claim_generator);
                eprintln!("  is_valid: {}", info.is_valid);
                eprintln!("  assertions: {}", info.assertions.len());
                for a in &info.assertions {
                    eprintln!("    - {} = {}", a.label, &a.value[..a.value.len().min(100)]);
                }

                // Also print raw validation status
                let reader = ::c2pa::Reader::from_context(trust_context().expect("context"))
                    .with_file(&output_path)
                    .expect("reader");
                if let Some(statuses) = reader.validation_status() {
                    eprintln!("  validation_status ({} issues):", statuses.len());
                    for s in statuses {
                        eprintln!(
                            "    - code={} url={:?} explanation={:?}",
                            s.code(),
                            s.url(),
                            s.explanation()
                        );
                    }
                } else {
                    eprintln!("  validation_status: None (all good)");
                }

                assert_eq!(info.title.as_deref(), Some("test_image.png"));
                assert!(!info.assertions.is_empty(), "assertions should be present");

                // Self-signed certs will always get signingCredential.untrusted,
                // which is expected. The signing itself succeeded; the manifest
                // is structurally valid but the cert isn't in any trust store.
                // We check the output file exists and contains a manifest.
                assert!(output_path.exists(), "signed output file should exist");
            }
            Err(e) => {
                panic!("sign_file failed: {e}");
            }
        }

        // Step 4: Read manifest back from the signed output
        let readback = read_manifest(&output_path, false).expect("read_manifest should not error");
        assert!(readback.is_some(), "signed file should contain a manifest");
        let readback = readback.unwrap();
        assert!(readback.is_valid, "readback manifest should be valid");

        // Step 5 (JTV-119, updated 2026-05-22) — verify the digitalSourceType
        // signal is present. Generator-track audit item #6 moved this from
        // a standalone stds.iptc assertion into the c2pa.created action
        // (C2PA 2.x §18.10.4 canonical location). The assertion looks for
        // the field inside the first action of the c2pa.actions assertion.
        //
        // c2pa-rs auto-upgrades the assertion label to `c2pa.actions.v2`
        // when the assertion contains v2-only fields (digitalSourceType
        // per-action being one of them). Accept either form.
        let actions = readback
            .assertions
            .iter()
            .find(|a| a.label == "c2pa.actions" || a.label == "c2pa.actions.v2")
            .expect("c2pa.actions / c2pa.actions.v2 assertion must be present in signed manifest");
        let actions_parsed: serde_json::Value =
            serde_json::from_str(&actions.value).expect("c2pa.actions value must be valid JSON");
        let digital_source = actions_parsed
            .get("actions")
            .and_then(|a| a.get(0))
            .and_then(|a| a.get("digitalSourceType"))
            .and_then(|v| v.as_str())
            .unwrap_or("");
        assert_eq!(
            digital_source, "http://cv.iptc.org/newscodes/digitalsourcetype/digitalCapture",
            "digitalSourceType must positively assert digitalCapture on the action (JTV-119 + Generator-track audit item #6)"
        );

        // Bonus check: softwareAgent must be a ClaimGeneratorInfoMap object
        // (not a bare string). Generator-track audit item #5.
        let software_agent = actions_parsed
            .get("actions")
            .and_then(|a| a.get(0))
            .and_then(|a| a.get("softwareAgent"));
        assert!(
            software_agent.is_some() && software_agent.unwrap().is_object(),
            "softwareAgent must be a ClaimGeneratorInfoMap object per C2PA 2.x (Generator-track audit item #5), got: {software_agent:?}"
        );

        // Step 6 (JTV-120) — verify stds.schema-org.CreativeWork is present with
        // the canonical CC BY 4.0 URI (the test signs with Some("CC BY 4.0")).
        let schema_org = readback
            .assertions
            .iter()
            .find(|a| a.label == "stds.schema-org.CreativeWork")
            .expect(
                "stds.schema-org.CreativeWork assertion must be present for CC BY 4.0 (JTV-120)",
            );
        let schema_parsed: serde_json::Value =
            serde_json::from_str(&schema_org.value).expect("schema-org value must be valid JSON");
        let license_uri = schema_parsed
            .get("license")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        assert_eq!(
            license_uri, "https://creativecommons.org/licenses/by/4.0/",
            "schema-org CreativeWork.license must be the canonical CC BY 4.0 URI (JTV-120)"
        );
        let schema_type = schema_parsed
            .get("@type")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        assert_eq!(
            schema_type, "CreativeWork",
            "schema-org assertion @type must be CreativeWork (JTV-120)"
        );
    }

    /// Generator-track audit item #8 (2026-05-22): re-signing an already-signed
    /// file must attach the prior manifest as a `parentOf` ingredient, not
    /// silently overwrite it.
    ///
    /// Self-test: sign a fresh PNG, then sign the signed output again. The
    /// second manifest must declare the first as a parent ingredient,
    /// preserving the chain of provenance for journalist / institution
    /// re-publication workflows and for Generator-track interop tests.
    #[test]
    fn resigning_preserves_parent_provenance() {
        // Step 1: generate a self-signed cert pair (reused for both signs)
        let tmp = tempfile::tempdir().expect("create tempdir");
        let (cert, key) = ensure_certificate(tmp.path()).expect("ensure_certificate");

        // Step 2: build a minimal 32x32 RGBA PNG to sign
        let source = tmp.path().join("parent_test.png");
        write_test_png(&source, 32, 32);

        // Step 3: first sign (no prior manifest)
        let signed_once = tmp.path().join("parent_test-signed-1.png");
        sign_file(
            &source,
            &signed_once,
            "Alice (original photographer)",
            Some("CC BY 4.0"),
            SignAction::Created,
            &cert,
            &key,
            Some(TSA_URL),
        )
        .expect("first sign should succeed");

        // Step 4: second sign on the signed-once file (now has a manifest)
        let signed_twice = tmp.path().join("parent_test-signed-2.png");
        sign_file(
            &signed_once,
            &signed_twice,
            "Bob (re-publisher)",
            Some("CC BY-SA 4.0"),
            // Bob is publishing pre-existing content (Alice's signed
            // photograph). This is exactly the workflow Generator-track
            // audit item #9 added the action selector for: assert the
            // distinct semantic of c2pa.published with the upstream
            // creator preserved as a parentOf ingredient (audit item #8).
            SignAction::Published,
            &cert,
            &key,
            Some(TSA_URL),
        )
        .expect("second sign on already-signed file should succeed (was an Err pre-audit #8)");

        // Step 5: read back the chain and verify the parent is preserved
        let chain =
            read_manifest_chain(&signed_twice, false).expect("read_manifest_chain should not err");
        let chain = chain.expect("doubly-signed file must contain a manifest chain");

        // The active manifest is Bob's. There must be at least one ingredient,
        // and at least one ingredient must declare relationship=parentOf.
        assert!(
            !chain.ingredients.is_empty(),
            "re-signed file must carry at least one ingredient (Generator-track audit item #8)"
        );

        // The active manifest title should be Bob's signing event.
        // We don't assert on the parent ingredient's claim_generator string
        // (c2pa-rs sometimes embeds a normalised reference rather than a full
        // manifest copy); the structural presence of an ingredient is the
        // conformance signal that matters here.
        let parent_count = chain.ingredients.len();
        assert!(
            parent_count >= 1,
            "expected >=1 ingredient, got {parent_count} — re-signing failed to preserve provenance chain"
        );

        assert_eq!(
            action_verbs(&signed_twice),
            ["c2pa.opened", "c2pa.published"],
            "Published must open the parent before publishing it"
        );
        assert_no_action_failures(&signed_twice);
    }

    /// Published mode on a file with no manifest. There is no prior signer to
    /// point at, so the source file itself becomes the parent ingredient that
    /// `c2pa.opened` refers to. Before v1.2.0 this wrote `c2pa.published`
    /// alone, which C2PA 2.x does not allow as a first action.
    #[test]
    fn publishing_an_unsigned_file_opens_it_first() {
        let tmp = tempfile::tempdir().expect("create tempdir");
        let (cert, key) = ensure_certificate(tmp.path()).expect("ensure_certificate");
        let source = tmp.path().join("unsigned.png");
        write_test_png(&source, 32, 32);
        let signed = tmp.path().join("unsigned-published.png");

        sign_file(
            &source,
            &signed,
            "Bob (re-publisher)",
            Some("CC BY 4.0"),
            SignAction::Published,
            &cert,
            &key,
            None,
        )
        .expect("Published mode must sign a file that has no manifest");

        assert_eq!(action_verbs(&signed), ["c2pa.opened", "c2pa.published"]);
        assert_no_action_failures(&signed);
    }

    /// Created mode on a file that is already signed keeps `c2pa.created` as
    /// its only action and attaches the prior manifest as a `parentOf`
    /// ingredient. c2pa-rs 0.91 signs that and reads it back with no action
    /// failure, so it is left as it was. This pins that down: if a later
    /// c2pa-rs starts rejecting it, this test is where it shows.
    #[test]
    fn created_on_an_already_signed_file_still_validates() {
        let tmp = tempfile::tempdir().expect("create tempdir");
        let (cert, key) = ensure_certificate(tmp.path()).expect("ensure_certificate");
        let source = tmp.path().join("created.png");
        write_test_png(&source, 32, 32);
        let once = tmp.path().join("created-1.png");
        sign_file(
            &source,
            &once,
            "Alice",
            None,
            SignAction::Created,
            &cert,
            &key,
            None,
        )
        .expect("first sign");
        let twice = tmp.path().join("created-2.png");
        sign_file(
            &once,
            &twice,
            "Alice",
            None,
            SignAction::Created,
            &cert,
            &key,
            None,
        )
        .expect("Created mode must still sign an already-signed file");

        assert_eq!(action_verbs(&twice), ["c2pa.created"]);
        assert_no_action_failures(&twice);
    }

    /// A file signed by Published mode before v1.2.0 carries `c2pa.published`
    /// alone and reads as `assertion.action.malformed`. Re-signing it in
    /// Published mode is the remedy the changelog gives, so it must work:
    /// the new manifest must be conformant and keep the old one as its
    /// parent.
    #[test]
    fn republishing_a_pre_1_2_published_file_repairs_it() {
        let tmp = tempfile::tempdir().expect("create tempdir");
        let (cert, key) = ensure_certificate(tmp.path()).expect("ensure_certificate");
        let source = tmp.path().join("old.png");
        write_test_png(&source, 32, 32);

        // Sign it the pre-1.2 way: `c2pa.published` as the only action, and
        // verify-after-sign off, which is how c2pa-rs 0.90 behaved.
        let old_published = tmp.path().join("old-published.png");
        let mut settings = trust_settings().expect("trust settings").clone();
        settings.verify.verify_after_sign = false;
        let context = c2pa::Context::new()
            .with_settings(settings)
            .expect("context");
        let definition = serde_json::json!({
            "claim_generator_info": [{ "name": "Jura Trace", "version": "1.1.0" }],
            "title": "old.png",
            "assertions": [{
                "label": "c2pa.actions",
                "data": { "actions": [{ "action": "c2pa.published" }] }
            }]
        });
        let signer = c2pa::create_signer::from_keys(&cert, &key, c2pa::SigningAlg::Es256, None)
            .expect("signer");
        c2pa::Builder::from_context(context)
            .with_definition(definition.to_string())
            .expect("definition")
            .sign_file(&*signer, &source, &old_published)
            .expect("the pre-1.2 manifest signs with verify-after-sign off");
        let old = read_manifest(&old_published, false).unwrap().unwrap();
        assert!(
            old.validation_checks
                .iter()
                .any(|c| c.code == "assertion.action.malformed" && c.outcome == "fail"),
            "the pre-1.2 manifest should read as malformed"
        );

        let republished = tmp.path().join("republished.png");
        sign_file(
            &old_published,
            &republished,
            "Bob (re-publisher)",
            Some("CC BY 4.0"),
            SignAction::Published,
            &cert,
            &key,
            None,
        )
        .expect("re-signing a pre-1.2 Published file must succeed");

        assert_eq!(
            action_verbs(&republished),
            ["c2pa.opened", "c2pa.published"]
        );
        assert_no_action_failures(&republished);
        let chain = read_manifest_chain(&republished, false)
            .expect("read_manifest_chain")
            .expect("chain");
        assert!(
            !chain.ingredients.is_empty(),
            "the old manifest must be kept as the parent"
        );
        let fixed = read_manifest(&republished, false).unwrap().unwrap();
        assert!(fixed.is_valid, "the re-signed file must read as valid");
    }

    /// The action verbs of the active manifest, in order.
    fn action_verbs(path: &Path) -> Vec<String> {
        let manifest = read_manifest(path, false)
            .expect("read_manifest must not error")
            .expect("signed file must carry a manifest");
        let actions = manifest
            .assertions
            .iter()
            .find(|a| a.label.starts_with("c2pa.actions"))
            .expect("manifest must carry an actions assertion");
        let value: serde_json::Value =
            serde_json::from_str(&actions.value).expect("actions assertion is JSON");
        value["actions"]
            .as_array()
            .expect("actions array")
            .iter()
            .map(|a| a["action"].as_str().unwrap_or_default().to_string())
            .collect()
    }

    /// The signed file must not fail any action rule when read back. The test
    /// certificate is self-signed, so `signingCredential.untrusted` is expected
    /// and is not what this checks.
    fn assert_no_action_failures(path: &Path) {
        let manifest = read_manifest(path, false).unwrap().unwrap();
        let failures: Vec<_> = manifest
            .validation_checks
            .iter()
            .filter(|c| c.outcome == "fail" && c.code.starts_with("assertion."))
            .collect();
        assert!(failures.is_empty(), "action rule failures: {failures:?}");
    }

    /// Helper for the parent-provenance test: writes a minimal valid PNG
    /// via the `image` crate (already in dev-dependencies for the
    /// sign_and_read_back_png_integration test).
    fn write_test_png(path: &Path, w: u32, h: u32) {
        let img = image::RgbImage::new(w, h);
        img.save(path).expect("save test PNG");
    }

    /// Verify that ensure_certificate returns consistent results on second call (loads from disk).
    #[test]
    fn ensure_certificate_idempotent() {
        let tmp = tempfile::tempdir().expect("create tempdir");
        let data_dir = tmp.path().join("data");

        let (cert1, key1) = ensure_certificate(&data_dir).expect("first call");
        let (cert2, key2) = ensure_certificate(&data_dir).expect("second call");

        assert_eq!(cert1, cert2, "cert should be identical on second load");
        assert_eq!(key1, key2, "key should be identical on second load");
    }

    // ===== Conformant Signing Mode Tests =====

    /// Helper: generate a fresh Bedrock-style cert chain and write to tempdir,
    /// returning (cert_pem_path, key_pem_path) for use in import tests.
    fn generate_test_cert_chain(dir: &std::path::Path) -> (PathBuf, PathBuf) {
        let data_dir = dir.join("data");
        let (cert_bytes, key_bytes) = ensure_certificate(&data_dir).expect("ensure_certificate");

        // The Bedrock chain is EE + CA. For import tests we only need the cert
        // and key files on disk. Write them to a separate location (not the
        // data_dir/certs path) so that import_conformant_certificate can copy them.
        let cert_path = dir.join("test_cert.pem");
        let key_path = dir.join("test_key.pem");
        std::fs::write(&cert_path, &cert_bytes).expect("write test cert");
        std::fs::write(&key_path, &key_bytes).expect("write test key");
        (cert_path, key_path)
    }

    /// Happy path: import a valid cert chain, verify the returned metadata is sane.
    #[test]
    fn import_conformant_certificate_happy_path() {
        let tmp = tempfile::tempdir().expect("create tempdir");
        let (cert_path, key_path) = generate_test_cert_chain(tmp.path());
        let data_dir = tmp.path().join("import_data");

        let info = import_conformant_certificate(&cert_path, &key_path, &data_dir)
            .expect("import should succeed");

        assert!(
            !info.subject_cn.is_empty(),
            "subject_cn should be populated"
        );
        assert!(
            !info.fingerprint_sha256.is_empty(),
            "fingerprint_sha256 should be populated"
        );
        assert_eq!(info.signing_algorithm, "ECDSA-P256-SHA256");
        assert!(
            info.is_currently_valid,
            "freshly-generated cert should be currently valid"
        );
        assert!(!info.imported_at.is_empty(), "imported_at should be set");
        // Verify files were actually written to data_dir/certs/
        assert!(
            data_dir.join("certs").join("conformant_cert.pem").exists(),
            "conformant_cert.pem should exist in data_dir"
        );
        assert!(
            data_dir.join("certs").join("conformant_key.pem").exists(),
            "conformant_key.pem should exist in data_dir"
        );
    }

    /// Issuer CN extraction: the imported cert is a Bedrock-style chain
    /// where the end-entity cert's issuer is the per-install CA. The
    /// returned ConformantCertificateInfo.issuer_cn must name the CA,
    /// not the placeholder that earlier versions returned.
    #[test]
    fn import_conformant_certificate_populates_issuer_cn() {
        let tmp = tempfile::tempdir().expect("create tempdir");
        let (cert_path, key_path) = generate_test_cert_chain(tmp.path());
        let data_dir = tmp.path().join("import_data");

        let info = import_conformant_certificate(&cert_path, &key_path, &data_dir)
            .expect("import should succeed");

        // Bedrock ensure_certificate writes CA CN = "Jura Trace Local CA"
        // and EE CN = "Jura Trace Local Signing". The EE cert's issuer
        // (what this test asserts) is therefore the CA's subject.
        assert_eq!(
            info.issuer_cn, "Jura Trace Local CA",
            "issuer_cn must be extracted from the CA that signed the EE cert"
        );
        assert_eq!(
            info.subject_cn, "Jura Trace Local Signing",
            "subject_cn should name the EE cert"
        );
        assert_ne!(
            info.issuer_cn, info.subject_cn,
            "issuer and subject must differ on an EE cert (not a self-signed root)"
        );
    }

    /// get_conformant_certificate_info returns the same issuer CN on read-back.
    /// Confirms both code paths (import and get_info) use the same extractor.
    #[test]
    fn get_conformant_cert_info_returns_issuer_cn_on_readback() {
        let tmp = tempfile::tempdir().expect("create tempdir");
        let (cert_path, key_path) = generate_test_cert_chain(tmp.path());
        let data_dir = tmp.path().join("import_data");

        import_conformant_certificate(&cert_path, &key_path, &data_dir)
            .expect("import should succeed");

        let info = get_conformant_certificate_info(&data_dir)
            .expect("get_conformant_certificate_info should not error")
            .expect("info should be Some after import");

        assert_eq!(info.issuer_cn, "Jura Trace Local CA");
        assert_eq!(info.subject_cn, "Jura Trace Local Signing");
    }

    /// The signing_config.json is updated with the import timestamp.
    #[test]
    fn import_updates_signing_config() {
        let tmp = tempfile::tempdir().expect("create tempdir");
        let (cert_path, key_path) = generate_test_cert_chain(tmp.path());
        let data_dir = tmp.path().join("import_data");

        import_conformant_certificate(&cert_path, &key_path, &data_dir)
            .expect("import should succeed");

        let config_path = data_dir.join("certs").join("signing_config.json");
        assert!(
            config_path.exists(),
            "signing_config.json should be written"
        );
        let raw = std::fs::read_to_string(&config_path).unwrap();
        assert!(
            raw.contains("conformant_cert_imported_at"),
            "config should contain import timestamp"
        );
    }

    /// Mode persistence: Bedrock round-trip.
    #[test]
    fn signing_mode_bedrock_roundtrip() {
        let tmp = tempfile::tempdir().expect("create tempdir");
        let data_dir = tmp.path().join("data");

        // Default (no file) should be Bedrock.
        assert_eq!(
            get_active_signing_mode(&data_dir),
            SigningMode::Bedrock,
            "default mode should be Bedrock"
        );

        // Explicitly set to Bedrock (should be a no-op but must not error).
        set_active_signing_mode(&data_dir, SigningMode::Bedrock)
            .expect("setting Bedrock should succeed");
        assert_eq!(get_active_signing_mode(&data_dir), SigningMode::Bedrock);
    }

    /// Mode persistence: switch to Conformant after importing a cert, then round-trip.
    #[test]
    fn signing_mode_conformant_roundtrip() {
        let tmp = tempfile::tempdir().expect("create tempdir");
        let (cert_path, key_path) = generate_test_cert_chain(tmp.path());
        let data_dir = tmp.path().join("data");

        // Import first so the cert file exists.
        import_conformant_certificate(&cert_path, &key_path, &data_dir)
            .expect("import should succeed");

        // Now switch to Conformant.
        set_active_signing_mode(&data_dir, SigningMode::Conformant)
            .expect("setting Conformant mode should succeed after import");
        assert_eq!(get_active_signing_mode(&data_dir), SigningMode::Conformant);
    }

    /// Setting Conformant mode without a cert import returns an error.
    #[test]
    fn signing_mode_conformant_without_cert_errors() {
        let tmp = tempfile::tempdir().expect("create tempdir");
        let data_dir = tmp.path().join("data");

        let result = set_active_signing_mode(&data_dir, SigningMode::Conformant);
        assert!(
            result.is_err(),
            "setting Conformant without a cert should fail"
        );
        let err = result.unwrap_err();
        assert!(
            err.contains("no certificate"),
            "error message should mention missing certificate"
        );
    }

    /// clear_conformant_certificate reverts mode to Bedrock.
    #[test]
    fn clear_conformant_certificate_reverts_to_bedrock() {
        let tmp = tempfile::tempdir().expect("create tempdir");
        let (cert_path, key_path) = generate_test_cert_chain(tmp.path());
        let data_dir = tmp.path().join("data");

        import_conformant_certificate(&cert_path, &key_path, &data_dir).expect("import");
        set_active_signing_mode(&data_dir, SigningMode::Conformant).expect("set conformant");

        clear_conformant_certificate(&data_dir).expect("clear should succeed");

        assert_eq!(
            get_active_signing_mode(&data_dir),
            SigningMode::Bedrock,
            "mode should revert to Bedrock after clear"
        );
        assert!(
            !data_dir.join("certs").join("conformant_cert.pem").exists(),
            "conformant cert should be deleted"
        );
    }

    /// Validation failure: PEM file without a CERTIFICATE block.
    #[test]
    fn import_rejects_non_certificate_pem() {
        let tmp = tempfile::tempdir().expect("create tempdir");
        let data_dir = tmp.path().join("data");

        let bad_cert = tmp.path().join("bad.pem");
        std::fs::write(&bad_cert, b"not a pem file at all").unwrap();
        let good_key = tmp.path().join("key.pem");
        // Generate a real key so the key-file check doesn't trip first.
        let (_, key_bytes) = ensure_certificate(&data_dir.join("gen")).expect("ensure_certificate");
        std::fs::write(&good_key, &key_bytes).unwrap();

        let result = import_conformant_certificate(&bad_cert, &good_key, &data_dir);
        assert!(result.is_err(), "import of non-PEM cert should fail");
        let err = result.unwrap_err();
        assert!(
            err.to_lowercase().contains("certificate") || err.to_lowercase().contains("pem"),
            "error should mention the problem: {err}"
        );
    }

    /// Validation failure: key that does not match the certificate.
    #[test]
    fn import_rejects_key_mismatch() {
        let tmp = tempfile::tempdir().expect("create tempdir");
        let data_dir = tmp.path().join("data");

        // Generate two independent chains — use cert from one, key from the other.
        let (cert_a, _key_a) = generate_test_cert_chain(&tmp.path().join("chain_a"));
        let (_, key_b) = generate_test_cert_chain(&tmp.path().join("chain_b"));

        // Write the key from chain_b into a standalone file.
        let key_b_bytes = std::fs::read(&key_b).unwrap();
        // key_b is already the EE key of chain B; we need just the first key block.
        // (ensure_certificate returns the EE key only, so this is already a single key.)
        let mismatch_key = tmp.path().join("mismatch_key.pem");
        std::fs::write(&mismatch_key, &key_b_bytes).unwrap();

        let result = import_conformant_certificate(&cert_a, &mismatch_key, &data_dir);
        assert!(
            result.is_err(),
            "import with mismatched key should fail (key does not match cert)"
        );
    }

    /// get_conformant_certificate_info returns None when no cert has been imported.
    #[test]
    fn get_conformant_cert_info_none_when_absent() {
        let tmp = tempfile::tempdir().expect("create tempdir");
        let data_dir = tmp.path().join("data");

        let result = get_conformant_certificate_info(&data_dir).expect("should not error");
        assert!(
            result.is_none(),
            "should return None when no cert is imported"
        );
    }

    /// get_conformant_certificate_info returns Some after import.
    #[test]
    fn get_conformant_cert_info_some_after_import() {
        let tmp = tempfile::tempdir().expect("create tempdir");
        let (cert_path, key_path) = generate_test_cert_chain(tmp.path());
        let data_dir = tmp.path().join("data");

        import_conformant_certificate(&cert_path, &key_path, &data_dir)
            .expect("import should succeed");

        let result = get_conformant_certificate_info(&data_dir).expect("should not error");
        assert!(result.is_some(), "should return Some after import");
        let info = result.unwrap();
        assert_eq!(info.signing_algorithm, "ECDSA-P256-SHA256");
        assert!(info.is_currently_valid);
    }

    /// Bedrock signing via `sign_file_with_active_mode` works end-to-end.
    #[test]
    fn sign_file_with_active_mode_bedrock() {
        let tmp = tempfile::tempdir().expect("create tempdir");
        let data_dir = tmp.path().join("data");

        // Default mode is Bedrock — no setup needed.
        let source = tmp.path().join("input.png");
        let img = image::RgbImage::new(32, 32);
        img.save(&source).expect("save PNG");
        let output = signed_output_path(&source);

        let info = sign_file_with_active_mode(
            &source,
            &output,
            "Test Creator",
            Some("CC BY 4.0"),
            SignAction::Created,
            Some(&HowMade::new(SourceKind::Capture, None)),
            None,
            &data_dir,
            Some(TSA_URL),
            false,
        )
        .expect("Bedrock signing should succeed");

        assert_eq!(info.title.as_deref(), Some("input.png"));
        assert!(output.exists(), "signed output should exist");
    }

    /// Conformant signing via `sign_file_with_active_mode` works end-to-end.
    #[test]
    fn sign_file_with_active_mode_conformant() {
        let tmp = tempfile::tempdir().expect("create tempdir");
        let (cert_path, key_path) = generate_test_cert_chain(tmp.path());
        let data_dir = tmp.path().join("data");

        // Import and activate Conformant mode.
        import_conformant_certificate(&cert_path, &key_path, &data_dir).expect("import");
        set_active_signing_mode(&data_dir, SigningMode::Conformant).expect("set conformant");

        let source = tmp.path().join("input_conf.png");
        let img = image::RgbImage::new(32, 32);
        img.save(&source).expect("save PNG");
        let output = signed_output_path(&source);

        let info = sign_file_with_active_mode(
            &source,
            &output,
            "Test Creator",
            None,
            SignAction::Created,
            Some(&HowMade::new(SourceKind::Capture, None)),
            None,
            &data_dir,
            Some(TSA_URL),
            false,
        )
        .expect("Conformant signing should succeed");

        assert_eq!(info.title.as_deref(), Some("input_conf.png"));
        assert!(output.exists(), "signed output should exist");
        // Read back and verify
        let readback = read_manifest(&output, false).expect("read_manifest");
        assert!(readback.is_some(), "manifest should be present");
    }

    /// Concurrent read safety: reading config when the file is absent must not panic.
    #[test]
    fn signing_config_missing_file_returns_bedrock() {
        let tmp = tempfile::tempdir().expect("create tempdir");
        let data_dir = tmp.path().join("nonexistent_data_dir");

        // File does not exist — should return Bedrock silently.
        let mode = get_active_signing_mode(&data_dir);
        assert_eq!(
            mode,
            SigningMode::Bedrock,
            "missing config should default to Bedrock"
        );
    }

    // ===== ManifestChain / read_manifest_chain tests =====

    /// `extract_manifest_info` correctly extracts all fields from a synthetic
    /// manifest JSON object.
    #[test]
    fn extract_manifest_info_extracts_all_fields() {
        let manifest = serde_json::json!({
            "title": "photo.jpg",
            "format": "image/jpeg",
            "claim_generator": "Jura Trace/0.9.0",
            "assertions": [
                { "label": "c2pa.actions", "data": { "actions": [] } },
                { "label": "c2pa.rights",  "data": { "rights": "CC BY 4.0" } }
            ],
            "signature_info": {
                "time": "2026-01-01T00:00:00Z",
                "common_name": "Test Signer",
                "issuer": "Test CA"
            }
        });

        // Full-validation JSON with no failures — expect is_valid = true.
        let full_json = serde_json::json!({
            "validation_results": {
                "activeManifest": { "success": [], "failure": [] }
            }
        });

        let info = extract_manifest_info(&manifest, &full_json, true, None, Some("standard"));

        assert_eq!(info.title.as_deref(), Some("photo.jpg"));
        assert_eq!(info.format.as_deref(), Some("image/jpeg"));
        assert_eq!(info.claim_generator.as_deref(), Some("Jura Trace/0.9.0"));
        assert_eq!(info.assertions.len(), 2);
        assert!(info.is_valid);
        assert!(!info.valid_at_signing);
        assert_eq!(info.signed_at.as_deref(), Some("2026-01-01T00:00:00Z"));
        assert_eq!(info.signed_by.as_deref(), Some("Test Signer"));
        assert_eq!(info.signed_by_issuer.as_deref(), Some("Test CA"));
    }

    /// `extract_manifest_info` falls back to `claim_generator_info[0].name`
    /// when the top-level `claim_generator` field is absent (c2pa-rs v2 format).
    #[test]
    fn extract_manifest_info_claim_generator_fallback() {
        let manifest = serde_json::json!({
            "claim_generator_info": [{ "name": "FallbackTool/1.0", "version": "1.0" }],
            "assertions": []
        });
        let full_json = serde_json::json!({});

        let info = extract_manifest_info(&manifest, &full_json, false, None, None);
        assert_eq!(
            info.claim_generator.as_deref(),
            Some("FallbackTool/1.0"),
            "should fall back to claim_generator_info[0].name"
        );
    }

    /// `read_manifest_chain` on a non-existent file returns an error (not None).
    #[test]
    fn read_manifest_chain_missing_file_returns_error() {
        let result = read_manifest_chain(Path::new("/nonexistent/file.jpg"), false);
        assert!(result.is_err(), "missing file should return Err");
    }

    /// `read_manifest_chain` on a signed single-manifest file returns a chain
    /// with `manifest_count == 1` and an empty `ingredients` list.
    #[test]
    fn read_manifest_chain_single_manifest_no_ingredients() {
        let tmp = tempfile::tempdir().expect("create tempdir");
        let data_dir = tmp.path().join("data");

        let (cert, key) = ensure_certificate(&data_dir).expect("ensure_certificate");

        let source = tmp.path().join("input.png");
        let img = image::RgbImage::new(32, 32);
        img.save(&source).expect("save PNG");
        let output = signed_output_path(&source);

        sign_file(
            &source,
            &output,
            "Chain Test User",
            None,
            SignAction::Created,
            &cert,
            &key,
            Some(TSA_URL),
        )
        .expect("signing should succeed");

        let chain = read_manifest_chain(&output, false)
            .expect("read_manifest_chain should not error")
            .expect("signed file should contain a manifest");

        assert_eq!(
            chain.manifest_count, 1,
            "single-manifest file should have manifest_count == 1"
        );
        assert!(
            chain.ingredients.is_empty(),
            "single-manifest file should have no ingredient chain"
        );
        assert_eq!(
            chain.active.title.as_deref(),
            Some("input.png"),
            "active manifest title should match filename"
        );
    }

    /// `read_manifest` regression: still returns the same result after the
    /// refactor to use `extract_manifest_info` internally.
    #[test]
    fn read_manifest_regression_after_refactor() {
        let tmp = tempfile::tempdir().expect("create tempdir");
        let data_dir = tmp.path().join("data");

        let (cert, key) = ensure_certificate(&data_dir).expect("ensure_certificate");

        let source = tmp.path().join("regression.png");
        let img = image::RgbImage::new(16, 16);
        img.save(&source).expect("save PNG");
        let output = signed_output_path(&source);

        sign_file(
            &source,
            &output,
            "Regression User",
            Some("CC BY 4.0"),
            SignAction::Created,
            &cert,
            &key,
            Some(TSA_URL),
        )
        .expect("signing should succeed");

        let manifest = read_manifest(&output, false)
            .expect("read_manifest should not error")
            .expect("signed file should have a manifest");

        assert_eq!(manifest.title.as_deref(), Some("regression.png"));
        assert!(manifest.is_valid, "manifest should be valid");
        assert!(
            !manifest.assertions.is_empty(),
            "manifest should have assertions"
        );
    }

    /// `derive_validity_from_delta` returns (true, false) when the delta has no failures.
    #[test]
    fn delta_validity_no_failures_is_valid() {
        let delta = serde_json::json!({ "success": [], "failure": [] });
        assert_eq!(derive_validity_from_delta(&delta), (true, false));
    }

    /// `derive_validity_from_delta` returns (false, false) for a hash-mismatch failure.
    #[test]
    fn delta_validity_hash_mismatch_is_invalid() {
        let delta = serde_json::json!({
            "success": [{ "code": "claimSignature.validated" }],
            "failure": [{ "code": "assertion.dataHash.mismatch" }]
        });
        assert_eq!(derive_validity_from_delta(&delta), (false, false));
    }

    /// Regression test for the Google Pixel Zoom Enhance "Content Credential
    /// unavailable or invalid" misreport (2026-04-26).
    ///
    /// Shape of the bug: c2pa-rs emits a single `ingredientDeltas[]` entry whose
    /// URI is keyed on the PARENT manifest's label + the parent's
    /// `c2pa.ingredient` assertion path — NOT the child manifest's label. The
    /// previous matcher searched for the child label inside the URI and never
    /// matched, falling through to a positional fallback that picked up the
    /// summary-only delta (`ingredient.manifest.validated` + cert-state
    /// failures). The L3 panel then rendered "Content Credential unavailable
    /// or invalid" because none of `claimSignature.validated`,
    /// `assertion.dataHash.match`, etc. were present.
    ///
    /// Fix: prefer the ingredient's own embedded `validation_results.activeManifest`
    /// block, which carries the full success-code set.
    #[test]
    fn pixel_zoom_enhance_uses_embedded_ingredient_validation() {
        let parent_label = "urn:c2pa:53649c45-9acd-3405-c4e8-419144ec9657";
        let child_label = "urn:c2pa:eecfbd16-c3ee-4ea0-4337-45682d534294";

        // The ingredient as it appears inside the active manifest's
        // `ingredients[]` — full success-code set inside its own
        // validation_results.activeManifest block.
        let ingredient = serde_json::json!({
            "active_manifest": child_label,
            "validation_results": {
                "activeManifest": {
                    "success": [
                        { "code": "timeStamp.validated" },
                        { "code": "timeStamp.trusted" },
                        { "code": "signingCredential.trusted" },
                        { "code": "claimSignature.insideValidity" },
                        { "code": "claimSignature.validated" },
                        { "code": "assertion.hashedURI.match" },
                        { "code": "assertion.hashedURI.match" },
                        { "code": "assertion.dataHash.match" }
                    ],
                    "informational": [],
                    "failure": []
                }
            }
        });

        // The top-level ingredient delta — keyed on PARENT's label, summary
        // only. This is the trap the old matcher fell into.
        let parent_keyed_delta = serde_json::json!({
            "ingredientAssertionURI": format!(
                "self#jumbf=/c2pa/{}/c2pa.assertions/c2pa.ingredient.v3",
                parent_label
            ),
            "validationDeltas": {
                "success": [{ "code": "ingredient.manifest.validated" }],
                "informational": [],
                "failure": [
                    { "code": "signingCredential.expired" },
                    { "code": "signingCredential.untrusted" }
                ]
            }
        });
        let deltas: Vec<&serde_json::Value> = vec![&parent_keyed_delta];

        let resolved = resolve_ingredient_validation_source(&ingredient, parent_label, &deltas, 0)
            .expect("should resolve to a validation source");

        let checks = extract_validation_checks_from_delta(resolved);
        let codes: Vec<&str> = checks.iter().map(|c| c.code.as_str()).collect();

        // The full success set must be present — this is what the Origin
        // tab's Validation Summary needs to render "Signature valid" +
        // "Data integrity confirmed" instead of the fail copy.
        assert!(
            codes.contains(&"claimSignature.validated"),
            "must include claimSignature.validated; got {codes:?}"
        );
        assert!(
            codes.contains(&"assertion.dataHash.match"),
            "must include assertion.dataHash.match; got {codes:?}"
        );
        assert!(
            codes.contains(&"timeStamp.validated"),
            "must include timeStamp.validated; got {codes:?}"
        );
        // The summary delta's bare `ingredient.manifest.validated` must NOT be
        // the only signal — the bug was rendering exactly that one code.
        assert!(
            !codes.contains(&"ingredient.manifest.validated"),
            "embedded source must override the parent-keyed summary delta; got {codes:?}"
        );
    }

    /// When the ingredient has no embedded `validation_results`, the resolver
    /// falls back to a top-level delta whose URI references the parent label.
    #[test]
    fn ingredient_delta_uri_match_uses_parent_label() {
        let parent_label = "urn:c2pa:abc";
        let ingredient = serde_json::json!({ "active_manifest": "urn:c2pa:def" });
        let delta = serde_json::json!({
            "ingredientAssertionURI": format!(
                "self#jumbf=/c2pa/{}/c2pa.assertions/c2pa.ingredient",
                parent_label
            ),
            "validationDeltas": {
                "success": [{ "code": "claimSignature.validated" }],
                "failure": []
            }
        });
        let deltas = vec![&delta];

        let resolved = resolve_ingredient_validation_source(&ingredient, parent_label, &deltas, 0)
            .expect("uri-matched delta should resolve");
        assert_eq!(
            resolved
                .get("success")
                .and_then(|s| s.as_array())
                .map(|a| a.len()),
            Some(1)
        );
    }

    /// Positional fallback only kicks in when both embedded and URI-match fail.
    #[test]
    fn ingredient_resolver_positional_last_resort() {
        let ingredient = serde_json::json!({ "active_manifest": "urn:c2pa:def" });
        let delta = serde_json::json!({
            "ingredientAssertionURI": "self#jumbf=/c2pa/wrong/c2pa.assertions/c2pa.ingredient",
            "validationDeltas": {
                "success": [{ "code": "ingredient.manifest.validated" }],
                "failure": []
            }
        });
        let deltas = vec![&delta];

        let resolved = resolve_ingredient_validation_source(
            &ingredient,
            "urn:c2pa:does-not-match",
            &deltas,
            0,
        )
        .expect("positional fallback should resolve");
        assert!(resolved.get("success").is_some());
    }

    /// `extract_validation_checks_from_delta` extracts checks from all outcome arrays.
    #[test]
    fn delta_checks_extracted_from_all_outcomes() {
        let delta = serde_json::json!({
            "success": [{ "code": "claimSignature.validated" }],
            "informational": [{ "code": "some.info", "explanation": "note" }],
            "failure": [{ "code": "assertion.dataHash.mismatch" }]
        });
        let checks = extract_validation_checks_from_delta(&delta);
        assert_eq!(checks.len(), 3);
        assert!(checks
            .iter()
            .any(|c| c.code == "claimSignature.validated" && c.outcome == "pass"));
        assert!(checks
            .iter()
            .any(|c| c.code == "some.info" && c.outcome == "info"));
        assert!(checks
            .iter()
            .any(|c| c.code == "assertion.dataHash.mismatch" && c.outcome == "fail"));
    }

    /// `extract_manifest_info` with `use_full_validation = true` and `Some("enhanced")`
    /// propagates the verification_mode to the result.
    #[test]
    fn extract_manifest_info_sets_verification_mode() {
        let manifest = serde_json::json!({ "assertions": [] });
        let full_json = serde_json::json!({
            "validation_results": { "activeManifest": { "success": [], "failure": [] } }
        });
        let info = extract_manifest_info(&manifest, &full_json, true, None, Some("enhanced"));
        assert_eq!(info.verification_mode.as_deref(), Some("enhanced"));

        let info2 = extract_manifest_info(&manifest, &full_json, false, None, None);
        assert_eq!(
            info2.verification_mode, None,
            "ingredient should have no mode"
        );
    }

    /// `verification_mode` serialises as `"verificationMode"` in camelCase JSON.
    #[test]
    fn verification_mode_serialises_as_camel_case() {
        let info = ManifestInfo {
            title: None,
            format: None,
            claim_generator: None,
            assertions: vec![],
            is_valid: true,
            valid_at_signing: false,
            unsigned_bytes: None,
            trust_source: None,
            signer_chain_pem: None,
            signed_by_this_install: false,
            signed_after_interim_freeze: false,
            certificate_expired: None,
            cert_not_before: None,
            cert_not_after: None,
            signed_at: None,
            signed_by: None,
            signed_by_issuer: None,
            validation_checks: vec![],
            verification_mode: Some("enhanced".to_string()),
            thumbnail_base64: None,
            thumbnail_mime: None,
            app_or_device: None,
            content_summary: None,
            is_update_manifest: false,
            redactions: vec![],
            cawg_identity: None,
        };
        let json = serde_json::to_string(&info).unwrap();
        assert!(
            json.contains("\"verificationMode\""),
            "should serialise as camelCase"
        );
        assert!(
            json.contains("\"enhanced\""),
            "should contain the mode value"
        );
    }

    /// `verification_mode = None` is omitted from serialised JSON.
    #[test]
    fn verification_mode_none_is_omitted() {
        let info = ManifestInfo {
            title: None,
            format: None,
            claim_generator: None,
            assertions: vec![],
            is_valid: true,
            valid_at_signing: false,
            unsigned_bytes: None,
            trust_source: None,
            signer_chain_pem: None,
            signed_by_this_install: false,
            signed_after_interim_freeze: false,
            certificate_expired: None,
            cert_not_before: None,
            cert_not_after: None,
            signed_at: None,
            signed_by: None,
            signed_by_issuer: None,
            validation_checks: vec![],
            verification_mode: None,
            thumbnail_base64: None,
            thumbnail_mime: None,
            app_or_device: None,
            content_summary: None,
            is_update_manifest: false,
            redactions: vec![],
            cawg_identity: None,
        };
        let json = serde_json::to_string(&info).unwrap();
        assert!(
            !json.contains("verificationMode"),
            "None should be omitted from JSON"
        );
    }

    /// `ManifestChain` serialises to camelCase for the IPC boundary.
    #[test]
    fn manifest_chain_serialises_to_camel_case() {
        let chain = ManifestChain {
            active: ManifestInfo {
                title: Some("x.jpg".to_string()),
                format: None,
                claim_generator: None,
                assertions: vec![],
                is_valid: true,
                valid_at_signing: false,
                unsigned_bytes: None,
                trust_source: None,
                signer_chain_pem: None,
                signed_by_this_install: false,
                signed_after_interim_freeze: false,
                certificate_expired: None,
                cert_not_before: None,
                cert_not_after: None,
                signed_at: None,
                signed_by: None,
                signed_by_issuer: None,
                validation_checks: vec![],
                verification_mode: Some("standard".to_string()),
                thumbnail_base64: None,
                thumbnail_mime: None,
                app_or_device: None,
                content_summary: None,
                is_update_manifest: false,
                redactions: vec![],
                cawg_identity: None,
            },
            ingredients: vec![],
            manifest_count: 1,
        };
        let json = serde_json::to_string(&chain).expect("serialise");
        assert!(json.contains("\"manifestCount\""), "should use camelCase");
        assert!(
            !json.contains("\"manifest_count\""),
            "should not use snake_case"
        );
    }

    /// A manifest with a `c2pa.hash.data` assertion is a normal (non-update)
    /// manifest — even when it has ingredients.
    #[test]
    fn detect_update_manifest_false_when_hash_present() {
        let manifest = serde_json::json!({
            "assertions": [
                { "label": "c2pa.hash.data", "data": {} },
                { "label": "c2pa.actions", "data": {} }
            ],
            "ingredients": [ { "title": "parent.jpg" } ],
        });
        assert!(!detect_update_manifest(&manifest));
    }

    /// An update manifest has no hash assertion but has at least one ingredient.
    #[test]
    fn detect_update_manifest_true_when_no_hash_with_ingredients() {
        let manifest = serde_json::json!({
            "assertions": [
                { "label": "c2pa.actions", "data": {} }
            ],
            "ingredients": [ { "title": "parent.jpg" } ],
        });
        assert!(detect_update_manifest(&manifest));
    }

    /// A manifest with no hash and no ingredients is not classified as an update
    /// manifest — too ambiguous.
    #[test]
    fn detect_update_manifest_false_when_no_ingredients() {
        let manifest = serde_json::json!({
            "assertions": [
                { "label": "c2pa.actions", "data": {} }
            ],
        });
        assert!(!detect_update_manifest(&manifest));
    }

    /// Redactions from the top-level `redactions` array are captured with no
    /// reason when no matching `c2pa.redacted` action entry is present.
    #[test]
    fn extract_redactions_from_top_level_array() {
        let manifest = serde_json::json!({
            "redactions": [
                "self#jumbf=/c2pa/urn:uuid:abc/c2pa.assertions/c2pa.training-mining",
            ],
            "assertions": [],
        });
        let redactions = extract_redactions(&manifest);
        assert_eq!(redactions.len(), 1);
        assert_eq!(
            redactions[0].target,
            "self#jumbf=/c2pa/urn:uuid:abc/c2pa.assertions/c2pa.training-mining"
        );
        assert_eq!(redactions[0].reason, None);
    }

    /// A `c2pa.redacted` action entry contributes its `reason` to the
    /// matching redaction record.
    #[test]
    fn extract_redactions_merges_reason_from_action() {
        let manifest = serde_json::json!({
            "redactions": [
                "self#jumbf=/c2pa/urn:uuid:abc/c2pa.assertions/c2pa.training-mining",
            ],
            "assertions": [
                {
                    "label": "c2pa.actions.v2",
                    "data": {
                        "actions": [
                            {
                                "action": "c2pa.redacted",
                                "reason": "Removed training-mining permissions at rights-holder request.",
                                "parameters": {
                                    "redacted": "self#jumbf=/c2pa/urn:uuid:abc/c2pa.assertions/c2pa.training-mining"
                                }
                            }
                        ]
                    }
                }
            ],
        });
        let redactions = extract_redactions(&manifest);
        assert_eq!(redactions.len(), 1);
        assert_eq!(
            redactions[0].reason.as_deref(),
            Some("Removed training-mining permissions at rights-holder request.")
        );
    }

    /// A `c2pa.redacted` action without a matching top-level `redactions`
    /// entry still contributes a redaction record (discovered via the action).
    #[test]
    fn extract_redactions_action_only() {
        let manifest = serde_json::json!({
            "assertions": [
                {
                    "label": "c2pa.actions",
                    "data": {
                        "actions": [
                            {
                                "action": "c2pa.redacted",
                                "parameters": {
                                    "redacted": "self#jumbf=/c2pa/urn:uuid:xyz/c2pa.assertions/c2pa.training-mining"
                                }
                            }
                        ]
                    }
                }
            ],
        });
        let redactions = extract_redactions(&manifest);
        assert_eq!(redactions.len(), 1);
        assert!(redactions[0].target.contains("training-mining"));
    }

    /// `is_update_manifest` and `redactions` serialise to camelCase.
    #[test]
    fn update_manifest_and_redactions_serialise_to_camel_case() {
        let info = ManifestInfo {
            title: None,
            format: None,
            claim_generator: None,
            assertions: vec![],
            is_valid: true,
            valid_at_signing: false,
            unsigned_bytes: None,
            trust_source: None,
            signer_chain_pem: None,
            signed_by_this_install: false,
            signed_after_interim_freeze: false,
            certificate_expired: None,
            cert_not_before: None,
            cert_not_after: None,
            signed_at: None,
            signed_by: None,
            signed_by_issuer: None,
            validation_checks: vec![],
            verification_mode: None,
            thumbnail_base64: None,
            thumbnail_mime: None,
            app_or_device: None,
            content_summary: None,
            is_update_manifest: true,
            redactions: vec![RedactionRecord {
                target: "self#jumbf=/c2pa/x/c2pa.assertions/c2pa.training-mining".to_string(),
                reason: Some("Rights-holder request.".to_string()),
            }],
            cawg_identity: None,
        };
        let json = serde_json::to_string(&info).unwrap();
        assert!(json.contains("\"isUpdateManifest\":true"));
        assert!(json.contains("\"redactions\""));
        assert!(json.contains("\"target\""));
        assert!(json.contains("\"reason\""));
    }

    // ===== Trust list initialisation =====

    /// The concatenated trust bundle must contain every PEM certificate from
    /// all four vendored sources.  Count drift (e.g. a missing `include_str!`
    /// or an accidentally-truncated refresh) would silently regress Validator
    /// conformance — this test catches it at build time.
    #[test]
    fn concatenated_trust_bundle_has_all_expected_certs() {
        let bundle = concatenated_trust_bundle();
        let cert_count = bundle.matches("-----BEGIN CERTIFICATE-----").count();
        // 34 (current CA) + 24 (current TSA) + 27 (ITL anchors) + 115 (ITL
        // allowed) = 200, refreshed 1 Dec 2026 (v1.3.0 A2). If this ever needs
        // revision after a refresh, update `trust-list/README.md` to match.
        assert_eq!(
            cert_count, 200,
            "expected 200 certs across all four trust bundles, got {cert_count}"
        );
        assert!(bundle.contains("Google C2PA Root CA G3"));
    }

    /// The fetch date is an ISO date, so the app and the API can show it.
    #[test]
    fn trust_list_fetch_date_is_an_iso_date() {
        let d = trust_list_fetched();
        assert!(
            chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").is_ok(),
            "FETCHED should hold YYYY-MM-DD, got {d:?}"
        );
    }

    /// The trust settings must parse, and must be parsed exactly once for the
    /// process.  Identity of the returned reference is the assertion that
    /// matters: it is what proves the `OnceLock` is doing its job and the
    /// 200 trust-list certificates are not being re-parsed on every verify.
    ///
    /// This replaced a thread-local idempotency test when c2pa-rs 0.90
    /// deprecated the thread-local settings API. The old test could only
    /// prove a flag had been set on *this* thread; a worker thread that
    /// never called the initialiser was exactly the bug it could not see.
    #[test]
    fn trust_settings_are_parsed_once_and_shared() {
        let first = trust_settings().expect("trust settings must parse");
        let second = trust_settings().expect("second call must succeed");
        assert!(
            std::ptr::eq(first, second),
            "trust settings should be parsed once and shared, not rebuilt"
        );
    }

    /// A `Context` built from those settings must actually carry the trust
    /// anchors. Without this the migration to the `Context` API could compile,
    /// run, and quietly verify against an empty trust list, which is the same
    /// wrong-verdict failure the thread-local API used to allow.
    #[test]
    fn trust_context_carries_the_anchors() {
        let context = trust_context().expect("context must build");
        let list = context
            .settings()
            .trust
            .anchors
            .as_deref()
            .expect("trust.anchors must be populated on the context");
        assert_eq!(list.len(), 2, "one manifest anchor and one tsa anchor");
        let count = |pem: &str| pem.matches("-----BEGIN CERTIFICATE-----").count();

        // c2pa-rs does not keep the order the entries were declared in.
        let of_kind = |kind: c2pa::settings::TrustListKind| {
            list.iter()
                .find(|a| a.trust_kind == kind)
                .map(|a| a.trust_anchors.as_str())
                .expect("anchor of that kind")
        };

        let anchors = of_kind(c2pa::settings::TrustListKind::Manifest);
        assert_eq!(
            count(anchors),
            200,
            "manifest anchor should carry all 200 vendored certs"
        );
        assert!(anchors.contains("Google C2PA Root CA G3"));

        // c2pa-rs 0.92 checks time-stamps against `tsa` anchors only.
        let tsa = of_kind(c2pa::settings::TrustListKind::TSA);
        assert_eq!(
            count(tsa),
            count(C2PA_TSA_TRUST_LIST_PEM) + count(ITL_ANCHORS_PEM),
            "tsa anchor should carry the C2PA TSA list and the interim anchors"
        );
        assert!(tsa.contains("Google C2PA Pixel Time-Stamping ICA G3"));
    }

    /// Claim signers must be checked against exactly the set they were
    /// checked against before the `tsa` anchor was added: the manifest
    /// anchor must equal what c2pa-rs makes of the whole bundle passed as
    /// the legacy `trust.trust_anchors` string, which is what Trace set
    /// until v1.2.0. If a later c2pa-rs stops accepting that key, compare
    /// against the bundle text directly instead.
    #[test]
    fn manifest_anchor_matches_the_legacy_setting() {
        let bundle = concatenated_trust_bundle();
        let legacy = c2pa::Settings::new()
            .with_toml(&format!("[trust]\ntrust_anchors = '''\n{bundle}\n'''\n"))
            .expect("legacy settings parse");
        let current = trust_settings().expect("current settings parse");
        let legacy = legacy.trust.anchors.expect("legacy anchors");
        let current = current.trust.anchors.as_deref().expect("current anchors");
        assert_eq!(legacy.len(), 1);
        let manifest: Vec<_> = current
            .iter()
            .filter(|a| a.trust_kind == c2pa::settings::TrustListKind::Manifest)
            .collect();
        assert_eq!(manifest, [&legacy[0]]);
    }

    /// OpenAI's Content Credentials must read as valid. This is the vector
    /// that caught c2pa-rs 0.91 dropping its default EKU list: without
    /// `trust.trust_config` it failed OpenAI's signing certificate with
    /// `signingCredential.invalid` ("certificate missing required EKU").
    #[test]
    fn openai_credentials_stay_valid() {
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../docs/c2pa-conformance/test-vectors/openai_generated.png");
        let manifest = read_manifest(&fixture, false)
            .expect("read_manifest must not error on the OpenAI asset")
            .expect("OpenAI asset must contain a C2PA manifest");
        let failures: Vec<_> = manifest
            .validation_checks
            .iter()
            .filter(|c| c.outcome == "fail")
            .collect();
        assert!(failures.is_empty(), "unexpected failures: {failures:?}");
        assert!(manifest
            .validation_checks
            .iter()
            .any(|c| c.code == "signingCredential.trusted" && c.outcome == "pass"));
        assert!(manifest.is_valid, "OpenAI credentials must read as valid");
    }

    /// After init, `c2pa::Reader::from_file` must not fail for reasons
    /// related to missing trust anchors.  This is a smoke test only — it
    /// uses a minimal path and asserts the Reader constructor itself does
    /// not panic or return a trust-config-related error.
    #[test]
    fn reader_construction_after_trust_init_does_not_panic() {
        trust_context().expect("trust context");
        // Non-existent path — we expect `Ok(None)` (no C2PA data) or a
        // file-I/O error, NOT a trust-configuration error.
        let result = open_reader(std::path::Path::new("/nonexistent/asset.jpg"));
        match result {
            Ok(None) => {}
            Err(msg) => {
                assert!(
                    !msg.to_lowercase().contains("trust"),
                    "unexpected trust-config error: {msg}"
                );
            }
            Ok(Some(_)) => panic!("unexpected Reader for nonexistent file"),
        }
    }

    /// End-to-end conformance check: reading a Google-Pixel-signed JPEG
    /// from the C2PA Validator test-vector set must NOT surface
    /// `signingCredential.untrusted` in the validation checks.  This was the
    /// exact failure the C2PA Conformance administrator flagged on the
    /// 2026-04-22 Validator review, and it's the root-cause test that
    /// proves the vendored trust list is being honoured by c2pa-rs.
    ///
    /// Gracefully skipped if the fixture is absent (e.g. a minimal
    /// source checkout without `docs/c2pa-conformance/test-vectors/`).
    /// A3 (BL-C2PA-002): each test vector reports the list that vouches for
    /// its signer. Pixel and OpenAI chain to the C2PA trust list, the c2pa-rs
    /// reference image only to the Interim Trust List, and Trace's own test
    /// signatures to neither.
    #[test]
    fn test_vectors_report_their_trust_source() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../docs/c2pa-conformance/test-vectors");
        if !dir.exists() {
            eprintln!("skipping: vectors not present at {}", dir.display());
            return;
        }
        let source = |name: &str| {
            read_manifest(&dir.join(name), false)
                .expect("read must not error")
                .and_then(|m| m.trust_source)
        };
        assert_eq!(
            source("pixel_expired_cert.jpg"),
            Some(TrustSource::C2paTrustList)
        );
        assert_eq!(
            source("openai_generated.png"),
            Some(TrustSource::C2paTrustList)
        );
        assert_eq!(
            source("c2pa_rs_reference.png"),
            Some(TrustSource::InterimTrustList)
        );
        assert_eq!(source("valid_jpeg.jpg"), Some(TrustSource::None));
        assert_eq!(source("unsigned.jpg"), None);
    }

    #[test]
    fn trust_source_serialises_in_kebab_case() {
        assert_eq!(
            serde_json::to_string(&TrustSource::InterimTrustList).unwrap(),
            "\"interim-trust-list\""
        );
        assert_eq!(
            serde_json::to_string(&TrustSource::None).unwrap(),
            "\"none\""
        );
    }

    #[test]
    fn google_pixel_asset_chains_to_trusted_ca() {
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../docs/c2pa-conformance/test-vectors/pixel_expired_cert.jpg");
        if !fixture.exists() {
            eprintln!("skipping: fixture not present at {}", fixture.display());
            return;
        }

        let manifest = read_manifest(&fixture, false)
            .expect("read_manifest must not error on a valid Pixel asset")
            .expect("Pixel asset must contain a C2PA manifest");

        // The chain must have produced validation activity — an empty list
        // would indicate the Reader bailed out early and this test would be
        // a false positive.  With the official trust list loaded, c2pa-rs
        // produces 9 passing checks (and, from 0.91, one `info`, see below):
        // timeStamp.validated, timeStamp.trusted,
        // signingCredential.trusted, claimSignature.insideValidity,
        // claimSignature.validated, 3x assertion.hashedURI.match,
        // assertion.dataHash.match.
        assert!(
            !manifest.validation_checks.is_empty(),
            "expected at least one validation check from c2pa-rs"
        );

        let untrusted: Vec<_> = manifest
            .validation_checks
            .iter()
            .filter(|c| c.code.contains("untrusted"))
            .collect();

        assert!(
            untrusted.is_empty(),
            "Google-signed Pixel asset must not surface trust-related failures \
             after trust-list init; got: {untrusted:?}"
        );

        // All checks must pass on this canonical asset once the trust list is
        // honoured, with one exception. c2pa-rs 0.91 reports
        // `signingCredential.ocsp.skipped` as `info`, because Trace is
        // built without network fetching and so never asks the CA whether
        // the certificate was revoked. That is the honest result of working
        // offline, and it is a real code BL-CLAIM-003 can show the user. No
        // other `info`, and no `fail`, is allowed.
        assert!(
            manifest
                .validation_checks
                .iter()
                .any(|c| c.code == "timeStamp.trusted" && c.outcome == "pass"),
            "the TSA list must make the Pixel timestamp trusted"
        );
        const EXPECTED_INFO: [&str; 1] = ["signingCredential.ocsp.skipped"];
        let non_pass: Vec<_> = manifest
            .validation_checks
            .iter()
            .filter(|c| {
                c.outcome != "pass"
                    && !(c.outcome == "info" && EXPECTED_INFO.contains(&c.code.as_str()))
            })
            .collect();
        assert!(
            non_pass.is_empty(),
            "all validation checks should pass for this asset; non-pass: {non_pass:?}"
        );

        // Fully valid — overrides `valid_at_signing` when no failures occur.
        assert!(
            manifest.is_valid,
            "Pixel asset with trusted CA + TSA must be is_valid=true"
        );

        // The Pixel test vector's leaf signing cert is deliberately expired
        // (that's what the filename advertises).  With the trust list loaded
        // c2pa-rs no longer emits `signingCredential.expired` as a failure,
        // so the UI relies on this flag instead.  `certificate_expired`
        // should be `Some(true)` so L3 can disclose the expiry.
        assert_eq!(
            manifest.certificate_expired,
            Some(true),
            "Pixel asset's leaf signing cert is past its notAfter date"
        );
    }

    // ===== Leaf cert expiry helper =====

    /// Round-trip test for `leaf_cert_expired` using a synthetic PEM with a
    /// known-past `notAfter`.  The PEM below is a self-signed ECDSA cert
    /// generated at test-fixture time with a validity window of 2023-01-01
    /// to 2024-01-01 — far in the past from any reasonable build time.
    #[test]
    fn leaf_cert_expired_returns_true_for_past_not_after() {
        // Embed a real expired cert rather than mocking — rcgen lets us
        // generate one deterministically in-process.
        use rcgen::{CertificateParams, DistinguishedName, DnType, KeyPair};
        let mut params = CertificateParams::new(vec!["test".to_string()]).unwrap();
        let mut dn = DistinguishedName::new();
        dn.push(DnType::CommonName, "expired-test");
        params.distinguished_name = dn;
        params.not_before = time::OffsetDateTime::from_unix_timestamp(1_672_531_200).unwrap(); // 2023-01-01
        params.not_after = time::OffsetDateTime::from_unix_timestamp(1_704_067_200).unwrap(); // 2024-01-01
        let kp = KeyPair::generate().unwrap();
        let cert = params.self_signed(&kp).unwrap();
        let pem = cert.pem();

        assert_eq!(leaf_cert_expired(&pem), Some(true));
    }

    /// A cert with a `notAfter` far in the future must return `Some(false)`.
    #[test]
    fn leaf_cert_expired_returns_false_for_future_not_after() {
        use rcgen::{CertificateParams, DistinguishedName, DnType, KeyPair};
        let mut params = CertificateParams::new(vec!["test".to_string()]).unwrap();
        let mut dn = DistinguishedName::new();
        dn.push(DnType::CommonName, "future-test");
        params.distinguished_name = dn;
        params.not_before = time::OffsetDateTime::now_utc();
        params.not_after = time::OffsetDateTime::now_utc()
            .checked_add(time::Duration::days(365 * 10))
            .unwrap();
        let kp = KeyPair::generate().unwrap();
        let cert = params.self_signed(&kp).unwrap();
        let pem = cert.pem();

        assert_eq!(leaf_cert_expired(&pem), Some(false));
    }

    /// Malformed PEM input must return `None` rather than panicking.
    #[test]
    fn leaf_cert_expired_returns_none_for_garbage_pem() {
        assert_eq!(leaf_cert_expired(""), None);
        assert_eq!(leaf_cert_expired("not a pem"), None);
        assert_eq!(
            leaf_cert_expired("-----BEGIN CERTIFICATE-----\nnot-base64\n-----END CERTIFICATE-----"),
            None
        );
    }

    // ── BL-C2PA-004: hash exclusions that leave the image unsigned ─────────

    /// The allowance arithmetic. Numbers from the 12 November 2026
    /// measurements: legitimate files exclude 4 to 12 bytes beyond the
    /// store; a manifest that also excludes the scan data of a 256 x 256
    /// JPEG leaves about 6 KB unsigned; Buchanan's whole-file sample leaves
    /// 3,982,096 bytes.
    #[test]
    fn unsigned_gap_allows_container_overhead_only() {
        assert_eq!(unsigned_gap(4232, 4220), None, "JPEG APP11 overhead");
        assert_eq!(unsigned_gap(3_439_701, 3_439_689), None, "3.4 MB PNG store");
        assert_eq!(
            unsigned_gap(9478, 3311),
            Some(6167),
            "manifest plus scan data"
        );
        assert_eq!(
            unsigned_gap(3_995_383, 13_287),
            Some(3_982_096),
            "whole file"
        );
        // Fail closed: a store that could not be read counts as zero bytes.
        assert_eq!(unsigned_gap(5000, 0), Some(5000));
        // Remote manifests exclude nothing.
        assert_eq!(unsigned_gap(0, 0), None);
    }

    /// Calibration for the overhead allowance: files Trace signs itself, in
    /// every format it signs, and the conformance test vectors, must never
    /// be flagged. Measured on 12 November 2026: every one of them excludes
    /// 4 to 12 bytes beyond the manifest store, including a 3.4 MB store.
    #[test]
    fn trace_signed_files_have_no_unsigned_bytes() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let (cert, key) = ensure_certificate(tmp.path()).expect("cert");
        for ext in ["jpg", "png", "tif", "webp"] {
            let src = tmp.path().join(format!("src.{ext}"));
            image::RgbImage::from_fn(640, 480, |x, y| {
                image::Rgb([x as u8, y as u8, (x ^ y) as u8])
            })
            .save(&src)
            .expect("save");
            let out = tmp.path().join(format!("signed.{ext}"));
            sign_file(
                &src,
                &out,
                "Calibration",
                None,
                SignAction::Created,
                &cert,
                &key,
                None,
            )
            .unwrap_or_else(|e| panic!("sign {ext}: {e}"));
            let m = read_manifest(&out, false).unwrap().unwrap();
            assert_eq!(
                m.unsigned_bytes, None,
                "Trace-signed .{ext} must not be flagged"
            );
        }

        let vectors =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/c2pa-conformance/test-vectors");
        let mut read = 0;
        for entry in std::fs::read_dir(&vectors).expect("test vectors") {
            let path = entry.expect("entry").path();
            if let Ok(Some(m)) = read_manifest(&path, false) {
                assert_eq!(
                    m.unsigned_bytes,
                    None,
                    "{} must not be flagged",
                    path.display()
                );
                read += 1;
            }
        }
        assert!(
            read >= 6,
            "expected the six signed test vectors, read {read}"
        );
    }

    /// Sign a small JPEG with a CAWG X.509 identity assertion, using Trace's
    /// own self-signed certificate for both the claim and the identity.
    fn sign_with_cawg_identity(dir: &Path) -> PathBuf {
        let (cert, key) = ensure_certificate(dir).expect("cert");
        let src = dir.join("src.jpg");
        image::RgbImage::from_fn(64, 64, |x, y| image::Rgb([x as u8, y as u8, 3]))
            .save(&src)
            .expect("save");
        let out = dir.join("cawg.jpg");
        let definition = serde_json::json!({
            "claim_generator_info": [{ "name": "cawg fixture", "version": "0" }],
            "title": "cawg.jpg",
            "assertions": [{
                "label": "c2pa.actions",
                "created": true,
                "data": { "actions": [{
                    "action": "c2pa.created",
                    "digitalSourceType": "http://cv.iptc.org/newscodes/digitalsourcetype/digitalCapture"
                }] }
            }]
        });
        let claim_signer =
            c2pa::create_signer::from_keys(&cert, &key, c2pa::SigningAlg::Es256, None)
                .expect("claim signer");
        let identity_signer =
            c2pa::create_signer::from_keys(&cert, &key, c2pa::SigningAlg::Es256, None)
                .expect("identity signer");
        let signer = c2pa::create_signer::from_x509_identity(
            claim_signer,
            identity_signer,
            &["c2pa.actions"],
            &[],
        );
        let mut builder = c2pa::Builder::from_context(trust_context().expect("context"))
            .with_definition(definition.to_string())
            .expect("definition");
        builder
            .sign_file(&*signer, &src, &out)
            .expect("sign with identity");
        out
    }

    /// A CAWG identity that no trusted issuer vouches for must not make the
    /// manifest invalid (c2pa-rs scopes it to the identity assertion), and
    /// must be reported as not checked rather than untrusted.
    #[test]
    fn cawg_identity_is_not_checked_and_does_not_invalidate() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let path = sign_with_cawg_identity(tmp.path());
        let reader = open_reader(&path).unwrap().unwrap();
        let m = read_manifest(&path, false).unwrap().unwrap();
        let codes: Vec<_> = m
            .validation_checks
            .iter()
            .map(|c| format!("{} {}", c.code, c.outcome))
            .collect();
        assert!(
            m.assertions
                .iter()
                .any(|a| a.label.starts_with("cawg.identity")),
            "fixture must carry an identity assertion"
        );
        assert!(
            m.validation_checks
                .iter()
                .any(|c| c.code.starts_with("cawg.x509.") && c.outcome == "fail"),
            "c2pa-rs should report the identity as a CAWG failure; got {codes:?}"
        );
        assert_eq!(
            reader.validation_state(),
            c2pa::ValidationState::Valid,
            "c2pa-rs keeps CAWG failures out of the manifest state"
        );
        assert!(m.is_valid, "Trace must agree with c2pa-rs; got {codes:?}");
        let identity = m.cawg_identity.expect("cawg_identity must be set");
        assert_eq!(
            identity.status,
            CawgIdentityStatus::NotChecked,
            "got {codes:?}"
        );
        assert_eq!(identity.assertion_count, 1);
        assert!(identity
            .codes
            .contains(&"cawg.x509.credential.untrusted".to_string()));
    }

    /// A manifest without an identity assertion has no `cawg_identity`.
    #[test]
    fn no_cawg_identity_without_the_assertion() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let (cert, key) = ensure_certificate(tmp.path()).expect("cert");
        let src = tmp.path().join("src.jpg");
        image::RgbImage::from_fn(32, 32, |x, y| image::Rgb([x as u8, y as u8, 1]))
            .save(&src)
            .expect("save");
        let out = tmp.path().join("signed.jpg");
        let m = sign_file(
            &src,
            &out,
            "Tester",
            None,
            SignAction::Created,
            &cert,
            &key,
            None,
        )
        .expect("sign");
        assert_eq!(m.cawg_identity, None);
    }

    /// `derive_validity` ignores CAWG identity failures but nothing else.
    #[test]
    fn validity_ignores_cawg_identity_failures_only() {
        let with = |failures: &[&str]| {
            let failure: Vec<_> = failures
                .iter()
                .map(|c| serde_json::json!({ "code": c }))
                .collect();
            serde_json::json!({
                "validation_results": { "activeManifest": {
                    "success": [{ "code": "claimSignature.validated" }],
                    "failure": failure
                } }
            })
        };
        assert_eq!(
            derive_validity(&with(&["cawg.x509.credential.untrusted"])),
            (true, false)
        );
        assert_eq!(
            derive_validity(&with(&[
                "signingCredential.untrusted",
                "cawg.x509.signature.mismatch",
                "cawg.identity.cbor.invalid"
            ])),
            (true, false)
        );
        assert_eq!(
            derive_validity(&with(&[
                "cawg.x509.credential.untrusted",
                "assertion.dataHash.mismatch"
            ])),
            (false, false)
        );
        // Not a CAWG identity prefix: still a failure.
        assert_eq!(derive_validity(&with(&["cawg.other"])), (false, false));
        let delta = serde_json::json!({
            "failure": [{ "code": "cawg.x509.credential.untrusted" }]
        });
        assert_eq!(derive_validity_from_delta(&delta), (true, false));
    }

    /// Only an untrusted issuer reads as not checked. Any other CAWG
    /// failure is a fault in the identity assertion itself.
    #[test]
    fn cawg_identity_status_from_codes() {
        let assertions = vec![AssertionInfo {
            label: "cawg.identity".into(),
            value: String::new(),
        }];
        let check = |code: &str, outcome: &str| ValidationCheck {
            code: code.into(),
            outcome: outcome.into(),
            explanation: None,
        };
        let not_checked = cawg_identity_status(
            &assertions,
            &[
                check("cawg.x509.credential.untrusted", "fail"),
                check("cawg.ica.untrusted_issuer", "info"),
            ],
        )
        .unwrap();
        assert_eq!(not_checked.status, CawgIdentityStatus::NotChecked);
        let failed = cawg_identity_status(
            &assertions,
            &[
                check("cawg.x509.credential.untrusted", "fail"),
                check("cawg.x509.signature.mismatch", "fail"),
            ],
        )
        .unwrap();
        assert_eq!(failed.status, CawgIdentityStatus::Failed);
        assert_eq!(cawg_identity_status(&[], &[]), None);
    }
}

/// Image fixtures whose Content Credentials cannot be read (v1.3.0 A2).
#[cfg(test)]
pub(crate) mod read_error_fixtures {
    use super::*;

    /// Write a JPEG that carries no manifest store and an XMP packet whose
    /// `dcterms:provenance` points to a manifest at `url`, as a file signed
    /// with a remote manifest does.
    pub(crate) fn write_remote_manifest_jpeg(path: &Path, url: &str) {
        let mut jpeg = Vec::new();
        image::RgbImage::from_fn(64, 48, |x, y| image::Rgb([x as u8, y as u8, 40]))
            .write_to(
                &mut std::io::Cursor::new(&mut jpeg),
                image::ImageFormat::Jpeg,
            )
            .expect("encode jpeg");
        let xmp = format!(
            "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><rdf:RDF \
             xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\
             <rdf:Description rdf:about=\"\" xmlns:dcterms=\"http://purl.org/dc/terms/\" \
             dcterms:provenance=\"{url}\"/></rdf:RDF></x:xmpmeta>"
        );
        let mut payload = b"http://ns.adobe.com/xap/1.0/\0".to_vec();
        payload.extend_from_slice(xmp.as_bytes());
        let len = u16::try_from(payload.len() + 2).expect("small packet");
        let mut out = jpeg[..2].to_vec(); // SOI
        out.extend_from_slice(&[0xFF, 0xE1]);
        out.extend_from_slice(&len.to_be_bytes());
        out.extend_from_slice(&payload);
        out.extend_from_slice(&jpeg[2..]);
        std::fs::write(path, out).expect("write jpeg");
    }

    /// Sign a JPEG with a local certificate made in `data_dir`, with its
    /// manifest stored "online" at `url` rather than in the file (v1.3.0
    /// C3). Returns the file's path and the manifest bytes a server at
    /// `url` would send. Nothing is fetched: tests hand the bytes over.
    pub(crate) fn write_remote_signed_jpeg(
        data_dir: &Path,
        out_dir: &Path,
        url: &str,
    ) -> (std::path::PathBuf, Vec<u8>) {
        let (cert, key) = ensure_certificate(data_dir).expect("cert");
        let src = out_dir.join("remote_src.jpg");
        image::RgbImage::from_fn(64, 48, |x, y| image::Rgb([x as u8, y as u8, 99]))
            .save(&src)
            .expect("save");
        let out = out_dir.join("remote_signed.jpg");
        let definition = serde_json::json!({
            "claim_generator_info": [{ "name": "Remote test", "version": "1.0" }],
            "title": "remote_signed.jpg",
            "assertions": [{
                "label": "c2pa.actions",
                "data": { "actions": [{
                    "action": "c2pa.created",
                    "digitalSourceType": format!("{IPTC_DST}digitalCapture")
                }] }
            }]
        });
        let signer = c2pa::create_signer::from_keys(&cert, &key, c2pa::SigningAlg::Es256, None)
            .expect("signer");
        let mut builder = c2pa::Builder::from_context(trust_context().expect("context"))
            .with_definition(definition.to_string())
            .expect("definition");
        builder.set_remote_url(url);
        builder.set_no_embed(true);
        let manifest = builder.sign_file(&*signer, &src, &out).expect("sign");
        (out, manifest)
    }

    /// Sign a JPEG with a local certificate, then break the manifest store's
    /// structure: the first JUMBF description box (`jumd`) is renamed, so
    /// c2pa-rs finds the store but cannot parse it. Returns its path.
    pub(crate) fn write_damaged_manifest_jpeg(dir: &Path) -> std::path::PathBuf {
        let (cert, key) = ensure_certificate(dir).expect("cert");
        let src = dir.join("damaged_src.jpg");
        image::RgbImage::from_fn(64, 48, |x, y| image::Rgb([x as u8, y as u8, 7]))
            .save(&src)
            .expect("save");
        let signed = dir.join("damaged.jpg");
        sign_file(
            &src,
            &signed,
            "Damage test",
            None,
            SignAction::Created,
            &cert,
            &key,
            None,
        )
        .expect("sign");
        let mut bytes = std::fs::read(&signed).expect("read");
        let at = bytes
            .windows(4)
            .position(|w| w == b"jumd")
            .expect("manifest store");
        bytes[at..at + 4].copy_from_slice(b"xxxx");
        std::fs::write(&signed, bytes).expect("write");
        signed
    }
}

/// B1, Paul's decision F1: telling this install's own credentials apart.
#[cfg(test)]
mod own_ca_tests {
    use super::*;

    /// Sign a small JPEG with the local certificate of `data_dir` and
    /// return the active manifest as read back.
    fn sign_with(data_dir: &Path, name: &str) -> ManifestInfo {
        let (cert, key) = ensure_certificate(data_dir).expect("cert");
        let src = data_dir.join(format!("{name}_src.jpg"));
        image::RgbImage::from_fn(48, 32, |x, y| image::Rgb([x as u8, y as u8, 60]))
            .save(&src)
            .unwrap();
        let out = data_dir.join(format!("{name}.jpg"));
        sign_file(
            &src,
            &out,
            "Own CA test",
            None,
            SignAction::Created,
            &cert,
            &key,
            None,
        )
        .expect("sign");
        read_manifest(&out, false).unwrap().expect("manifest")
    }

    fn chain(m: &ManifestInfo) -> &str {
        m.signer_chain_pem.as_deref().expect("chain kept")
    }

    #[test]
    fn own_install_signature_is_recognised_and_another_install_is_not() {
        let mine = tempfile::tempdir().unwrap();
        let theirs = tempfile::tempdir().unwrap();
        let m = sign_with(mine.path(), "mine");
        assert!(m.is_valid);
        assert_eq!(m.trust_source, Some(TrustSource::None), "self-signed");
        assert!(signed_by_own_ca(chain(&m), mine.path()));

        // Another Trace install: same CA name, different key.
        let other = sign_with(theirs.path(), "theirs");
        assert!(!signed_by_own_ca(chain(&other), mine.path()));
        assert!(signed_by_own_ca(chain(&other), theirs.path()));
        // No local CA at all.
        let empty = tempfile::tempdir().unwrap();
        assert!(!signed_by_own_ca(chain(&m), empty.path()));
    }

    #[test]
    fn a_trust_listed_signer_is_not_this_install() {
        let mine = tempfile::tempdir().unwrap();
        ensure_certificate(mine.path()).unwrap();
        let v = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../docs/c2pa-conformance/test-vectors/openai_generated.png");
        if !v.exists() {
            return;
        }
        let m = read_manifest(&v, false).unwrap().expect("manifest");
        assert_eq!(m.trust_source, Some(TrustSource::C2paTrustList));
        assert!(!signed_by_own_ca(chain(&m), mine.path()));
    }

    #[test]
    fn files_signed_before_an_organisation_change_still_count() {
        let mine = tempfile::tempdir().unwrap();
        let before = sign_with(mine.path(), "before");
        set_signing_organisation(mine.path(), Some("Example Archive")).unwrap();
        let after = sign_with(mine.path(), "after");
        assert!(signed_by_own_ca(chain(&before), mine.path()));
        assert!(signed_by_own_ca(chain(&after), mine.path()));
    }

    /// This install's CA certificate is public: it is in every file it
    /// signs. Appending it to another chain proves nothing.
    #[test]
    fn our_ca_appended_to_a_foreign_chain_does_not_count() {
        let mine = tempfile::tempdir().unwrap();
        let theirs = tempfile::tempdir().unwrap();
        let m = sign_with(mine.path(), "mine");
        let other = sign_with(theirs.path(), "theirs");
        let ours: Vec<Vec<u8>> = pem_ders(chain(&m));
        let our_ca_pem = x509_parser::pem::Pem::iter_from_buffer(chain(&m).as_bytes())
            .nth(1)
            .expect("CA in chain")
            .unwrap();
        assert_eq!(our_ca_pem.contents, ours[1]);
        let their_leaf = chain(&other)
            .split_inclusive("-----END CERTIFICATE-----")
            .next()
            .unwrap()
            .to_string();
        let our_ca = chain(&m)
            .split_inclusive("-----END CERTIFICATE-----")
            .nth(1)
            .unwrap()
            .to_string();
        let spliced = format!("{their_leaf}{our_ca}");
        assert!(!signed_by_own_ca(&spliced, mine.path()));
    }

    /// A CA made elsewhere with the same name and a copied key identifier,
    /// issuing a leaf whose issuer name and authority key identifier match
    /// ours, still fails: its signature is not our CA's.
    #[test]
    fn a_forged_ca_with_our_name_and_key_id_does_not_count() {
        use x509_parser::certificate::X509Certificate;
        use x509_parser::prelude::FromDer;
        let mine = tempfile::tempdir().unwrap();
        let m = sign_with(mine.path(), "mine");
        let ders = pem_ders(chain(&m));
        let (_, our_ca) = X509Certificate::from_der(&ders[1]).unwrap();
        let (our_ski, _) = key_ids(&our_ca);
        let our_ski = our_ski.expect("CA has a subject key id");

        let forged_key = rcgen::KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256).unwrap();
        let mut ca = rcgen::CertificateParams::new(Vec::<String>::new()).unwrap();
        ca.distinguished_name.push(
            rcgen::DnType::CommonName,
            rcgen::DnValue::Utf8String("Jura Trace Local CA".to_string()),
        );
        ca.is_ca = rcgen::IsCa::Ca(rcgen::BasicConstraints::Unconstrained);
        ca.key_usages = vec![
            rcgen::KeyUsagePurpose::KeyCertSign,
            rcgen::KeyUsagePurpose::DigitalSignature,
        ];
        ca.key_identifier_method = rcgen::KeyIdMethod::PreSpecified(our_ski.clone());
        let forged_ca = ca.self_signed(&forged_key).unwrap();
        let leaf_key = rcgen::KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256).unwrap();
        let mut leaf = rcgen::CertificateParams::new(vec!["x.local".to_string()]).unwrap();
        leaf.use_authority_key_identifier_extension = true;
        leaf.is_ca = rcgen::IsCa::ExplicitNoCa;
        let forged_leaf = leaf.signed_by(&leaf_key, &forged_ca, &forged_key).unwrap();

        let (_, parsed) = X509Certificate::from_der(forged_leaf.der()).unwrap();
        assert_eq!(parsed.issuer().as_raw(), our_ca.subject().as_raw());
        assert_eq!(key_ids(&parsed).1, Some(our_ski), "AKI copied");
        let forged_chain = format!("{}{}", forged_leaf.pem(), forged_ca.pem());
        assert!(!signed_by_own_ca(&forged_chain, mine.path()));
    }
}

#[cfg(test)]
mod read_error_tests {
    use super::read_error_fixtures::*;
    use super::*;

    #[test]
    fn read_errors_are_classified_by_type_not_text() {
        assert_eq!(classify_read_error(c2pa::Error::JumbfNotFound), None);
        assert_eq!(classify_read_error(c2pa::Error::UnsupportedType), None);
        assert_eq!(
            classify_read_error(c2pa::Error::RemoteManifestUrl(
                "https://example.org/m.c2pa".into()
            )),
            Some(CredentialReadError::Remote(
                "https://example.org/m.c2pa".into()
            ))
        );
        // "not found" in the text no longer means "no credentials": these
        // describe a manifest that is there and broken.
        for e in [
            c2pa::Error::JumbfBoxNotFound,
            c2pa::Error::ResourceNotFound("thumbnail".into()),
            c2pa::Error::ClaimDecoding("bad cbor".into()),
            c2pa::Error::ProvenanceMissing,
            c2pa::Error::IoError(std::io::Error::from(std::io::ErrorKind::UnexpectedEof)),
        ] {
            let got = classify_read_error(e);
            assert!(
                got.as_ref().is_some_and(CredentialReadError::is_damaged),
                "{got:?}"
            );
        }
        assert!(matches!(
            classify_read_error(c2pa::Error::IoError(std::io::Error::from(
                std::io::ErrorKind::NotFound
            ))),
            Some(CredentialReadError::Failed(_))
        ));
    }

    #[test]
    fn remote_manifest_reference_is_reported_with_its_url() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("remote.jpg");
        let url = "https://example.org/manifests/abc.c2pa";
        write_remote_manifest_jpeg(&path, url);
        let err = read_manifest_chain_checked(&path, false).unwrap_err();
        assert_eq!(err, CredentialReadError::Remote(url.to_string()));
        assert_eq!(err.remote_manifest_url(), Some(url));
        assert!(!err.is_damaged(), "an online manifest is not a broken one");
    }

    /// v1.3.0 C3: a file signed with its manifest online reads as a remote
    /// reference on its own, and as a valid manifest once the bytes the
    /// address would send are handed over. Nothing is fetched here.
    #[test]
    fn remote_manifest_bytes_read_against_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let url = "https://manifests.example/abc.c2pa";
        let (path, bytes) = write_remote_signed_jpeg(dir.path(), dir.path(), url);
        let err = read_manifest_chain_checked(&path, false).unwrap_err();
        assert_eq!(err.remote_manifest_url(), Some(url));

        let chain = read_remote_manifest_chain(&path, "image/jpeg", &bytes)
            .expect("read")
            .expect("a manifest");
        assert!(
            chain.active.is_valid,
            "{:?}",
            chain.active.validation_checks
        );
        assert_eq!(chain.active.unsigned_bytes, None, "nothing is excluded");
        assert_eq!(chain.active.trust_source, Some(TrustSource::None));
    }

    /// The bytes must belong to the file: a manifest for another file, or
    /// for this file changed after signing, does not pass.
    #[test]
    fn remote_manifest_for_other_bytes_does_not_pass() {
        let dir = tempfile::tempdir().unwrap();
        let (path, bytes) =
            write_remote_signed_jpeg(dir.path(), dir.path(), "https://manifests.example/a.c2pa");
        let mut changed = std::fs::read(&path).unwrap();
        let n = changed.len();
        changed[n - 10] ^= 0x55;
        std::fs::write(&path, changed).unwrap();
        match read_remote_manifest_chain(&path, "image/jpeg", &bytes) {
            Ok(Some(chain)) => assert!(!chain.active.is_valid),
            Ok(None) => panic!("the manifest should still be found"),
            Err(e) => assert!(e.is_damaged(), "{e:?}"),
        }
        let garbage = read_remote_manifest_chain(&path, "image/jpeg", b"not a manifest");
        assert!(
            matches!(&garbage, Err(e) if e.is_damaged()) || matches!(garbage, Ok(None)),
            "{garbage:?}"
        );
    }

    #[test]
    fn damaged_manifest_store_is_a_read_error_not_none() {
        let dir = tempfile::tempdir().unwrap();
        let path = write_damaged_manifest_jpeg(dir.path());
        let err = read_manifest_chain_checked(&path, false).unwrap_err();
        assert!(err.is_damaged(), "{err:?}");
        assert_eq!(err.remote_manifest_url(), None);
        // The legacy reader reports it as an error too, not as no manifest.
        assert!(read_manifest_chain(&path, false).is_err());
    }

    /// Unsigned files of every format the verify pipeline takes read as
    /// "no credentials", never as a read error: otherwise a format c2pa-rs
    /// does not handle would count as a broken credential.
    #[test]
    fn unsigned_files_of_every_format_have_no_credentials_and_no_error() {
        let dir = tempfile::tempdir().unwrap();
        let img = image::RgbImage::from_fn(32, 24, |x, y| image::Rgb([x as u8, y as u8, 3]));
        let mut paths = Vec::new();
        for ext in ["jpg", "png", "tif", "webp", "gif", "bmp"] {
            let p = dir.path().join(format!("plain.{ext}"));
            img.save(&p).unwrap_or_else(|e| panic!("save {ext}: {e}"));
            paths.push(p);
        }
        // A minimal WAV (44-byte header, no samples).
        let mut wav = b"RIFF".to_vec();
        wav.extend_from_slice(&36u32.to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&8000u32.to_le_bytes());
        wav.extend_from_slice(&16000u32.to_le_bytes());
        wav.extend_from_slice(&2u16.to_le_bytes());
        wav.extend_from_slice(&16u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&0u32.to_le_bytes());
        // Content c2pa-rs does not read at all, under several names.
        let other: [(&str, &[u8]); 4] = [
            ("sound.wav", &wav),
            ("notes.txt", b"plain text, no credentials"),
            ("download.bin", b"\x00\x01\x02\x03 unknown bytes"),
            ("empty.jpg", b""),
        ];
        for (name, bytes) in other {
            let p = dir.path().join(name);
            std::fs::write(&p, bytes).unwrap();
            paths.push(p);
        }
        // The unsigned and stripped test vectors.
        let vectors =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/c2pa-conformance/test-vectors");
        for v in ["unsigned.jpg", "stripped.jpg"] {
            let p = vectors.join(v);
            if p.exists() {
                paths.push(p);
            }
        }
        for p in &paths {
            match read_manifest_chain_checked(p, false) {
                Ok(None) => {}
                other => panic!("{}: {other:?}", p.display()),
            }
        }
    }
}

/// PDF fixtures for tests (B5). Jura Trace never signs a PDF, so the signed
/// fixture is made with the c2pa-rs Builder directly, bypassing
/// [`sign_file_how`] and its refusal.
#[cfg(test)]
pub(crate) mod pdf_fixtures {
    use super::*;
    use lopdf::{dictionary, Document, Object, Stream};

    /// Write a one-page PDF with a line of text to `path`.
    pub(crate) fn write_tiny_pdf(path: &Path) {
        let mut doc = Document::with_version("1.7");
        let pages_id = doc.new_object_id();
        let font_id = doc.add_object(dictionary! {
            "Type" => "Font",
            "Subtype" => "Type1",
            "BaseFont" => "Helvetica",
        });
        let content = b"BT /F1 12 Tf 72 720 Td (Jura Trace test PDF) Tj ET".to_vec();
        let content_id = doc.add_object(Stream::new(dictionary! {}, content));
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
            "Contents" => content_id,
            "Resources" => dictionary! { "Font" => dictionary! { "F1" => font_id } },
        });
        doc.objects.insert(
            pages_id,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Kids" => vec![page_id.into()],
                "Count" => 1,
            }),
        );
        let catalog_id = doc.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => pages_id,
        });
        doc.trailer.set("Root", catalog_id);
        doc.save(path).expect("save PDF");
    }

    /// A PDF signed with this install's local (self-signed, on no trust
    /// list) certificate. `source_type` is the IPTC digital source type
    /// term on the created action.
    pub(crate) fn write_signed_pdf(dir: &Path, name: &str, source_type: &str) -> PathBuf {
        let src = dir.join(format!("{name}-src.pdf"));
        write_tiny_pdf(&src);
        let out = dir.join(format!("{name}.pdf"));
        let (cert, key) = ensure_certificate(dir).expect("cert");
        let definition = serde_json::json!({
            "claim_generator_info": [{ "name": "pdf fixture", "version": "0" }],
            "title": format!("{name}.pdf"),
            "assertions": [{
                "label": "c2pa.actions",
                "created": true,
                "data": { "actions": [{
                    "action": "c2pa.created",
                    "digitalSourceType": format!("{IPTC_DST}{source_type}")
                }] }
            }]
        });
        let signer = c2pa::create_signer::from_keys(&cert, &key, c2pa::SigningAlg::Es256, None)
            .expect("signer");
        let mut builder = c2pa::Builder::from_context(trust_context().expect("context"))
            .with_definition(definition.to_string())
            .expect("definition");
        builder
            .sign_file(&*signer, &src, &out)
            .expect("sign PDF fixture");
        out
    }

    /// A file that starts like a PDF and is not one.
    pub(crate) fn write_corrupt_pdf(path: &Path) {
        let mut bytes = b"%PDF-1.7\n".to_vec();
        bytes.extend((0..4096u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8));
        std::fs::write(path, bytes).expect("write corrupt PDF");
    }
}

#[cfg(test)]
mod pdf_tests {
    use super::pdf_fixtures::*;
    use super::*;

    #[test]
    fn pdf_signed_fixture_reads_back_valid_and_fully_signed() {
        let dir = tempfile::tempdir().unwrap();
        let pdf = write_signed_pdf(dir.path(), "signed", "digitalCapture");
        let chain = read_pdf_manifest_chain(&pdf)
            .expect("readable")
            .expect("has a manifest");
        assert!(
            chain.active.is_valid,
            "{:?}",
            chain.active.validation_checks
        );
        // The exclusion is the manifest store and nothing else.
        assert_eq!(chain.active.unsigned_bytes, None);
        // A self-signed local certificate is on no trust list.
        assert!(!matches!(
            chain.active.trust_source,
            Some(TrustSource::C2paTrustList) | Some(TrustSource::InterimTrustList)
        ));
    }

    #[test]
    fn pdf_is_read_whatever_its_file_name() {
        let dir = tempfile::tempdir().unwrap();
        let pdf = write_signed_pdf(dir.path(), "named", "digitalCapture");
        let bare = dir.path().join("download");
        std::fs::copy(&pdf, &bare).unwrap();
        let chain = read_pdf_manifest_chain(&bare).unwrap().expect("manifest");
        assert!(chain.active.is_valid);
        assert_eq!(chain.active.unsigned_bytes, None);
    }

    #[test]
    fn pdf_without_credentials_reads_as_none() {
        let dir = tempfile::tempdir().unwrap();
        let pdf = dir.path().join("plain.pdf");
        write_tiny_pdf(&pdf);
        assert_eq!(
            read_pdf_manifest_chain(&pdf).map(|c| c.is_some()),
            Ok(false)
        );
    }

    #[test]
    fn pdf_corrupt_is_a_read_error_not_no_credentials() {
        let dir = tempfile::tempdir().unwrap();
        let pdf = dir.path().join("broken.pdf");
        write_corrupt_pdf(&pdf);
        match read_pdf_manifest_chain(&pdf) {
            Err(DocumentReadError::Unreadable(_)) => {}
            other => panic!(
                "expected a read error, got {:?}",
                other.map(|c| c.is_some())
            ),
        }
    }

    #[test]
    fn pdf_read_errors_are_classified_by_type() {
        assert_eq!(
            classify_document_read_error(c2pa::Error::JumbfNotFound),
            None
        );
        assert_eq!(
            classify_document_read_error(c2pa::Error::NotImplemented(
                "c2pa-rs only supports reading PDFs with one manifest".into()
            )),
            Some(DocumentReadError::MultipleManifests)
        );
        assert!(matches!(
            classify_document_read_error(c2pa::Error::NotImplemented(
                "PDF manifest is present but its byte range can't be located".into()
            )),
            Some(DocumentReadError::Unreadable(_))
        ));
        // A message that merely mentions "not found" is still an error here.
        assert!(matches!(
            classify_document_read_error(c2pa::Error::InvalidAsset("object not found".into())),
            Some(DocumentReadError::Unreadable(_))
        ));
        assert!(matches!(
            classify_document_read_error(c2pa::Error::PdfReadError),
            Some(DocumentReadError::Unreadable(_))
        ));
    }

    #[test]
    fn pdf_read_error_messages_are_plain_english() {
        assert_eq!(
            DocumentReadError::Unreadable("x".into()).user_message(),
            "Content Credentials could not be read from this PDF, so this result cannot \
             say whether it has any."
        );
        assert_eq!(
            DocumentReadError::MultipleManifests.user_message(),
            "This PDF holds more than one set of Content Credentials, which Jura Trace \
             cannot read yet, so this result cannot say whether they are valid."
        );
    }

    #[test]
    fn pdf_signing_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let pdf = dir.path().join("doc.pdf");
        write_tiny_pdf(&pdf);
        let out = dir.path().join("doc_signed.pdf");
        let (cert, key) = ensure_certificate(dir.path()).unwrap();
        for action in [SignAction::Created, SignAction::Published] {
            let err = sign_file_how(
                &pdf,
                &out,
                "Someone",
                None,
                action,
                Some(&HowMade::new(SourceKind::Capture, None)),
                None,
                &cert,
                &key,
                None,
            )
            .unwrap_err();
            assert_eq!(err, PDF_SIGNING_REFUSAL);
            assert!(!out.exists());
        }
        // Renaming it does not help: the format is read from the bytes.
        let renamed = dir.path().join("doc.jpg");
        std::fs::copy(&pdf, &renamed).unwrap();
        assert_eq!(
            signing_refusal(&renamed).as_deref(),
            Some(PDF_SIGNING_REFUSAL)
        );
    }

    /// The guard reads formats from magic bytes: a JPEG passes, and a WAV
    /// and a GIF are refused with one sentence (v1.3.0).
    #[test]
    fn signing_guard_passes_jpeg_and_refuses_wav_and_gif() {
        let dir = tempfile::tempdir().unwrap();
        let jpg = dir.path().join("a.jpg");
        image::RgbImage::from_fn(16, 16, |x, y| image::Rgb([x as u8, y as u8, 1]))
            .save(&jpg)
            .unwrap();
        assert_eq!(signing_refusal(&jpg), None);

        // A canonical 44-byte header and a few silent samples.
        let mut wav = b"RIFF".to_vec();
        wav.extend(44u32.to_le_bytes());
        wav.extend(b"WAVEfmt ");
        wav.extend(16u32.to_le_bytes());
        wav.extend(1u16.to_le_bytes()); // PCM
        wav.extend(1u16.to_le_bytes()); // mono
        wav.extend(8000u32.to_le_bytes());
        wav.extend(16000u32.to_le_bytes());
        wav.extend(2u16.to_le_bytes());
        wav.extend(16u16.to_le_bytes());
        wav.extend(b"data");
        wav.extend(8u32.to_le_bytes());
        wav.extend([0u8; 8]);
        let p = dir.path().join("a.wav");
        std::fs::write(&p, wav).unwrap();
        assert_eq!(signing_refusal(&p).as_deref(), Some(FORMAT_SIGNING_REFUSAL));

        let gif = dir.path().join("a.gif");
        std::fs::write(&gif, b"GIF89a\x01\x00\x01\x00\x00\x00\x00;").unwrap();
        assert_eq!(
            signing_refusal(&gif).as_deref(),
            Some("Jura Trace signs JPEG, PNG, TIFF and WebP images only.")
        );
    }

    /// HEIC and MP4 headers, read from their bytes as HEIF and MP4 and
    /// refused for signing (v1.3.0). The same bytes are sent to the REST
    /// route in `tests/api_integration.rs`.
    #[test]
    fn signing_guard_refuses_heic_and_mp4_read_as_such() {
        let dir = tempfile::tempdir().unwrap();
        let mut heic = vec![0, 0, 0, 0x18];
        heic.extend(b"ftypheic\0\0\0\0mif1heic");
        let mut mp4 = vec![0, 0, 0, 0x18];
        mp4.extend(b"ftypisom\0\0\x02\0isomiso2");
        for (name, bytes, content, mime) in [
            (
                "p",
                heic,
                crate::format_router::ContentType::Image,
                "image/heif",
            ),
            (
                "v",
                mp4,
                crate::format_router::ContentType::Video,
                "video/mp4",
            ),
        ] {
            let path = dir.path().join(name);
            std::fs::write(&path, bytes).unwrap();
            let info = crate::format_router::detect(&path);
            assert_eq!(
                (info.content_type, info.mime_type.as_str()),
                (content, mime)
            );
            assert_eq!(
                signing_refusal(&path).as_deref(),
                Some(FORMAT_SIGNING_REFUSAL)
            );
        }
    }
}

/// B7, option 1: an Interim Trust List credential time-stamped on or after
/// the list was frozen is marked, and nothing else is.
#[cfg(test)]
mod interim_freeze_tests {
    use super::*;

    fn manifest(trust: &str, signed_at: Option<&str>, ts_code: Option<&str>) -> ManifestInfo {
        let mut checks = vec![serde_json::json!({
            "code": "claimSignature.validated", "outcome": "pass"
        })];
        if let Some(code) = ts_code {
            checks.push(serde_json::json!({ "code": code, "outcome": "pass" }));
        }
        serde_json::from_value(serde_json::json!({
            "assertions": [],
            "isValid": true,
            "validAtSigning": true,
            "trustSource": trust,
            "signedAt": signed_at,
            "validationChecks": checks,
        }))
        .expect("manifest json")
    }

    #[test]
    fn interim_signer_time_stamped_after_the_freeze_is_marked() {
        for code in ["timeStamp.trusted", "timeStamp.validated"] {
            let m = manifest(
                "interim-trust-list",
                Some("2026-03-02T10:00:00+00:00"),
                Some(code),
            );
            assert!(signed_after_interim_freeze(&m), "{code}");
        }
        // The freeze instant itself counts.
        let m = manifest(
            "interim-trust-list",
            Some("2026-01-01T00:00:00Z"),
            Some("timeStamp.trusted"),
        );
        assert!(signed_after_interim_freeze(&m));
    }

    #[test]
    fn signed_before_the_freeze_is_not_marked() {
        let m = manifest(
            "interim-trust-list",
            Some("2025-12-31T23:59:59+00:00"),
            Some("timeStamp.trusted"),
        );
        assert!(!signed_after_interim_freeze(&m));
        // An offset that puts it before midnight UTC.
        let m = manifest(
            "interim-trust-list",
            Some("2026-01-01T00:30:00+01:00"),
            Some("timeStamp.trusted"),
        );
        assert!(!signed_after_interim_freeze(&m));
    }

    #[test]
    fn without_a_trusted_time_stamp_nothing_is_said() {
        let m = manifest(
            "interim-trust-list",
            Some("2026-03-02T10:00:00+00:00"),
            None,
        );
        assert!(!signed_after_interim_freeze(&m));
        let m = manifest("interim-trust-list", None, Some("timeStamp.trusted"));
        assert!(!signed_after_interim_freeze(&m));
    }

    #[test]
    fn other_trust_sources_are_not_marked() {
        for trust in ["c2pa-trust-list", "other", "none"] {
            let m = manifest(
                trust,
                Some("2026-03-02T10:00:00+00:00"),
                Some("timeStamp.trusted"),
            );
            assert!(!signed_after_interim_freeze(&m), "{trust}");
        }
    }

    #[test]
    fn the_flag_is_serialised_only_when_set() {
        let mut m = manifest("interim-trust-list", None, None);
        let json = serde_json::to_value(&m).unwrap();
        assert!(json.get("signedAfterInterimFreeze").is_none());
        m.signed_after_interim_freeze = true;
        let json = serde_json::to_value(&m).unwrap();
        assert_eq!(json["signedAfterInterimFreeze"], true);
    }
}
