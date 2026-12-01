// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * Pin how an action's softwareAgent is shown (BL-UX-001).
 *
 * C2PA 2.x writes softwareAgent as an object, and Jura Trace's own signer
 * emits that form, so every Trace-signed file used to read
 * "Tool: [object Object]" in the Content Credentials panel.
 */
import { describe, expect, it } from 'vitest';
import {
  CAWG_IDENTITY_TEXT,
  formatSoftwareAgent,
  isTrainingMiningLabel,
  parseTrainingMiningEntries,
} from './c2pa-labels';

describe('CAWG_IDENTITY_TEXT', () => {
  it('says an unchecked identity is not checked, never untrusted', () => {
    expect(CAWG_IDENTITY_TEXT.notChecked).toMatch(/^Named identity not checked/);
    expect(CAWG_IDENTITY_TEXT.notChecked.toLowerCase()).not.toContain('untrusted');
    expect(CAWG_IDENTITY_TEXT.failed).toMatch(/failed/);
  });
});

describe('formatSoftwareAgent', () => {
  it('renders the object form Jura Trace itself signs with', () => {
    // Shape from src-tauri/src/c2pa.rs software_agent_map.
    const actions = JSON.parse(
      '{"actions":[{"action":"c2pa.created","softwareAgent":{"name":"Jura Trace","version":"1.1.0","operating_system":"macos"}}]}',
    ).actions;
    expect(formatSoftwareAgent(actions[0].softwareAgent)).toBe('Jura Trace 1.1.0');
  });

  it('renders the name alone when there is no version', () => {
    expect(formatSoftwareAgent({ name: 'Adobe Photoshop' })).toBe('Adobe Photoshop');
  });

  it('keeps the C2PA 1.x string form', () => {
    expect(formatSoftwareAgent('Adobe Lightroom 7.0')).toBe('Adobe Lightroom 7.0');
  });

  it('returns null rather than anything unreadable', () => {
    for (const agent of [undefined, null, '', '   ', {}, { version: '2.0' }, { name: 42 }, ['x'], 7]) {
      expect(formatSoftwareAgent(agent)).toBeNull();
    }
  });

  it('never prints [object Object] or JSON', () => {
    const shown = formatSoftwareAgent({ name: 'Tool', version: '1', extra: { a: 1 } });
    expect(shown).toBe('Tool 1');
    expect(shown).not.toMatch(/\[object|\{/);
  });
});

describe('training and data mining', () => {
  it('reads the CAWG label and keys Jura Trace signs from v1.3.0', () => {
    expect(isTrainingMiningLabel('cawg.training-mining')).toBe(true);
    expect(
      parseTrainingMiningEntries({
        entries: { 'cawg.ai_training': { use: 'notAllowed' }, 'cawg.data_mining': { use: 'allowed' } },
      }),
    ).toEqual({ ai_training: 'notAllowed', data_mining: 'allowed' });
  });

  it('still reads the older c2pa label and keys', () => {
    expect(isTrainingMiningLabel('c2pa.training-mining')).toBe(true);
    expect(isTrainingMiningLabel('c2pa.training-mining.v2')).toBe(true);
    expect(parseTrainingMiningEntries({ entries: { 'c2pa.ai_inference': { use: 'constrained' } } })).toEqual({
      ai_inference: 'constrained',
    });
  });

  it('prefers the cawg entry when both name the same kind', () => {
    expect(
      parseTrainingMiningEntries({
        entries: { 'c2pa.ai_training': { use: 'allowed' }, 'cawg.ai_training': { use: 'notAllowed' } },
      }),
    ).toEqual({ ai_training: 'notAllowed' });
  });

  it('ignores other labels', () => {
    expect(isTrainingMiningLabel('cawg.identity')).toBe(false);
    expect(isTrainingMiningLabel('c2pa.actions')).toBe(false);
  });
});
