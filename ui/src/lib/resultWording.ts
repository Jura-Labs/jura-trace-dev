// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * Result wording that says what a verdict rests on (v1.3.0 A5).
 *
 * BL-CLAIM-007: each headline names its basis. BL-UX-007: a capped score
 * says why. BL-UX-004 and BL-UX-005: missing credentials and an unchecked
 * revocation status are information, not warnings. Core wording approved
 * by Paul, 1 Dec 2026; later additions are listed in PR #267. Kept here so the verify page, the PDF and the tests
 * use the same sentences.
 */

import type { MonitorWatermarkLink } from './types';

export type ScoreCapKind =
  | 'lowResolution'
  | 'deepfakeInconclusive'
  | 'deepfakeSynthetic'
  | 'compositeEvidence'
  | 'selfDeclaredAi'
  | 'selfDeclaredComposite';

export interface ScoreCap {
  kind: ScoreCapKind;
  /** 0.0 to 1.0, the value the score was held to. */
  value: number;
}

export const NO_CREDENTIALS_NOTE =
  'Most images have none, real or AI-made. Credentials are often removed when an image is shared, so their absence tells you nothing either way.';

// Revocation (provenance review A8). Nothing is fetched in any network
// mode: c2pa-rs is configured with `ocsp_fetch` off (its default). It does
// check a certificate status (OCSP) response stored in the credential at
// signing, on this computer, and reports `signingCredential.ocsp.notRevoked`
// or `signingCredential.ocsp.revoked`; otherwise `signingCredential.ocsp.skipped`.
export const REVOCATION_NOT_CHECKED =
  'Revocation: not checked. Jura Trace never contacts certificate authorities, in either network mode.';

export const REVOCATION_NOT_REVOKED =
  'Revocation: the credential carries a certificate status response from when it was signed, which said the signing certificate had not been revoked then. Jura Trace read it on this computer and did not contact the certificate authority, so a later revocation would not show here.';

export const REVOCATION_REVOKED =
  'Revocation: the credential carries a certificate status response, which says the signing certificate was revoked.';

/** The revocation line, chosen from the validation codes c2pa-rs gave. */
export function revocationLine(checks: { code: string }[] | undefined | null): string {
  const has = (code: string) => (checks ?? []).some((c) => c.code === code);
  if (has('signingCredential.ocsp.revoked')) return REVOCATION_REVOKED;
  if (has('signingCredential.ocsp.notRevoked')) return REVOCATION_NOT_REVOKED;
  return REVOCATION_NOT_CHECKED;
}

export interface BasisInput {
  contentType: string | undefined;
  c2paValid: boolean | null | undefined;
  /** Valid Content Credentials that declare AI generation. */
  credentialsDeclareAi: boolean;
  /** Too few checks ran to say anything; the page explains that instead. */
  insufficientSignal: boolean;
  /** The backend's caps; a self-declared one means the file's own metadata spoke. */
  scoreCaps?: ScoreCap[];
}

/** The "based on" line under the headline, or null when it does not apply. */
export function basisLine(i: BasisInput): string | null {
  if (i.contentType !== 'image' || i.insufficientSignal) return null;
  if (i.c2paValid === true && i.credentialsDeclareAi) {
    return 'Based on Content Credentials: they say this was made with an AI tool.';
  }
  // XMP or a manifest's ingredient can declare AI without the active
  // manifest saying so. Never call that "statistical checks only".
  const kinds = new Set((i.scoreCaps ?? []).map((c) => c.kind));
  if (kinds.has('selfDeclaredAi')) {
    return "Based on the file's own metadata: it says this was made with an AI tool.";
  }
  if (kinds.has('selfDeclaredComposite')) {
    return "Based on the file's own metadata: it says parts of this were made or changed with AI.";
  }
  if (i.c2paValid === true) return 'Based on Content Credentials and our statistical checks.';
  if (i.c2paValid === false) {
    return 'Based on our statistical checks only. The Content Credentials did not pass validation.';
  }
  return 'Based on our statistical checks only. No Content Credentials were found.';
}

/** One plain sentence per cap that set the score. */
export function scoreCapLine(cap: ScoreCap): string {
  const at = `Capped at ${Math.round(cap.value * 100)}`;
  switch (cap.kind) {
    case 'lowResolution':
      return `${at} because this image is small (under 1 megapixel, or under 768 pixels on its shorter side). Jura Trace does not give a small image a high score.`;
    case 'deepfakeInconclusive':
      return `${at} because the AI checks could not tell either way.`;
    case 'deepfakeSynthetic':
      return `${at} because the AI checks found patterns often seen in AI images.`;
    case 'compositeEvidence':
      return `${at} because two regional checks both found signs of editing.`;
    case 'selfDeclaredAi':
      return `${at} because the file's own metadata says it was made with AI.`;
    case 'selfDeclaredComposite':
      return `${at} because the file's own metadata says parts of it were made or changed with AI.`;
  }
}

