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

/** The ELA and DCT pictures are stretched for the screen, so say so. */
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
