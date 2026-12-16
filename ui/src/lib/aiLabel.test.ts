// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * The AI label line (v1.3.1, WS-06b): File details row, PDF report and the
 * Examination Record, in every state the result can be in, with the copy
 * rules. jsPDF is replaced by a recorder that keeps every string written.
 *
 * Run with: cd ui && npm test
 */
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const written: string[] = [];

vi.mock('jspdf', () => {
  class FakeJsPdf {
    constructor() {
      return new Proxy(this, {
        get(target, prop) {
          if (prop === 'text') {
            return (t: string | string[]) => {
              written.push(Array.isArray(t) ? t.join(' ') : String(t));
              return target;
            };
          }
          if (prop === 'splitTextToSize') return (t: string) => [t];
          if (prop === 'getNumberOfPages') return () => 1;
          if (prop === 'getTextWidth') return () => 10;
          if (prop === 'output') return () => new Blob(['%PDF']);
          if (prop === 'internal') return { pageSize: { getWidth: () => 210, getHeight: () => 297 } };
          if (prop === 'then') return undefined;
          return () => target;
        },
      });
    }
  }
  return { jsPDF: FakeJsPdf };
});

import JSZip from 'jszip';
import { generateTrustReport } from './pdf';
import { exportCaseZip } from './zip';
import {
  AI_LABEL_DISAGREE,
  AI_LABEL_FOUND,
  AI_LABEL_GUESS,
  AI_LABEL_HEADING,
  AI_LABEL_MORE_THAN_ONE,
  AI_LABEL_NONE,
  AI_LABEL_UNREADABLE,
  aiLabelLines,
  aiLabelView,
  evidenceRows,
  type EvidenceInput,
} from './evidenceRows';
import type { DeclaredAiLabel, DeclaredAiLabels, VerificationResult } from './types';

// A made-up code. Its identity characters must never appear anywhere.
const RAW = 'SENTINELCODE0123456789ABC';
const MASKED = '0021******************10100';

const meta = { fileName: 'photo.png', fileSize: 2048, analysedAt: '2026-12-16T12:00:00Z' };

function label(over: Partial<DeclaredAiLabel> = {}): DeclaredAiLabel {
  return {
    scheme: 'cnGb45438',
    foundIn: 'pngText',
    foundInText: 'PNG text chunk named AIGC',
    readable: true,
    labelValue: '1',
    labelSays: 'made by AI',
    contentProducer: { shown: MASKED, masked: true, form: 'standardCode', subject: 'individual', service: 'generation', length: 18 },
    ...over,
  };
}

function labels(over: Partial<DeclaredAiLabels> = {}): DeclaredAiLabels {
  return { labels: [label()], moreThanOneLabel: false, labelsDisagree: false, ...over };
}

function imageResult(declared?: DeclaredAiLabels | null): VerificationResult {
  return {
    sourceType: 'file',
    contentType: 'image',
    metadataFlags: [],
    overallTrust: 0.83,
    mode: 'standard',
    detectorsRun: ['c2pa', 'exif_anomaly'],
    verdict: { band: 'trusted', score: 0.83, ceilingApplied: null, bandBoundaries: { trusted: 0.7, uncertain: 0.4 } },
    exifAnalysis: { trustScore: 0.9, fieldsPopulated: 10, fieldsTotal: 20, hasExif: true, findings: [] },
    ...(declared === undefined ? {} : { declaredAiLabels: declared }),
  } as unknown as VerificationResult;
}

function noScore(kind: 'pdf' | 'video' | 'audio', declared?: DeclaredAiLabels): VerificationResult {
  return {
    ...imageResult(declared),
    contentType: kind === 'pdf' ? 'document' : kind,
    verdict: {
      band: 'inconclusive',
      score: 0.5,
      ceilingApplied: kind === 'pdf' ? 'documentMode' : 'credentialsOnly',
      bandBoundaries: { trusted: 0.7, uncertain: 0.4 },
    },
  } as unknown as VerificationResult;
}

const STATES: Record<string, DeclaredAiLabels | undefined> = {
  none: undefined,
  one: labels(),
  several: labels({ labels: [label(), label({ foundIn: 'xmp' })], moreThanOneLabel: true }),
  disagree: labels({
    labels: [label(), label({ foundIn: 'exifUserComment', labelValue: '2', labelSays: 'may have been made by AI' })],
    moreThanOneLabel: true,
    labelsDisagree: true,
  }),
  iptc: {
    labels: [],
    moreThanOneLabel: false,
    labelsDisagree: false,
    iptcAiFields: { foundIn: 'xmp', aiSystemUsed: { shown: 'Kling', length: 5 }, aiPromptInformation: { length: 42 } },
  },
  unreadable: labels({ labels: [label({ readable: false, labelValue: null, labelSays: null, contentProducer: null })] }),
};