export function scoreCapLines(caps: ScoreCap[] | undefined): string[] {
  return (caps ?? []).map(scoreCapLine);
}

/**
 * The AI check's own finding, shown first when the score is capped, so two
 * images held to the same score still read differently.
 */
export function aiCheckLead(
  verdictLevel: string | undefined,
  confidence: string | undefined
): string | null {
  const conf = confidence && confidence !== 'unknown' ? ` (${confidence} confidence)` : '';
  if (verdictLevel === 'authentic') return `AI check: looks like a camera photo${conf}`;
  if (verdictLevel === 'synthetic') return `AI check: found patterns often seen in AI images${conf}`;
  if (verdictLevel === 'inconclusive') return 'AI check: could not tell';
  return null;
}

/**
 * When the trust lists in this build were fetched (v1.3.0 A2, BL-C2PA-001),
 * so a reader knows how current "untrusted" is. Null for older results.
 */
export function trustListLine(fetched: string | undefined | null): string | null {
  if (!fetched || !/^\d{4}-\d{2}-\d{2}$/.test(fetched)) return null;
  const date = new Date(`${fetched}T00:00:00Z`).toLocaleDateString('en-GB', {
    day: 'numeric',
    month: 'long',
    year: 'numeric',
    timeZone: 'UTC',
  });
  return `Trust list: the C2PA trust list held on this device, fetched ${date}. A signer added after that date shows as not trusted.`;
}

// ── Shared copies (v1.3.0 provenance review A5) ──────────────────────
// A messaging-app or social copy has lost the camera details, location and
// credentials that could show where it came from. Said where a clean copy
// lands: the "No positive provenance signal" note.

export const SHARED_COPY_NOTE =
  'This looks like a shared copy. Messaging apps and social platforms shrink photos, re-compress them and remove the camera details, location and Content Credentials, so a shared copy cannot show where it came from. If the source matters, ask the sender for the original file, or for the photo sent as a document, which many apps send unchanged.';

/**
 * True when the backend's `credentials.probablyStripped` is set: a JPEG photo
 * with no Content Credentials and no EXIF block, the mark of most shared
 * copies. PNG, WebP and other formats never qualify (Paul, 5 Dec): they often
 * had no camera details to lose. Results saved before v1.3.0 have no
 * `credentials` block and get no note.
 */
export function looksLikeSharedCopy(
  credentials: { probablyStripped?: boolean } | null | undefined
): boolean {
  return credentials?.probablyStripped === true;
}

// ── Signer trust (v1.3.0 provenance review A1) ───────────────────────
// A valid credential says the file has not changed since it was signed. It
// says who signed only when a trust list vouches for the signer: anyone can
// put any name in a self-signed certificate. As elsewhere on the page, only
// positive trust counts.
//
// A credential made by this install's own Sovereign CA gets its own label
// (Paul's decision F1, 5 Dec 2026): it counts as evidence on this computer,
// unlike any other self-signed credential. The backend sets
// `signedByThisInstall` from the signing certificate, not from the claim
// generator name, which anyone can write.

export type C2paSealState = 'valid' | 'own' | 'untrusted' | 'invalid' | 'none';

/** The L1 line for a credential this install made. */
export const OWN_INSTALL_LINE =
  "Signed on this computer by Jura Trace. The certificate is this install's own, so on other computers the signer shows as not on a trust list.";

/** The provenance card status for a credential this install made. */
export const OWN_INSTALL_SHORT = 'Valid, signed on this computer';

/**
 * The trust source, falling back to the validation codes for results saved
 * before `trustSource` existed: c2pa-rs's `signingCredential.trusted` means
 * a list vouched (which one is not known), `.untrusted` means none did.
 * The first is 'trust-list-unknown', not 'other': 'other' means an anchor
 * on neither list (amber), which those older results never recorded.
 */
export function effectiveTrustSource(
  m: { trustSource?: string | null; validationChecks?: { code: string }[] } | null | undefined
): string | undefined {
  if (!m) return undefined;
  if (m.trustSource) return m.trustSource;
  const has = (code: string) => (m.validationChecks ?? []).some((c) => c.code === code);
  if (has('signingCredential.trusted')) return 'trust-list-unknown';
  if (has('signingCredential.untrusted')) return 'none';
  return undefined;
}

