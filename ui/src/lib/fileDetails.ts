// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Wording and formatting for the File details card of a Check result
// (W48-17, Paul's test of 9 Dec 2026: "similar to file details and metadata,
// any improvements"). Display only. Nothing here reads or changes a score,
// a threshold or a verdict. Pure functions, so every state is unit tested.

import type { AnomalyFinding, FilenameAnalysis, ThumbnailCheck } from './types';

/**
 * Text from the engine, with a dash that breaks a sentence replaced by a
 * comma. Hyphens inside words are left alone.
 */
export function tidy(text: string | null | undefined): string {
  return (text ?? '').replace(/\s+[—–]\s+/g, ', ').trim();
}

// ── Findings ─────────────────────────────────────────────────────────

/** The check id of "this file has no camera details at all". */
export const NO_CAMERA_DETAILS_ID = 'no_exif_data';

export type FindingTone = 'concern' | 'check' | 'note';

/**
 * How a finding is shown. Missing camera details are a note whatever
 * severity the engine uses for its own score, because the engine's own text
 * says they are common and not a sign of editing.
 */
export function findingTone(f: Pick<AnomalyFinding, 'checkId' | 'severity'>): FindingTone {
  if (f.checkId === NO_CAMERA_DETAILS_ID) return 'note';
  if (f.severity === 'critical' || f.severity === 'high') return 'concern';
  if (f.severity === 'medium') return 'check';
  return 'note';
}

/** The word shown in place of [HIGH], [MEDIUM] and so on. */
export const FINDING_TONE_WORD: Record<FindingTone, string> = {
  concern: 'Does not fit',
  check: 'Worth a look',
  note: 'Note',
};

export const FINDING_TONE_CLASS: Record<FindingTone, string> = {
  concern: 'text-amber-dark dark:text-amber-light',
  check: 'text-amber-dark dark:text-amber-light',
  note: 'text-flint-dark dark:text-flint-light',
};

/** Used when an older result has no camera details and no finding saying so. */
export const NO_CAMERA_DETAILS =
  'This file has no camera details. Shared copies usually lose them, so this tells you little either way.';

export const CAMERA_DETAILS_NOT_READ =
  'Jura Trace did not read camera details from this file, so there is nothing to show here.';

export const NOTHING_OUT_OF_PLACE =
  'Nothing out of place in the camera details. They are easy to change, so weigh them with the other evidence.';

/**
 * True when the file has no camera details at all. Read from the flag, or
 * from the finding when a result does not carry the flag.
 */
export function hasNoCameraDetails(
  exif: { hasExif?: boolean | null; findings?: readonly Pick<AnomalyFinding, 'checkId'>[] | null } | null | undefined
): boolean {
  if (!exif) return false;
  return exif.hasExif === false || (exif.findings ?? []).some((f) => f.checkId === NO_CAMERA_DETAILS_ID);
}

/**
 * The sentence for a file with no camera details: the engine's own text,
 * which is written for the file type, or the fallback above.
 */
export function noCameraDetailsLine(findings: readonly AnomalyFinding[] | null | undefined): string {
  const f = (findings ?? []).find((x) => x.checkId === NO_CAMERA_DETAILS_ID);
  return tidy(f?.description) || NO_CAMERA_DETAILS;
}

/** Findings for the list: the missing-details one is shown as a sentence instead. */
export function listedFindings(findings: readonly AnomalyFinding[] | null | undefined): AnomalyFinding[] {
  const order: Record<string, number> = { critical: 0, high: 1, medium: 2, low: 3, info: 4 };
  return (findings ?? [])
    .filter((f) => f.checkId !== NO_CAMERA_DETAILS_ID)
    .sort((a, b) => (order[a.severity] ?? 5) - (order[b.severity] ?? 5));
}

export function fieldsLine(populated: number, total: number): string {
  return `${populated} of ${total} common camera fields filled in`;
}

// ── File name ────────────────────────────────────────────────────────

export interface FileNameView {
  /** A short label, or null when the name matches nothing. */
  chip: string | null;
  chipTone: 'camera' | 'ai' | 'info' | 'neutral';
  sentence: string;
  /** What the match is worth. */
  meaning: string;
  /** What the name matched, in words. Shown behind a toggle. */
  matched: string | null;
}

