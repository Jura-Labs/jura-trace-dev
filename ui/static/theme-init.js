// SPDX-License-Identifier: AGPL-3.0-or-later
// Sets the theme before first paint (DES-030, W48-17): a saved choice wins,
// otherwise follow the system. A file, not an inline script, because the CSP
// allows scripts from 'self' only. +layout.svelte keeps it in step afterwards.
(function () {
  try {
    var stored = localStorage.getItem('jura-dark-mode');
    var dark = stored === null
      ? window.matchMedia('(prefers-color-scheme: dark)').matches
      : stored === 'true';
    document.documentElement.classList.toggle('dark', dark);
  } catch (e) {
    /* keep the class app.html sets */
  }
})();
