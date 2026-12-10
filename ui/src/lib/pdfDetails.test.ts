// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * What a PDF records about itself, as words for the File details row.
 * The provenance blocks marked "real" are what the engine returned for PDFs
 * made on a Mac for this test (10 Dec 2026), copied as they came back.
 *
 * Run with: cd ui && npm test
 */
import { describe, expect, it } from 'vitest';
import {
  PDF_CAMERA_NOT_APPLICABLE,
  PDF_DETAILS_EASY_TO_CHANGE,
  PDF_DETAILS_NOT_READ,
  PDF_DETAILS_NOT_RECORDED,
  PDF_SOFTWARE_NAME_NOT_READ,
  cleanPdfText,
  formatPdfDate,
  formatPdfDateTime,
  pdfDetailsLine,
} from './pdfDetails';
import type { PdfProvenance } from './types';

const TAIL = `${PDF_DETAILS_EASY_TO_CHANGE} ${PDF_CAMERA_NOT_APPLICABLE}`;

function pdf(over: Partial<PdfProvenance> = {}): PdfProvenance {
  return {
    producer: null,
    creator: null,
    creationDate: null,
    modDate: null,
    pageCount: 1,
    hasDigitalSignature: false,
    hasIncrementalSaves: false,
    hasRedactionAnnotations: false,
    pdfVersion: '1.3',
    isPdfA: false,
    embeddedFontCount: 1,
    summary: '',
    ...over,
  };
}

describe('cleanPdfText', () => {
  it('leaves ordinary text alone', () => {
    expect(cleanPdfText('Adobe PDF Library 17.0')).toBe('Adobe PDF Library 17.0');
    expect(cleanPdfText(null)).toBe('');
  });

  it('recovers the plain letters of a UTF-16 field (real, Word-style name)', () => {
    const raw =
      '\uFFFD\uFFFD\u0000M\u0000i\u0000c\u0000r\u0000o\u0000s\u0000o\u0000f\u0000t\u0000\uFFFD\u0000 \u0000W\u0000o\u0000r\u0000d\u0000 \u0000f\u0000o\u0000r\u0000 \u0000M\u0000i\u0000c\u0000r\u0000o\u0000s\u0000o\u0000f\u0000t\u0000 \u00003\u00006\u00005\u0000 e\uFFFDg,';
    expect(cleanPdfText(raw)).toBe('Microsoft Word for Microsoft 365');
  });

  it('shows nothing, not stray letters, for a UTF-16 name in another script', () => {
    // A Cyrillic and Japanese name, as the engine returns it.
    const raw = '\uFFFD\uFFFD\u0004\u001F\u0004@\u0004>\u00044\u0004N\u0004A\u00045\u0004@\u0000 e\uFFFDg,\uFFFD\uFFFD0\uFFFD0\uFFFD0\uFFFD';
    expect(cleanPdfText(raw)).toBe('');
    const line = pdfDetailsLine(pdf({ producer: raw }));
    expect(line).toContain(PDF_SOFTWARE_NAME_NOT_READ);
    expect(line).not.toContain('does not name');
    expect(line).not.toContain('Made with');
  });

  it('removes characters that cannot be shown (real)', () => {
    expect(cleanPdfText('Acrobat Distiller 24.0 (Macintosh) \uFFFD')).toBe('Acrobat Distiller 24.0 (Macintosh)');
  });
});

describe('formatPdfDate', () => {
  it('writes the day in words, as the file gave it', () => {
    expect(formatPdfDate("D:20250303091500+01'00'")).toBe('3 March 2025');
    expect(formatPdfDate('D:20261201120000Z')).toBe('1 December 2026');
    // macOS Quartz writes the zone this way (real).
    expect(formatPdfDate("D:20261210072636Z00'00'")).toBe('10 December 2026');
    expect(formatPdfDate('20250303')).toBe('3 March 2025');
  });

  it('never shifts the day for a time zone', () => {
    expect(formatPdfDate("D:20250303233000-11'00'")).toBe('3 March 2025');
    expect(formatPdfDate("D:20250303003000+12'00'")).toBe('3 March 2025');
  });

  it('shows the year when the file gives no day', () => {
    expect(formatPdfDate('D:2025')).toBe('2025');
  });

  it('is null for text that is not a date', () => {
    expect(formatPdfDate(null)).toBeNull();
    expect(formatPdfDate('yesterday')).toBeNull();
    expect(formatPdfDate('D:20251345')).toBeNull();
    expect(formatPdfDate('2025')).toBeNull();
  });
});

