// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * The trust report for a PDF (B5 document mode): a "Document provenance"
 * section, the document-mode sentence, no score, and no conformance claim
 * for PDF.
 *
 * jsPDF's output is compressed, so this replaces it with a recorder that
 * keeps every string the report writes.
 *
 * Run with: cd ui && npm test
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';

const written: string[] = [];

vi.mock('jspdf', () => {
  class FakeJsPdf {
    constructor() {
      return new Proxy(this, {
        get(target, prop) {
          if (prop === 'text') {
            return (t: string | string[]) => {
              written.push(Array.isArray(t) ? t.join(' ') : String(t));
              return target;
            };
          }
          if (prop === 'splitTextToSize') return (t: string) => [t];
          if (prop === 'getNumberOfPages') return () => 1;
          if (prop === 'getTextWidth') return () => 10;
          if (prop === 'output') return () => new Blob(['%PDF']);
          if (prop === 'internal') return { pageSize: { getWidth: () => 210, getHeight: () => 297 } };
          if (prop === 'then') return undefined;
          return () => target;
        },
      });
    }
  }
  return { jsPDF: FakeJsPdf };
});

import { generateTrustReport, onlineLookupSentences, whereItRanText } from './pdf';
import { DOCUMENT_MODE_SENTENCE, PDF_CREDENTIALS_REPORT_LINE, PDF_SIGNATURE_NOT_CHECKED } from './documentMode';
import type { PdfProvenance, VerificationResult } from './types';

const meta = { fileName: 'report.pdf', fileSize: 2048, analysedAt: '2026-12-02T12:00:00Z' };

function pdfResult(over: Partial<VerificationResult> = {}): VerificationResult {
  return {
    sourceType: 'file',
    contentType: 'document',
    metadataFlags: [],
    overallTrust: 0.5,
    mode: 'standard',
    detectorsRun: ['c2pa'],
    verdict: {
      band: 'inconclusive',
      score: 0.5,
      ceilingApplied: 'documentMode',
      bandBoundaries: { trusted: 0.7, uncertain: 0.4 },
    },
    pdfProvenance: {
      producer: 'Example PDF Library 15.0',
      creator: 'Example Writer',
      creationDate: null,
      modDate: null,
      pageCount: 2,
      hasDigitalSignature: true,
      hasIncrementalSaves: false,
      hasRedactionAnnotations: false,
      pdfVersion: '1.7',
      isPdfA: true,
      embeddedFontCount: 1,
      summary: 'Produced by: Example PDF Library 15.0. PDF/A archival compliance declared.',
    },
    ...over,
  };
}

