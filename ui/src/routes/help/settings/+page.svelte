<script lang="ts">
  import PageHeader from '$lib/components/ui/PageHeader.svelte';
  // No reactive state needed — this is a static help page.
  // Section IDs are used for deep linking from contextual help buttons.

  // Commands for section 6, kept here so that PowerShell braces are not
  // read as Svelte expressions. Each line runs as written, with no comment
  // on it, so it can be copied whole. They never contain a key: set-key
  // asks for it, which keeps it out of the shell history (W48-17).
  const MAC_FIRST = [
    '"/Applications/Jura Trace.app/Contents/MacOS/jura" auth set-key -',
    '"/Applications/Jura Trace.app/Contents/MacOS/jura" auth status',
    '"/Applications/Jura Trace.app/Contents/MacOS/jura" verify ~/Desktop/photo.jpg',
  ].join('\n');
  const WIN_FIRST = [
    '$jura = "$env:LOCALAPPDATA\\Jura Trace\\jura.exe"',
    'if (-not (Test-Path $jura)) { $jura = "$env:ProgramFiles\\Jura Trace\\jura.exe" }',
    '& $jura auth set-key -',
    '& $jura auth status',
    '& $jura verify "$HOME\\Desktop\\photo.jpg"',
  ].join('\n');
  const LINUX_FIRST = [
    'jura auth set-key -',
    'jura auth status',
    'jura verify ~/Desktop/photo.jpg',
  ].join('\n');
  const MAC_ONE_STEP = '"/Applications/Jura Trace.app/Contents/MacOS/jura" auth setup';
  const WIN_ONE_STEP = '& $jura auth setup';
  const LINUX_ONE_STEP = 'jura auth setup';
  const MAC_PATH = [
    'sudo mkdir -p /usr/local/bin',
    'sudo ln -sf "/Applications/Jura Trace.app/Contents/MacOS/jura" /usr/local/bin/jura',
    'sudo ln -sf "/Applications/Jura Trace.app/Contents/MacOS/jura-trace-api" /usr/local/bin/jura-trace-api',
  ].join('\n');
  const WIN_PATH = [
    '$dir = Split-Path $jura',
    '$user = [Environment]::GetEnvironmentVariable("Path", "User")',
    '[Environment]::SetEnvironmentVariable("Path", "$user;$dir", "User")',
  ].join('\n');
  const UNIX_FOLDER = 'jura verify ~/Pictures/case --format ndjson > results.ndjson';
  const WIN_FOLDER =
    '& $jura verify "$HOME\\Pictures\\case" --format ndjson | Out-File results.ndjson -Encoding utf8';
</script>

<!-- ── Page header ────────────────────────────────────────────────── -->
<PageHeader title="Application settings" description="The Settings page lets you check service health, choose where your local database is stored, set network access and signing, and review licence and version information." />

<!-- Earth-line divider -->
<div class="earth-line mb-8" role="separator" aria-hidden="true"></div>

<p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-8">
  Settings has five groups, with links to each at the side:
  <strong class="text-text-light dark:text-text-dark">Analysis</strong> (service status, analysis preferences, setup wizard),
  <strong class="text-text-light dark:text-text-dark">Signing</strong> (who you sign as),
  <strong class="text-text-light dark:text-text-dark">Privacy and network</strong> (network access, reverse image search, API keys),
  <strong class="text-text-light dark:text-text-dark">Data and backups</strong> (database location, backup and restore, delete data) and
  <strong class="text-text-light dark:text-text-dark">About</strong> (version and updates, newsletter and support).
  The sections below explain each setting.
</p>

<!-- ── Table of contents ───────────────────────────────────────────── -->
<nav aria-label="Page contents" class="mb-10">
  <p class="text-xs section-label mb-3">
    On this page
  </p>
  <ol class="space-y-1 text-sm">
    <li>
      <a href="#service-status"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        1. Service status
      </a>
    </li>
    <li>
      <a href="#database"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        2. Database location
      </a>
    </li>
    <li>
      <a href="#about"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        3. About
      </a>
    </li>
    <li>
      <a href="#setup-wizard"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        4. Setup wizard
      </a>
    </li>
    <li>
      <a href="#auto-updater"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        5. Updates
      </a>
    </li>
    <li>
      <a href="#api-keys"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        6. API keys and the command line
      </a>
    </li>
    <li>
      <a href="#reverse-image-search"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        7. Reverse image search
      </a>
    </li>
    <li>
      <a href="#network-access"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        8. Network access
      </a>
    </li>
    <li>
      <a href="#signing-mode"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        9. Signing mode
      </a>
    </li>
  </ol>
</nav>

<!-- ══════════════════════════════════════════════════════════════════
     1. Service status
     ══════════════════════════════════════════════════════════════════ -->
