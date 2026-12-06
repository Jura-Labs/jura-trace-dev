<script lang="ts">
  // No reactive state needed — this is a static help page.
  // Section IDs are used for deep linking from contextual help buttons.
</script>

<!-- ── Page header ────────────────────────────────────────────────── -->
<header class="mb-8">
  <h1 class="text-3xl font-heading text-text-light dark:text-text-dark tracking-heading mb-3">
    Application Settings
  </h1>
  <p class="text-base text-text-light dark:text-quartz leading-relaxed max-w-2xl">
    The Settings page lets you check service health, choose where your local
    database is stored, and review licence and version information. Deployment
    profiles are reserved for a later release and are not surfaced in the v1.0 build.
  </p>
</header>

<!-- Earth-line divider -->
<div class="earth-line mb-8" role="separator" aria-hidden="true"></div>

<!-- ── Table of contents ───────────────────────────────────────────── -->
<nav aria-label="Page contents" class="mb-10">
  <p class="text-xs section-label uppercase tracking-widest mb-3">
    On this page
  </p>
  <ol class="space-y-1 text-sm">
    <li>
      <a href="#service-status"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        1. Service Status
      </a>
    </li>
    <li>
      <a href="#database"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        2. Database Location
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
        4. Setup Wizard
      </a>
    </li>
    <li>
      <a href="#auto-updater"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        5. Updates
      </a>
    </li>
    <li>
      <a href="#your-plan"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        6. Your Plan
      </a>
    </li>
    <li>
      <a href="#api-keys"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        7. API keys and the command line
      </a>
    </li>
    <li>
      <a href="#reverse-image-search"
         class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">
        8. Reverse image search
      </a>
    </li>
  </ol>
</nav>

<!-- ══════════════════════════════════════════════════════════════════
     1. Service Status
     ══════════════════════════════════════════════════════════════════ -->
<section id="service-status" class="mb-12" aria-labelledby="heading-service-status">
  <h2 id="heading-service-status" class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    1. Service Status
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    The Service Status panel shows the current availability of the Analysis Engine,
    which powers the forensic pipeline. The core protect and verify features require
    the Analysis Engine to be running.
  </p>

  <div class="space-y-5 mb-6">

    <div>
      <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-2">
        Analysis Services
      </h3>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-3">
        This indicator shows the status of the Analysis Engine, which runs locally on
        the 127.0.0.1 loopback interface. The Analysis Engine provides all 13 forensic
        detectors — including the 10 automatic detectors and the 3 on-demand investigation
        tools (NPR, shadow consistency, splice boundary). Video and audio processing are
        not available in this release.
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
              <td class="py-2 pr-4 font-semibold text-malachite-dark dark:text-malachite-light">Online</td>
              <td class="py-2">The Analysis Engine is running and responding. Forensic analysis is available.</td>
            </tr>
            <tr>
              <td class="py-2 pr-4 font-semibold text-cinnabar-dark dark:text-cinnabar-light">Offline</td>
              <td class="py-2">The Analysis Engine is not running or is not reachable. Forensic analysis will be skipped during verification. C2PA checking and EXIF analysis still work.</td>
            </tr>
          </tbody>
        </table>
      </div>
    </div>

  </div>

  <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-3">
    What to do when the Analysis Engine is offline
  </h3>

  <div class="space-y-3 mb-4">

    <div>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
        The Analysis Engine starts automatically when you launch Jura Trace. If it shows as
        <strong class="text-text-light dark:text-text-dark">Offline</strong>, try restarting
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
      The Service Status panel does not update automatically. Click
      <strong class="text-text-light dark:text-text-dark">Refresh</strong>
      after starting a service to get the current status.
    </p>
  </div>
</section>

<!-- ══════════════════════════════════════════════════════════════════
     2. Database Location
     ══════════════════════════════════════════════════════════════════ -->
