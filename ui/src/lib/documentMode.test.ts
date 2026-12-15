// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * B5 document mode: the wording and rules shared by the Verify page, bulk
 * verify, the trust report and the case ZIP.
 *
 * Run with: cd ui && npm test
 */
import { describe, expect, it } from 'vitest';
import {
  MEDIA_NO_CREDENTIALS_NOTE,
  noScoreBandRule,
  noScoreConformanceNote,
  noScoreHeadline,
  noScoreKind,
  noScoreNoCameraDetails,
  noScoreNotLooked,
  noScoreSentence,
  DOCUMENT_MODE_SENTENCE,
  PDF_CREDENTIALS_HELP_HREF,
  PDF_CREDENTIALS_HELP_LINE,
  PDF_CREDENTIALS_REPORT_LINE,
  PDF_SIGNATURE_NOT_CHECKED,
  bandLabel,
  batchNoScoreKind,
  conformanceMethodologyLines,
  documentReportSection,
  isDocumentMode,
  isPdfFile,
  pdfProvenanceRows,
  splitOutPdfs,
  type NoScoreKind,
} from './documentMode';
import { isSupportedFile } from './supportedFormats';
import { methodologyText } from './zip';
import type { PdfProvenance, Verdict, VerificationResult } from './types';

const docVerdict: Verdict = {
  band: 'inconclusive',
  score: 0.5,
  ceilingApplied: 'documentMode',
  bandBoundaries: { trusted: 0.7, uncertain: 0.4 },
};

const pdfResult = {
  contentType: 'document',
  verdict: docVerdict,
} as Pick<VerificationResult, 'verdict' | 'contentType'>;

const imageResult = {
  contentType: 'image',
  verdict: { ...docVerdict, band: 'trusted', ceilingApplied: null },
} as Pick<VerificationResult, 'verdict' | 'contentType'>;

function provenance(over: Partial<PdfProvenance> = {}): PdfProvenance {
  return {
    producer: 'Example PDF Library 15.0',
    creator: 'Example Writer',
    creationDate: "D:20261201120000Z",
    modDate: null,
    pageCount: 3,
    hasDigitalSignature: false,
    hasIncrementalSaves: false,
    hasRedactionAnnotations: false,
    pdfVersion: '1.7',
    isPdfA: false,
    embeddedFontCount: 2,
    summary: 'Produced by: Example PDF Library 15.0. PDF/A archival compliance declared.',
    ...over,
  };
}

/** Copy rules that apply to every string this module produces. */
function expectCopyRules(text: string) {
  expect(text).not.toMatch(/compliant|compliance/i);
  expect(text).not.toMatch(/where it came from/i);
  expect(text).not.toMatch(/AI detection tool/i);
  expect(text).not.toContain('\u2014');
}

describe('isDocumentMode', () => {
  it('is true when the backend sets the documentMode ceiling', () => {
    expect(isDocumentMode({ contentType: 'image', verdict: docVerdict })).toBe(true);
  });

  it('is true for a document result saved without a verdict block', () => {
    expect(isDocumentMode({ contentType: 'document', verdict: null })).toBe(true);
  });

  it('is false for an image and for no result', () => {
    expect(isDocumentMode(imageResult)).toBe(false);
    expect(isDocumentMode(null)).toBe(false);
  });
});

describe('isPdfFile and splitOutPdfs (Protect refusal)', () => {
  it('matches .pdf in any case and on both separators', () => {
    expect(isPdfFile('report.pdf')).toBe(true);
    expect(isPdfFile('C:\\Docs\\Report.PDF')).toBe(true);
    expect(isPdfFile('/tmp/photo.jpg')).toBe(false);
    expect(isPdfFile('notes.pdf.png')).toBe(false);
    expect(isPdfFile('.pdf')).toBe(false);
  });

  it('keeps images and takes PDFs out', () => {
    expect(splitOutPdfs(['/a/one.jpg', '/a/two.pdf', '/a/three.PNG'])).toEqual({
      accepted: ['/a/one.jpg', '/a/three.PNG'],
      refusedPdfs: ['/a/two.pdf'],
    });
  });
});

