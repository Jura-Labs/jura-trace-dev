// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * The end-of-run notice for files a batch left out (v1.3.1). A file over the
 * pixel limit is skipped, the rest carry on, and the user is told once at
 * the end, with each file's name and the reason in plain words.
 */

/** One file left out of a batch. */
export interface SkippedFile {
  fileName: string;
  reason: string;
}

export interface SkippedNotice {
  /** The one-line heading, for example "2 files were skipped". */
  heading: string;
  /** One line per file: name, then the reason in brackets. */
  lines: string[];
}

/** The notice for a finished run, or null when nothing was skipped. */
export function skippedFilesNotice(skipped: SkippedFile[] | null | undefined): SkippedNotice | null {
  if (!skipped || skipped.length === 0) return null;
  const n = skipped.length;
  return {
    heading: n === 1 ? '1 file was skipped' : `${n} files were skipped`,
    lines: skipped.map((s) => `${s.fileName} (${s.reason})`),
  };
}

/**
 * A Check batch row that failed for its size, as a skipped file; null for
 * any other failure. The size is read from the Check's own message, and the
 * same rule as the import applies (the side limit is named first).
 */
export function oversizeSkipFor(fileName: string, message: string | null | undefined): SkippedFile | null {
  if (!message || !message.startsWith('This image is too large to check')) return null;
  const size = /\((\d+) \u00d7 (\d+),/.exec(message);
  const overSide = size ? Number(size[1]) > 20000 || Number(size[2]) > 20000 : message.includes('on a side');
  return {
    fileName,
    reason: overSide
      ? 'Too large to check: over 20,000 pixels on one side'
      : 'Too large to check: over 179 megapixels in total',
  };
}
