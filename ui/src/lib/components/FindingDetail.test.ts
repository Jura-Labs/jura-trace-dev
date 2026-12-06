// SPDX-License-Identifier: AGPL-3.0-or-later
// W48-17 P10: every finding opens to the same five parts; empty parts hide.

import { describe, expect, it } from 'vitest';
import { render } from '@testing-library/svelte';
import FindingDetail from './FindingDetail.svelte';
import DetectorRow from './DetectorRow.svelte';
import { CHECK_DESCRIPTIONS, CHECK_MEANINGS } from '$lib/methodText';

describe('FindingDetail', () => {
  it('shows all five parts when it has them', () => {
    const { getByText, getByTestId } = render(FindingDetail, {
      props: { checkId: 'copy_move', state: 'concern', found: '2 regions matched.', version: 'Jura Trace 1.3.0' },
    });
    for (const h of ['What was checked', 'What was found', 'What it means', 'Limits', 'Method and version']) {
      expect(getByText(h)).toBeInTheDocument();
    }
    expect(getByTestId('finding-meaning').textContent).toBe(CHECK_MEANINGS.copy_move.flagged);
    expect(getByTestId('finding-method').textContent).toContain('RANSAC');
    expect(getByTestId('finding-method').textContent).toContain('DBSCAN');
  });

  it('uses the nothing-flagged line when clear', () => {
    const { getByTestId } = render(FindingDetail, { props: { checkId: 'ela', state: 'clear' } });
    expect(getByTestId('finding-meaning').textContent).toBe(CHECK_MEANINGS.ela.clear);
  });

  it('hides empty parts', () => {
    const { queryByText, queryByTestId } = render(FindingDetail, { props: { checkId: 'ela', state: 'inconclusive' } });
    expect(queryByText('What was found')).toBeNull();
    expect(queryByTestId('finding-meaning')).toBeNull();
    expect(queryByTestId('finding-version')).toBeNull();
    expect(queryByText('Limits')).not.toBeNull();
  });

  it('has a meaning set for every check the panel lists', () => {
    for (const id of Object.keys(CHECK_DESCRIPTIONS)) {
      const m = CHECK_MEANINGS[id as keyof typeof CHECK_MEANINGS];
      expect(m.checked && m.flagged && m.clear && m.limits).toBeTruthy();
    }
  });

  it('never says what the file is', () => {
    const words = /\b(authentic|fake|genuine|real photo|proves?|verified)\b/i;
    for (const m of Object.values(CHECK_MEANINGS)) {
      for (const line of Object.values(m)) expect(line).not.toMatch(words);
    }
  });

  it('appears under a detector row given a check id', () => {
    const { getByTestId } = render(DetectorRow, {
      props: { name: 'ELA', score: 0.9, suspicious: true, helpAnchor: 'ela', checkId: 'ela' },
    });
    expect(getByTestId('finding-detail-ela')).toBeInTheDocument();
    expect(getByTestId('finding-meaning').textContent).toBe(CHECK_MEANINGS.ela.flagged);
  });
});
