// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * The extra PDF details: title and author, the XMP record, redaction marks
 * and signature coverage. Display only.
 *
 * Run with: cd ui && npm test
 */
import { describe, expect, it } from 'vitest';
import {
  PDF_AUTHOR_NOTE,
  PDF_DISAGREE_REASON,
  PDF_LATER_SAVE_NOTE,
  PDF_SIGNATURE_CAVEAT,
  PDF_XMP_INTRO,
  pdfDatesDisagree,
  pdfDetailGroups,
  pdfDisagreementLine,
  pdfRedactionLine,
  pdfSignatureCoverage,
} from './pdfDocumentDetails';
import { documentReportSection, pdfProvenanceRows } from './documentMode';
import { formatPdfDateTime } from './pdfDetails';
import type { PdfProvenance, PdfSignature, Verdict, VerificationResult } from './types';

function pdf(over: Partial<PdfProvenance> = {}): PdfProvenance {
  return {
    producer: 'Example PDF Library 17.0',
    creator: 'Example Layout 20.0',
    creationDate: "D:20250303091500+01'00'",
    modDate: "D:20250304164210+01'00'",
    pageCount: 2,
    hasDigitalSignature: false,
    hasIncrementalSaves: false,
    hasRedactionAnnotations: false,
    pdfVersion: '1.7',
    isPdfA: false,
    embeddedFontCount: 1,
    summary: '',
    ...over,
  };
}

function sig(over: Partial<PdfSignature> = {}): PdfSignature {
  return {
    isTimeStamp: false,
    signerName: 'Test Signer',
    signingTime: "D:20250305101500+01'00'",
    coveredUpTo: 671,
    fileLen: 671,
    coversWholeFile: true,
    laterSaves: 0,
    ...over,
  };
}

const group = (p: PdfProvenance, id: string, personal = true) =>
  pdfDetailGroups(p, { personal }).find((g) => g.id === id);

describe('XMP dates are shown like the other dates', () => {
  it('reads the XMP form', () => {
    expect(formatPdfDateTime('2025-03-03T09:15:00+01:00')).toBe('3 March 2025, 09:15:00 (UTC+01:00)');
    expect(formatPdfDateTime('2025-06-10T10:10:10Z')).toBe('10 June 2025, 10:10:10 (UTC)');
    expect(formatPdfDateTime('2025-06-10T10:10:10.123Z')).toBe('10 June 2025, 10:10:10 (UTC)');
    expect(formatPdfDateTime('2025-06-10')).toBe('10 June 2025');
    expect(formatPdfDateTime('2025-06-10T10:10')).toBe('10 June 2025, 10:10');
  });
});

describe('pdfDatesDisagree', () => {
  it('treats the same moment in two time zones as agreeing', () => {
    expect(pdfDatesDisagree("D:20250303091500+01'00'", '2025-03-03T08:15:00Z')).toBe(false);
    // Just after midnight local time is the day before in UTC.
    expect(pdfDatesDisagree("D:20250304003000+02'00'", '2025-03-03T22:30:00Z')).toBe(false);
  });

  it('allows for dropped seconds and for anything up to one day', () => {
    expect(pdfDatesDisagree("D:20250303091559+01'00'", '2025-03-03T09:15+01:00')).toBe(false);
    // The same clock time read in two zones, one hour apart.
    expect(pdfDatesDisagree("D:20250303091500+01'00'", '2025-03-03T09:15:00Z')).toBe(false);
    // Exactly 24 hours apart is not more than one day.
    expect(pdfDatesDisagree("D:20250303091500+01'00'", '2025-03-04T09:15:00+01:00')).toBe(false);
  });

  it('says they disagree when the moments are more than one day apart', () => {
    expect(pdfDatesDisagree("D:20250303091500+01'00'", '2025-03-04T09:15:01+01:00')).toBe(true);
    expect(pdfDatesDisagree("D:20250304164210+01'00'", '2025-06-10T10:10:10Z')).toBe(true);
  });

  it('compares the days as written when a time or zone is missing', () => {
    expect(pdfDatesDisagree('D:20250303233000', '2025-03-04T04:30:00Z')).toBe(false);
    expect(pdfDatesDisagree('D:20250303233000', '2025-03-06T04:30:00Z')).toBe(true);
    expect(pdfDatesDisagree('D:20250303', '2025-03-03')).toBe(false);
    expect(pdfDatesDisagree('D:20250303', '2025-03-04')).toBe(false);
    expect(pdfDatesDisagree('D:20250303', '2025-03-05')).toBe(true);
  });

  it('says nothing when one side is missing or is not a date', () => {
    expect(pdfDatesDisagree(null, '2025-06-10T10:10:10Z')).toBe(false);
    expect(pdfDatesDisagree('D:20250304', 'soon')).toBe(false);
    expect(pdfDatesDisagree('D:2025', '2026-06-10')).toBe(false);
  });
});

