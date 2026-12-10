// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Wording for what a PDF records about itself, as shown in the File details
// row of a Check result and in the PDF details panel (W48-17, Paul's test of
// 10 Dec 2026: the row said "Not checked" although the document details had
// been read). Display only. Nothing here reads or changes a band, a score or
// a flag. Pure functions, so every state is unit tested.

import { formatCameraDate } from './fileDetails';
import type { PdfProvenance } from './types';

/**
 * A text field from the PDF, made fit to show.
 *
 * The engine reads these fields as UTF-8. A field stored as UTF-16 (Word
 * writes its name that way) arrives with a zero character before every
 * letter, and bytes that are not UTF-8 arrive as the replacement character.
 * For the UTF-16 case the plain letters are kept and the rest is left out;
 * otherwise the characters that cannot be shown are removed. A name in
 * another script can come back empty: callers then say the name could not
 * be read, and never show stray letters as what the file states.
 */
export function cleanPdfText(raw: string | null | undefined): string {
  let text = raw ?? '';
  if (text.startsWith('\uFFFD\uFFFD')) {
    text = Array.from(text.matchAll(/\u0000([ -~])/g), (m) => m[1]).join('');
  }
  return text
    .replace(/[\u0000-\u001F\u007F\uFFFD]/g, '')
    .replace(/\s+/g, ' ')
    .trim();
}

export interface PdfDateParts {
  /** The day in words ("3 March 2025"), or the year when the file gives no day. */
  date: string;
  time: string | null;
  zone: string | null;
  /** Whole days since 1 January 1970 for the date as written. No zone applied. */
  dayNumber: number;
  /** Seconds since 1 January 1970 UTC. Null unless the file gives a time and a zone. */
  instant: number | null;
  hasDay: boolean;
}

/**
 * A date the file wrote, split into the day in words, the time and the time
 * zone. Reads the PDF form ("D:20250303091500+01'00'") and the XMP form
 * ("2025-03-03T09:15:00+01:00"). No time zone is applied to what is shown,
 * so the day never shifts. Null when the text is not a real date.
 */
