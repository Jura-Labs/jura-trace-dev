// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * Wording for the pictures in the Signs of editing card, and for the places
 * where a picture cannot exist. Display only: nothing here reads or changes
 * a score.
 *
 * Why it exists (Paul, 9 December 2026): the ELA picture showed as a dark
 * box, the noise check showed no picture at all, and a PNG gave no ELA row
 * and no word about why.
 */

/** The DCT picture is stretched to its own range for the screen, so say so. */
export const SCALED_PICTURE_NOTE =
  'Brightness is scaled to this picture. It shows where the differences are, not how large they are.';

/** Shown in place of a picture whose file could not be loaded. */
export const PICTURE_GONE_NOTE =
  'This picture is no longer available. Check the file again to see it.';

/** Shown when the image preview on the Check page could not be loaded. */
export const PREVIEW_FAILED_NOTE = 'The preview could not be shown. The checks still ran.';

export const NOISE_PICTURE_GUIDE =
  'Each square is one block of the photo. Blue blocks are smooth, and green, yellow and red blocks ' +
  'have more fine grain. Sky and plain walls are normally blue, and leaves, hair and fabric are normally ' +
  'warmer. Look for a patch whose colour does not fit what it shows, such as one object much smoother ' +
  'or much grainier than similar things around it.';

export const NOISE_NO_PICTURE_NOTE =
  'There is no noise picture for this file. The image is too small to split into blocks.';

export const ELA_FLAT_NOTE =
  'There is no ELA picture for this file. Saving it again as a JPEG changed nothing that can be shown.';

/**
 * The ELA picture has a fixed scale for small differences (sidecar,
 * display_stretch.py), so it is brightened, not scaled to itself.
 */
export const ELA_BRIGHTENED_NOTE =
  'The picture is brightened so that small differences can be seen. ' +
  'A bright area is not by itself a large difference.';

/**
 * Under the ELA picture when the check did not flag the file. It says what
 * the picture shows. It does not say that nothing stands out: a clean photo
 * has bright trees, and a pasted patch can be plain to see on a file the
 * check did not flag (review of 9 December 2026, approved by Paul).
 */
export const ELA_PICTURE_READING =
  'Bright areas changed more when the file was saved again. Edges and fine texture are often ' +
  'bright in an untouched photo. This picture alone cannot show that a file was edited.';

/** Caption under the ELA picture when the check did not flag the file. */
export const ELA_CAPTION_NOT_FLAGGED =
  'Click to enlarge: where the file changed when it was saved again';

/** In place of an ELA picture that would be an almost black box. */
export const ELA_TOO_SMALL_NOTE = 'The differences in this file are too small to show as a picture.';

/**
 * The ELA picture is not worth showing when the mean difference is below
 * ELA_TOO_SMALL_MEAN and the largest is at most ELA_TOO_SMALL_MAX (both
 * out of 255): rounding noise and nothing else. Measured on 10 December
 * 2026: a camera JPEG re-saved at quality 90 has a mean of 0.00 and a
 * largest of 2, a 200 px copy 0.01 and 1. A clean camera photo has 0.55
 * and 14.
 *
 * The mean alone is not enough. A small pasted or textured patch on an
 * otherwise unchanged image has a tiny mean (0.04 measured, largest 45) and
 * a picture that shows the patch plainly, which is the case this check is
 * for.
 */
export const ELA_TOO_SMALL_MEAN = 0.05;
export const ELA_TOO_SMALL_MAX = 2;

/**
 * True when saving the file again changed so little that the ELA picture
 * would be an almost black box. Display only: it reads numbers the check
 * already reported and changes none. A result with no mean (an older saved
 * result) keeps its picture, and a file with no difference at all has its
 * own sentence (ELA_FLAT_NOTE). A file with larger differences in a small
 * area keeps its picture, which the sidecar keeps dim and free of specks.
 */
export function elaTooSmallToShow(
  ela: { maxDifference?: number | null; meanDifference?: number | null } | null | undefined,
): boolean {
  if (!ela || typeof ela.meanDifference !== 'number' || !Number.isFinite(ela.meanDifference)) return false;
  if (typeof ela.maxDifference !== 'number' || ela.maxDifference === 0) return false;
  return ela.meanDifference < ELA_TOO_SMALL_MEAN && ela.maxDifference <= ELA_TOO_SMALL_MAX;
}

/** The noise colours run from this picture's lowest block to its highest. */
export const NOISE_RELATIVE_NOTE =
  'Colours compare the blocks within this picture. They do not show how much grain the photo has.';

/**
 * One line beside each picture in the PDF report and the ZIP export, where
 * the on-screen guidance is not there to read. The copy-move picture is the
 * image itself with marks on it, so it has no note.
 */
export const EXPORT_PICTURE_NOTES = {
  // Not "relative to this file": the ELA scale is fixed for small
  // differences, so that sentence would be wrong here.
  ela:
    'This picture is brightened for display, so that small differences can be seen. A bright ' +
    'area is not by itself a large difference. Edges and fine texture are often bright in an ' +
    'untouched photo.',
  noise:
    'The colours in this picture are scaled for display. They compare blocks within this file ' +
    'and do not show how much grain there is.',
  deepfake:
    'The colours in this picture are scaled for display and are relative to this file.',
} as const;

/** heatmaps/README.txt in the ZIP export: one line for each picture in it. */
export function heatmapsReadme(files: string[], elaTooSmall = false): string {
  const notes: Record<string, string> = {
    'ela.png': elaTooSmall ? ELA_TOO_SMALL_NOTE : EXPORT_PICTURE_NOTES.ela,
    'noise.png': EXPORT_PICTURE_NOTES.noise,
    'deepfake.png': EXPORT_PICTURE_NOTES.deepfake,
    'copy_move.png': 'The image itself, with any matched regions marked.',
  };
  const lines = ['About these pictures', '-'.repeat(20), ''];
  for (const name of files) {
    if (notes[name]) lines.push(`${name}: ${notes[name]}`, '');
  }
  lines.push('These pictures are aids for a person to weigh. No picture alone shows that a file was edited.');
  return lines.join('\n');
}

export function isJpegName(name: string | null | undefined): boolean {
  return !!name && /\.(jpe?g|jfif)$/i.test(name);
}

interface ElaNoteInput {
  contentType: string;
  elaResult?: unknown;
  noiseResult?: unknown;
  copyMoveResult?: unknown;
  deepfakeResult?: unknown;
  failedDetectors?: string[] | null;
}

/**
 * Why there is no error level analysis for this image, or null when there
 * is one, when it failed (the failed-checks note covers that) or when the
 * reason is not known.
 *
 * ELA runs on JPEG files alone: the pipeline decides from the file's bytes.
 * The result does not carry the format, so this reads the file name, and
 * speaks up only when another Analysis Engine check ran, which rules out
 * the engine being off.
 */
export function elaNotRunNote(
  result: ElaNoteInput | null | undefined,
  fileName: string | null | undefined,
): string | null {
  if (!result || result.contentType !== 'image' || result.elaResult) return null;
  if (result.failedDetectors?.includes('ela')) return null;
  if (!fileName || isJpegName(fileName)) return null;
  const engineRan = !!(result.noiseResult || result.copyMoveResult || result.deepfakeResult);
  if (!engineRan) return null;
  return (
    'Error level analysis (ELA) was not run, so there is no ELA picture. ' +
    'ELA looks at how a JPEG was compressed, and this file is not a JPEG.'
  );
}
