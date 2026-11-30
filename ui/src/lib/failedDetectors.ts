// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * Detectors that were asked for but did not finish (v1.3.0 A5).
 *
 * `result.failedDetectors` lists the ids of detectors that errored or timed
 * out. The score and band were worked out without them, so the app and the
 * PDF say "not checked" and name them. Information, not a warning: a check
 * that did not run says nothing about the file.
 */

const LABELS: Record<string, string> = {
  ela: 'Error level analysis',
  deepfake: 'AI image classifier',
  clip: 'CLIP AI check',
  noise: 'Noise analysis',
  copy_move: 'Copy-move check',
  jpeg_ghost: 'JPEG ghost check',
  segmented_ela: 'Segmented error level analysis',
  colour_temperature: 'Colour temperature check',
  dct: 'DCT analysis',
  fourier: 'Fourier analysis',
};

/** A plain name for a detector id; unknown ids are shown as they are. */
export function failedDetectorLabel(id: string): string {
  return LABELS[id] ?? id;
}

/**
 * One sentence naming the checks that did not finish, or `null` when every
 * check that was asked for came back.
 */
export function failedDetectorsNote(ids: readonly string[] | undefined | null): string | null {
  if (!ids || ids.length === 0) return null;
  const names = ids.map(failedDetectorLabel).join(', ');
  const these = ids.length === 1 ? 'This check' : 'These checks';
  return `Not checked: ${names}. ${these} did not finish, so the score was worked out without ${ids.length === 1 ? 'it' : 'them'}.`;
}
