<script lang="ts">
  import { onMount } from 'svelte';
  import { page } from '$app/stores';
  import { DONATE_URL, DONATE_BODY_HELP, DONATE_BUTTON_LABEL } from '$lib/donate';
  import PageHeader from '$lib/components/ui/PageHeader.svelte';

  // Three task-led entry points (DES-043, W48-17). The sidebar carries the
  // full topic list, so the landing page no longer repeats it as a card grid.
  const tasks = [
    {
      id: 'task-result',
      title: 'I have a result I do not understand',
      body: 'Start with the plain-English guide, then look up the check or word that puzzles you.',
      links: [
        { href: '/help/how-it-works', label: 'How it works' },
        { href: '/help/verify#reading-results', label: 'Reading a result' },
        { href: '/help/forensic-detectors', label: 'Detector reference' },
        { href: '/help/glossary', label: 'Glossary' },
      ],
    },
    {
      id: 'task-sign',
      title: 'I want to sign my photos',
      body: 'Add Content Credentials to a copy of your file, and learn what other tools will show.',
      links: [
        { href: '/help/protect', label: 'Protecting your content' },
        { href: '/help/bedrock-signing', label: 'Signing modes' },
        { href: '/help/format-support', label: 'Format support' },
      ],
    },
    {
      id: 'task-compliance',
      title: 'I need this for compliance',
      body: 'Security, data protection and evidence standards for your organisation.',
      links: [
        { href: '/help/compliance', label: 'IT security summary' },
        { href: '/help/compliance#dpia', label: 'DPIA template' },
        { href: '/help/berkeley-protocol', label: 'Berkeley Protocol' },
        { href: '/help/continuity', label: 'Continuity promise' },
      ],
    },
  ] as const;

  // Every topic, searched by the box below. Results show as a plain list;
  // with no query, the page shows the three tasks above instead.
  const cards = [
    {
      href: '/help/how-it-works',
      title: 'Start here: how it works',
      description: 'A plain-English walk-through of what Jura Trace checks, why there are two AI checks, and what "Experimental" means. Written for non-technical users.',
    },
    {
      href: '/help/protect',
      title: 'Protect',
      description: 'Sign your work with Content Credentials using Local Signing (per-install certificate).',
    },
    {
      href: '/help/verify',
      title: 'Check',
      description: 'Understand the forensic analysis pipeline, how combined signal scores are computed, and the difference between investigation modes.',
    },
    {
      href: '/help/bedrock-signing',
      title: 'Signing modes',
      description: 'How Local Signing works, and why other tools may show the signer as untrusted.',
    },
    {
      href: '/help/forensic-detectors',
      title: 'Detector reference',
      description: 'What each check in the Signs of editing card looks for, in plain English.',
    },
    {
      href: '/help/monitor',
      title: 'History',
      description: 'Review your library, the activity log and your Watched Locations.',
    },
    {
      href: '/help/settings',
      title: 'Settings',
      description: 'Choose a deployment profile, manage data storage, review service status, and configure updates.',
    },
    {
      href: '/help/methodology',
      title: 'How analysis works',
      description: 'What each check looks for, how the score is worked out, the caps that hold it down, and what a result cannot show.',
    },
    {
      href: '/help/format-support',
      title: 'Format support',
      description: 'Which file formats Jura Trace can check and protect, what each format gets in the pipeline, and what is explicitly out of scope.',
    },
    {
      href: '/help/glossary',
      title: 'Glossary',
      description: 'Definitions of technical terms used in the app, from ELA and C2PA to perceptual hashing.',
    },
    {
      href: '/help/personas',
      title: 'Usage guides',
      description: 'Practical workflows tailored for museum curators, investigative journalists, fact-checkers, and IT administrators.',
    },
    {
      href: '/help/use-cases',
      title: 'Checking pictures in your work',
      description: 'Steps for newsrooms and fact-checkers, human-rights documenters, charities whose pictures are copied, creators and tipline teams.',
    },
    {
      href: '/help/what-a-picture-can-tell-you',
      title: 'What a picture can and cannot tell you',
      description: 'What a file carries, what sharing removes, and what that means for each part of a Check result.',
    },
    {
      href: '/help/faq-journalists',
      title: 'Questions from journalists and human-rights defenders',
      description: 'Answers on relying on a result, what a Check can miss, reports and the Berkeley Protocol, working offline, and what leaves your computer.',
    },
    {
      href: '/help/faq-creative',
      title: 'Questions from the creative sector',
      description: 'Answers on signing your pictures, AI training requests, the invisible watermark, finding copies and what Jura Trace does not do.',
    },
    {
      href: '/help/model-cards',
      title: 'Model cards',
      description: 'What the two AI-image models were trained on, how accurate they are, and where they go wrong.',
    },
    {
      href: '/help/berkeley-protocol',
      title: 'Berkeley Protocol',
      description: 'How Jura Trace compares with the Berkeley Protocol on Digital Open Source Investigations.',
    },
    {
      href: '/help/continuity',
      title: 'Continuity promise',
      description: 'Our commitments to data portability, source code release, and long-term availability.',
    },
    {
      href: '/help/compliance',
      title: 'IT and compliance',
      description: 'Information security, data protection, and regulatory compliance for institutional deployment.',
    },
    {
      href: '/help/open-source',
      title: 'Open source licences',
      description: 'Jura Trace’s own licence notice and the attributions for the open source software it is built with.',
    },
  ] as const;

  // ── Help search (Tier 1) ────────────────────────────────────────────────
  // Filters the topic list by title or description (case-insensitive substring).
  // When ?search=1 is present in the URL (set by the native "Search Help…" menu
  // item via menu:search-help → goto('/help?search=1')), the input is focused on
  // mount so the user can type immediately.

  let searchQuery = $state('');

  // Mutable copy so we can work around `as const` inference restriction.
  type Card = { href: string; title: string; description: string };
  const allCards: readonly Card[] = cards;

  const filteredCards = $derived(
    searchQuery.trim() === ''
      ? []
      : allCards.filter((c) => {
          const q = searchQuery.trim().toLowerCase();
          return c.title.toLowerCase().includes(q) || c.description.toLowerCase().includes(q);
        }),
  );

  let searchInput: HTMLInputElement | undefined = $state();

  onMount(() => {
    // Focus the search input when the page is navigated to with ?search=1.
    // This is set by the native OS menu "Search Help…" item.
    if ($page.url.searchParams.get('search') === '1') {
      searchInput?.focus();
    }
  });
