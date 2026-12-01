// SPDX-License-Identifier: AGPL-3.0-or-later
import { describe, expect, it } from 'vitest';
import { OTHER_TOOL, toHowMade, usesAi, sourceSummary } from './howMade';

describe('how this was made', () => {
  it('drops a tool name unless the choice uses AI', () => {
    expect(toHowMade('capture', 'Adobe Firefly', '')).toEqual({ kind: 'capture', model: null });
    expect(toHowMade('digital_creation', OTHER_TOOL, 'Thing')).toEqual({ kind: 'digital_creation', model: null });
  });

  it('keeps a listed tool or the typed name for AI choices', () => {
    expect(toHowMade('ai_generated', 'Midjourney', '')).toEqual({ kind: 'ai_generated', model: 'Midjourney' });
    expect(toHowMade('ai_assisted', OTHER_TOOL, '  Krea 2 ')).toEqual({ kind: 'ai_assisted', model: 'Krea 2' });
  });

  it('allows an AI choice with no tool named', () => {
    expect(toHowMade('ai_assisted', '', '')).toEqual({ kind: 'ai_assisted', model: null });
    expect(toHowMade('ai_assisted', OTHER_TOOL, '   ')).toEqual({ kind: 'ai_assisted', model: null });
  });

  it('caps a typed name at 80 characters', () => {
    expect(toHowMade('ai_generated', OTHER_TOOL, 'x'.repeat(200)).model).toHaveLength(80);
  });

  it('knows which choices use AI', () => {
    expect(usesAi('ai_assisted')).toBe(true);
    expect(usesAi('ai_generated')).toBe(true);
    expect(usesAi('capture')).toBe(false);
    expect(usesAi(null)).toBe(false);
  });

  it('says when nothing is chosen', () => {
    expect(sourceSummary(null)).toBe('Not chosen yet');
    expect(sourceSummary('capture')).toBe('A camera or scanner. No AI.');
  });
});

import { AI_SOURCE_TERMS, sourceTypeLabel } from './howMade';

describe('reading a stated source type', () => {
  it('uses the same words as the Protect choices', () => {
    expect(sourceTypeLabel('http://cv.iptc.org/newscodes/digitalsourcetype/digitalCapture')).toBe(
      'A camera or scanner. No AI.',
    );
    expect(sourceTypeLabel('compositeWithTrainedAlgorithmicMedia')).toBe('People, with help from AI.');
    expect(sourceTypeLabel('trainedAlgorithmicMedia')).toBe('Made by AI.');
  });

  it('does not count a camera as an AI declaration', () => {
    expect(AI_SOURCE_TERMS.has('digitalCapture')).toBe(false);
    expect(AI_SOURCE_TERMS.has('computationalCapture')).toBe(false);
    expect(AI_SOURCE_TERMS.has('compositeWithTrainedAlgorithmicMedia')).toBe(true);
  });

  it('shows an unknown term as it is', () => {
    expect(sourceTypeLabel('somethingNew')).toBe('somethingNew');
  });
});
