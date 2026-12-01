// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * The "Analysis Engine is offline" reminder (BL-UX-006 step 4).
 *
 * It used to show on a timer, five seconds after launch, whenever a health
 * check failed, which caught an engine that was still starting. Now it shows
 * only after a real check ran without the engine: the verify page reports
 * that, and the layout shows the banner.
 */

import { writable } from 'svelte/store';
import type { VerificationResult } from './types';

/** localStorage key for "Don't remind me". Same key as before, so an
 *  existing choice is kept. */
export const ENGINE_REMINDER_DISMISSED_KEY = 'jura-sidecar-reminder-dismissed';

type StorageLike = Pick<Storage, 'getItem' | 'setItem'>;

function browserStorage(): StorageLike | null {
  try {
    return typeof localStorage !== 'undefined' ? localStorage : null;
  } catch {
    return null;
  }
}

/** True while the banner should show. */
export const engineReminderVisible = writable(false);

/**
 * True when a check of an image ran without the engine's detectors: the
 * checks the app runs itself (EXIF, Content Credentials) are in
 * `detectorsRun`, and neither ELA nor the AI check is. A result with no
 * `detectorsRun` list says nothing either way.
 */
export function ranWithoutEngine(
  result: Pick<VerificationResult, 'detectorsRun' | 'exifAnalysis'> | null | undefined
): boolean {
  const ran = result?.detectorsRun;
  if (!ran || ran.length === 0) return false;
  const isImage =
    result?.exifAnalysis != null ||
    ran.includes('exif_anomaly') ||
    ran.includes('ela') ||
    ran.includes('deepfake');
  if (!isImage) return false;
  return !ran.includes('ela') && !ran.includes('deepfake');
}

function dismissedForGood(storage: StorageLike | null): boolean {
  try {
    return storage?.getItem(ENGINE_REMINDER_DISMISSED_KEY) === 'true';
  } catch {
    return false;
  }
}

/**
 * Called by the verify page after each new check. Shows the reminder when
 * that check ran without the engine, unless the user chose "Don't remind
 * me". Hides it again once a check reaches the engine.
 */
export function noteCheckResult(
  result: Pick<VerificationResult, 'detectorsRun' | 'exifAnalysis'> | null | undefined,
  storage: StorageLike | null = browserStorage()
): void {
  if (!result) return;
  if (ranWithoutEngine(result)) {
    if (!dismissedForGood(storage)) engineReminderVisible.set(true);
  } else if (result.detectorsRun && result.detectorsRun.length > 0) {
    engineReminderVisible.set(false);
  }
}

export function hideEngineReminder(): void {
  engineReminderVisible.set(false);
}

export function dismissEngineReminderForGood(
  storage: StorageLike | null = browserStorage()
): void {
  try {
    storage?.setItem(ENGINE_REMINDER_DISMISSED_KEY, 'true');
  } catch {
    // Storage blocked: the banner still closes for this session.
  }
  engineReminderVisible.set(false);
}
