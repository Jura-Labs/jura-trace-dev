// SPDX-License-Identifier: AGPL-3.0-or-later
import { beforeEach, describe, expect, it } from 'vitest';
import { get } from 'svelte/store';
import {
  ENGINE_REMINDER_DISMISSED_KEY,
  dismissEngineReminderForGood,
  engineReminderVisible,
  hideEngineReminder,
  noteCheckResult,
  ranWithoutEngine,
} from './engineReminder';

function memoryStorage() {
  const m = new Map<string, string>();
  return {
    getItem: (k: string) => m.get(k) ?? null,
    setItem: (k: string, v: string) => void m.set(k, v),
  };
}

const withoutEngine = { detectorsRun: ['exif_anomaly', 'c2pa'] };
const withEngine = { detectorsRun: ['exif_anomaly', 'c2pa', 'ela', 'deepfake'] };

describe('ranWithoutEngine', () => {
  it('is true for an image check with neither ELA nor the AI check', () => {
    expect(ranWithoutEngine(withoutEngine)).toBe(true);
  });
  it('is false when the engine ran', () => {
    expect(ranWithoutEngine(withEngine)).toBe(false);
    expect(ranWithoutEngine({ detectorsRun: ['exif_anomaly', 'deepfake'] })).toBe(false);
  });
  it('says nothing when there is no detectorsRun list', () => {
    expect(ranWithoutEngine({ detectorsRun: [] })).toBe(false);
    expect(ranWithoutEngine(null)).toBe(false);
  });
  it('is false for a result that is not an image check', () => {
    expect(ranWithoutEngine({ detectorsRun: ['c2pa'] })).toBe(false);
  });
});

describe('engine reminder', () => {
  beforeEach(() => hideEngineReminder());

  it('does not show until a check runs', () => {
    expect(get(engineReminderVisible)).toBe(false);
  });

  it('shows after a check that ran without the engine', () => {
    noteCheckResult(withoutEngine, memoryStorage());
    expect(get(engineReminderVisible)).toBe(true);
  });

  it('stays hidden after a check that reached the engine', () => {
    noteCheckResult(withEngine, memoryStorage());
    expect(get(engineReminderVisible)).toBe(false);
  });

  it('hides again once a later check reaches the engine', () => {
    const s = memoryStorage();
    noteCheckResult(withoutEngine, s);
    noteCheckResult(withEngine, s);
    expect(get(engineReminderVisible)).toBe(false);
  });

  it('respects "Don\'t remind me", including the key older versions wrote', () => {
    const s = memoryStorage();
    s.setItem('jura-sidecar-reminder-dismissed', 'true');
    noteCheckResult(withoutEngine, s);
    expect(get(engineReminderVisible)).toBe(false);
  });

  it('"Don\'t remind me" closes the banner and is remembered', () => {
    const s = memoryStorage();
    noteCheckResult(withoutEngine, s);
    dismissEngineReminderForGood(s);
    expect(get(engineReminderVisible)).toBe(false);
    expect(s.getItem(ENGINE_REMINDER_DISMISSED_KEY)).toBe('true');
    noteCheckResult(withoutEngine, s);
    expect(get(engineReminderVisible)).toBe(false);
  });
});
