// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * History rows (W48-17): every recorded action reads as a plain sentence,
 * and nothing stored is printed as stored. All data here is made up.
 */

import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';
import {
  HISTORY_FILTERS,
  UNKNOWN_ACTION_SUMMARY,
  describeEntry,
  filterActions,
  filterEmptyText,
  openResultLogId,
  plainPath,
  contextFor,
  type HistoryContext,
  type HistoryRow,
} from './historyRows';
import { scorePercent } from './evidenceRows';
import type { AuditLogEntry, HistoryEntry, VerificationSummary } from './types';

const SHA_A = 'a'.repeat(64);
const SHA_B = 'b'.repeat(64);

let nextId = 1;
function entry(action: string, over: Partial<AuditLogEntry> = {}): AuditLogEntry {
  return {
    logId: `log-${nextId++}` as unknown as number,
    action,
    targetType: 'asset',
    targetId: 'asset-1',
    createdAt: '2026-12-01T10:00:00.500Z',
    ...over,
  };
}

function check(over: Partial<VerificationSummary> = {}): VerificationSummary {
  return {
    verificationId: `v-${nextId++}`,
    sourceType: 'file',
    contentType: 'image',
    overallTrust: 0.55,
    createdAt: '2026-12-01T10:00:00.499123+00:00',
    fileName: 'harbour.jpg',
    verdictBand: 'uncertain',
    ...over,
  };
}

function ctx(over: Partial<HistoryContext> = {}): HistoryContext {
  return {
    assetNames: { 'asset-1': 'harbour.jpg' },
    assetNamesBySha: { [SHA_A]: 'harbour.jpg' },
    assetsComplete: true,
    checks: {},
    unsent: new Set(),
    openLogId: null,
    ...over,
  };
}

const VERIFY_DETAILS = JSON.stringify({
  mode: 'deep',
  exif_trust: 0.7000000000000001,
  ela_score: 0.0126,
  deepfake_score: 0.0807,
  npr_score: null,
  c2pa_valid: true,
  findings_count: 1,
});

/** Every string a row can put on screen. */
function shown(row: HistoryRow): string {
  return [
    row.summary,
    row.lead,
    row.note ?? '',
    row.link?.label ?? '',
    row.link?.ariaLabel ?? '',
    row.check?.bandLabel ?? '',
    row.check?.scoreText ?? '',
    ...row.details.flatMap((d) => [d.label, d.value]),
  ].join('\n');
}