describe('aiLabelView: every state', () => {
  it('none: the key is absent on an image check', () => {
    const v = aiLabelView(imageResult())!;
    expect(v.state).toBe('none');
    expect(v.headline).toBe('No AI label in this file. A missing label tells you nothing.');
    expect(v.agreement).toBeNull();
    expect(v.details).toEqual([]);
  });

  it('one: the approved line, then where it was found', () => {
    const v = aiLabelView(imageResult(STATES.one))!;
    expect(v.state).toBe('found');
    expect(v.headline).toBe(
      'The file says it was made with AI. Anyone can add or remove this label, so read it with the other evidence.',
    );
    expect(v.agreement).toBeNull();
    expect(v.details[0]).toBe('AIGC label in PNG text');
  });

  it('several that agree: only "more than one label"', () => {
    const v = aiLabelView(imageResult(STATES.several))!;
    expect(v.agreement).toBe('This file has more than one label.');
    expect(v.details.filter((d) => d.startsWith('AIGC label'))).toEqual(['AIGC label in PNG text', 'AIGC label in XMP']);
  });

  it('several that disagree: "and they do not agree"', () => {
    const v = aiLabelView(imageResult(STATES.disagree))!;
    expect(v.agreement).toBe('This file has more than one label, and they do not agree.');
  });

  it('disagree wins even when the flag for several is not set', () => {
    const v = aiLabelView(imageResult(labels({ labelsDisagree: true })))!;
    expect(v.agreement).toBe(AI_LABEL_DISAGREE);
  });

  it('says what the label says, for all four values', () => {
    const cases: [string | null, string | null, string, boolean][] = [
      ['1', 'made by AI', 'The label says: made by AI.', false],
      ['2', 'may have been made by AI', 'The label says: may have been made by AI.', true],
      ['3', 'suspected of being made by AI', 'The label says: suspected of being made by AI.', true],
      [null, 'not a standard label value', 'The label says: not a standard label value.', false],
    ];
    for (const [value, says, line, guess] of cases) {
      const v = aiLabelView(imageResult(labels({ labels: [label({ labelValue: value, labelSays: says })] })))!;
      expect(v.details[0]).toBe('AIGC label in PNG text');
      expect(v.details[1]).toBe(line);
      expect(v.details.includes(AI_LABEL_GUESS)).toBe(guess);
    }
  });

  it('the guess line is said once when two labels give 2 and 3', () => {
    const v = aiLabelView(
      imageResult(
        labels({
          labels: [label({ labelValue: '2', labelSays: 'may have been made by AI' }), label({ labelValue: '3', labelSays: 'suspected of being made by AI', foundIn: 'xmp' })],
          moreThanOneLabel: true,
          labelsDisagree: true,
        }),
      ),
    )!;
    expect(v.details.filter((d) => d === AI_LABEL_GUESS)).toHaveLength(1);
  });

  it('masked: only the length of a provider code is shown', () => {
    const v = aiLabelView(imageResult(STATES.one))!;
    expect(v.details).toContain('Provider code present (18 characters, hidden)');
    const text = JSON.stringify(v);
    expect(text).not.toContain(MASKED);
    expect(text).not.toContain('****');
    expect(text).not.toContain('Kling');
  });

  it('masked: a one character code says "1 character"', () => {
    const v = aiLabelView(imageResult(labels({ labels: [label({ contentProducer: { shown: '*', masked: true, form: 'other', length: 1 } })] })))!;
    expect(v.details).toContain('Provider code present (1 character, hidden)');
  });

  it('a sharing platform code is length only too', () => {
    const v = aiLabelView(
      imageResult(labels({ labels: [label({ contentPropagator: { shown: MASKED, masked: true, form: 'standardCode', length: 27 } })] })),
    )!;
    expect(v.details).toContain('Sharing platform code present (27 characters, hidden)');
  });

  it('IPTC fields are named, with a listed AI name shown and the prompt not', () => {
    const v = aiLabelView(imageResult(STATES.iptc))!;
    expect(v.state).toBe('found');
    expect(v.headline).toBe(AI_LABEL_FOUND);
    expect(v.details).toEqual(['IPTC: AI system used (Kling)', 'IPTC: AI prompt information']);
  });

  it('an IPTC name that is not shown gives the field name only', () => {
    const v = aiLabelView(
      imageResult({ labels: [], moreThanOneLabel: false, labelsDisagree: false, iptcAiFields: { foundIn: 'xmp', aiSystemUsed: { length: 20 } } }),
    )!;
    expect(v.details).toEqual(['IPTC: AI system used']);
  });

  it('a label that could not be read does not say the file was made with AI', () => {
    const v = aiLabelView(imageResult(STATES.unreadable))!;
    expect(v.headline).toBe(AI_LABEL_UNREADABLE);
    expect(v.headline).not.toBe(AI_LABEL_FOUND);
  });

  it('an unknown place is still said, in plain words', () => {
    const v = aiLabelView(imageResult(labels({ labels: [label({ foundIn: 'somethingNew' })] })))!;
    expect(v.details[0]).toBe('AI label in the file metadata');
  });

  it('an empty block is the same as no key', () => {
    expect(aiLabelView(imageResult({ labels: [], moreThanOneLabel: false, labelsDisagree: false }))!.state).toBe('none');
  });

  it('no-score kinds (PDF, video, audio) get no row, even with the key', () => {
    for (const kind of ['pdf', 'video', 'audio'] as const) {
      expect(aiLabelView(noScore(kind))).toBeNull();
      expect(aiLabelView(noScore(kind, STATES.one))).toBeNull();
    }
  });

  it('a file that is not an image gets no row', () => {
    expect(aiLabelView({ ...imageResult(), contentType: 'text' } as VerificationResult)).toBeNull();
    expect(aiLabelView(null)).toBeNull();
  });
});

