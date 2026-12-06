// SPDX-License-Identifier: AGPL-3.0-or-later

//! The `credentials` block of a verify result (v1.3.0 C1, Paul's decision
//! F2): one summary of the file's Content Credentials, with a sentence
//! ready to show, so an API client does not have to rebuild it from
//! `c2paValid`, `c2paManifest`, `c2paReadError` and
//! `c2paRemoteManifestUrl`. Additive: those fields stay as they are.
//!
//! Field names and values are fixed for 1.x once merged. The shape was put
//! to Paul in `jura-brain/inbox/2026-12-05-credentials-block-shape.md`.
//!
//! The block reports; it never feeds the score. A credential fetched
//! online (C3) appears here and nowhere in the scoring inputs.

use serde::{Deserialize, Serialize};

use crate::c2pa::{self, ManifestChain, ManifestInfo, TrustSource};
use crate::verify::pipeline::RemoteCredentials;

/// What is known about the file's Content Credentials.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CredentialsState {
    /// None found in the file, and it points to none online.
    None,
    /// Read, and they pass validation.
    Valid,
    /// Read, or found and damaged, and they do not pass validation.
    Invalid,
    /// Jura Trace could not check them, so nothing is known either way.
    Unreadable,
    /// The file points to credentials kept online and Enhanced mode is off,
    /// so they were not fetched.
    RemoteNotFetched,
    /// Enhanced mode is on and the credentials kept online could not be
    /// fetched.
    RemoteUnavailable,
}

/// Who signed, as far as Jura Trace can tell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SignerStatus {
    /// The signing certificate chains to the C2PA or interim trust list.
    TrustListed,
    /// This install made the credential with its own local CA.
    OwnInstall,
    /// Trusted by an anchor on neither list. Does not count as evidence.
    OtherAnchor,
    /// No trust list vouches for the signer: who signed cannot be confirmed.
    Untrusted,
}

/// The ingredient manifests behind the active one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IngredientSummary {
    /// Ingredient manifests in the chain, all generations.
    pub count: u32,
    /// How many of them do not pass validation.
    pub not_valid: u32,
}

/// The `credentials` block (v1.3.0 C1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CredentialsSummary {
    pub state: CredentialsState,
    /// `null` when no credential was read (`none`, `unreadable`,
    /// `remoteNotFetched`, `remoteUnavailable`, or a damaged store).
    pub signer: Option<SignerStatus>,
    /// The address the file points to for credentials kept online, whether
    /// or not they were fetched. With `state` `valid` or `invalid` it means
    /// they were fetched in Enhanced mode: reported here, not scored.
    pub remote_url: Option<String>,
    /// Why the credentials could not be read, or what happened to the ones
    /// kept online. Same text as `c2paReadError`.
    pub read_error: Option<String>,
    /// `null` when no credential was read.
    pub ingredients: Option<IngredientSummary>,
    /// The credential, or one of its ingredients, says AI made or helped
    /// make the content. The signer's claim, as read.
    pub ai_declared: bool,
    /// A JPEG photo with no credentials and no EXIF block: most likely a
    /// copy whose metadata a messaging app or platform removed. Never set
    /// for PNG, WebP or other formats, which often carry no camera details
    /// in the first place (Paul, 5 Dec).
    pub probably_stripped: bool,
    /// (B7) The signer chains to the Interim Trust List only, and a trusted
    /// time-stamp puts the signing on or after 1 January 2026, when the CAI
    /// froze that list. Reporting only: the signer is still trusted.
    pub signed_after_interim_freeze: bool,
    /// One or two plain-English sentences, ready to show.
    pub summary: String,
}

/// What [`summarise`] reads, all already worked out by the pipeline.
pub(crate) struct CredentialInputs<'a> {
    /// `"image"`, `"document"`, `"video"`, `"audio"`.
    pub content_type: &'a str,
    /// The credentials the file carries, as read.
    pub chain: Option<&'a ManifestChain>,
    /// The pipeline's `c2pa_valid`.
    pub c2pa_valid: Option<bool>,
    /// The pipeline's `c2pa_read_error`.
    pub read_error: Option<&'a str>,
    /// A manifest store is in the file and could not be parsed.
    pub store_damaged: bool,
    pub remote_url: Option<&'a str>,
    /// What became of credentials kept online. `None` when the file points
    /// to none.
    pub remote: Option<&'a RemoteCredentials>,
    /// The file has an EXIF block.
    pub has_exif: bool,
    /// The file's detected MIME type, e.g. `"image/jpeg"`.
    pub mime_type: &'a str,
}

