// SPDX-License-Identifier: AGPL-3.0-or-later
// v1.3.0 W48-17: keyless local API access, outside Tauri.

import { describe, it, expect } from 'vitest';
import { getApiKeylessLocal, setApiKeylessLocal } from './api';

describe('getApiKeylessLocal outside Tauri', () => {
  it('reads as off', async () => {
    expect(await getApiKeylessLocal()).toBe(false);
  });
});

describe('setApiKeylessLocal outside Tauri', () => {
  it('fails rather than pretending the setting changed', async () => {
    await expect(setApiKeylessLocal(true)).rejects.toThrow();
  });
});
