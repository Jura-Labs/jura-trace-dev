// SPDX-License-Identifier: AGPL-3.0-or-later
// W48-17 P12: Protect steps.

import { describe, expect, it } from 'vitest';
import { render } from '@testing-library/svelte';
import ProtectSteps from './components/ProtectSteps.svelte';
import stepsSource from './components/ProtectSteps.svelte?raw';
import { PROTECT_STEPS, currentProtectStep } from './protectSteps';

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
