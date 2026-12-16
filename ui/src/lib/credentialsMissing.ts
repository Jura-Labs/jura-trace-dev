// SPDX-License-Identifier: AGPL-3.0-or-later
//
// The credentials-missing panel (v1.3.0, Paul's decision 13 of 6 Dec 2026).
// Shown under the Content Credentials row when its status is "Not found".
// Each clue stands on its own, with its own result and what it can and
// cannot show. Nothing here adds the clues up: no total, colour or score.
// Wording: new_wording_for_review.md section 4 (approved 6 Dec 2026).

export const CREDENTIALS_MISSING_HEADING = 'Other clues about where this came from';
export const CREDENTIALS_MISSING_INTRO =
  'This copy has no Content Credentials. That is common after sharing and tells you nothing either way. The clues below are shown one by one. Each says what it can show and what it cannot.';
export const CREDENTIALS_MISSING_CLOSING =
  'These clues do not add up to an answer. Use them to decide what to ask next. The original file, or the person who made it, is still the best source.';

export type ClueId = 'watermark' | 'register' | 'library' | 'ris' | 'shared' | 'file';

/** A clue's own result, in the status words of decision 4. */
export type ClueStatus = 'Found' | 'Not found' | 'Not checked';

export interface ClueText {
  id: ClueId;
  title: string;
  canShow: string;
  cannotShow: string;
}

export const CLUES: readonly ClueText[] = [
  {
    id: 'watermark',
    title: 'Watermark',
    canShow: 'Whether this image carries a Jura Trace watermark.',
    cannotShow: 'Who made the image. A missing watermark tells you nothing.',
  },
  {
    id: 'register',
    title: 'Your register',
    canShow: 'Whether that watermark belongs to a file marked on this computer, with its picture to compare.',
    cannotShow: 'That this is the same file. A watermark can be copied onto another image.',
  },
  {
    id: 'library',
    title: 'Match in your library',
    canShow: 'Whether this image looks very like a file you protected on this computer.',
    cannotShow: 'Anything about images you never protected.',
  },
  {
    id: 'ris',
    title: 'Reverse image search',
    canShow:
      'Earlier or larger copies on the web, which may still carry credentials. You choose whether to send the image to Google.',
    cannotShow: 'Who made the image, or which copy came first.',
  },
  {
    id: 'shared',
    title: 'Signs of a shared copy',
    canShow:
      'Whether this is a JPEG with no camera details and no Content Credentials, which is how most shared copies arrive.',
    cannotShow: 'Anything about where it came from, or whether it was edited.',
  },
  {
    id: 'file',
    title: 'File details',
    canShow: 'What the file says about the camera, dates and software.',
    cannotShow: 'Whether those details are true. They are easy to edit.',
  },
];

export interface ClueInputs {
  watermark: 'matched' | 'notMatched' | 'noMark' | 'notRun' | null;
  registerMatch: boolean;
  library: 'idle' | 'loading' | 'done' | 'error';
  libraryMatches: number;
  risSearched: boolean;
  /** credentials.probablyStripped; null when the check did not say. */
  probablyStripped: boolean | null;
  /** The File details row's status word, used as it is. */
  fileStatus: string;
}

/** Each clue's own result. Never combined. An empty string shows no word. */
export function clueStatuses(i: ClueInputs): Record<ClueId, string> {
  const watermark: ClueStatus =
    i.watermark === 'matched' || i.watermark === 'notMatched'
      ? 'Found'
      : i.watermark === 'noMark'
        ? 'Not found'
        : 'Not checked';
  const register: ClueStatus =
    i.watermark === 'matched' && i.registerMatch ? 'Found' : i.watermark === 'notMatched' ? 'Not found' : 'Not checked';
  const library: ClueStatus = i.library === 'done' ? (i.libraryMatches > 0 ? 'Found' : 'Not found') : 'Not checked';
  const shared: ClueStatus = i.probablyStripped === null ? 'Not checked' : i.probablyStripped ? 'Found' : 'Not found';
  return {
    watermark,
    register,
    library,
    // A search's results show in its own section; the panel does not sum them up.
    ris: i.risSearched ? '' : 'Not checked',
    shared,
    file: i.fileStatus,
  };
}
