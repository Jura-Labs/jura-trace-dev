// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Watched Locations wording and alert counting (B4 part 3, BL-MON-001).
// Pure functions so the labels and the nav count are unit tested. The event
// types are the ones monitor_scheduler.rs records.

import { writable } from 'svelte/store';
import type { MonitorAlertCount } from './types';

export type MonitorEventType =
  | 'check_ok'
  | 'content_changed'
  | 'c2pa_stripped'
  | 'c2pa_changed'
  | 'error';

/** The event types that are credential alerts: they raise the nav count. */
export const CREDENTIAL_ALERT_TYPES: readonly string[] = ['c2pa_stripped', 'c2pa_changed'];

export const CHECK_FREQUENCIES = [
  { value: 'hourly', label: 'Hourly' },
  { value: 'daily', label: 'Daily' },
  { value: 'weekly', label: 'Weekly' },
] as const;

export const DEFAULT_CHECK_FREQUENCY = 'daily';

export const WATCHED_LOCATIONS_INTRO =
  "Add the address of an image you have published. While Jura Trace is open, it fetches that address on the schedule you choose and tells you if the image's Content Credentials have been removed or changed. It checks only the addresses on this list. It is not a web search and cannot find copies anywhere else.";

export const WATCHED_LOCATIONS_STANDARD_MODE =
  'Watched Locations is off because Network Access is set to Standard. Checking a watched address is an automatic connection, and Standard mode makes none. Your list is kept. To turn it on, choose Enhanced in Settings, Network Access.';

export const WATCHED_LOCATIONS_SETTINGS =
  'Watched Locations: each address is checked hourly, daily or weekly, as you choose, while Jura Trace is open. Jura Trace downloads the file at that address, up to 50 MB, over your own connection and reads it on this computer. Nothing is sent anywhere else. Off in Standard mode.';

const SHORT_LABELS: Record<MonitorEventType, string> = {
  c2pa_stripped: 'Stripped',
  c2pa_changed: 'Changed',
  content_changed: 'Content changed',
  check_ok: 'OK',
  error: 'Error',
};

const SENTENCES: Record<MonitorEventType, string> = {
  c2pa_stripped:
    'Content Credentials removed. The image at this address had valid Content Credentials at the last check and has none now.',
  c2pa_changed: 'Content Credentials changed since the last check.',
  content_changed:
    'The file at this address has changed. Its Content Credentials are the same as before.',
  check_ok: 'No change since the last check.',
  error: 'Could not check this address. Jura Trace tries again at the next scheduled check, in Enhanced mode.',
};

function known(type: string | null | undefined): type is MonitorEventType {
  return typeof type === 'string' && Object.prototype.hasOwnProperty.call(SHORT_LABELS, type);
}

/** Short label for a row status or an event (the row's `lastStatus` is an event type). */
export function eventTypeLabel(type: string | null | undefined): string {
  if (type === null || type === undefined) return 'Not checked';
  return known(type) ? SHORT_LABELS[type] : 'Unknown';
}

/** The sentence that explains an event, or null for an unknown type. */
export function eventTypeSentence(type: string | null | undefined): string | null {
  return known(type) ? SENTENCES[type] : null;
}

/** Colour family for a status badge. */
export function eventTypeTone(type: string | null | undefined): 'ok' | 'warn' | 'alert' | 'none' {
  switch (type) {
    case 'check_ok':
      return 'ok';
    case 'content_changed':
    case 'error':
      return 'warn';
    case 'c2pa_stripped':
    case 'c2pa_changed':
      return 'alert';
    default:
      return 'none';
  }
}

export function isCredentialAlert(type: string | null | undefined): boolean {
  return typeof type === 'string' && CREDENTIAL_ALERT_TYPES.includes(type);
}

/** A credential alert still waiting for review: case status `new`. */
export function isUnreviewedAlert(event: { eventType: string; caseStatus: string }): boolean {
  return isCredentialAlert(event.eventType) && event.caseStatus === 'new';
}

const CASE_STATUS_LABELS: Record<string, string> = {
  new: 'To review',
  investigating: 'Investigating',
  resolved: 'Resolved',
  escalated: 'Escalated',
  dismissed: 'Dismissed',
};

export function caseStatusLabel(status: string): string {
  return CASE_STATUS_LABELS[status] ?? status;
}

export function frequencyLabel(frequency: string): string {
  return CHECK_FREQUENCIES.find((f) => f.value === frequency)?.label ?? frequency;
}

/** Sum of the per-address counts; negative or non-finite values count as 0. */
export function totalAlertCount(counts: readonly MonitorAlertCount[]): number {
  return counts.reduce((sum, c) => sum + (Number.isFinite(c.count) && c.count > 0 ? c.count : 0), 0);
}

/** Per-address lookup of the counts. */
export function alertCountsByUrl(counts: readonly MonitorAlertCount[]): Record<string, number> {
  const out: Record<string, number> = {};
  for (const c of counts) {
    if (Number.isFinite(c.count) && c.count > 0) out[c.urlId] = (out[c.urlId] ?? 0) + c.count;
  }
  return out;
}

/** The text of the nav badge, or null when it should be hidden. */
export function navBadgeText(total: number): string | null {
  if (!Number.isFinite(total) || total <= 0) return null;
  return total > 99 ? '99+' : String(total);
}

/** Accessible name for the nav badge. */
export function navBadgeLabel(total: number): string {
  return total === 1
    ? '1 Content Credentials alert to review'
    : `${total} Content Credentials alerts to review`;
}

/** Text next to an address that has unreviewed alerts. */
export function rowAlertText(count: number): string | null {
  if (count <= 0) return null;
  return count === 1 ? '1 alert to review' : `${count} alerts to review`;
}

/**
 * Shared per-address counts. The layout reads it for the nav badge; the
 * Monitor page refreshes it after a review or a Check now.
 */
export const monitorAlertCounts = writable<MonitorAlertCount[]>([]);
