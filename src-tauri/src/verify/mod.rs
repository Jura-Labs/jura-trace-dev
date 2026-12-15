//! Verification sub-modules.
//!
//! This module tree holds the building blocks of the verify pipeline.
//!
//! # Sub-modules
//! - [`trust`] — trust-score computation (`compute_trust`, `document_trust`, all named constants).
//!   This is the AGPL reproducibility anchor cited in the methodology page and PDF reports.
//! - [`input_quality`] — pre-pipeline input quality assessment (`assess_input_quality`,
//!   `estimate_jpeg_quality`, `detect_screenshot`).
//! - [`pipeline`] — end-to-end verify orchestration (`verify_content_inner`, `verify_url_inner`).
//! - [`verdict`] — the trust band and its caps (`compute_verdict`), the one place the
//!   score becomes trusted / uncertain / untrusted / inconclusive.
//! - [`credentials`] — the `credentials` block of a result (v1.3.0 C1): one
//!   summary of the Content Credentials with a sentence ready to show.
//! - [`types`] — shared result types (`VerificationResult`, `ThumbnailCheck`, `Provenance`, etc.).
//! - [`ai_labels`] — AI labels a file declares about itself (Chinese GB 45438
//!   label, IPTC 2025.1 AI fields), v1.3.1. Report only; never scored.

pub(crate) mod ai_labels;
pub(crate) mod credentials;
pub(crate) mod input_quality;
pub(crate) mod pipeline;
pub(crate) mod trust;
pub(crate) mod types;
pub(crate) mod verdict;