describe('describeEntry: each known action', () => {
  it('check with a result: score and band in words', () => {
    const e = entry('verify', { targetType: 'file', targetId: '/photos/harbour.jpg', details: VERIFY_DETAILS });
    const row = describeEntry(e, ctx({ checks: { [e.logId]: check() } }));
    expect(row.summary).toBe('Checked harbour.jpg: 55 out of 100, Uncertain');
    expect(row.lead).toBe('Checked harbour.jpg');
    expect(row.check).toEqual({ band: 'uncertain', bandLabel: 'Uncertain', score: 55, scoreText: '55 out of 100' });
    expect(row.details).toEqual([
      { label: 'Check mode', value: 'Deep' },
      { label: 'File location', value: '/photos/harbour.jpg' },
    ]);
    expect(row.link).toBeUndefined();
  });

  it('check: each band has its name', () => {
    const e = entry('verify', { targetType: 'file', targetId: '/p/a.jpg' });
    const band = (b: VerificationSummary['verdictBand'], t: number) =>
      describeEntry(e, ctx({ checks: { [e.logId]: check({ verdictBand: b, overallTrust: t, fileName: 'a.jpg' }) } })).summary;
    expect(band('trusted', 0.9)).toBe('Checked a.jpg: 90 out of 100, High Trust');
    expect(band('untrusted', 0.25)).toBe('Checked a.jpg: 25 out of 100, Low Trust');
    expect(band('inconclusive', 0.5)).toBe('Checked a.jpg: 50 out of 100, Inconclusive');
  });

  it('a stored score outside 0 to 1 never shows below 0 or above 100', () => {
    const e = entry('verify', { targetType: 'file', targetId: '/p/a.png' });
    const row = (t: number, band: VerificationSummary['verdictBand']) =>
      describeEntry(e, ctx({ checks: { [e.logId]: check({ overallTrust: t, verdictBand: band, fileName: 'a.png' }) } }));
    const low = row(-0.0364, 'untrusted');
    expect(low.summary).toBe('Checked a.png: 0 out of 100, Low Trust');
    expect(low.check).toEqual({ band: 'untrusted', bandLabel: 'Low Trust', score: 0, scoreText: '0 out of 100' });
    expect(row(1.02, 'trusted').summary).toBe('Checked a.png: 100 out of 100, High Trust');
    for (const t of [-5, -0.0364, -0.004, 0, 0.004, 0.555, 1, 1.5, NaN]) {
      const r = row(t, 'untrusted');
      expect(r.check?.score, String(t)).toBeGreaterThanOrEqual(0);
      expect(r.check?.score, String(t)).toBeLessThanOrEqual(100);
      expect(r.summary, String(t)).not.toMatch(/-\d|NaN/);
    }
    // In range, the rounding is the Check page's: Math.round of the score times 100.
    for (const t of [0.004, 0.005, 0.25, 0.545, 0.555, 0.67188, 0.995]) {
      expect(scorePercent(t)).toBe(Math.round(t * 100));
    }
  });

  it('check from before bands were kept: the score alone, no band worked out', () => {
    const e = entry('verify', { targetType: 'file', targetId: '/p/a.jpg' });
    const row = describeEntry(e, ctx({ checks: { [e.logId]: check({ verdictBand: undefined, overallTrust: 0.91 }) } }));
    expect(row.summary).toBe('Checked harbour.jpg: 91 out of 100');
    expect(row.check?.bandLabel).toBeNull();
  });

  it('check of a PDF: the band, no score', () => {
    const e = entry('verify', { targetType: 'file', targetId: '/p/report.pdf' });
    const row = describeEntry(
      e,
      ctx({ checks: { [e.logId]: check({ contentType: 'document', fileName: 'report.pdf' }) } }),
    );
    expect(row.summary).toBe('Checked report.pdf: Uncertain');
    expect(row.check?.score).toBeNull();
  });

  it('check of a video or audio file: the band, no score (Content Credentials only)', () => {
    for (const [contentType, fileName] of [['video', 'clip.mp4'], ['audio', 'note.m4a']] as const) {
      const e = entry('verify', { targetType: 'file', targetId: `/p/${fileName}` });
      const row = describeEntry(e, ctx({ checks: { [e.logId]: check({ contentType, fileName }) } }));
      expect(row.summary).toBe(`Checked ${fileName}: Uncertain`);
      expect(row.check?.score).toBeNull();
    }
  });

  it('check of a web address: says so, and keeps the temporary path out', () => {
    const e = entry('verify', { targetType: 'file', targetId: '/tmp/jura-dl-123/download.bin' });
    const row = describeEntry(e, ctx({ checks: { [e.logId]: check({ sourceType: 'url', fileName: 'poster.png' }) } }));
    expect(row.summary).toBe('Checked poster.png from a web address: 55 out of 100, Uncertain');
    expect(shown(row)).not.toContain('/tmp/');
  });

  it('check with no stored result: the name alone', () => {
    const e = entry('verify', { targetType: 'file', targetId: 'C:\\Users\\sam\\Pictures\\cat.png', details: VERIFY_DETAILS });
    const row = describeEntry(e, ctx());
    expect(row.summary).toBe('Checked cat.png');
    expect(row.check).toBeUndefined();
  });

  it('check through the API with nothing kept', () => {
    const e = entry('verify', {
      targetType: 'file',
      targetId: 'a file through the API (not kept: record=none)',
      details: '{"mode":"quick","record":"none"}',
    });
    const row = describeEntry(e, ctx());
    expect(row.summary).toBe('Checked a file through the API. The result was not kept.');
    expect(row.details).toEqual([{ label: 'Check mode', value: 'Quick' }]);
  });

  it('the open result gets a link to the Check page', () => {
    const e = entry('verify', { targetType: 'file', targetId: '/photos/harbour.jpg' });
    const row = describeEntry(e, ctx({ checks: { [e.logId]: check() }, openLogId: String(e.logId) }));
    expect(row.link).toEqual({ href: '/verify', label: 'Open result', ariaLabel: 'Open result for harbour.jpg' });
  });

  it('import', () => {
    const e = entry('import', { details: '{"mime":"image/jpeg","size":4158975}' });
    const row = describeEntry(e, ctx());
    expect(row.summary).toBe('Added harbour.jpg to your library');
    expect(row.details).toEqual([
      { label: 'File type', value: 'image/jpeg' },
      { label: 'Size', value: '4.0 MB' },
    ]);
  });

  it('import of a file since removed says so, and not before the library has loaded', () => {
    const e = entry('import', { targetId: '0b6f1c1e-1111-2222-3333-444455556666' });
    expect(describeEntry(e, ctx()).summary).toBe('Added a file that is no longer in your library');
    expect(describeEntry(e, ctx({ assetsComplete: false })).summary).toBe('Added a file to your library');
  });

  it('fingerprint', () => {
    const e = entry('fingerprint', { details: '{"count":3}' });
    const row = describeEntry(e, ctx());
    expect(row.summary).toBe('Made a fingerprint of harbour.jpg');
    expect(row.details).toEqual([]);
  });

  it('sign: names the creator and links to the file in Protect', () => {
    const e = entry('sign', { details: '{"creator":"Sam Lee","output":"/out/harbour_c2pa.jpg"}' });
    const row = describeEntry(e, ctx());
    expect(row.summary).toBe('Signed harbour.jpg as Sam Lee');
    expect(row.link).toEqual({
      href: '/protect?asset=asset-1',
      label: 'Show in Protect',
      ariaLabel: 'Show in Protect: harbour.jpg',
    });
    expect(row.note).toBeUndefined();
    expect(row.details).toEqual([{ label: 'Copy saved as', value: '/out/harbour_c2pa.jpg' }]);
  });

  it('sign of a file since removed: the saved name, a note, no link', () => {
    const e = entry('sign', {
      targetId: '0b6f1c1e-1111-2222-3333-444455556666',
      details: '{"creator":"Sam Lee","output":"/out/harbour_c2pa.jpg"}',
    });
    const row = describeEntry(e, ctx());
    expect(row.summary).toBe('Signed harbour_c2pa.jpg as Sam Lee');
    expect(row.note).toBe('This file is no longer in your Protect library.');
    expect(row.link).toBeUndefined();
    const loading = describeEntry(e, ctx({ assetsComplete: false }));
    expect(loading.note).toBeUndefined();
  });

  it('sign details that are not valid JSON are still read (unescaped path, quote in a name)', () => {
    const e = entry('sign', {
      details: '{"creator":"Sam "the lens" Lee","output":"C:\\Users\\sam\\Pictures\\harbour_c2pa.jpg"}',
    });
    expect(() => JSON.parse(e.details ?? '')).toThrow();
    const row = describeEntry(e, ctx({ assetNames: {} }));
    expect(row.summary).toBe('Signed harbour_c2pa.jpg as Sam "the lens" Lee');
    expect(row.details[0].value).toBe('C:\\Users\\sam\\Pictures\\harbour_c2pa.jpg');
  });

  it('sign with no readable details', () => {
    expect(describeEntry(entry('sign', { details: 'garbled' }), ctx()).summary).toBe('Signed harbour.jpg');
  });

  it('watermark: never the mark ID', () => {
    const e = entry('watermark', { details: '{"output":"/out/harbour_wm.png","markId":"MARK-12345"}' });
    const row = describeEntry(e, ctx());
    expect(row.summary).toBe('Added a watermark to harbour.jpg');
    expect(shown(row)).not.toContain('MARK-12345');
    expect(row.link?.href).toBe('/protect?asset=asset-1');
  });

  it('delete and clear library', () => {
    expect(describeEntry(entry('delete', { targetId: 'gone-id' }), ctx()).summary).toBe(
      'Removed a file from your library',
    );
    const cleared = (n: number) =>
      describeEntry(
        entry('clear_library', { targetType: 'database', targetId: 'all', details: `{"assets_deleted":${n}}` }),
        ctx(),
      ).summary;
    expect(cleared(12)).toBe('Cleared your library (12 files removed)');
    expect(cleared(1)).toBe('Cleared your library (1 file removed)');
  });

  it('report of a wrong result', () => {
    const e = entry('false_positive', {
      targetType: 'verification',
      targetId: '3fa0bbe1-0000-0000-0000-000000000000',
      details: '{"reason_code":"modern_codec","mime_type":"image","deepfake_score":null,"deepfake_verdict":null}',
    });
    const row = describeEntry(e, ctx());
    expect(row.summary).toBe('Reported a wrong result');
    expect(row.details).toEqual([
      { label: 'Reason', value: 'Modern codec (AVIF/WebP)' },
      { label: 'File type', value: 'Image' },
    ]);
  });

  it('reverse image search: names the file when it is in the library', () => {
    const e = entry('ris_search', {
      targetType: 'image_sha256',
      targetId: SHA_A,
      details: JSON.stringify({ provider: 'google_vision', sizeBytes: 4323261, sentSha256: SHA_B, metadataRemoved: true }),
    });
    const row = describeEntry(e, ctx());
    expect(row.summary).toBe('Searched Google for copies of harbour.jpg (location and camera details removed)');
    expect(row.details).toEqual([
      { label: 'Sent to', value: 'Google Cloud Vision' },
      { label: 'Size sent', value: '4.1 MB' },
    ]);
  });

  it('reverse image search: no claim about removed details unless the record says so', () => {
    const e = entry('ris_search', {
      targetType: 'image_sha256',
      targetId: SHA_B,
      details: JSON.stringify({ provider: 'google_vision', sizeBytes: 1000, sentSha256: SHA_B, metadataRemoved: false }),
    });
    expect(describeEntry(e, ctx()).summary).toBe('Searched Google for copies of an image');
  });

  it('a search that was never sent does not read as a search', () => {
    const search = entry('ris_search', { targetType: 'image_sha256', targetId: SHA_A, details: '{"metadataRemoved":true}' });
    const notSent = entry('ris_search_not_sent', { targetType: 'image_sha256', targetId: SHA_A, details: '{"reason":"x"}' });
    const unsent = new Set([String(search.logId)]);
    const row = describeEntry(search, ctx({ unsent }));
    expect(row.summary).toBe('Started a Google search for copies of harbour.jpg');
    expect(row.note).toBe('It could not connect, so the image was not sent.');
    expect(row.summary).not.toMatch(/^Searched/);
    expect(describeEntry(notSent, ctx()).summary).toBe(
      'A Google search for copies of harbour.jpg could not connect. The image was not sent.',
    );
  });

  it('search key saved and removed', () => {
    const key = (a: string) =>
      describeEntry(entry(a, { targetType: 'ris_provider', targetId: 'google_vision' }), ctx()).summary;
    expect(key('ris_key_set')).toBe('Saved your Google Cloud Vision key');
    expect(key('ris_key_removed')).toBe('Removed your Google Cloud Vision key');
  });

  it('Examination Record: the name when known, labelled hashes in the details', () => {
    const details = JSON.stringify({ recordSha256: SHA_B, certificateSha256: '8C:38:03', formatVersion: 1 });
    const known = describeEntry(entry('verification_record_exported', { targetType: 'file', targetId: SHA_A, details }), ctx());
    expect(known.summary).toBe('Saved an Examination Record for harbour.jpg');
    expect(known.details).toEqual([
      { label: 'File SHA-256', value: SHA_A },
      { label: 'Record SHA-256', value: SHA_B },
    ]);
    const unknown = describeEntry(
      entry('verification_record_exported', { targetType: 'file', targetId: SHA_B, details }),
      ctx(),
    );
    expect(unknown.summary).toBe('Saved an Examination Record');
  });

  it('backup restored: the plain-text details and the path stay out', () => {
    const e = entry('backup_restored', {
      targetType: 'database',
      targetId: '/backups/jura_trace-2026-11-30.db',
      details: 'schema_v10 -> v11',
    });
    const row = describeEntry(e, ctx());
    expect(row.summary).toBe('Restored your data from a backup');
    expect(shown(row)).not.toContain('schema');
  });
});

