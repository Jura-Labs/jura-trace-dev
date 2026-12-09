// SPDX-License-Identifier: AGPL-3.0-or-later
// W48-17 P9: the four evidence rows, one case per approved line.

import { describe, expect, it } from 'vitest';
import { evidenceRows, hostOf, scoreAriaLabel, type EvidenceInput } from './evidenceRows';

function base(): EvidenceInput {
  return {
    documentMode: false,
    credentials: { state: 'none', declaresAi: false, partlyUnsigned: false, sharedCopy: false },
    editing: { state: 'clear', ran: 6, flagged: 0, deep: true, engineDown: false },
    ai: { deepfake: 'clear', clip: 'clear', suppressed: false, credentialsSayAi: false, metadataSaysAi: false, engineDown: false },
    file: { state: 'clear', highFindings: [] },
  };
}
const row = (i: EvidenceInput, id: string) => evidenceRows(i).find((r) => r.id === id)!;

describe('evidence rows', () => {
  it('shows four rows in order', () => {
    expect(evidenceRows(base()).map((r) => r.label)).toEqual([
      'Content Credentials', 'Signs of editing', 'Signs of AI', 'File details',
    ]);
  });

  it('never uses green on a row', () => {
    for (const r of evidenceRows(base())) expect(r.statusClass).not.toMatch(/malachite/);
  });

  describe('Content Credentials', () => {
    it('calm line when none found, never amber', () => {
      const r = row(base(), 'credentials');
      expect(r.status).toBe('Not found');
      expect(r.subLine).toBe('Most files have none. This tells you nothing either way.');
      expect(r.statusClass).not.toMatch(/amber|cinnabar/);
    });
    it('an older result with no record of the checks does not blame the file type', () => {
      const old = base(); old.credentials = { ...old.credentials, state: 'not-checked', checksNotRecorded: true };
      expect(row(old, 'credentials').subLine).toBe('This older result did not record whether this check ran. Check the file again to see.');
      old.credentials.checksNotRecorded = false;
      expect(row(old, 'credentials').subLine).toBe('Jura Trace cannot read Content Credentials in this file type.');
    });
    it('shared copy line', () => {
      const i = base(); i.credentials.sharedCopy = true;
      expect(row(i, 'credentials').subLine).toContain('This looks like a shared copy.');
    });
    it('trusted signer by list', () => {
      const i = base(); i.credentials = { ...i.credentials, state: 'trusted', source: 'c2pa-trust-list', signer: 'Acme' };
      expect(row(i, 'credentials').subLine).toBe('Signer: Acme. On the C2PA trust list.');
      i.credentials.source = 'interim-trust-list';
      expect(row(i, 'credentials').subLine).toBe('Signer: Acme. On the older Interim Trust List.');
      i.credentials.source = 'trust-list-unknown';
      expect(row(i, 'credentials').subLine).toContain('This older result does not say which one.');
    });
    it('own install is lapis', () => {
      const i = base(); i.credentials.state = 'own';
      const r = row(i, 'credentials');
      expect(r.status).toBe('Signature valid');
      expect(r.statusClass).toContain('lapis');
      expect(r.subLine).toContain('Signed on this computer by Jura Trace.');
    });
    it('untrusted signer is amber and leaves out the name', () => {
      const i = base(); i.credentials = { ...i.credentials, state: 'untrusted', source: 'none', signer: 'Anyone' };
      const r = row(i, 'credentials');
      expect(r.statusClass).toContain('amber');
      expect(r.subLine).toBe('Signer not on a trust list, so who signed cannot be confirmed.');
      i.credentials.source = 'other';
      expect(row(i, 'credentials').subLine).toContain('This does not count as evidence here.');
      i.credentials.source = undefined;
      expect(row(i, 'credentials').subLine).toContain('This older result does not say whether');
    });
    it('failed signature is cinnabar', () => {
      const i = base(); i.credentials.state = 'invalid';
      const r = row(i, 'credentials');
      expect(r.status).toBe('Signature failed');
      expect(r.statusClass).toContain('cinnabar');
    });
    it('second lines for AI and a part outside the signature', () => {
      const i = base(); i.credentials = { ...i.credentials, state: 'trusted', declaresAi: true, partlyUnsigned: true };
      const r = row(i, 'credentials');
      expect(r.secondLines).toHaveLength(2);
      expect(r.statusClass).toContain('amber');
    });
    it('online credentials', () => {
      const i = base(); i.credentials = { ...i.credentials, state: 'not-fetched' };
      expect(row(i, 'credentials').status).toBe('Not checked');
      i.credentials = { ...i.credentials, state: 'fetched', remoteHost: 'example.org' };
      expect(row(i, 'credentials').subLine).toContain('Fetched from example.org.');
      i.credentials.state = 'unread';
      expect(row(i, 'credentials').subLine).toContain('could not be fetched');
    });
  });

  describe('Signs of editing', () => {
    it('Quick check with one check', () => {
      const i = base(); i.editing = { ...i.editing, ran: 1, deep: false };
      expect(row(i, 'editing').subLine).toBe('Only 1 check ran (Quick). A Deep check runs 5 more.');
    });
    it('Deep check', () => {
      expect(row(base(), 'editing').subLine).toBe('6 of 6 checks ran (Deep). None found an area to flag.');
    });
    it('flagged', () => {
      const i = base(); i.editing = { ...i.editing, state: 'concern', flagged: 2 };
      const r = row(i, 'editing');
      expect(r.status).toBe('Flagged');
      expect(r.subLine).toBe('2 of 6 checks found an area that differs from the rest.');
    });
    it('engine down and PDF', () => {
      const i = base(); i.editing = { ...i.editing, state: 'not-run', ran: 0, engineDown: true };
      expect(row(i, 'editing').subLine).toContain('Analysis Engine was not running');
      i.documentMode = true;
      expect(row(i, 'editing').subLine).toBe('Jura Trace does not look for these in PDF files.');
    });
  });

  describe('Signs of AI', () => {
    const ai = (patch: Partial<EvidenceInput['ai']>) => {
      const i = base(); i.ai = { ...i.ai, ...patch }; return row(i, 'ai');
    };
    it('both clear', () => expect(ai({}).subLine).toBe('Both AI checks: looks like a camera photo.'));
    it('one ran, clear', () => expect(ai({ clip: 'not-run' }).subLine).toBe('The AI check: looks like a camera photo.'));
    it('both flagged', () => expect(ai({ deepfake: 'concern', clip: 'concern' }).status).toBe('Flagged'));
    it('one flagged', () => expect(ai({ deepfake: 'concern' }).subLine).toContain('The other did not.'));
    it('one inconclusive', () => {
      const r = ai({ clip: 'inconclusive' });
      expect(r.status).toBe('Inconclusive');
      expect(r.subLine).toBe('One AI check: looks like a camera photo. The other could not tell.');
    });
    it('both inconclusive', () => expect(ai({ deepfake: 'inconclusive', clip: 'inconclusive' }).subLine).toBe('The AI checks could not tell either way.'));
    it('credentials say AI flags it whatever the checks say (D7)', () => {
      const r = ai({ credentialsSayAi: true });
      expect(r.status).toBe('Flagged');
      expect(r.subLine).toBe("The file's Content Credentials say AI was used.");
    });
    it('metadata says AI', () => expect(ai({ metadataSaysAi: true }).status).toBe('Flagged'));
    it('suppressed', () => expect(ai({ suppressed: true }).status).toBe('Not checked'));
  });

  describe('File details', () => {
    it('one finding names it', () => {
      const i = base(); i.file = { state: 'concern', highFindings: ['Modified date precedes original date'] };
      expect(row(i, 'file').subLine).toBe('Modified date precedes original date. Open to see why.');
    });
    it('several findings are counted', () => {
      const i = base(); i.file = { state: 'concern', highFindings: ['A', 'B'] };
      expect(row(i, 'file').subLine).toBe('2 things in the file details do not fit. Open to see them.');
    });
    it('thin metadata', () => {
      const i = base(); i.file.state = 'inconclusive';
      expect(row(i, 'file').subLine).toBe('Little camera information. Common after sharing.');
    });
    describe('PDF', () => {
      const pdf = {
        producer: 'macOS Version 15.3 (Build 24D60) Quartz PDFContext',
        creator: 'Microsoft Word',
        creationDate: "D:20250303091500+01'00'",
        modDate: "D:20250304164210+01'00'",
        pageCount: 12,
        hasDigitalSignature: false,
        hasIncrementalSaves: false,
        hasRedactionAnnotations: false,
        pdfVersion: '1.7',
        isPdfA: false,
        embeddedFontCount: 1,
        summary: '',
      };
      it('says Found and shows the document details when they were read', () => {
        const i = base(); i.documentMode = true; i.file.pdf = pdf;
        const r = row(i, 'file');
        expect(r.status).toBe('Found');
        expect(r.subLine).toBe(
          'Made with: Microsoft Word (producer: macOS Version 15.3 (Build 24D60) Quartz PDFContext). ' +
            'Created 3 March 2025, last changed 4 March 2025. PDF version 1.7, 12 pages. ' +
            'The file states these details itself, and they are easy to change. ' +
            'Camera details do not apply to PDF files.',
        );
        // A neutral word and colour: nothing is flagged, and "Found" is not a pass.
        expect(r.statusClass).toBe(row(base(), 'file').statusClass);
        expect(r.secondLines).toEqual([]);
      });
      it('says Could not be read when the engine read no document details', () => {
        const i = base(); i.documentMode = true;
        const r = row(i, 'file');
        expect(r.status).toBe('Could not be read');
        expect(r.subLine).toBe(
          "Jura Trace could not read this PDF's document details. Camera details do not apply to PDF files.",
        );
      });
      it('does not blame the file for an older result with no record', () => {
        const i = base(); i.documentMode = true; i.file.checksNotRecorded = true;
        const r = row(i, 'file');
        expect(r.status).toBe('Not checked');
        expect(r.subLine).toContain('This older result did not record');
      });
      it('never says Not checked when the details were read', () => {
        const i = base(); i.documentMode = true; i.file.pdf = pdf; i.file.checksNotRecorded = true;
        expect(row(i, 'file').status).toBe('Found');
      });
    });
  });
});

