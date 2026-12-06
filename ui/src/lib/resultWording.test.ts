// SPDX-License-Identifier: AGPL-3.0-or-later
import { describe, expect, it } from 'vitest';
import { aiCheckLead, basisLine, scoreCapLine, scoreCapLines, trustListLine, trustSourceLine } from './resultWording';
import * as W from './resultWording';

const base = { contentType: 'image', c2paValid: null, credentialsDeclareAi: false, insufficientSignal: false };

describe('basisLine', () => {
  it('names the statistical checks when there are no credentials', () => {
    expect(basisLine(base)).toBe(
      'Based on our statistical checks only. No Content Credentials were found.'
    );
  });
  it('names credentials when they are valid', () => {
    expect(basisLine({ ...base, c2paValid: true })).toBe(
      'Based on Content Credentials and our statistical checks.'
    );
  });
  it('rests on the credentials when they declare AI', () => {
    expect(basisLine({ ...base, c2paValid: true, credentialsDeclareAi: true })).toBe(
      'Based on Content Credentials: they say this was made with an AI tool.'
    );
  });
  it('never says statistical checks only when the file declares AI itself', () => {
    expect(
      basisLine({ ...base, scoreCaps: [{ kind: 'selfDeclaredAi', value: 0.25 }] })
    ).toBe("Based on the file's own metadata: it says this was made with an AI tool.");
    expect(
      basisLine({ ...base, scoreCaps: [{ kind: 'selfDeclaredComposite', value: 0.55 }] })
    ).toMatch(/^Based on the file's own metadata: it says parts/);
  });
  it('says when credentials failed', () => {
    expect(basisLine({ ...base, c2paValid: false })).toMatch(/did not pass validation/);
  });
  it('is absent for non-images and for insufficient signal', () => {
    expect(basisLine({ ...base, contentType: 'document' })).toBeNull();
    expect(basisLine({ ...base, insufficientSignal: true })).toBeNull();
  });
});

describe('scoreCapLine', () => {
  it('gives the value as a whole number and the reason', () => {
    expect(scoreCapLine({ kind: 'lowResolution', value: 0.55 })).toBe(
      'Capped at 55 because this image is small (under 1 megapixel, or under 768 pixels on its shorter side). Jura Trace does not give a small image a high score.'
    );
    expect(scoreCapLine({ kind: 'deepfakeSynthetic', value: 0.35 })).toBe(
      'Capped at 35 because the AI checks found patterns often seen in AI images.'
    );
  });
  it('is empty when nothing was capped', () => {
    expect(scoreCapLines(undefined)).toEqual([]);
    expect(scoreCapLines([])).toEqual([]);
  });
  it('keeps every reason when two caps set the score', () => {
    expect(
      scoreCapLines([
        { kind: 'lowResolution', value: 0.55 },
        { kind: 'deepfakeInconclusive', value: 0.55 },
      ])
    ).toHaveLength(2);
  });
});

describe('aiCheckLead', () => {
  it('reads differently for two images held to the same score', () => {
    expect(aiCheckLead('authentic', 'high')).toBe('AI check: looks like a camera photo (high confidence)');
    expect(aiCheckLead('inconclusive', 'low')).toBe('AI check: could not tell');
  });
  it('is null when the AI check did not run', () => {
    expect(aiCheckLead(undefined, undefined)).toBeNull();
  });
});

describe('trustListLine', () => {
  it('gives the fetch date in words', () => {
    expect(trustListLine('2026-12-01')).toBe(
      'Trust list: the C2PA trust list held on this device, fetched 1 December 2026. A signer added after that date shows as not trusted.'
    );
  });
  it('is null for older results or a bad value', () => {
    expect(trustListLine(undefined)).toBeNull();
    expect(trustListLine('')).toBeNull();
    expect(trustListLine('soon')).toBeNull();
  });
});

describe('trustSourceLine', () => {
  it('tells the two lists apart', () => {
    expect(trustSourceLine('c2pa-trust-list')).toBe('Signed with a certificate on the C2PA trust list.');
    expect(trustSourceLine('interim-trust-list')).toMatch(/older Interim Trust List, which closed in January 2026/);
  });
  it('says when the signer is on no list (A1), and nothing when unknown', () => {
    expect(trustSourceLine('none')).toMatch(/not on any trust list/);
    expect(trustSourceLine(undefined)).toBeNull();
  });
});

describe('revocation (provenance review A8)', () => {
  it('is chosen from the codes c2pa-rs gave', () => {
    expect(W.revocationLine([{ code: 'signingCredential.ocsp.notRevoked' }])).toBe(W.REVOCATION_NOT_REVOKED);
    expect(W.revocationLine([{ code: 'signingCredential.ocsp.revoked' }])).toBe(W.REVOCATION_REVOKED);
    expect(W.revocationLine([{ code: 'signingCredential.ocsp.skipped' }])).toBe(W.REVOCATION_NOT_CHECKED);
    expect(W.revocationLine(undefined)).toBe(W.REVOCATION_NOT_CHECKED);
  });
  it('never says Enhanced mode checks revocation, and says nothing is fetched', () => {
    expect(W.REVOCATION_NOT_CHECKED).toMatch(/never contacts certificate authorities, in either network mode/);
    expect(W.REVOCATION_NOT_REVOKED).toMatch(/did not contact the certificate authority/);
    // A stored response speaks only for when it was issued.
    expect(W.REVOCATION_NOT_REVOKED).toMatch(/a later revocation would not show here/);
  });
});

describe('provenance card count (provenance review A9)', () => {
  it('does not count missing credentials as a pass', () => {
    expect(W.provenanceCountLine(false, null, false, 'none')).toBe('1 of 1 passed, no Content Credentials');
    expect(W.provenanceCountLine(true, undefined, false, 'none')).toBe('0 of 1 passed, no Content Credentials');
    expect(W.provenanceCountLine(false, null, true, 'none')).toBe('1 of 1 passed, Content Credentials could not be read');
  });
  it('counts credentials when present, and flags an unconfirmed signer', () => {
    expect(W.provenanceCountLine(false, true, false, 'valid')).toBe('2 of 2 passed');
    expect(W.provenanceCountLine(false, true, false, 'untrusted')).toBe('2 of 2 passed, signer not confirmed');
    expect(W.provenanceCountLine(true, false, false, 'invalid')).toBe('0 of 2 passed');
  });
});

describe('shared copies (provenance review A5)', () => {
  it('an image with no EXIF looks like a shared copy', () => {
    expect(W.looksLikeSharedCopy({ probablyStripped: true })).toBe(true);
    expect(W.looksLikeSharedCopy({ probablyStripped: false })).toBe(false);
    expect(W.looksLikeSharedCopy(null)).toBe(false);
    expect(W.looksLikeSharedCopy(undefined)).toBe(false);
  });
  it('says what a shared copy cannot show, and what to ask for', () => {
    expect(W.SHARED_COPY_NOTE).toMatch(/cannot show where it came from/);
    expect(W.SHARED_COPY_NOTE).toMatch(/ask the sender for the original file, or for the photo sent as a document/);
    expect(W.SHARED_COPY_NOTE).not.toMatch(/verif|prove|guarantee|—/i);
  });
});

describe('signer trust (provenance review A1)', () => {
  it('the interim freeze line is neutral (B7)', () => {
    expect(W.INTERIM_FREEZE_LINE).toMatch(/^Signed after the Interim Trust List was frozen \(1 January 2026\);/);
    expect(W.INTERIM_FREEZE_LINE).not.toMatch(/invalid|verif|prove|guarantee|authentic|—| - /i);
  });

  it('the PDF summary never passes an unvouched signature plainly', () => {
    expect(W.untrustedSignatureLine('none')).toMatch(/^Signature intact, but no trust list vouches for the signer/);
    expect(W.untrustedSignatureLine('other')).toMatch(/could not match the signer to the C2PA or Interim trust list/);
    expect(W.untrustedSignatureLine(undefined)).toMatch(/could not tell whether a trust list vouches/);
    for (const s of [
      W.untrustedSignatureLine('none'),
      W.untrustedSignatureLine('other'),
      W.untrustedSignatureLine(undefined),
      W.OWN_INSTALL_SIGNATURE_LINE,
    ]) {
      expect(s).not.toMatch(/verif|prove|guarantee|authentic|valid|—| - /i);
    }
  });

  it('only a trust list makes the seal green', () => {
    expect(W.c2paSealState(true, 'c2pa-trust-list')).toBe('valid');
    expect(W.c2paSealState(true, 'interim-trust-list')).toBe('valid');
    // Paul, 5 Dec: a signer trusted by neither list is amber, not green.
    expect(W.c2paSealState(true, 'other')).toBe('untrusted');
    expect(W.signerTrusted('other')).toBe(false);
    expect(W.untrustedSignerLine('other')).toBe(W.OTHER_ANCHOR_SIGNER_LINE);
    expect(W.OTHER_ANCHOR_SIGNER_LINE).not.toMatch(/verif|prove|guarantee|—/i);
    expect(W.c2paSealState(true, 'none')).toBe('untrusted');
    expect(W.c2paSealState(true, undefined)).toBe('untrusted');
    expect(W.c2paSealState(false, 'c2pa-trust-list')).toBe('invalid');
    expect(W.c2paSealState(null, undefined)).toBe('none');
  });

  it("this install's own credential gets its own state, not green and not amber (F1)", () => {
    expect(W.c2paSealState(true, 'none', true)).toBe('own');
    expect(W.c2paSealState(true, undefined, true)).toBe('own');
    // A trust list still wins, and an invalid credential is invalid.
    expect(W.c2paSealState(true, 'c2pa-trust-list', true)).toBe('valid');
    expect(W.c2paSealState(false, 'none', true)).toBe('invalid');
    expect(W.OWN_INSTALL_LINE).toMatch(/^Signed on this computer by Jura Trace\./);
    expect(W.c2paStatusText(true, 'none', true)).toMatch(/install that made this report/);
    expect(W.provenanceCountLine(false, true, false, 'own')).toBe('2 of 2 passed');
    for (const s of [W.OWN_INSTALL_LINE, W.OWN_INSTALL_SHORT, W.c2paStatusText(true, 'none', true)!]) {
      expect(s).not.toMatch(/verif|prove|guarantee|authentic|—/i);
    }
  });

  it('credentials kept online: a warning without Enhanced mode, labels for each state (C3)', () => {
    expect(W.REMOTE_NOT_FETCHED_SHORT).toMatch(/Enhanced mode is off/);
    expect(W.REMOTE_NOT_FETCHED_SHORT).toMatch(/Switch Enhanced mode on/);
    expect(W.remoteSealLabel('remoteNotFetched')).toMatch(/Enhanced mode is off/);
    expect(W.remoteSealLabel('remoteUnavailable')).toMatch(/could not be fetched/);
    expect(W.remoteSealLabel('valid')).toMatch(/not counted in the score/);
    expect(W.provenanceCountLine(false, null, true, 'none', 'valid')).toBe(
      '1 of 1 passed, kept online, shown but not scored'
    );
    expect(W.provenanceCountLine(false, null, true, 'none', 'remoteNotFetched')).toBe(
      '1 of 1 passed, kept online, not read'
    );
    expect(W.provenanceCountLine(false, null, true, 'none')).toBe(
      '1 of 1 passed, Content Credentials could not be read'
    );
    for (const s of [
      W.remoteStatusShort('valid'),
      W.remoteStatusShort('invalid'),
      W.REMOTE_NOT_FETCHED_SHORT,
      W.remoteSealLabel('remoteNotFetched'),
      W.remoteSealLabel('remoteUnavailable'),
      W.remoteSealLabel('valid'),
    ]) {
      expect(s).not.toMatch(/verif|prove|guarantee|—/i);
    }
  });

  it('an untrusted signer reads as unconfirmed, never verified', () => {
    expect(W.untrustedSignerLine('none')).toBe(
      'Content Credentials present; the signer is not on a trust list, so who signed cannot be confirmed.'
    );
    // An older result with no trust source does not claim "not on a list".
    expect(W.untrustedSignerLine(undefined)).not.toMatch(/is not on a trust list/);
    for (const s of [W.UNTRUSTED_SIGNER_LINE, W.UNKNOWN_SIGNER_TRUST_LINE]) {
      expect(s).not.toMatch(/verif|prove|guarantee|Issued by/i);
    }
  });

  it('older results fall back to the validation codes', () => {
    expect(W.effectiveTrustSource({ trustSource: 'none', validationChecks: [{ code: 'signingCredential.trusted' }] })).toBe('none');
    expect(W.effectiveTrustSource({ validationChecks: [{ code: 'signingCredential.trusted' }] })).toBe('trust-list-unknown');
    expect(W.c2paSealState(true, 'trust-list-unknown')).toBe('valid');
    expect(W.trustSourceLine('trust-list-unknown')).toMatch(/does not record which one/);
    expect(W.effectiveTrustSource({ validationChecks: [{ code: 'signingCredential.untrusted' }] })).toBe('none');
    expect(W.effectiveTrustSource({ validationChecks: [] })).toBeUndefined();
    expect(W.effectiveTrustSource(null)).toBeUndefined();
  });

  it('the PDF status has three values', () => {
    expect(W.c2paStatusText(true, 'c2pa-trust-list')).toBe('Valid, and the signer is on a trust list');
    expect(W.c2paStatusText(true, 'none')).toMatch(/^Valid, but the signer is not on a trust list/);
    expect(W.c2paStatusText(true, undefined)).toMatch(/could not tell/);
    expect(W.c2paStatusText(false, 'c2pa-trust-list')).toBeNull();
  });
});

describe('watermark wording', () => {
  const all = [
    W.WATERMARK_IN_MANIFEST,
    W.WATERMARK_MANIFEST_NOT_VALID,
    W.WATERMARK_MANIFEST_NOT_TRUSTED,
    W.WATERMARK_COMPARE_NOTE,
    W.WATERMARK_NOT_MATCHED,
    W.WATERMARK_NO_MARK,
    ...Object.values(W.WATERMARK_NOT_RUN),
    W.WATERMARK_THIS_FILE,
    W.WATERMARK_REGISTER_THUMBNAIL,
    W.WATERMARK_NO_PREVIEW,
    W.WATERMARK_NO_THUMBNAIL,
    W.WATERMARK_MANIFEST_ONLY_NOTE,
    W.watermarkRegisterLine('photo.jpg', '2026-11-30T12:00:00Z', true),
    W.watermarkRegisterLine('photo.jpg', '2026-11-30T12:00:00Z', false),
    W.MONITOR_WATERMARK_IN_MANIFEST,
    W.MONITOR_WATERMARK_NOTE,
    W.monitorWatermarkLine({ fileName: 'photo.jpg', markedAt: '2026-11-30T12:00:00Z', signed: true })!,
    W.monitorWatermarkLine({ fileName: 'photo.jpg', markedAt: '2026-11-30T12:00:00Z', signed: false })!,
  ];

  it.each(all)('keeps to the wording rules: %s', (line) => {
    expect(line).not.toMatch(/verified|compliant|AI detection tool|AI Act/i);
    expect(line).not.toContain('—');
    expect(line).not.toContain(' - ');
  });

  it('names the file and the date in words', () => {
    expect(W.watermarkRegisterLine('photo.jpg', '2026-11-30T12:00:00Z', true)).toBe(
      'Watermark found. It is linked to signed file photo.jpg, marked on 30 November 2026.'
    );
    expect(W.watermarkRegisterLine('photo.jpg', '2026-11-30T12:00:00Z', false)).toBe(
      'Watermark found. It is linked to photo.jpg, marked on 30 November 2026. That copy was not signed.'
    );
  });

  describe('Watched Locations watermark (B4 part 2)', () => {
    const at = '2026-11-30T12:00:00Z';

    it('says a signed marked picture is at this address', () => {
      expect(W.monitorWatermarkLine({ fileName: 'harbour_wm.jpg', markedAt: at, signed: true })).toBe(
        'Your marked picture is at this address. It is linked to signed file harbour_wm.jpg, marked on 30 November 2026.'
      );
    });

    it('says when the marked copy was not signed', () => {
      expect(W.monitorWatermarkLine({ fileName: 'harbour_wm.jpg', markedAt: at, signed: false })).toBe(
        'Your marked picture is at this address. It is linked to harbour_wm.jpg, marked on 30 November 2026. That copy was not signed.'
      );
    });

    it('says when the mark matches the picture’s own credentials', () => {
      expect(W.monitorWatermarkLine({ inManifest: true })).toBe(
        'The watermark in this picture matches its own Content Credentials.'
      );
    });

    it('says nothing without a link', () => {
      expect(W.monitorWatermarkLine(undefined)).toBeNull();
      expect(W.monitorWatermarkLine(null)).toBeNull();
    });

    it('keeps the note exact', () => {
      expect(W.MONITOR_WATERMARK_NOTE).toBe(
        "A watermark is shown only when it matches a picture marked on this computer or the picture's own Content Credentials. A missing watermark tells you nothing."
      );
    });

    it('never shows a mark ID', () => {
      // Whatever extra fields reach the helper, only the file name and date are used.
      const withId = { fileName: 'harbour_wm.jpg', markedAt: at, signed: true, markId: '0123456789abcdef' };
      const lines = [
        W.monitorWatermarkLine(withId),
        W.monitorWatermarkLine({ ...withId, signed: false }),
        W.monitorWatermarkLine({ inManifest: true, markId: '0123456789abcdef' } as { inManifest: true }),
        W.MONITOR_WATERMARK_NOTE,
      ];
      for (const line of lines) {
        expect(line).not.toBeNull();
        expect(line).not.toMatch(/[0-9a-f]{16}/i);
        expect(line).not.toContain('0123456789abcdef');
      }
    });
  });

  it('keeps a date it cannot read as it is', () => {
    expect(W.watermarkDate('soon')).toBe('soon');
  });

  it('says when the credentials recording a mark are weak', () => {
    expect(W.watermarkManifestCaveat(false, 'c2pa-trust-list')).toBe(W.WATERMARK_MANIFEST_NOT_VALID);
    expect(W.watermarkManifestCaveat(undefined, undefined)).toBe(W.WATERMARK_MANIFEST_NOT_VALID);
    expect(W.watermarkManifestCaveat(true, 'none')).toBe(W.WATERMARK_MANIFEST_NOT_TRUSTED);
    expect(W.watermarkManifestCaveat(true, 'c2pa-trust-list')).toBeNull();
    expect(W.watermarkManifestCaveat(true, 'interim-trust-list')).toBeNull();
    expect(W.watermarkManifestCaveat(true, 'other')).not.toBeNull();
    // Only positive trust counts, as elsewhere on the page.
    expect(W.watermarkManifestCaveat(true, undefined)).toBe(W.WATERMARK_MANIFEST_NOT_TRUSTED);
  });
});
