<script lang="ts">
  // SPDX-License-Identifier: AGPL-3.0-or-later
  //
  // The organisation this install signs as (v1.3.0; Paul, 1 December 2026).
  // Saving issues a new local signing certificate that names it, so files
  // signed from then on show the organisation as the signer. Until v1.3.0
  // every install's certificate named Jura Labs CIC.
  import { onMount } from 'svelte';
  import { getSigningOrganisation, setSigningOrganisation, parseAppError } from '$lib/api';

  const MAX = 64;
  let current = $state<string | null>(null);
  let draft = $state('');
  let saving = $state(false);
  let feedback = $state<{ ok: boolean; text: string } | null>(null);

  onMount(async () => {
    try {
      current = await getSigningOrganisation();
      draft = current ?? '';
    } catch {
      // Browser dev mode: nothing to show.
    }
  });

  const changed = $derived(draft.trim() !== (current ?? ''));

  async function save(name: string | null) {
    saving = true;
    feedback = null;
    try {
      const fingerprint = await setSigningOrganisation(name);
      current = name ? name.trim().split(/\s+/).join(' ') : null;
      draft = current ?? '';
      feedback = {
        ok: true,
        text: `Saved. A new signing certificate was issued. Its fingerprint (SHA-256) is ${fingerprint}. If you have shared your old fingerprint with anyone, send them this one.`,
      };
    } catch (e) {
      feedback = { ok: false, text: parseAppError(e).message };
    } finally {
      saving = false;
    }
  }
</script>

<div class="mb-5 rounded-lg border border-border-light dark:border-border-dark p-4" data-testid="signing-organisation">
  <label for="signing-organisation-input" class="block text-sm font-medium text-text-light dark:text-quartz">
    Organisation that signs
  </label>
  <p id="signing-organisation-hint" class="text-xs muted-help mt-0.5 mb-2 leading-relaxed">
    Other tools show this name as the signer of files you sign. It is your own statement:
    with Local Signing nobody has checked it, and other tools still mark the signer as not
    trusted. Changing it issues a new signing certificate. Files you signed before keep the
    signer they were signed with.
  </p>
  <div class="flex flex-col sm:flex-row gap-2">
    <input
      id="signing-organisation-input"
      type="text"
      bind:value={draft}
      maxlength={MAX}
      placeholder="For example: Northfield Community Archive"
      aria-describedby="signing-organisation-hint"
      class="flex-1 px-3 py-2 min-h-[44px] text-sm rounded border border-border-light dark:border-border-dark bg-white dark:bg-obsidian text-text-light dark:text-quartz
             focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis"
    />
    <button
      type="button"
      onclick={() => save(draft.trim())}
      disabled={saving || !draft.trim() || !changed}
      class="px-4 py-2 min-h-[44px] text-sm rounded bg-lapis text-white hover:bg-lapis-dark disabled:opacity-50 disabled:cursor-not-allowed
             focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2"
    >
      {saving ? 'Issuing…' : 'Save and issue certificate'}
    </button>
    {#if current}
      <button
        type="button"
        onclick={() => save(null)}
        disabled={saving}
        class="px-4 py-2 min-h-[44px] text-sm rounded border border-border-light dark:border-border-dark text-text-light dark:text-quartz disabled:opacity-50
               focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis"
      >
        Remove name
      </button>
    {/if}
  </div>
  {#if !current}
    <p class="text-xs muted-help mt-2">
      No organisation set. Files are signed as "Jura Trace Local Signing".
    </p>
  {/if}
  {#if feedback}
    <p role="status" class="text-xs mt-2 break-all {feedback.ok ? 'text-malachite-dark dark:text-malachite-light' : 'text-amber-dark dark:text-amber-light'}">
      {feedback.text}
    </p>
  {/if}
</div>