describe('pdfDisagreementLine', () => {
  const agreeing = {
    creatorTool: 'Example Layout 20.0',
    producer: 'Example PDF Library 17.0',
    createDate: '2025-03-03T08:15:00Z',
    modifyDate: '2025-03-04T16:42:10+01:00',
  };

  it('is null when there is no XMP record or the two places agree', () => {
    expect(pdfDisagreementLine(pdf())).toBeNull();
    expect(pdfDisagreementLine(pdf({ xmp: agreeing }))).toBeNull();
  });

  it('ignores case, spacing and trade mark signs in software names', () => {
    expect(
      pdfDisagreementLine(pdf({ producer: 'Microsoft® Word for Microsoft 365', xmp: { producer: 'microsoft  word for Microsoft 365' } })),
    ).toBeNull();
  });

  it('names the date it was made', () => {
    expect(pdfDisagreementLine(pdf({ xmp: { ...agreeing, createDate: '2024-01-01T00:00:00Z' } }))).toBe(
      `The two places a PDF records its details disagree on the date it was made. ${PDF_DISAGREE_REASON}`,
    );
  });

  it('names each thing they disagree on, in one sentence', () => {
    expect(
      pdfDisagreementLine(
        pdf({ xmp: { creatorTool: 'Other Tool', createDate: '2024-01-01T00:00:00Z', modifyDate: '2025-06-10T10:10:10Z' } }),
      ),
    ).toBe(
      'The two places a PDF records its details disagree on the date it was made, the date it was last changed ' +
        `and the software that made it. ${PDF_DISAGREE_REASON}`,
    );
  });

  it('says nothing when the XMP record lacks the detail', () => {
    expect(pdfDisagreementLine(pdf({ xmp: { documentId: 'uuid:1' } }))).toBeNull();
  });
});

describe('title and author', () => {
  it('shows the author on the screen, with a note, and not in the report', () => {
    const p = pdf({ title: 'Quarterly report', author: 'Test Author' });
    const screen = group(p, 'names');
    expect(screen?.heading).toBe('Title and author');
    expect(screen?.rows).toEqual([
      { label: 'Title, as the file states', value: 'Quarterly report' },
      { label: 'Author, as the file states', value: 'Test Author' },
    ]);
    expect(screen?.lines).toEqual([PDF_AUTHOR_NOTE]);
    const report = group(p, 'names', false);
    expect(report?.heading).toBe('Title');
    expect(JSON.stringify(report)).not.toContain('Test Author');
    expect(report?.lines).toEqual([]);
  });

  it('has no group when the file gives neither, or the author alone in the report', () => {
    expect(group(pdf(), 'names')).toBeUndefined();
    expect(group(pdf({ author: 'Test Author' }), 'names', false)).toBeUndefined();
  });
});

