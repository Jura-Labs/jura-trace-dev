// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * ReverseImageSearch (B3): the gates and the confirmation flow, with the
 * IPC layer mocked. The backend enforces every gate again.
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, fireEvent, waitFor } from '@testing-library/svelte';
import type { RisStatus } from '$lib/types';

const api = vi.hoisted(() => ({
  risGetStatus: vi.fn(),
  risPreflight: vi.fn(),
  risSearch: vi.fn(),
  getSampleImagePath: vi.fn(),
}));

vi.mock('$lib/api', () => ({
  ...api,
  SAMPLE_IMAGES: ['ai-generated-openai.png', 'resaved-uncertain.jpg', 'camera-photo.jpg', 'jura-trace-signed.jpg'],
}));

import ReverseImageSearch from './ReverseImageSearch.svelte';
import { RIS_STANDARD_MODE_TEXT } from '$lib/ris';

const ready: RisStatus = {
  enhanced: true,
  keystoreAvailable: true,
  provider: 'google_vision',
  configured: true,
  callsToday: 3,
  callsThisMonth: 41,
  dailyCap: 50,
  maxImageBytes: 7 * 1024 * 1024,
};

const SHA = 'a'.repeat(64);

beforeEach(() => {
  vi.clearAllMocks();
  api.risGetStatus.mockResolvedValue(ready);
  api.risPreflight.mockResolvedValue({ imageSha256: SHA, sizeBytes: 2048, maxImageBytes: ready.maxImageBytes, fileName: 'photo.jpg' });
  api.getSampleImagePath.mockImplementation(async (n: string) => `/app/Resources/samples/${n}`);
  api.risSearch.mockResolvedValue({
    provider: 'google_vision',
    imageSha256: SHA,
    searchedAt: '2026-12-03T10:00:00Z',
    total: 2,
    fullCount: 1,
    metadataRemoved: true,
    partialCount: 0,
    similarCount: 1,
    callsToday: 4,
    dailyCap: 50,
    matches: [
      { domain: 'example.org', pageUrl: 'https://example.org/a', pageTitle: 'A page', imageUrl: 'https://example.org/a.jpg', matchKind: 'full' },
      { domain: 'evil.example', pageUrl: 'javascript:alert(1)', pageTitle: null, imageUrl: null, matchKind: 'similar' },
    ],
  });
});