export function pdfDateParts(raw: string | null | undefined): PdfDateParts | null {
  const text = cleanPdfText(raw);
  let m = text.match(/^(\d{4})-(\d{2})(?:-(\d{2}))?(?:T(\d{2}):(\d{2})(?::(\d{2})(?:\.\d+)?)?)?\s*(Z|[+-]\d{2}:?\d{2})?$/);
  if (!m) {
    m = text.match(/^(?:D:)?(\d{4})(\d{2})?(\d{2})?(\d{2})?(\d{2})?(\d{2})?\s*(Z|[+-]\d{2}(?:'?\d{2})?)?/);
    if (!m) return null;
    // Without the "D:" prefix, a bare number is taken as a date when it has a full day.
    if (!text.startsWith('D:') && m[3] == null) return null;
  }
  const ymd = `${m[1]}-${m[2] ?? '01'}-${m[3] ?? '01'}`;
  const date = formatCameraDate(ymd);
  if (date === ymd) return null; // not a real month or day
  const hasDay = m[2] != null && m[3] != null;
  // A date with no month or day says less than a full day; show the year.
  const shown = hasDay ? date : m[1];
  const time = m[4] != null && m[5] != null ? `${m[4]}:${m[5]}${m[6] != null ? `:${m[6]}` : ''}` : null;
  let zone: string | null = null;
  let offsetMinutes: number | null = null;
  if (m[7] === 'Z') {
    zone = 'UTC';
    offsetMinutes = 0;
  } else if (m[7]) {
    const z = m[7].replace(/[':]/g, '');
    const hours = Number(z.slice(1, 3));
    const minutes = Number(z.slice(3, 5) || '0');
    zone = `UTC${z.slice(0, 3)}:${z.slice(3, 5) || '00'}`;
    offsetMinutes = (z[0] === '-' ? -1 : 1) * (hours * 60 + minutes);
  }
  const dayMs = Date.UTC(Number(m[1]), Number(m[2] ?? '1') - 1, Number(m[3] ?? '1'));
  const dayNumber = Math.round(dayMs / 86_400_000);
  const instant =
    time != null && offsetMinutes != null
      ? dayMs / 1000 + Number(m[4]) * 3600 + Number(m[5]) * 60 + Number(m[6] ?? '0') - offsetMinutes * 60
      : null;
  return { date: shown, time, zone, dayNumber, instant, hasDay };
}

/** "D:20250303091500+01'00'" as "3 March 2025". Null when it is not a date. */
export function formatPdfDate(raw: string | null | undefined): string | null {
  return pdfDateParts(raw)?.date ?? null;
}

/**
 * "D:20250303091500+01'00'" as "3 March 2025, 09:15:00 (UTC+01:00)", for the
 * details panel and the report. Text that is not a date is returned cleaned.
 */
export function formatPdfDateTime(raw: string | null | undefined): string {
  const p = pdfDateParts(raw);
  if (!p) return cleanPdfText(raw);
  if (!p.time) return p.date;
  return `${p.date}, ${p.time}${p.zone ? ` (${p.zone})` : ''}`;
}

function noFullStop(text: string): string {
  return text.replace(/[.\s]+$/, '');
}

/** The file has the field, but nothing of it could be shown. */
export const PDF_NAME_NOT_READ = 'Present, but Jura Trace could not read the name.';

export const PDF_SOFTWARE_NAME_NOT_READ =
  'The file names the software that made it, but Jura Trace could not read the name.';

export const PDF_CAMERA_NOT_APPLICABLE = 'Camera details do not apply to PDF files.';

export const PDF_DETAILS_EASY_TO_CHANGE = 'The file states these details itself, and they are easy to change.';

export const PDF_DETAILS_NOT_READ = `Jura Trace could not read this PDF's document details. ${PDF_CAMERA_NOT_APPLICABLE}`;

export const PDF_DETAILS_NOT_RECORDED =
  `This older result did not record the PDF's document details. Check the file again to see them. ${PDF_CAMERA_NOT_APPLICABLE}`;

/**
 * What the PDF records about itself, as plain sentences for the File
 * details row: the software it names, its dates, its version and length.
 */
export function pdfDetailsLine(pdf: PdfProvenance): string {
  const sentences: string[] = [];

  const creator = noFullStop(cleanPdfText(pdf.creator));
  const producer = noFullStop(cleanPdfText(pdf.producer));
  if (creator && producer && creator.toLowerCase() !== producer.toLowerCase()) {
    sentences.push(`Made with: ${creator} (producer: ${producer}).`);
  } else if (creator || producer) {
    sentences.push(`Made with: ${creator || producer}.`);
  } else if ((pdf.creator ?? '').trim() || (pdf.producer ?? '').trim()) {
    sentences.push(PDF_SOFTWARE_NAME_NOT_READ);
  } else {
    sentences.push('The file does not name the software that made it.');
  }

  const created = formatPdfDate(pdf.creationDate);
  const changed = formatPdfDate(pdf.modDate);
  if (created && changed && created !== changed) sentences.push(`Created ${created}, last changed ${changed}.`);
  else if (created && changed) sentences.push(`Created and last changed ${created}.`);
  else if (created) sentences.push(`Created ${created}.`);
  else if (changed) sentences.push(`Last changed ${changed}.`);

  const version = /^\d+(?:\.\d+)?$/.test(pdf.pdfVersion ?? '') ? `PDF version ${pdf.pdfVersion}` : '';
  const pages = pdf.pageCount > 0 ? `${pdf.pageCount} ${pdf.pageCount === 1 ? 'page' : 'pages'}` : '';
  if (version || pages) {
    const both = [version, pages].filter(Boolean).join(', ');
    sentences.push(`${both.charAt(0).toUpperCase()}${both.slice(1)}.`);
  }

  // The number of saved sections is left to the details panel, as a neutral
  // note. More than one is usual for Word exports (research note,
  // 10 Dec 2026), so the row does not mention it.

  sentences.push(PDF_DETAILS_EASY_TO_CHANGE, PDF_CAMERA_NOT_APPLICABLE);
  return sentences.join(' ');
}