const NAME_EASY_TO_CHANGE = 'A file name is easy to change, so weigh it with the other evidence.';

const FILE_NAME_CHIPS: Record<
  string,
  { chip: string; tone: FileNameView['chipTone']; meaning: string; sentence?: string }
> = {
  camera: { chip: 'Camera-style name', tone: 'camera', meaning: NAME_EASY_TO_CHANGE },
  screenshot: { chip: 'Screenshot-style name', tone: 'info', meaning: NAME_EASY_TO_CHANGE },
  ai_generated: { chip: 'Names an AI tool', tone: 'ai', meaning: NAME_EASY_TO_CHANGE },
  random_name: { chip: 'Random name', tone: 'neutral', meaning: '' },
  social_media: {
    chip: 'Social media-style name',
    tone: 'info',
    meaning: 'Social media sites re-save pictures and remove camera details. ' + NAME_EASY_TO_CHANGE,
  },
  web_download: {
    chip: 'Generic name',
    tone: 'neutral',
    sentence: 'The file name is a generic one, of the kind websites and apps give to downloads.',
    meaning: 'This tells you nothing either way.',
  },
  edited: { chip: 'Copy or export name', tone: 'neutral', meaning: NAME_EASY_TO_CHANGE },
};

export const FILE_NAME_NO_PATTERN =
  'The file name does not follow a pattern Jura Trace knows. That is common and tells you nothing either way.';

export function fileNameView(fa: FilenameAnalysis): FileNameView {
  const known = FILE_NAME_CHIPS[fa.pattern];
  if (!known) {
    return { chip: null, chipTone: 'neutral', sentence: FILE_NAME_NO_PATTERN, meaning: '', matched: null };
  }
  const sentence =
    known.sentence ??
    tidy(fa.summary).replace(/\bFilename\b/g, 'The file name').replace(/\bfilename\b/g, 'file name');
  return {
    chip: known.chip,
    chipTone: known.tone,
    sentence,
    meaning: known.meaning,
    matched: tidy(fa.matchedPattern) || null,
  };
}

// ── Camera details ───────────────────────────────────────────────────

const MONTHS = [
  'January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October',
  'November', 'December',
];

/**
 * "2025-02-15 15:35:27" or "2025:02:15 15:35:27" as "15 February 2025, 15:35:27".
 * The value is the camera's own clock time; no time zone is applied. Anything
 * that is not a real date is returned as it is.
 */
export function formatCameraDate(raw: string | null | undefined): string {
  const text = (raw ?? '').trim();
  const m = text.match(/^(\d{4})[:\-](\d{2})[:\-](\d{2})(?:[ T](\d{2}):(\d{2})(?::(\d{2}))?)?$/);
  if (!m) return text;
  const month = Number(m[2]);
  const day = Number(m[3]);
  if (month < 1 || month > 12 || day < 1 || day > 31 || Number(m[1]) === 0) return text;
  const date = `${day} ${MONTHS[month - 1]} ${m[1]}`;
  if (m[4] == null) return date;
  return `${date}, ${m[4]}:${m[5]}${m[6] != null ? `:${m[6]}` : ''}`;
}

export const CAMERA_CLOCK_NOTE =
  "Dates and times are as the camera's clock wrote them. Jura Trace does not show a time zone for them, and a camera clock can be wrong.";

/** "1/149.45449110745778 s" as "1/149 s"; "0.5" as "0.5 s". */
export function formatExposure(raw: string | null | undefined): string {
  const text = (raw ?? '').trim();
  const frac = text.match(/^1\/(\d+(?:\.\d+)?)\s*(?:s|sec)?$/i);
  if (frac) {
    const d = Number(frac[1]);
    return d > 0 ? `1/${d >= 10 ? Math.round(d) : Number(d.toFixed(1))} s` : text;
  }
  const dec = text.match(/^(\d+(?:\.\d+)?)\s*(?:s|sec)?$/i);
  if (dec) return `${Number(Number(dec[1]).toFixed(2))} s`;
  return text;
}