fn signer_status(m: &ManifestInfo) -> SignerStatus {
    match m.trust_source {
        Some(TrustSource::C2paTrustList) | Some(TrustSource::InterimTrustList) => {
            SignerStatus::TrustListed
        }
        _ if m.signed_by_this_install => SignerStatus::OwnInstall,
        Some(TrustSource::Other) => SignerStatus::OtherAnchor,
        _ => SignerStatus::Untrusted,
    }
}

fn manifests(chain: &ManifestChain) -> impl Iterator<Item = &ManifestInfo> {
    std::iter::once(&chain.active).chain(chain.ingredients.iter())
}

/// The same AI declarations the pipeline reads from a chain: an AI tool as
/// claim generator, an AI source type, or a composite with AI parts.
fn chain_declares_ai(chain: &ManifestChain) -> bool {
    manifests(chain).any(|m| {
        m.claim_generator
            .as_deref()
            .and_then(c2pa::detect_ai_generator)
            .is_some()
            || c2pa::detect_ai_from_assertions(&m.assertions).is_some()
            || c2pa::detect_composite_ai_from_assertions(&m.assertions).is_some()
    })
}

fn ingredient_summary(chain: &ManifestChain) -> IngredientSummary {
    let count = chain.ingredients.len();
    let not_valid = chain.ingredients.iter().filter(|m| !m.is_valid).count();
    IngredientSummary {
        count: u32::try_from(count).unwrap_or(u32::MAX),
        not_valid: u32::try_from(not_valid).unwrap_or(u32::MAX),
    }
}

const NONE_LINE: &str = "This file carries no Content Credentials. Most files have none, real \
or AI-made, so this says nothing either way.";

const STRIPPED_LINE: &str = "This file carries no Content Credentials and no camera details, \
which is what a shared copy looks like: messaging apps and platforms usually remove both. Their \
absence says nothing about where the file came from; if the source matters, ask the sender for the \
original file, or for the photo sent as a document, which many apps send unchanged.";

const INVALID_LINE: &str = "This file carries Content Credentials that do not pass validation. \
The file or its credentials may have been changed after signing, so they cannot vouch for it.";

const UNTRUSTED_LINE: &str = "This file carries Content Credentials that pass validation, but \
the signer is not on a trust list, so who signed cannot be confirmed.";

const OTHER_ANCHOR_LINE: &str = "This file carries Content Credentials that pass validation. \
The signer is trusted by a certificate on neither the C2PA nor the interim trust list, so it \
does not count as evidence here.";

const OWN_INSTALL_LINE: &str = "This file carries Content Credentials that pass validation. \
They were signed by the Jura Trace install that checked this file, with its own certificate, \
which is not on a trust list.";

const AI_LINE: &str = "The signer says AI was used to make all or part of this content.";

const FETCHED_LINE: &str = "They are kept online and were fetched because Enhanced mode is on. \
In this version they are shown but do not count towards the score.";

fn trust_listed_line(m: &ManifestInfo) -> String {
    let list = match m.trust_source {
        Some(TrustSource::InterimTrustList) => "the interim C2PA trust list",
        _ => "the C2PA trust list",
    };
    match m
        .signed_by
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(name) => format!(
            "This file carries Content Credentials that pass validation, signed by {name}, \
             which is on {list}. What they say about the file is the signer's account."
        ),
        None => format!(
            "This file carries Content Credentials that pass validation, from a signer on \
             {list}. What they say about the file is the signer's account."
        ),
    }
}

/// The sentence for credentials that were read.
fn read_summary(
    state: CredentialsState,
    m: &ManifestInfo,
    ai_declared: bool,
    fetched: bool,
) -> String {
    let mut out = match (state, signer_status(m)) {
        (CredentialsState::Valid, SignerStatus::TrustListed) => trust_listed_line(m),
        (CredentialsState::Valid, SignerStatus::OwnInstall) => OWN_INSTALL_LINE.to_string(),
        (CredentialsState::Valid, SignerStatus::OtherAnchor) => OTHER_ANCHOR_LINE.to_string(),
        (CredentialsState::Valid, SignerStatus::Untrusted) => UNTRUSTED_LINE.to_string(),
        _ => INVALID_LINE.to_string(),
    };
    if state == CredentialsState::Valid && m.signed_after_interim_freeze {
        out.push(' ');
        out.push_str(c2pa::INTERIM_FREEZE_LINE);
    }
    if ai_declared {
        out.push(' ');
        out.push_str(AI_LINE);
    }
    if fetched {
        out.push(' ');
        out.push_str(FETCHED_LINE);
    }
    out
}

