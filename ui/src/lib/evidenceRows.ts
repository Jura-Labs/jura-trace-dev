// SPDX-License-Identifier: AGPL-3.0-or-later
//
// The four evidence rows at the top of a result (W48-17 P9, design pass
// items 1 to 3). Each row says what was found before any detail: a label,
// one status word from lib/scoring.ts and one sub-line. The wording is the
// approved set in new_wording_for_review.md section 1 (Paul, 6 Dec 2026).
// Pure functions, so every state is unit tested.

import { noScoreKind, noScoreNoCameraDetails, noScoreNotLooked, type NoScoreKind } from './documentMode';
import {
  CREDENTIALS_STATUS,
  DETECTOR_STATUS,
  cardStatusClass,
  credentialsStatusClass,
  type CheckState,
  type CredentialsRowState,
} from './scoring';
import { PDF_DETAILS_NOT_READ, PDF_DETAILS_NOT_RECORDED, pdfDetailsLine } from './pdfDetails';
import type { DeclaredAiLabel, DeclaredAiLabels, PdfProvenance, VerificationResult } from './types';

export type EvidenceRowId = 'credentials' | 'editing' | 'ai' | 'file';

export interface EvidenceRow {
  id: EvidenceRowId;
  label: string;
  status: string;
  statusClass: string;
  subLine: string;
  /** Extra lines under the sub-line (credentials only). */
  secondLines: string[];
  /** File details only (v1.3.1): the AI label line. Never changes status. */
  aiLabel?: AiLabelView | null;
}

export interface CredentialsRowInput {
  state: CredentialsRowState;
  /** effectiveTrustSource(): c2pa-trust-list, interim-trust-list, trust-list-unknown, other, none. */
  source?: string | null;
  signer?: string | null;
  declaresAi: boolean;
  partlyUnsigned: boolean;
  sharedCopy: boolean;
  remoteHost?: string | null;
  /**
   * The saved result has no record of which checks ran (results from
   * before detectorsRun was stored). Then "Not checked" may only mean the
   * check was not recorded, so the file type is not blamed.
   */
  checksNotRecorded?: boolean;
}

export interface EditingRowInput {
  state: CheckState;
  ran: number;
  flagged: number;
  deep: boolean;
  engineDown: boolean;
}

export interface AiRowInput {
  deepfake: CheckState;
  clip: CheckState;
  suppressed: boolean;
  credentialsSayAi: boolean;
  metadataSaysAi: boolean;
  engineDown: boolean;
}

export interface FileRowInput {
  state: CheckState;
  /** Titles of the high or critical findings. */
  highFindings: string[];
  /** What a PDF records about itself, when the engine read it. */
  pdf?: PdfProvenance | null;
  /** The saved result has no record of which checks ran (an older result). */
  checksNotRecorded?: boolean;
  /** The AI label line, from aiLabelView(). Null for no line. */
  aiLabel?: AiLabelView | null;
}

export interface EvidenceInput {
  documentMode: boolean;
  /** Which no-score kind, for the wording; a PDF when left out. */
  noScoreKind?: NoScoreKind | null;
  credentials: CredentialsRowInput;
  editing: EditingRowInput;
  ai: AiRowInput;
  file: FileRowInput;
}

export const ROW_LABELS: Record<EvidenceRowId, string> = {
  credentials: 'Content Credentials',
  editing: 'Signs of editing',
  ai: 'Signs of AI',
  file: 'File details',
};


function signerPrefix(signer: string | null | undefined): string {
  return signer ? `Signer: ${signer}. ` : '';
}