describe('bandLabel', () => {
  it('uses the same words as the reports', () => {
    expect(bandLabel('trusted')).toBe('High Trust');
    expect(bandLabel('uncertain')).toBe('Uncertain');
    expect(bandLabel('untrusted')).toBe('Low Trust');
    expect(bandLabel('inconclusive')).toBe('Inconclusive');
    expect(bandLabel(null)).toBe('No band');
  });
});

describe('pdfProvenanceRows', () => {
  it('words Producer and Creator as what the file states', () => {
    const rows = pdfProvenanceRows(provenance());
    const producer = rows.find((r) => r.value === 'Example PDF Library 15.0');
    expect(producer?.label).toBe('Producer, as the file states');
    expect(rows.find((r) => r.value === 'Example Writer')?.label).toBe('Creator, as the file states');
  });

  it('says the signature has not been checked whenever a signature field is shown', () => {
    const rows = pdfProvenanceRows(provenance({ hasDigitalSignature: true }));
    const sig = rows.find((r) => r.label === 'Signature field');
    expect(sig?.value).toContain(PDF_SIGNATURE_NOT_CHECKED);
    expect(PDF_SIGNATURE_NOT_CHECKED).toBe('Jura Trace has not checked this signature.');
  });

  it('shows dates in words and cleans text the engine could not decode', () => {
    const rows = pdfProvenanceRows(
      provenance({ modDate: "D:20261202093000+01'00'", producer: '\uFFFD\uFFFD\u0000W\u0000o\u0000r\u0000d' }),
    );
    expect(rows.find((r) => r.label === 'Created, as the file states')?.value).toBe('1 December 2026, 12:00:00 (UTC)');
    expect(rows.find((r) => r.label === 'Modified, as the file states')?.value).toBe('2 December 2026, 09:30:00 (UTC+01:00)');
    expect(rows.find((r) => r.label === 'Producer, as the file states')?.value).toBe('Word');
    // A name that cannot be shown keeps its row and says so.
    const unread = pdfProvenanceRows(provenance({ producer: '\uFFFD\uFFFD\u0004\u001F\u0004@' }));
    expect(unread.find((r) => r.label === 'Producer, as the file states')?.value).toBe(
      'Present, but Jura Trace could not read the name.',
    );
  });

  it('shows more than one saved section as a neutral note, not as a later edit', () => {
    const rows = pdfProvenanceRows(provenance({ hasIncrementalSaves: true }));
    expect(rows.find((r) => r.label === 'Saved sections')?.value).toBe(
      'This file has more than one saved section. Office and other tools often write more than one in a single save, ' +
        'so this alone says nothing about editing.',
    );
    expect(rows.some((r) => /Saved more than once|Later changes/.test(`${r.label} ${r.value}`))).toBe(false);
    expect(pdfProvenanceRows(provenance()).some((r) => r.label === 'Saved sections')).toBe(false);
  });

  it('shows no signature row when there is no signature field', () => {
    expect(pdfProvenanceRows(provenance()).some((r) => r.label === 'Signature field')).toBe(false);
  });

  it('never repeats the backend summary, and follows the copy rules', () => {
    const rows = pdfProvenanceRows(
      provenance({ isPdfA: true, hasIncrementalSaves: true, hasRedactionAnnotations: true, hasDigitalSignature: true }),
    );
    for (const r of rows) {
      expectCopyRules(`${r.label} ${r.value}`);
      expect(r.value).not.toContain('Produced by:');
    }
  });
});