<section id="service-status" class="mb-12" aria-labelledby="heading-service-status">
  <h2 id="heading-service-status" class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    1. Service status
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    The Service status panel shows the current availability of the Analysis Engine,
    which powers the forensic pipeline. Most image checks on the Check page, and the
    invisible watermark on the Protect page, need the Analysis Engine to be running.
  </p>

  <div class="space-y-5 mb-6">

    <div>
      <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-2">
        Analysis services
      </h3>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-3">
        This indicator shows the status of the Analysis Engine, which runs locally on
        the 127.0.0.1 loopback interface. The Analysis Engine runs the image checks
        that look at the pixels: the 10 that run by themselves in a Deep check of a JPEG
        (ELA, noise, copy-move, the AI classifier, the AI image comparison, JPEG ghost,
        regional ELA, colour temperature, DCT and Fourier) and the 3 you start yourself
        (neighbouring pixels, shadow consistency, splice boundary). The camera metadata
        check, the PDF details check and Content Credentials are read in the app itself.
      </p>
      <div class="overflow-x-auto">
        <table class="w-full text-sm border-collapse">
          <thead>
            <tr class="border-b border-border-light dark:border-border-dark">
              <th class="text-left py-2 pr-4 text-text-light dark:text-text-dark font-semibold">Status</th>
              <th class="text-left py-2 text-text-light dark:text-text-dark font-semibold">Meaning</th>
            </tr>
          </thead>
          <tbody class="muted-help">
            <tr class="border-b border-border-light/50 dark:border-border-dark/50">
              <td class="py-2 pr-4 font-semibold text-text-light dark:text-quartz">Ready</td>
              <td class="py-2">The Analysis Engine is running and responding. Forensic analysis is available. The panel lists its version and the checks it offers.</td>
            </tr>
            <tr class="border-b border-border-light/50 dark:border-border-dark/50">
              <td class="py-2 pr-4 font-semibold text-text-light dark:text-quartz">Connecting</td>
              <td class="py-2">The Analysis Engine is starting, with a count of the seconds so far. Straight after installing, starting can take 1 to 2 minutes. Content Credentials and metadata checks work meanwhile.</td>
            </tr>
            <tr class="border-b border-border-light/50 dark:border-border-dark/50">
              <td class="py-2 pr-4 font-semibold text-text-light dark:text-quartz">Initialising</td>
              <td class="py-2">The engine has started but has not yet reported what it can do. This usually lasts a moment.</td>
            </tr>
            <tr>
              <td class="py-2 pr-4 font-semibold text-text-light dark:text-quartz">Not running</td>
              <td class="py-2">The Analysis Engine did not start or is not responding. The forensic and AI checks do not run during a check. Content Credentials and metadata checks still work.</td>
            </tr>
          </tbody>
        </table>
      </div>
    </div>

    <div>
      <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-2">
        On Home and Check
      </h3>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
        A short status line at the top of Home and Check shows the same thing. It reads
        <strong class="text-text-light dark:text-text-dark">Starting the Analysis Engine</strong>
        in grey until the engine answers,
        <strong class="text-text-light dark:text-text-dark">Analysis Engine running</strong>
        in green once it does, and
        <strong class="text-text-light dark:text-text-dark">Analysis Engine not running</strong>
        in red when it has stopped or did not start.
      </p>
    </div>

  </div>

  <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-3">
    What to do when the Analysis Engine is not running
  </h3>

  <div class="space-y-3 mb-4">

    <div>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
        The Analysis Engine starts automatically when you launch Jura Trace. If it shows as
        <strong class="text-text-light dark:text-text-dark">Not running</strong>, try restarting
        the application. The Engine binds to a free local port chosen at startup, so port
        conflicts are unlikely. Once the service is running, click
        <strong class="text-text-light dark:text-text-dark">Refresh</strong> in the Service
        Status panel to confirm the connection.
      </p>
    </div>

  </div>

  <!-- Callout: refresh -->
  <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-4">
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
      <strong class="text-text-light dark:text-text-dark">Tip:</strong>
      The Service status panel changes by itself when the engine starts or stops. Click
      <strong class="text-text-light dark:text-text-dark">Refresh</strong>
      to ask the engine again and update its list of checks.
    </p>
  </div>
</section>

<!-- ══════════════════════════════════════════════════════════════════
     2. Database location
     ══════════════════════════════════════════════════════════════════ -->
