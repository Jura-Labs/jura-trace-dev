// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * C2PA UX Recommendations v1.4 — shared label strings.
 *
 * Single source of truth for the action-label map and the user-facing status
 * strings that appear in the verify page (L1/L2/L3 UI) and in the PDF report.
 *
 * Spec references throughout point at:
 *   https://spec.c2pa.org/specifications/specifications/1.4/ux/UX_Recommendations.html
 *
 * Do not paraphrase these strings locally. If the spec changes, update this
 * file — the PDF and the verify page import from here so they cannot drift.
 */

// ── Action label map (C2PA UX Rec v1.4 §4.3 / Table 3) ────────────────────
//
// Maps c2pa.* action URIs to the consumer-friendly labels the spec prescribes
// in Table 3 "Recommended action labels". British spelling is used for the
// single case the spec is silent on (`c2pa.color_adjustments`) — Rule 6 of
// the Jura Trace house style overrides American spelling in user-facing copy.
// Flag this deviation in the conformance submission letter.
export const C2PA_ACTION_LABELS: Record<string, string> = {
  'c2pa.color_adjustments': 'Colour or exposure edits',
  'c2pa.converted':         'Converted',
  'c2pa.created':           'Created',
  'c2pa.cropped':           'Cropped',
  'c2pa.drawing':           'Drawing edits',
  'c2pa.edited':            'Other edits',
  'c2pa.filtered':          'Filter or style edits',
  'c2pa.opened':            'Opened',
  'c2pa.orientation':       'Changed orientation',
  'c2pa.placed':            'Imported',
  'c2pa.published':         'Published',
  'c2pa.removed':           'Removed',
  'c2pa.repackaged':        'Repackaged',
  'c2pa.resized':           'Resized',
  'c2pa.transcoded':        'Transcoded',
  'c2pa.unknown':           'Unknown edits or activity',
};

// Fallback label for any action URI not listed above.
// Per v1.4 Table 3, `c2pa.unknown` -> "Unknown edits or activity" is the
// correct bucket for unrecognised actions encountered in a real manifest.
export const C2PA_UNKNOWN_ACTION_LABEL = C2PA_ACTION_LABELS['c2pa.unknown'];

/** Look up the consumer-friendly label for a c2pa.* action URI. */
export function c2paActionLabel(action: string | undefined | null): string {
  if (!action) return C2PA_UNKNOWN_ACTION_LABEL;
  return C2PA_ACTION_LABELS[action] ?? C2PA_UNKNOWN_ACTION_LABEL;
}

/**
 * Render an action's `softwareAgent` for display, or null when there is
 * nothing a person could read.
 *
 * C2PA 1.x wrote a bare string ("Adobe Lightroom 7.0"). C2PA 2.x writes a
 * ClaimGeneratorInfoMap object with `name` and optional `version`, and Jura
 * Trace's own signer emits that form (src-tauri/src/c2pa.rs). Interpolating
 * the object printed "Tool: [object Object]" (BL-UX-001). Never fall back to
 * JSON: showing the raw object is the same failure with more characters.
 */
export function formatSoftwareAgent(agent: unknown): string | null {
  if (typeof agent === 'string') {
    const trimmed = agent.trim();
    return trimmed === '' ? null : trimmed;
  }
  if (!agent || typeof agent !== 'object' || Array.isArray(agent)) return null;
  const { name, version } = agent as Record<string, unknown>;
  if (typeof name !== 'string' || name.trim() === '') return null;
  if (typeof version === 'string' && version.trim() !== '') {
    return `${name.trim()} ${version.trim()}`;
  }
  return name.trim();
}

// ── Status strings (C2PA UX Rec v1.4 Table 4) ─────────────────────────────
//
// Table 4 "Warnings and errors" prescribes the exact user-facing message for
// each validation-failure mode. Use these constants rather than inventing
// synonyms.

// ── Data integrity line (validation summary, L3 and PDF) ──────────────────
//
// c2pa-rs can report `assertion.dataHash.match` (pass) and
// `assertion.dataHash.mismatch` (fail) for the same manifest: the bytes it
// hashed match, but the exclusion ranges do not fit the manifest store. In
// David Buchanan's "How to Hack Time, With C2PA" (2 October 2026) one
// exclusion covers the whole file, so the hash is over nothing. Until
// BL-C2PA-004 the summary checked the pass first and showed "file has not
// been modified" under a red "invalid" badge. A fail now always wins.

export type DataIntegrityState =
  | 'confirmed'
  | 'failed'
  | 'not-covered'
  | 'partly-not-covered'
  | 'not-checked';

export const DATA_INTEGRITY_TEXT: Record<DataIntegrityState, string> = {
  'confirmed': 'Data integrity confirmed: the signed content has not changed since signing',
  'failed': 'Data integrity failed: file has been modified since signing',
  'not-covered': 'Data integrity failed: the signature does not cover the image',
  'partly-not-covered': 'Data integrity failed: part of the image is not covered by the signature',
  'not-checked': 'Data hash not checked',
};

export function dataIntegrityState(
  checks: ReadonlyArray<{ code: string; outcome: string; explanation?: string }>,
  unsignedBytes?: number,
): DataIntegrityState {
  const fails = checks.filter(c => c.code.includes('dataHash.mismatch') && c.outcome === 'fail');
  if (fails.length > 0) {
    // c2pa-rs words the exclusion failure "data hash exclusion does not
    // match the manifest location in the asset" (claim.rs, 0.91).
    return fails.some(c => /exclusion/i.test(c.explanation ?? '')) ? 'not-covered' : 'failed';
  }
  // c2pa-rs passes an exact manifest exclusion plus a second range over the
  // pixels, with only an informational code. Trace measures the gap itself
  // (ManifestInfo.unsigned_bytes in src-tauri/src/c2pa.rs).
  if (unsignedBytes !== undefined && unsignedBytes > 0) {
    return 'partly-not-covered';
  }
  if (checks.some(c => c.code === 'assertion.dataHash.match' && c.outcome === 'pass')) {
    return 'confirmed';
  }
  return 'not-checked';
}

