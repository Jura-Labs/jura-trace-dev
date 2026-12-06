// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Watched Locations labels and the Monitor nav count (B4 part 3).

import { describe, expect, it } from 'vitest';
import {
  CHECK_FREQUENCIES,
  DEFAULT_CHECK_FREQUENCY,
  WATCHED_LOCATIONS_INTRO,
  WATCHED_LOCATIONS_SETTINGS,
  WATCHED_LOCATIONS_STANDARD_MODE,
  alertCountsByUrl,
  caseStatusLabel,
  eventTypeLabel,
  eventTypeSentence,
  eventTypeTone,
  frequencyLabel,
  isCredentialAlert,
  isUnreviewedAlert,
  navBadgeLabel,
  navBadgeText,
  rowAlertText,
  totalAlertCount,
} from './watchedLocations';

describe('event type labels', () => {
  it('maps every event type the scheduler records', () => {
    expect(eventTypeLabel('c2pa_stripped')).toBe('Stripped');
    expect(eventTypeLabel('c2pa_changed')).toBe('Changed');
    expect(eventTypeLabel('content_changed')).toBe('Content changed');
    expect(eventTypeLabel('check_ok')).toBe('OK');
    expect(eventTypeLabel('error')).toBe('Error');
  });

  it('says "Not checked" for an address with no check yet', () => {
    expect(eventTypeLabel(null)).toBe('Not checked');
    expect(eventTypeLabel(undefined)).toBe('Not checked');
  });

  it('does not show a raw or retired type', () => {
    for (const t of ['ok', 'changed', 'missing', 'watermark_lost', 'http_error', 'timeout']) {
      expect(eventTypeLabel(t)).toBe('Unknown');
      expect(eventTypeSentence(t)).toBeNull();
    }
  });

  it('uses the plan strings for each sentence', () => {
    expect(eventTypeSentence('c2pa_stripped')).toBe(
      'Content Credentials removed. The image at this address had valid Content Credentials at the last check and has none now.'
    );
    expect(eventTypeSentence('c2pa_changed')).toBe('Content Credentials changed since the last check.');
    expect(eventTypeSentence('content_changed')).toBe(
      'The file at this address has changed. Its Content Credentials are the same as before.'
    );
    expect(eventTypeSentence('check_ok')).toBe('No change since the last check.');
    expect(eventTypeSentence('error')).toBe(
      'Could not check this address. Jura Trace tries again at the next scheduled check, in Enhanced mode.'
    );
  });

  it('colours credential alerts as alerts', () => {
    expect(eventTypeTone('c2pa_stripped')).toBe('alert');
    expect(eventTypeTone('c2pa_changed')).toBe('alert');
    expect(eventTypeTone('content_changed')).toBe('warn');
    expect(eventTypeTone('error')).toBe('warn');
    expect(eventTypeTone('check_ok')).toBe('ok');
    expect(eventTypeTone(null)).toBe('none');
  });
});

describe('credential alerts', () => {
  it('only removed or changed credentials are alerts', () => {
    expect(isCredentialAlert('c2pa_stripped')).toBe(true);
    expect(isCredentialAlert('c2pa_changed')).toBe(true);
    expect(isCredentialAlert('content_changed')).toBe(false);
    expect(isCredentialAlert('check_ok')).toBe(false);
    expect(isCredentialAlert('error')).toBe(false);
    expect(isCredentialAlert(null)).toBe(false);
  });

  it('an alert is unreviewed only while its case status is new', () => {
    expect(isUnreviewedAlert({ eventType: 'c2pa_stripped', caseStatus: 'new' })).toBe(true);
    for (const s of ['investigating', 'resolved', 'escalated', 'dismissed']) {
      expect(isUnreviewedAlert({ eventType: 'c2pa_stripped', caseStatus: s })).toBe(false);
    }
    expect(isUnreviewedAlert({ eventType: 'content_changed', caseStatus: 'new' })).toBe(false);
  });

  it('case status labels are words, not codes', () => {
    expect(caseStatusLabel('new')).toBe('To review');
    expect(caseStatusLabel('dismissed')).toBe('Dismissed');
  });
});

describe('nav count', () => {
  const counts = [
    { urlId: 'a', count: 2 },
    { urlId: 'b', count: 1 },
  ];

  it('totals the per-address counts', () => {
    expect(totalAlertCount(counts)).toBe(3);
    expect(totalAlertCount([])).toBe(0);
    expect(totalAlertCount([{ urlId: 'x', count: -4 }, { urlId: 'y', count: Number.NaN }])).toBe(0);
  });

  it('is hidden at zero', () => {
    expect(navBadgeText(0)).toBeNull();
    expect(navBadgeText(-1)).toBeNull();
    expect(navBadgeText(Number.NaN)).toBeNull();
  });

  it('shows the number, capped at 99+', () => {
    expect(navBadgeText(1)).toBe('1');
    expect(navBadgeText(99)).toBe('99');
    expect(navBadgeText(100)).toBe('99+');
  });

  it('has an accessible name', () => {
    expect(navBadgeLabel(1)).toBe('1 Content Credentials alert to review');
    expect(navBadgeLabel(3)).toBe('3 Content Credentials alerts to review');
  });

  it('looks counts up per address', () => {
    expect(alertCountsByUrl(counts)).toEqual({ a: 2, b: 1 });
    expect(rowAlertText(0)).toBeNull();
    expect(rowAlertText(1)).toBe('1 alert to review');
    expect(rowAlertText(2)).toBe('2 alerts to review');
  });
});

describe('frequencies', () => {
  it('offers hourly, daily and weekly, daily by default', () => {
    expect(CHECK_FREQUENCIES.map((f) => f.value)).toEqual(['hourly', 'daily', 'weekly']);
    expect(DEFAULT_CHECK_FREQUENCY).toBe('daily');
    expect(frequencyLabel('weekly')).toBe('Weekly');
  });
});

describe('copy rules', () => {
  const all = [
    WATCHED_LOCATIONS_INTRO,
    WATCHED_LOCATIONS_STANDARD_MODE,
    WATCHED_LOCATIONS_SETTINGS,
    ...['c2pa_stripped', 'c2pa_changed', 'content_changed', 'check_ok', 'error'].map(
      (t) => eventTypeSentence(t) ?? ''
    ),
  ];

  it('has no em dashes and never says it finds copies elsewhere', () => {
    for (const s of all) {
      expect(s).not.toMatch(/—/);
      expect(s).not.toMatch(/ - /);
      expect(s.toLowerCase()).not.toContain('compliant');
    }
    expect(WATCHED_LOCATIONS_INTRO).toContain('It is not a web search and cannot find copies anywhere else.');
    expect(WATCHED_LOCATIONS_INTRO).toContain('While Jura Trace is open');
  });
});