</script>

<PageHeader
  title="Documentation and guidance"
  description="Jura Trace has 15 forensic checks (14 for images, 1 for PDFs) to show what evidence exists about where a file came from, and whether it has signs of editing or AI generation. A Deep check of a JPEG runs 11 image checks by itself (4 in Quick mode), and you can start 3 more yourself. Content Credentials and the watermark lookup are read as well, and are counted apart. It can also add Content Credentials to your own images. These guides explain how each feature works, the methodology behind our analysis, and practical workflows for different use cases."
/>

<div class="earth-line mb-8" role="separator" aria-hidden="true"></div>

<!-- Start here -->
<section aria-labelledby="start-heading" class="mb-10">
  <h2 id="start-heading" class="font-heading text-lg text-text-light dark:text-quartz mb-4 tracking-heading">
    Start here
  </h2>
  <ol class="space-y-3">
    <li class="flex gap-3 text-sm text-text-light dark:text-quartz leading-relaxed">
      <span class="flex-none w-6 h-6 rounded-full bg-lapis text-white dark:bg-lapis-light dark:text-obsidian text-xs font-semibold flex items-center justify-center">1</span>
      <span>Confirm the <strong class="text-text-light dark:text-text-dark">Analysis Engine</strong> is running on the setup screen when you first open Jura Trace. Most image checks need it.
        After that, Home and Check show &ldquo;Analysis Engine running&rdquo; in green when it is ready.</span>
    </li>
    <li class="flex gap-3 text-sm text-text-light dark:text-quartz leading-relaxed">
      <span class="flex-none w-6 h-6 rounded-full bg-lapis text-white dark:bg-lapis-light dark:text-obsidian text-xs font-semibold flex items-center justify-center">2</span>
      <span>Open the <a href="/verify" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">Check page</a> to check your first file.</span>
    </li>
  </ol>
</section>

