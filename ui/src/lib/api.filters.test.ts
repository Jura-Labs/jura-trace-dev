// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * Pins the file-picker contract for the Protect and Verify workflows.
 *
 * v1.0 narrowed (2026-05-22) the Protect dialog to the four formats
 * accepted by our C2PA Validator submission (JPEG / PNG / TIFF / WebP),
 * because c2pa-rs can sign more formats than our validator submission
 * covers, and the Generator-track pre-submission audit recommended we
 * not produce signed output we cannot claim is conformant.
 *
 * Verify keeps a wider image set (HEIC / HEIF / AVIF included) because
 * forensic analysis runs without signing. Video + audio dropped from both
 * surfaces (deferred per project_v1_video_audio_drop). PDF is on Verify
 * only, as read only document mode (B5); Protect never lists it.
 *
 * The 2026-04-28 format-support truth-grid (JTV-105) earlier excluded
 * formats with no detector path; that exclusion list is unchanged:
 *
 *   - webm / mkv / avi — no C2PA, no watermark, no fingerprint, no trust
 *   - docx / odt / epub / txt — 0.50 trust with zero analysis
 *   - gif — animated frames have no C2PA / watermark / fingerprint
 *   - wav / mp3 / flac / ogg / aac / m4a — overfitted audio deepfake model
 *   - stl / obj / gltf / glb — no detector path
 *
 * If a future PR re-adds any of these (or re-adds video / PDF before the
 * v1.0.1 / v1.1 unhide) this spec fails before pilots see the regression.
 */
import { describe, expect, it } from 'vitest';
import { PROTECT_FILE_FILTERS, VERIFY_FILE_FILTERS } from './api';

const PROHIBITED_FOR_V1_0 = [
  // No detector path
  'webm', 'mkv', 'avi', 'docx', 'gif',
  // Audio dropped to v1.1 (JTV-110 AASIST retrain)
  'wav', 'mp3', 'flac', 'ogg', 'aac', 'm4a',
  // 3D — no detector path
  'stl', 'obj', 'gltf', 'glb',
  // Video deferred to v1.0.1 per project_v1_video_audio_drop
  'mp4', 'mov',
];

const REQUIRED_PROTECT_V1_0 = [
  // C2PA Validator-conformant scope only (Validator submission 2026-05-06)
  'jpg', 'jpeg', 'png', 'tiff', 'tif', 'webp',
  // v1.3.0: watermarked, never signed.
  'bmp',
  // v1.3.0: fingerprinted, never signed or watermarked.
  'heic', 'heif', 'avif',
];

const REQUIRED_VERIFY_V1_0 = [
  // Wider image set than Protect — forensic analysis doesn't require
  // C2PA validator conformance.
  'jpg', 'jpeg', 'png', 'tiff', 'tif', 'webp',
  'heic', 'heif', 'avif',
  // B5: PDFs are read in document mode (bulk verify uses this list).
  'pdf',
  // Content Credentials only, no score (credentialsOnly).
  'mp4', 'mov', 'm4a',
];

// What the Check pickers still leave out. MP4, MOV and M4A are read for
// Content Credentials only, so they are listed for Check, not Protect.
const PROHIBITED_FOR_VERIFY = PROHIBITED_FOR_V1_0.filter((ext) => !['mp4', 'mov', 'm4a'].includes(ext));

const PROHIBITED_FOR_PROTECT_V1_0 = [
  // B5: Jura Trace does not sign or watermark PDF files.
  'pdf',
];

const flatten = (
  filters: { name: string; extensions: string[] }[],
): string[] =>
  filters.flatMap((f) => f.extensions);

describe('PROTECT_FILE_FILTERS', () => {
  const all = flatten(PROTECT_FILE_FILTERS);

  it.each(PROHIBITED_FOR_V1_0)(
    'does not list %s (excluded by JTV-105 truth-grid)',
    (ext) => {
      expect(all).not.toContain(ext);
    },
  );

  it.each(PROHIBITED_FOR_PROTECT_V1_0)(
    'does not list %s (outside Validator-conformant scope)',
    (ext) => {
      expect(all).not.toContain(ext);
    },
  );

  it.each(REQUIRED_PROTECT_V1_0)(
    'lists %s (a format Protect takes)',
    (ext) => {
      expect(all).toContain(ext);
    },
  );

  it('has a single category', () => {
    const names = PROTECT_FILE_FILTERS.map((f) => f.name);
    expect(names).toEqual(['Images Jura Trace can protect']);
  });
});

describe('VERIFY_FILE_FILTERS', () => {
  const all = flatten(VERIFY_FILE_FILTERS);

  it.each(PROHIBITED_FOR_VERIFY)(
    'does not list %s (excluded by JTV-105 truth-grid)',
    (ext) => {
      expect(all).not.toContain(ext);
    },
  );

  it.each(REQUIRED_VERIFY_V1_0)(
    'lists %s (supported v1.0 verify format)',
    (ext) => {
      expect(all).toContain(ext);
    },
  );
});
