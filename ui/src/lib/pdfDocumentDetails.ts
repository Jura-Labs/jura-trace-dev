// SPDX-License-Identifier: AGPL-3.0-or-later
//
// More of what a PDF records about itself, for the PDF details panel of a
// Check result and the report (W48-17, Paul, 10 Dec 2026): title and author,
// the XMP record beside the document information, redaction marks, and what
// each signature covers.
//
// Display only. Nothing here reads or changes a band, a score or a flag, and
// nothing is shown in amber or red. Every value is what the file states.
// Pure functions, so every state is unit tested.
//
// Personal data: the author and a signer's name are people's names. They are
// shown on the result screen only (`personal: true`). The PDF report leaves
// them out, as it leaves out the camera owner and artist of a photo.

import { cleanPdfText, formatPdfDateTime, pdfDateParts } from './pdfDetails';
import type { PdfProvenance, PdfSignature } from './types';

export interface PdfDetailRow {
  label: string;
  value: string;
}

export interface PdfDetailGroup {
  id: 'names' | 'xmp' | 'history' | 'redaction' | 'signatures';
  heading: string;
  rows: PdfDetailRow[];
  lines: string[];
}

export const PDF_AUTHOR_NOTE =
  'The author name is stored inside the file and goes wherever the file goes. Take care when you share the file.';

export const PDF_XMP_INTRO =
  'A PDF can record its details in two places: its document information, shown above, and an XMP record. ' +
  'The file states both itself.';

export const PDF_DISAGREE_REASON = 'A tool that updates one place and not the other can cause this.';

export const PDF_REDACTION_NOTE = 'The text under them may still be in the file.';

export const PDF_SIGNATURE_CAVEAT =
  'Jura Trace does not check who the signer is or whether their certificate is trusted.';

export const PDF_LATER_SAVE_NOTE = 'A later signature or time stamp is a common reason for a later save.';

function plural(n: number, one: string, many: string): string {
  return `${n.toLocaleString('en-GB')} ${n === 1 ? one : many}`;
}

function normaliseTool(text: string): string {
  return text
    .toLowerCase()
    .replace(/[®™©]/g, '')
    .replace(/\s+/g, ' ')
    .trim();
}

function toolsDisagree(a: string | null | undefined, b: string | null | undefined): boolean {
  const x = normaliseTool(cleanPdfText(a));
  const y = normaliseTool(cleanPdfText(b));
  return x !== '' && y !== '' && x !== y;
}

/**
 * True when two dates the file gives cannot be the same moment. Tools write
 * one place with a local time zone and the other in UTC, or leave out the
 * seconds or the zone, so: with a time and a zone on both sides the moments
 * are compared, with a minute's leeway; otherwise the days are compared,
 * with a day's leeway when a zone is missing.
 */
export function pdfDatesDisagree(a: string | null | undefined, b: string | null | undefined): boolean {
  const x = pdfDateParts(a);
  const y = pdfDateParts(b);
  if (!x || !y || !x.hasDay || !y.hasDay) return false;
  if (x.instant != null && y.instant != null) return Math.abs(x.instant - y.instant) > 60;
  const bothBare = x.zone == null && y.zone == null;
  return Math.abs(x.dayNumber - y.dayNumber) > (bothBare ? 0 : 1);
}

/**
 * One neutral sentence when the document information and the XMP record
 * disagree on the software or the dates. Null when they agree, or when one
 * side does not give the detail.
 */
export function pdfDisagreementLine(pdf: PdfProvenance): string | null {
  const xmp = pdf.xmp;
  if (!xmp) return null;
  const on: string[] = [];
  if (pdfDatesDisagree(pdf.creationDate, xmp.createDate)) on.push('the date it was made');
  if (pdfDatesDisagree(pdf.modDate, xmp.modifyDate)) on.push('the date it was last changed');
  if (toolsDisagree(pdf.creator, xmp.creatorTool) || toolsDisagree(pdf.producer, xmp.producer)) {
    on.push('the software that made it');
  }
  if (on.length === 0) return null;
  const list = on.length === 1 ? on[0] : `${on.slice(0, -1).join(', ')} and ${on[on.length - 1]}`;
  return `The two places a PDF records its details disagree on ${list}. ${PDF_DISAGREE_REASON}`;
}

function sameText(a: string, b: string): boolean {
  return a.trim().toLowerCase() === b.trim().toLowerCase();
}

function namesGroup(pdf: PdfProvenance, personal: boolean): PdfDetailGroup | null {
  const rows: PdfDetailRow[] = [];
  const title = cleanPdfText(pdf.title);
  const author = cleanPdfText(pdf.author);
  if (title) rows.push({ label: 'Title, as the file states', value: title });
  if (personal && author) rows.push({ label: 'Author, as the file states', value: author });
  if (rows.length === 0) return null;
  return {
    id: 'names',
    heading: personal && author ? 'Title and author' : 'Title',
    rows,
    lines: personal && author ? [PDF_AUTHOR_NOTE] : [],
  };
}

