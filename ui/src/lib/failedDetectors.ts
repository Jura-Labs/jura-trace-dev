// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * Detectors that were asked for but did not finish (v1.3.0 A5).
 *
 * `result.failedDetectors` lists the ids of detectors that errored or timed
 * out. The score and band were worked out without them, so the app and the
 * PDF say "not checked" and name them. Information, not a warning: a check
 * that did not run says nothing about the file.
 */

import { DETECTOR_ID_LABELS } from './detectorLabels';

// Names come from the shared table (VER-090). DCT and Fourier analysis are
// not in it yet, so they have their own names here until they are.
const EXTRA_LABELS: Record<string, string> = {
  dct: 'DCT analysis',
  fourier: 'Fourier analysis',
};

/** A plain name for a detector id; unknown ids are shown as they are. */
export function failedDetectorLabel(id: string): string {
  return DETECTOR_ID_LABELS[id] ?? EXTRA_LABELS[id] ?? id;
}

/**
 * One sentence naming the checks that did not finish, or `null` when every
 * check that was asked for came back.
 */
/**
 * Why the result is held at Uncertain when a check did not finish
 * (`verdict.ceilingApplied === 'checksDidNotFinish'`, Paul, 9 Dec 2026).
 */
export const CHECKS_DID_NOT_FINISH_NOTE =
  'A check that did not run cannot show what it would have found, so the result is held at Uncertain, whatever the other checks found. Check the file again.';

export function failedDetectorsNote(ids: readonly string[] | undefined | null): string | null {
  if (!ids || ids.length === 0) return null;
  const names = ids.map(failedDetectorLabel).join(', ');
  const these = ids.length === 1 ? 'This check' : 'These checks';
  return `Not checked: ${names}. ${these} did not finish, so the score was worked out without ${ids.length === 1 ? 'it' : 'them'}.`;
}
