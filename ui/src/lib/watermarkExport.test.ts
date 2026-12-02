// SPDX-License-Identifier: AGPL-3.0-or-later
import { describe, expect, it } from 'vitest';
import JSZip from 'jszip';
import type { VerificationResult, WatermarkCheck } from './types';
import { watermarkReaderRan, withWatermarkOutcomeOnly } from './watermarkExport';
import { exportCaseZip } from './zip';

const matched: WatermarkCheck = {
  state: 'matched',
  algorithm: 'com.adobe.trustmark.Q',
  inManifest: true,
  markId: '0a1b2c3d4e5f6071',
  bitsCorrected: 1,
  register: {
    markId: '0a1b2c3d4e5f6071',
    fileName: 'harbour_wm.jpg',
    markedAt: '2026-12-02T10:00:00+00:00',
    signedAt: '2026-12-02T10:05:00+00:00',
    hasCredentials: true,
  },
};

function result(check: WatermarkCheck | null, detectorsRun: string[] = []): VerificationResult {
  return {
    sourceType: 'file',
    contentType: 'image',
    mode: 'standard',
    overallTrust: 0.5,
    metadataFlags: [],
    detectorsRun,
    watermarkCheck: check,
  } as unknown as VerificationResult;
}

const LEAKS = ['0a1b2c3d4e5f6071', 'harbour_wm', 'markedAt', 'signedAt', 'bitsCorrected', 'register'];

describe('withWatermarkOutcomeOnly', () => {
  it('keeps only state and inManifest', () => {
    const out = withWatermarkOutcomeOnly(result(matched));
    expect(out.watermarkCheck).toEqual({ state: 'matched', inManifest: true });
    const text = JSON.stringify(out);
    for (const leak of LEAKS) expect(text).not.toContain(leak);
  });

  it('leaves a result without a check alone and does not change the original', () => {
    const r = result(null);
    expect(withWatermarkOutcomeOnly(r)).toBe(r);
    const m = result(matched);
    withWatermarkOutcomeOnly(m);
    expect(m.watermarkCheck?.register?.fileName).toBe('harbour_wm.jpg');
  });
});

describe('watermarkReaderRan', () => {
  it('is true for matched, notMatched and noMark only', () => {
    expect(watermarkReaderRan(matched)).toBe(true);
    expect(watermarkReaderRan({ ...matched, state: 'notMatched' })).toBe(true);
    expect(watermarkReaderRan({ ...matched, state: 'noMark' })).toBe(true);
    expect(watermarkReaderRan({ ...matched, state: 'notRun', notRunReason: 'readFailed' })).toBe(false);
    expect(watermarkReaderRan(null)).toBe(false);
    expect(watermarkReaderRan(undefined)).toBe(false);
  });
});

describe('exportCaseZip and the watermark check', () => {
  async function files(r: VerificationResult) {
    const blob = await exportCaseZip(r, { fileName: 'x.jpg', fileSize: 1, exportedAt: '2026-12-02T12:00:00Z' });
    const zip = await JSZip.loadAsync(await blob.arrayBuffer());
    return {
      report: await zip.file('report.json')!.async('string'),
      detectors: JSON.parse(await zip.file('detectors-run.json')!.async('string')),
    };
  }

  it('report.json carries the outcome without the register link', async () => {
    const { report } = await files(result(matched, ['c2pa', 'watermark']));
    expect(JSON.parse(report).watermarkCheck).toEqual({ state: 'matched', inManifest: true });
    for (const leak of LEAKS) expect(report).not.toContain(leak);
  });

  it('the legacy detector list names the watermark only when the reader ran', async () => {
    const ran = await files(result({ ...matched, state: 'noMark' }));
    expect(ran.detectors.detectorsRun).toContain('watermark');
    const notRun = await files(
      result({ state: 'notRun', algorithm: 'com.adobe.trustmark.Q', inManifest: false, notRunReason: 'sidecarUnavailable' })
    );
    expect(notRun.detectors.detectorsRun).not.toContain('watermark');
  });
});