<section id="database" class="mb-12" aria-labelledby="heading-database">
  <h2 id="heading-database" class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    2. Database Location
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    Jura Trace stores all asset records, fingerprints, verification history, and audit
    logs in a single SQLite database file named
    <span class="font-mono text-xs bg-graphite/60 dark:bg-graphite-light/20 px-1 py-0.5 rounded">jura_trace.db</span>.
    The current file path is shown at the top of the Database Location section.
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
      <span class="flex-none w-6 h-6 rounded-full bg-lapis/10 dark:bg-lapis/20 text-lapis dark:text-lapis-light text-xs font-semibold flex items-center justify-center">1</span>
      <span>
        <strong class="text-text-light dark:text-text-dark">Environment variable:</strong>
        if the
        <span class="font-mono text-xs bg-graphite/60 dark:bg-graphite-light/20 px-1 py-0.5 rounded">JURA_DB_PATH</span>
        environment variable is set to a valid file path, that path is used. Useful for
        scripted or institutional deployments.
      </span>
    </li>
    <li class="flex gap-3 text-sm text-text-light dark:text-quartz leading-relaxed">
      <span class="flex-none w-6 h-6 rounded-full bg-lapis/10 dark:bg-lapis/20 text-lapis dark:text-lapis-light text-xs font-semibold flex items-center justify-center">2</span>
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
      <span class="flex-none w-6 h-6 rounded-full bg-lapis/10 dark:bg-lapis/20 text-lapis dark:text-lapis-light text-xs font-semibold flex items-center justify-center">3</span>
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
      <span class="flex-none w-6 h-6 rounded-full bg-lapis/10 dark:bg-lapis/20 text-lapis dark:text-lapis-light text-xs font-semibold flex items-center justify-center">1</span>
      <span>
        Click <strong class="text-text-light dark:text-text-dark">Change location</strong>
        in the Database Location section.
      </span>
    </li>
    <li class="flex gap-3 text-sm text-text-light dark:text-quartz leading-relaxed">
      <span class="flex-none w-6 h-6 rounded-full bg-lapis/10 dark:bg-lapis/20 text-lapis dark:text-lapis-light text-xs font-semibold flex items-center justify-center">2</span>
      <span>
        Select the destination folder in the file picker. Jura Trace will use the name
        <span class="font-mono text-xs bg-graphite/60 dark:bg-graphite-light/20 px-1 py-0.5 rounded">jura_trace.db</span>
        in the chosen folder.
      </span>
    </li>
    <li class="flex gap-3 text-sm text-text-light dark:text-quartz leading-relaxed">
      <span class="flex-none w-6 h-6 rounded-full bg-lapis/10 dark:bg-lapis/20 text-lapis dark:text-lapis-light text-xs font-semibold flex items-center justify-center">3</span>
      <span>
        Jura Trace copies the existing database to the new location, verifies the copy is
        intact, then updates
        <span class="font-mono text-xs bg-graphite/60 dark:bg-graphite-light/20 px-1 py-0.5 rounded">config.json</span>
        to point to the new path. The original file remains in place until the move is
        confirmed.
      </span>
    </li>
    <li class="flex gap-3 text-sm text-text-light dark:text-quartz leading-relaxed">
      <span class="flex-none w-6 h-6 rounded-full bg-lapis/10 dark:bg-lapis/20 text-lapis dark:text-lapis-light text-xs font-semibold flex items-center justify-center">4</span>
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
      file contains your entire asset catalogue, fingerprint records, verification history,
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
    The About section displays the installed application version and licensing information.
  </p>

  <dl class="space-y-4">
    <div>
      <dt class="text-sm font-semibold text-text-light dark:text-text-dark">Application</dt>
      <dd class="mt-1 text-sm text-text-light dark:text-quartz leading-relaxed">Jura Trace</dd>
    </div>
    <div>
      <dt class="text-sm font-semibold text-text-light dark:text-text-dark">Developer</dt>
      <dd class="mt-1 text-sm text-text-light dark:text-quartz leading-relaxed">
        Juralabs Community Interest Company (UK),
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
      Jura Trace does not collect usage data, send telemetry, or connect to any cloud
      service. Every operation (protect, verify, analyse, store) runs entirely on your
      device. Your content and your audit trail remain yours.
    </p>
  </div>
