// SPDX-License-Identifier: AGPL-3.0-or-later
//
// The local-processing line shown beside the drop area on Home and Check
// (W48-17 P11, approved wording 5.4). It must never claim that nothing
// leaves the computer: some optional features connect to the internet, and
// the link opens the list of them in Settings.

export const LOCAL_PROCESSING_TEXT =
  'Files are checked on this computer. Some optional features connect to the internet.';

export const LOCAL_PROCESSING_LINK_TEXT = 'See what connects';

/** Settings, Privacy and network. P14 points this at the Network activity card. */
export const LOCAL_PROCESSING_HREF = '/settings#privacy-and-network';

/** Home cards for someone with no checks of their own yet (approved 5.1 to 5.3). */
export const NEW_USER_CARDS = [
  {
    id: 'check',
    title: 'Check a file',
    line: "See what a file's Content Credentials, camera details and pixels show.",
    button: 'Check a file',
    href: '/verify',
    primary: true,
  },
  {
    id: 'protect',
    title: 'Protect a file',
    line: 'Add Content Credentials to your own file, signed on this computer.',
    button: 'Protect a file',
    href: '/protect',
    primary: false,
  },
  {
    id: 'history',
    title: 'History',
    line: 'See what you have checked and signed on this computer, and the image addresses you watch.',
    button: 'Open history',
    href: '/monitor',
    primary: false,
  },
] as const;