describe('the XMP record', () => {
  const p = pdf({
    title: 'Quarterly report',
    author: 'Test Author',
    xmp: {
      creatorTool: 'Example Layout 20.0',
      producer: 'Other PDF Writer 2.1',
      createDate: '2025-03-03T09:15:00+01:00',
      modifyDate: '2025-06-10T10:10:10Z',
      metadataDate: '2025-06-10T10:10:10Z',
      documentId: 'uuid:1111',
      instanceId: 'uuid:2222',
      title: 'Quarterly report',
      author: 'Another Name',
      history: [
        { action: 'created', softwareAgent: 'Example Layout 20.0', when: '2025-03-03T09:15:00+01:00' },
        { action: 'saved', softwareAgent: 'Example Editor 3', when: '2025-06-10T10:10:10Z' },
        { action: '', softwareAgent: '', when: null },
      ],
    },
  });

  it('lists what it states, with dates in words', () => {
    const g = group(p, 'xmp');
    expect(g?.heading).toBe('The XMP record');
    expect(g?.rows).toEqual([
      { label: 'Creator tool', value: 'Example Layout 20.0' },
      { label: 'Producer', value: 'Other PDF Writer 2.1' },
      { label: 'Created', value: '3 March 2025, 09:15:00 (UTC+01:00)' },
      { label: 'Modified', value: '10 June 2025, 10:10:10 (UTC)' },
      { label: 'Details last changed', value: '10 June 2025, 10:10:10 (UTC)' },
      { label: 'Document ID', value: 'uuid:1111' },
      { label: 'Instance ID', value: 'uuid:2222' },
      // The same title is not repeated. A different author is, on the screen.
      { label: 'Author', value: 'Another Name' },
    ]);
    expect(g?.lines[0]).toBe(PDF_XMP_INTRO);
    expect(g?.lines[1]).toBe(
      'The two places a PDF records its details disagree on the date it was last changed and the software that made it. ' +
        PDF_DISAGREE_REASON,
    );
  });

  it('leaves the author out of the report', () => {
    expect(JSON.stringify(pdfDetailGroups(p, { personal: false }))).not.toMatch(/Another Name|Test Author/);
  });

  it('lists the history as sentences', () => {
    const g = group(p, 'history');
    expect(g?.lines.slice(1)).toEqual([
      'Created with Example Layout 20.0, 3 March 2025, 09:15:00 (UTC+01:00).',
      'Saved with Example Editor 3, 10 June 2025, 10:10:10 (UTC).',
      'Entry.',
    ]);
  });

  it('says when the history was longer than what is shown', () => {
    const g = group(pdf({ xmp: { history: [{ action: 'saved', softwareAgent: 'A' }], historyCapped: true } }), 'history');
    expect(g?.lines.at(-1)).toBe('The file lists more entries. The earliest 1 are shown.');
  });

  it('has no group for a file with no XMP record', () => {
    expect(group(pdf(), 'xmp')).toBeUndefined();
    expect(group(pdf(), 'history')).toBeUndefined();
  });
});

describe('redaction marks', () => {
  it('counts marks that are not yet applied', () => {
    expect(pdfRedactionLine(pdf({ redactionMarkCount: 3 }))).toBe(
      '3 redaction marks not yet applied. The text under them may still be in the file.',
    );
    expect(pdfRedactionLine(pdf({ redactionMarkCount: 1 }))).toBe(
      '1 redaction mark not yet applied. The text under it may still be in the file.',
    );
    expect(pdfRedactionLine(pdf({ redactionMarkCount: 200, redactionMarksCapped: true }))).toBe(
      '200 or more redaction marks not yet applied. The text under them may still be in the file.',
    );
  });

  it('has no line and no group when there are none', () => {
    expect(pdfRedactionLine(pdf())).toBeNull();
    expect(group(pdf({ redactionMarkCount: 0 }), 'redaction')).toBeUndefined();
  });

  it('says Jura Trace does not read what is under a mark', () => {
    expect(group(pdf({ redactionMarkCount: 2 }), 'redaction')?.lines[1]).toContain(
      'Jura Trace does not read what is under a mark.',
    );
  });
});

