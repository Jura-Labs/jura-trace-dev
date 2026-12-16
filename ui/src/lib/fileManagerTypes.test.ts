// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * The file manager entries (W48-17, v1.3.1) name the image types three
 * times outside this app: the macOS and Linux Tauri config overrides
 * (`bundle.fileAssociations`) and the Windows NSIS hooks. They must offer
 * exactly the image types the Check page accepts, and never PDF, video or
 * audio, which are read for Content Credentials only.
 *
 * The Windows config must carry no `fileAssociations`: Tauri's NSIS
 * template writes the extension's default value, which would make Jura
 * Trace the default opener for every JPEG.
 */
import { existsSync, readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';
import { SUPPORTED_EXTENSIONS } from './supportedFormats';

const tauriDir = resolve(__dirname, '../../../src-tauri');
const NOT_IMAGES = new Set(['pdf', 'mp4', 'mov', 'm4a']);
const IMAGE_TYPES = SUPPORTED_EXTENSIONS.filter((e) => !NOT_IMAGES.has(e)).sort();

type Association = { ext: string[]; role?: string; rank?: string; mimeType?: string };

function associations(file: string): Association[] {
  const conf = JSON.parse(readFileSync(resolve(tauriDir, file), 'utf8'));
  return conf.bundle?.fileAssociations ?? [];
}

describe('file manager entries offer the image types the Check page accepts', () => {
  for (const file of ['tauri.macos.conf.json', 'tauri.linux.conf.json']) {
    it(`${file} lists every image type once, as Viewer with rank Alternate`, () => {
      const list = associations(file);
      expect(list.flatMap((a) => a.ext).sort()).toEqual(IMAGE_TYPES);
      for (const a of list) {
        expect(a.role).toBe('Viewer');
        expect(a.rank).toBe('Alternate');
        expect(a.mimeType).toMatch(/^image\//);
      }
    });
  }

  it('the base config and any Windows config carry no fileAssociations', () => {
    expect(associations('tauri.conf.json')).toEqual([]);
    if (existsSync(resolve(tauriDir, 'tauri.windows.conf.json'))) {
      expect(associations('tauri.windows.conf.json')).toEqual([]);
    }
  });

  it('the NSIS hooks add the verb for exactly the image types', () => {
    const nsi = readFileSync(resolve(tauriDir, 'installer-hooks.nsi'), 'utf8');
    const listed = [...nsi.matchAll(/!insertmacro \$\{MACRO\} "([a-z0-9]+)"/g)].map((m) => m[1]).sort();
    expect(listed).toEqual(IMAGE_TYPES);
  });

  it('the NSIS hooks never write the default value of a .ext key', () => {
    const nsi = readFileSync(resolve(tauriDir, 'installer-hooks.nsi'), 'utf8');
    const writes = nsi.split('\n').filter((l) => /^\s*WriteRegStr\b/.test(l));
    expect(writes.length).toBeGreaterThan(0);
    for (const line of writes) {
      expect(line).toContain('${JURA_SFA}');
      expect(line).toContain('\\shell\\${JURA_CHECK_VERB}');
    }
  });
});