describe('ReverseImageSearch', () => {
  it('renders nothing for a URL verify', async () => {
    const { queryByTestId } = render(ReverseImageSearch, { props: { filePath: null } });
    await waitFor(() => expect(api.risGetStatus).toHaveBeenCalled());
    expect(queryByTestId('reverse-image-search')).toBeNull();
  });

  it('renders nothing for a practice image, named or restored by path', async () => {
    const named = render(ReverseImageSearch, { props: { filePath: '/x/camera-photo.jpg', sampleName: 'camera-photo.jpg' } });
    await waitFor(() => expect(api.risGetStatus).toHaveBeenCalled());
    expect(named.queryByTestId('reverse-image-search')).toBeNull();
    named.unmount();

    const restored = render(ReverseImageSearch, { props: { filePath: '/app/Resources/samples/camera-photo.jpg' } });
    await waitFor(() => expect(api.getSampleImagePath).toHaveBeenCalled());
    await new Promise((r) => setTimeout(r, 0));
    expect(restored.queryByTestId('reverse-image-search')).toBeNull();
  });

  it('shows for a user file that shares a sample name', async () => {
    const { findByTestId } = render(ReverseImageSearch, { props: { filePath: '/home/me/samples/camera-photo.jpg' } });
    expect(await findByTestId('reverse-image-search')).toBeInTheDocument();
  });

  it('is disabled with the Standard-mode text in Standard mode', async () => {
    api.risGetStatus.mockResolvedValue({ ...ready, enhanced: false });
    const { findByTestId } = render(ReverseImageSearch, { props: { filePath: '/home/me/photo.jpg' } });
    expect(await findByTestId('ris-standard-mode')).toHaveTextContent(RIS_STANDARD_MODE_TEXT);
    expect(await findByTestId('ris-search-button')).toBeDisabled();
  });

  it('is disabled with a Settings link when no key is saved', async () => {
    api.risGetStatus.mockResolvedValue({ ...ready, configured: false });
    const { findByTestId } = render(ReverseImageSearch, { props: { filePath: '/home/me/photo.jpg' } });
    const note = await findByTestId('ris-no-key');
    expect(note.querySelector('a')).toHaveAttribute('href', '/settings#reverse-image-search');
    expect(await findByTestId('ris-search-button')).toBeDisabled();
  });

  it('Cancel and Escape never search', async () => {
    const { findByTestId, queryByTestId } = render(ReverseImageSearch, { props: { filePath: '/home/me/photo.jpg' } });
    await fireEvent.click(await findByTestId('ris-search-button'));
    const dialog = await findByTestId('ris-confirm-dialog');
    // Cancel comes before Send in the DOM, so the focus trap lands on it.
    const buttons = dialog.querySelectorAll('button');
    expect(buttons[0]).toHaveTextContent('Cancel');
    expect(buttons[1]).toHaveTextContent('Send to Google and search');
    await fireEvent.click(buttons[0]);
    expect(queryByTestId('ris-confirm-dialog')).toBeNull();

    await fireEvent.click(await findByTestId('ris-search-button'));
    await fireEvent.keyDown(await findByTestId('ris-confirm-dialog'), { key: 'Escape' });
    expect(queryByTestId('ris-confirm-dialog')).toBeNull();
    expect(api.risSearch).not.toHaveBeenCalled();
  });

  it('the confirmation says the search may cost money, with the month count and a help link', async () => {
    const { findByTestId } = render(ReverseImageSearch, { props: { filePath: '/home/me/photo.jpg' } });
    await fireEvent.click(await findByTestId('ris-search-button'));
    const notice = await findByTestId('ris-cost-notice');
    expect(notice).toHaveTextContent('This search may cost money.');
    expect(notice).toHaveTextContent('charged to your Google account');
    expect(notice).toHaveTextContent('41 searches sent to Google this month from this computer.');
    const link = notice.querySelector('a');
    expect(link).toHaveAttribute('href', '/help/settings#ris-costs');
    expect(link).toHaveTextContent('How searches are charged');
    expect(api.risSearch).not.toHaveBeenCalled();
  });

  it('confirm searches with consent and the preflight hash; results are text only', async () => {
    const { findByTestId, container } = render(ReverseImageSearch, { props: { filePath: '/home/me/photo.jpg' } });
    await fireEvent.click(await findByTestId('ris-search-button'));
    expect(await findByTestId('ris-confirm-dialog')).toHaveTextContent('(photo.jpg, 2.0 KB)');
    await fireEvent.click(await findByTestId('ris-confirm'));
    expect(api.risSearch).toHaveBeenCalledWith('/home/me/photo.jpg', true, SHA);
    const results = await findByTestId('ris-results');
    expect(container.querySelector('img')).toBeNull();
    expect(results.querySelector('a')).toBeNull();
    expect(results).toHaveTextContent('https://example.org/a.jpg');
    // The unsafe page URL is plain text, not a button.
    const buttons = Array.from(results.querySelectorAll('button')).map((b) => b.textContent?.trim());
    expect(buttons).toEqual(['https://example.org/a']);
    expect(results).toHaveTextContent('javascript:alert(1)');
  });

  it('says before and after the search that the image goes to Google with sensitive details removed', async () => {
    const { findByTestId } = render(ReverseImageSearch, { props: { filePath: '/home/me/photo.jpg' } });
    expect(await findByTestId('ris-panel-privacy')).toHaveTextContent('sends a copy of this image to Google');
    await fireEvent.click(await findByTestId('ris-search-button'));
    expect(await findByTestId('ris-sends-to-google')).toHaveTextContent('sends this image to Google');
    const note = await findByTestId('ris-removed-note');
    expect(note).toHaveTextContent('Removed before sending');
    expect(note).toHaveTextContent('location, camera serial numbers and Content Credentials');
    expect(note).toHaveTextContent('still go to Google');
    await fireEvent.click(await findByTestId('ris-confirm'));
    expect(await findByTestId('ris-sent-line')).toHaveTextContent('Sent to Google with the location');
  });

  it('shows error copy from the kind', async () => {
    api.risSearch.mockRejectedValue({ code: 'Ris', kind: 'key_rejected', message: 'detail for logs' });
    const { findByTestId } = render(ReverseImageSearch, { props: { filePath: '/home/me/photo.jpg' } });
    await fireEvent.click(await findByTestId('ris-search-button'));
    await fireEvent.click(await findByTestId('ris-confirm'));
    const err = await findByTestId('ris-error');
    expect(err).toHaveTextContent('Google did not accept the key');
    expect(err).not.toHaveTextContent('detail for logs');
  });
});
