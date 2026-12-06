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
// Moved from the Verify page (W48-17) so other views can share it.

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
    findings?: { severity: string }[];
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

export function checkState(result: CheckInput | null | undefined, id: string, ctx: CheckContext): CheckState {
  if (!result) return 'not-run';
  switch (id) {
    case 'exif_anomaly': {
      if (!result.exifAnalysis) return 'not-run';
      const high = (result.exifAnalysis.findings ?? []).some(
        (f) => f.severity === 'high' || f.severity === 'critical'
      );
      if (high) return 'concern';
      // Clear only for positive camera evidence: a recognised MakerNote or
      // both Make and Model (they live on imageMetadata). Thin or missing
      // metadata is common on real and AI images alike, so it is
      // inconclusive, not a concern and never green.
      const meta = result.imageMetadata as Record<string, unknown> | null | undefined;
      const make = meta?.cameraMake ?? meta?.make ?? null;
      const model = meta?.cameraModel ?? meta?.model ?? null;
      const cameraBonus = result.exifAnalysis.cameraAuthenticityBonus ?? 0;
      return cameraBonus > 0 || (make && model) ? 'clear' : 'inconclusive';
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

export function cardStatusLabel(st: CheckState): string {
  if (st === 'clear') return 'Clear';
  if (st === 'concern') return 'Concern';
  if (st === 'inconclusive') return 'Inconclusive';
  return 'Not run';
}
