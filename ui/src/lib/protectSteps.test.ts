// SPDX-License-Identifier: AGPL-3.0-or-later
// W48-17 P12: Protect steps.

import { describe, expect, it, vi } from 'vitest';
import { render } from '@testing-library/svelte';
import ProtectSteps from './components/ProtectSteps.svelte';
import stepsSource from './components/ProtectSteps.svelte?raw';
import {
  PROTECT_STEPS,
  PROTECT_STEPS_DONE_KEY,
  currentProtectStep,
  markProtectStepsDone,
  readProtectStepsDone,
} from './protectSteps';

function fakeStorage(initial: Record<string, string> = {}) {
  const data = new Map(Object.entries(initial));
  return {
    getItem: (k: string) => data.get(k) ?? null,
    setItem: (k: string, v: string) => void data.set(k, v),
  };
}

describe('Protect steps', () => {
  it('has the five approved headings in order', () => {
    expect(PROTECT_STEPS.map((s) => s.heading)).toEqual([
      'Choose files',
      'Choose how to sign',
      'Review what the copy will carry',
      'Sign',
      'Check the signed copy',
    ]);
  });

  it('works out the current step from the page state', () => {
    const base = { signedDone: false, signing: false, formOpen: false, chosen: null };
    expect(currentProtectStep(base)).toBe(1);
    expect(currentProtectStep({ ...base, formOpen: true })).toBe(2);
    expect(currentProtectStep({ ...base, formOpen: true, chosen: 3 })).toBe(3);
    expect(currentProtectStep({ ...base, formOpen: true, signing: true })).toBe(4);
    expect(currentProtectStep({ ...base, signedDone: true })).toBe(5);
    // A new sign form after an earlier signing starts again at step 2.
    expect(currentProtectStep({ ...base, signedDone: true, formOpen: true })).toBe(2);
  });

  it('keeps the step 3 placeholder visible to reviewers until W50', () => {
    expect(stepsSource).toContain('PLACEHOLDER W50: final content from signing-privacy research');
    const { getByTestId } = render(ProtectSteps, { props: { current: 3 } });
    expect(getByTestId('protect-step-detail').getAttribute('data-placeholder')).toBe('W50');
  });

  it('marks only the current step', () => {
    const { getByTestId } = render(ProtectSteps, { props: { current: 2 } });
    expect(getByTestId('protect-step-2').getAttribute('aria-current')).toBe('step');
    expect(getByTestId('protect-step-1').getAttribute('aria-current')).toBeNull();
  });
});

describe('Protect steps done at least once', () => {
  it('shows no tick and no hidden text on a new install', () => {
    const { queryByTestId, getByTestId } = render(ProtectSteps, { props: { current: 1 } });
    for (const n of [1, 2, 3, 4, 5]) {
      expect(queryByTestId(`protect-step-${n}-tick`)).toBeNull();
      expect(queryByTestId(`protect-step-${n}-done`)).toBeNull();
      expect(getByTestId(`protect-step-${n}`).getAttribute('data-done')).toBeNull();
    }
  });

  it('marks a done step with a tick, a border and text for screen readers', () => {
    const { getByTestId, queryByTestId } = render(ProtectSteps, { props: { current: 5, done: [1, 4] } });
    const box = getByTestId('protect-step-4');
    expect(box.getAttribute('data-done')).toBe('true');
    expect(box.className).toContain('border-flint-dark');
    expect(box.className).toContain('dark:border-flint-light');
    // The tick is decoration; the state is said in the heading that takes focus.
    expect(getByTestId('protect-step-4-tick').getAttribute('aria-hidden')).toBe('true');
    const heading = box.querySelector('h2');
    expect(heading?.textContent).toBe('4. Sign, done');
    expect(getByTestId('protect-step-4-done').className).toContain('sr-only');
    // Steps not done stay as they were.
    expect(queryByTestId('protect-step-2-tick')).toBeNull();
    expect(getByTestId('protect-step-2').className).toContain('border-border-light');
    // No checkbox semantics.
    expect(box.getAttribute('aria-checked')).toBeNull();
    expect(box.getAttribute('role')).toBeNull();
  });

  it('keeps current and done apart when a step is both', () => {
    const { getByTestId } = render(ProtectSteps, { props: { current: 1, done: [1, 2] } });
    const current = getByTestId('protect-step-1');
    expect(current.getAttribute('aria-current')).toBe('step');
    expect(current.className).toContain('border-lapis/40');
    expect(current.className).not.toContain('border-flint-dark');
    expect(getByTestId('protect-step-1-tick')).toBeTruthy();
    const done = getByTestId('protect-step-2');
    expect(done.getAttribute('aria-current')).toBeNull();
    expect(done.className).toContain('border-flint-dark');
  });

  it('keeps done steps across restarts', () => {
    const storage = fakeStorage();
    expect(readProtectStepsDone(storage)).toEqual([]);
    expect(markProtectStepsDone([4, 1], storage)).toEqual([1, 4]);
    expect(storage.getItem(PROTECT_STEPS_DONE_KEY)).toBe('[1,4]');
    // A later launch reads the same list, and more steps add to it.
    expect(readProtectStepsDone(storage)).toEqual([1, 4]);
    expect(markProtectStepsDone([1, 5], storage)).toEqual([1, 4, 5]);
    expect(readProtectStepsDone(storage)).toEqual([1, 4, 5]);
  });

  it('reads the browser storage by default', () => {
    const storage = fakeStorage();
    vi.stubGlobal('localStorage', storage);
    try {
      expect(readProtectStepsDone()).toEqual([]);
      markProtectStepsDone([2]);
      expect(storage.getItem(PROTECT_STEPS_DONE_KEY)).toBe('[2]');
      expect(readProtectStepsDone()).toEqual([2]);
    } finally {
      vi.unstubAllGlobals();
    }
  });

  it('ignores a damaged or unexpected stored value', () => {
    expect(readProtectStepsDone(fakeStorage({ [PROTECT_STEPS_DONE_KEY]: 'not json' }))).toEqual([]);
    expect(readProtectStepsDone(fakeStorage({ [PROTECT_STEPS_DONE_KEY]: '{"1":true}' }))).toEqual([]);
    expect(readProtectStepsDone(fakeStorage({ [PROTECT_STEPS_DONE_KEY]: '[3,3,9,"2",1]' }))).toEqual([1, 3]);
    expect(readProtectStepsDone(null)).toEqual([]);
  });

  it('still returns the steps for this visit when storage is blocked', () => {
    const blocked = {
      getItem: () => {
        throw new Error('blocked');
      },
      setItem: () => {
        throw new Error('blocked');
      },
    };
    expect(readProtectStepsDone(blocked)).toEqual([]);
    expect(markProtectStepsDone([1], blocked)).toEqual([1]);
  });
});
