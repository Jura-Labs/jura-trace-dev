// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * WatermarkRow unit tests (B1 phase 4b). Each state's wording, the side by
 * side view for matches only, and no mark ID on the page for a read that
 * matched nothing.
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { render, waitFor } from '@testing-library/svelte';
import WatermarkRow from './WatermarkRow.svelte';
import type { WatermarkCheck } from '$lib/types';
import {
  WATERMARK_COMPARE_NOTE,
  WATERMARK_IN_MANIFEST,
  WATERMARK_MANIFEST_NOT_TRUSTED,
  WATERMARK_MANIFEST_NOT_VALID,
  WATERMARK_NO_MARK,
  WATERMARK_NO_PREVIEW,
  WATERMARK_NO_THUMBNAIL,
  WATERMARK_MANIFEST_ONLY_NOTE,
  WATERMARK_NOT_MATCHED,
  WATERMARK_NOT_RUN,
} from '$lib/resultWording';

const MARK = '0123456789abcdef';
const HEX16 = /[0-9a-f]{16}/i;

const register = {
  markId: MARK,
  fileName: 'harbour_wm.jpg',
  markedAt: '2026-11-30T12:00:00Z',
  signedAt: '2026-11-30T12:05:00Z',
  hasCredentials: true,
};

function check(over: Partial<WatermarkCheck>): WatermarkCheck {
  return { state: 'noMark', algorithm: 'com.adobe.trustmark.Q', inManifest: false, ...over };
}

let createObjectURL: ReturnType<typeof vi.fn>;
let revokeObjectURL: ReturnType<typeof vi.fn>;
let originalCreate: typeof URL.createObjectURL;
let originalRevoke: typeof URL.revokeObjectURL;

beforeEach(() => {
  createObjectURL = vi.fn(() => 'blob:thumb-1');
  revokeObjectURL = vi.fn();
  originalCreate = URL.createObjectURL;
  originalRevoke = URL.revokeObjectURL;
  URL.createObjectURL = createObjectURL as unknown as typeof URL.createObjectURL;
  URL.revokeObjectURL = revokeObjectURL as unknown as typeof URL.revokeObjectURL;
});

afterEach(() => {
  URL.createObjectURL = originalCreate;
  URL.revokeObjectURL = originalRevoke;
});

function setup(c: WatermarkCheck, extra: Record<string, unknown> = {}) {
  const loadThumbnail = vi.fn(async () => btoa('jpeg bytes'));
  const r = render(WatermarkRow, {
    props: { check: c, checkedSrc: 'asset://checked.jpg', loadThumbnail, ...extra },
  });
  return { ...r, loadThumbnail };
}

