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
 * True when a result is shown in document mode: the backend said so, or the
 * result is a document (a PDF; no other document type is analysed).
 */
export function isDocumentMode(
  result: Pick<VerificationResult, 'verdict' | 'contentType'> | null | undefined,
): boolean {
  if (!result) return false;
  return result.verdict?.ceilingApplied === 'documentMode' || result.contentType === 'document';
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
  if (isDocumentMode(result) || isPdfFile(fileName)) {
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
  if (!isDocumentMode(result)) return null;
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