export function credentialsSubLine(c: CredentialsRowInput): string {
  switch (c.state) {
    case 'trusted':
      if (c.source === 'c2pa-trust-list') return `${signerPrefix(c.signer)}On the C2PA trust list.`;
      if (c.source === 'interim-trust-list') return `${signerPrefix(c.signer)}On the older Interim Trust List.`;
      return `${signerPrefix(c.signer)}On a trust list. This older result does not say which one.`;
    case 'own':
      return 'Signed on this computer by Jura Trace. Other computers will not recognise the signer.';
    case 'untrusted':
      if (c.source === 'none') return 'Signer not on a trust list, so who signed cannot be confirmed.';
      if (c.source === 'other') return 'Signer not on the C2PA trust list. This does not count as evidence here.';
      return 'This older result does not say whether the signer is on a trust list.';
    case 'invalid':
      return 'The file or its credentials may have changed after signing. They cannot vouch for this file.';
    case 'none':
      return c.sharedCopy
        ? 'This looks like a shared copy. Apps usually remove credentials when a file is shared.'
        : 'Most files have none. This tells you nothing either way.';
    case 'unread':
      return c.remoteHost
        ? 'This file keeps its credentials online, and they could not be fetched.'
        : 'Jura Trace could not read them, so nothing is known either way.';
    case 'not-fetched':
      return 'This file keeps its credentials online. Turn on Enhanced mode to fetch them, then check again.';
    case 'fetched':
      return `Fetched from ${c.remoteHost ?? 'another site'}. Shown below, but not counted in the score in this version.`;
    case 'fetched-invalid':
      return `Fetched from ${c.remoteHost ?? 'another site'}. The credentials do not pass the check, so they cannot vouch for this file.`;
    default:
      return c.checksNotRecorded
        ? 'This older result did not record whether this check ran. Check the file again to see.'
        : 'Jura Trace cannot read Content Credentials in this file type.';
  }
}

function credentialsRow(c: CredentialsRowInput): EvidenceRow {
  const valid = c.state === 'trusted' || c.state === 'own' || c.state === 'untrusted';
  const secondLines: string[] = [];
  if (valid && c.declaresAi) secondLines.push('The credentials say AI was used to make all or part of this.');
  if (c.partlyUnsigned) secondLines.push('Part of this file is not covered by the signature, so that part could have changed.');
  return {
    id: 'credentials',
    label: ROW_LABELS.credentials,
    status: CREDENTIALS_STATUS[c.state],
    statusClass: credentialsStatusClass(c.state, c.declaresAi),
    subLine: credentialsSubLine(c),
    secondLines,
  };
}

function editingRow(e: EditingRowInput, documentMode: boolean, kind: NoScoreKind | null = 'pdf'): EvidenceRow {
  const row = (state: CheckState, subLine: string): EvidenceRow => ({
    id: 'editing',
    label: ROW_LABELS.editing,
    status: DETECTOR_STATUS[state],
    statusClass: cardStatusClass(state),
    subLine,
    secondLines: [],
  });
  if (documentMode) return row('not-run', noScoreNotLooked(kind));
  if (e.state === 'not-run' || e.ran === 0) {
    return row(
      'not-run',
      e.engineDown
        ? 'The Analysis Engine was not running, so these checks did not run.'
        : 'These checks do not run on this file type.',
    );
  }
  if (e.state === 'concern') return row('concern', `${e.flagged} of ${e.ran} checks found an area that differs from the rest.`);
  if (e.state === 'inconclusive') return row('inconclusive', 'The checks gave weak or mixed results.');
  if (!e.deep && e.ran === 1) return row('clear', 'Only 1 check ran (Quick). A Deep check runs 5 more.');
  // Six automatic editing checks in a Deep check; on-demand tools add to it.
  const available = Math.max(e.deep ? 6 : 1, e.ran);
  return row('clear', `${e.ran} of ${available} checks ran (${e.deep ? 'Deep' : 'Quick'}). None found an area to flag.`);
}