<!-- Task-led entry points (DES-043). The sidebar carries the full topic list. -->
<section aria-labelledby="tasks-heading" class="mb-10">
  <h2 id="tasks-heading" class="font-heading text-lg text-text-light dark:text-quartz mb-4 tracking-heading">
    What do you need?
  </h2>
  <ul role="list" class="divide-y divide-border-light dark:divide-border-dark border-y border-border-light dark:border-border-dark">
    {#each tasks as task}
      <li class="py-5">
        <h3 id={task.id} class="text-base font-semibold text-text-light dark:text-text-dark">
          {task.title}
        </h3>
        <p class="mt-1 text-sm text-text-light dark:text-quartz leading-relaxed max-w-prose">
          {task.body}
        </p>
        <ul role="list" aria-labelledby={task.id} class="mt-2 flex flex-wrap gap-x-5">
          {#each task.links as l}
            <li>
              <a href={l.href} class="inline-flex items-center min-h-[44px] text-sm text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">{l.label}</a>
            </li>
          {/each}
        </ul>
      </li>
    {/each}
  </ul>
</section>

<!-- Help search: lists matching topics as plain links while a query is typed -->
<div class="mb-10">
  <label for="help-search" class="block text-xs section-label mb-2">
    Search help
  </label>
  <input
    bind:this={searchInput}
    bind:value={searchQuery}
    id="help-search"
    type="search"
    placeholder="Search topics..."
    autocomplete="off"
    spellcheck="false"
    class="
      w-full max-w-sm px-3 py-2 rounded-lg text-sm
      bg-white dark:bg-graphite
      border border-flint
      text-text-light dark:text-text-dark
      placeholder-flint-dark dark:placeholder-flint-light
      focus:outline-none focus:ring-2 focus:ring-lapis focus:border-transparent
      dark:focus:ring-lapis-light
    "
    aria-label="Search help topics"
  />
  {#if searchQuery.trim() !== '' && filteredCards.length === 0}
    <p class="mt-3 text-sm muted-help" role="status">
      No topics match <strong class="text-text-light dark:text-text-dark">"{searchQuery.trim()}"</strong>. Try a shorter term.
    </p>
  {:else if searchQuery.trim() !== ''}
    <p class="mt-2 text-xs muted-help" role="status" aria-live="polite">
      {filteredCards.length} {filteredCards.length === 1 ? 'topic' : 'topics'} found
    </p>
    <ul role="list" aria-label="Matching help topics" class="mt-3 space-y-3">
      {#each filteredCards as card}
        <li>
          <a href={card.href} class="text-sm font-medium text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">{card.title}</a>
          <p class="text-sm text-text-light dark:text-quartz leading-relaxed max-w-prose">{card.description}</p>
        </li>
      {/each}
    </ul>
  {/if}
</div>

<div class="earth-line mb-8" role="separator" aria-hidden="true"></div>

<!-- Equity positioning -->
<section aria-labelledby="equity-heading" class="mb-10">
  <h2 id="equity-heading" class="font-heading text-lg text-text-light dark:text-quartz mb-3 tracking-heading">
    Free, and runs on your own computer
  </h2>
  <p class="text-sm text-text-light dark:text-quartz leading-relaxed max-w-2xl">
    Jura Trace is free, open-source software. It is built for smaller teams handling
    sensitive material, such as human-rights documenters, investigative reporters and
    fact-checkers, and for photographers and cultural organisations who want to sign their
    own pictures. You need no account. Analysis runs on your own computer. Your files stay on
    your computer unless you choose a feature that sends one, such as reverse image search.
  </p>
</section>

<!-- Support development -->
<section aria-labelledby="support-heading" class="mb-8">
  <h2 id="support-heading" class="font-heading text-lg text-text-light dark:text-quartz mb-3 tracking-heading">
    Support development
  </h2>
  <p class="text-sm text-text-light dark:text-quartz leading-relaxed max-w-2xl mb-4">
    {DONATE_BODY_HELP}
  </p>
  <!-- Kept as a plain link: Button's href form does not pass target/rel yet. -->
  <a
    href={DONATE_URL}
    target="_blank"
    rel="noopener noreferrer"
    class="inline-flex items-center gap-1.5 px-5 py-2.5 min-h-[44px] rounded border text-sm font-medium transition-colors
           border-lapis/60 text-lapis dark:text-lapis-light hover:bg-lapis/10 hover:border-lapis
           focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-obsidian"
  >
    {DONATE_BUTTON_LABEL}
    <span class="sr-only">(opens in new tab)</span>
  </a>
</section>
