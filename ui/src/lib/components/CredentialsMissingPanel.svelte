<!--
  CredentialsMissingPanel.svelte (v1.3.0, decision 13 of 6 Dec 2026)
  ─────────────────────────────────────────────────────────────────────
  Under the Content Credentials row when its status is "Not found". Each
  clue stands on its own with its own result, and what it can and cannot
  show. Neutral throughout: no total, no colour, no score. Reverse image
  search and the library match are links to their own sections, never run
  from here.
-->
<script lang="ts">
  import {
    CLUES,
    CREDENTIALS_MISSING_CLOSING,
    CREDENTIALS_MISSING_HEADING,
    CREDENTIALS_MISSING_INTRO,
    type ClueId,
  } from '$lib/credentialsMissing';

  interface Props {
    statuses: Record<ClueId, string>;
    /** Section anchors for clues that are run elsewhere on the page. */
    links?: Partial<Record<ClueId, { href: string; text: string }>>;
  }
  const { statuses, links = {} }: Props = $props();
</script>

<section
  class="mb-4 px-5 py-4 rounded-xl border border-border-light dark:border-border-dark bg-white dark:bg-graphite"
  aria-labelledby="credentials-missing-heading"
  data-testid="credentials-missing-panel"
>
  <h2 id="credentials-missing-heading" class="font-serif text-base text-obsidian dark:text-quartz">{CREDENTIALS_MISSING_HEADING}</h2>
  <p class="mt-1 text-xs text-flint-dark dark:text-flint-light leading-relaxed max-w-prose">{CREDENTIALS_MISSING_INTRO}</p>
  <ul class="mt-3 divide-y divide-border-light/70 dark:divide-border-dark/40">
    {#each CLUES as clue (clue.id)}
      <li class="py-3" data-testid="clue-{clue.id}">
        <div class="flex items-baseline justify-between gap-3 flex-wrap">
          <h3 class="text-sm font-medium text-obsidian dark:text-quartz">{clue.title}</h3>
          {#if statuses[clue.id]}
            <span class="text-xs font-semibold text-flint-dark dark:text-flint-light" data-testid="clue-status-{clue.id}">{statuses[clue.id]}</span>
          {/if}
        </div>
        <dl class="mt-1 grid grid-cols-[max-content_1fr] gap-x-3 gap-y-0.5 text-xs leading-relaxed max-w-prose">
          <dt class="text-flint-dark dark:text-flint-light">Can show</dt>
          <dd class="text-text-light dark:text-quartz">{clue.canShow}</dd>
          <dt class="text-flint-dark dark:text-flint-light">Cannot show</dt>
          <dd class="text-text-light dark:text-quartz">{clue.cannotShow}</dd>
        </dl>
        {#if links[clue.id]}
          <a
            href={links[clue.id]!.href}
            class="mt-1 inline-block text-xs text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded"
          >{links[clue.id]!.text}</a>
        {/if}
      </li>
    {/each}
  </ul>
  <p class="mt-2 text-xs text-flint-dark dark:text-flint-light leading-relaxed max-w-prose">{CREDENTIALS_MISSING_CLOSING}</p>
</section>
