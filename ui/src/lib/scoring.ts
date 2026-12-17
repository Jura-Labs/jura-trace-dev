// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * Shared scoring helpers used across verify-page detector rows.
 */

/**
 * Maps a continuous detector score in [0, 1] to a Tailwind class
 * expressing the trust signal of that score.
 *
 * Scale boundaries are aligned with the verdict ceiling logic in
 * `src-tauri/src/lib.rs` and the GBM verdict mapping in
 * `sidecar/app/services/deepfake.py` (synthetic at >0.55, authentic
 * at <0.25, inconclusive between).  The class returned here is for
 * visual emphasis only — it does NOT control any verdict logic.
 */
export function forensicScoreClass(score: number): string {
  if (score < 0.3) return 'text-malachite-dark dark:text-malachite-light';
  if (score < 0.6) return 'text-amber-dark dark:text-amber-light';
  return 'text-cinnabar-dark dark:text-cinnabar-light';
}

// ── One state per check (DES-001, DES-004) ───────────────────────────
// The signal-map dot, the card header and the flagged-check counts all
// read from checkState(), so they can never disagree. Inconclusive is
// neutral (flint), never green: only 'clear' may be shown in green.
// Moved from the Check page (W48-17) so other views can share it.

export type CheckState = 'clear' | 'concern' | 'inconclusive' | 'not-run';
export type DotState =
  | 'pass' | 'concern' | 'suspicious' | 'inconclusive' | 'suppressed' | 'not-run' | 'empty-data';

export const PROVENANCE_CHECK_IDS = ['exif_anomaly', 'c2pa'];
export const INTEGRITY_CHECK_IDS = [
  'ela', 'noise', 'copy_move', 'jpeg_ghost', 'segmented_ela',
  'colour_temperature', 'shadow_consistency', 'splice_boundary',
];
export const AI_CHECK_IDS = ['deepfake', 'clip'];

type AiLike = { suspicious?: boolean; verdictLevel?: string } | null | undefined;
type Flagged = { suspicious: boolean } | null | undefined;

/** The parts of a verification result the check states read. */
export interface CheckInput {
  exifAnalysis?: {
    findings?: { severity: string; checkId?: string }[];
    cameraAuthenticityBonus?: number | null;
  } | null;
  imageMetadata?: unknown;
  c2paValid?: boolean | null;
  deepfakeResult?: AiLike;
  clipResult?: AiLike;
  elaResult?: Flagged;
  noiseResult?: Flagged;
  copyMoveResult?: Flagged;
  jpegGhostResult?: Flagged;
  segmentedElaResult?: Flagged;
  colourTemperatureResult?: Flagged;
  shadowConsistencyResult?: Flagged;
  spliceBoundaryResult?: Flagged;
  nprResult?: Flagged;
}

export interface CheckContext {
  /** The AI checks were not suitable for this content type. */
  aiSuppressed: boolean;
  /** Valid Content Credentials state the file was made with generative AI. */
  c2paDeclaresAi: boolean;
  /**
   * Whose signature the valid credentials carry, from `c2paSealState()` in
   * resultWording.ts: 'valid' (a trust list vouches for the signer), 'own'
   * (this install signed it) or 'untrusted' (no trust list vouches for it).
   * Required, so a caller cannot drop the #305 rule by leaving it out;
   * pass null when there are no valid credentials.
   */
  c2paSeal: string | null;
}

export function aiCheckState(r: AiLike): CheckState {
  if (!r) return 'not-run';
  if (r.suspicious === true || r.verdictLevel === 'synthetic') return 'concern';
  if (r.verdictLevel === 'authentic') return 'clear';
  return 'inconclusive';
}

export function integrityResult(result: CheckInput | null | undefined, id: string): Flagged {
  if (!result) return null;
  switch (id) {
    case 'ela': return result.elaResult;
    case 'noise': return result.noiseResult;
    case 'copy_move': return result.copyMoveResult;
    case 'jpeg_ghost': return result.jpegGhostResult;
    case 'segmented_ela': return result.segmentedElaResult;
    case 'colour_temperature': return result.colourTemperatureResult;
    case 'shadow_consistency': return result.shadowConsistencyResult;
    case 'splice_boundary': return result.spliceBoundaryResult;
    case 'npr': return result.nprResult;
    default: return null;
  }
}

/**
 * A file details finding that counts as "Flagged". A file with no camera
 * details at all does not: the engine gives that finding a high severity
 * for its own score, and says in the same breath that it is common for
 * shared copies and not a sign of editing. So the row reads Inconclusive,
 * as it already does for thin details (W48-17, 9 Dec 2026). Display only:
 * the score and the verdict come from the engine and are not changed.
 */