<section id="database" class="mb-12" aria-labelledby="heading-database">
  <h2 id="heading-database" class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    2. Database location
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    Jura Trace stores all asset records, fingerprints, check history, and audit
    logs in a single SQLite database file named
    <span class="font-mono text-xs bg-graphite/60 dark:bg-graphite-light/20 px-1 py-0.5 rounded">jura_trace.db</span>.
    The current file path is shown at the top of the Database location section.
  </p>

  <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-3">
    Default locations
  </h3>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-3">
    Unless you have moved the database, it lives in the application's data directory for
    your platform:
  </p>

  <div class="overflow-x-auto mb-6">
    <table class="w-full text-sm border-collapse">
      <thead>
        <tr class="border-b border-border-light dark:border-border-dark">
          <th class="text-left py-2 pr-4 text-text-light dark:text-text-dark font-semibold">Platform</th>
          <th class="text-left py-2 text-text-light dark:text-text-dark font-semibold">Default path</th>
        </tr>
      </thead>
      <tbody class="muted-help">
        <tr class="border-b border-border-light/50 dark:border-border-dark/50">
          <td class="py-2 pr-4 font-semibold">macOS</td>
          <td class="py-2 font-mono text-xs break-all">~/Library/Application Support/org.juralabs.trace/jura_trace.db</td>
        </tr>
        <tr class="border-b border-border-light/50 dark:border-border-dark/50">
          <td class="py-2 pr-4 font-semibold">Windows</td>
          <td class="py-2 font-mono text-xs break-all">%APPDATA%\org.juralabs.trace\jura_trace.db</td>
        </tr>
        <tr>
          <td class="py-2 pr-4 font-semibold">Linux</td>
          <td class="py-2 font-mono text-xs break-all">~/.local/share/org.juralabs.trace/jura_trace.db</td>
        </tr>
      </tbody>
    </table>
  </div>

  <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-3">
    Path resolution priority
  </h3>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-3">
    Jura Trace resolves the database path in the following order of precedence. The first
    valid path found is used:
  </p>

  <ol class="space-y-3 mb-6">
    <li class="flex gap-3 text-sm text-text-light dark:text-quartz leading-relaxed">
      <span class="flex-none w-6 h-6 rounded-full bg-lapis/10 dark:bg-lapis/15 text-lapis dark:text-lapis-light text-xs font-semibold flex items-center justify-center">1</span>
      <span>
        <strong class="text-text-light dark:text-text-dark">Environment variable:</strong>
        if the
        <span class="font-mono text-xs bg-graphite/60 dark:bg-graphite-light/20 px-1 py-0.5 rounded">JURA_DB_PATH</span>
        environment variable is set to a valid file path, that path is used. Useful for
        scripted or institutional deployments.
      </span>
    </li>
    <li class="flex gap-3 text-sm text-text-light dark:text-quartz leading-relaxed">
      <span class="flex-none w-6 h-6 rounded-full bg-lapis/10 dark:bg-lapis/15 text-lapis dark:text-lapis-light text-xs font-semibold flex items-center justify-center">2</span>
      <span>
        <strong class="text-text-light dark:text-text-dark">Config file:</strong>
        if a
        <span class="font-mono text-xs bg-graphite/60 dark:bg-graphite-light/20 px-1 py-0.5 rounded">config.json</span>
        file in the application data directory contains a
        <span class="font-mono text-xs bg-graphite/60 dark:bg-graphite-light/20 px-1 py-0.5 rounded">db_path</span>
        key pointing to a valid file, that path is used. This file is written
        automatically when you change the database location via the Settings page.
      </span>
    </li>
    <li class="flex gap-3 text-sm text-text-light dark:text-quartz leading-relaxed">
      <span class="flex-none w-6 h-6 rounded-full bg-lapis/10 dark:bg-lapis/15 text-lapis dark:text-lapis-light text-xs font-semibold flex items-center justify-center">3</span>
      <span>
        <strong class="text-text-light dark:text-text-dark">Default:</strong>
        <span class="font-mono text-xs bg-graphite/60 dark:bg-graphite-light/20 px-1 py-0.5 rounded">jura_trace.db</span>
        in the platform application data directory, as shown in the table above.
      </span>
    </li>
  </ol>

  <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-3">
    Moving the database
  </h3>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    You may want to move the database to a different location (for example, to a shared
    network drive accessible to colleagues, or to a directory governed by your
    institution's backup policy).
  </p>

  <ol class="space-y-4 mb-6">
    <li class="flex gap-3 text-sm text-text-light dark:text-quartz leading-relaxed">
      <span class="flex-none w-6 h-6 rounded-full bg-lapis/10 dark:bg-lapis/15 text-lapis dark:text-lapis-light text-xs font-semibold flex items-center justify-center">1</span>
      <span>
        Click <strong class="text-text-light dark:text-text-dark">Change location</strong>
        in the Database location section.
      </span>
    </li>
    <li class="flex gap-3 text-sm text-text-light dark:text-quartz leading-relaxed">
      <span class="flex-none w-6 h-6 rounded-full bg-lapis/10 dark:bg-lapis/15 text-lapis dark:text-lapis-light text-xs font-semibold flex items-center justify-center">2</span>
      <span>
        Select the destination folder in the file picker. Jura Trace will use the name
        <span class="font-mono text-xs bg-graphite/60 dark:bg-graphite-light/20 px-1 py-0.5 rounded">jura_trace.db</span>
        in the chosen folder.
      </span>
    </li>
    <li class="flex gap-3 text-sm text-text-light dark:text-quartz leading-relaxed">
      <span class="flex-none w-6 h-6 rounded-full bg-lapis/10 dark:bg-lapis/15 text-lapis dark:text-lapis-light text-xs font-semibold flex items-center justify-center">3</span>
      <span>
        Jura Trace copies the existing database to the new location, checks the copy is
        intact, then updates
        <span class="font-mono text-xs bg-graphite/60 dark:bg-graphite-light/20 px-1 py-0.5 rounded">config.json</span>
        to point to the new path. The original file remains in place until the move is
        confirmed.
      </span>
    </li>
    <li class="flex gap-3 text-sm text-text-light dark:text-quartz leading-relaxed">
      <span class="flex-none w-6 h-6 rounded-full bg-lapis/10 dark:bg-lapis/15 text-lapis dark:text-lapis-light text-xs font-semibold flex items-center justify-center">4</span>
      <span>
        Restart the application for the new path to take full effect. Jura Trace will
        open the database at the new location on startup.
      </span>
    </li>
  </ol>

  <!-- Callout: backup -->
  <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-4">
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
      <strong class="text-text-light dark:text-text-dark">Back up your database regularly.</strong>
      The
      <span class="font-mono text-xs bg-graphite/60 dark:bg-graphite-light/20 px-1 py-0.5 rounded">jura_trace.db</span>
      file contains your entire asset catalogue, fingerprint records, check history,
      and audit log. It is a single file and can be copied to any backup destination
      whilst Jura Trace is closed.
    </p>
  </div>
</section>

<!-- ══════════════════════════════════════════════════════════════════
     3. About
     ══════════════════════════════════════════════════════════════════ -->
<section id="about" class="mb-12" aria-labelledby="heading-about">
  <h2 id="heading-about" class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    3. About
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-6">
    Version and updates, in the About group, shows the installed version and the licence.
  </p>

  <dl class="space-y-4">
    <div>
      <dt class="text-sm font-semibold text-text-light dark:text-text-dark">Application</dt>
      <dd class="mt-1 text-sm text-text-light dark:text-quartz leading-relaxed">Jura Trace</dd>
    </div>
    <div>
      <dt class="text-sm font-semibold text-text-light dark:text-text-dark">Developer</dt>
      <dd class="mt-1 text-sm text-text-light dark:text-quartz leading-relaxed">
        Jura Labs CIC (UK),
        <span class="font-mono text-xs bg-graphite/60 dark:bg-graphite-light/20 px-1 py-0.5 rounded">juralabs.org</span>
      </dd>
    </div>
    <div>
      <dt class="text-sm font-semibold text-text-light dark:text-text-dark">Licence</dt>
      <dd class="mt-1 text-sm text-text-light dark:text-quartz leading-relaxed">
        AGPL-3.0-or-later. You may use, study, modify, and redistribute this software
        for any purpose, provided you comply with the AGPL's terms (notably its
        source-disclosure requirement for hosted/network deployments). See the
        <span class="font-mono text-xs bg-graphite/60 dark:bg-graphite-light/20 px-1 py-0.5 rounded">LICENSE</span>
        and
        <span class="font-mono text-xs bg-graphite/60 dark:bg-graphite-light/20 px-1 py-0.5 rounded">NOTICE</span>
        files for full terms.
      </dd>
    </div>
    <div>
      <dt class="text-sm font-semibold text-text-light dark:text-text-dark">Version</dt>
      <dd class="mt-1 text-sm text-text-light dark:text-quartz leading-relaxed">
        The current version number is shown in the Settings page. To report a bug or
        request a feature, visit the project repository or contact
        <span class="font-mono text-xs bg-graphite/60 dark:bg-graphite-light/20 px-1 py-0.5 rounded">juralabs.org</span>.
      </dd>
    </div>
  </dl>

  <!-- Callout: local-first reminder -->
  <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-4 mt-6">
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
      <strong class="text-text-light dark:text-text-dark">Local-first by design.</strong>
      Jura Trace sends no telemetry or usage data. Analysis runs on this computer. The few
      optional connections are listed under
      <a href="#network-access" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">Network access</a>.
    </p>
  </div>
