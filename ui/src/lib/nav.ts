// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * The app's main menu, in one place (W48-17 design pass, decision D3).
 *
 * The labels are the current ones on purpose. The menu names (Home,
 * Check, Protect, History, Settings, Help) and the main verb change in a
 * later step (P15), once Paul signs off the wording; that change belongs
 * here and nowhere else. Routes never change with the labels.
 *
 * `group` places an item: 'primary' items sit at the left of the desktop
 * header, 'secondary' items apart at the right (the design pass layout).
 * The mobile menu lists both, with a divider between the groups.
 */
export interface NavItem {
  href: string;
  label: string;
  title: string;
  group: 'primary' | 'secondary';
}

/** The main verb shown in the menu. Placeholder until P15. */
export const MAIN_VERB_LABEL = 'Verify';

export const NAV_ITEMS: readonly NavItem[] = [
  { href: '/', label: 'Dashboard', title: 'Overview and statistics', group: 'primary' },
  { href: '/protect', label: 'Protect', title: 'Sign content with Content Credentials', group: 'primary' },
  { href: '/verify', label: MAIN_VERB_LABEL, title: 'Check where a file comes from', group: 'primary' },
  { href: '/monitor', label: 'Monitor', title: 'Activity log and Watched Locations', group: 'primary' },
  { href: '/settings', label: 'Settings', title: 'Application preferences', group: 'secondary' },
  { href: '/help', label: 'Help', title: 'Documentation and guidance', group: 'secondary' },
];

/**
 * Whether a menu item is the current page. The start page matches only
 * itself; every other item also matches its sub-pages (/help/glossary).
 */
export function isNavActive(href: string, currentPath: string): boolean {
  if (href === '/') return currentPath === '/';
  return currentPath === href || currentPath.startsWith(href + '/');
}
