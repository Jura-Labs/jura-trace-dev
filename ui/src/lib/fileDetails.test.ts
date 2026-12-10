// SPDX-License-Identifier: AGPL-3.0-or-later
import { describe, expect, it } from 'vitest';
import {
  CAMERA_CLOCK_NOTE,
  CAMERA_DETAILS_NOT_READ,
  FILE_NAME_NO_PATTERN,
  FINDING_TONE_WORD,
  LOCATION_NOTE,
  NOTHING_OUT_OF_PLACE,
  NO_CAMERA_DETAILS,
  PERSONAL_DETAILS_NOTE,
  THUMBNAIL_LINES,
  fieldsLine,
  fileNameView,
  findingTone,
  formatAperture,
  formatCameraDate,
  formatCoordinates,
  formatExposure,
  formatFocalLength,
  hasNoCameraDetails,
  jpegQualityNote,
  jpegQualityValue,
  listedFindings,
  noCameraDetailsLine,
  thumbnailLine,
  thumbnailNumbers,
  thumbnailState,
  tidy,
} from './fileDetails';
import { checkState } from './scoring';
import type { AnomalyFinding, ThumbnailCheck } from './types';

const finding = (checkId: string, severity: AnomalyFinding['severity'], description = 'd'): AnomalyFinding => ({
  checkId,
  severity,
  title: checkId,
  description,
  category: 'c',
});

describe('tidy', () => {
  it('turns a dash that breaks a sentence into a comma', () => {
    expect(tidy('Thumbnail matches full image — no change detected.')).toBe(
      'Thumbnail matches full image, no change detected.'
    );
  });
  it('keeps hyphens inside words and copes with nothing', () => {
    expect(tidy('post-capture')).toBe('post-capture');
    expect(tidy(null)).toBe('');
  });
});

describe('findings', () => {
  it('shows a word for each severity, never the raw tag', () => {
    expect(FINDING_TONE_WORD[findingTone(finding('x', 'critical'))]).toBe('Does not fit');
    expect(FINDING_TONE_WORD[findingTone(finding('x', 'high'))]).toBe('Does not fit');
    expect(FINDING_TONE_WORD[findingTone(finding('x', 'medium'))]).toBe('Worth a look');
    expect(FINDING_TONE_WORD[findingTone(finding('x', 'low'))]).toBe('Note');
    expect(FINDING_TONE_WORD[findingTone(finding('x', 'info'))]).toBe('Note');
  });
  it('treats missing camera details as a note whatever the engine severity', () => {
    expect(findingTone(finding('no_exif_data', 'high'))).toBe('note');
  });
  it('knows a file has no camera details from the flag or from the finding', () => {
    expect(hasNoCameraDetails({ hasExif: false, findings: [] })).toBe(true);
    expect(hasNoCameraDetails({ findings: [finding('no_exif_data', 'high')] })).toBe(true);
    expect(hasNoCameraDetails({ hasExif: true, findings: [finding('x', 'high')] })).toBe(false);
    expect(hasNoCameraDetails({ findings: [] })).toBe(false);
    expect(hasNoCameraDetails(null)).toBe(false);
  });
  it('uses the engine sentence for a file with no camera details, else a fallback', () => {
    expect(noCameraDetailsLine([finding('no_exif_data', 'high', 'No EXIF here — common.')])).toBe(
      'No EXIF here, common.'
    );
    expect(noCameraDetailsLine([])).toBe(NO_CAMERA_DETAILS);
    expect(noCameraDetailsLine(null)).toBe(NO_CAMERA_DETAILS);
  });
  it('lists the other findings, most serious at the top, without the missing-details one', () => {
    const out = listedFindings([
      finding('low1', 'low'),
      finding('no_exif_data', 'high'),
      finding('crit', 'critical'),
      finding('med', 'medium'),
    ]);
    expect(out.map((f) => f.checkId)).toEqual(['crit', 'med', 'low1']);
    expect(listedFindings(null)).toEqual([]);
  });
  it('says how many fields are filled in words', () => {
    expect(fieldsLine(12, 16)).toBe('12 of 16 common camera fields filled in');
  });
});

