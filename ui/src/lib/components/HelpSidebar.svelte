<script lang="ts">
  // Props
  let { currentPath }: { currentPath: string } = $props();

  // Sidebar navigation sections
  const sections = [
    {
      groupLabel: 'Overview',
      items: [
        { href: '/help',            label: 'Getting started',     title: 'Introduction and first steps' },
      ],
    },
    {
      groupLabel: 'Features',
      // Protect + Signing Modes restored 2026-04-28 alongside the
      // top-nav restoration — Validator evaluation phase complete.
      items: [
        { href: '/help/protect',         label: 'Protect',             title: 'Sign content with Content Credentials' },
        { href: '/help/bedrock-signing', label: 'Signing modes',       title: 'Local Signing and what other tools show' },
        { href: '/help/verify',          label: 'Verify',              title: 'Forensic analysis and trust scores' },
        { href: '/help/forensic-detectors', label: 'Detector reference', title: 'Per-detector reference guide' },
        { href: '/help/monitor',         label: 'Monitor',             title: 'Activity log and Watched Locations' },
        { href: '/help/settings',        label: 'Settings',            title: 'Configuration and deployment' },
      ],
    },
    {
      groupLabel: 'Understanding',
      items: [
        { href: '/help/how-it-works', label: 'How it works',       title: 'Plain-English guide for non-technical users' },
        { href: '/help/methodology',  label: 'How analysis works', title: 'Methodology and trust score computation' },
        { href: '/help/model-cards',  label: 'Model cards',        title: 'ML classifier training data and performance' },
        { href: '/help/glossary',     label: 'Glossary',           title: 'Definitions of technical terms' },
        { href: '/help/personas',     label: 'Usage guides',       title: 'Workflows for different use cases' },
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

  function isActive(href: string): boolean {
    // Exact match for the index; prefix match for sub-routes
    if (href === '/help') {
      return currentPath === '/help' || currentPath === '/help/';
    }
    return currentPath === href || currentPath.startsWith(href + '/');
  }
</script>

<nav aria-label="Help topics">
  {#each sections as section, i}
    <div class="mb-6">
      <!-- Section group label (names the list below for screen readers) -->
      <p
        id="help-group-{i}"
        class="px-2 mb-1 text-[0.65rem] section-label uppercase tracking-widest select-none"
      >
        {section.groupLabel}
      </p>

      <ul role="list" aria-labelledby="help-group-{i}">
        {#each section.items as item}
          <li>
            <a
              href={item.href}
              title={item.title}
              aria-current={isActive(item.href) ? 'page' : undefined}
              class="
                flex items-center min-h-[44px] px-2 py-1.5 rounded text-sm border-l-2
                transition-colors duration-150
                focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis
                focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-obsidian
                {isActive(item.href)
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
