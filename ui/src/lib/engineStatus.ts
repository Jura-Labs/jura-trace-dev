// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * The Analysis Engine status shown on Home and Check.
 *
 * Why it exists (review of 9 December 2026): the status read "Analysis
 * Engine not running" in red from the moment a page opened until the first
 * health reply, and stayed red if that one reply came while the engine was
 * still starting. Red now waits until the engine has been reported down.
 *
 * Three states:
 *   starting     no health reply yet, or the reply failed while the app's
 *                own start-up probe still says the engine is starting
 *   running      a health reply said ok
 *   not-running  a health reply failed and the engine is not starting
 *
 * There is no time limit here because the app has none: the start-up probe
 * in the Rust shell waits for as long as the engine takes (Settings shows
 * the same "Connecting" state with a counter).
 *
 * Display only. The checks decide for themselves whether the engine is
 * there when they run.
 */

import {
  checkSidecarHealth,
  getSidecarStartupStatus,
  onSidecarStatusChanged,
} from './api';
import type { SidecarHealth, SidecarStartupSnapshot, SidecarStartupStatus } from './types';

export type EngineState = 'starting' | 'running' | 'not-running';

export interface EngineView {
  /** True once a health request has come back, with a result or without. */
  answered: boolean;
  health: SidecarHealth | null;
  /** What the start-up probe last said, or null before it has been read. */
  startup: SidecarStartupStatus | null;
}

export const ENGINE_NOT_ASKED: EngineView = { answered: false, health: null, startup: null };

export function engineState(view: EngineView): EngineState {
  if (view.health?.status === 'ok') return 'running';
  if (!view.answered) return 'starting';
  if (view.startup === 'connecting') return 'starting';
  return 'not-running';
}

export const ENGINE_STATUS_TEXT: Record<EngineState, string> = {
  starting: 'Starting the Analysis Engine',
  running: 'Analysis Engine running',
  'not-running': 'Analysis Engine not running',
};

/** For screen readers, where the consequence is worth saying. */
export const ENGINE_STATUS_LABEL: Record<EngineState, string> = {
  starting: 'Starting the Analysis Engine',
  running: 'Analysis Engine running',
  'not-running': 'Analysis Engine not running. Some checks will not run.',
};

export interface EngineWatchDeps {
  checkHealth: () => Promise<SidecarHealth | null>;
  getStartup: () => Promise<SidecarStartupSnapshot>;
  onStartupChanged: (cb: (status: SidecarStartupStatus) => void) => Promise<() => void>;
}

const defaultDeps: EngineWatchDeps = {
  checkHealth: checkSidecarHealth,
  getStartup: getSidecarStartupStatus,
  onStartupChanged: onSidecarStatusChanged,
};

/**
 * Ask for the engine's health once, and again when the start-up probe says
 * the engine has become ready. Calls `onChange` with each new view. Returns
 * a function that stops the watch.
 */
export function watchEngine(
  onChange: (view: EngineView) => void,
  deps: EngineWatchDeps = defaultDeps,
): () => void {
  let view: EngineView = ENGINE_NOT_ASKED;
  let stopped = false;
  let unlisten: (() => void) | null = null;

  const set = (next: Partial<EngineView>) => {
    if (stopped) return;
    view = { ...view, ...next };
    onChange(view);
  };

  // The engine has just become ready: ask again, and show "ready" together
  // with the new reply, so the status does not pass through red on the way.
  const askNowReady = async () => {
    const health = await deps.checkHealth().catch(() => null);
    set({ answered: true, health, startup: 'ready' });
  };

  (async () => {
    // Listen before reading the snapshot, so a change between the two is
    // not missed.
    try {
      const off = await deps.onStartupChanged((status) => {
        if (status === 'ready' && view.health?.status !== 'ok') void askNowReady();
        else set({ startup: status });
      });
      if (stopped) off();
      else unlisten = off;
    } catch {
      // No event channel: the single health reply decides.
    }
    // Read the probe and the health together, so a failed health reply is
    // never shown before it is known whether the engine is still starting.
    const [snapshot, health] = await Promise.all([
      deps.getStartup().catch(() => null),
      deps.checkHealth().catch(() => null),
    ]);
    set({
      answered: true,
      // Keep what a "ready" event has already fetched.
      health: health ?? (view.health?.status === 'ok' ? view.health : null),
      startup: view.startup === 'ready' ? 'ready' : (snapshot?.status ?? view.startup),
    });
  })();

  return () => {
    stopped = true;
    unlisten?.();
    unlisten = null;
  };
}