describe('signatures', () => {
  it('says when a signature covers the whole file', () => {
    expect(pdfSignatureCoverage(sig())).toBe('This signature covers the whole file.');
  });

  it('says how far it covers and how many saves came after', () => {
    expect(pdfSignatureCoverage(sig({ coversWholeFile: false, coveredUpTo: 12345, fileLen: 20000, laterSaves: 1 }))).toBe(
      `This signature covers the file up to byte 12,345 of 20,000. 1 later save was added after signing. ${PDF_LATER_SAVE_NOTE}`,
    );
    expect(pdfSignatureCoverage(sig({ coversWholeFile: false, coveredUpTo: 671, fileLen: 900, laterSaves: 2 }))).toBe(
      `This signature covers the file up to byte 671 of 900. 2 later saves were added after signing. ${PDF_LATER_SAVE_NOTE}`,
    );
    expect(
      pdfSignatureCoverage(sig({ coversWholeFile: false, coveredUpTo: 671, fileLen: 900, laterSaves: 50, laterSavesCapped: true })),
    ).toContain('50 or more later saves were added after signing.');
  });

  it('says so when bytes follow with no saved section, or the range could not be read', () => {
    expect(pdfSignatureCoverage(sig({ coversWholeFile: false, coveredUpTo: 671, fileLen: 700, laterSaves: 0 }))).toBe(
      'This signature covers the file up to byte 671 of 700. Some bytes follow the signed part.',
    );
    expect(pdfSignatureCoverage(sig({ coversWholeFile: false, coveredUpTo: null }))).toBe(
      'Jura Trace could not read which part of the file this signature covers.',
    );
  });

  it('lists each signature, then the caveat', () => {
    const p = pdf({
      signatures: [
        sig({ coversWholeFile: false, coveredUpTo: 671, fileLen: 900, laterSaves: 1 }),
        sig({ isTimeStamp: true, signerName: null, signingTime: null, coveredUpTo: 900, fileLen: 900 }),
      ],
      emptySignatureFields: 2,
    });
    expect(group(p, 'signatures')?.lines).toEqual([
      'Signature 1: filled. Signer name, as the file states: Test Signer. ' +
        'Signing time, as the file states: 5 March 2025, 10:15:00 (UTC+01:00). ' +
        `This signature covers the file up to byte 671 of 900. 1 later save was added after signing. ${PDF_LATER_SAVE_NOTE}`,
      'Timestamp 1: filled. This timestamp covers the whole file.',
      '2 signature boxes are empty. An empty box is not a signature.',
      PDF_SIGNATURE_CAVEAT,
    ]);
    expect(PDF_SIGNATURE_CAVEAT).toBe(
      'Jura Trace does not check who the signer is or whether their certificate is trusted.',
    );
  });

  it('leaves the signer name out of the report', () => {
    const p = pdf({ signatures: [sig()] });
    expect(JSON.stringify(pdfDetailGroups(p, { personal: false }))).not.toContain('Test Signer');
    expect(group(p, 'signatures', false)?.lines[0]).toBe(
      'Signature 1: filled. Signing time, as the file states: 5 March 2025, 10:15:00 (UTC+01:00). This signature covers the whole file.',
    );
  });

  it('does not report an empty box as a signature', () => {
    const g = group(pdf({ emptySignatureFields: 1 }), 'signatures');
    expect(g?.lines).toEqual(['1 signature box is empty. An empty box is not a signature.']);
  });

  it('has no group when the file has neither', () => {
    expect(group(pdf(), 'signatures')).toBeUndefined();
  });

  it('replaces the older "Signature field" and "Redaction marks" rows when the details are listed', () => {
    const older = pdfProvenanceRows(pdf({ hasDigitalSignature: true, hasRedactionAnnotations: true }));
    expect(older.map((r) => r.label)).toEqual(expect.arrayContaining(['Signature field', 'Redaction marks']));
    const listed = pdfProvenanceRows(
      pdf({ hasDigitalSignature: true, hasRedactionAnnotations: true, signatures: [sig()], redactionMarkCount: 1 }),
    );
    expect(listed.some((r) => r.label === 'Signature field' || r.label === 'Redaction marks')).toBe(false);
  });
});

describe('the report section', () => {
  const docVerdict: Verdict = {
    band: 'inconclusive',
    score: 0.5,
    ceilingApplied: 'documentMode',
    bandBoundaries: { trusted: 0.7, uncertain: 0.4 },
  };

  it('carries the groups without people\'s names', () => {
    const section = documentReportSection({
      contentType: 'document',
      verdict: docVerdict,
      c2paReadError: null,
      pdfProvenance: pdf({
        title: 'Quarterly report',
        author: 'Test Author',
        xmp: { creatorTool: 'Example Layout 20.0', author: 'Another Name' },
        redactionMarkCount: 2,
        signatures: [sig()],
      }),
    } as Pick<VerificationResult, 'verdict' | 'contentType' | 'pdfProvenance' | 'c2paReadError'>);
    expect(section?.groups.map((g) => g.id)).toEqual(['names', 'xmp', 'redaction', 'signatures']);
    expect(JSON.stringify(section)).not.toMatch(/Test Author|Another Name|Test Signer/);
  });
});

describe('wording rules', () => {
  it('hold for every line', () => {
    const p = pdf({
      title: 'T',
      author: 'A',
      xmp: {
        creatorTool: 'X',
        createDate: '2024-01-01T00:00:00Z',
        history: [{ action: 'saved', softwareAgent: 'Y', when: '2024-01-01' }],
        historyCapped: true,
      },
      redactionMarkCount: 2,
      signatures: [sig({ coversWholeFile: false, coveredUpTo: 1, fileLen: 9, laterSaves: 3 }), sig({ coveredUpTo: null, coversWholeFile: false })],
      signaturesCapped: true,
      emptySignatureFields: 1,
    });
    const all = pdfDetailGroups(p, { personal: true })
      .flatMap((g) => [g.heading, ...g.rows.map((r) => r.label), ...g.lines])
      .join(' ');
    expect(all).not.toMatch(/\b(verify|verification|prove|guarantee|authentic|fake|compliant|only|first|fraud|tamper\w*)\b/i);
    expect(all).not.toMatch(/[—–]| - /);
    expect(all).not.toContain('%');
  });
});