describe('checkState for file details', () => {
  const ctx = { aiSuppressed: false, c2paDeclaresAi: false, c2paSeal: null };
  it('reads Inconclusive, not Flagged, for a file with no camera details', () => {
    const r = { exifAnalysis: { findings: [{ severity: 'high', checkId: 'no_exif_data' }] } };
    expect(checkState(r, 'exif_anomaly', ctx)).toBe('inconclusive');
  });
  it('still flags another high finding on the same file', () => {
    const r = {
      exifAnalysis: {
        findings: [
          { severity: 'high', checkId: 'no_exif_data' },
          { severity: 'high', checkId: 'xmp_ai_digital_source' },
        ],
      },
    };
    expect(checkState(r, 'exif_anomaly', ctx)).toBe('concern');
  });
  it('still flags a high finding that carries no check id (older results)', () => {
    expect(checkState({ exifAnalysis: { findings: [{ severity: 'high' }] } }, 'exif_anomaly', ctx)).toBe('concern');
  });
});

describe('fileNameView', () => {
  it('gives a sentence and no chip when the name matches nothing', () => {
    const v = fileNameView({
      pattern: 'unknown',
      confidence: 0,
      matchedPattern: null,
      summary: 'Filename does not match any known provenance pattern.',
    });
    expect(v.chip).toBeNull();
    expect(v.sentence).toBe(FILE_NAME_NO_PATTERN);
    expect(v.matched).toBeNull();
  });
  it('labels a camera-style name and says a name is easy to change', () => {
    const v = fileNameView({
      pattern: 'camera',
      confidence: 0.9,
      matchedPattern: 'Canon IMG_NNNN',
      summary: 'Filename matches the Canon IMG_NNNN camera naming convention.',
    });
    expect(v.chip).toBe('Camera-style name');
    expect(v.chipTone).toBe('camera');
    expect(v.sentence).toBe('The file name matches the Canon IMG_NNNN camera naming convention.');
    expect(v.meaning).toMatch(/easy to change/);
    expect(v.matched).toBe('Canon IMG_NNNN');
  });
  it('removes the dash from a social media summary', () => {
    const v = fileNameView({
      pattern: 'social_media',
      confidence: 0.65,
      matchedPattern: 'Facebook numeric media ID',
      summary: 'Filename is a long numeric ID — typical of Facebook/Instagram media downloads.',
    });
    expect(v.chip).toBe('Social media-style name');
    expect(v.sentence).toBe('The file name is a long numeric ID, typical of Facebook/Instagram media downloads.');
  });
  it('rewrites the generic-name summary, which spoke of a provenance signal', () => {
    const v = fileNameView({
      pattern: 'web_download',
      confidence: 0.55,
      matchedPattern: "Generic filename 'image*'",
      summary: "Generic filename starting with 'image' — no provenance signal.",
    });
    expect(v.sentence).not.toMatch(/provenance/);
    expect(v.meaning).toBe('This tells you nothing either way.');
  });
  it('marks an AI tool name in amber', () => {
    const v = fileNameView({
      pattern: 'ai_generated',
      confidence: 0.9,
      matchedPattern: 'Known AI generator name in filename',
      summary: 'Filename contains a known AI image generator name.',
    });
    expect(v.chipTone).toBe('ai');
    expect(v.chip).toBe('Names an AI tool');
  });
});

describe('camera detail values', () => {
  it('writes the date in words and keeps the clock time', () => {
    expect(formatCameraDate('2025-02-15 15:35:27')).toBe('15 February 2025, 15:35:27');
    expect(formatCameraDate('2025:03:14 10:22:31')).toBe('14 March 2025, 10:22:31');
    expect(formatCameraDate('2019-07-25')).toBe('25 July 2019');
  });
  it('returns anything that is not a date as it is', () => {
    expect(formatCameraDate('0000:00:00 00:00:00')).toBe('0000:00:00 00:00:00');
    expect(formatCameraDate('yesterday')).toBe('yesterday');
    expect(formatCameraDate(undefined)).toBe('');
  });
  it('rounds a long shutter fraction and adds the unit', () => {
    expect(formatExposure('1/149.45449110745778 s')).toBe('1/149 s');
    expect(formatExposure('1/120')).toBe('1/120 s');
    expect(formatExposure('1/2.5 s')).toBe('1/2.5 s');
    expect(formatExposure('0.5')).toBe('0.5 s');
    expect(formatExposure('2 s')).toBe('2 s');
    expect(formatExposure('bulb')).toBe('bulb');
  });
  it('adds f/ and mm when the value has no unit, and keeps one that has', () => {
    expect(formatAperture('1.68')).toBe('f/1.68');
    expect(formatAperture('f/1.8')).toBe('f/1.8');
    expect(formatFocalLength('6.9')).toBe('6.9 mm');
    expect(formatFocalLength('6.9 mm')).toBe('6.9 mm');
  });
  it('writes coordinates with the hemisphere in letters', () => {
    expect(formatCoordinates(55.6761, 12.5683)).toBe('55.67610° N, 12.56830° E');
    expect(formatCoordinates(-33.8688, -70.6693)).toBe('33.86880° S, 70.66930° W');
  });
});