function aiRow(a: AiRowInput, documentMode: boolean, kind: NoScoreKind | null = 'pdf'): EvidenceRow {
  const row = (state: CheckState, subLine: string): EvidenceRow => ({
    id: 'ai',
    label: ROW_LABELS.ai,
    status: DETECTOR_STATUS[state],
    statusClass: cardStatusClass(state),
    subLine,
    secondLines: [],
  });
  if (documentMode) return row('not-run', noScoreNotLooked(kind));
  // D7: credentials that declare AI flag the row, whatever the detectors say.
  if (a.credentialsSayAi) return row('concern', "The file's Content Credentials say AI was used.");
  if (a.metadataSaysAi) return row('concern', "The file's own metadata says it was made with an AI tool.");
  if (a.suppressed) {
    return row('not-run', 'Not used for screenshots, scans or documents, where these checks often get it wrong.');
  }
  const ran = [a.deepfake, a.clip].filter((s) => s !== 'not-run');
  if (ran.length === 0) {
    return row(
      'not-run',
      a.engineDown
        ? 'The Analysis Engine was not running, so the AI checks did not run.'
        : 'These checks do not run on this file type.',
    );
  }
  const flagged = ran.filter((s) => s === 'concern').length;
  const clear = ran.filter((s) => s === 'clear').length;
  if (flagged === 2) return row('concern', 'Both AI checks found patterns often seen in AI images.');
  if (flagged === 1 && ran.length === 2) {
    return row('concern', 'One AI check found patterns often seen in AI images. The other did not.');
  }
  if (flagged === 1) return row('concern', 'The AI check found patterns often seen in AI images.');
  if (clear === 2) return row('clear', 'Both AI checks: looks like a camera photo.');
  if (clear === 1 && ran.length === 1) return row('clear', 'The AI check: looks like a camera photo.');
  if (clear === 1) return row('inconclusive', 'One AI check: looks like a camera photo. The other could not tell.');
  return row('inconclusive', 'The AI checks could not tell either way.');
}

function fileRow(f: FileRowInput, documentMode: boolean, kind: NoScoreKind | null = 'pdf'): EvidenceRow {
  const row = (state: CheckState, subLine: string): EvidenceRow => ({
    id: 'file',
    label: ROW_LABELS.file,
    status: DETECTOR_STATUS[state],
    statusClass: cardStatusClass(state),
    subLine,
    secondLines: [],
  });
  if (documentMode && (kind === 'video' || kind === 'audio')) return row('not-run', noScoreNoCameraDetails(kind));
  if (documentMode) {
    // A PDF has document details, not camera details. The word says whether
    // they were read. It is a neutral word: nothing here is flagged or scored.
    const pdfRow = (status: string, subLine: string): EvidenceRow => ({
      ...row('not-run', subLine),
      status,
    });
    if (f.pdf) return pdfRow(CREDENTIALS_STATUS.fetched, pdfDetailsLine(f.pdf));
    if (f.checksNotRecorded) return pdfRow(CREDENTIALS_STATUS['not-checked'], PDF_DETAILS_NOT_RECORDED);
    return pdfRow(CREDENTIALS_STATUS.unread, PDF_DETAILS_NOT_READ);
  }
  switch (f.state) {
    case 'concern':
      if (f.highFindings.length === 1) {
        return row('concern', `${f.highFindings[0].replace(/\.\s*$/, '')}. Open to see why.`);
      }
      return row('concern', `${f.highFindings.length} things in the file details do not fit. Open to see them.`);
    case 'clear':
      return row('clear', 'Camera details found, with nothing out of place. These details are easy to change.');
    case 'inconclusive':
      return row('inconclusive', 'Little camera information. Common after sharing.');
    default:
      return row('not-run', "Jura Trace could not read this file's details.");
  }
}

// ── AI label the file carries about itself (v1.3.1, WS-06b) ──────────
// A line in File details, the PDF report and (as data) the Examination
// Record. It reports what the file says about itself. Anyone can add or
// remove a label, so it never feeds the score, the band or a row's status.
// The lines are the ones Paul approved on 16 Dec 2026.