describe('evidence rows for video and audio (credentials only)', () => {
  for (const kind of ['video', 'audio'] as const) {
    it(`${kind}: no row names PDF, and File details says camera details are not read`, () => {
      const i = base(); i.documentMode = true; i.noScoreKind = kind;
      for (const r of evidenceRows(i)) expect(r.subLine).not.toMatch(/\bPDF\b/);
      const f = row(i, 'file');
      expect(f.status).toBe('Not checked');
      expect(f.subLine).toBe('Camera details are not read for video or audio files.');
    });
  }
  it('a PDF keeps its document details row', () => {
    const i = base(); i.documentMode = true; i.noScoreKind = 'pdf';
    expect(row(i, 'file').status).toBe('Could not be read');
  });
});

describe('helpers', () => {
  it('keeps only the host', () => {
    expect(hostOf('https://cdn.example.org/m/1?x=2')).toBe('cdn.example.org');
    expect(hostOf('not a url')).toBeNull();
  });
  it('ring label', () => {
    expect(scoreAriaLabel(61, 'Uncertain')).toBe('Combined signal score 61 out of 100. Uncertain.');
  });
});

describe('scorePercent', () => {
  it('rounds as the Check page always has, and stays within 0 to 100', async () => {
    const { scorePercent } = await import('./evidenceRows');
    for (const t of [0, 0.004, 0.005, 0.25, 0.545, 0.555, 0.67188, 0.995, 1]) {
      expect(scorePercent(t)).toBe(Math.round(t * 100));
    }
    expect(scorePercent(-0.0364)).toBe(0);
    expect(scorePercent(-0.004)).toBe(0);
    expect(Object.is(scorePercent(-0.004), -0)).toBe(false);
    expect(scorePercent(1.02)).toBe(100);
    expect(scorePercent(NaN)).toBe(0);
    expect(scorePercent(Infinity)).toBe(0);
  });

  it('no page or export rounds a score for display any other way', async () => {
    const { readFileSync, readdirSync } = await import('node:fs');
    const { resolve, join } = await import('node:path');
    const root = resolve(__dirname, '..');
    const files: string[] = [];
    const walk = (dir: string) => {
      for (const e of readdirSync(dir, { withFileTypes: true })) {
        const p = join(dir, e.name);
        if (e.isDirectory()) walk(p);
        else if (/\.(svelte|ts)$/.test(e.name) && !/\.test\.ts$/.test(e.name)) files.push(p);
      }
    };
    walk(root);
    const found = files.flatMap((f) =>
      readFileSync(f, 'utf8')
        .split('\n')
        .filter((line) => /Math\.round\([^)]*(overallTrust|overall_trust)\s*\*\s*100/.test(line))
        .map((line) => `${f.replace(root, '')}: ${line.trim()}`),
    );
    expect(found).toEqual(['/lib/evidenceRows.ts: return Math.min(100, Math.max(0, Math.round(overallTrust * 100)));']);

    // Scores are written "NN out of 100", never with a per cent sign
    // (decision 6 Dec 2026). Bar widths and "% similar" match figures are
    // not scores and stay as they are.
    const perCent = files.flatMap((f) =>
      readFileSync(f, 'utf8')
        .split('\n')
        .filter((line) => /(scorePercent\([^)]*\)|\*\s*100\)(\.toFixed\(\d\))?)\}%/.test(line))
        .filter((line) => !/width:|% similar/.test(line))
        .map((line) => `${f.replace(root, '')}: ${line.trim()}`),
    );
    expect(perCent).toEqual([]);
  });
});