describe('conformanceMethodologyLines', () => {
  it.each(['photo.jpg', 'photo.JPEG', 'scan.png', 'scan.tif', 'scan.tiff', 'image.webp'])(
    'claims the listing for %s',
    (name) => {
      const text = conformanceMethodologyLines(name, imageResult).join(' ');
      expect(text).toContain('Validator-Conformant');
      expect(text).toContain('JPEG, PNG, TIFF and WebP');
    },
  );

  it('points a PDF to Help and makes no listing claim for it', () => {
    const text = conformanceMethodologyLines('report.pdf', pdfResult).join(' ');
    expect(text).toBe(PDF_CREDENTIALS_REPORT_LINE);
    expect(text).not.toContain('Conformant');
    expect(text).not.toContain('recordId');
  });

  it.each(['photo.heic', 'photo.avif', 'download'])('says nothing about the listing for %s', (name) => {
    expect(conformanceMethodologyLines(name, imageResult)).toEqual([]);
  });
});

describe('zip methodology.txt', () => {
  it('scopes the conformance listing to the four image formats', () => {
    const text = methodologyText(imageResult, 'photo.jpg');
    expect(text).toContain('Validator-Conformant');
    expect(text).not.toContain('does not cover PDF');
  });

  it('for a PDF, points to Help, makes no listing claim and leads with document mode', () => {
    const text = methodologyText(pdfResult, 'report.pdf');
    expect(text).toContain(PDF_CREDENTIALS_REPORT_LINE);
    expect(text).not.toContain('Conformant');
    expect(text).not.toContain('recordId');
    expect(text).toContain('Document mode');
    expect(text).toContain(DOCUMENT_MODE_SENTENCE);
  });

  it('makes no listing claim for HEIC', () => {
    expect(methodologyText(imageResult, 'photo.heic')).not.toContain('recordId');
  });
});

describe('documentReportSection (trust report)', () => {
  it('is null for an image', () => {
    expect(documentReportSection({ ...imageResult, pdfProvenance: null, c2paReadError: null })).toBeNull();
  });

  it('carries the sentence, the rows, the read error and the pointer to Help for a PDF', () => {
    const section = documentReportSection({
      ...pdfResult,
      pdfProvenance: provenance({ hasDigitalSignature: true }),
      c2paReadError: 'Content Credentials could not be read from this PDF.',
    });
    expect(section?.heading).toBe('Document provenance');
    expect(section?.sentence).toBe(DOCUMENT_MODE_SENTENCE);
    expect(section?.readError).toBe('Content Credentials could not be read from this PDF.');
    expect(section?.credentialsNote).toBe(PDF_CREDENTIALS_REPORT_LINE);
    expect(section?.rows.some((r) => r.value.includes(PDF_SIGNATURE_NOT_CHECKED))).toBe(true);
    expect(section?.producerNote).not.toBeNull();
  });

  it('works when the backend sent no provenance block', () => {
    const section = documentReportSection({ ...pdfResult, pdfProvenance: null });
    expect(section?.rows).toEqual([]);
    expect(section?.readError).toBeNull();
    expect(section?.producerNote).toBeNull();
  });
});

describe('copy rules', () => {
  it('hold for the fixed strings', () => {
    for (const s of [DOCUMENT_MODE_SENTENCE, PDF_CREDENTIALS_HELP_LINE, PDF_CREDENTIALS_REPORT_LINE, PDF_SIGNATURE_NOT_CHECKED]) {
      expectCopyRules(s);
    }
    // The result carries a short pointer. What the conformance listing
    // covers is explained in Help (Paul, 10 Dec 2026).
    expect(PDF_CREDENTIALS_HELP_LINE).toBe('Content Credentials in PDF files: see Help for what this check covers.');
    expect(PDF_CREDENTIALS_HELP_HREF).toBe('/help/verify#pdf-content-credentials');
    expect(PDF_CREDENTIALS_REPORT_LINE).not.toMatch(/Conformant|listing/);
    expect(DOCUMENT_MODE_SENTENCE).toBe(
      'This is a PDF, so Jura Trace checked its structure, its recorded history and any Content Credentials. ' +
        'The image checks did not run, and images inside the PDF were not examined.',
    );
  });
});