export function isSeriousFinding(f: { severity: string; checkId?: string }): boolean {
  return (f.severity === 'high' || f.severity === 'critical') && f.checkId !== 'no_exif_data';
}

export function checkState(result: CheckInput | null | undefined, id: string, ctx: CheckContext): CheckState {
  if (!result) return 'not-run';
  switch (id) {
    case 'exif_anomaly': {
      if (!result.exifAnalysis) return 'not-run';
      const high = (result.exifAnalysis.findings ?? []).some(isSeriousFinding);
      if (high) return 'concern';
      // Clear only for positive camera evidence: a recognised MakerNote, or
      // Make and Model with the exposure record a camera writes (exposure
      // time, aperture, ISO, focal length, capture time; v1.3.0, Paul,
      // 7 Dec 2026: make and model alone are two fields anyone can type).
      // Thin or missing metadata is common on real and AI images alike,
      // so it is inconclusive, not a concern and never green.
      const meta = result.imageMetadata as Record<string, unknown> | null | undefined;
      const make = meta?.cameraMake ?? meta?.make ?? null;
      const model = meta?.cameraModel ?? meta?.model ?? null;
      const filled = (v: unknown) => typeof v === 'string' && v.trim().length > 0;
      const exposureRecord =
        filled(meta?.exposureTime) &&
        filled(meta?.fNumber) &&
        typeof meta?.iso === 'number' && (meta.iso as number) > 0 &&
        filled(meta?.focalLength) &&
        filled(meta?.datetimeOriginal);
      const cameraBonus = result.exifAnalysis.cameraAuthenticityBonus ?? 0;
      return cameraBonus > 0 || (make && model && exposureRecord) ? 'clear' : 'inconclusive';
    }
    case 'c2pa':
      if (result.c2paValid === false) return 'concern';
      if (result.c2paValid !== true) return 'not-run';
      // Valid credentials that say the file was made with AI are a concern
      // for this question, even though the signature is fine.
      if (ctx.c2paDeclaresAi) return 'concern';
      // Provenance review A1 (#305): valid, but no trust list vouches for
      // the signer. A signature from this install ('own') is not a concern.
      if (ctx.c2paSeal === 'untrusted') return 'concern';
      return 'clear';
    case 'deepfake':
      return ctx.aiSuppressed ? 'not-run' : aiCheckState(result.deepfakeResult);
    case 'clip':
      return ctx.aiSuppressed ? 'not-run' : aiCheckState(result.clipResult);
    default: {
      const r = integrityResult(result, id);
      if (!r) return 'not-run';
      return r.suspicious ? 'concern' : 'clear';
    }
  }
}

/** A card's state: concern if any check raised one, clear only if every check that ran is clear. */
export function cardState(result: CheckInput | null | undefined, ids: string[], ctx: CheckContext): CheckState {
  const ran = ids.map((id) => checkState(result, id, ctx)).filter((st) => st !== 'not-run');
  if (ran.length === 0) return 'not-run';
  if (ran.includes('concern')) return 'concern';
  if (ran.every((st) => st === 'clear')) return 'clear';
  return 'inconclusive';
}

/** The signal-map dot for a check, from checkState(). Red or amber only says how strong the concern is. */
export function dotFor(result: CheckInput | null | undefined, id: string, ctx: CheckContext): DotState {
  if ((id === 'deepfake' || id === 'clip') && ctx.aiSuppressed) return 'suppressed';
  const st = checkState(result, id, ctx);
  if (st === 'clear') return 'pass';
  if (st === 'inconclusive') return 'inconclusive';
  if (st === 'not-run') return 'not-run';
  // Credentials that honestly declare AI are amber; failed ones are red.
  if (id === 'c2pa' && result?.c2paValid === true) return 'concern';
  return 'suspicious';
}

// ── Status words (W48-17 P8, decision 4) ─────────────────────────────
// One map for the card headers and the evidence rows, so the two can never
// disagree. Colour follows principle 1: amber marks Flagged and a signer no
// trust list vouches for, cinnabar marks only a failed signature, lapis marks
// a signature made on this computer. There is no green here: green belongs
// to the band. Not checked is never a warning colour (BL-UX-005).

/** Status words for the detector rows and cards. */
export const DETECTOR_STATUS: Record<CheckState, string> = {
  concern: 'Flagged',
  clear: 'Nothing flagged',
  inconclusive: 'Inconclusive',
  'not-run': 'Not checked',
};

export function cardStatusLabel(st: CheckState): string {
  return DETECTOR_STATUS[st];
}

const NEUTRAL_STATUS = 'text-flint-dark dark:text-flint-light';
const FLAGGED_STATUS = 'text-amber-dark dark:text-amber-light';
const FAILED_STATUS = 'text-cinnabar-dark dark:text-cinnabar-light';
const OWN_STATUS = 'text-lapis dark:text-lapis-light';

