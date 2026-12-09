// SPDX-License-Identifier: AGPL-3.0-or-later

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, render } from '@testing-library/svelte';
import WhatsNewDialog from './components/WhatsNewDialog.svelte';
import {
  USER_GROUP_INVITATION,
  USER_GROUP_LINK_LABEL,
  USER_GROUP_URL,
  WHATS_NEW_CLOSE_LABEL,
  WHATS_NEW_HEADING,
  WHATS_NEW_RELEASE,
  WHATS_NEW_SEEN_KEY,
  isAtLeastRelease,
  markWhatsNewSeen,
  openUserGroupPage,
  shouldShowWhatsNew,
  type FlagStorage,
} from './userGroup';

function memoryStorage(): FlagStorage & { data: Map<string, string> } {
  const data = new Map<string, string>();
  return {
    data,
    getItem: (k) => data.get(k) ?? null,
    setItem: (k, v) => {
      data.set(k, v);
    },
  };
}

const throwingStorage: FlagStorage = {
  getItem: () => {
    throw new Error('denied');
  },
  setItem: () => {
    throw new Error('denied');
  },
};

describe('USER_GROUP_URL', () => {
  it('is a plain https address on juralabs.org with no query string or fragment', () => {
    const url = new URL(USER_GROUP_URL);
    expect(url.protocol).toBe('https:');
    expect(url.host).toBe('juralabs.org');
    expect(url.pathname).toBe('/jura-trace/users');
    expect(url.search).toBe('');
    expect(url.hash).toBe('');
    expect(USER_GROUP_URL).not.toMatch(/[?#]/);
  });
});

describe('invitation copy', () => {
  const all = [
    WHATS_NEW_HEADING,
    USER_GROUP_INVITATION,
    USER_GROUP_LINK_LABEL,
    WHATS_NEW_CLOSE_LABEL,
  ].join(' ');

  it('is the approved line, word for word', () => {
    expect(USER_GROUP_INVITATION).toBe(
      'We are looking for organisations to try Jura Trace in their work. Join the user group and tell us what it needs.',
    );
  });

  it('follows the house style', () => {
    expect(all).not.toMatch(/[—–]/);
    expect(all).not.toContain('!');
    expect(all).not.toMatch(/organization/i);
    expect(all).not.toMatch(/seamless|powerful|robust|empower|unlock|journey|excited/i);
    expect(all).not.toMatch(/\b(verif|prove|guarantee)/i);
  });
});

describe('isAtLeastRelease', () => {
  it.each([
    ['1.3.0', true],
    ['1.3.0-rc.1', true],
    ['1.4.2', true],
    ['2.0.0', true],
    ['1.2.0', false],
    ['1.0.0', false],
    ['0.1.0-dev', false],
    ['', false],
    [null, false],
    ['garbage', false],
  ])('%s -> %s', (version, expected) => {
    expect(isAtLeastRelease(version)).toBe(expected);
  });
});

describe("What's new screen: shown once", () => {
  it('shows after updating an existing install to 1.3', () => {
    const s = memoryStorage();
    s.setItem('jura-onboarded', 'true');
    expect(shouldShowWhatsNew({ appVersion: '1.3.0', storage: s })).toBe(true);
  });

  it('shows once on the first run of a fresh 1.3 install', () => {
    const s = memoryStorage();
    expect(shouldShowWhatsNew({ appVersion: '1.3.0', storage: s })).toBe(true);
    markWhatsNewSeen(s);
    expect(shouldShowWhatsNew({ appVersion: '1.3.0', storage: s })).toBe(false);
  });

  it('never shows twice, once it has been shown or dismissed', () => {
    const s = memoryStorage();
    const gate = { appVersion: '1.3.0', storage: s };
    expect(shouldShowWhatsNew(gate)).toBe(true);
    markWhatsNewSeen(s);
    expect(shouldShowWhatsNew(gate)).toBe(false);
    // Next launch, and the one after, and a patch release: still hidden.
    expect(shouldShowWhatsNew({ ...gate })).toBe(false);
    expect(shouldShowWhatsNew({ ...gate, appVersion: '1.3.1' })).toBe(false);
    markWhatsNewSeen(s);
    expect(shouldShowWhatsNew(gate)).toBe(false);
  });

  it('stores one local flag and nothing else', () => {
    const s = memoryStorage();
    markWhatsNewSeen(s);
    expect([...s.data.entries()]).toEqual([[WHATS_NEW_SEEN_KEY, WHATS_NEW_RELEASE]]);
  });

  it('does not show before 1.3 or in the browser dev build', () => {
    for (const v of ['1.2.0', '0.1.0-dev']) {
      expect(shouldShowWhatsNew({ appVersion: v, storage: memoryStorage() })).toBe(false);
    }
  });

  it('does not show when storage is unavailable, so it can never nag', () => {
    expect(shouldShowWhatsNew({ appVersion: '1.3.0', storage: throwingStorage })).toBe(false);
    expect(shouldShowWhatsNew({ appVersion: '1.3.0', storage: null })).toBe(false);
    expect(() => markWhatsNewSeen(throwingStorage)).not.toThrow();
    expect(() => markWhatsNewSeen(undefined)).not.toThrow();
  });
});

describe('WhatsNewDialog', () => {
  it('renders the heading and the approved line', () => {
    const { getByRole, getByText } = render(WhatsNewDialog, {
      props: { onClose: vi.fn(), onJoin: vi.fn() },
    });
    expect(getByRole('dialog')).toBeInTheDocument();
    expect(getByRole('heading', { name: WHATS_NEW_HEADING })).toBeInTheDocument();
    expect(getByText(USER_GROUP_INVITATION)).toBeInTheDocument();
  });

  it('Close and Escape dismiss it', async () => {
    const onClose = vi.fn();
    const onJoin = vi.fn();
    const { getByRole } = render(WhatsNewDialog, { props: { onClose, onJoin } });
    await fireEvent.click(getByRole('button', { name: WHATS_NEW_CLOSE_LABEL }));
    expect(onClose).toHaveBeenCalledTimes(1);
    await fireEvent.keyDown(getByRole('dialog'), { key: 'Escape' });
    expect(onClose).toHaveBeenCalledTimes(2);
    expect(onJoin).not.toHaveBeenCalled();
  });

  it('the join button reports a join, not a close', async () => {
    const onClose = vi.fn();
    const onJoin = vi.fn();
    const { getByRole } = render(WhatsNewDialog, { props: { onClose, onJoin } });
    await fireEvent.click(getByRole('button', { name: /Join the user group/ }));
    expect(onJoin).toHaveBeenCalledTimes(1);
    expect(onClose).not.toHaveBeenCalled();
  });
});

describe('openUserGroupPage: the app sends nothing', () => {
  let fetchSpy: ReturnType<typeof vi.fn>;
  let xhrOpen: ReturnType<typeof vi.spyOn>;
  let xhrSend: ReturnType<typeof vi.spyOn>;
  let beaconSpy: ReturnType<typeof vi.fn>;

  beforeEach(() => {
    fetchSpy = vi.fn();
    vi.stubGlobal('fetch', fetchSpy);
    xhrOpen = vi.spyOn(XMLHttpRequest.prototype, 'open');
    xhrSend = vi.spyOn(XMLHttpRequest.prototype, 'send');
    beaconSpy = vi.fn(() => true);
    Object.defineProperty(navigator, 'sendBeacon', { value: beaconSpy, configurable: true });
  });

  afterEach(() => {
    vi.unstubAllGlobals();
    vi.restoreAllMocks();
  });

  function expectNoRequest() {
    expect(fetchSpy).not.toHaveBeenCalled();
    expect(xhrOpen).not.toHaveBeenCalled();
    expect(xhrSend).not.toHaveBeenCalled();
    expect(beaconSpy).not.toHaveBeenCalled();
  }

  it('hands the opener exactly the plain URL, once, with nothing else', async () => {
    const shellOpen = vi.fn(async (_url: string) => undefined);
    const windowOpen = vi.fn();
    await openUserGroupPage({ isTauri: () => true, shellOpen, windowOpen });

    expect(shellOpen).toHaveBeenCalledTimes(1);
    const args = shellOpen.mock.calls[0];
    expect(args).toEqual([USER_GROUP_URL]);
    const opened = new URL(args[0]);
    expect(opened.search).toBe('');
    expect(opened.hash).toBe('');
    expect(windowOpen).not.toHaveBeenCalled();
    expectNoRequest();
  });

  it('does not load the page inside the app if the shell fails', async () => {
    vi.spyOn(console, 'warn').mockImplementation(() => {});
    const shellOpen = vi.fn(async () => {
      throw new Error('scope');
    });
    const windowOpen = vi.fn();
    await openUserGroupPage({ isTauri: () => true, shellOpen, windowOpen });
    expect(windowOpen).not.toHaveBeenCalled();
    expectNoRequest();
  });

  it('uses window.open with the same plain URL only outside the desktop app', async () => {
    const shellOpen = vi.fn(async () => undefined);
    const windowOpen = vi.fn();
    await openUserGroupPage({ isTauri: () => false, shellOpen, windowOpen });
    expect(shellOpen).not.toHaveBeenCalled();
    expect(windowOpen).toHaveBeenCalledTimes(1);
    expect(windowOpen.mock.calls[0]).toEqual([USER_GROUP_URL]);
    expectNoRequest();
  });
});