describe('credentials-only video and audio (v1.3.x)', () => {
  const media = (contentType: 'video' | 'audio', ceiling: Verdict['ceilingApplied']) =>
    ({ contentType, verdict: { ...docVerdict, ceilingApplied: ceiling } }) as Pick<
      VerificationResult,
      'verdict' | 'contentType'
    >;

  it('is a no-score result only when the backend says credentialsOnly', () => {
    expect(noScoreKind(media('video', 'credentialsOnly'))).toBe('video');
    expect(noScoreKind(media('audio', 'credentialsOnly'))).toBe('audio');
    expect(isDocumentMode(media('video', 'credentialsOnly'))).toBe(true);
    // An older video result with a score keeps showing its score.
    expect(noScoreKind(media('video', null))).toBe(null);
    expect(noScoreKind(pdfResult)).toBe('pdf');
    expect(noScoreKind(imageResult)).toBe(null);
  });

  it('leads with what was not examined and never names PDF', () => {
    for (const kind of ['video', 'audio'] as const) {
      const lines = [
        noScoreHeadline(kind),
        noScoreSentence(kind),
        noScoreConformanceNote(kind) ?? '',
        noScoreBandRule(kind),
        noScoreNotLooked(kind),
        noScoreNoCameraDetails(kind),
        MEDIA_NO_CREDENTIALS_NOTE,
      ];
      expect(noScoreSentence(kind).startsWith('Not examined for AI or editing.')).toBe(true);
      for (const line of lines) {
        expect(line).not.toMatch(/\bPDF\b/);
        expect(line).not.toMatch(/\b(verif|prove|guarantee|authentic|fake)/i);
        expectCopyRules(line);
      }
    }
  });

  it('a video or audio result never gets the PDF pointer, and a PDF never gets the listing sentence', () => {
    for (const kind of ['video', 'audio'] as const) {
      const lines = conformanceMethodologyLines('clip.mp4', media(kind, 'credentialsOnly'));
      expect(lines.join(' ')).toContain('does not cover video or audio');
      for (const line of lines) expect(line).not.toMatch(/\bPDF\b/);
    }
    expect(conformanceMethodologyLines('report.pdf', pdfResult)).toEqual([PDF_CREDENTIALS_REPORT_LINE]);
    expect(noScoreConformanceNote('pdf')).toBeNull();
    expect(noScoreConformanceNote(null)).toBeNull();
  });

  it('has no raw or DNG kind (DNG is not part of this release)', () => {
    const kinds: (NoScoreKind | null)[] = [
      noScoreKind(media('video', 'credentialsOnly')),
      noScoreKind(media('audio', 'credentialsOnly')),
      noScoreKind(pdfResult),
      noScoreKind(imageResult),
    ];
    expect(kinds).toEqual(['video', 'audio', 'pdf', null]);
    // @ts-expect-error: 'raw' is not a NoScoreKind; svelte-check fails if it becomes one.
    const raw: NoScoreKind = 'raw';
    expect(raw).toBe('raw');
    expect(isSupportedFile('shot.DNG')).toBe(false);
    expect(isSupportedFile('shot.dng')).toBe(false);
  });

  it('a restored batch row with no result takes its kind from the file name', () => {
    expect(noScoreHeadline(batchNoScoreKind(null, 'clip.MP4'))).toBe('Content Credentials only');
    expect(batchNoScoreKind(null, '/a/take.mov')).toBe('video');
    expect(batchNoScoreKind(undefined, 'note.m4a')).toBe('audio');
    expect(noScoreHeadline(batchNoScoreKind(null, 'report.pdf'))).toBe('Document mode');
    expect(batchNoScoreKind(media('audio', 'credentialsOnly'), 'odd.mp4')).toBe('audio');
  });

  it('keeps the PDF wording for a PDF', () => {
    expect(noScoreHeadline('pdf')).toBe('Document mode');
    expect(noScoreNotLooked('pdf')).toContain('PDF');
  });
});
