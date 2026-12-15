// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * Document mode (B5): what the screen, bulk verify and the exports say for
 * a PDF.
 *
 * For a PDF the backend sets `verdict.ceilingApplied === 'documentMode'`.
 * The band then comes from Content Credentials only and there is no score
 * to show: the image checks did not run. Everything a PDF result says lives
 * here, as plain strings and pure functions, so the Check page, the bulk
 * rows, the PDF report and the case ZIP cannot drift apart, and so the rules
 * can be unit tested.
 *
 * Copy rules for this file: never "compliant"; never imply that the C2PA
 * conformance listing covers PDF (the listing's scope is explained in Help); a Producer string is what the file says
 * made it, not where it came from; a signature field has not been checked.
 */
import { PDF_NAME_NOT_READ, cleanPdfText, formatPdfDateTime } from './pdfDetails';
import { pdfDetailGroups, type PdfDetailGroup } from './pdfDocumentDetails';
import type { PdfProvenance, VerdictBand, VerificationResult } from './types';

export const DOCUMENT_MODE_HEADLINE = 'Document mode';

export const DOCUMENT_MODE_SENTENCE =
  'This is a PDF, so Jura Trace checked its structure, its recorded history and any Content Credentials. ' +
  'The image checks did not run, and images inside the PDF were not examined.';

/**
 * The short line on a PDF result. The full account of what the C2PA
 * conformance listing covers lives in Help, not on the result (Paul,
 * 10 Dec 2026): Jura Trace does read Content Credentials in PDFs, and the
 * longer sentence could be read as saying it does not.
 */
export const PDF_CREDENTIALS_HELP_LINE =
  'Content Credentials in PDF files: see Help for what this check covers.';

/** Where the line above links to. */
export const PDF_CREDENTIALS_HELP_HREF = '/help/verify#pdf-content-credentials';

/** The same pointer for the PDF report and the case ZIP, which cannot link. */
export const PDF_CREDENTIALS_REPORT_LINE =
  'Content Credentials in PDF files: see Help in Jura Trace (Checking a file, Content Credentials in PDF files) for what this check covers.';

export const PDF_SIGNATURE_NOT_CHECKED = 'Jura Trace has not checked this signature.';

export const PDF_SIGN_REFUSAL = 'Jura Trace does not sign or watermark PDF files.';

/** How the band is set for a PDF (B5 decision Q1), for the report's methodology block. */
export const DOCUMENT_BAND_RULE =
  'No score. The band comes from Content Credentials, and from whether the file names an AI tool as the software that made it. ' +
  'Credentials that declare AI generation, credentials that are invalid, or a Producer or Creator field that names an AI tool give Low Trust. ' +
  'Valid credentials from a signer on a C2PA trust list give Uncertain at most. Anything else gives Inconclusive.';

/** Scope note at the top of the PDF details panel. */
export const PDF_PANEL_SCOPE_NOTE =
  'What the file records about itself. Anyone who edits a PDF can change these fields, so treat them as leads, not proof.';

/**
 * A neutral note, never a finding. The engine counts cross-reference
 * sections at the end of the file. Office writes two in a single save and
 * "fast web view" files have two by design, so more than one does not show
 * a later edit (research note, 10 Dec 2026). It is not shown in amber.
 */
export const PDF_SAVED_SECTIONS_NOTE =
  'This file has more than one saved section. Office and other tools often write more than one in a single save, ' +
  'so this alone says nothing about editing.';

/** Shown under the Producer and Creator rows. */
export const PDF_PRODUCER_NOTE =
  'Producer and Creator are the software the file names as having made it.';

/** Extensions covered by the C2PA Validator conformance listing. */
const CONFORMANCE_LISTED_EXTENSIONS = ['jpg', 'jpeg', 'png', 'tif', 'tiff', 'webp'];

function extensionOf(nameOrPath: string): string {
  const base = nameOrPath.split(/[\\/]/).pop() ?? '';
  const lastDot = base.lastIndexOf('.');
  if (lastDot <= 0) return '';
  return base.slice(lastDot + 1).toLowerCase();
}

/** True for a name or path ending in `.pdf`, in any case. */
export function isPdfFile(nameOrPath: string): boolean {
  return extensionOf(nameOrPath) === 'pdf';
}

/**
 * Which kind of no-score result this is (v1.3.x): a PDF in document mode
 * (B5), or a video or audio file whose Content Credentials alone were read
 * (`credentialsOnly`). `null` for anything that gets a score.
 */
export type NoScoreKind = 'pdf' | 'video' | 'audio';

export function noScoreKind(
  result: Pick<VerificationResult, 'verdict' | 'contentType'> | null | undefined,
): NoScoreKind | null {
  if (!result) return null;
  const ceiling = result.verdict?.ceilingApplied;
  if (ceiling === 'credentialsOnly') return result.contentType === 'audio' ? 'audio' : 'video';
  if (ceiling === 'documentMode' || result.contentType === 'document') return 'pdf';
  return null;
}

/**
 * True when a result is shown with no score: a PDF in document mode, or a
 * video or audio file read for Content Credentials only. Every screen and
 * export gates on this; the wording that differs by kind comes from the
 * functions below.
 */
export function isDocumentMode(
  result: Pick<VerificationResult, 'verdict' | 'contentType'> | null | undefined,
): boolean {
  return noScoreKind(result) !== null;
}

/** True only for a PDF in document mode (its own record, Producer, pages). */
export function isPdfDocument(
  result: Pick<VerificationResult, 'verdict' | 'contentType'> | null | undefined,
): boolean {
  return noScoreKind(result) === 'pdf';
}

export const CREDENTIALS_ONLY_HEADLINE = 'Content Credentials only';

const CREDENTIALS_ONLY_SENTENCE = {
  video:
    'Not examined for AI or editing. This is a video, so Jura Trace read its Content Credentials only. ' +
    'It did not look at the pictures or the sound.',
  audio:
    'Not examined for AI or editing. This is an audio file, so Jura Trace read its Content Credentials only. ' +
    'It did not listen to the sound.',
} as const;

/** Shown when a video or audio file carries no Content Credentials. */
export const MEDIA_NO_CREDENTIALS_NOTE =
  'Most video and audio shared through messaging apps or social media arrives with its Content Credentials removed, ' +
  'so finding none tells you nothing about the recording itself.';

export const MEDIA_CONFORMANCE_NOTE =
  'Jura Trace is a C2PA Conformant Validator for JPEG, PNG, TIFF and WebP. That listing does not cover video or audio.';

/** How the band is set for video and audio, for the report's methodology block. */
export const MEDIA_BAND_RULE =
  'No score. The band comes from Content Credentials alone. ' +
  'Credentials that declare AI generation, or credentials that are invalid, give Low Trust. ' +
  'Valid credentials from a signer on a C2PA trust list give Uncertain at most. Anything else gives Inconclusive.';

const VIDEO_EXTENSIONS = ['mp4', 'mov'];
const AUDIO_EXTENSIONS = ['m4a'];

/**
 * The no-score kind for a batch row. A row restored from a saved session
 * keeps no result, only that it had no score, so the kind comes from the
 * file name: MP4 and MOV are video, M4A is audio, anything else a PDF.
 */
export function batchNoScoreKind(
  result: Pick<VerificationResult, 'verdict' | 'contentType'> | null | undefined,
  fileName: string,
): NoScoreKind {
  const fromResult = noScoreKind(result);
  if (fromResult) return fromResult;
  const ext = extensionOf(fileName);
  if (VIDEO_EXTENSIONS.includes(ext)) return 'video';
  if (AUDIO_EXTENSIONS.includes(ext)) return 'audio';
  return 'pdf';
}

export function noScoreHeadline(kind: NoScoreKind | null): string {
  return kind === 'video' || kind === 'audio' ? CREDENTIALS_ONLY_HEADLINE : DOCUMENT_MODE_HEADLINE;
}

export function noScoreSentence(kind: NoScoreKind | null): string {
  return kind === 'video' || kind === 'audio' ? CREDENTIALS_ONLY_SENTENCE[kind] : DOCUMENT_MODE_SENTENCE;
}

/**
 * The conformance note for a video or audio result. A PDF gets none: its
 * result points to Help instead (PDF_CREDENTIALS_HELP_LINE, Paul, 10 Dec 2026).
 */
export function noScoreConformanceNote(kind: NoScoreKind | null): string | null {
  return kind === 'video' || kind === 'audio' ? MEDIA_CONFORMANCE_NOTE : null;
}

export function noScoreBandRule(kind: NoScoreKind | null): string {
  return kind === 'video' || kind === 'audio' ? MEDIA_BAND_RULE : DOCUMENT_BAND_RULE;
}

/** "Jura Trace does not look for these in …" for the image-check rows. */
export function noScoreNotLooked(kind: NoScoreKind | null): string {
  return kind === 'video' || kind === 'audio'
    ? 'Jura Trace does not look for these in video or audio files.'
    : 'Jura Trace does not look for these in PDF files.';
}

export function noScoreNoCameraDetails(kind: NoScoreKind | null): string {
  return kind === 'video' || kind === 'audio'
    ? 'Camera details are not read for video or audio files.'
    : 'Camera details are not read for PDF files.';
}

/**
 * The band as words, for a bulk row that has no result to hand (a restored
 * session keeps only the band). Matches `trustLevelLabel` in types.ts.
 */
export function bandLabel(band: VerdictBand | null | undefined): string {
  switch (band) {
    case 'trusted':
      return 'High Trust';
    case 'uncertain':
      return 'Uncertain';
    case 'untrusted':
      return 'Low Trust';
    case 'inconclusive':
      return 'Inconclusive';
    default:
      return 'No band';
  }
}

/** Split dropped paths for Protect: PDFs are refused, everything else goes on. */
export function splitOutPdfs(paths: string[]): { accepted: string[]; refusedPdfs: string[] } {
  const accepted: string[] = [];
  const refusedPdfs: string[] = [];
  for (const p of paths) (isPdfFile(p) ? refusedPdfs : accepted).push(p);
  return { accepted, refusedPdfs };
}

/** True when the file's format is one the conformance listing covers. */
export function isConformanceListedFormat(fileName: string): boolean {
  return CONFORMANCE_LISTED_EXTENSIONS.includes(extensionOf(fileName));
}

/**
 * The methodology lines about the C2PA Validator conformance listing, scoped
 * to the file: the listing is claimed only for JPEG, PNG, TIFF and WebP, a
 * PDF never gets the listing line and is pointed to Help instead, and
 * anything else (HEIC, AVIF, or a name with no extension, such as some URL
 * downloads) gets no line at all.
 */
export function conformanceMethodologyLines(
  fileName: string,
  result: Pick<VerificationResult, 'verdict' | 'contentType'>,
): string[] {
  const kind = noScoreKind(result);
  if (kind === 'video' || kind === 'audio') {
    return [
      'Jura Trace is a C2PA Conformant Validator for JPEG, PNG, TIFF and WebP.',
      'That listing does not cover video or audio.',
    ];
  }
  if (kind === 'pdf' || isPdfFile(fileName)) {
    return [PDF_CREDENTIALS_REPORT_LINE];
  }
  if (isConformanceListedFormat(fileName)) {
    return [
      'Jura Trace is listed on the C2PA Conforming Products List as a Validator-Conformant',
      'Product for JPEG, PNG, TIFF and WebP (recordId 019d8d83-ed1c-787c-920c-8fad67b55cbe).',
    ];
  }
  return [];
}

export interface PdfProvenanceRow {
  label: string;
  value: string;
}

/**
 * The PDF's own record about itself, as label and value pairs, built from
 * the fields rather than the backend's summary string so the wording follows
 * the copy rules above.
 */
export function pdfProvenanceRows(pdf: PdfProvenance): PdfProvenanceRow[] {
  const rows: PdfProvenanceRow[] = [];
  const producer = cleanPdfText(pdf.producer);
  const creator = cleanPdfText(pdf.creator);
  if (pdf.producer) rows.push({ label: 'Producer, as the file states', value: producer || PDF_NAME_NOT_READ });
  if (pdf.creator) rows.push({ label: 'Creator, as the file states', value: creator || PDF_NAME_NOT_READ });
  if (pdf.creationDate) rows.push({ label: 'Created, as the file states', value: formatPdfDateTime(pdf.creationDate) });
  if (pdf.modDate) rows.push({ label: 'Modified, as the file states', value: formatPdfDateTime(pdf.modDate) });
  rows.push({ label: 'Pages', value: String(pdf.pageCount) });
  rows.push({ label: 'PDF version', value: pdf.pdfVersion });
  if (pdf.hasIncrementalSaves) {
    rows.push({ label: 'Saved sections', value: PDF_SAVED_SECTIONS_NOTE });
  }
  // A result that counts the marks shows them in their own group, with what
  // an unapplied mark means. An older result has the yes or no alone.
  if (pdf.hasRedactionAnnotations && !(pdf.redactionMarkCount && pdf.redactionMarkCount > 0)) {
    rows.push({ label: 'Redaction marks', value: 'Present. The text under them may still be in the file.' });
  }
  if (pdf.isPdfA) rows.push({ label: 'PDF/A', value: 'The file declares PDF/A.' });
  // A result that lists the signatures shows them in their own group.
  if (pdf.hasDigitalSignature && !(pdf.signatures && pdf.signatures.length > 0)) {
    rows.push({ label: 'Signature field', value: `Present. ${PDF_SIGNATURE_NOT_CHECKED}` });
  }
  return rows;
}

/** What the trust report's "Document provenance" section shows for a PDF. */
export interface DocumentReportSection {
  heading: 'Document provenance';
  sentence: string;
  /** The backend's plain-English read error, when Content Credentials could not be read. */
  readError: string | null;
  /** Points to Help for what the Content Credentials check covers in a PDF. */
  credentialsNote: string;
  rows: PdfProvenanceRow[];
  /** Present only when there is a Producer or Creator row to explain. */
  producerNote: string | null;
  /**
   * Title, the XMP record, redaction marks and signatures. Without the
   * author and signer names: the report leaves out people's names.
   */
  groups: PdfDetailGroup[];
}

/** The report section for a result in document mode, or null for anything else. */
export function documentReportSection(
  result: Pick<VerificationResult, 'verdict' | 'contentType' | 'pdfProvenance' | 'c2paReadError'>,
): DocumentReportSection | null {
  if (!isPdfDocument(result)) return null;
  const pdf = result.pdfProvenance ?? null;
  return {
    heading: 'Document provenance',
    sentence: DOCUMENT_MODE_SENTENCE,
    readError: result.c2paReadError ?? null,
    credentialsNote: PDF_CREDENTIALS_REPORT_LINE,
    rows: pdf ? pdfProvenanceRows(pdf) : [],
    producerNote: pdf && (pdf.producer || pdf.creator) ? PDF_PRODUCER_NOTE : null,
    groups: pdf ? pdfDetailGroups(pdf, { personal: false }) : [],
  };
}