describe('the File details row', () => {
  function input(over: Partial<EvidenceInput> = {}, aiLabel = aiLabelView(imageResult(STATES.one))): EvidenceInput {
    return {
      documentMode: false,
      credentials: { state: 'none', declaresAi: false, partlyUnsigned: false, sharedCopy: false },
      editing: { state: 'clear', ran: 1, flagged: 0, deep: false, engineDown: false },
      ai: { deepfake: 'clear', clip: 'clear', suppressed: false, credentialsSayAi: false, metadataSaysAi: false, engineDown: false },
      file: { state: 'clear', highFindings: [], aiLabel },
      ...over,
    };
  }

  it('carries the label on File details and nowhere else', () => {
    const rows = evidenceRows(input());
    expect(rows.find((r) => r.id === 'file')!.aiLabel?.state).toBe('found');
    expect(rows.filter((r) => r.id !== 'file').every((r) => r.aiLabel === undefined)).toBe(true);
  });

  it('never changes a status, a class or a sub-line, whatever the label says', () => {
    const without = evidenceRows(input({}, null));
    for (const key of Object.keys(STATES)) {
      const withLabel = evidenceRows(input({}, aiLabelView(imageResult(STATES[key]))));
      for (let i = 0; i < without.length; i++) {
        const { aiLabel: _ignored, ...rest } = withLabel[i];
        expect(rest).toEqual(without[i]);
      }
    }
  });

  it('a no-score result has no label line on the row', () => {
    const rows = evidenceRows(input({ documentMode: true, noScoreKind: 'video' }, null));
    expect(rows.find((r) => r.id === 'file')!.aiLabel).toBeUndefined();
    // Even if a view were passed, document mode drops it.
    const forced = evidenceRows(input({ documentMode: true, noScoreKind: 'pdf' }, aiLabelView(imageResult(STATES.one))));
    expect(forced.find((r) => r.id === 'file')!.aiLabel).toBeUndefined();
  });

  it('the verdict and the score are not inputs: the result is read, never written', () => {
    const r = imageResult(STATES.one);
    const before = JSON.stringify(r);
    aiLabelView(r);
    expect(JSON.stringify(r)).toBe(before);
  });
});

describe('the PDF report', () => {
  beforeEach(() => {
    written.length = 0;
  });

  async function report(result: VerificationResult): Promise<string> {
    written.length = 0;
    await generateTrustReport(result, meta);
    return written.join('\n');
  }

  it('none: says there is no label', async () => {
    const text = await report(imageResult());
    expect(text).toContain(AI_LABEL_HEADING);
    expect(text).toContain(AI_LABEL_NONE);
  });

  it('one: the approved line and where it was found', async () => {
    const text = await report(imageResult(STATES.one));
    expect(text).toContain(AI_LABEL_FOUND);
    expect(text).toContain('AIGC label in PNG text');
    expect(text).not.toContain(AI_LABEL_MORE_THAN_ONE);
  });

  it('values 2 and 3: says what the label says and that it is a guess', async () => {
    const text = await report(imageResult(labels({ labels: [label({ labelValue: '3', labelSays: 'suspected of being made by AI' })] })));
    expect(text).toContain('The label says: suspected of being made by AI.');
    expect(text).toContain(AI_LABEL_GUESS);
  });

  it('several: says more than one', async () => {
    const text = await report(imageResult(STATES.several));
    expect(text).toContain(AI_LABEL_MORE_THAN_ONE);
    expect(text).not.toContain(AI_LABEL_DISAGREE);
  });

  it('disagree: says they do not agree', async () => {
    expect(await report(imageResult(STATES.disagree))).toContain(AI_LABEL_DISAGREE);
  });

  it('masked: only the length is written', async () => {
    const text = await report(imageResult(STATES.one));
    expect(text).toContain('Provider code present (18 characters, hidden)');
    expect(text).not.toContain(MASKED);
    expect(text).not.toContain('****');
  });

  it('no-score kinds: no label section at all', async () => {
    for (const kind of ['pdf', 'video', 'audio'] as const) {
      const text = await report(noScore(kind, STATES.one));
      expect(text).not.toContain(AI_LABEL_HEADING);
      expect(text).not.toContain(AI_LABEL_NONE);
      expect(text).not.toContain(AI_LABEL_FOUND);
    }
  });

  it('the score line is the same with and without a label', async () => {
    const pick = (t: string) => t.split('\n').filter((l) => /out of 100|Trusted|Uncertain/.test(l));
    expect(pick(await report(imageResult(STATES.disagree)))).toEqual(pick(await report(imageResult())));
  });
});

