// SPDX-License-Identifier: AGPL-3.0-or-later
//
// The single source of Jura Trace colours (DES-050, W48-17).
// tailwind.config.js reads `colors` from here, and
// scripts/brand-palette.mjs writes the colour tables in
// docs/BRAND_GUIDELINES.md from `colors` and `roles`. Do not write hex
// values in routes or components: add a named shade here instead.

export const colors = {
        // ===== Jura Trace — Sanctuary Mineral Palette =====
        obsidian: {
          DEFAULT: '#1E2128',
          light: '#272B34',
          dark: '#161920'
        },
        graphite: {
          DEFAULT: '#272B34',
          light: '#2E3340',
          dark: '#1E2128'
        },
        quartz: {
          DEFAULT: '#EDEAE4',
          dark: '#D8D5CE'
        },
        flint: {
          DEFAULT: '#78756D',
          // Darker variant for light-mode secondary text.  Added 2026-04-24
          // after the Lighthouse audit found #78756D gave 4.4:1 contrast on
          // the #FAFAF7 surface — just below WCAG AA 4.5:1.  #5C5A55 yields
          // ~6.7:1 (comfortably above AA, approaches AAA) while staying in
          // the mineral family.  Used as `text-flint-dark` in every place
          // that previously used `text-flint` on a light surface.
          // Darkened again from #5C5A55 to #504E49 on 2026-12-09 after an
          // eye-check of the 1.3.0 build: secondary text passed 4.5:1 but
          // still read too light. #504E49 gives 8.0:1 on #FAFAF7 and 7.6:1
          // on gray-100, so body-size secondary text clears 7:1.
          dark: '#504E49',
          // Brightened from #9B9890 to #ABA8A0 on 2026-04-24 — Setup Wizard
          // (always-dark modal) was hitting 4.35:1 contrast against the
          // graphite-light panel bg, just below WCAG AA.  #ABA8A0 gives
          // ~5.4:1 there and ~7:1 on the standard obsidian dark surface.
          // Lightened again from #ABA8A0 to #B9B7B0 on 2026-12-09, same
          // eye-check: the grey was hard to read in dark mode. #B9B7B0
          // gives 8.0:1 on obsidian and 7.1:1 on graphite.
          light: '#B9B7B0'
        },
        lapis: {
          DEFAULT: '#376399',
          // Brightened from #5A85B5 to #7AA0CC on 2026-04-24 — same audit
          // pass.  text-lapis-light buttons in the Setup Wizard were 3.25:1
          // on graphite (passes AA Large but not AA Normal at text-xs).
          // #7AA0CC reaches ~4.7:1 on graphite while still reading clearly
          // as the lapis brand colour.
          light: '#7AA0CC',
          dark: '#2E5580'
        },
        malachite: {
          DEFAULT: '#5B8A5F',
          // Brightened from #6B8F5F to #7DA771 on 2026-04-24 — original
          // gave 4.38:1 contrast on obsidian dark surfaces, just below
          // WCAG AA 4.5:1.  #7DA771 reaches ~5.4:1 on obsidian while
          // staying within the malachite green family.
          light: '#7DA771',
          // Darkened from #4A7550 to #426847 on 2026-12-09. malachite-dark
          // text on a malachite/15 pill gave 4.3:1 on the cream surface and
          // 4.0:1 inside a tinted panel, below WCAG AA 4.5:1. #426847 gives
          // 5.2:1 and 4.8:1 there, and 6.1:1 on #FAFAF7.
          dark: '#426847'
        },
        amber: {
          DEFAULT: '#D4943A',
          light: '#E0AA5C',
          // Darkened from #B87D2E to #8C5F22 on 2026-04-24 — the rc.22
          // light-mode audit found amber-dark on cream surfaces gave only
          // 3.34:1 contrast, failing WCAG AA for normal text.  #8C5F22
          // gives ~5.3:1 on #FAFAF7 and ~4.7:1 on tinted amber/5
          // backgrounds, comfortably above the 4.5:1 threshold while
          // staying recognisably amber.
          // Nudged to #895D21 on 2026-12-09 when the light page background
          // moved to #F4F2ED: amber-dark on an amber/15 pill placed straight
          // on the page fell to 4.42:1. #895D21 gives 4.57:1 there.
          dark: '#895D21'
        },
        cinnabar: {
          DEFAULT: '#C45B52',
          // Brightened from #D47870 to #DD8C84 on 2026-04-24 — dark-mode
          // cinnabar/10 panel backgrounds gave 4.33:1 contrast against
          // the original cinnabar.light, just below WCAG AA 4.5:1.
          // #DD8C84 reaches ~4.7:1 on cinnabar/10 panels and ~6.0:1 on
          // the standard obsidian dark surface.
          light: '#DD8C84',
          dark: '#A84840'
        },
        // ===== Semantic aliases =====
        surface: {
          // Light page background. Moved from #FAFAF7 to #F4F2ED on
          // 2026-12-09 so white cards stand off the page (1.12:1, close to
          // graphite on obsidian at 1.14:1 in dark mode). Same warm hue,
          // between the old cream and quartz.
          light: '#F4F2ED',
          dark: '#1E2128'
        },
        text: {
          light: '#3A3832',
          dark: '#EDEAE4'
        },
        border: {
          // Light card border. Moved from #E8E6E0 (1.25:1 on white) to
          // #D8D5CE, then to #B0ADA4 on 2026-12-09 after two eye-checks:
          // 2.24:1 on white and 2.01:1 on the #F4F2ED page, so a card edge
          // is plainly visible. A warm grey in the flint family.
          // Decorative, so 3:1 does not apply.
          light: '#B0ADA4',
          dark: '#33312E'
        }
      };

/** What each token is for, as the brand document lists it. */
export const roles = [
  ['obsidian.DEFAULT', 'Background (dark mode)'],
  ['graphite.DEFAULT', 'Cards and surfaces (dark mode)'],
  ['graphite.light', 'Raised surfaces and dark borders'],
  ['quartz.DEFAULT', 'Primary text (dark mode)'],
  ['flint.light', 'Secondary text (dark mode)'],
  ['flint.dark', 'Secondary text (light mode)'],
  ['surface.light', 'Background (light mode)'],
  ['text.light', 'Primary text (light mode)'],
  ['border.light', 'Card borders (light mode)'],
  ['border.dark', 'Card borders (dark mode)'],
  ['lapis.DEFAULT', 'Links and actions (light mode)'],
  ['lapis.light', 'Links and actions (dark mode)'],
  ['malachite.dark', 'Supports authenticity (light mode)'],
  ['malachite.light', 'Supports authenticity (dark mode)'],
  ['amber.dark', 'Needs review (light mode)'],
  ['amber.light', 'Needs review (dark mode)'],
  ['cinnabar.dark', 'Concern or error (light mode)'],
  ['cinnabar.light', 'Concern or error (dark mode)'],
];