describe('WatermarkRow', () => {
  it('says a register match is linked to the signed file, with the date', async () => {
    const { container, getByText, loadThumbnail } = setup(
      check({ state: 'matched', register, markId: MARK, bitsCorrected: 0 })
    );
    expect(
      getByText('Watermark found. It is linked to signed file harbour_wm.jpg, marked on 30 November 2026.')
    ).toBeInTheDocument();
    expect(getByText(WATERMARK_COMPARE_NOTE)).toBeInTheDocument();
    expect(loadThumbnail).toHaveBeenCalledWith(MARK);
    await waitFor(() =>
      expect(container.querySelector('img[src="blob:thumb-1"]')).not.toBeNull()
    );
    expect(container.querySelector('img[src="asset://checked.jpg"]')).not.toBeNull();
    // Never shown, even for a match.
    expect(container.innerHTML).not.toMatch(HEX16);
  });

  it('says when the linked copy was not signed', () => {
    const { getByText } = setup(
      check({ state: 'matched', register: { ...register, signedAt: null, hasCredentials: false }, markId: MARK })
    );
    expect(
      getByText('Watermark found. It is linked to harbour_wm.jpg, marked on 30 November 2026. That copy was not signed.')
    ).toBeInTheDocument();
  });

  it('gives every ImageZoom a label without a dash', async () => {
    const { container } = setup(check({ state: 'matched', register, markId: MARK }));
    await waitFor(() => expect(container.querySelectorAll('button[aria-label]').length).toBe(2));
    for (const b of container.querySelectorAll('button[aria-label]')) {
      expect(b.getAttribute('aria-label')).not.toMatch(/—| - /);
    }
  });

  it('shows a manifest match beside the credentials being valid and trusted', () => {
    const { getByText, queryByText, loadThumbnail } = setup(
      check({ state: 'matched', inManifest: true, markId: MARK }),
      { c2paValid: true, trustSource: 'c2pa-trust-list' }
    );
    expect(getByText(WATERMARK_IN_MANIFEST)).toBeInTheDocument();
    expect(getByText('Signed with a certificate on the C2PA trust list.')).toBeInTheDocument();
    expect(queryByText(WATERMARK_MANIFEST_NOT_VALID)).toBeNull();
    // No register entry: no lookup and no side-by-side, only the score note.
    expect(loadThumbnail).not.toHaveBeenCalled();
    expect(queryByText(WATERMARK_NO_THUMBNAIL)).toBeNull();
    expect(queryByText(WATERMARK_COMPARE_NOTE)).toBeNull();
    expect(getByText(WATERMARK_MANIFEST_ONLY_NOTE)).toBeInTheDocument();
  });

  it('says when the credentials that record the mark are not valid', () => {
    const { getByText } = setup(check({ state: 'matched', inManifest: true, markId: MARK }), {
      c2paValid: false,
    });
    expect(getByText(WATERMARK_MANIFEST_NOT_VALID)).toBeInTheDocument();
  });

  it('says when the credentials are signed by an untrusted certificate', () => {
    const { getByText } = setup(check({ state: 'matched', inManifest: true, markId: MARK }), {
      c2paValid: true,
      trustSource: 'none',
    });
    expect(getByText(WATERMARK_MANIFEST_NOT_TRUSTED)).toBeInTheDocument();
  });

  it('never shows a manifest match on its own when trust is not known', () => {
    const { getByText } = setup(check({ state: 'matched', inManifest: true, markId: MARK }), {
      c2paValid: true,
      trustSource: null,
    });
    expect(getByText(WATERMARK_IN_MANIFEST)).toBeInTheDocument();
    expect(getByText(WATERMARK_MANIFEST_NOT_TRUSTED)).toBeInTheDocument();
  });

  it('falls back when there is no preview of this file', () => {
    const { getByText } = setup(check({ state: 'matched', register, markId: MARK }), {
      checkedSrc: null,
    });
    expect(getByText(WATERMARK_NO_PREVIEW)).toBeInTheDocument();
  });

  it('falls back when the register holds no thumbnail', async () => {
    const loadThumbnail = vi.fn(async () => null);
    const { getByText } = render(WatermarkRow, {
      props: { check: check({ state: 'matched', register, markId: MARK }), checkedSrc: null, loadThumbnail },
    });
    await waitFor(() => expect(loadThumbnail).toHaveBeenCalled());
    expect(getByText(WATERMARK_NO_THUMBNAIL)).toBeInTheDocument();
    expect(createObjectURL).not.toHaveBeenCalled();
  });

  it('revokes the thumbnail URL when the row goes away', async () => {
    const { container, unmount } = setup(check({ state: 'matched', register, markId: MARK }));
    await waitFor(() =>
      expect(container.querySelector('img[src="blob:thumb-1"]')).not.toBeNull()
    );
    unmount();
    expect(revokeObjectURL).toHaveBeenCalledWith('blob:thumb-1');
  });

  it('never shows an ID or a picture for a read that matched nothing', () => {
    // A wrong fixture that still carries an ID and a register entry.
    const { container, getByText, queryByTestId, loadThumbnail } = setup(
      check({ state: 'notMatched', markId: MARK, register })
    );
    expect(getByText(WATERMARK_NOT_MATCHED)).toBeInTheDocument();
    expect(container.innerHTML).not.toMatch(HEX16);
    expect(queryByTestId('watermark-compare')).toBeNull();
    expect(loadThumbnail).not.toHaveBeenCalled();
  });

  it('says a missing mark proves nothing', () => {
    const { getByText, queryByTestId, loadThumbnail } = setup(check({ state: 'noMark' }));
    expect(getByText(WATERMARK_NO_MARK)).toBeInTheDocument();
    expect(queryByTestId('watermark-compare')).toBeNull();
    expect(loadThumbnail).not.toHaveBeenCalled();
  });

  it.each([
    ['modelsUnavailable', WATERMARK_NOT_RUN.modelsUnavailable],
    ['sidecarUnavailable', WATERMARK_NOT_RUN.sidecarUnavailable],
    ['readFailed', WATERMARK_NOT_RUN.readFailed],
  ] as const)('gives one line when the check did not run (%s)', (reason, line) => {
    const { getByText, queryByTestId, loadThumbnail } = setup(
      check({ state: 'notRun', notRunReason: reason })
    );
    expect(getByText(line)).toBeInTheDocument();
    expect(queryByTestId('watermark-compare')).toBeNull();
    expect(loadThumbnail).not.toHaveBeenCalled();
  });

  it('renders nothing for a format the reader does not take', () => {
    const { container } = setup(check({ state: 'notRun', notRunReason: 'unsupportedFormat' }));
    expect(container.querySelector('[data-testid="watermark-row"]')).toBeNull();
    expect(container.textContent?.trim()).toBe('');
  });

  it('renders nothing when the check did not run for no stated reason', () => {
    const { container } = setup(check({ state: 'notRun' }));
    expect(container.querySelector('[data-testid="watermark-row"]')).toBeNull();
  });
});
