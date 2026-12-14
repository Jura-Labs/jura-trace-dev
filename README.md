# Jura Trace

[![DOI](https://zenodo.org/badge/DOI/10.5281/zenodo.23674914.svg)](https://doi.org/10.5281/zenodo.23674914)
[![OpenSSF Best Practices](https://www.bestpractices.dev/projects/16054/badge)](https://www.bestpractices.dev/projects/16054)
[![Software Heritage](https://archive.softwareheritage.org/badge/origin/https://github.com/Jura-Labs/jura-trace-dev/)](https://archive.softwareheritage.org/browse/origin/?origin_url=https://github.com/Jura-Labs/jura-trace-dev)
[![OpenSSF Scorecard](https://api.securityscorecards.dev/projects/github.com/Jura-Labs/jura-trace-dev/badge)](https://securityscorecards.dev/viewer/?uri=github.com/Jura-Labs/jura-trace-dev)

**Reviewers, start here:**
- **Download:** installers for macOS (Apple silicon), Windows and Linux at [juralabs.org/download](https://juralabs.org/download), or from the [v1.3.0 release](https://github.com/Jura-Labs/jura-trace/releases/tag/v1.3.0).
- **See it:** [a check result](docs/screenshots/verify-result.png), shown below.
- **How it works:** [the 15 forensic checks](docs/forensic-checks.md), [how a check is scored](docs/scoring.md), the [methodology overview](docs/methodology.md), the [verify guide](docs/user-guide/verify-guide.md) (trust scores, checks, limits) and the model cards for the [AI-image check](docs/model-cards/b2-probe.md) (from v1.3.0; [v10onnx](docs/model-cards/v10onnx.md) before it) and the [forensic classifier](docs/model-cards/gbm-v4.md).

Jura Trace is free, open-source software for checking an image and the
evidence about where it came from. It runs on your own computer, so you do
not have to upload a sensitive picture to check it. It reads Content
Credentials, looks for signs of editing and AI generation, and can save a
signed record of the checks it ran. You can also sign your own pictures.
Today it works with images. It is built for smaller teams handling sensitive
material, such as human-rights documenters, investigative reporters and
fact-checkers.

Its limits: no check can show for certain that a picture is genuine; results
are evidence for a person to weigh, not a finding of fact; and other tools
will show a picture you sign with Jura Trace as signed by an unknown signer.

Jura Labs CIC won the [Security award at the OpenUK Awards 2026](https://juralabs.org/updates/openuk-awards-2026-security-winner)
for Jura Trace. Jura Trace is on the [C2PA Conforming Products List](https://spec.c2pa.org/conformance-explorer/)
as a validator. Website: [juralabs.org/jura-trace](https://juralabs.org/jura-trace).

![Jura Trace check result for an AI-generated image: Low Trust, with the signal map of checks run](docs/screenshots/verify-result.png)

Analysis runs on your own computer. Your files stay on your device unless you
choose to send one: a reverse image search sends the image to Google under
your own account, after you confirm it.

Jura Trace does make a small number of network calls. Each one is either
something you asked for or something you can turn off:

- **Update check.** When you press Check for Updates, and once a day at
  startup. Enhanced network mode only. The request goes to
  `juralabs.org/api/updates/`, with GitHub Releases as the fallback. From
  v1.3.0 the web address names your operating system, processor, install
  type (for example `.deb` or AppImage) and the version you are running, so
  the update service can answer with the right installer and count how many
  installs of each version are still in use. It carries nothing else: no
  identifier, no file, no setting. The service keeps a daily count per
  platform and version and nothing about any one computer.
- **Timestamp when you sign.** Signing sends a hash derived from your file to
  `timestamp.digicert.com` so the signature carries a trusted time. The file
  itself does not leave your machine, and the app shows you this before it
  seals anything.
- **A URL you paste.** Verify by URL fetches the address you gave it.
- **Weather lookup.** One detector cross-references historical weather for a
  stated time and place. Enhanced network mode only.
- **Reverse image search, when you ask for it.** Enhanced mode only, with
  your own Google Cloud Vision API key, kept in your operating system's key
  store. After you confirm, the image is sent to `vision.googleapis.com`
  under your Google account.
- **API documentation.** In v1.1.0 and earlier, opening the local REST API's
  docs page loads Swagger UI from `unpkg.com`. From v1.2.0 the page is built
  into the app and makes no network call.

Standard network mode, in Settings, turns off the update check, the weather
lookup and reverse image search. In Standard mode, signing asks once whether to add a trusted timestamp
and remembers the answer, which you can change in Settings.

## Status
v1.3.0 (public release 13 December 2026) is the current release
- A new AI image check (the B2 probe), with fewer false alarms on real photographs, and a learned check that sets the AI checks aside for scans and screenshots
- Clearer wording and menus (Home, Check, Protect, History, Settings, Help) and the Examination Record
- Pictures on the Check page (preview, ELA, noise and DCT) and the thumbnail check

v1.2.0 (public release 20 October 2026)
- Verification Record: a signed, tamper-evident record of the checks run on a file
- `jura` command-line client and `jura-trace-api`, the analysis server without the window, in every installer
- Linux server download for machines without a desktop

v1.1.0 (public release September 2026)
- Linux AppImage
- Security updates

v1.0.0 (public release, June 2026)

## What It Does

**Check page: check a file**
- Content Credentials: reads C2PA manifests and says whether they are valid,
  broken or from an untrusted signer
- Image forensics: Error Level Analysis, noise patterns, metadata anomalies
- AI-image check: small local classifiers (a gradient-boosted model
  ensembled with a probe on CLIP ViT-B/32, PE-Core and Community Forensics
  image features)
- Each result shows the evidence and its uncertainty; a person makes the call

**Protect page: sign a file**
- C2PA signing: adds Content Credentials recording who signed the file and when
- Fingerprinting: perceptual hashes that survive crop, resize and recompression

**No large language model is in the result.** Every result comes from the
forensic checks and thresholds set by a person. See "On the use of Generative
AI in this codebase" below.

## Download

The current release is v1.3.0. Download it from
[juralabs.org/download](https://juralabs.org/download) or the
[GitHub release](https://github.com/Jura-Labs/jura-trace/releases/tag/v1.3.0):

| Platform | Installer | Signed |
| :-- | :-- | :-- |
| macOS (Apple silicon) | `JuraTrace-1.3.0-macOS-AppleSilicon.dmg` | Apple Developer ID, notarised |
| Windows 10+ (x64) | `JuraTrace-1.3.0-Windows-x64-setup.exe` or `.msi` | Microsoft (Azure Trusted Signing) |
| Linux (x86_64) | `JuraTrace-1.3.0-Linux-x86_64.AppImage` or `.deb` | Checksum only |
| Linux server, no desktop | `JuraTrace-1.3.0-Linux-x86_64-server.tar.gz` | Checksum only |

Every release publishes `SHA256SUMS.txt`, and updates are signed. See
[verifying your download](docs/install-guides/verify-downloads.md).

## Prerequisites

To run Jura Trace:

- macOS 13+ (Apple silicon), Windows 10+, or Linux (Ubuntu 22.04+)
- Designed for computers with 8 GB of memory. No graphics card needed.

Nothing else: no model to download and no service to start. Signing contacts
a timestamp server, as described above.

To develop it:

- [Rust](https://rustup.rs/) 1.96+
- [Node.js](https://nodejs.org/) 20+

## Quick Start (Development)

```bash
# Install dependencies
make install

# Start development
cd ui && npm run dev          # Terminal 1
cd src-tauri && cargo tauri dev  # Terminal 2
```

## Command line and scripts

From v1.2.0 the installers include `jura`, a command-line client, and
`jura-trace-api`, the analysis server without the window. Analysis still
runs on your machine.

Once, make a key and store it for `jura` (or make the key in the app,
Settings, API keys, and paste it into `jura auth set-key -`):

```bash
jura auth setup
```

Then check a file, or a folder (`--recursive` for its subfolders too):

```bash
jura verify photo.jpg --wait-ready
jura verify ~/Pictures/case
```

On macOS and Windows the installers do not put `jura` on your `PATH`, so
type the full path or add it to the `PATH`. See
[docs/CLI_QUICKSTART.md](docs/CLI_QUICKSTART.md) for where each installer
puts them, the full-path commands, and how to script with them. In the app, Help, Settings, "API keys
and the command line" covers the same ground.

## Documentation

- [Command line quickstart](docs/CLI_QUICKSTART.md): `jura` and `jura-trace-api`
- [Local REST API](docs/API_WRAPPER.md): endpoints, the verification result, errors, exit codes
- [Architecture](docs/ARCHITECTURE.md): system design, data flow, four-layer stack
- [Brand Guidelines](docs/BRAND_GUIDELINES.md): visual identity
- [Model card: B2 AI image probe](docs/model-cards/b2-probe.md), the AI-image detector from v1.3.0, with its test results
- [Model card: UnivFD probe v10onnx](docs/model-cards/v10onnx.md), the AI-image detector in v1.0.0 to v1.2.0: training data, evaluation, limitations
- [Model card: GBM v4](docs/model-cards/gbm-v4.md), the forensic-feature classifier: training data, evaluation, limitations

## Licence

**AGPL-3.0-or-later**: free and open source for anyone, on the AGPL's terms. See [`LICENSE`](LICENSE) for the full text.

**AI training:** the copyright holder asks that this source not be used as training data for ML/AI systems without written permission. That is a request, not a licence term; the licence is plain AGPL-3.0-or-later with nothing added. See [`TRAINING.md`](TRAINING.md) and [`NOTICE`](NOTICE).

Copyright © 2025-2026 Paul Griffiths. Published by Jura Labs CIC with the copyright holder's permission.

## On the use of Generative AI in this codebase

Jura Trace is developed by one maintainer (Paul Griffiths) with Anthropic's
Claude as a coding and documentation assistant. Much of the code, tests and
documentation is first drafted with Claude. Work drafted with it is marked in
the history, either by a `Co-Authored-By: Claude` line or by the
`claude-trace` author name. Older commits are not marked consistently.

**Decisions are the maintainer's.** Architecture (the Tauri / Rust / Python
sidecar / SvelteKit structure, the signing modes, the trust-score weighting,
the local-first design, which checks ship, the licence) is decided by the
maintainer. AI may be consulted on trade-offs but does not decide.

**Everything is reviewed before it lands.** Nothing reaches `main` without the
maintainer's review, and CI must pass. AI-drafted code and tests are treated
as drafts until then.

**Tests and thresholds.** Tests are often drafted with AI. The maintainer
decides what must be tested, reviews each test and signs off the results.
Detector thresholds and calibration are set by the maintainer, not by AI.

**Sources are checked by a person.** Calibration figures, recall tables,
specification references, trust-list fingerprints, conformance record
identifiers and citations are checked against primary sources by the
maintainer. AI search and summaries are starting points, not evidence.

**Security-sensitive code** (signing, key handling, network boundaries,
file-system access, IPC permissions, certificate handling, trust evaluation)
gets explicit human review however it was drafted.

**Results** shown to users come from the shipped detectors and thresholds set
by a person. No large language model is in the result.

This declaration follows the [NLnet Foundation's policy on the use of Generative AI for funded projects](https://nlnet.nl/genai/) (effective 8 December 2025). The contributor-facing version of this policy, including disclosure requirements for code generation, is in [`GENAI_USE_POLICY.md`](GENAI_USE_POLICY.md).

## C2PA Validator-Conformant

Jura Trace is listed on the public [C2PA Conforming Products List](https://spec.c2pa.org/conformance-explorer/) as a Validator-Conformant implementation since 6 May 2026 (publicly searchable since 31 May 2026). Record identifier: `019d8d83-ed1c-787c-920c-8fad67b55cbe`. Spec version 2.2. Validates Content Credentials on JPEG, PNG, TIFF, and WebP.

Jura Labs CIC is a Content Authenticity Initiative member organisation.

## Credits

Made by [Jura Labs CIC](https://juralabs.org), a UK public-interest technology lab that makes open tools, including Jura Trace and Technology Check, and gives independent advice so people and organisations can understand the technology they rely on and keep control of their data.