describe('trust report for a PDF', () => {
  beforeEach(() => {
    written.length = 0;
  });

  it('has a Document provenance section with the sentence and the rows, and no score', async () => {
    await generateTrustReport(pdfResult(), meta);
    const all = written.join('\n');
    expect(written).toContain('Document provenance');
    // Paul, 6 Dec 2026: the report is the Content Check Report.
    expect(written).toContain('Content Check Report');
    expect(written).not.toContain('Verification Report');
    expect(all).toContain(DOCUMENT_MODE_SENTENCE);
    expect(all).toContain('Producer, as the file states');
    expect(all).toContain('Example PDF Library 15.0');
    expect(all).toContain(PDF_SIGNATURE_NOT_CHECKED);
    expect(all).toContain('Document mode, Inconclusive. No score.');
    expect(written).not.toContain('Combined signal score');
    expect(all).not.toMatch(/\b50%/);
    expect(all).not.toContain('PARTIAL ANALYSIS NOTICE');
    // The methodology block gives the band rule, not the trust formula.
    expect(written).toContain('Band rule:');
    expect(written).not.toContain('Trust formula:');
    expect(written).not.toContain('Classifier model:');
    expect(all).toContain('The techniques below that examine images did not run on this file.');
  });

  it('the Berkeley format has no score either', async () => {
    await generateTrustReport(pdfResult(), meta, { analystName: 'A' }, 'berkeley');
    const all = written.join('\n');
    expect(written).toContain('Document provenance');
    expect(written).not.toContain('Combined signal score');
    expect(written).not.toContain('Trust formula:');
    expect(all).toContain(PDF_CREDENTIALS_REPORT_LINE);
  });

  it('points to Help for Content Credentials in a PDF, and never cites conformance for it', async () => {
    await generateTrustReport(pdfResult(), meta);
    const all = written.join('\n');
    expect(all).toContain(PDF_CREDENTIALS_REPORT_LINE);
    // Once, in the Document provenance section. No listing claim anywhere.
    expect(all.split(PDF_CREDENTIALS_REPORT_LINE).length - 1).toBe(1);
    expect(all).not.toMatch(/Conformant|Conforming Products/);
    expect(all).not.toContain('Conforms to: Coalition for Content Provenance');
    expect(all).not.toMatch(/compliant|archival compliance/i);
  });

  it('prints the XMP record, redaction marks and signature coverage, without people\'s names', async () => {
    const base = pdfResult().pdfProvenance as PdfProvenance;
    await generateTrustReport(
      pdfResult({
        pdfProvenance: {
          ...base,
          title: 'Quarterly report',
          author: 'Test Author',
          xmp: { creatorTool: 'Other Tool', author: 'Another Name', modifyDate: '2026-12-09T10:10:10Z' },
          redactionMarkCount: 2,
          signatures: [
            { isTimeStamp: false, signerName: 'Test Signer', signingTime: null, coveredUpTo: 3125, fileLen: 3699, coversWholeFile: false, laterSaves: 1 },
          ],
        },
      }),
      meta,
    );
    const all = written.join('\n');
    expect(all).toContain('Quarterly report');
    expect(all).toContain('The two places a PDF records its details disagree on the software that made it.');
    expect(all).toContain('2 redaction marks not yet applied. The text under them may still be in the file.');
    expect(all).toContain('This signature covers the file up to byte 3,125 of 3,699. 1 later save was added after signing.');
    expect(all).toContain('Jura Trace does not check who the signer is or whether their certificate is trusted.');
    // The author and the signer are people's names: on screen, not in the report.
    expect(all).not.toMatch(/Test Author|Another Name|Test Signer/);
  });

  it('shows the read error instead of saying there are no credentials', async () => {
    const readError = 'Content Credentials could not be read from this PDF, so this result cannot say whether it has any.';
    await generateTrustReport(pdfResult({ c2paReadError: readError }), meta);
    const all = written.join('\n');
    expect(all).toContain(readError);
    expect(all).not.toContain('No C2PA provenance manifest found in this file.');
  });
});

describe('trust report for an image is unchanged', () => {
  beforeEach(() => {
    written.length = 0;
  });

  it('keeps the score and has no Document provenance section', async () => {
    await generateTrustReport(
      pdfResult({
        contentType: 'image',
        pdfProvenance: null,
        overallTrust: 0.82,
        verdict: { band: 'trusted', score: 0.82, ceilingApplied: null, bandBoundaries: { trusted: 0.7, uncertain: 0.4 } },
      }),
      { ...meta, fileName: 'photo.jpg' },
    );
    const all = written.join('\n');
    expect(written).toContain('Combined signal score');
    expect(all).toContain('82 out of 100 (High Trust)');
    expect(written).not.toContain('Document provenance');
    expect(all).not.toContain(PDF_CREDENTIALS_REPORT_LINE);
  });
});

// VER-083, VER-084: the report never says nothing went online unless the
// caller said which lookups ran.
describe('online lookups', () => {
  const file = { sourceType: 'file' };
  it('says none only when the caller says none ran', () => {
    expect(whereItRanText(file, [])).toBe('On this computer. Online lookups used: none');
    expect(whereItRanText(file, undefined)).not.toContain('none');
    expect(onlineLookupSentences(file, undefined)).toContain('does not record');
  });
  it('names each lookup that ran, and a URL download', () => {
    const text = onlineLookupSentences({ sourceType: 'url' }, ['reverse-image-search']);
    expect(text).toContain('web address');
    expect(text).toContain('Google Cloud Vision');
    expect(text).not.toContain('No copy');
  });
});