/**
 * CAWG identity assertions: who the signer says they are. Jura Trace holds
 * no list of trusted identity issuers, so it cannot check the identity and
 * says so. "Untrusted" alone would read as a fault in the file.
 */
export const CAWG_IDENTITY_TEXT: Record<'notChecked' | 'failed', string> = {
  notChecked:
    'Named identity not checked: Jura Trace has no list of trusted identity issuers',
  failed: 'Named identity failed its own check: its signature or format is not valid',
};

/** Table 4 row 1 — manifest tampered or inaccessible. */
export const C2PA_STATUS_INVALID = 'Content Credential unavailable or invalid';

/** Table 4 row 2 — edits outside a C2PA app. */
export const C2PA_STATUS_UNRECORDED_EDITS =
  'Some edits or activity may not have been recorded';

/** Table 4 row 3 — ingredient may contain hidden layers. */
export const C2PA_STATUS_HIDDEN_LAYERS =
  'May contain layers that are hidden or not visible';

/** Table 4 row 4 — assertion connection issues. */
export const C2PA_STATUS_ASSERTIONS_MISSING =
  'Some assertions may be temporarily missing or invalid due to connection issues';

/** Table 4 row 5 — manifest connection issues. */
export const C2PA_STATUS_MANIFEST_UNAVAILABLE =
  'Content Credential temporarily unavailable due to cloud storage connection issues';

// ── Valid-at-signing (Pixel Camera pattern) ───────────────────────────────
//
// Tri-state extension for expired certificates with trusted timestamps.
// Not in v1.4 by name, but maps to "Valid" in C2PA terms (the signature was
// valid at the time it was applied). Kept distinct from the plain "Valid"
// status so the UI can explain the short-lived-credential nuance.
export const C2PA_STATUS_VALID = 'Valid';
export const C2PA_STATUS_VALID_AT_SIGNING = 'Valid at signing';

/**
 * L3 explainer for the Valid-at-signing state.  Spec-safe wording:
 * "signing certificate has expired" is descriptive language drawn
 * directly from the certificate's notAfter attribute; "trusted
 * timestamp" matches the C2PA core spec §14 time-stamp terminology
 * without reusing the TSA-internal "time-stamp token" vocabulary.
 * Earlier drafts used the term "short-lived certificate", which is
 * not part of the UX Rec vocabulary — kept out of the user-facing
 * copy and flagged in the submission letter as a deliberate deviation
 * from any such invented label.
 */
export const C2PA_MSG_VALID_AT_SIGNING_DETAIL =
  'Signing certificate has expired, but a trusted timestamp confirms the signature was valid at the time of signing.';

/**
 * Compressed Invalid label for tight layouts (header strips, small badges).
 * Near-verbatim compression of the Table 4 string; flag in the submission
 * letter as a layout-driven abbreviation.
 */
export const C2PA_STATUS_INVALID_SHORT = 'Invalid or unavailable';

// ── Training and data mining labels ─────────────────────────────────────────
//
// The four entry kinds, keyed without their prefix. CAWG Training and Data
// Mining 1.1 writes them as `cawg.<kind>` under `cawg.training-mining`, which
// Jura Trace signs from v1.3.0. The older `c2pa.training-mining` with
// `c2pa.<kind>` keys was removed in C2PA 2.0 but is still in files signed
// earlier, by Trace and others, so both are read.
export const C2PA_TRAINING_MINING_REASONS: Record<string, string> = {
  ai_generative_training: 'Generative AI training',
  ai_inference:           'AI inference',
  ai_training:            'General AI training',
  data_mining:            'Data mining',
};

/** True for a training and data mining assertion label, old or current. */
export function isTrainingMiningLabel(label: string): boolean {
  return /^(c2pa|cawg)\.training-mining(\.v\d+)?$/.test(label);
}

/** Human-readable label for a training-mining policy value. */
export function c2paTrainingMiningPolicyLabel(value: string | undefined | null): string {
  switch (value) {
    case 'allowed':     return 'Allowed';
    case 'notAllowed':  return 'Not allowed';
    case 'constrained': return 'Allowed with constraints';
    default:            return 'Not declared';
  }
}

/**
 * Extract the training and data mining policy from a parsed assertion `data`
 * object. Returns a map keyed by entry kind (`ai_training` and so on) with
 * the value `"allowed" | "notAllowed" | "constrained"`. Reads `cawg.` and
 * `c2pa.` keys, and both the `data.entries` and the bare-entries shape. When
 * both prefixes name the same kind, `cawg.` wins.
 */
export function parseTrainingMiningEntries(
  data: unknown,
): Record<string, string> | null {
  if (!data || typeof data !== 'object') return null;
  const obj = data as Record<string, unknown>;
  const entries = (obj.entries as Record<string, unknown> | undefined) ?? obj;
  if (!entries || typeof entries !== 'object') return null;

  const out: Record<string, string> = {};
  for (const kind of Object.keys(C2PA_TRAINING_MINING_REASONS)) {
    for (const prefix of ['cawg', 'c2pa']) {
      const entry = (entries as Record<string, unknown>)[`${prefix}.${kind}`];
      if (entry && typeof entry === 'object' && 'use' in entry) {
        const use = (entry as Record<string, unknown>).use;
        if (typeof use === 'string') {
          out[kind] = use;
          break;
        }
      }
    }
  }
  return Object.keys(out).length > 0 ? out : null;
}