export const AI_LABEL_FOUND =
  'The file says it was made with AI. Anyone can add or remove this label, so read it with the other evidence.';
export const AI_LABEL_NONE = 'No AI label in this file. A missing label tells you nothing.';
export const AI_LABEL_MORE_THAN_ONE = 'This file has more than one label.';
export const AI_LABEL_DISAGREE = 'This file has more than one label, and they do not agree.';
/** A label is there but its contents are not a standard AI label value. */
export const AI_LABEL_UNREADABLE =
  'The file has an AI label that Jura Trace could not read. Anyone can add or remove this label, so read it with the other evidence.';
export const AI_LABEL_GUESS =
  'A platform marked this as a guess, which is weaker than a label saying it was made by AI.';
export const AI_LABEL_HEADING = 'AI label in the file';

export interface AiLabelView {
  /** `found` when the file carries a label, `none` when the key is absent. */
  state: 'found' | 'none';
  /** The first sentence: the approved line for this state. */
  headline: string;
  /** More than one label, or labels that disagree. Null when neither. */
  agreement: string | null;
  /** Where each label was found, and the provider code lengths. */
  details: string[];
}

const FOUND_IN: Record<string, string> = {
  pngText: 'AIGC label in PNG text',
  pngCompressedText: 'AIGC label in compressed PNG text',
  pngInternationalText: 'AIGC label in PNG text',
  pngAigcChunk: 'AIGC label in a PNG AIGC chunk',
  pngOtherText: 'AIGC label in other PNG text',
  exifUserComment: 'AIGC label in the EXIF user comment',
  exifImageDescription: 'AIGC label in the EXIF image description',
  exifXpComment: 'AIGC label in the EXIF Windows comment',
  xmp: 'AIGC label in XMP',
  xmpOtherNamespace: 'AIGC property in XMP, in an unusual place',
  jpegComment: 'AIGC label in a JPEG comment',
  jpegAppSegment: 'AIGC label in a JPEG data segment',
};

/** Where a label was found, in plain words. An unknown place is still said. */
export function aiLabelPlace(foundIn: string | null | undefined): string {
  return (foundIn && FOUND_IN[foundIn]) || 'AI label in the file metadata';
}

function characters(n: number): string {
  return `${n} ${n === 1 ? 'character' : 'characters'}`;
}

/** Only the length of a provider code is ever shown. */
function codeLine(what: string, code: { length: number } | null | undefined): string | null {
  if (!code || !Number.isFinite(code.length)) return null;
  return `${what} present (${characters(code.length)}, hidden)`;
}

function labelDetails(l: DeclaredAiLabel): string[] {
  const out = [aiLabelPlace(l.foundIn)];
  // The engine turns the standard's three values into words (labelSays).
  if (l.readable && l.labelSays) out.push(`The label says: ${l.labelSays}.`);
  if (l.readable && (l.labelValue === '2' || l.labelValue === '3')) out.push(AI_LABEL_GUESS);
  const producer = codeLine('Provider code', l.contentProducer);
  if (producer) out.push(producer);
  const propagator = codeLine('Sharing platform code', l.contentPropagator);
  if (propagator) out.push(propagator);
  return out;
}

function iptcDetails(d: NonNullable<DeclaredAiLabels['iptcAiFields']>): string[] {
  const out: string[] = [];
  if (d.aiSystemUsed) out.push(`IPTC: AI system used${d.aiSystemUsed.shown ? ` (${d.aiSystemUsed.shown})` : ''}`);
  if (d.aiSystemVersionUsed) {
    out.push(`IPTC: AI system version${d.aiSystemVersionUsed.shown ? ` (${d.aiSystemVersionUsed.shown})` : ''}`);
  }
  if (d.aiPromptInformation) out.push('IPTC: AI prompt information');
  if (d.aiPromptWriterName) out.push('IPTC: AI prompt writer');
  // The block is there with none of the named fields: say where, not what.
  return out.length > 0 ? out : ['IPTC: AI fields'];
}