/**
 * True only when the C2PA or Interim trust list vouches for the signer. A
 * certificate trusted by some other anchor ('other') does not count: only a
 * trust-listed signer, or this install's own credential, is evidence (Paul,
 * 5 Dec), so its seal is amber, not green.
 */
export function signerTrusted(source: string | undefined | null): boolean {
  return (
    source === 'c2pa-trust-list' ||
    source === 'interim-trust-list' ||
    source === 'trust-list-unknown'
  );
}

/**
 * The Content Credentials seal state: green only for a trusted signer, its
 * own state for one this install made, amber for any other.
 */
export function c2paSealState(
  c2paValid: boolean | null | undefined,
  source: string | undefined | null,
  signedByThisInstall = false
): C2paSealState {
  if (c2paValid === true) {
    if (signerTrusted(source)) return 'valid';
    return signedByThisInstall ? 'own' : 'untrusted';
  }
  if (c2paValid === false) return 'invalid';
  return 'none';
}

export const UNTRUSTED_SIGNER_LINE =
  'Content Credentials present; the signer is not on a trust list, so who signed cannot be confirmed.';

/**
 * c2pa-rs accepted the signer, but Jura Trace could not match its chain to
 * the C2PA or Interim list (another anchor, or no chain to compare).
 */
export const OTHER_ANCHOR_SIGNER_LINE =
  'Content Credentials present; Jura Trace could not match the signing certificate to the C2PA or Interim trust list, so who signed cannot be confirmed and it does not count as evidence.';

/** Older results carry no trust source, so do not say "not on a trust list". */
export const UNKNOWN_SIGNER_TRUST_LINE =
  'Content Credentials present; Jura Trace could not tell whether the signer is on a trust list, so who signed cannot be confirmed.';

/** The L1 line for a valid credential that no trust list vouches for. */
export function untrustedSignerLine(source: string | undefined | null): string {
  if (source === 'other') return OTHER_ANCHOR_SIGNER_LINE;
  return source === 'none' ? UNTRUSTED_SIGNER_LINE : UNKNOWN_SIGNER_TRUST_LINE;
}

/**
 * The PDF report's validation summary line for an intact signature that no
 * trust list vouches for. Same reasons as `untrustedSignerLine`, so a reader
 * never sees a plain pass for a signer nobody has checked.
 */
export function untrustedSignatureLine(source: string | undefined | null): string {
  if (source === 'other')
    return 'Signature intact, but Jura Trace could not match the signer to the C2PA or Interim trust list, so who signed cannot be confirmed.';
  return source === 'none'
    ? 'Signature intact, but no trust list vouches for the signer, so who signed cannot be confirmed.'
    : 'Signature intact, but Jura Trace could not tell whether a trust list vouches for the signer, so who signed cannot be confirmed.';
}

/**
 * B7, option 1: the signer is on the Interim Trust List only and a trusted
 * time-stamp puts the signing on or after the list was frozen. Neutral and
 * amber: the signer is still trusted. Same text as the API summary
 * (`c2pa::INTERIM_FREEZE_LINE`).
 */
export const INTERIM_FREEZE_LINE =
  'Signed after the Interim Trust List was frozen (1 January 2026); the CAI keeps interim certificates valid for older content and asks readers to show them apart.';

/** The PDF report's validation summary line for this install's own credential. */
export const OWN_INSTALL_SIGNATURE_LINE =
  "Signature intact, signed on this computer with this install's own certificate, which is not on a trust list.";

/**
 * The provenance card's count (provenance review A9). With no credentials
 * only the EXIF check counted, so "2 of 2 passed" overstated it; a valid
 * credential from an unconfirmed signer passes validation but says so.
 */
export function provenanceCountLine(
  exifConcern: boolean,
  c2paValid: boolean | null | undefined,
  readError: boolean,
  seal: C2paSealState,
  remoteState?: string | null
): string {
  const exifPassed = exifConcern ? 0 : 1;
  if (c2paValid == null && remoteState) {
    // C3: credentials kept online are never counted here, read or not.
    return `${exifPassed} of 1 passed, ${remoteStatusShort(remoteState).toLowerCase()}`;
  }
  if (c2paValid == null) {
    const why = readError ? 'Content Credentials could not be read' : 'no Content Credentials';
    return `${exifPassed} of 1 passed, ${why}`;
  }
  const passed = exifPassed + (c2paValid ? 1 : 0);
  return `${passed} of 2 passed${seal === 'untrusted' ? ', signer not confirmed' : ''}`;
}