</section>

<!-- ══════════════════════════════════════════════════════════════════
     4. Setup wizard
     ══════════════════════════════════════════════════════════════════ -->
<section id="setup-wizard" class="mb-12" aria-labelledby="heading-setup-wizard">
  <h2 id="heading-setup-wizard" class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    4. Setup wizard
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    The Setup wizard runs automatically the first time you launch Jura Trace. It steps
    through a series of service checks to confirm that everything required for analysis
    is available on your device before you begin working.
  </p>

  <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-3">
    What the wizard checks
  </h3>

  <div class="space-y-4 mb-6">

    <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-5">
      <p class="text-sm font-semibold text-text-light dark:text-text-dark mb-2">
        Step 1: Analysis Engine
      </p>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
        Confirms the bundled Analysis Engine (Python sidecar) is running and responding on
        the 127.0.0.1 loopback interface. The Analysis Engine is started automatically at
        launch; this step checks that the startup completed successfully.
      </p>
    </div>

    <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-5">
      <p class="text-sm font-semibold text-text-light dark:text-text-dark mb-2">
        Step 2: Ready
      </p>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
        Summarises the results of all checks. Green items are ready. Items with warnings
        can be resolved before you continue, or skipped. Jura Trace will operate with the
        services that are available.
      </p>
    </div>

  </div>

  <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-3">
    Re-running the wizard
  </h3>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    The wizard runs once, on first launch. To run it again (for example, after reinstalling
    or upgrading Jura Trace), use the button in the Setup wizard section of Settings. Your
    database and asset records are not affected.
  </p>
