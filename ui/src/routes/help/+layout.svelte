<script lang="ts">
  import { onMount } from 'svelte';
  import HelpSidebar, { helpSections, isHelpActive } from '$lib/components/HelpSidebar.svelte';

  let { children } = $props();

  // Mobile tab strip: the same topics as the sidebar, without in-page anchors.
  const mobileItems = helpSections.flatMap((s) => s.items).filter((i) => !i.href.includes('#'));

  // Track current path for sidebar active-link highlighting.
  // Uses window.location.pathname in SPA mode (no $app/state page store in static adapter).
  let currentPath = $state('/help');

  onMount(() => {
    currentPath = window.location.pathname;
  });
</script>

<!--
  Help section layout: two-column on desktop (sidebar + content),
  horizontal scrollable tab strip on mobile.
-->
<div class="flex flex-col md:flex-row gap-0 md:gap-10 min-h-[60vh]">

  <!-- Desktop sidebar -->
  <aside
    class="hidden md:block flex-none w-[200px] pt-1"
    aria-label="Help navigation panel"
  >
    <div class="sticky top-24">
      <HelpSidebar {currentPath} />
    </div>
  </aside>

  <!-- Mobile: horizontal scrollable nav strip -->
  <nav
    class="md:hidden overflow-x-auto -mx-6 px-6 pb-3 mb-6 border-b border-border-light dark:border-border-dark"
    aria-label="Help topics"
  >
    <ul role="list" class="flex gap-1 min-w-max">
      {#each mobileItems as item}
        <li>
          <a
            href={item.href}
            aria-current={isHelpActive(item.href, currentPath) ? 'page' : undefined}
            class="
              inline-flex items-center min-h-[44px] px-3 py-1 rounded text-sm whitespace-nowrap
              transition-colors duration-150
              focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis
              focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-obsidian
              {isHelpActive(item.href, currentPath)
                ? 'text-lapis dark:text-lapis-light font-medium bg-lapis/5 dark:bg-graphite-light'
                : 'muted-help hover:text-lapis dark:hover:text-lapis-light'}
            "
          >
            {item.label}
          </a>
        </li>
      {/each}
    </ul>
  </nav>

  <!-- Main content area -->
  <div class="flex-1 min-w-0">
    {@render children()}
  </div>
</div>
