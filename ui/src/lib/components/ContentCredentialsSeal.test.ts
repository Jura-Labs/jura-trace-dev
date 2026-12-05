// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * ContentCredentialsSeal: a credential from a signer on no trust list gets
 * its own state, never the green "valid" seal (provenance review A1).
 */
import { describe, expect, it } from 'vitest';
import { render } from '@testing-library/svelte';
import ContentCredentialsSeal from './ContentCredentialsSeal.svelte';

describe('ContentCredentialsSeal', () => {
  it('untrusted is amber and says who signed cannot be confirmed', () => {
    const { getByRole, container } = render(ContentCredentialsSeal, { props: { state: 'untrusted' } });
    const label = getByRole('img').getAttribute('aria-label') ?? '';
    expect(label).toMatch(/not on a trust list, so who signed cannot be confirmed/);
    expect(label).not.toMatch(/verified/i);
    const wrapper = container.querySelector('span');
    expect(wrapper?.className).toMatch(/amber/);
    expect(wrapper?.className).not.toMatch(/malachite/);
  });

  it("own install is lapis, not green or amber, and names this computer (F1)", () => {
    const { getByRole, container } = render(ContentCredentialsSeal, { props: { state: 'own' } });
    expect(getByRole('img').getAttribute('aria-label')).toMatch(/signed on this computer by Jura Trace/);
    const wrapper = container.querySelector('span');
    expect(wrapper?.className).toMatch(/lapis/);
    expect(wrapper?.className).not.toMatch(/malachite|amber/);
  });

  it('valid no longer says "verified"', () => {
    const { getByRole } = render(ContentCredentialsSeal, { props: { state: 'valid' } });
    expect(getByRole('img').getAttribute('aria-label')).not.toMatch(/verified/i);
  });
});