</section>

<!-- ══════════════════════════════════════════════════════════════════
     5. Updates
     ══════════════════════════════════════════════════════════════════ -->
<section id="auto-updater" class="mb-12" aria-labelledby="heading-auto-updater">
  <h2 id="heading-auto-updater" class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    5. Updates
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-6">
    Jura Trace can check for and apply updates. It asks juralabs.org first and GitHub
    Releases if that fails. No account or registration is required.
  </p>

  <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-3">
    Checking for updates
  </h3>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    Click <strong class="text-text-light dark:text-text-dark">Check for updates</strong>
    in the Settings page. Jura Trace asks juralabs.org, or GitHub Releases if that fails,
    whether a newer stable release is available.
  </p>

  <ul class="space-y-3 mb-6 text-sm text-text-light dark:text-quartz leading-relaxed">
    <li class="flex gap-2">
      <span class="text-lapis dark:text-lapis-light flex-none">→</span>
      <span>If an update is available, a prompt appears with the new version number and the option to download and install.</span>
    </li>
    <li class="flex gap-2">
      <span class="text-lapis dark:text-lapis-light flex-none">→</span>
      <span>The update is downloaded in the background and applied when you confirm. Jura Trace will restart automatically to complete the installation.</span>
    </li>
    <li class="flex gap-2">
      <span class="text-lapis dark:text-lapis-light flex-none">→</span>
      <span>If no update is available, a brief confirmation message confirms you are on the latest version.</span>
    </li>
  </ul>

  <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-3">
    RC and pre-release builds
  </h3>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    Release candidate (RC) and alpha builds are not included in the automatic update
    channel. If you are running an RC build, the updater will not offer a newer RC; it
    will only prompt when a full stable release is published. To move between pre-release
    builds, download the installer directly from the GitHub releases page.
  </p>

  <!-- Callout: update safety -->
  <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-4">
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
      <strong class="text-text-light dark:text-text-dark">Your data is not affected by updates.</strong>
      The application database, asset records, and fingerprint history are stored
      separately from the application binary. Updating Jura Trace does not modify or
      remove any of your data.
    </p>
  </div>
</section>

<!-- ══════════════════════════════════════════════════════════════════
     6. API keys and the command line (v1.2.0)
     ══════════════════════════════════════════════════════════════════ -->
