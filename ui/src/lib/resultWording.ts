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

export const REVOCATION_NOT_CHECKED =
  'Revocation: not checked. Jura Trace does not contact certificate authorities.';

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

/**
 * Which trust list vouches for the signer, in plain words (v1.3.0 A3,
 * BL-C2PA-002). Null when it is not trusted or not known; the untrusted
 * case is already shown elsewhere.
 */
export function trustSourceLine(source: string | undefined | null): string | null {
  switch (source) {
    case 'c2pa-trust-list':
      return 'Signed with a certificate on the C2PA trust list.';
    case 'interim-trust-list':
      return 'Signed with a certificate on the older Interim Trust List, which closed in January 2026.';
    case 'other':
      return 'Signed with a trusted certificate. Jura Trace could not tell which trust list it is on.';
    default:
      return null;
  }
}