/** "1.68" as "f/1.68"; a value that already has "f/" is kept. */
export function formatAperture(raw: string | null | undefined): string {
  const text = (raw ?? '').trim();
  return /^\d+(?:\.\d+)?$/.test(text) ? `f/${text}` : text;
}

/** "6.9" as "6.9 mm"; a value that already has a unit is kept. */
export function formatFocalLength(raw: string | null | undefined): string {
  const text = (raw ?? '').trim();
  return /^\d+(?:\.\d+)?$/.test(text) ? `${text} mm` : text;
}

/** Decimal degrees with the hemisphere in letters: "55.67610° N, 12.56830° E". */
export function formatCoordinates(lat: number, lon: number): string {
  const part = (v: number, pos: string, neg: string) => `${Math.abs(v).toFixed(5)}° ${v < 0 ? neg : pos}`;
  return `${part(lat, 'N', 'S')}, ${part(lon, 'E', 'W')}`;
}

export const LOCATION_NOTE =
  'This location is stored inside the file. Jura Trace read it on this computer. Opening the map sends the coordinates to openstreetmap.org.';

export const PERSONAL_DETAILS_NOTE =
  'These details are stored inside the file and go wherever the file goes. They can show where a photo was taken or who took it, so take care when you share the file.';

// ── JPEG quality ─────────────────────────────────────────────────────

export function jpegQualityValue(q: number): string {
  return `about ${Math.round(q)} out of 100`;
}

/** What the figure means. It describes compression, not a result of a check. */
export function jpegQualityNote(q: number): string {
  const what = 'This is how hard the file was compressed when it was last saved. It is not a result from a check.';
  if (q >= 90) return `Lightly compressed, so little detail was lost. ${what}`;
  if (q >= 70) return `Moderately compressed, as apps and websites often do when a picture is saved again. ${what}`;
  return `Heavily compressed. Fine detail is lost, which makes the editing and AI checks less reliable. ${what}`;
}

// ── Small preview inside the file (EXIF thumbnail) ───────────────────

export type ThumbnailState = 'none' | 'not-compared' | 'match' | 'mismatch';

/**
 * A result can say the file has a preview and carry no measurement at all,
 * when the preview could not be decoded. That is "not compared", never a
 * match.
 */
export function thumbnailState(tc: ThumbnailCheck | null | undefined): ThumbnailState {
  if (!tc || !tc.hasThumbnail) return 'none';
  // From v1.3.0 the engine says whether a comparison ran.
  if (tc.status === 'notCompared') return 'not-compared';
  if (tc.mismatch) return 'mismatch';
  if (tc.hammingDistance == null && tc.differenceScore == null) return 'not-compared';
  return 'match';
}

export const THUMBNAIL_LINES: Record<Exclude<ThumbnailState, 'none'>, string> = {
  'not-compared':
    'The file carries a small preview picture, but Jura Trace could not compare it with the main image.',
  match: 'The small preview picture stored in the file matches the main image.',
  mismatch:
    'The small preview picture stored in the file does not match the main image. That can happen when an image is changed after the camera saved it. Cameras that merge several shots and some editing apps cause it too.',
};

/** The line for the card and the report, or null when there is no preview. */
export function thumbnailLine(tc: ThumbnailCheck | null | undefined): string | null {
  const st = thumbnailState(tc);
  return st === 'none' ? null : THUMBNAIL_LINES[st];
}

/** The two measurements, for the technical line. Empty when there are none. */
export function thumbnailNumbers(tc: ThumbnailCheck | null | undefined): string {
  if (!tc) return '';
  const parts: string[] = [];
  if (tc.thumbnailWidth && tc.thumbnailHeight) parts.push(`preview ${tc.thumbnailWidth} × ${tc.thumbnailHeight} pixels`);
  if (tc.hammingDistance != null) parts.push(`${tc.hammingDistance} of 64 fingerprint bits differ (more than 10 counts as different)`);
  if (tc.differenceScore != null) parts.push(`pixel difference ${tc.differenceScore.toFixed(4)} (more than 0.02 counts as different)`);
  return parts.join(', ');
}