</section>

<!-- ══════════════════════════════════════════════════════════════════
     4. Setup Wizard
     ══════════════════════════════════════════════════════════════════ -->
<section id="setup-wizard" class="mb-12" aria-labelledby="heading-setup-wizard">
  <h2 id="heading-setup-wizard" class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    4. Setup Wizard
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    The Setup Wizard runs automatically the first time you launch Jura Trace. It steps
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
        launch; this step verifies the startup completed successfully.
      </p>
    </div>

    <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-5">
      <p class="text-sm font-semibold text-text-light dark:text-text-dark mb-2">
        Step 2: FFmpeg
      </p>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
        Checks that FFmpeg is available on your system. FFmpeg is not required for image
        analysis in this release. It will be used for video and audio processing in a
        future release. If it is not found, the wizard notes this but does not block setup.
      </p>
    </div>

    <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-5">
      <p class="text-sm font-semibold text-text-light dark:text-text-dark mb-2">
        Step 3: Ready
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
    The wizard records its completion state in the application's local storage so it does
    not appear on every launch. To re-run it (for example, after installing FFmpeg), clear
    the application's local settings and relaunch Jura Trace. The wizard will run again on
    the next startup.
  </p>

  <!-- Callout: how to clear local storage -->
  <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-4">
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
      <strong class="text-text-light dark:text-text-dark">Clearing local settings.</strong>
      On macOS and Linux, open the application's data directory and delete the
      <span class="font-mono text-xs bg-graphite/60 dark:bg-graphite-light/20 px-1 py-0.5 rounded">localStorage</span>
      store. On Windows, this is located in the Jura Trace application data folder under
      <span class="font-mono text-xs bg-graphite/60 dark:bg-graphite-light/20 px-1 py-0.5 rounded">%APPDATA%\org.juralabs.trace\</span>.
      Note: clearing local settings resets display preferences.
      Your database file and all asset records are stored separately and are not affected.
    </p>
  </div>
</section>

<!-- ══════════════════════════════════════════════════════════════════
     5. Updates
     ══════════════════════════════════════════════════════════════════ -->
<section id="auto-updater" class="mb-12" aria-labelledby="heading-auto-updater">
  <h2 id="heading-auto-updater" class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    5. Updates
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-6">
    Jura Trace can check for and apply updates automatically. Updates are served from the
    GitHub releases page for the project. No account or registration is required.
  </p>

  <h3 class="text-base font-heading font-semibold text-text-light dark:text-text-dark tracking-heading mb-3">
    Checking for updates
  </h3>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    Click <strong class="text-text-light dark:text-text-dark">Check for Updates</strong>
    in the Settings page. Jura Trace queries the GitHub releases page to determine whether
    a newer stable release is available.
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
     6. Your Plan
     ══════════════════════════════════════════════════════════════════ -->
<section id="your-plan" class="mb-12" aria-labelledby="heading-your-plan">
  <h2 id="heading-your-plan" class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    6. Your Plan
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-6">
    Jura Trace ships as a single Community release, free for everyone under the
    AGPL-3.0-or-later licence.
  </p>

  <div class="space-y-4">

    <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-5">
      <p class="text-sm font-semibold text-text-light dark:text-text-dark mb-2">
        Community (v1.0)
      </p>
      <p class="text-sm text-text-light dark:text-quartz leading-relaxed">
        The full Jura Trace application: C2PA Validator-Conformant verification, Local
        Signing, 13 forensic detectors, perceptual fingerprinting, EXIF anomaly detection
        with injection-detection and XMP AI-provenance sub-checks, Watched Locations (alerts
        when the Content Credentials of an image at an address you list are removed or
        changed), PDF trust reports, ZIP case exports. Free for everyone under
        AGPL-3.0-or-later. Permanent: the CIC's asset-locked status guarantees a free
        Community release in perpetuity.
      </p>
    </div>


  </div>