describe('the Examination Record and the case export', () => {
  // The signed Examination Record (src-tauri/src/verification_record.rs) puts
  // the whole result under "result", so the key travels as data. There is no
  // separate screen for a record. The case export's report.json is the same
  // result, so it stands in here for what a record carries.
  it('carries the masked key as data, with no raw provider code', async () => {
    const blob = await exportCaseZip(imageResult(STATES.one), { fileName: 'photo.png', fileSize: 1, exportedAt: '2026-12-16T12:00:00Z' });
    const zip = await JSZip.loadAsync(await blob.arrayBuffer());
    const report = JSON.parse(await zip.file('report.json')!.async('string'));
    expect(report.declaredAiLabels.labels[0].foundIn).toBe('pngText');
    expect(JSON.stringify(report)).not.toContain(RAW);
  });

  it('omits the key when there was none', async () => {
    const blob = await exportCaseZip(imageResult(), { fileName: 'photo.png', fileSize: 1, exportedAt: '2026-12-16T12:00:00Z' });
    const zip = await JSZip.loadAsync(await blob.arrayBuffer());
    expect(JSON.parse(await zip.file('report.json')!.async('string'))).not.toHaveProperty('declaredAiLabels');
  });
});

describe('copy rules', () => {
  const banned = /\b(verif\w*|prove\w*|proof|authentic\w*|fake\w*|guarantee\w*|compliant)\b/i;
  const dashes = /[—–]|\s-\s/;

  const allText = (): string[] => {
    const out: string[] = [AI_LABEL_GUESS, AI_LABEL_FOUND, AI_LABEL_NONE, AI_LABEL_MORE_THAN_ONE, AI_LABEL_DISAGREE, AI_LABEL_UNREADABLE, AI_LABEL_HEADING];
    for (const key of Object.keys(STATES)) {
      const v = aiLabelView(imageResult(STATES[key]));
      if (v) out.push(...aiLabelLines(v));
    }
    return out;
  };

  it('no banned word, no em dash, no spaced hyphen in any line', () => {
    for (const line of allText()) {
      expect(line, line).not.toMatch(banned);
      expect(line, line).not.toMatch(dashes);
    }
  });

  it('the approved lines are word for word', () => {
    expect(AI_LABEL_FOUND).toBe(
      'The file says it was made with AI. Anyone can add or remove this label, so read it with the other evidence.',
    );
    expect(AI_LABEL_NONE).toBe('No AI label in this file. A missing label tells you nothing.');
    expect(AI_LABEL_MORE_THAN_ONE).toBe('This file has more than one label.');
    expect(AI_LABEL_DISAGREE).toBe('This file has more than one label, and they do not agree.');
  });

  it('the Help section follows the same rules and offers no way to change a label', () => {
    const page = readFileSync(resolve(process.cwd(), 'src/routes/help/verify/+page.svelte'), 'utf8');
    const start = page.indexOf('<div id="ai-label">');
    expect(start).toBeGreaterThan(-1);
    const section = page.slice(start, page.indexOf('<div>', start));
    const text = section.replace(/<[^>]+>/g, ' ').replace(/\s+/g, ' ');
    expect(text).not.toMatch(banned);
    expect(text).not.toMatch(dashes);
    expect(text).toContain('A missing label tells you nothing');
    expect(text).toContain('never changes the combined signal score or the band');
    expect(section).not.toMatch(/<button|onclick/);
  });

  it('the page row has no button or input to edit or remove a label', () => {
    const page = readFileSync(resolve(process.cwd(), 'src/routes/verify/+page.svelte'), 'utf8');
    const start = page.indexOf('data-testid="ai-label-row"');
    expect(start).toBeGreaterThan(-1);
    const row = page.slice(start, page.indexOf('</li>\n              {/if}', start));
    expect(row).not.toMatch(/<button|<input|onclick/);
  });
});