describe('describeEntry: nothing stored is printed as stored', () => {
  const ACTIONS = [
    'verify',
    'import',
    'fingerprint',
    'sign',
    'watermark',
    'delete',
    'clear_library',
    'false_positive',
    'ris_search',
    'ris_search_not_sent',
    'ris_key_set',
    'ris_key_removed',
    'verification_record_exported',
    'backup_restored',
  ];

  it('every action a filter names, and every action Rust writes, has a sentence', () => {
    for (const action of new Set([...ACTIONS, ...HISTORY_FILTERS.flatMap((f) => f.actions)])) {
      const row = describeEntry(entry(action), ctx());
      expect(row.summary, action).not.toBe(UNKNOWN_ACTION_SUMMARY);
    }
    // The Rust side is the source of the list: a new action there needs a
    // sentence here.
    const root = resolve(__dirname, '../../../src-tauri/src');
    const rust = ['lib.rs', 'db.rs', 'watermark.rs', 'ris.rs', 'verify/pipeline.rs']
      .map((f) => readFileSync(resolve(root, f), 'utf8').split('#[cfg(test)]')[0])
      .join('\n');
    const written = new Set<string>();
    for (const m of rust.matchAll(/(?:log_action|append_audit)\(\s*(?:&\w+,\s*)?"([a-z_]+)"/g)) written.add(m[1]);
    for (const m of rust.matchAll(/ris_audit_key_change\([^,]+,\s*"([a-z_]+)"/g)) written.add(m[1]);
    expect(written.size).toBeGreaterThanOrEqual(10);
    for (const action of written) expect(ACTIONS, action).toContain(action);
  });

  it('no row shows JSON, an internal action name or a raw ID', () => {
    const uuid = '0b6f1c1e-1111-2222-3333-444455556666';
    const details = '{"mode":"deep","exif_trust":0.7000000000000001,"sentSha256":"x","some_key":[1,2]}';
    for (const action of [...ACTIONS, 'some_future_action', '']) {
      for (const complete of [true, false]) {
        const row = describeEntry(
          entry(action, { targetId: uuid, details }),
          ctx({ assetNames: {}, assetNamesBySha: {}, assetsComplete: complete }),
        );
        const text = shown(row);
        expect(text, action).not.toMatch(/[{}[\]]/);
        expect(text, action).not.toContain(uuid);
        expect(text, action).not.toContain('0.7000000000000001');
        expect(text, action).not.toMatch(/[a-z]+_[a-z]+/);
      }
    }
  });

  it('an unknown action gets a neutral sentence and no details', () => {
    const row = describeEntry(
      entry('quantum_resync', { targetId: 'internal-thing-42', details: '{"secret_field":"value"}' }),
      ctx(),
    );
    expect(row.summary).toBe(UNKNOWN_ACTION_SUMMARY);
    expect(row.details).toEqual([]);
    expect(row.link).toBeUndefined();
    expect(shown(row)).not.toMatch(/quantum|internal-thing|secret|value"/);
  });

  it('details that are not an object are ignored', () => {
    for (const details of ['[1,2,3]', '"text"', 'null', '42', '{broken']) {
      const row = describeEntry(entry('import', { details }), ctx());
      expect(row.summary).toBe('Added harbour.jpg to your library');
      expect(row.details).toEqual([]);
    }
  });

  it('user-facing sentences keep to the house wording', () => {
    const banned = /\b(verif\w*|prove\w*|guarantee\w*|authentic\w*|fake\w*|compliant|only|first)\b|—/i;
    for (const action of [...ACTIONS, 'unknown']) {
      const row = describeEntry(entry(action, { details: '{"metadataRemoved":true,"record":"x"}' }), ctx());
      expect(`${row.summary} ${row.note ?? ''} ${row.link?.label ?? ''}`, action).not.toMatch(banned);
    }
    for (const f of HISTORY_FILTERS) expect(`${f.label} ${f.empty}`).not.toMatch(banned);
  });
});

describe('filters', () => {
  it('each chip has a natural empty sentence', () => {
    expect(filterEmptyText('all')).toBe('No activity recorded yet.');
    expect(filterEmptyText('check')).toBe('No checks recorded yet.');
    expect(filterEmptyText('search')).toBe('No reverse image searches recorded yet.');
    expect(filterEmptyText('export')).toBe('No Examination Records saved yet.');
    for (const f of HISTORY_FILTERS) expect(f.empty).not.toMatch(/_| verify | activity recorded\.$/);
  });

  it('All sends no filter; a group sends its actions', () => {
    expect(filterActions('all')).toBeUndefined();
    expect(filterActions('nonsense')).toBeUndefined();
    expect(filterActions('check')).toBe('verify,false_positive');
    expect(filterActions('search')).toBe('ris_search,ris_search_not_sent,ris_key_set,ris_key_removed');
  });

  it('no action sits under two chips', () => {
    const all = HISTORY_FILTERS.flatMap((f) => f.actions);
    expect(new Set(all).size).toBe(all.length);
  });
});

describe('contextFor: what a page of entries says about itself', () => {
  function row(action: string, over: Partial<HistoryEntry> = {}): HistoryEntry {
    return { ...entry(action), ...over };
  }

  it('a check carries its result, so the row shows band and score', () => {
    const e = row('verify', {
      targetType: 'file',
      targetId: '/tmp/dl/download.bin',
      fileName: 'poster.png',
      verificationId: 'v1',
      verdictBand: 'uncertain',
      overallTrust: 0.55,
      contentType: 'image',
      sourceType: 'url',
    });
    const r = describeEntry(e, contextFor([e], null));
    expect(r.summary).toBe('Checked poster.png from a web address: 55 out of 100, Uncertain');
  });

  it('a check with no stored result shows its name alone', () => {
    const e = row('verify', { targetType: 'file', targetId: '/p/old.jpg', fileName: 'old.jpg' });
    const r = describeEntry(e, contextFor([e], null));
    expect(r.summary).toBe('Checked old.jpg');
    expect(r.check).toBeUndefined();
  });

  it('library files: named and linked when there, said to be gone when not', () => {
    const here = row('sign', { targetId: 'a1', fileName: 'harbour.jpg', inLibrary: true });
    const gone = row('sign', { targetId: 'a2', fileName: null, inLibrary: false, details: '{"creator":"Sam Lee","output":"/out/old-signed.jpg"}' });
    const context = contextFor([here, gone], null);
    expect(describeEntry(here, context).link?.href).toBe('/protect?asset=a1');
    const r = describeEntry(gone, context);
    expect(r.summary).toBe('Signed old-signed.jpg as Sam Lee');
    expect(r.note).toBe('This file is no longer in your Protect library.');
    expect(r.link).toBeUndefined();
  });

  it('a search or an Examination Record is named when the database could name it', () => {
    const search = row('ris_search', { targetType: 'image_sha256', targetId: SHA_B, fileName: 'harbour.jpg' });
    const record = row('verification_record_exported', { targetType: 'file', targetId: SHA_B.toUpperCase(), fileName: 'harbour.jpg' });
    const nameless = row('ris_search', { targetType: 'image_sha256', targetId: SHA_A, fileName: null });
    const context = contextFor([search, record, nameless], null);
    expect(describeEntry(search, context).summary).toBe('Searched Google for copies of harbour.jpg');
    expect(describeEntry(record, context).summary).toBe('Saved an Examination Record for harbour.jpg');
    expect(describeEntry(nameless, context).summary).toBe('Searched Google for copies of an image');
  });

  it('a search the database marks as not sent does not read as a search', () => {
    const e = row('ris_search', { targetType: 'image_sha256', targetId: SHA_A, notSent: true });
    const r = describeEntry(e, contextFor([e], null));
    expect(r.summary).toBe('Started a Google search for copies of an image');
    expect(r.note).toBe('It could not connect, so the image was not sent.');
  });
});

describe('openResultLogId', () => {
  const checked = (over: Partial<HistoryEntry> = {}): HistoryEntry => ({
    ...entry('verify', { targetType: 'file', targetId: '/p/a.jpg' }),
    fileName: 'a.jpg',
    verificationId: 'v',
    verdictBand: 'uncertain',
    overallTrust: 0.55,
    latestCheckOfFile: true,
    ...over,
  });
  const open = (filePath: string | null, overallTrust = 0.55, band: 'uncertain' | 'trusted' = 'uncertain') => ({
    filePath,
    overallTrust,
    band,
  });

  it('the latest check of the open file, when score and band agree', () => {
    const older = checked({ latestCheckOfFile: false });
    const latest = checked();
    expect(openResultLogId([older, latest], open('/p/a.jpg', 0.5501))).toBe(String(latest.logId));
    expect(describeEntry(latest, contextFor([older, latest], open('/p/a.jpg'))).link?.label).toBe('Open result');
    expect(describeEntry(older, contextFor([older, latest], open('/p/a.jpg'))).link).toBeUndefined();
  });

  it('an older check on its own page is not offered: the database says it is not the latest', () => {
    expect(openResultLogId([checked({ latestCheckOfFile: false })], open('/p/a.jpg'))).toBeNull();
  });

  it('the record keeps the resolved path; the Check page keeps the one that was picked', () => {
    const win = checked({ targetId: '\\\\?\\C:\\Users\\sam\\a.jpg' });
    expect(openResultLogId([win], open('C:\\Users\\sam\\a.jpg'))).toBe(String(win.logId));
    const mac = checked({ targetId: '/private/tmp/shots/a.jpg' });
    expect(openResultLogId([mac], open('/tmp/shots/a.jpg'))).toBe(String(mac.logId));
    expect(plainPath('\\\\?\\UNC\\server\\share\\a.jpg')).toBe('\\\\server\\share\\a.jpg');
    expect(plainPath('/private/notes/a.jpg')).toBe('/private/notes/a.jpg');
    const r = describeEntry(win, ctx());
    expect(r.details).toEqual([{ label: 'File location', value: 'C:\\Users\\sam\\a.jpg' }]);
  });

  it('nothing when the stored result differs, the file differs or nothing is open', () => {
    const e = checked();
    expect(openResultLogId([e], open('/p/a.jpg', 0.9))).toBeNull();
    expect(openResultLogId([e], open('/p/a.jpg', 0.55, 'trusted'))).toBeNull();
    expect(openResultLogId([e], open('/p/b.jpg'))).toBeNull();
    expect(openResultLogId([e], open(null))).toBeNull();
    expect(openResultLogId([checked({ verificationId: null, overallTrust: null })], open('/p/a.jpg'))).toBeNull();
    expect(openResultLogId([e], null)).toBeNull();
  });
});
