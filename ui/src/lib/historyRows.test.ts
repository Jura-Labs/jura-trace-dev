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
  matchChecks,
  openResultLogId,
  parseTime,
  plainPath,
  unsentSearches,
  type HistoryContext,
  type HistoryRow,
} from './historyRows';
import { scorePercent } from './evidenceRows';
import type { AuditLogEntry, VerificationSummary } from './types';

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
    const unsent = unsentSearches([notSent, search]);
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

describe('matchChecks', () => {
  it('reads both stored time formats the same way', () => {
    expect(parseTime('2026-12-01T10:00:00.500Z')).toBe(parseTime('2026-12-01T10:00:00.500999+00:00'));
    expect(parseTime('2026-12-01T10:00:00Z')).toBe(Date.UTC(2026, 11, 1, 10, 0, 0));
    expect(parseTime(undefined)).toBeNaN();
  });

  it('pairs each check with the result written just before it, each result once', () => {
    const e1 = entry('verify', { targetId: '/p/a.jpg', createdAt: '2026-12-01T10:00:00.500Z' });
    const e2 = entry('verify', { targetId: '/p/b.jpg', createdAt: '2026-12-01T10:00:00.900Z' });
    const other = entry('import', { createdAt: '2026-12-01T10:00:00.500Z' });
    const c1 = check({ fileName: 'a.jpg', createdAt: '2026-12-01T10:00:00.498000+00:00' });
    const c2 = check({ fileName: 'b.jpg', createdAt: '2026-12-01T10:00:00.899000+00:00' });
    const m = matchChecks([e2, e1, other], [c2, c1]);
    expect(m[e1.logId]).toBe(c1);
    expect(m[e2.logId]).toBe(c2);
    expect(Object.keys(m)).toHaveLength(2);
  });

  it('the same file checked twice in a row keeps its two results apart', () => {
    const e1 = entry('verify', { targetId: '/p/a.jpg', createdAt: '2026-12-01T10:00:01.000Z' });
    const e2 = entry('verify', { targetId: '/p/a.jpg', createdAt: '2026-12-01T10:00:02.000Z' });
    const c1 = check({ fileName: 'a.jpg', overallTrust: 0.3, createdAt: '2026-12-01T10:00:00.990000+00:00' });
    const c2 = check({ fileName: 'a.jpg', overallTrust: 0.8, createdAt: '2026-12-01T10:00:01.990000+00:00' });
    const m = matchChecks([e2, e1], [c2, c1]);
    expect(m[e1.logId].overallTrust).toBe(0.3);
    expect(m[e2.logId].overallTrust).toBe(0.8);
  });

  it('a name is a tie-break, not a requirement', () => {
    const e = entry('verify', { targetId: '/tmp/download.bin' });
    const c = check({ sourceType: 'url', fileName: 'poster.png' });
    expect(matchChecks([e], [c])[e.logId]).toBe(c);
    const a = entry('verify', { targetId: '/p/a.jpg', createdAt: '2026-12-01T10:00:00.500Z' });
    const near = check({ fileName: 'zzz.jpg', createdAt: '2026-12-01T10:00:00.490000+00:00' });
    const named = check({ fileName: 'a.jpg', createdAt: '2026-12-01T10:00:00.300000+00:00' });
    expect(matchChecks([a], [near, named])[a.logId]).toBe(named);
  });

  it('a result further away than two seconds is not used', () => {
    const e = entry('verify', { targetId: '/p/a.jpg', createdAt: '2026-12-01T10:00:05.000Z' });
    expect(matchChecks([e], [check({ fileName: 'a.jpg', createdAt: '2026-12-01T10:00:00.000000+00:00' })])).toEqual({});
  });
});

describe('unsentSearches', () => {
  it('cancels the next older search of the same image, and no other', () => {
    const older = entry('ris_search', { targetId: SHA_A });
    const cancelled = entry('ris_search', { targetId: SHA_A });
    const notSent = entry('ris_search_not_sent', { targetId: SHA_A });
    const otherImage = entry('ris_search', { targetId: SHA_B });
    const later = entry('ris_search', { targetId: SHA_A });
    const unsent = unsentSearches([later, otherImage, notSent, cancelled, older]);
    expect([...unsent]).toEqual([String(cancelled.logId)]);
  });
});

describe('openResultLogId', () => {
  const e = () => entry('verify', { targetType: 'file', targetId: '/p/a.jpg' });

  it('the newest check of the open file, when score and band agree', () => {
    const newest = e();
    const older = e();
    const matched = { [newest.logId]: check(), [older.logId]: check() };
    const open = { filePath: '/p/a.jpg', overallTrust: 0.5501, band: 'uncertain' as const };
    expect(openResultLogId([newest, older], matched, open)).toBe(String(newest.logId));
  });

  it('the record keeps the resolved path; the Check page keeps the one that was picked', () => {
    const open = (filePath: string) => ({ filePath, overallTrust: 0.55, band: 'uncertain' as const });
    const win = entry('verify', { targetType: 'file', targetId: '\\\\?\\C:\\Users\\sam\\a.jpg' });
    expect(openResultLogId([win], { [win.logId]: check() }, open('C:\\Users\\sam\\a.jpg'))).toBe(String(win.logId));
    const mac = entry('verify', { targetType: 'file', targetId: '/private/tmp/shots/a.jpg' });
    expect(openResultLogId([mac], { [mac.logId]: check() }, open('/tmp/shots/a.jpg'))).toBe(String(mac.logId));
    expect(plainPath('\\\\?\\UNC\\server\\share\\a.jpg')).toBe('\\\\server\\share\\a.jpg');
    expect(plainPath('/private/notes/a.jpg')).toBe('/private/notes/a.jpg');
    const row = describeEntry(win, ctx());
    expect(row.summary).toBe('Checked a.jpg');
    expect(row.details).toEqual([{ label: 'File location', value: 'C:\\Users\\sam\\a.jpg' }]);
  });

  it('nothing when the stored result differs, the file differs or nothing is open', () => {
    const row = e();
    const matched = { [row.logId]: check() };
    expect(openResultLogId([row], matched, { filePath: '/p/a.jpg', overallTrust: 0.9, band: 'uncertain' })).toBeNull();
    expect(openResultLogId([row], matched, { filePath: '/p/a.jpg', overallTrust: 0.55, band: 'trusted' })).toBeNull();
    expect(openResultLogId([row], matched, { filePath: '/p/b.jpg', overallTrust: 0.55, band: 'uncertain' })).toBeNull();
    expect(openResultLogId([row], matched, { filePath: null, overallTrust: 0.55, band: 'uncertain' })).toBeNull();
    expect(openResultLogId([row], {}, { filePath: '/p/a.jpg', overallTrust: 0.55, band: 'uncertain' })).toBeNull();
    expect(openResultLogId([row], matched, null)).toBeNull();
  });
});