describe('JPEG quality', () => {
  it('reads "about N out of 100"', () => {
    expect(jpegQualityValue(72.4)).toBe('about 72 out of 100');
  });
  it('explains the three ranges and says it is not a result', () => {
    expect(jpegQualityNote(94)).toMatch(/^Lightly compressed/);
    expect(jpegQualityNote(90)).toMatch(/^Lightly compressed/);
    expect(jpegQualityNote(75)).toMatch(/^Moderately compressed/);
    expect(jpegQualityNote(69)).toMatch(/^Heavily compressed/);
    for (const q of [94, 75, 40]) expect(jpegQualityNote(q)).toMatch(/not a result from a check/);
  });
});

describe('preview picture in the file', () => {
  const tc = (over: Partial<ThumbnailCheck>): ThumbnailCheck => ({
    hasThumbnail: true,
    mismatch: false,
    summary: 'Thumbnail matches full image — no post-capture modification detected.',
    ...over,
  });
  it('is none without a preview', () => {
    expect(thumbnailState(null)).toBe('none');
    expect(thumbnailState(tc({ hasThumbnail: false }))).toBe('none');
    expect(thumbnailLine(tc({ hasThumbnail: false }))).toBeNull();
  });
  it('never calls a preview with no measurement a match', () => {
    // What the engine returns for src-tauri/samples/camera-photo.jpg.
    const real = tc({ thumbnailWidth: null, thumbnailHeight: null, hammingDistance: null, differenceScore: null });
    expect(thumbnailState(real)).toBe('not-compared');
    expect(thumbnailLine(real)).toBe(THUMBNAIL_LINES['not-compared']);
    expect(thumbnailNumbers(real)).toBe('');
  });
  it('follows the engine when it says no comparison ran', () => {
    const unread = tc({ status: 'notCompared', reason: 'previewUnreadable', mismatch: true, hammingDistance: 3 });
    expect(thumbnailState(unread)).toBe('not-compared');
    expect(thumbnailState(tc({ status: 'matches', hammingDistance: 2, differenceScore: 0.006 }))).toBe('match');
    expect(thumbnailState(tc({ status: 'differs', mismatch: true, hammingDistance: 9, differenceScore: 0.126 }))).toBe('mismatch');
    expect(thumbnailState(tc({ status: 'notCompared', reason: 'noPreview', hasThumbnail: false }))).toBe('none');
  });
  it('is a match when one measurement was made and neither is over its limit', () => {
    expect(thumbnailState(tc({ hammingDistance: 2, differenceScore: 0.001 }))).toBe('match');
    expect(thumbnailState(tc({ hammingDistance: null, differenceScore: 0.001 }))).toBe('match');
  });
  it('is a mismatch when the engine says so, with the numbers explained', () => {
    const bad = tc({ mismatch: true, thumbnailWidth: 160, thumbnailHeight: 120, hammingDistance: 22, differenceScore: 0.0512 });
    expect(thumbnailState(bad)).toBe('mismatch');
    expect(thumbnailNumbers(bad)).toBe(
      'preview 160 × 120 pixels, 22 of 64 fingerprint bits differ (more than 10 counts as different), pixel difference 0.0512 (more than 0.02 counts as different)'
    );
  });
});

describe('wording rules', () => {
  const all = [
    CAMERA_CLOCK_NOTE,
    CAMERA_DETAILS_NOT_READ,
    FILE_NAME_NO_PATTERN,
    LOCATION_NOTE,
    NOTHING_OUT_OF_PLACE,
    NO_CAMERA_DETAILS,
    PERSONAL_DETAILS_NOTE,
    ...Object.values(THUMBNAIL_LINES),
    ...Object.values(FINDING_TONE_WORD),
    jpegQualityNote(95),
    jpegQualityNote(80),
    jpegQualityNote(50),
  ];
  it('has no dash breaks and none of the words the app avoids', () => {
    for (const line of all) {
      expect(line).not.toMatch(/[—–]/);
      expect(line).not.toMatch(/\b(verif\w*|prove[sn]?|guarantee\w*|authentic\w*|fake|compliant|only|first)\b/i);
    }
  });
  it('does not make an absolute privacy statement about location', () => {
    expect(LOCATION_NOTE).toMatch(/Opening the map sends the coordinates to openstreetmap\.org/);
    expect(LOCATION_NOTE).not.toMatch(/never|nothing leaves|not sent anywhere/i);
  });
});