/** PDF report Status for a credential (four values, not "Valid" alone). */
export function c2paStatusText(
  isValid: boolean,
  source: string | undefined | null,
  signedByThisInstall = false
): string | null {
  if (!isValid) return null;
  if (signerTrusted(source)) return 'Valid, and the signer is on a trust list';
  if (signedByThisInstall)
    return 'Valid, signed by the Jura Trace install that made this report, with its own certificate, which is not on a trust list';
  if (source === 'other') return 'Valid, but Jura Trace could not match the signer to the C2PA or Interim trust list, so who signed cannot be confirmed';
  return source === 'none'
    ? 'Valid, but the signer is not on a trust list, so who signed cannot be confirmed'
    : 'Valid, but Jura Trace could not tell whether the signer is on a trust list, so who signed cannot be confirmed';
}

/**
 * Which trust list vouches for the signer, in plain words (v1.3.0 A3,
 * BL-C2PA-002). For a signer on no list it says so; null when not known.
 */
export function trustSourceLine(source: string | undefined | null): string | null {
  switch (source) {
    case 'none':
      return 'The signer is not on any trust list held on this device. The name in its certificate has not been checked by anyone.';
    case 'c2pa-trust-list':
      return 'Signed with a certificate on the C2PA trust list.';
    case 'interim-trust-list':
      return 'Signed with a certificate on the older Interim Trust List, which closed in January 2026.';
    case 'trust-list-unknown':
      return 'Signed with a certificate on a trust list. This older result does not record which one.';
    case 'other':
      return 'Jura Trace could not match the signing certificate to the C2PA or Interim trust list, so it does not count as evidence.';
    default:
      return null;
  }
}

// ── Watermark check (B1 phase 4b) ─────────────────────────────────────
// The Verify row for the TrustMark-Q check. A mark counts only when it
// matches the file's Content Credentials or this computer's register; a
// read that matches neither never shows an ID.

export const WATERMARK_IN_MANIFEST =
  "The invisible watermark matches the one recorded in this file's Content Credentials.";

/** Anyone can write a binding into a self-signed manifest, so say when the record is weak. */
export const WATERMARK_MANIFEST_NOT_VALID = 'The Content Credentials that record it are not valid.';
export const WATERMARK_MANIFEST_NOT_TRUSTED =
  'The Content Credentials that record it are not signed with a certificate on a trust list, so anyone could have written them.';

export const WATERMARK_COMPARE_NOTE =
  'Compare the two pictures. Someone could copy a watermark onto a different picture. A match does not change the combined signal score.';

export const WATERMARK_NOT_MATCHED =
  "A possible watermark was read, but it could not be checked against this file's Content Credentials or this computer's register.";

export const WATERMARK_NO_MARK =
  'No watermark found. Watermarks can be lost through heavy cropping, editing or deliberate removal, so a missing watermark tells you nothing.';

export const WATERMARK_NOT_RUN = {
  modelsUnavailable: 'The watermark check did not run because the watermark reader is not installed.',
  sidecarUnavailable: 'The watermark check did not run because the Analysis Engine was not running.',
  readFailed: 'The watermark check did not run because the picture could not be read.',
} as const;

export const WATERMARK_THIS_FILE = 'This file';
export const WATERMARK_REGISTER_THUMBNAIL = 'Register thumbnail';
export const WATERMARK_NO_PREVIEW = 'Preview not available';
/** A match found only in the credentials: there is no register picture to compare. */
export const WATERMARK_MANIFEST_ONLY_NOTE = 'A match does not change the combined signal score.';

export const WATERMARK_NO_THUMBNAIL = 'No thumbnail on this computer';

/** A register date in words, like the rest of the Check page; the raw value if it does not parse. */
export function watermarkDate(raw: string): string {
  const d = new Date(raw);
  if (Number.isNaN(d.getTime())) return raw;
  return d.toLocaleDateString('en-GB', { day: 'numeric', month: 'long', year: 'numeric' });
}

/** The sentence for a match found in this computer's register. */
export function watermarkRegisterLine(fileName: string, markedAt: string, signed: boolean): string {
  const date = watermarkDate(markedAt);
  return signed
    ? `Watermark found. It is linked to signed file ${fileName}, marked on ${date}.`
    : `Watermark found. It is linked to ${fileName}, marked on ${date}. That copy was not signed.`;
}

// ── Watched Locations watermark (B4 part 2) ───────────────────────────
// Shown only for a mark that matched this computer's register or the
// picture's own Content Credentials. Never an ID.

export const MONITOR_WATERMARK_IN_MANIFEST =
  'The watermark in this picture matches its own Content Credentials.';

export const MONITOR_WATERMARK_NOTE =
  "A watermark is shown only when it matches a picture marked on this computer or the picture's own Content Credentials. A missing watermark tells you nothing.";

