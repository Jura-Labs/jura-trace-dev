// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * The C2PA section of the trust report (provenance review A1, 5 Dec 2026):
 * a credential from a signer on no trust list must not read as a pass or
 * as "validated against the C2PA trust list".
 *
 * jsPDF's output is compressed, so this replaces it with a recorder that
 * keeps every string the report writes (as pdf.documentMode.test.ts does).
 *
 * Run with: cd ui && npm test
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';

const written: string[] = [];
/** Each string written, with the text colour in force when it was written. */
const coloured: { text: string; rgb: string }[] = [];
let currentRgb = '0';

vi.mock('jspdf', () => {
  class FakeJsPdf {
    constructor() {
      return new Proxy(this, {
        get(target, prop) {
          if (prop === 'text') {
            return (t: string | string[]) => {
              const text = Array.isArray(t) ? t.join(' ') : String(t);
              written.push(text);
              coloured.push({ text, rgb: currentRgb });
              return target;
            };
          }
          if (prop === 'setTextColor') {
            return (...rgb: number[]) => {
              currentRgb = rgb.join(',');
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

import { generateTrustReport } from './pdf';
import type { ManifestInfo, VerificationResult } from './types';

const meta = { fileName: 'photo.jpg', fileSize: 2048, analysedAt: '2026-12-05T12:00:00Z' };

function imageResult(manifest: Partial<ManifestInfo>): VerificationResult {
  return {
    sourceType: 'file',
    contentType: 'image',
    metadataFlags: [],
    overallTrust: 0.6,
    mode: 'standard',
    detectorsRun: ['c2pa'],
    c2paValid: manifest.isValid ?? true,
    c2paManifest: {
      assertions: [],
      isValid: true,
      signedBy: 'Example Newsroom',
      ...manifest,
    },
    verdict: {
      band: 'inconclusive',
      score: 0.6,
      ceilingApplied: null,
      bandBoundaries: { trusted: 0.7, uncertain: 0.4 },
    },
  } as VerificationResult;
}

describe('C2PA section of the trust report', () => {
  beforeEach(() => {
    written.length = 0;
    coloured.length = 0;
  });

  it('an untrusted signer is not reported as a plain pass', async () => {
    await generateTrustReport(imageResult({ trustSource: 'none' }), meta);
    const all = written.join('\n');
    expect(all).toContain('Valid, but the signer is not on a trust list, so who signed cannot be confirmed');
    expect(all).not.toContain('validated against the C2PA trust list');
    expect(all).toContain('no trust list vouches for the signer');
    expect(written).toContain('Name in certificate');
    expect(written).not.toContain('Issued by');
    expect(written).not.toContain('Valid');
  });

  it('reports a stapled "not revoked" status, and "not checked" otherwise (A8)', async () => {
    await generateTrustReport(
      imageResult({
        trustSource: 'c2pa-trust-list',
        validationChecks: [{ code: 'signingCredential.ocsp.notRevoked', outcome: 'pass' }],
      }),
      meta,
    );
    expect(written.join('\n')).toContain('which said the signing certificate had not been revoked then');
    written.length = 0;
    await generateTrustReport(imageResult({ trustSource: 'c2pa-trust-list' }), meta);
    expect(written.join('\n')).toContain('Revocation: not checked.');
  });

  it('an older result with no trust source does not claim "not on a list"', async () => {
    await generateTrustReport(imageResult({}), meta);
    const all = written.join('\n');
    expect(all).toContain('does not record whether the signer is on one');
    expect(all).not.toContain('no trust list vouches for the signer');
    expect(all).not.toContain('Valid, but the signer is not on a trust list');
  });

  it('a signer matched to neither trust list is not treated as trusted (Paul, 5 Dec)', async () => {
    await generateTrustReport(imageResult({ trustSource: 'other' }), meta);
    const all = written.join('\n');
    expect(all).toContain('could not match the signer to the C2PA or Interim trust list');
    expect(all).toContain('could not be matched to the C2PA or Interim trust list');
    expect(all).not.toContain('the signer is on one of them');
    expect(all).not.toContain('does not record whether the signer is on one');
    expect(written).not.toContain('Issued by');
  });

  it('an older result whose codes say trusted keeps "Issued by"', async () => {
    await generateTrustReport(
      imageResult({ validationChecks: [{ code: 'signingCredential.trusted', outcome: 'pass' }] }),
      meta,
    );
    expect(written).toContain('Issued by');
  });

  it('the provenance chain does not say "Issued by" or a plain "Valid" for an untrusted signer', async () => {
    const r = imageResult({ trustSource: 'none' });
    r.c2paChain = {
      active: r.c2paManifest!,
      ingredients: [{ assertions: [], isValid: true, signedBy: 'Parent Signer' }],
      manifestCount: 2,
    };
    await generateTrustReport(r, meta);
    expect(written).not.toContain('Issued by:');
    expect(written).toContain('Name in certificate:');
    expect(written).not.toContain('Valid');
    expect(written).toContain('Valid, signer not confirmed by a trust list');
  });

  const GREEN = '91,138,95';
  const AMBER = '180,140,50';
  const RED = '205,92,92';
  const LAPIS = '55,99,153';
  const colourOf = (prefix: string) => coloured.find((c) => c.text.startsWith(prefix))?.rgb;
  const signed = [{ code: 'claimSignature.validated', outcome: 'pass' as const }];

  it('draws the Status row green only when a trust list vouches for the signer', async () => {
    await generateTrustReport(imageResult({ trustSource: 'c2pa-trust-list' }), meta);
    expect(colourOf('Valid, and the signer is on a trust list')).toBe(GREEN);

    for (const trustSource of ['none', 'other'] as const) {
      coloured.length = 0;
      await generateTrustReport(imageResult({ trustSource }), meta);
      expect(colourOf('Valid, but')).toBe(AMBER);
    }

    coloured.length = 0;
    await generateTrustReport(imageResult({ trustSource: 'none', signedByThisInstall: true }), meta);
    expect(colourOf('Valid, signed by the Jura Trace install')).toBe(LAPIS);
  });

  it('a manifest that leaves part of the file unsigned is not drawn green', async () => {
    const r = imageResult({ trustSource: 'c2pa-trust-list', isValid: true });
    r.c2paValid = false;
    await generateTrustReport(r, meta);
    expect(written).not.toContain('Valid, and the signer is on a trust list');
    expect(coloured.find((c) => c.text === 'Status')).toBeTruthy();
    const statusIdx = coloured.findIndex((c) => c.text === 'Status');
    expect(coloured[statusIdx + 1].rgb).toBe(RED);
  });

  it('the validation summary passes a signature plainly only for a trust-listed signer', async () => {
    await generateTrustReport(
      imageResult({ trustSource: 'c2pa-trust-list', validationChecks: signed }),
      meta,
    );
    expect(written).toContain('Signature valid');
    expect(colourOf('[OK]')).toBe(GREEN);

    written.length = 0;
    coloured.length = 0;
    await generateTrustReport(imageResult({ trustSource: 'none', validationChecks: signed }), meta);
    expect(written).not.toContain('Signature valid');
    expect(written).not.toContain('[OK]');
    expect(written.join('\n')).toContain(
      'Signature intact, but no trust list vouches for the signer, so who signed cannot be confirmed.',
    );
    expect(colourOf('[!]')).toBe(AMBER);

    written.length = 0;
    coloured.length = 0;
    await generateTrustReport(imageResult({ trustSource: 'other', validationChecks: signed }), meta);
    expect(written.join('\n')).toContain(
      'Signature intact, but Jura Trace could not match the signer to the C2PA or Interim trust list',
    );
    expect(colourOf('[!]')).toBe(AMBER);

    written.length = 0;
    coloured.length = 0;
    await generateTrustReport(
      imageResult({ trustSource: 'none', signedByThisInstall: true, validationChecks: signed }),
      meta,
    );
    expect(written.join('\n')).toContain("signed on this computer with this install's own certificate");
    expect(colourOf('[-]')).toBe(LAPIS);
  });

  it('the methodology says the +0.10 needs a trust-listed signer', async () => {
    await generateTrustReport(imageResult({ trustSource: 'none' }), meta);
    const all = written.join('\n');
    expect(all).toContain('Valid manifest from a signer on the C2PA or Interim trust list: +0.10');
    expect(all).not.toContain('honest disclosure is not penalised');
  });

  it('a shared copy asks for the original file, whatever the score', async () => {
    const r = imageResult({});
    r.c2paValid = undefined;
    r.c2paManifest = undefined;
    r.overallTrust = 0.3;
    r.credentials = {
      state: 'none',
      signer: null,
      remoteUrl: null,
      readError: null,
      ingredients: null,
      aiDeclared: false,
      probablyStripped: true,
      summary: 'x',
    };
    await generateTrustReport(r, meta);
    expect(written.join('\n')).toContain('This looks like a shared copy.');
    expect(written.join('\n')).toContain('ask the sender for the original file, or for the photo sent as a document');

    written.length = 0;
    r.credentials.probablyStripped = false;
    await generateTrustReport(r, meta);
    expect(written.join('\n')).not.toContain('This looks like a shared copy.');
  });

  it('an interim credential signed after the freeze gets a neutral amber row (B7)', async () => {
    await generateTrustReport(
      imageResult({ trustSource: 'interim-trust-list', signedAfterInterimFreeze: true }),
      meta,
    );
    expect(colourOf('Signed after the Interim Trust List was frozen (1 January 2026)')).toBe(AMBER);
    expect(colourOf('Valid, and the signer is on a trust list')).toBe(GREEN);

    coloured.length = 0;
    written.length = 0;
    await generateTrustReport(imageResult({ trustSource: 'interim-trust-list' }), meta);
    expect(written.join('\n')).not.toContain('Interim Trust List was frozen');
  });

  it('a trusted signer keeps "Issued by"', async () => {
    await generateTrustReport(imageResult({ trustSource: 'c2pa-trust-list' }), meta);
    const all = written.join('\n');
    expect(all).toContain('Valid, and the signer is on a trust list');
    expect(written).toContain('Issued by');
    expect(all).toContain('Signed with a certificate on the C2PA trust list.');
  });
});