/**
 * What to say about AI labels for a result, or null for no line at all: a
 * result with no score (PDF, video, audio) and any file that is not an image.
 * The key is read as it comes: absent is "no label", with no second reading.
 */
export function aiLabelView(
  result: Pick<VerificationResult, 'verdict' | 'contentType' | 'declaredAiLabels'> | null | undefined,
): AiLabelView | null {
  if (!result) return null;
  if (noScoreKind(result) !== null) return null;
  if (result.contentType !== 'image') return null;
  const d = result.declaredAiLabels;
  const labels = d?.labels ?? [];
  const iptc = d?.iptcAiFields ?? null;
  if (!d || (labels.length === 0 && !iptc)) {
    return { state: 'none', headline: AI_LABEL_NONE, agreement: null, details: [] };
  }
  // A readable label with a standard value, or an IPTC AI field, says the
  // file was made with AI. A label that is only unreadable, or has a value
  // that is not 1, 2 or 3, does not.
  const says = !!iptc || labels.some((l) => l.readable && !!l.labelValue);
  const several = d.moreThanOneLabel || labels.length > 1;
  // The guess line is said once, however many labels give a 2 or a 3.
  const details = [...new Set(labels.flatMap(labelDetails)), ...(iptc ? iptcDetails(iptc) : [])];
  return {
    state: 'found',
    headline: says ? AI_LABEL_FOUND : AI_LABEL_UNREADABLE,
    agreement: d.labelsDisagree ? AI_LABEL_DISAGREE : several ? AI_LABEL_MORE_THAN_ONE : null,
    details,
  };
}

/** The view as lines of text, for the PDF report. */
export function aiLabelLines(view: AiLabelView): string[] {
  return [view.headline, ...(view.agreement ? [view.agreement] : []), ...view.details];
}

// The label rides on the File details row and leaves its status alone. A
// no-score file never carries it.
function withAiLabel(row: EvidenceRow, input: EvidenceInput): EvidenceRow {
  return input.documentMode || !input.file.aiLabel ? row : { ...row, aiLabel: input.file.aiLabel };
}

/** The four rows, in the order they show. */
export function evidenceRows(input: EvidenceInput): EvidenceRow[] {
  return [
    credentialsRow(input.credentials),
    editingRow(input.editing, input.documentMode, input.noScoreKind ?? 'pdf'),
    aiRow(input.ai, input.documentMode, input.noScoreKind ?? 'pdf'),
    withAiLabel(fileRow(input.file, input.documentMode, input.noScoreKind ?? 'pdf'), input),
  ];
}

/** The host of an online credentials address, never the path. */
export function hostOf(url: string | null | undefined): string | null {
  if (!url) return null;
  try {
    return new URL(url).host || null;
  } catch {
    return null;
  }
}

// ── Score ring (item 3, approved section 2) ─────────────────────────
export const SCORE_LABEL = 'Combined signal score';
export const SCORE_EXPLAINER =
  'One number from the automatic checks and the camera details. Higher means fewer signs of editing or AI. It does not decide for you.';
export const SCORE_LINK_TEXT = 'What goes into this number?';

/**
 * A stored score (0.0 to 1.0) as the whole number shown out of 100. Rounded
 * as the Check page rounds it, and held to 0..100: the stored value can sit
 * a little outside that range, and "-4 out of 100" is not a score.
 */
export function scorePercent(overallTrust: number): number {
  if (!Number.isFinite(overallTrust)) return 0;
  return Math.min(100, Math.max(0, Math.round(overallTrust * 100)));
}

export function scoreOutOf(n: number): string {
  return `${n} out of 100`;
}

export function scoreAriaLabel(n: number, band: string): string {
  return `${SCORE_LABEL} ${scoreOutOf(n)}. ${band}.`;
}