<section id="api-keys" class="mb-12" aria-labelledby="heading-api-keys">
  <h2 id="heading-api-keys" class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    6. API keys and the command line
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    This section is for people who use a terminal or write scripts. You do not need it to use
    Jura Trace.
  </p>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    While Jura Trace is open, it also answers on <code>http://127.0.0.1:8300</code>, a REST
    API that runs the same analysis as the app, on this machine. Nothing is sent anywhere else.
    Other programs on this computer can use it, but only with a key you have made.
  </p>

  <ul class="space-y-3 mb-6 text-sm text-text-light dark:text-quartz leading-relaxed">
    <li class="flex gap-2">
      <span class="text-lapis dark:text-lapis-light flex-none">→</span>
      <span><strong class="text-text-light dark:text-text-dark">Create a key</strong> in Settings, API keys. It is shown once; copy it then. Only a fingerprint of it is stored.</span>
    </li>
    <li class="flex gap-2">
      <span class="text-lapis dark:text-lapis-light flex-none">→</span>
      <span><strong class="text-text-light dark:text-text-dark">Revoke a key</strong> when the program that used it no longer needs it. Requests with a revoked key are refused at once.</span>
    </li>
    <li class="flex gap-2">
      <span class="text-lapis dark:text-lapis-light flex-none">→</span>
      <span><strong class="text-text-light dark:text-text-dark">The rate limit</strong> is how many requests a minute the key may make. 100 suits most uses.</span>
    </li>
    <li class="flex gap-2">
      <span class="text-lapis dark:text-lapis-light flex-none">→</span>
      <span><strong class="text-text-light dark:text-text-dark">Lost a key?</strong> It cannot be shown again. Make a new one, give it to the program that used the old one, then revoke the old one. If you stored it with <code>jura auth set-key</code>, <code>jura auth show-key --reveal</code> prints it.</span>
    </li>
  </ul>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    A program sends the key in a request header:
    <code>Authorization: Bearer jt_...</code> (the full key in place of the dots).
  </p>

  <h3 id="cli-commands" class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-2 scroll-mt-24">
    The command line
  </h3>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    Two command-line programs are installed beside the app: <code>jura</code>, which sends files
    to Jura Trace and prints what it found, and <code>jura-trace-api</code>, which runs the same
    analysis without this window, for machines nobody sits at.
  </p>

  <div class="overflow-x-auto mb-4">
    <table class="w-full text-sm text-left text-text-light dark:text-quartz">
      <caption class="sr-only">Where the command-line programs are installed</caption>
      <thead>
        <tr class="border-b border-border-light dark:border-border-dark">
          <th scope="col" class="py-2 pr-4 font-semibold">System</th>
          <th scope="col" class="py-2 font-semibold">Folder</th>
        </tr>
      </thead>
      <tbody>
        <tr class="border-b border-border-light dark:border-border-dark">
          <td class="py-2 pr-4">macOS</td>
          <td class="py-2"><code>/Applications/Jura Trace.app/Contents/MacOS/</code></td>
        </tr>
        <tr class="border-b border-border-light dark:border-border-dark">
          <td class="py-2 pr-4">Windows</td>
          <td class="py-2"><code>%LOCALAPPDATA%\Jura Trace\</code> (the setup file), or <code>%ProgramFiles%\Jura Trace\</code> if the .msi installed it there</td>
        </tr>
        <tr class="border-b border-border-light dark:border-border-dark">
          <td class="py-2 pr-4">Linux (.deb)</td>
          <td class="py-2"><code>/usr/bin/</code>, already on your PATH</td>
        </tr>
        <tr>
          <td class="py-2 pr-4">Linux server download</td>
          <td class="py-2">The folder you unpacked; type <code>./jura</code> there</td>
        </tr>
      </tbody>
    </table>
  </div>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    On macOS and Windows these folders are not on your PATH (the list of folders a terminal
    looks in), so typing <code>jura</code> on its own gives "command not found". The commands
    below use the full path, so they work straight after installing. To open a terminal: on
    macOS, open Terminal from Applications, Utilities; on Windows, search the Start menu for
    PowerShell.
  </p>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-2">
    With the app open and a key from Settings, run these lines one at a time. The <code>set-key</code> line asks
    for the key: paste it and press Enter. It is stored in your system's key store, not in the
    terminal's history. Put your own file in place of the photo path; dragging a file onto the
    terminal window types its path.
  </p>

  <h4 class="text-sm font-semibold text-text-light dark:text-text-dark mb-1">macOS (Terminal)</h4>
  <pre class="text-xs bg-white dark:bg-graphite rounded border border-border-light dark:border-border-dark p-3 mb-4 overflow-x-auto"><code>{MAC_FIRST}</code></pre>

  <h4 class="text-sm font-semibold text-text-light dark:text-text-dark mb-1">Windows (PowerShell)</h4>
  <pre class="text-xs bg-white dark:bg-graphite rounded border border-border-light dark:border-border-dark p-3 mb-4 overflow-x-auto"><code>{WIN_FIRST}</code></pre>
  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    The two lines that set <code>$jura</code> find <code>jura.exe</code> in either install folder. In a new PowerShell
    window, run them again before the others.
  </p>

  <h4 class="text-sm font-semibold text-text-light dark:text-text-dark mb-1">Linux (.deb)</h4>
  <pre class="text-xs bg-white dark:bg-graphite rounded border border-border-light dark:border-border-dark p-3 mb-4 overflow-x-auto"><code>{LINUX_FIRST}</code></pre>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-2">
    <strong class="text-text-light dark:text-text-dark">In one step, with no copying.</strong>
    Instead of making a key in Settings, this line makes one, stores it for <code>jura</code> and
    checks that the app accepts it, so the key is never on screen. It is listed in Settings, API
    keys, under this computer's name. On macOS:
  </p>
  <pre class="text-xs bg-white dark:bg-graphite rounded border border-border-light dark:border-border-dark p-3 mb-4 overflow-x-auto"><code>{MAC_ONE_STEP}</code></pre>
  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-2">On Windows, after the two <code>$jura</code> lines above:</p>
  <pre class="text-xs bg-white dark:bg-graphite rounded border border-border-light dark:border-border-dark p-3 mb-4 overflow-x-auto"><code>{WIN_ONE_STEP}</code></pre>
  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-2">On Linux with the .deb:</p>
  <pre class="text-xs bg-white dark:bg-graphite rounded border border-border-light dark:border-border-dark p-3 mb-4 overflow-x-auto"><code>{LINUX_ONE_STEP}</code></pre>

  <h4 class="text-sm font-semibold text-text-light dark:text-text-dark mb-1">Checking a folder of pictures</h4>
  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-2">
    Give <code>jura verify</code> a folder and it checks each picture or PDF in it, one at a
    time; add <code>--recursive</code> to include its subfolders. Patterns such as
    <code>*.jpg</code> work too, in every terminal. Other files are skipped, and a summary at the
    end says how many were done, failed or skipped. Each file gets one line in
    <code>results.ndjson</code> (after adding <code>jura</code> to your PATH, below, or with the
    full path in place of <code>jura</code>):
  </p>
  <pre class="text-xs bg-white dark:bg-graphite rounded border border-border-light dark:border-border-dark p-3 mb-4 overflow-x-auto"><code>{UNIX_FOLDER}</code></pre>
  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-2">
    On Windows, after the two <code>$jura</code> lines above. <code>Out-File</code> keeps the
    results readable by other tools:
  </p>
  <pre class="text-xs bg-white dark:bg-graphite rounded border border-border-light dark:border-border-dark p-3 mb-4 overflow-x-auto"><code>{WIN_FOLDER}</code></pre>

  <h4 class="text-sm font-semibold text-text-light dark:text-text-dark mb-1">Typing <code>jura</code> on its own</h4>
  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-2">
    To add the programs to your PATH once. On macOS this asks for your password:
  </p>
  <pre class="text-xs bg-white dark:bg-graphite rounded border border-border-light dark:border-border-dark p-3 mb-4 overflow-x-auto"><code>{MAC_PATH}</code></pre>
  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-2">
    On Windows, after the two <code>$jura</code> lines above, then open a new PowerShell window:
  </p>
  <pre class="text-xs bg-white dark:bg-graphite rounded border border-border-light dark:border-border-dark p-3 mb-4 overflow-x-auto"><code>{WIN_PATH}</code></pre>
  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    After that, <code>jura --version</code> works in a new terminal, and so do the commands above
    with <code>jura</code> in place of the full path.
  </p>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    <code>jura verify</code> exits 0 whenever an analysis was produced, even a low-trust one, so
    a script can tell a finished analysis from a failure. <code>jura verify --help</code> lists
    the options for acting on the result, and <code>jura --help</code> lists everything else.
  </p>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-6">
    <code>jura-trace-api</code> is for machines without the app. On a computer where the app is
    open, use the app: running both starts a second analysis engine, which an 8 GB laptop may not
    have the memory for.
  </p>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-6" id="api-without-a-key">
    <strong class="text-text-light dark:text-text-dark">Without a key (v1.3.0).</strong>
    Settings, API keys has a switch, off unless you turn it on: <em>Let programs on this computer
    use the API without a key</em>. With it on, <code>jura verify</code> and your own scripts can
    check files with no key; a script sends an <code>X-Jura-Client</code> header naming itself,
    for example <code>curl -H "X-Jura-Client: my-script" -F file=@photo.jpg
    http://127.0.0.1:8300/api/v1/verify</code>. So can any other program on this computer, and anyone else who has an
    account on it, so leave it off on a shared computer. Those checks are not saved to History.
    Checking a web address, signing, keys and settings still need a key. Web pages cannot use the
    API, with the switch on or off.
  </p>

  <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-4">
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
      <strong class="text-text-light dark:text-text-dark">A key is a password.</strong>
      Anyone with it can run analyses and sign files as this installation, from this computer.
      Keep it out of shared scripts and screenshots, and revoke it if it is exposed.
    </p>
  </div>
