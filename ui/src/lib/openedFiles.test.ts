// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * Files opened with Jura Trace from the desktop (v1.3.1, W48-17 WS-09a):
 * what the Check page does with what Rust queued.
 *
 * Run with: cd ui && npm test
 */
import { beforeEach, describe, expect, it } from 'vitest';
import { get } from 'svelte/store';
import {
  MAX_OPENED_FILES,
  addToInbox,
  drainInbox,
  mergeOpened,
  openedFilesInbox,
  planOpenedFiles,
  refusalMessage,
  takeOpenedFiles,
  waitingMessage,
  fileCount,
  type OpenedFiles,
} from './openedFiles';
import { SUPPORTED_FORMATS_LABEL } from './supportedFormats';

const opened = (paths: string[], refused: OpenedFiles['refused'] = []): OpenedFiles => ({ paths, refused });

describe('planOpenedFiles: one file on an idle page is checked straight away', () => {
  it('checks a single supported file as a single result', () => {
    const plan = planOpenedFiles(opened(['/Users/a/My Photos/beach day.jpg']), false);
    expect(plan.single).toEqual({ filePath: '/Users/a/My Photos/beach day.jpg', fileName: 'beach day.jpg' });
    expect(plan.batch).toEqual([]);
    expect(plan.message).toBeNull();
  });

  it('reads Windows paths', () => {
    const plan = planOpenedFiles(opened(['C:\\Users\\a\\Pictures\\scan 01.PNG']), false);
    expect(plan.single?.fileName).toBe('scan 01.PNG');
  });

  it('never starts a single check while another check is running', () => {
    const plan = planOpenedFiles(opened(['/a.jpg']), true);
    expect(plan.single).toBeNull();
    expect(plan.batch).toEqual([{ filePath: '/a.jpg', fileName: 'a.jpg' }]);
  });
});

describe('planOpenedFiles: several files go to the batch list', () => {
  it('keeps twenty files, in order', () => {
    const paths = Array.from({ length: 20 }, (_, i) => `/p/img ${String(i).padStart(2, '0')}.jpg`);
    const plan = planOpenedFiles(opened(paths), false);
    expect(plan.single).toBeNull();
    expect(plan.batch.map((f) => f.filePath)).toEqual(paths);
  });

  it('takes the same file once even if two launches sent it', () => {
    const plan = planOpenedFiles(mergeOpened([opened(['/a.jpg']), opened(['/a.jpg', '/b.png'])]), false);
    expect(plan.batch.map((f) => f.fileName)).toEqual(['a.jpg', 'b.png']);
  });
});

describe('planOpenedFiles: the same type gate as the picker and drag and drop', () => {
  it('refuses an unsupported type with the drop message', () => {
    const plan = planOpenedFiles(opened(['/docs/notes.txt']), false);
    expect(plan.single).toBeNull();
    expect(plan.batch).toEqual([]);
    expect(plan.message).toBe(
      `"notes.txt" is not a format Jura Trace can check. Supported formats are ${SUPPORTED_FORMATS_LABEL}.`,
    );
    expect(plan.messageType).toBe('format');
  });

  it('refuses a DNG, as the picker does', () => {
    expect(planOpenedFiles(opened(['/raw/shot.DNG']), false).single).toBeNull();
  });

  it('checks the supported file and reports the rest', () => {
    const plan = planOpenedFiles(
      opened(['/a.jpg', '/b.exe'], [{ name: 'gone.jpg', reason: 'missing' }]),
      false,
    );
    expect(plan.single?.fileName).toBe('a.jpg');
    expect(plan.message).toContain('"b.exe" is not a format');
    expect(plan.message).toContain('"gone.jpg" could not be found');
    expect(plan.messageType).toBe('general');
  });
});

describe('refusalMessage', () => {
  it('says nothing when nothing was refused', () => {
    expect(refusalMessage([], [])).toBeNull();
  });

  it('names a folder and a missing file', () => {
    expect(refusalMessage([], [{ name: 'Holiday', reason: 'notAFile' }])).toBe(
      '"Holiday" is a folder, not a file. Open the files inside it instead.',
    );
    expect(refusalMessage([], [{ name: 'a.jpg', reason: 'missing' }, { name: 'b.jpg', reason: 'missing' }])).toBe(
      '"a.jpg" and "b.jpg" could not be found. They may have been moved or deleted.',
    );
  });

  it('shortens a long list of names', () => {
    const msg = refusalMessage(['a.txt', 'b.txt', 'c.txt', 'd.txt', 'e.txt'], []);
    expect(msg).toContain('"a.txt", "b.txt" and 3 more are not in a format');
  });

  it('does not repeat a web address back', () => {
    const msg = refusalMessage([], [{ name: 'https://example.org/x?token=abc', reason: 'webAddress' }]);
    expect(msg).toBe('Only files on this computer can be opened this way. Web addresses and links were left out.');
    expect(msg).not.toContain('example.org');
  });

  it('reports files over the limit', () => {
    expect(refusalMessage([], [{ name: '7', reason: 'tooMany' }])).toBe(
      `Jura Trace takes up to ${MAX_OPENED_FILES} files at a time. 7 more were left out.`,
    );
  });

  it('follows the copy rules: no em dash, no banned words', () => {
    const all = refusalMessage(
      ['a.txt', 'b.txt'],
      [
        { name: 'c', reason: 'missing' },
        { name: 'd', reason: 'notAFile' },
        { name: 'e', reason: 'webAddress' },
        { name: '3', reason: 'tooMany' },
      ],
    )!;
    expect(all).not.toMatch(/\u2014/);
    expect(all).not.toMatch(/\b(verify|verified|verification|prove|guarantee|authentic|fake|compliant)\b/i);
  });
});

describe('inbox between the layout and the Check page', () => {
  beforeEach(() => openedFilesInbox.set([]));

  it('hands everything over once', () => {
    addToInbox(opened(['/a.jpg']));
    addToInbox(opened([], []));
    addToInbox(opened(['/b.jpg'], [{ name: 'x', reason: 'missing' }]));
    expect(get(openedFilesInbox)).toHaveLength(2);
    expect(drainInbox()).toEqual(opened(['/a.jpg', '/b.jpg'], [{ name: 'x', reason: 'missing' }]));
    expect(get(openedFilesInbox)).toEqual([]);
    expect(drainInbox()).toEqual(opened([]));
  });

  it('outside the desktop app there is no queue', async () => {
    expect(await takeOpenedFiles()).toEqual(opened([]));
  });
});

describe('waiting while the engine starts or another check runs', () => {
  it('says what will happen, for one file and for several', () => {
    expect(waitingMessage(1, 'engine')).toBe(
      'Jura Trace will check the file you opened when the Analysis Engine has started.',
    );
    expect(waitingMessage(3, 'busy')).toBe(
      'Jura Trace will check the 3 files you opened when the current check has finished.',
    );
  });

  it('counts files, not hand-offs', () => {
    expect(fileCount([opened(['/a.jpg', '/b.jpg']), opened([], [{ name: 'x', reason: 'missing' }]), opened(['/c.jpg'])])).toBe(3);
  });
});