/** The sentence for a Watched Locations event's watermark link; null when there is none. */
export function monitorWatermarkLine(link: MonitorWatermarkLink | null | undefined): string | null {
  if (!link) return null;
  if ('inManifest' in link) return link.inManifest ? MONITOR_WATERMARK_IN_MANIFEST : null;
  const date = watermarkDate(link.markedAt);
  return link.signed
    ? `Your marked picture is at this address. It is linked to signed file ${link.fileName}, marked on ${date}.`
    : `Your marked picture is at this address. It is linked to ${link.fileName}, marked on ${date}. That copy was not signed.`;
}

/**
 * What to say about the credentials that record a manifest match: null only
 * when they are valid and a trust list vouches for the signer. As on the
 * rest of the page, only positive trust counts: an absent trust source
 * (c2pa-rs said nothing about the signer) reads as not trusted.
 */
export function watermarkManifestCaveat(
  c2paValid: boolean | null | undefined,
  trustSource: string | null | undefined
): string | null {
  if (c2paValid !== true) return WATERMARK_MANIFEST_NOT_VALID;
  if (signerTrusted(trustSource)) return null;
  return WATERMARK_MANIFEST_NOT_TRUSTED;
}

// ── Content Credentials kept online (v1.3.0 C3, decision F3) ─────────
// Fetched in Enhanced mode only. The full sentence comes from the backend
// (`credentials.summary`); these are the short forms for the summary card
// and the seal's accessible name.

export const REMOTE_NOT_FETCHED_SHORT =
  'This file keeps its Content Credentials online, and they were not read because Enhanced mode is off. Switch Enhanced mode on to read them, then check the file again.';

/** Short status for credentials kept online, by `credentials.state`. */
export function remoteStatusShort(state: string | undefined | null): string {
  switch (state) {
    case 'remoteNotFetched':
      return 'Kept online, not read';
    case 'remoteUnavailable':
      return 'Kept online, could not be fetched';
    case 'invalid':
      return 'Kept online, not valid';
    default:
      return 'Kept online, shown but not scored';
  }
}

/** The seal's accessible name for credentials kept online. */
export function remoteSealLabel(state: string | undefined | null): string {
  switch (state) {
    case 'remoteNotFetched':
      return 'Content Credentials kept online, not read because Enhanced mode is off';
    case 'remoteUnavailable':
      return 'Content Credentials kept online could not be fetched';
    default:
      return 'Content Credentials kept online, shown but not counted in the score';
  }
}

// DES-003 (W48-17): one plain next step under the band name on the result
// page. New copy, waiting for Paul's review.
export function nextStepFor(level: string | null | undefined): string | null {
  if (level === 'high') return 'Compare it with your other evidence before you rely on it.';
  if (level === 'medium') return 'Read why below, and try to find the original file.';
  if (level === 'low') return 'Look at what was flagged below, and look for other evidence before you decide.';
  if (level === 'inconclusive') return 'Rely on your other checks. Too few of these ran to help.';
  return null;
}

// VER-049: plain names for the AI classifier's named measurements. The ids
// come from sidecar/app/services/deepfake.py (_heuristic_score). An id not
// listed here is shown as it is.
export const GBM_SIGNAL_LABELS: Record<string, string> = {
  prnu_asymmetry: 'Camera sensor noise pattern',
  benford_divergence: 'Distribution of compression values',
  bitplane_regularity: 'Regularity of the lowest pixel bits',
  ca_absence: 'Missing lens colour fringing',
  channel_correlation: 'Colour channel correlation',
  color_gamut: 'Range of colours',
  cross_channel_noise_corr: 'Noise shared across colour channels',
  demosaicing_traces: 'Camera sensor colour pattern',
  frequency_energy: 'Fine detail energy',
  glcm_texture_structure: 'Texture structure',
  multiscale_gradient: 'Edges at different scales',
  noise_autocorr_tau: 'Noise grain size',
  noise_consistency: 'Noise consistency across the image',
  noise_residual: 'Noise level',
  noise_smoothed_kurtosis: 'Noise shape',
  patch_spectral_variance: 'Detail variation between areas',
  sat_lum_anomaly: 'Saturation and brightness balance',
  sharpness_consistency: 'Sharpness consistency',
  spectral_decay: 'Fall-off of fine detail',
  texture_consistency: 'Texture consistency',
  vae_grid_artefacts: 'Grid pattern left by AI image tools',
  screenshot_detected: 'Looks like a screenshot',
};

export function gbmSignalLabel(id: string): string {
  return GBM_SIGNAL_LABELS[id] ?? id;
}