</section>

<!-- ══════════════════════════════════════════════════════════════════
     7. Reverse image search (B3)
     ══════════════════════════════════════════════════════════════════ -->
<section id="reverse-image-search" class="mb-12" aria-labelledby="heading-reverse-image-search">
  <h2 id="heading-reverse-image-search" class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    7. Reverse image search
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    Reverse image search on the Check page looks for other pages on the web that show an
    image. It uses Google Cloud Vision with your own API key. Jura Trace does not provide a
    key, and Jura Labs does not see your searches.
  </p>

  <ul class="space-y-3 mb-6 text-sm text-text-light dark:text-quartz leading-relaxed">
    <li class="flex gap-2">
      <span class="text-lapis dark:text-lapis-light flex-none">→</span>
      <span><strong class="text-text-light dark:text-text-dark">Get a key</strong> in the Google Cloud console: choose or create a project, turn on the Cloud Vision API, then create an API key under APIs and Services, Credentials. Restrict the key to the Cloud Vision API. Google asks for billing details and may charge your account for searches.</span>
    </li>
    <li class="flex gap-2">
      <span class="text-lapis dark:text-lapis-light flex-none">→</span>
      <span><strong class="text-text-light dark:text-text-dark">Save the key</strong> in Settings, Reverse image search. It is kept in your operating system's key store (Keychain on macOS, Credential Manager on Windows, Secret Service on Linux), not in Jura Trace's files, and it is never shown again. On Linux without a Secret Service, such as GNOME Keyring or KWallet, a key cannot be saved. If the key store cannot be used, the message names the store on your computer and what to try, such as unlocking your login keychain on a Mac or restarting Jura Trace on Windows.</span>
    </li>
    <li class="flex gap-2">
      <span class="text-lapis dark:text-lapis-light flex-none">→</span>
      <span><strong class="text-text-light dark:text-text-dark">Replace or remove the key</strong> in the same place. Removing it stops reverse image search until you add a key again.</span>
    </li>
    <li class="flex gap-2">
      <span class="text-lapis dark:text-lapis-light flex-none">→</span>
      <span><strong class="text-text-light dark:text-text-dark">Searching needs Enhanced mode</strong>, in Settings, Network access. Jura Trace asks before every search, allows 50 searches a day, and Google accepts images up to 7 MB.</span>
    </li>
    <li class="flex gap-2">
      <span class="text-lapis dark:text-lapis-light flex-none">→</span>
      <span><strong class="text-text-light dark:text-text-dark">What is sent</strong> is a copy of the image. Jura Trace removes the location, camera serial numbers and Content Credentials from the copy. The picture, any caption, the time it was taken and the camera model still go. If they cannot be removed, nothing is sent. Your file is not changed.</span>
    </li>
  </ul>

  <h3 id="ris-costs" class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-2 scroll-mt-24">
    How searches are charged
  </h3>
  <ul class="space-y-3 mb-6 text-sm text-text-light dark:text-quartz leading-relaxed">
    <li class="flex gap-2">
      <span class="text-lapis dark:text-lapis-light flex-none">→</span>
      <span><strong class="text-text-light dark:text-text-dark">Each search is one paid request</strong> (an API call) to Google Cloud Vision, made with your key and charged to your Google account. Jura Labs is not charged and does not see your bill.</span>
    </li>
    <li class="flex gap-2">
      <span class="text-lapis dark:text-lapis-light flex-none">→</span>
      <span><strong class="text-text-light dark:text-text-dark">Google allows a number of free requests each month</strong>, then charges for each one. The allowance and the price are set by Google and can change. Check them on Google's
        <a href="https://cloud.google.com/vision/pricing" target="_blank" rel="noopener noreferrer" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline">Cloud Vision pricing page</a>.</span>
    </li>
    <li class="flex gap-2">
      <span class="text-lapis dark:text-lapis-light flex-none">→</span>
      <span><strong class="text-text-light dark:text-text-dark">Jura Trace counts your searches</strong>: today's count and this month's count are shown in Settings, Reverse image search, and before each search. The limit of 50 a day can add up to more than Google's free monthly allowance, so watch the monthly count.</span>
    </li>
    <li class="flex gap-2">
      <span class="text-lapis dark:text-lapis-light flex-none">→</span>
      <span><strong class="text-text-light dark:text-text-dark">Set a budget alert in Google Cloud</strong> (Billing, Budgets and alerts) so Google emails you before costs grow. Jura Trace cannot see or limit your Google bill. Searches made with the same key from other programs also count.</span>
    </li>
    <li class="flex gap-2">
      <span class="text-lapis dark:text-lapis-light flex-none">→</span>
      <span><strong class="text-text-light dark:text-text-dark">Nothing else in Jura Trace uses a paid service.</strong> Watched Locations, checking a URL and the weather lookup connect directly to the website or service concerned and cost nothing.</span>
    </li>
  </ul>

  <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-4">
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
      <strong class="text-text-light dark:text-text-dark">A key is a password.</strong>
      Searches made with it are charged to your Google account. If it is exposed, delete it in
      the Google Cloud console and save a new one here.
    </p>
  </div>
