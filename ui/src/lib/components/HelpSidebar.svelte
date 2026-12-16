<script lang="ts" module>
  // The full list of help topics (DES-043, W48-17). The sidebar carries the
  // whole list; the help landing page only offers three task-led entry
  // points. The mobile tab strip in help/+layout.svelte reads the same list,
  // so the two cannot drift apart.
  export type HelpItem = { href: string; label: string; title: string };
  export type HelpSection = { groupLabel: string; items: HelpItem[] };

  export const helpSections: HelpSection[] = [
    {
      groupLabel: 'Overview',
      items: [
        { href: '/help',              label: 'Getting started', title: 'Introduction and first steps' },
        { href: '/help/how-it-works', label: 'How it works',    title: 'Plain-English guide for non-technical users' },
      ],
    },
    {
      groupLabel: 'Features',
      items: [
        { href: '/help/protect',            label: 'Protect',            title: 'Sign content with Content Credentials' },
        { href: '/help/bedrock-signing',    label: 'Signing modes',      title: 'Local Signing and what other tools show' },
        { href: '/help/verify',             label: 'Check',              title: 'Checking a file and reading the result' },
        { href: '/help/forensic-detectors', label: 'Detector reference', title: 'What each check looks for' },
        { href: '/help/format-support',     label: 'Format support',     title: 'Which file types Jura Trace can check and sign' },
        { href: '/help/monitor',            label: 'History',            title: 'Activity log and Watched Locations' },
        { href: '/help/settings',           label: 'Settings',           title: 'Configuration and deployment' },
      ],
    },
    {
      groupLabel: 'Understanding',
      items: [
        { href: '/help/methodology', label: 'How analysis works', title: 'Methodology and combined signal score computation' },
        { href: '/help/model-cards', label: 'Model cards',        title: 'What the two AI models were trained on' },
        { href: '/help/glossary',    label: 'Glossary',           title: 'Definitions of technical terms' },
        { href: '/help/personas',    label: 'Usage guides',       title: 'Workflows for different use cases' },
        { href: '/help/use-cases',      label: 'In your work',       title: 'Checking pictures in your work' },
        { href: '/help/what-a-picture-can-tell-you', label: 'What a picture shows', title: 'What a picture can and cannot tell you' },
        { href: '/help/faq-journalists', label: 'Questions: journalists', title: 'Questions from journalists and human-rights defenders' },
        { href: '/help/faq-creative',    label: 'Questions: creative',    title: 'Questions from the creative sector' },
      ],
    },
    {
      groupLabel: 'Compliance',
      items: [
        { href: '/help/berkeley-protocol', label: 'Berkeley Protocol',    title: 'How Jura Trace relates to the Berkeley Protocol' },
        { href: '/help/continuity',        label: 'Continuity promise',   title: 'Data portability and long-term availability commitments' },
        { href: '/help/compliance',        label: 'IT security summary',  title: 'Information security and data protection overview' },
        { href: '/help/compliance#dpia',   label: 'DPIA template',        title: 'Data Protection Impact Assessment guidance' },
        { href: '/help/open-source',       label: 'Open source licences', title: 'Licence notices and third-party attributions' },
      ],
    },
  ];

  /** Exact match for the index; prefix match for sub-routes. Hash links are never "current". */
  export function isHelpActive(href: string, currentPath: string): boolean {
    if (href.includes('#')) return false;
    if (href === '/help') {
      return currentPath === '/help' || currentPath === '/help/';
    }
    return currentPath === href || currentPath.startsWith(href + '/');
  }
</script>

<script lang="ts">
  let { currentPath }: { currentPath: string } = $props();
</script>

<nav aria-label="Help topics">
  {#each helpSections as section, i}
    <div class="mb-6">
      <!-- Section group label (names the list below for screen readers) -->
      <p id="help-group-{i}" class="px-2 mb-1 text-xs section-label select-none">
        {section.groupLabel}
      </p>

      <ul role="list" aria-labelledby="help-group-{i}">
        {#each section.items as item}
          <li>
            <a
              href={item.href}
              title={item.title}
              aria-current={isHelpActive(item.href, currentPath) ? 'page' : undefined}
              class="
                flex items-center min-h-[44px] px-2 py-1.5 rounded-r text-sm border-l-2
                transition-colors duration-150
                focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis
                focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-obsidian
                {isHelpActive(item.href, currentPath)
                  ? 'border-lapis dark:border-lapis-light text-lapis dark:text-lapis-light font-semibold bg-lapis/5 dark:bg-graphite-light'
                  : 'border-transparent text-flint-dark dark:text-flint-light hover:text-lapis dark:hover:text-lapis-light hover:bg-gray-50 dark:hover:bg-graphite-light/30'}
              "
            >
              {item.label}
            </a>
          </li>
        {/each}
      </ul>
    </div>
  {/each}
</nav>