describe('formatPdfDateTime', () => {
  it('adds the time and zone as the file wrote them', () => {
    expect(formatPdfDateTime("D:20250303091500+01'00'")).toBe('3 March 2025, 09:15:00 (UTC+01:00)');
    expect(formatPdfDateTime('D:20261201120000Z')).toBe('1 December 2026, 12:00:00 (UTC)');
    expect(formatPdfDateTime('D:20250303')).toBe('3 March 2025');
    expect(formatPdfDateTime('D:202503030915')).toBe('3 March 2025, 09:15');
  });

  it('returns other text as it is', () => {
    expect(formatPdfDateTime('yesterday')).toBe('yesterday');
  });
});

describe('pdfDetailsLine', () => {
  it('names creator and producer, both dates, version and pages (real)', () => {
    const line = pdfDetailsLine(
      pdf({
        producer: 'macOS Version 15.3 (Build 24D60) Quartz PDFContext',
        creator: 'Microsoft Word',
        creationDate: "D:20250303091500+01'00'",
        modDate: "D:20250304164210+01'00'",
        pageCount: 12,
      }),
    );
    expect(line).toBe(
      'Made with: Microsoft Word (producer: macOS Version 15.3 (Build 24D60) Quartz PDFContext). ' +
        `Created 3 March 2025, last changed 4 March 2025. PDF version 1.3, 12 pages. ${TAIL}`,
    );
  });

  it('a file with a producer and matching dates (real, macOS print to PDF)', () => {
    const line = pdfDetailsLine(
      pdf({
        producer: 'macOS Version 26.5.2 (Build 25F84) Quartz PDFContext',
        creationDate: "D:20261210072636Z00'00'",
        modDate: "D:20261210072636Z00'00'",
      }),
    );
    expect(line).toBe(
      'Made with: macOS Version 26.5.2 (Build 25F84) Quartz PDFContext. ' +
        `Created and last changed 10 December 2026. PDF version 1.3, 1 page. ${TAIL}`,
    );
  });

  it('a file with no dates (real)', () => {
    expect(pdfDetailsLine(pdf({ producer: 'pypdf' }))).toBe(`Made with: pypdf. PDF version 1.3, 1 page. ${TAIL}`);
  });

  it('says when the file was saved more than once (real)', () => {
    const line = pdfDetailsLine(
      pdf({
        producer: 'Acrobat Distiller 24.0 (Macintosh) \uFFFD',
        creator: 'Microsoft Word',
        creationDate: "D:20250303091500+01'00'",
        modDate: 'D:20250610101010Z',
        pageCount: 12,
        hasIncrementalSaves: true,
      }),
    );
    expect(line).toBe(
      'Made with: Microsoft Word (producer: Acrobat Distiller 24.0 (Macintosh)). ' +
        'Created 3 March 2025, last changed 10 June 2025. PDF version 1.3, 12 pages. ' +
        `Saved more than once, with later changes added to the end of the file. ${TAIL}`,
    );
  });

  it('names the software once when creator and producer are the same', () => {
    expect(pdfDetailsLine(pdf({ producer: 'LibreOffice 24.2', creator: 'libreoffice 24.2' }))).toContain(
      'Made with: libreoffice 24.2. PDF',
    );
  });

  it('says so when the file names no software, and leaves out what it does not have', () => {
    const line = pdfDetailsLine(pdf({ pdfVersion: 'unknown', pageCount: 0, creationDate: 'not a date' }));
    expect(line).toBe(`The file does not name the software that made it. ${TAIL}`);
  });

  it('shows one date when the other is missing', () => {
    expect(pdfDetailsLine(pdf({ creationDate: 'D:20250303' }))).toContain('Created 3 March 2025. ');
    expect(pdfDetailsLine(pdf({ modDate: 'D:20250304' }))).toContain('Last changed 4 March 2025. ');
  });

  it('follows the wording rules', () => {
    const all = [
      pdfDetailsLine(pdf({ producer: 'A', creator: 'B', creationDate: 'D:20250303', modDate: 'D:20250304', hasIncrementalSaves: true })),
      PDF_DETAILS_NOT_READ,
      PDF_DETAILS_NOT_RECORDED,
    ].join(' ');
    expect(all).not.toMatch(/\b(verify|verification|prove|guarantee|authentic|fake|compliant|only|first|fraud)\b/i);
    expect(all).not.toMatch(/[—–]| - /);
    expect(all).not.toContain('%');
  });
});