</section>

<!-- ══════════════════════════════════════════════════════════════════
     8. Network access
     ══════════════════════════════════════════════════════════════════ -->
<section id="network-access" class="mb-12" aria-labelledby="heading-network-access">
  <h2 id="heading-network-access" class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    8. Network access
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    Network access sets which connections Jura Trace may make on its own. Analysis always
    runs on this computer, in either mode.
  </p>

  <ul class="space-y-3 mb-6 text-sm text-text-light dark:text-quartz leading-relaxed">
    <li class="flex gap-2">
      <span class="text-lapis dark:text-lapis-light flex-none">→</span>
      <span><strong class="text-text-light dark:text-text-dark">Enhanced</strong>, the default, allows the automatic update check, the weather lookup, scheduled checks of Watched Locations and reverse image search.</span>
    </li>
    <li class="flex gap-2">
      <span class="text-lapis dark:text-lapis-light flex-none">→</span>
      <span><strong class="text-text-light dark:text-text-dark">Standard</strong> turns these off. Signing then adds a trusted timestamp only if you choose it, in the same section.</span>
    </li>
    <li class="flex gap-2">
      <span class="text-lapis dark:text-lapis-light flex-none">→</span>
      <span>In either mode, actions you start still connect: checking for updates by hand, checking a URL and Check now in Watched Locations.</span>
    </li>
  </ul>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
    The full list of connections, and what each one sends, is in
    <a href="/help/compliance#security" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">IT and compliance</a>.
  </p>
</section>

<!-- ══════════════════════════════════════════════════════════════════
     9. Signing mode
     ══════════════════════════════════════════════════════════════════ -->
<section id="signing-mode" class="mb-12" aria-labelledby="heading-signing-mode">
  <h2 id="heading-signing-mode" class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    9. Signing mode
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    Jura Trace signs files with Local Signing: a certificate made on this computer. In
    Signing mode you set the organisation name that other tools show as the signer.
  </p>

  <ul class="space-y-3 mb-6 text-sm text-text-light dark:text-quartz leading-relaxed">
    <li class="flex gap-2">
      <span class="text-lapis dark:text-lapis-light flex-none">→</span>
      <span>The name is your own statement. Nobody has checked it, and other tools mark the signer as not trusted, because the certificate is not on the C2PA trust list.</span>
    </li>
    <li class="flex gap-2">
      <span class="text-lapis dark:text-lapis-light flex-none">→</span>
      <span>Saving a new name issues a new signing certificate. Files you signed before keep the signer they were signed with.</span>
    </li>
    <li class="flex gap-2">
      <span class="text-lapis dark:text-lapis-light flex-none">→</span>
      <span>Conformant Signing, with a certificate from a trust-list authority, is not available yet.</span>
    </li>
  </ul>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
    More in <a href="/help/bedrock-signing" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">Signing modes</a>.
  </p>
</section>