</section>

<!-- ══════════════════════════════════════════════════════════════════
     7. API keys and the command line (v1.2.0)
     ══════════════════════════════════════════════════════════════════ -->
<section id="api-keys" class="mb-12" aria-labelledby="heading-api-keys">
  <h2 id="heading-api-keys" class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    7. API keys and the command line
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    While Jura Trace is open, it also answers on <code>http://127.0.0.1:8300</code>, a REST
    API that runs the same analysis as the app, on this machine. Nothing is sent anywhere else.
    Other programs on this computer can use it, but only with a key you have made.
  </p>

  <ul class="space-y-3 mb-6 text-sm text-text-light dark:text-quartz leading-relaxed">
    <li class="flex gap-2">
      <span class="text-lapis dark:text-lapis-light flex-none">→</span>
      <span><strong class="text-text-light dark:text-text-dark">Create a key</strong> in Settings, API Keys. It is shown once; copy it then. Only a fingerprint of it is stored.</span>
    </li>
    <li class="flex gap-2">
      <span class="text-lapis dark:text-lapis-light flex-none">→</span>
      <span><strong class="text-text-light dark:text-text-dark">Revoke a key</strong> when the program that used it no longer needs it. Requests with a revoked key are refused at once.</span>
    </li>
    <li class="flex gap-2">
      <span class="text-lapis dark:text-lapis-light flex-none">→</span>
      <span><strong class="text-text-light dark:text-text-dark">The rate limit</strong> is how many requests a minute the key may make. 100 suits most uses.</span>
    </li>
  </ul>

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
          <td class="py-2"><code>%LOCALAPPDATA%\Jura Trace\</code></td>
        </tr>
        <tr>
          <td class="py-2 pr-4">Linux (.deb)</td>
          <td class="py-2"><code>/usr/bin/</code>, already on your path</td>
        </tr>
      </tbody>
    </table>
  </div>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-2">
    With the app open and a key from Settings, in a terminal:
  </p>
  <pre class="text-xs bg-white dark:bg-graphite rounded border border-border-light dark:border-border-dark p-3 mb-4 overflow-x-auto"><code>jura auth set-key -        (paste the key, then press Enter)
jura verify photo.jpg      (prints the verdict and what each detector found)
jura --help                (everything else)</code></pre>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-6">
    <code>jura verify</code> exits 0 whenever an analysis was produced, even a low-trust one, so
    a script can tell a finished analysis from a failure. <code>jura verify --help</code> lists
    the options for acting on the verdict.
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
     8. Reverse image search (B3)
     ══════════════════════════════════════════════════════════════════ -->
<section id="reverse-image-search" class="mb-12" aria-labelledby="heading-reverse-image-search">
  <h2 id="heading-reverse-image-search" class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    8. Reverse image search
  </h2>

  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    Reverse image search on the Verify page looks for other pages on the web that show an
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
      <span><strong class="text-text-light dark:text-text-dark">Save the key</strong> in Settings, Reverse image search. It is kept in your operating system's key store (Keychain on macOS, Credential Manager on Windows, Secret Service on Linux), not in Jura Trace's files, and it is never shown again. On Linux without a Secret Service, such as GNOME Keyring or KWallet, a key cannot be saved.</span>
    </li>
    <li class="flex gap-2">
      <span class="text-lapis dark:text-lapis-light flex-none">→</span>
      <span><strong class="text-text-light dark:text-text-dark">Replace or remove the key</strong> in the same place. Removing it stops reverse image search until you add a key again.</span>
    </li>
    <li class="flex gap-2">
      <span class="text-lapis dark:text-lapis-light flex-none">→</span>
      <span><strong class="text-text-light dark:text-text-dark">Searching needs Enhanced mode</strong>, in Settings, Network Access. Jura Trace asks before every search, allows 50 searches a day, and Google accepts images up to 7 MB.</span>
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
