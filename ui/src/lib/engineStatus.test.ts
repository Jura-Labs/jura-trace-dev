// SPDX-License-Identifier: AGPL-3.0-or-later
import { describe, expect, it } from 'vitest';
import {
  ENGINE_NOT_ASKED,
  ENGINE_STATUS_LABEL,
  ENGINE_STATUS_TEXT,
  engineState,
  watchEngine,
  type EngineView,
  type EngineWatchDeps,
} from './engineStatus';
import type { SidecarHealth, SidecarStartupStatus } from './types';

const ok = { status: 'ok' } as SidecarHealth;
const mock = { status: 'mock' } as SidecarHealth;

describe('engineState', () => {
  it('is starting until the first health reply, never not-running', () => {
    expect(engineState(ENGINE_NOT_ASKED)).toBe('starting');
    expect(engineState({ answered: false, health: null, startup: 'notPresent' })).toBe('starting');
    expect(engineState({ answered: false, health: null, startup: 'connecting' })).toBe('starting');
  });

  it('is running when a reply says ok', () => {
    expect(engineState({ answered: true, health: ok, startup: 'ready' })).toBe('running');
    expect(engineState({ answered: true, health: ok, startup: null })).toBe('running');
  });

  it('is not running once a reply has failed and the engine is not starting', () => {
    expect(engineState({ answered: true, health: null, startup: 'notPresent' })).toBe('not-running');
    expect(engineState({ answered: true, health: null, startup: 'ready' })).toBe('not-running');
    expect(engineState({ answered: true, health: null, startup: null })).toBe('not-running');
    expect(engineState({ answered: true, health: mock, startup: 'notPresent' })).toBe('not-running');
  });

  it('stays starting when a reply failed while the engine is still starting', () => {
    expect(engineState({ answered: true, health: null, startup: 'connecting' })).toBe('starting');
  });
});

describe('wording', () => {
  it('uses the approved words for each state', () => {
    expect(ENGINE_STATUS_TEXT.starting).toBe('Starting the Analysis Engine');
    expect(ENGINE_STATUS_TEXT.running).toBe('Analysis Engine running');
    expect(ENGINE_STATUS_TEXT['not-running']).toBe('Analysis Engine not running');
  });

  it('uses no em dash and none of the words Trace does not say', () => {
    for (const line of [...Object.values(ENGINE_STATUS_TEXT), ...Object.values(ENGINE_STATUS_LABEL)]) {
      expect(line).not.toMatch(/—|–/);
      expect(line).not.toMatch(/\b(verif\w*|prove\w*|guarantee\w*|authentic\w*|fake\w*|compliant|only|first)\b/i);
    }
  });
});

function harness(startup: SidecarStartupStatus, replies: (SidecarHealth | null)[]) {
  const views: EngineView[] = [];
  let fire: (s: SidecarStartupStatus) => void = () => {};
  let unlistened = 0;
  let asked = 0;
  const deps: EngineWatchDeps = {
    checkHealth: async () => {
      const reply = replies[Math.min(asked, replies.length - 1)];
      asked += 1;
      return reply;
    },
    getStartup: async () => ({ status: startup, elapsedSecs: 3 }),
    onStartupChanged: async (cb) => {
      fire = cb;
      return () => {
        unlistened += 1;
      };
    },
  };
  const stop = watchEngine((v) => views.push(v), deps);
  const settle = () => new Promise((r) => setTimeout(r, 0));
  return {
    views,
    stop,
    settle,
    fire: (s: SidecarStartupStatus) => fire(s),
    states: () => views.map(engineState),
    asked: () => asked,
    unlistened: () => unlistened,
  };
}

describe('watchEngine', () => {
  it('goes from starting to running without passing through not-running', async () => {
    const h = harness('ready', [ok]);
    await h.settle();
    expect(h.states()).toEqual(['running']);
  });

  it('reports not running when the engine is not there', async () => {
    const h = harness('notPresent', [null]);
    await h.settle();
    expect(h.states()).toEqual(['not-running']);
  });

  it('keeps starting when the reply fails during start-up, then asks again when the engine is ready', async () => {
    const h = harness('connecting', [null, ok]);
    await h.settle();
    expect(h.states()).toEqual(['starting']);
    h.fire('ready');
    await h.settle();
    expect(h.states().at(-1)).toBe('running');
    expect(h.states()).not.toContain('not-running');
    expect(h.asked()).toBe(2);
  });

  it('reports not running if the engine says ready and the health request still fails', async () => {
    const h = harness('connecting', [null, null]);
    await h.settle();
    h.fire('ready');
    await h.settle();
    expect(h.states().at(-1)).toBe('not-running');
  });

  it('treats a health request that throws as a failed reply', async () => {
    const views: EngineView[] = [];
    watchEngine((v) => views.push(v), {
      checkHealth: async () => {
        throw new Error('no engine');
      },
      getStartup: async () => ({ status: 'notPresent', elapsedSecs: 0 }),
      onStartupChanged: async () => () => {},
    });
    await new Promise((r) => setTimeout(r, 0));
    expect(views.map(engineState)).toEqual(['not-running']);
  });

  it('stops listening and stays quiet after stop', async () => {
    const h = harness('connecting', [null, ok]);
    await h.settle();
    h.stop();
    h.fire('ready');
    await h.settle();
    expect(h.unlistened()).toBe(1);
    expect(h.states()).toEqual(['starting']);
  });
});
