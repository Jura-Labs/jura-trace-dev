// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Network activity list in Settings (W48-17 P14). The wording is the
// approved set in new_wording_for_review.md section 7 (Paul, 6 Dec 2026).
// The backend stores codes and host names; this turns them into words.

import { escapeCsvField } from './blob';
import type { NetworkEvent } from './api';

export const NETWORK_ACTIVITY_HEADING = 'Network activity';
export const NETWORK_ACTIVITY_INTRO =
  "Each time Jura Trace connects to the internet, it adds a line here: when, what for, which site, and what was sent. Every connection also shows the site your computer's internet address (IP address).";
export const NETWORK_ACTIVITY_EMPTY = 'Nothing has connected to the internet yet.';
export const NETWORK_ACTIVITY_NOTE =
  "Kept on this computer for 90 days. Shows the site's name, never the full address, and never your files. Links you open go through your web browser and are not listed.";

export const CLEAR_LIST_BUTTON = 'Clear this list';
export const CLEAR_LIST_TITLE = 'Clear the network activity list?';
export const CLEAR_LIST_TEXT =
  'This removes the list from this computer. It does not change your files, your settings or the activity log.';
export const CLEAR_LIST_CONFIRM = 'Clear list';
export const CLEAR_LIST_CANCEL = 'Cancel';

export type NetPurpose =
  | 'update_check'
  | 'update_download'
  | 'signing_timestamp'
  | 'url_check'
  | 'watched_location'
  | 'remote_credentials'
  | 'weather'
  | 'reverse_image_search';

/** "What for": the purpose names from the approved table (7.5 to 7.12). */
export const PURPOSE_LABEL: Record<NetPurpose, string> = {
  update_check: 'Update check',
  update_download: 'Update download',
  signing_timestamp: 'Signing time-stamp',
  url_check: 'URL check',
  watched_location: 'Watched Locations',
  remote_credentials: 'Online Content Credentials',
  weather: 'Weather',
  reverse_image_search: 'Reverse image search',
};

export const PURPOSES = Object.keys(PURPOSE_LABEL) as NetPurpose[];

/** Purposes that only happen in Enhanced mode (a check at start counts). */
export function enhancedOnly(e: Pick<NetworkEvent, 'purpose' | 'startedBy'>): boolean {
  switch (e.purpose) {
    case 'watched_location':
      // "Check now" is yours and runs in Standard mode too.
      return e.startedBy === 'automatic';
    case 'remote_credentials':
    case 'weather':
    case 'reverse_image_search':
      return true;
    case 'update_check':
      return e.startedBy === 'automatic';
    default:
      return false;
  }
}

/** "What was sent": one sentence per purpose (7.5 to 7.12). */
export function sentSentence(e: Pick<NetworkEvent, 'purpose' | 'host'> & { startedBy?: string }): string {
  const host = e.host;
  switch (e.purpose) {
    case 'update_check':
      return `Asked ${host} whether a newer version exists, sending the app version and your type of computer and operating system.`;
    case 'update_download':
      return `Downloaded the new version from ${host}. Nothing about you or your files was sent.`;
    case 'signing_timestamp':
      return 'Sent a fingerprint of the new signature to DigiCert to get a signed time. No part of your file was sent.';
    case 'url_check':
      return `Downloaded the file at the address you entered, from ${host}.`;
    case 'watched_location':
      // 7.9; a Check now you pressed did not run on the schedule.
      return e.startedBy === 'you'
        ? `Downloaded an image you watch from ${host}.`
        : `Downloaded an image you watch from ${host}, on the schedule you set.`;
    case 'remote_credentials':
      return `This file said its credentials are kept at ${host}, so Jura Trace fetched them. That site can tell that someone opened this file.`;
    case 'weather':
      return "Sent the photo's exact location and date to Open-Meteo to look up the weather.";
    case 'reverse_image_search':
      return 'Sent a copy of the image to Google Cloud Vision, under your own Google key, to search the web for it.';
    default:
      return host;
  }
}

/** "Started by" (7.13). */
export function startedByLabel(s: string): string {
  return s === 'automatic' ? 'Automatic' : 'You';
}

/** "Result" (7.14 to 7.19). A time-stamp row whose signing failed reads Attempted. */
export function outcomeLabel(e: Pick<NetworkEvent, 'purpose' | 'outcome'>): string {
  if (e.purpose === 'signing_timestamp' && e.outcome === 'failed') return 'Attempted';
  switch (e.outcome) {
    case 'ok':
      return 'Done';
    case 'refused_private_address':
      return 'Not sent, the address is on a private network';
    case 'too_large':
      return 'Stopped, the file was too large';
    case 'timed_out':
      return 'No answer in time';
    default:
      return 'Failed';
  }
}

export function purposeLabel(p: string): string {
  return PURPOSE_LABEL[p as NetPurpose] ?? p;
}

/** The list as CSV: the same host-only data the list shows. */
export function networkEventsCsv(rows: NetworkEvent[]): string {
  const header = ['Time (UTC)', 'What for', 'Site', 'What was sent', 'Started by', 'Result'];
  const lines = rows.map((e) =>
    [e.at, purposeLabel(e.purpose), e.host, sentSentence(e), startedByLabel(e.startedBy), outcomeLabel(e)]
      .map((v) => escapeCsvField(v))
      .join(','),
  );
  return [header.join(','), ...lines].join('\n');
}