function xmpGroup(pdf: PdfProvenance, personal: boolean): PdfDetailGroup | null {
  const xmp = pdf.xmp;
  if (!xmp) return null;
  const rows: PdfDetailRow[] = [];
  const add = (label: string, value: string | null | undefined, format = cleanPdfText) => {
    const shown = format(value);
    if (shown) rows.push({ label, value: shown });
  };
  add('Creator tool', xmp.creatorTool);
  add('Producer', xmp.producer);
  add('Created', xmp.createDate, formatPdfDateTime);
  add('Modified', xmp.modifyDate, formatPdfDateTime);
  add('Details last changed', xmp.metadataDate, formatPdfDateTime);
  add('Document ID', xmp.documentId);
  add('Instance ID', xmp.instanceId);
  // Title and author are repeated when the XMP record gives a different one.
  const title = cleanPdfText(xmp.title);
  if (title && !sameText(title, cleanPdfText(pdf.title))) rows.push({ label: 'Title', value: title });
  const author = cleanPdfText(xmp.author);
  if (personal && author && !sameText(author, cleanPdfText(pdf.author))) rows.push({ label: 'Author', value: author });
  if (rows.length === 0) return null;
  const lines = [PDF_XMP_INTRO];
  const disagree = pdfDisagreementLine(pdf);
  if (disagree) lines.push(disagree);
  return { id: 'xmp', heading: 'The XMP record', rows, lines };
}

function historyGroup(pdf: PdfProvenance): PdfDetailGroup | null {
  const history = pdf.xmp?.history ?? [];
  if (history.length === 0) return null;
  const lines = history.map((e) => {
    const action = cleanPdfText(e.action) || 'entry';
    const agent = cleanPdfText(e.softwareAgent);
    const when = e.when ? formatPdfDateTime(e.when) : '';
    const head = `${action.charAt(0).toUpperCase()}${action.slice(1)}`;
    return `${head}${agent ? ` with ${agent}` : ''}${when ? `, ${when}` : ''}.`;
  });
  if (pdf.xmp?.historyCapped) lines.push(`The file lists more entries. The earliest ${history.length} are shown.`);
  return {
    id: 'history',
    heading: 'History in the XMP record',
    rows: [],
    lines: ['The saves and conversions the file lists for itself. Many tools write no history.', ...lines],
  };
}

/** "3 redaction marks not yet applied. The text under them may still be in the file." */
export function pdfRedactionLine(pdf: PdfProvenance): string | null {
  const n = pdf.redactionMarkCount ?? 0;
  if (n <= 0) return null;
  if (pdf.redactionMarksCapped) {
    return `${n.toLocaleString('en-GB')} or more redaction marks not yet applied. ${PDF_REDACTION_NOTE}`;
  }
  return n === 1
    ? '1 redaction mark not yet applied. The text under it may still be in the file.'
    : `${n.toLocaleString('en-GB')} redaction marks not yet applied. ${PDF_REDACTION_NOTE}`;
}

function redactionGroup(pdf: PdfProvenance): PdfDetailGroup | null {
  const line = pdfRedactionLine(pdf);
  if (!line) return null;
  return {
    id: 'redaction',
    heading: 'Redaction marks',
    rows: [],
    lines: [
      line,
      'A redaction mark is an area marked for removal. The content is removed when the tool applies the mark. ' +
        'Jura Trace does not read what is under a mark.',
    ],
  };
}

/** What one signature covers, from its byte range. */
export function pdfSignatureCoverage(s: PdfSignature): string {
  const what = s.isTimeStamp ? 'time stamp' : 'signature';
  if (s.coveredUpTo == null) return `Jura Trace could not read which part of the file this ${what} covers.`;
  if (s.coversWholeFile) return `This ${what} covers the whole file.`;
  const upTo =
    `This ${what} covers the file up to byte ${s.coveredUpTo.toLocaleString('en-GB')} ` +
    `of ${s.fileLen.toLocaleString('en-GB')}.`;
  if (s.laterSaves <= 0) return `${upTo} Some bytes follow the signed part.`;
  const saves = s.laterSavesCapped
    ? `${s.laterSaves.toLocaleString('en-GB')} or more later saves were added after signing.`
    : `${plural(s.laterSaves, 'later save was', 'later saves were')} added after signing.`;
  return `${upTo} ${saves} ${PDF_LATER_SAVE_NOTE}`;
}

function signaturesGroup(pdf: PdfProvenance, personal: boolean): PdfDetailGroup | null {
  const signatures = pdf.signatures ?? [];
  const empty = pdf.emptySignatureFields ?? 0;
  if (signatures.length === 0 && empty === 0) return null;
  const lines: string[] = [];
  let sigNo = 0;
  let stampNo = 0;
  for (const s of signatures) {
    const name = s.isTimeStamp ? `Time stamp ${++stampNo}` : `Signature ${++sigNo}`;
    const parts = [`${name}: filled.`];
    const signer = cleanPdfText(s.signerName);
    if (personal && signer) parts.push(`Signer name, as the file states: ${signer.replace(/[.\s]+$/, '')}.`);
    if (s.signingTime) parts.push(`Signing time, as the file states: ${formatPdfDateTime(s.signingTime)}.`);
    parts.push(pdfSignatureCoverage(s));
    lines.push(parts.join(' '));
  }
  if (pdf.signaturesCapped) lines.push(`The file has more signatures. The earliest ${signatures.length} are shown.`);
  if (empty > 0) {
    lines.push(
      empty === 1
        ? '1 signature box is empty. An empty box is not a signature.'
        : `${empty.toLocaleString('en-GB')} signature boxes are empty. An empty box is not a signature.`,
    );
  }
  if (signatures.length > 0) lines.push(PDF_SIGNATURE_CAVEAT);
  return { id: 'signatures', heading: 'Signatures', rows: [], lines };
}

/**
 * The extra groups of the PDF details, in the order they show. With
 * `personal: false` (the report) the author and signer names are left out.
 */
export function pdfDetailGroups(pdf: PdfProvenance, opts: { personal: boolean }): PdfDetailGroup[] {
  return [
    namesGroup(pdf, opts.personal),
    xmpGroup(pdf, opts.personal),
    historyGroup(pdf),
    redactionGroup(pdf),
    signaturesGroup(pdf, opts.personal),
  ].filter((g): g is PdfDetailGroup => g !== null);
}
