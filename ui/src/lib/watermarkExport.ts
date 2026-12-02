// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * What of the Verify watermark check leaves this computer (B1 phase 4b).
 *
 * The register link (file name, dates) and the mark ID are for the person who
 * holds this computer: on screen and in the REST reply only. Exports (the case
 * ZIP, the PDF, the verification record) carry the outcome alone: `state` and
 * `inManifest` (Paul, 2 December 2026). The verification record applies the
 * same rule in Rust (`verification_record::watermark_outcome_only`).
 */

import type { VerificationResult, WatermarkCheck } from './types';

/** The parts of a watermark check an export may carry. */
export type WatermarkOutcome = Pick<WatermarkCheck, 'state' | 'inManifest'>;

/** The check reduced to its outcome. A whitelist, so later fields stay out. */
export function watermarkOutcome(check: WatermarkCheck): WatermarkOutcome {
  return { state: check.state, inManifest: check.inManifest };
}

/** A copy of the result fit for export: the watermark check reduced to its outcome. */
export function withWatermarkOutcomeOnly(result: VerificationResult): VerificationResult {
  if (!result.watermarkCheck) return result;
  return {
    ...result,
    watermarkCheck: watermarkOutcome(result.watermarkCheck) as WatermarkCheck,
  };
}

/** The reader ran on the file, whatever it found. */
export function watermarkReaderRan(check: WatermarkCheck | null | undefined): boolean {
  return check?.state === 'matched' || check?.state === 'notMatched' || check?.state === 'noMark';
}