export function cardStatusClass(st: CheckState): string {
  return st === 'concern' ? FLAGGED_STATUS : NEUTRAL_STATUS;
}

/**
 * The Content Credentials row, one state per case the person needs told
 * apart. Not derived from checkState('c2pa'): with no credentials that
 * returns 'not-run', which would read "Not checked" when the truth is
 * "Not found".
 */
export type CredentialsRowState =
  | 'trusted'          // valid, signer on a trust list
  | 'own'              // valid, signed by this install
  | 'untrusted'        // valid, no trust list vouches for the signer
  | 'invalid'          // signature or hash fails
  | 'none'             // looked for, none present
  | 'unread'           // present but could not be read, or online and not fetchable
  | 'not-fetched'      // kept online, Standard mode, so not fetched
  | 'fetched'          // kept online, fetched: shown, not scored
  | 'fetched-invalid'  // kept online, fetched, signature fails
  | 'not-checked';     // not looked for (file type, or no record of it)

export interface CredentialsInput {
  c2paValid?: boolean | null;
  detectorsRun?: string[] | null;
  credentials?: { state: string; remoteUrl?: string | null } | null;
  /** The backend's read error: credentials were present but not readable. */
  c2paReadError?: string | null;
}

export function credentialsRowState(
  result: CredentialsInput | null | undefined,
  seal: string | null,
): CredentialsRowState {
  if (!result) return 'not-checked';
  const cr = result.credentials;
  if (cr?.remoteUrl) {
    switch (cr.state) {
      case 'remoteNotFetched': return 'not-fetched';
      case 'valid': return 'fetched';
      case 'invalid': return 'fetched-invalid';
      default: return 'unread';
    }
  }
  if (cr?.state === 'remoteNotFetched') return 'not-fetched';
  if (cr?.state === 'unreadable' || cr?.state === 'remoteUnavailable') return 'unread';
  if (result.c2paValid === false) return 'invalid';
  if (result.c2paValid !== true && result.c2paReadError) return 'unread';
  if (result.c2paValid === true) {
    if (seal === 'valid') return 'trusted';
    if (seal === 'own') return 'own';
    return 'untrusted';
  }
  if (cr?.state === 'none' || (result.detectorsRun ?? []).includes('c2pa')) return 'none';
  return 'not-checked';
}

/** Status words for the Content Credentials row and card. */
export const CREDENTIALS_STATUS: Record<CredentialsRowState, string> = {
  trusted: 'Signature valid',
  own: 'Signature valid',
  untrusted: 'Signature valid',
  invalid: 'Signature failed',
  none: 'Not found',
  unread: 'Could not be read',
  'not-fetched': 'Not checked',
  fetched: 'Found',
  'fetched-invalid': 'Signature failed',
  'not-checked': 'Not checked',
};

/** The signer words that go with "Signature valid". */
export const SIGNER_ON_TRUST_LIST = 'Signer on a trust list';
export const SIGNER_NOT_ON_TRUST_LIST = 'Signer not on a trust list';

export function credentialsStatusLabel(st: CredentialsRowState): string {
  return CREDENTIALS_STATUS[st];
}

/**
 * Colour for the credentials status. Valid credentials that say AI was used
 * are amber, like an unlisted signer (#305); only a failed signature is red.
 */
export function credentialsStatusClass(st: CredentialsRowState, declaresAi = false): string {
  if (st === 'invalid' || st === 'fetched-invalid') return FAILED_STATUS;
  if (st === 'untrusted') return FLAGGED_STATUS;
  if ((st === 'trusted' || st === 'own') && declaresAi) return FLAGGED_STATUS;
  if (st === 'own') return OWN_STATUS;
  return NEUTRAL_STATUS;
}

/** Every status word in use, for the design-rules guard and the vocabulary. */
export const ALL_STATUS_WORDS: readonly string[] = [
  ...new Set([...Object.values(DETECTOR_STATUS), ...Object.values(CREDENTIALS_STATUS)]),
  SIGNER_ON_TRUST_LIST,
  SIGNER_NOT_ON_TRUST_LIST,
];

/**
 * The weight JPEG ghost had in the combined signal score, for display only.
 * Mirrors src-tauri/src/verify/trust.rs (JPEG_GHOST_BASE_WEIGHT 0.5 times
 * max(band / 100, 0.3)); 0.5 when the band is unknown. Range 0.15 to 0.5.
 */
export function jpegGhostWeight(band: number | null | undefined): number {
  if (band == null || !Number.isFinite(band)) return 0.5;
  return 0.5 * Math.max(band / 100, 0.3);
}
