// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Protect as steps (W48-17 P12, design pass item 6). Headings and lines are
// the approved set (new_wording_for_review.md section 6, Paul 6 Dec 2026).

export type ProtectStep = 1 | 2 | 3 | 4 | 5;

export const PROTECT_STEPS: { n: ProtectStep; heading: string; line: string }[] = [
  { n: 1, heading: 'Choose files', line: 'Choose one file or several, from your computer or your library.' },
  { n: 2, heading: 'Choose how to sign', line: 'Local Signing uses a key made on this computer. No account is needed.' },
  // PLACEHOLDER W50: final content from signing-privacy research.
  { n: 3, heading: 'Review what the copy will carry', line: 'These details go into the signed copy. Anyone who has the copy can read them.' },
  { n: 4, heading: 'Sign', line: 'Jura Trace saves a signed copy next to the original. The original file is not changed.' },
  { n: 5, heading: 'Check the signed copy', line: 'Open the signed copy in Check to see its Content Credentials.' },
];

/**
 * The steps mark where you are; they do not hold back the form. Steps 2
 * and 3 are there to read, so say so plainly (W48-17, round 2 wording).
 */
export const STEPS_OPTIONAL_LINE = 'Steps 2 and 3 are there to read. You can sign from the form below at any step.';

/** Step 2 badge line (6.6, option A). */
export const LOCAL_SIGNING_BADGE_LINE =
  'Signed on this computer. Other apps can tell if the file changes, but will say they do not recognise the signer.';

/** Step 2 explainer (6.7, option B). */
export const LOCAL_SIGNING_EXPLAINER =
  'Your file is signed with a key made on this computer. Any app that reads Content Credentials can tell whether the file has changed since you signed it. Those apps also keep a list of signers they recognise, mostly large companies and camera makers. Your computer is not on that list, so they will show a warning such as "unrecognised" or "untrusted" next to the signer\'s name. That is expected and is not a fault in your file.';

/** Step 4 second line when a time-stamp is used (6.4a). */
export const SIGN_TIMESTAMP_LINE = 'A time-stamp request goes to DigiCert. It carries no part of your file.';

/** Step 5 second line (6.5a). */
export const CHECK_SIGNED_SECOND_LINE =
  'On this computer it shows as signed here. Other apps will say they do not recognise the signer.';

/**
 * Where the person is, from the page's own state. No signing logic reads
 * this: it only marks the current step.
 */
export function currentProtectStep(s: {
  signedDone: boolean;
  signing: boolean;
  formOpen: boolean;
  chosen: 2 | 3 | 4 | null;
}): ProtectStep {
  if (s.signing) return 4;
  // A sign form open after an earlier signing starts again at step 2.
  if (s.formOpen) return s.chosen ?? 2;
  if (s.signedDone) return 5;
  return 1;
}
