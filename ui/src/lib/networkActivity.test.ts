// SPDX-License-Identifier: AGPL-3.0-or-later
// W48-17 P14: the network activity words and CSV.

import { describe, expect, it } from 'vitest';
import type { NetworkEvent } from './api';
import {
  PURPOSES,
  enhancedOnly,
  networkEventsCsv,
  outcomeLabel,
  sentSentence,
  startedByLabel,
} from './networkActivity';

function ev(patch: Partial<NetworkEvent>): NetworkEvent {
  return {
    id: 1, at: '2026-12-06T10:00:00Z', purpose: 'url_check', host: 'example.org', hops: [],
    startedBy: 'you', sent: 'request_only', outcome: 'ok', bytesIn: null, mode: 'standard', ...patch,
  };
}

describe('network activity words', () => {
  it('has one sentence for every purpose, naming the host where it varies', () => {
    for (const p of PURPOSES) expect(sentSentence(ev({ purpose: p }))).toMatch(/\.$/);
    expect(sentSentence(ev({ purpose: 'update_check', host: 'juralabs.org' }))).toBe(
      'Asked juralabs.org whether a newer version exists, sending the app version and your type of computer and operating system.',
    );
    expect(sentSentence(ev({ purpose: 'remote_credentials', host: 'cdn.example' }))).toContain('kept at cdn.example');
    expect(sentSentence(ev({ purpose: 'weather' }))).toContain('exact location and date to Open-Meteo');
  });

  it('maps results, and a failed time-stamp row reads Attempted', () => {
    expect(outcomeLabel(ev({ outcome: 'ok' }))).toBe('Done');
    expect(outcomeLabel(ev({ outcome: 'failed' }))).toBe('Failed');
    expect(outcomeLabel(ev({ outcome: 'refused_private_address' }))).toBe('Not sent, the address is on a private network');
    expect(outcomeLabel(ev({ outcome: 'too_large' }))).toBe('Stopped, the file was too large');
    expect(outcomeLabel(ev({ outcome: 'timed_out' }))).toBe('No answer in time');
    expect(outcomeLabel(ev({ purpose: 'signing_timestamp', outcome: 'failed' }))).toBe('Attempted');
  });

  it('says who started it', () => {
    expect(startedByLabel('you')).toBe('You');
    expect(startedByLabel('automatic')).toBe('Automatic');
  });

  it('marks only the Enhanced-only rows', () => {
    expect(enhancedOnly(ev({ purpose: 'weather' }))).toBe(true);
    expect(enhancedOnly(ev({ purpose: 'url_check' }))).toBe(false);
    expect(enhancedOnly(ev({ purpose: 'update_check', startedBy: 'automatic' }))).toBe(true);
    expect(enhancedOnly(ev({ purpose: 'update_check', startedBy: 'you' }))).toBe(false);
    expect(enhancedOnly(ev({ purpose: 'watched_location', startedBy: 'automatic' }))).toBe(true);
    expect(enhancedOnly(ev({ purpose: 'watched_location', startedBy: 'you' }))).toBe(false);
  });

  it('says a Check now did not run on the schedule', () => {
    expect(sentSentence(ev({ purpose: 'watched_location', host: 'a.example', startedBy: 'automatic' }))).toBe(
      'Downloaded an image you watch from a.example, on the schedule you set.',
    );
    expect(sentSentence(ev({ purpose: 'watched_location', host: 'a.example', startedBy: 'you' }))).toBe(
      'Downloaded an image you watch from a.example.',
    );
  });
});

describe('network activity CSV', () => {
  it('holds the same host-only data as the list, with formula fields neutralised', () => {
    const csv = networkEventsCsv([ev({ host: '=cmd.example' }), ev({ id: 2, purpose: 'weather', host: 'archive-api.open-meteo.com' })]);
    const lines = csv.split('\n');
    expect(lines[0]).toBe('Time (UTC),What for,Site,What was sent,Started by,Result');
    expect(lines).toHaveLength(3);
    expect(lines[1]).toContain('\t=cmd.example');
    expect(lines[2]).toContain('Weather,archive-api.open-meteo.com');
  });
});