/// Build the `credentials` block. Pure: everything comes from `i`.
pub(crate) fn summarise(i: &CredentialInputs<'_>) -> CredentialsSummary {
    let read_error = i.read_error.map(str::to_string);
    let remote_url = i.remote_url.map(str::to_string);
    let read = |chain: &ManifestChain, state: CredentialsState, fetched: bool| {
        let ai_declared = chain_declares_ai(chain);
        CredentialsSummary {
            state,
            signer: Some(signer_status(&chain.active)),
            remote_url: remote_url.clone(),
            read_error: read_error.clone(),
            ingredients: Some(ingredient_summary(chain)),
            ai_declared,
            probably_stripped: false,
            signed_after_interim_freeze: chain.active.signed_after_interim_freeze,
            summary: read_summary(state, &chain.active, ai_declared, fetched),
        }
    };
    let unread = |state: CredentialsState, summary: String| CredentialsSummary {
        state,
        signer: None,
        remote_url: remote_url.clone(),
        read_error: read_error.clone(),
        ingredients: None,
        ai_declared: false,
        probably_stripped: false,
        signed_after_interim_freeze: false,
        summary,
    };

    if let Some(chain) = i.chain {
        let state = if i.c2pa_valid == Some(true) {
            CredentialsState::Valid
        } else {
            CredentialsState::Invalid
        };
        return read(chain, state, false);
    }
    if i.store_damaged {
        let line = i.read_error.unwrap_or(INVALID_LINE).to_string();
        return unread(CredentialsState::Invalid, line);
    }
    if i.remote_url.is_some() {
        return match i.remote {
            Some(RemoteCredentials::Read(chain)) => {
                let valid = chain.active.is_valid && chain.active.unsigned_bytes.is_none();
                let state = if valid {
                    CredentialsState::Valid
                } else {
                    CredentialsState::Invalid
                };
                read(chain, state, true)
            }
            Some(RemoteCredentials::Damaged) => {
                unread(CredentialsState::Invalid, c2pa::REMOTE_DAMAGED.to_string())
            }
            Some(RemoteCredentials::Unavailable) => unread(
                CredentialsState::RemoteUnavailable,
                c2pa::REMOTE_UNAVAILABLE.to_string(),
            ),
            Some(RemoteCredentials::NotFetchedNoSettings) => unread(
                CredentialsState::RemoteNotFetched,
                c2pa::REMOTE_NOT_FETCHED_NO_SETTINGS.to_string(),
            ),
            Some(RemoteCredentials::NotFetched) | None => unread(
                CredentialsState::RemoteNotFetched,
                c2pa::REMOTE_NOT_FETCHED.to_string(),
            ),
        };
    }
    if let Some(e) = i.read_error {
        return unread(CredentialsState::Unreadable, e.to_string());
    }
    // JPEG only (Paul, 5 Dec): screenshots, graphics and PNG or WebP files
    // often never had camera details, so their absence says nothing there.
    let stripped = i.content_type == "image" && i.mime_type == "image/jpeg" && !i.has_exif;
    let mut out = unread(
        CredentialsState::None,
        if stripped { STRIPPED_LINE } else { NONE_LINE }.to_string(),
    );
    out.probably_stripped = stripped;
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest(valid: bool, trust: Option<TrustSource>, own: bool) -> ManifestInfo {
        let mut m: ManifestInfo = serde_json::from_value(serde_json::json!({
            "claimGenerator": "Test Camera App",
            "assertions": [],
            "isValid": valid,
            "validAtSigning": valid,
            "validationChecks": [],
        }))
        .expect("manifest json");
        m.trust_source = trust;
        m.signed_by_this_install = own;
        m.signed_by = Some("Example News".into());
        m
    }

    fn chain(active: ManifestInfo, ingredients: Vec<ManifestInfo>) -> ManifestChain {
        ManifestChain {
            active,
            ingredients,
            manifest_count: 1,
        }
    }

    fn inputs<'a>() -> CredentialInputs<'a> {
        CredentialInputs {
            content_type: "image",
            chain: None,
            c2pa_valid: None,
            read_error: None,
            store_damaged: false,
            remote_url: None,
            remote: None,
            has_exif: true,
            mime_type: "image/jpeg",
        }
    }

    /// The block never contradicts `c2paValid` for credentials the file
    /// carries: valid only with `Some(true)`, invalid only with
    /// `Some(false)`, every other state only with `None`.
    #[test]
    fn state_agrees_with_c2pa_valid() {
        let trusted = chain(
            manifest(true, Some(TrustSource::C2paTrustList), false),
            vec![],
        );
        let broken = chain(manifest(false, Some(TrustSource::None), false), vec![]);
        let cases: Vec<(CredentialInputs, CredentialsState)> = vec![
            (inputs(), CredentialsState::None),
            (
                CredentialInputs {
                    chain: Some(&trusted),
                    c2pa_valid: Some(true),
                    ..inputs()
                },
                CredentialsState::Valid,
            ),
            (
                CredentialInputs {
                    chain: Some(&broken),
                    c2pa_valid: Some(false),
                    ..inputs()
                },
                CredentialsState::Invalid,
            ),
            // A valid manifest that leaves part of the file unsigned.
            (
                CredentialInputs {
                    chain: Some(&trusted),
                    c2pa_valid: Some(false),
                    ..inputs()
                },
                CredentialsState::Invalid,
            ),
            (
                CredentialInputs {
                    store_damaged: true,
                    c2pa_valid: Some(false),
                    read_error: Some("damaged"),
                    ..inputs()
                },
                CredentialsState::Invalid,
            ),
            (
                CredentialInputs {
                    read_error: Some("could not check"),
                    ..inputs()
                },
                CredentialsState::Unreadable,
            ),
            (
                CredentialInputs {
                    remote_url: Some("https://m.example/a.c2pa"),
                    remote: Some(&RemoteCredentials::NotFetched),
                    read_error: Some(c2pa::REMOTE_NOT_FETCHED),
                    ..inputs()
                },
                CredentialsState::RemoteNotFetched,
            ),
            (
                CredentialInputs {
                    remote_url: Some("https://m.example/a.c2pa"),
                    remote: Some(&RemoteCredentials::Unavailable),
                    read_error: Some(c2pa::REMOTE_UNAVAILABLE),
                    ..inputs()
                },
                CredentialsState::RemoteUnavailable,
            ),
        ];
        for (i, want) in cases {
            let got = summarise(&i);
            assert_eq!(got.state, want);
            match got.state {
                CredentialsState::Valid => assert_eq!(i.c2pa_valid, Some(true)),
                CredentialsState::Invalid => assert_eq!(i.c2pa_valid, Some(false)),
                _ => assert_eq!(i.c2pa_valid, None),
            }
            assert_eq!(got.read_error.as_deref(), i.read_error);
            assert!(!got.summary.is_empty());
        }
    }

    #[test]
    fn signer_labels_follow_the_evidence_rule() {
        let cases = [
            (
                Some(TrustSource::C2paTrustList),
                false,
                SignerStatus::TrustListed,
            ),
            (
                Some(TrustSource::InterimTrustList),
                false,
                SignerStatus::TrustListed,
            ),
            (Some(TrustSource::None), true, SignerStatus::OwnInstall),
            (Some(TrustSource::Other), false, SignerStatus::OtherAnchor),
            (Some(TrustSource::None), false, SignerStatus::Untrusted),
            (None, false, SignerStatus::Untrusted),
        ];
        for (trust, own, want) in cases {
            let c = chain(manifest(true, trust, own), vec![]);
            let got = summarise(&CredentialInputs {
                chain: Some(&c),
                c2pa_valid: Some(true),
                ..inputs()
            });
            assert_eq!(got.signer, Some(want), "{trust:?} own={own}");
        }
    }

    /// Only a trust-listed signer is named; a self-signed name is not
    /// repeated as if it were vouched for.
    #[test]
    fn sentences_attribute_and_name_only_vouched_signers() {
        let listed = chain(
            manifest(true, Some(TrustSource::C2paTrustList), false),
            vec![],
        );
        let s = summarise(&CredentialInputs {
            chain: Some(&listed),
            c2pa_valid: Some(true),
            ..inputs()
        })
        .summary;
        assert!(s.contains("Example News"), "{s}");
        assert!(s.contains("signer's account"), "{s}");

        let own = chain(manifest(true, Some(TrustSource::None), true), vec![]);
        let s = summarise(&CredentialInputs {
            chain: Some(&own),
            c2pa_valid: Some(true),
            ..inputs()
        })
        .summary;
        assert!(
            s.contains("signed by the Jura Trace install that checked"),
            "{s}"
        );

        let untrusted = chain(manifest(true, Some(TrustSource::None), false), vec![]);
        let s = summarise(&CredentialInputs {
            chain: Some(&untrusted),
            c2pa_valid: Some(true),
            ..inputs()
        })
        .summary;
        assert!(!s.contains("Example News"), "{s}");
        assert!(s.contains("cannot be confirmed"), "{s}");
    }

    #[test]
    fn copy_rules_hold_for_every_sentence() {
        let all = [
            NONE_LINE,
            STRIPPED_LINE,
            INVALID_LINE,
            UNTRUSTED_LINE,
            OTHER_ANCHOR_LINE,
            OWN_INSTALL_LINE,
            AI_LINE,
            FETCHED_LINE,
            c2pa::REMOTE_NOT_FETCHED,
            c2pa::REMOTE_UNAVAILABLE,
            c2pa::REMOTE_READ,
            c2pa::REMOTE_DAMAGED,
            c2pa::INTERIM_FREEZE_LINE,
        ];
        let listed = trust_listed_line(&manifest(true, Some(TrustSource::C2paTrustList), false));
        for line in all.iter().copied().chain([listed.as_str()]) {
            let lower = line.to_lowercase();
            for banned in [
                "verif",
                "prove",
                "guarantee",
                "authentic",
                "\u{2014}",
                " - ",
            ] {
                assert!(!lower.contains(banned), "{banned:?} in {line}");
            }
        }
    }

    #[test]
    fn ingredients_and_ai_declarations_are_summarised() {
        let mut ai = manifest(true, Some(TrustSource::None), false);
        ai.claim_generator = Some("DALL-E".into());
        let broken = manifest(false, Some(TrustSource::None), false);
        let c = chain(
            manifest(true, Some(TrustSource::C2paTrustList), false),
            vec![ai, broken],
        );
        let got = summarise(&CredentialInputs {
            chain: Some(&c),
            c2pa_valid: Some(true),
            ..inputs()
        });
        assert_eq!(
            got.ingredients,
            Some(IngredientSummary {
                count: 2,
                not_valid: 1
            })
        );
        assert!(got.ai_declared);
        assert!(
            got.summary.contains("The signer says AI"),
            "{}",
            got.summary
        );
    }

    #[test]
    fn probably_stripped_only_for_images_with_nothing_left() {
        let got = summarise(&CredentialInputs {
            has_exif: false,
            ..inputs()
        });
        assert!(got.probably_stripped);
        assert_eq!(got.summary, STRIPPED_LINE);
        assert!(
            got.summary.contains(
                "ask the sender for the original file, or for the photo sent as a document"
            ),
            "{}",
            got.summary
        );
        assert!(!summarise(&inputs()).probably_stripped);
        assert!(
            !summarise(&CredentialInputs {
                content_type: "document",
                has_exif: false,
                ..inputs()
            })
            .probably_stripped
        );
        for mime in ["image/png", "image/webp", "image/heic", "image/gif"] {
            let got = summarise(&CredentialInputs {
                has_exif: false,
                mime_type: mime,
                ..inputs()
            });
            assert!(!got.probably_stripped, "{mime}");
            assert_eq!(got.summary, NONE_LINE, "{mime}");
        }
        let c = chain(manifest(true, Some(TrustSource::None), false), vec![]);
        assert!(
            !summarise(&CredentialInputs {
                chain: Some(&c),
                c2pa_valid: Some(true),
                has_exif: false,
                ..inputs()
            })
            .probably_stripped
        );
    }

    #[test]
    fn fetched_credentials_say_they_are_not_scored() {
        let c = chain(
            manifest(true, Some(TrustSource::C2paTrustList), false),
            vec![],
        );
        let remote = RemoteCredentials::Read(Box::new(c));
        let got = summarise(&CredentialInputs {
            remote_url: Some("https://m.example/a.c2pa"),
            remote: Some(&remote),
            read_error: Some(c2pa::REMOTE_READ),
            ..inputs()
        });
        assert_eq!(got.state, CredentialsState::Valid);
        assert_eq!(got.signer, Some(SignerStatus::TrustListed));
        assert_eq!(got.remote_url.as_deref(), Some("https://m.example/a.c2pa"));
        assert!(got.summary.contains("do not count towards the score"));

        let got = summarise(&CredentialInputs {
            remote_url: Some("https://m.example/a.c2pa"),
            remote: Some(&RemoteCredentials::Damaged),
            read_error: Some(c2pa::REMOTE_DAMAGED),
            ..inputs()
        });
        assert_eq!(got.state, CredentialsState::Invalid);
        assert_eq!(got.signer, None);
    }

    #[test]
    fn serialises_in_camel_case() {
        let got = serde_json::to_value(summarise(&CredentialInputs {
            remote_url: Some("https://m.example/a.c2pa"),
            remote: Some(&RemoteCredentials::NotFetched),
            read_error: Some(c2pa::REMOTE_NOT_FETCHED),
            ..inputs()
        }))
        .unwrap();
        assert_eq!(got["state"], "remoteNotFetched");
        assert_eq!(got["remoteUrl"], "https://m.example/a.c2pa");
        assert_eq!(got["probablyStripped"], false);
        assert!(got["signer"].is_null());
        assert!(got["ingredients"].is_null());
    }

    #[test]
    fn an_interim_credential_signed_after_the_freeze_says_so() {
        let mut m = manifest(true, Some(TrustSource::InterimTrustList), false);
        m.signed_after_interim_freeze = true;
        let c = chain(m, vec![]);
        let got = summarise(&CredentialInputs {
            chain: Some(&c),
            c2pa_valid: Some(true),
            ..inputs()
        });
        assert_eq!(got.signer, Some(SignerStatus::TrustListed));
        assert!(got.signed_after_interim_freeze);
        assert!(
            got.summary.contains(c2pa::INTERIM_FREEZE_LINE),
            "{}",
            got.summary
        );

        let c = chain(
            manifest(true, Some(TrustSource::InterimTrustList), false),
            vec![],
        );
        let got = summarise(&CredentialInputs {
            chain: Some(&c),
            c2pa_valid: Some(true),
            ..inputs()
        });
        assert!(!got.signed_after_interim_freeze);
        assert!(!got.summary.contains("frozen"), "{}", got.summary);
    }

    /// The 1.x contract (Paul, 5 Dec: camelCase, fixed once merged). Any
    /// change to a key or a value here is a breaking API change.
    #[test]
    fn field_names_and_values_are_pinned() {
        let block = CredentialsSummary {
            state: CredentialsState::Valid,
            signer: Some(SignerStatus::TrustListed),
            remote_url: None,
            read_error: None,
            ingredients: Some(IngredientSummary {
                count: 2,
                not_valid: 1,
            }),
            ai_declared: false,
            probably_stripped: false,
            signed_after_interim_freeze: false,
            summary: String::new(),
        };
        let got = serde_json::to_value(&block).unwrap();
        let mut keys: Vec<&str> = got
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            [
                "aiDeclared",
                "ingredients",
                "probablyStripped",
                "readError",
                "remoteUrl",
                "signedAfterInterimFreeze",
                "signer",
                "state",
                "summary"
            ]
        );
        let ing: Vec<&str> = got["ingredients"]
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        assert_eq!(ing, ["count", "notValid"]);

        let s = |v: CredentialsState| serde_json::to_value(v).unwrap();
        assert_eq!(s(CredentialsState::None), "none");
        assert_eq!(s(CredentialsState::Valid), "valid");
        assert_eq!(s(CredentialsState::Invalid), "invalid");
        assert_eq!(s(CredentialsState::Unreadable), "unreadable");
        assert_eq!(s(CredentialsState::RemoteNotFetched), "remoteNotFetched");
        assert_eq!(s(CredentialsState::RemoteUnavailable), "remoteUnavailable");
        let g = |v: SignerStatus| serde_json::to_value(v).unwrap();
        assert_eq!(g(SignerStatus::TrustListed), "trustListed");
        assert_eq!(g(SignerStatus::OwnInstall), "ownInstall");
        assert_eq!(g(SignerStatus::OtherAnchor), "otherAnchor");
        assert_eq!(g(SignerStatus::Untrusted), "untrusted");
    }
}
