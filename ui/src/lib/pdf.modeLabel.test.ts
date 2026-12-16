// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * BL-DOC-009 (v1.3.1): the report names the check mode the way the screen
 * does, Quick or Deep. It used to print "Standard" for a Quick check. The
 * only "Standard" left in the report is the offline network mode.
 *
 * jsPDF's output is compressed, so this replaces it with a recorder that
 * keeps every string the report writes (as pdf.documentMode.test.ts does).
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

import { generateTrustReport, reportModeLabel } from './pdf';
import type { VerificationResult } from './types';

const meta = { fileName: 'photo.jpg', fileSize: 2048, analysedAt: '2026-12-16T12:00:00Z' };

function imageResult(mode: VerificationResult['mode']): VerificationResult {
  return {
    sourceType: 'file',
    contentType: 'image',
    metadataFlags: [],
    overallTrust: 0.5,
    mode,
    detectorsRun: ['exif_anomaly', 'c2pa'],
    verdict: {
      band: 'uncertain',
      score: 0.5,
      ceilingApplied: null,
      bandBoundaries: { trusted: 0.7, uncertain: 0.4 },
    },
  };
}

/** Every mode word the report prints after a mode label. */
function printedModes(): string[] {
  const all = written.join('\n');
  const found: string[] = [];
  for (const m of all.matchAll(/(?:Analysis [Mm]ode\n?|content in )(\w+)/g)) found.push(m[1]);
  return found;
}

describe('reportModeLabel', () => {
  it('prints Quick for the standard and quick modes, and for a missing mode', () => {
    expect(reportModeLabel('standard')).toBe('Quick');
    expect(reportModeLabel('quick')).toBe('Quick');
    expect(reportModeLabel(undefined)).toBe('Quick');
    expect(reportModeLabel(null)).toBe('Quick');
  });

  it('prints Deep for deep, and for the retired archival mode', () => {
    expect(reportModeLabel('deep')).toBe('Deep');
    expect(reportModeLabel('archival')).toBe('Deep');
    expect(reportModeLabel('DEEP')).toBe('Deep');
  });
});

describe('the trust report names the check mode as the screen does', () => {
  beforeEach(() => {
    written.length = 0;
  });

  for (const format of ['standard', 'berkeley'] as const) {
    it(`a Quick check prints Quick, never Standard (${format} format)`, async () => {
      await generateTrustReport(imageResult('standard'), meta, { analystName: 'A' }, format);
      const modes = printedModes();
      expect(modes.length).toBeGreaterThan(0);
      expect(modes.every((m) => m === 'Quick')).toBe(true);
      // "Standard" is never printed as a check mode. It survives only as
      // the offline network mode, and inside cited standards.
      expect(written).not.toContain('Standard');
      expect(written.join('\n')).not.toMatch(/Standard mode/);
    });

    it(`a Deep check prints Deep (${format} format)`, async () => {
      await generateTrustReport(imageResult('deep'), meta, { analystName: 'A' }, format);
      const modes = printedModes();
      expect(modes.length).toBeGreaterThan(0);
      expect(modes.every((m) => m === 'Deep')).toBe(true);
    });
  }
});
