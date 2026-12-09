#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
#
# Local macOS build for Jura Trace (aarch64-apple-darwin).
#
# Mirrors the .github/workflows/release.yml Phase-5 sequence so a developer
# can produce the same signed .app / DMG / updater payload locally without
# pushing a tag. Useful for:
#   1. Diagnosing CI failures (this script does NOT silence codesign stderr;
#      the CI per-file-sign loop redirects stderr to /dev/null and the broken
#      pipe symptom is what surfaces. Locally you see the real cause.)
#   2. Press sneak-preview builds when CI is broken.
#   3. Developer test installs.
#
# Output: src-tauri/target/aarch64-apple-darwin/release/bundle/dmg/Jura Trace_VERSION_aarch64.dmg
#
# Notarisation is OPTIONAL. By default the DMG is signed but not notarised.
# Gatekeeper will permit install on the building machine (your Developer ID
# cert is trusted in your own keychain) but will warn on other Macs unless
# notarised. Set APPLE_ID + APPLE_PASSWORD + APPLE_TEAM_ID to enable.
#
# Updater payload (.app.tar.gz.sig) is OPTIONAL. Set TAURI_SIGNING_PRIVATE_KEY
# + TAURI_SIGNING_PRIVATE_KEY_PASSWORD to produce a signed updater payload.
# Without these, the .sig will be empty (fine for local install, breaks the
# auto-updater install path; the DMG itself still works).

set -euo pipefail

# ── Paths ─────────────────────────────────────────────────────────────
REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_ROOT"

TARGET="aarch64-apple-darwin"

# Honour CARGO_TARGET_DIR if set (the user may point Cargo at an external
# disk to keep target/ off the system drive). Falls back to the in-tree
# src-tauri/target/ if unset.
if [[ -n "${CARGO_TARGET_DIR:-}" ]]; then
  CARGO_TARGET_BASE="$CARGO_TARGET_DIR"
else
  CARGO_TARGET_BASE="$REPO_ROOT/src-tauri/target"
fi
BUNDLE_DIR="$CARGO_TARGET_BASE/${TARGET}/release/bundle"

# The sidecar's PyInstaller output (529 MB) and its staged copy for Tauri
# (another 529 MB) live under the Cargo target base, which is the external
# SSD when CARGO_TARGET_DIR points there, and not in the working tree.
# Moved 9 September 2026: with both in-tree, every build wrote a gigabyte
# to the internal disk, the next hourly Time Machine local snapshot pinned
# it, and the disk (97.9% used) ran out of headroom for the build after
# next. The Tauri resource glob "sidecar-bundle/**/*" requires the staging
# directory to sit at src-tauri/sidecar-bundle, so that path is a symlink to
# the real directory on the SSD; Phase 5a proves the bundler followed it by
# requiring sidecar-bundle inside the built .app.
SIDECAR_DIST_ROOT="$CARGO_TARGET_BASE/sidecar-dist"
SIDECAR_DIST="$SIDECAR_DIST_ROOT/jura-sidecar"
SIDECAR_WORK="$CARGO_TARGET_BASE/sidecar-build"
SIDECAR_STAGING_REAL="$CARGO_TARGET_BASE/sidecar-bundle"
SIDECAR_STAGING="src-tauri/sidecar-bundle"
# A2 (v1.2.0): the sidecar is frozen from this venv, built from
# sidecar/requirements-ci.txt (the manifest CI freezes Windows and Linux
# from), never from whatever python3 is first on PATH. Until v1.1.0 the
# macOS bundle was a function of this machine's miniconda: it shipped
# onnxruntime 1.23.2 where the manifest pins 1.24.4, and 258 MiB of
# pyarrow/chromadb that no manifest names.
SIDECAR_VENV="$CARGO_TARGET_BASE/sidecar-venv"
SIDECAR_PYTHON_VERSION="3.12"   # release.yml's setup-python
# uv's package cache and PyInstaller's binary cache default to the home
# directory (~/.cache/uv, ~/Library/Application Support/pyinstaller), about
# 0.8 GB between them for this venv. They go under the Cargo target base for
# the reason the sidecar output does: the first A2 build (5 October 2026)
# died in PyInstaller with "No space left on device" on the internal disk.
# Same volume as the venv, so uv can still hard-link from its cache.
export UV_CACHE_DIR="${UV_CACHE_DIR:-$CARGO_TARGET_BASE/uv-cache}"
export PYINSTALLER_CONFIG_DIR="${PYINSTALLER_CONFIG_DIR:-$CARGO_TARGET_BASE/pyinstaller-cache}"
SIGNING_IDENTITY="Developer ID Application: Jura Labs CIC (Y82C4P9L7F)"

# codesign with --timestamp asks Apple's timestamp service for every file,
# about 800 times a build, and that service is briefly unavailable now and
# then ("The timestamp service is not available."). A failed attempt leaves
# the original intact beside a half-written <file>.cstemp. v1.2.0's first
# two builds each died on one such failure. So retry: drop the .cstemp, wait
# a little longer each time, and try again, up to five attempts. Any other
# failure still fails after the last attempt, with codesign's own message.
sign() {
  local f="${!#}" attempt
  for attempt in 1 2 3 4 5; do
    if codesign "$@" 2>/tmp/jt-codesign.err; then
      return 0
    fi
    rm -f "$f.cstemp"
    if ! grep -q "timestamp service is not available" /tmp/jt-codesign.err; then
      cat /tmp/jt-codesign.err >&2
      return 1
    fi
    echo "  timestamp service unavailable signing $(basename "$f"), attempt $attempt of 5" >&2
    sleep $((attempt * 5))
  done
  cat /tmp/jt-codesign.err >&2
  return 1
}
TEAM_ID="Y82C4P9L7F"

# ── Logging helpers ───────────────────────────────────────────────────
log() { printf "\n\033[1;34m==>\033[0m \033[1m%s\033[0m\n" "$*"; }
ok()  { printf "\033[1;32m✓\033[0m %s\n" "$*"; }
warn(){ printf "\033[1;33m!\033[0m %s\n" "$*"; }
die() { printf "\033[1;31m✗\033[0m %s\n" "$*" >&2; exit 1; }

# ── Pre-flight ────────────────────────────────────────────────────────
log "Pre-flight checks"

[[ "$(uname -s)" == "Darwin" ]] || die "This script is macOS-only."
[[ "$(uname -m)" == "arm64" ]] || die "This script is Apple Silicon (arm64) only."

command -v cargo >/dev/null || die "cargo not found. Install Rust via https://rustup.rs"
# Build with the toolchain Cargo.toml names (release.yml pins the same one),
# not rustup's default: with a 1.88 default the build ran for fifteen
# minutes and then stopped at "rustc 1.88.0 is not supported" (5 October
# 2026). RUSTUP_TOOLCHAIN in the environment still wins.
if [[ -z "${RUSTUP_TOOLCHAIN:-}" ]]; then
  RUSTUP_TOOLCHAIN="$(sed -n 's/^rust-version = "\(.*\)"/\1/p' src-tauri/Cargo.toml)"
  [[ -n "$RUSTUP_TOOLCHAIN" ]] || die "No rust-version in src-tauri/Cargo.toml."
  export RUSTUP_TOOLCHAIN
fi
cargo --version >/dev/null 2>&1 || die "Rust toolchain $RUSTUP_TOOLCHAIN is not installed (rustup toolchain install $RUSTUP_TOOLCHAIN)."
ok "Rust toolchain: $(cargo --version)"
command -v npm >/dev/null   || die "npm not found. Install Node.js 20+."
command -v python3 >/dev/null || die "python3 not found."
command -v uv >/dev/null || die "uv not found (brew install uv). The sidecar is frozen from a venv built from sidecar/requirements-ci.txt."
command -v codesign >/dev/null || die "codesign not found (Xcode Command Line Tools)."

if ! security find-identity -v -p codesigning | grep -q "${TEAM_ID}"; then
  die "Apple Developer ID cert for ${TEAM_ID} not in login keychain. See docs/install-guides/macos-signing-setup.md."
fi
ok "Developer ID cert present in keychain: ${SIGNING_IDENTITY}"

[[ -f sidecar/jura-sidecar.spec ]] || die "sidecar/jura-sidecar.spec not found."
ok "Sidecar spec present."

# Auto-load TAURI_SIGNING_PRIVATE_KEY from ~/.tauri/jura-trace-v10.key if
# not already set. The key was generated fresh (2026-05-22) with an empty
# password, so TAURI_SIGNING_PRIVATE_KEY_PASSWORD is not needed. Without
# this auto-load, local builds skip the updater payload (.app.tar.gz +
# .sig) and only produce the .dmg, which means rc.x testers can never
# auto-update to the next rc. File mode is 600; gitignored.
TAURI_KEY_FILE="${HOME}/.tauri/jura-trace-v10.key"
if [[ -z "${TAURI_SIGNING_PRIVATE_KEY:-}" && -r "$TAURI_KEY_FILE" ]]; then
  TAURI_SIGNING_PRIVATE_KEY="$(cat "$TAURI_KEY_FILE")"
  export TAURI_SIGNING_PRIVATE_KEY
  # Empty-password key generated 2026-05-22; the env var still needs to
  # be set (Tauri reads it even when empty) to disable password prompting.
  export TAURI_SIGNING_PRIVATE_KEY_PASSWORD=""
  ok "TAURI_SIGNING_PRIVATE_KEY loaded from $TAURI_KEY_FILE (empty password)."
elif [[ -n "${TAURI_SIGNING_PRIVATE_KEY:-}" ]]; then
  ok "TAURI_SIGNING_PRIVATE_KEY already set in environment."
else
  warn "TAURI_SIGNING_PRIVATE_KEY not set and $TAURI_KEY_FILE not readable."
  warn "Updater payload .sig will be empty. Auto-updater will refuse to apply this release."
fi

# ── Apple notarisation creds: env > .env.local > keychain profile > skip ─
#
# Three local-setup options, tried in order. Pick whichever fits your
# discipline. All three avoid committing secrets.
#
#   1. Shell env (already-set in this shell, CI, or a one-off `source`
#      step). Honoured first so CI semantics match local behaviour.
#
#   2. .env.local at the repo root (gitignored). Convenient for laptop dev:
#      drop the three vars into a single file and forget. Sourced before
#      the env-var check below so it feeds into the same path.
#
#   3. macOS keychain profile named 'jura-trace-notary'. Most secure of
#      the three — credentials never sit in plaintext on disk. Set up once
#      with:
#          xcrun notarytool store-credentials "jura-trace-notary" \
#              --apple-id <email> --team-id Y82C4P9L7F --password <app-pw>
#      Phase 8 below uses `--keychain-profile` when this is found, so no
#      env-var plumbing is required.
#
# If none of the three resolves, the build still completes — the DMG is
# signed but not notarised, suitable for testing on this Mac only.

NOTARY_PROFILE="jura-trace-notary"
USE_KEYCHAIN_PROFILE=0

# Path 2: source .env.local (gitignored) if it exists.
if [[ -f "$REPO_ROOT/.env.local" ]]; then
  set -a
  # shellcheck source=/dev/null
  source "$REPO_ROOT/.env.local"
  set +a
  ok ".env.local sourced."
fi

if [[ -n "${APPLE_ID:-}" && -n "${APPLE_PASSWORD:-}" && -n "${APPLE_TEAM_ID:-}" ]]; then
  ok "Apple notarisation creds set in environment — DMG will be notarised + stapled."
  NOTARISE=1
elif xcrun notarytool history --keychain-profile "$NOTARY_PROFILE" >/dev/null 2>&1; then
  # NOTE: do NOT probe the keychain via `security find-generic-password -s
  # com.apple.gke.notary.tool -a <profile>` — notarytool does not store the
  # profile under an account attribute matching the profile name, so that
  # probe returns exit 44 (item-not-found) and silently skips notarisation
  # even when the profile is valid. `notarytool history` is the only
  # authoritative check (it round-trips to Apple, ~2-5s).
  ok "Apple notarisation creds in keychain profile '$NOTARY_PROFILE' — DMG will be notarised + stapled."
  NOTARISE=1
  USE_KEYCHAIN_PROFILE=1
else
  warn "Apple notarisation creds not set — DMG signed but NOT notarised."
  warn "To enable: set APPLE_ID + APPLE_PASSWORD + APPLE_TEAM_ID in env, drop them in"
  warn "  $REPO_ROOT/.env.local (gitignored), or store them once via:"
  warn "  xcrun notarytool store-credentials \"$NOTARY_PROFILE\" \\"
  warn "    --apple-id <email> --team-id Y82C4P9L7F --password <app-specific>"
  NOTARISE=0
fi

# ── Clean previous artefacts (idempotent re-runs) ─────────────────────
log "Cleaning previous build artefacts"
log "(Cargo target base: $CARGO_TARGET_BASE)"
rm -rf "$BUNDLE_DIR"
# The staging path is a symlink; remove the link and the directory behind it.
rm -rf "$SIDECAR_STAGING_REAL"
rm -f "$SIDECAR_STAGING"
[[ -e "$SIDECAR_STAGING" ]] && rm -rf "$SIDECAR_STAGING"   # a real directory left by an older build
rm -rf "$SIDECAR_DIST_ROOT" "$SIDECAR_WORK"
rm -rf sidecar/build sidecar/dist                          # in-tree leftovers from before the move
ok "Cleaned."

# ── Frontend build ────────────────────────────────────────────────────
log "Building SvelteKit frontend"
# `npm ci`, not `npm install`. The 9 September 2026 build rewrote
# ui/package-lock.json (85 lines, optional platform packages pruned for this
# arch) and left the working tree dirty. `npm ci` installs exactly what the
# lockfile says and refuses to modify it, which is what a release build
# should do and what ci.yml already does.
(cd ui && npm ci --silent && npm run build --silent)
ok "Frontend built to ui/build/"

# ── Sidecar build (PyInstaller --onedir) ──────────────────────────────
log "Building the sidecar venv from sidecar/requirements-ci.txt"
# Rebuilt every time: cheap with uv's cache, and an old venv could hold
# packages the manifest has since dropped.
rm -rf "$SIDECAR_VENV"
uv venv --quiet --python "$SIDECAR_PYTHON_VERSION" "$SIDECAR_VENV"
VIRTUAL_ENV="$SIDECAR_VENV" uv pip install --quiet -r sidecar/requirements-ci.txt "pyinstaller>=6,<7"
SIDECAR_PY="$SIDECAR_VENV/bin/python"
ok "Sidecar venv: Python $("$SIDECAR_PY" -c 'import sys;print(sys.version.split()[0])'), onnxruntime $("$SIDECAR_PY" -c 'import onnxruntime;print(onnxruntime.__version__)')"

log "Building Python sidecar (PyInstaller --onedir, may take 5-10 min)"
(cd sidecar && JURA_SIDECAR_ONEDIR=1 "$SIDECAR_PY" -m PyInstaller jura-sidecar.spec --noconfirm \
   --distpath "$SIDECAR_DIST_ROOT" --workpath "$SIDECAR_WORK")
[[ -x "$SIDECAR_DIST/jura-sidecar" ]] || die "Sidecar bootloader missing after PyInstaller."
[[ -d "$SIDECAR_DIST/_internal" ]] || die "Sidecar _internal/ missing after PyInstaller."
ok "Sidecar built ($(du -sh "$SIDECAR_DIST" | cut -f1))"

# ── Frozen-sidecar smoke test ─────────────────────────────────────────
# Launches the bundled binary and probes each /forensics/* endpoint to
# catch the class of bug where a feature works in dev (full Python env)
# but fails in the frozen bundle (missing transitive deps). Added after
# the 2026-05-21 imwatermark/torch incident.
log "Smoke-testing the frozen sidecar (probes each /forensics endpoint)"
if ! python3 scripts/smoke_test_frozen_sidecar.py "$SIDECAR_DIST/jura-sidecar"; then
  die "Frozen-sidecar smoke test failed. See output above."
fi
ok "All bundled /forensics endpoints respond without bundle-import failures."

# ── Stage sidecar-bundle into src-tauri/ ──────────────────────────────
log "Staging sidecar-bundle for Tauri resources"
mkdir -p "$SIDECAR_STAGING_REAL"
ln -sfn "$SIDECAR_STAGING_REAL" "$SIDECAR_STAGING"
[[ -d "$SIDECAR_STAGING/" ]] || die "$SIDECAR_STAGING does not resolve to $SIDECAR_STAGING_REAL."
cp -R "$SIDECAR_DIST"/. "$SIDECAR_STAGING"/
# ── Phase 0.4: the sidecar launcher is compiled from source, and must match ──
# Contents/MacOS/jura-sidecar is a small Mach-O built from
# src-tauri/sidecar-launcher/jura-sidecar-launcher.c. It is tracked in git so
# Tauri has a file at the externalBin path for dev, check and CI. This phase
# recompiles it from source and proves the tracked file is that source
# compiled, so the two cannot drift without the build saying so. It never
# overwrites the tracked file, so the working tree stays clean.
#
# Byte-identity is not available: Apple's linker assigns a random LC_UUID on
# every link (ld-1267; -reproducible, SOURCE_DATE_EPOCH and ZERO_AR_DATE do
# not change it) and -no_uuid produces a binary dyld refuses to load. So the
# comparison is made by scripts/macho-equal.py with the UUID payload and the
# linker's ad-hoc signature masked; every other byte must match. Tauri
# replaces that ad-hoc signature with the Developer ID one when it bundles.
#
# The launcher was a shell script until 9 September 2026. See the C source
# for why a script cannot ship signed through the updater.
log "Phase 0.4: compile the sidecar launcher and check it matches the tracked binary"
LAUNCHER_SRC="src-tauri/sidecar-launcher/jura-sidecar-launcher.c"
LAUNCHER_BIN="src-tauri/binaries/jura-sidecar-aarch64-apple-darwin"
LAUNCHER_TMP=$(mktemp -d)
cc -O2 -Wall -Wextra -Werror -arch arm64 -mmacosx-version-min=13.0 \
   -o "$LAUNCHER_TMP/launcher" "$LAUNCHER_SRC" || { rm -rf "$LAUNCHER_TMP"; die "The sidecar launcher failed to compile."; }
if ! python3 scripts/macho-equal.py "$LAUNCHER_TMP/launcher" "$LAUNCHER_BIN"; then
  rm -rf "$LAUNCHER_TMP"
  die "$LAUNCHER_BIN is not $LAUNCHER_SRC compiled. \
Rebuild it with the recipe in src-tauri/binaries/README.md and commit both."
fi
rm -rf "$LAUNCHER_TMP"
chmod +x "$LAUNCHER_BIN"
ok "Sidecar launcher matches its source ($(stat -f %z "$LAUNCHER_BIN") bytes, Mach-O arm64)."
ok "Staged to $SIDECAR_STAGING -> $SIDECAR_STAGING_REAL ($(du -sh "$SIDECAR_STAGING/" | cut -f1))"

# ── Phase 0.5: per-file sign nested Mach-O binaries in SOURCE ─────────
# CRITICAL FIX (2026-06-07, post-rc.29 notarisation failure): cargo tauri
# bundle's Phase 6 (--bundles dmg,updater) re-copies from src-tauri/
# sidecar-bundle/ into the .app, OVERWRITING any signatures Phase 5a
# applied to .app/Contents/Resources/sidecar-bundle/. The .app's
# top-level re-seal then bakes in hashes of unsigned nested files,
# producing a DMG that fails notarisation with "binary is not signed
# with a valid Developer ID certificate" on every nested .so/.dylib.
#
# Proper fix: sign the SOURCE at $SIDECAR_STAGING/ before any cargo
# tauri bundle invocation. Both Phase 1 and Phase 6 then copy already-
# signed files into the .app. Phase 5a below remains as belt-and-braces
# (no-op idempotent re-sign).
#
# rc.29 was rescued by a 30-min manual recovery (extract .app from DMG,
# per-file sign 611 binaries, rebuild DMG, re-notarise). This phase
# eliminates that recovery step from every future build.
log "Phase 0.5: per-file sign nested Mach-O binaries in SOURCE"
log "(signs $SIDECAR_STAGING/ BEFORE Tauri bundlers copy from it)"

# Symlinks to Mach-O files become real files before signing. Tauri copies
# each symlink as a copy of its target, so _internal/Python and
# Python.framework/Python reached the .app as copies of Versions/3.12/Python,
# whose signature binds the framework's Info.plist and is invalid anywhere
# else (notarisation 9 Dec 2026, 78225c70). Directory symlinks stay.
while IFS= read -r l; do
  t=$(readlink -f "$l") || continue
  [[ -f "$t" ]] || continue
  file -b "$t" | grep -q Mach-O || continue
  # A framework's root binary link (Python.framework/Python) is removed: a
  # flattened copy there fails notarisation as the framework's main binary
  # (84bfee9f), and the bootloader loads _internal/Python instead.
  if [[ "$(basename "$(dirname "$l")")" == "$(basename "$l").framework" ]]; then
    rm -f "$l"; log "Removed framework root binary link: ${l#$SIDECAR_STAGING/}"; continue
  fi
  cp -p "$t" "$l.materialised" && mv -f "$l.materialised" "$l"
  log "Made real file from symlink: ${l#$SIDECAR_STAGING/}"
done < <(find "$SIDECAR_STAGING/" -type l)

sign_count=0
sign_failed=0
sign_skipped=0
while IFS= read -r f; do
  # Skip if file is empty (defensive)
  [[ -s "$f" ]] || { sign_skipped=$((sign_skipped + 1)); continue; }
  if sign --force --sign "$SIGNING_IDENTITY" --options runtime --timestamp "$f" 2>/dev/null; then
    sign_count=$((sign_count + 1))
  elif codesign --display "$f" 2>&1 | grep -q "bundle format is ambiguous"; then
    # A file at a framework's root (Python.framework/Python): sign a copy
    # outside the bundle and put it back; the signature is in the Mach-O.
    tmpd=$(mktemp -d); cp -p "$f" "$tmpd/$(basename "$f")"
    if sign --force --sign "$SIGNING_IDENTITY" --options runtime --timestamp "$tmpd/$(basename "$f")"; then
      cp -p "$tmpd/$(basename "$f")" "$f"; sign_count=$((sign_count + 1))
    else
      sign_failed=$((sign_failed + 1)); warn "codesign FAILED on: $f (via copy)"
    fi
    rm -rf "$tmpd"
  else
    sign_failed=$((sign_failed + 1))
    warn "codesign FAILED on: $f"
    codesign --force --sign "$SIGNING_IDENTITY" --options runtime --timestamp "$f" 2>&1 | head -3 || true
  fi
done < <(
  # Find every Mach-O in $SIDECAR_STAGING/ by INSPECTING content
  # (file -b), not relying on file extension. Catches the PyInstaller
  # bootloader at $SIDECAR_STAGING/jura-sidecar (no extension), .so,
  # .dylib, and any other Mach-O object that PyInstaller may include
  # in future dependency updates. Sort by path length descending so
  # deepest files sign first (parents seal after children).
  find "$SIDECAR_STAGING/" -type f \
    \( -name "*.so" -o -name "*.dylib" -o ! -name "*.*" \) \
    -exec sh -c 'file -b "$1" 2>/dev/null | grep -q "Mach-O" && echo "$1"' _ {} \; 2>/dev/null \
  | awk '{print length($0), $0}' | sort -rn | cut -d' ' -f2-
)

if [[ $sign_failed -gt 0 ]]; then
  die "$sign_failed source file(s) failed codesign. Total OK: $sign_count, skipped: $sign_skipped."
fi
ok "Per-file signed $sign_count Mach-O binaries in $SIDECAR_STAGING/ (skipped $sign_skipped empty)."

# ── Copy model files ──────────────────────────────────────────────────
log "Copying model files into src-tauri/models/"
mkdir -p src-tauri/models
cp models/deepfake_classifier.joblib src-tauri/models/ 2>/dev/null || warn "deepfake_classifier.joblib not found in models/ — verify external USB mount."
cp models/univfd_probe.joblib src-tauri/models/ 2>/dev/null || warn "univfd_probe.joblib not found in models/ — verify external USB mount."

# B2 (v1.3.0): the AI image probe on CLIP, PE-Core and Community Forensics
# features, and the learned scan and screenshot gate. All four files must be
# present: without them the sidecar quietly uses the v10onnx probe, which is
# not what v1.3.0 was tested as. Encoders: model-assets-b2-v1 release.
for f in univfd_probe_b2.joblib content_gate.joblib pe-core-b16-224-features-fp16.onnx commfor-vits16-384-features-fp16.onnx; do
  [[ -f "models/$f" ]] || die "models/$f missing. The B2 probe ships in v1.3.0; fetch the encoders from the model-assets-b2-v1 release (scripts/b2-model-sha256.manifest)."
done
(cd models && shasum -a 256 -c <(grep -v '^\s*#' ../scripts/b2-model-sha256.manifest | grep -v '^\s*$' | sed 's#models/##')) >/dev/null \
  || die "B2 encoder files in models/ do not match scripts/b2-model-sha256.manifest."
cp models/univfd_probe_b2.joblib models/content_gate.joblib \
   models/pe-core-b16-224-features-fp16.onnx models/commfor-vits16-384-features-fp16.onnx src-tauri/models/

# CLIP (B4, BL-SIZE-001): the vision encoder and the precomputed prompt
# embeddings ship; the text encoder (243 MiB) does not. First prove, with
# the onnxruntime the sidecar was just frozen from, that encoding the
# prompts gives the committed array to within 1e-6, as release.yml does.
for f in clip-vit-b32-vision.onnx clip-vit-b32-vision.onnx.data clip-vit-b32-text.onnx clip-vit-b32-text.onnx.data; do
  [[ -f "models/$f" ]] || die "models/$f missing. Fetch the four CLIP files from the model-assets-clip-v1 release (scripts/onnx-model-sha256.manifest)."
done
(cd models && shasum -a 256 -c <(grep -E 'clip-vit-b32-(vision|text)\.onnx' ../scripts/onnx-model-sha256.manifest | sed 's#models/##')) >/dev/null \
  || die "CLIP ONNX files in models/ do not match scripts/onnx-model-sha256.manifest."
"$SIDECAR_PY" scripts/clip_text_embeddings.py check --models-dir models --embeddings-dir models \
  || die "The committed CLIP prompt embeddings do not match this build's onnxruntime. Do not ship the text encoder instead; find out why."
cp models/clip-vit-b32-vision.onnx models/clip-vit-b32-vision.onnx.data src-tauri/models/
cp models/clip-vit-b32-text-prompts.npy models/clip-vit-b32-text-prompts.json src-tauri/models/
rm -f src-tauri/models/clip-vit-b32-text.onnx src-tauri/models/clip-vit-b32-text.onnx.data
# TrustMark-Q weights (B1): fetched from Adobe's host into the bundled
# directory and checked against scripts/trustmark-model-sha256.manifest.
scripts/fetch-trustmark-models.sh src-tauri/models \
  || die "TrustMark weights could not be fetched or do not match scripts/trustmark-model-sha256.manifest."
ok "Model files: $(ls src-tauri/models/ | tr '\n' ' ')"

# ── Pre-bundle assertion: no stray model files may ship ───────────────
# tauri.conf.json bundles src-tauri/models/ wholesale, and this script
# builds from the working tree, so an untracked file sitting in that
# directory ships to users. CI cannot see it: its Repo hygiene job only
# ever sees tracked files, and the file this exists for
# (deepfake_classifier.joblib.bak-1.7.2) is gitignored. It shipped in the
# local v1.1.0 build of 9 September 2026 and was found inside the DMG by
# hand. BL-REL-001. The pattern is the one ci.yml uses, so the two guards
# agree on what "stray" means.
log "Asserting no stray model files in models/ or src-tauri/models/"
stray_models=$(find models src-tauri/models -type f \
  \( -name '*.bak*' -o -name '*.backup*' -o -name '*.old' \
     -o -name '*.orig' -o -name '*~' \) 2>/dev/null || true)
if [[ -n "$stray_models" ]]; then
  warn "Stray model files would be bundled into the .app:"
  printf '  %s\n' $stray_models >&2
  die "Refusing to build. Move them out of the bundled directory first (BL-REL-001)."
fi
ok "No stray model files."

# ── Cargo macro-cache invalidation ────────────────────────────────────
# tauri::generate_context! embeds the contents of ui/build/ at compile
# time. Cargo's incremental cache does NOT detect when files INSIDE
# ui/build/ change, it only watches Rust source. Result: rebuilding the
# frontend then running `cargo tauri bundle` re-signs the app with a
# stale embedded frontend (chunks with old content hashes). The .app
# passes codesign and launches, but users see the previous build's UI.
#
# Workaround (2026-05-21 incident): nuke the cargo fingerprint dir for
# jura-trace AND the release binary, then run `cargo build --release`
# explicitly so cargo re-runs the macro and re-embeds the fresh dist
# BEFORE the bundle step (which only bundles, never compiles).
log "Invalidating cargo macro cache + rebuilding (forces fresh frontend embed)"
rm -f "$CARGO_TARGET_BASE/${TARGET}/release/jura-trace"
rm -rf "$CARGO_TARGET_BASE/${TARGET}/release/.fingerprint/jura-trace-"*
# --features api,cli builds jura-trace-api and jura as well, and the bundle
# steps below pass the same features so tauri-cli puts them in the .app
# (v1.2.0 stage 5; tauri-cli bundles a [[bin]] only when its required
# features are passed).
(cd src-tauri && cargo build --release --target "$TARGET" --features api,cli)
[[ -x "$CARGO_TARGET_BASE/${TARGET}/release/jura-trace" ]] || die "cargo build --release did not produce the binary."
for bin in jura-trace-api jura; do
  [[ -x "$CARGO_TARGET_BASE/${TARGET}/release/$bin" ]] || die "cargo build --release did not produce $bin."
done
ok "Macro cache invalidated and binary rebuilt."

# ── Phase 1: build + sign .app only (NO DMG, NO notarisation yet) ─────
log "Phase 1: cargo tauri bundle --bundles app (signs .app top level)"
(cd src-tauri && cargo tauri bundle --bundles app --target "$TARGET" --features api,cli)

APP_PATH=$(find "$BUNDLE_DIR/macos" -maxdepth 1 -name "*.app" -type d | head -1)
[[ -n "$APP_PATH" ]] || die "No .app found under $BUNDLE_DIR/macos after Phase 1."
ok "Built .app: $APP_PATH"

# ── Phase 5a: per-file sign nested sidecar-bundle (belt-and-braces) ───
# Phase 0.5 above signs SOURCE at $SIDECAR_STAGING, which is the proper
# fix for the rc.29-class notarisation failure. Phase 5a here re-signs
# the SAME files inside the .app as a defensive idempotent pass — covers
# the case where cargo tauri bundle's Phase-1 signing strips or modifies
# nested sigs in any way we haven't anticipated. Cost: ~10-30 seconds of
# build time; risk of removal: a future Tauri release changes its
# bundler behaviour silently and we don't catch it until notarisation.
log "Phase 5a: per-file sign nested .so/.dylib in .app (belt-and-braces)"
log "(stderr is NOT redirected here — CI's silenced version is the bug we're diagnosing)"

SIDECAR_ROOT="$APP_PATH/Contents/Resources/sidecar-bundle"
[[ -d "$SIDECAR_ROOT" ]] || die "sidecar-bundle not in .app at $SIDECAR_ROOT. tauri.conf.json resources glob may be wrong."

count=0
failed=0
while IFS= read -r f; do
  if sign --force --sign "$SIGNING_IDENTITY" --options runtime --timestamp "$f"; then
    count=$((count + 1))
  elif codesign --display "$f" 2>&1 | grep -q "bundle format is ambiguous"; then
    # Tauri copies the framework's symlinks as plain files, so codesign
    # refuses Python.framework/Python as "ambiguous". Sign a copy outside
    # the bundle (the signature lives in the Mach-O) and put it back.
    tmpd=$(mktemp -d); cp -p "$f" "$tmpd/$(basename "$f")"
    if sign --force --sign "$SIGNING_IDENTITY" --options runtime --timestamp "$tmpd/$(basename "$f")"; then
      cp -p "$tmpd/$(basename "$f")" "$f"; count=$((count + 1))
    else
      failed=$((failed + 1)); warn "codesign FAILED on: $f (via copy)"
    fi
    rm -rf "$tmpd"
  else
    failed=$((failed + 1))
    warn "codesign FAILED on: $f"
    # Show extended attributes that might be blocking
    xattr -l "$f" 2>&1 | head -3
  fi
done < <(find "$SIDECAR_ROOT" -type f \( -name "*.so" -o -name "*.dylib" -o ! -name "*.*" \) -exec sh -c 'file -b "$1" | grep -q Mach-O && echo "$1"' _ {} \; | awk '{print length($0) "\t" $0}' | sort -rn | cut -f2-)

if [[ $failed -gt 0 ]]; then
  die "$failed nested file(s) failed codesign. See errors above. Total OK: $count."
fi
ok "Per-file signed $count nested Mach-O files."

# Sign bootloader
sign --force --sign "$SIGNING_IDENTITY" --options runtime --timestamp "$SIDECAR_ROOT/jura-sidecar"
ok "Signed sidecar bootloader."

# The command-line binaries (v1.2.0 stage 5), signed explicitly and
# required to be present.
for bin in jura-trace-api jura; do
  f="$APP_PATH/Contents/MacOS/$bin"
  [[ -x "$f" ]] || die "$bin is not in Contents/MacOS; the bundle was built without --features api,cli."
  sign --force --sign "$SIGNING_IDENTITY" --options runtime --timestamp "$f"
  ok "Signed $bin."
done

# Re-seal .app top level so nested hashes are embedded
sign --force --sign "$SIGNING_IDENTITY" --options runtime --timestamp "$APP_PATH"
ok "Re-sealed .app top level."

# ── Phase 5b: verify deep ─────────────────────────────────────────────
log "Phase 5b: verify deep signing"
codesign --verify --deep --strict --verbose=2 "$APP_PATH" 2>&1 | tail -5
ok "Deep signing verified."

# Spot-check nested files are signed by Y82C4P9L7F
log "Phase 5c: spot-check 5 nested files for TeamIdentifier=${TEAM_ID}"
checked=0
mis_signed=0
while IFS= read -r f; do
  checked=$((checked + 1))
  ident=$(codesign --display --verbose=2 "$f" 2>&1 | awk -F= '/^TeamIdentifier=/{print $2}' | head -1)
  if [[ "$ident" != "$TEAM_ID" ]]; then
    warn "MIS-SIGNED: $f Team='$ident'"
    mis_signed=$((mis_signed + 1))
  else
    ok "$(basename "$f") Team=$ident"
  fi
done < <(find "$SIDECAR_ROOT" -type f \( -name "*.dylib" -o -name "*.so" \) | head -5)
[[ $mis_signed -eq 0 ]] || die "$mis_signed of $checked sampled files mis-signed."

# ── Phase 6: regenerate .app, updater payload and DMG ─────────────────
# `--bundles app,dmg`, and the reason is a defect that shipped silently.
#
# This step used to run `--bundles dmg,updater`. On macOS `updater` is not
# a bundle target: the updater artefacts (.app.tar.gz and its minisign
# .sig) are produced as a by-product of the `app` target. Tauri said so in
# the log of every build, as a Warn line ("no updater-enabled targets were
# built. Please enable one of these targets: app, appimage, msi, nsis"),
# and nothing read it. The archive that ended up in bundle/macos/ was the
# one Phase 1 made, from the .app as it stood BEFORE Phase 5a's per-file
# signing and before this phase re-signed the sidecar launcher. On
# 9 September 2026 that archive was opened by hand: Contents/MacOS/
# jura-sidecar inside it was not signed at all, while the same file inside
# the DMG was. The archive is what tauri-plugin-updater installs, so the
# DMG was releasable and the update was not, and Phase 6.5 as then
# written could not tell (it scanned a directory this phase removes).
#
# With `app` in the list, Tauri rebuilds the .app, signs the launcher,
# gen-detectors, jura-trace and the bundle, writes a fresh archive and
# .sig from that signed state, and then builds the DMG from it. Phase 6.5
# opens the archive and proves it.
log "Phase 6: cargo tauri bundle --bundles app,dmg (re-signs, then archives, then DMG)"
(cd src-tauri && cargo tauri bundle --bundles app,dmg --target "$TARGET" --features api,cli)

DMG_PATH=$(find "$BUNDLE_DIR/dmg" -maxdepth 1 -name "*.dmg" | head -1)
[[ -n "$DMG_PATH" ]] || die "No DMG found after Phase 6 regenerate."
ok "DMG built: $DMG_PATH ($(du -sh "$DMG_PATH" | cut -f1))"

# ── Phase 6.5: verify the updater archive's .app has signed nested binaries ──
# Build-time gate that catches the rc.29 failure mode (Phase 6 regenerated
# unsigned nested files from source; the .app passed top-level verify but
# notarisation rejected 600+ nested .so/.dylib).
#
# Rewritten 9 September 2026 after it was found to have never checked
# anything. It scanned "$APP_PATH/Contents/Resources/sidecar-bundle", but
# Phase 6's `cargo tauri bundle --bundles dmg,updater` removes that .app
# once it has packaged it, so `find` ran against a missing directory with
# stderr silenced, counted zero files, and the gate reported
# "All 0 nested Mach-O binaries in final .app signed". A gate that passes
# on an empty set is the BL-SILENT-001 pattern, in the release script.
#
# Two changes. It now inspects the updater archive, which is the artefact
# the release exists to deliver, by extracting it to a temp dir on the
# same disk and scanning that .app. And it refuses to pass unless it has
# checked at least one binary and confirmed the bundled version.
log "Phase 6.5: verify nested signing inside the updater archive"

UPDATER_TGZ_CHECK=$(find "$BUNDLE_DIR/macos" -maxdepth 1 -name "*.app.tar.gz" | head -1)
[[ -n "$UPDATER_TGZ_CHECK" ]] || die "No updater .app.tar.gz found after Phase 6; nothing to verify."
VERIFY_TMP=$(mktemp -d "$CARGO_TARGET_BASE/verify-XXXXXX")
trap 'rm -rf "$VERIFY_TMP"' EXIT
tar -xzf "$UPDATER_TGZ_CHECK" -C "$VERIFY_TMP"
VERIFY_APP=$(find "$VERIFY_TMP" -maxdepth 1 -name "*.app" -type d | head -1)
[[ -n "$VERIFY_APP" ]] || die "The updater archive contains no .app at its top level."

bundled_ver=$(/usr/libexec/PlistBuddy -c "Print CFBundleShortVersionString" "$VERIFY_APP/Contents/Info.plist" 2>/dev/null || true)
declared_ver=$(grep -m1 '"version"' src-tauri/tauri.conf.json | sed -E 's/.*"version": *"([^"]+)".*/\1/')
[[ "$bundled_ver" == "$declared_ver" ]] || die "Bundled version '$bundled_ver' does not match tauri.conf.json '$declared_ver'."
ok "Updater archive carries $VERIFY_APP at version $bundled_ver."

mis_signed=0
checked=0
while IFS= read -r f; do
  checked=$((checked + 1))
  ident=$(codesign --display --verbose=2 "$f" 2>&1 | awk -F= '/^TeamIdentifier=/{print $2}' | head -1)
  if [[ "$ident" != "$TEAM_ID" ]]; then
    mis_signed=$((mis_signed + 1))
    warn "POST-BUNDLE MIS-SIGNED: ${f#$VERIFY_TMP/} Team='${ident:-NONE}'"
  fi
done < <(
  find "$VERIFY_APP" -type f \
    \( -name "*.so" -o -name "*.dylib" -o ! -name "*.*" \) \
    -exec sh -c 'file -b "$1" 2>/dev/null | grep -q "Mach-O" && echo "$1"' _ {} \;
)

if [[ $checked -eq 0 ]]; then
  die "Phase 6.5 found no Mach-O binaries to check inside the updater archive. \
That is not a pass; the scan path is wrong or the archive is empty."
fi
if [[ $mis_signed -gt 0 ]]; then
  die "$mis_signed of $checked nested Mach-O binaries in the updater archive are mis-signed. \
This is the rc.29-class notarisation failure mode. Phase 0.5 (source signing) or Phase 5a \
(in-.app signing) is not effective; investigate cargo tauri bundle behaviour."
fi
# Judge by the exit status, not by whether codesign printed anything: with
# --verbose it reports "valid on disk" and "satisfies its Designated
# Requirement" on stderr when it SUCCEEDS, and the first version of this
# check read those as a failure and refused a good build (9 September 2026).
deep_out=$(codesign --verify --deep --strict --verbose=2 "$VERIFY_APP" 2>&1); deep_rc=$?
if [[ $deep_rc -ne 0 ]]; then
  warn "codesign --verify --deep --strict on the archive's .app failed (exit $deep_rc):"
  printf '%s\n' "$deep_out" | grep -vE '^--(prepared|validated):' | sed 's/^/  /' >&2
  die "The .app inside the updater archive does not pass deep verification. \
The DMG may still be fine; the archive is what the auto-updater installs, so this blocks release."
fi
rm -rf "$VERIFY_TMP"; trap - EXIT
ok "All $checked nested Mach-O binaries in the updater archive signed by Team=$TEAM_ID; deep verify passed."

# ── Phase 7: codesign the DMG itself ──────────────────────────────────
log "Phase 7: codesign the DMG"
sign --force --sign "$SIGNING_IDENTITY" --timestamp "$DMG_PATH"
codesign --verify --verbose=2 "$DMG_PATH" 2>&1 | tail -3
ok "DMG signed."

# ── Phase 7.5: copy DMG to friendly release name ──────────────────────
# The Tauri bundler emits "Jura Trace_<ver>_aarch64.dmg" (raw productName
# with space). The release workflow and release-body table expect the
# friendly name "JuraTrace-<ver>-macOS-AppleSilicon.dmg". Produce that
# copy here so you can upload it directly with gh release upload.
#
# The UPDATER archives (.app.tar.gz + .sig) must NOT be renamed — the
# manifest job and Cloudflare worker match them by their raw Tauri suffix.
# Upload those raw; only the DMG gets the friendly name.
_RAW_DMG_BASENAME="$(basename "$DMG_PATH")"
# Extract version from the raw filename: strip prefix up to first "_" and
# suffix from the second "_" onwards → e.g. "1.0.0" or "0.9.0-rc.25".
_VER="$(echo "$_RAW_DMG_BASENAME" | sed 's/^Jura Trace_//' | sed 's/_aarch64\.dmg$//')"
FRIENDLY_DMG_PATH="$(dirname "$DMG_PATH")/JuraTrace-${_VER}-macOS-AppleSilicon.dmg"
# Copy deferred to Phase 8 (after staple) so the friendly DMG carries the
# notarisation ticket. Pre-staple copying shipped an unstapled DMG. 2026-06-18.

# ── Phase 8 (optional): notarise + staple ─────────────────────────────
if [[ "$NOTARISE" == "1" ]]; then
  log "Phase 8: notarise via xcrun notarytool (may take 1-10 min)"
  if [[ "$USE_KEYCHAIN_PROFILE" == "1" ]]; then
    # Read creds from the macOS keychain profile — no env-var plumbing.
    xcrun notarytool submit "$DMG_PATH" \
      --keychain-profile "$NOTARY_PROFILE" \
      --wait
  else
    xcrun notarytool submit "$DMG_PATH" \
      --apple-id "$APPLE_ID" \
      --password "$APPLE_PASSWORD" \
      --team-id "$APPLE_TEAM_ID" \
      --wait
  fi
  ok "Notarisation accepted."

  log "Stapling notarisation ticket to DMG"
  xcrun stapler staple "$DMG_PATH"
  xcrun stapler validate "$DMG_PATH"
  # The standalone .app may already be gone: `cargo tauri bundle --bundles
  # updater` tars it into .app.tar.gz and removes the original. That is fine,
  # the .app inside the tarball is signed and notarised-by-cdhash so an
  # auto-update passes Gatekeeper via the online check. Staple it only if it
  # still exists, and never fail the build over it (this was the spurious
  # exit 66 on the v1.0.0 build).
  if [[ -e "$APP_PATH" ]]; then
    xcrun stapler staple "$APP_PATH" && xcrun stapler validate "$APP_PATH" \
      || warn "Could not staple standalone .app (non-fatal; updater payload unaffected)."
  else
    warn ".app already consumed by updater bundling, skipping standalone .app staple (non-fatal)."
  fi
  # Copy the STAPLED raw DMG to the friendly name now, so the upload artefact
  # carries the notarisation ticket.
  cp "$DMG_PATH" "$FRIENDLY_DMG_PATH"
  xcrun stapler validate "$FRIENDLY_DMG_PATH" \
    || die "Friendly DMG copy is unexpectedly unstapled, aborting."
  spctl --assess --verbose=2 --type install "$DMG_PATH" 2>&1 | tail -3
  ok "Stapled + Gatekeeper-validated. Friendly DMG: $FRIENDLY_DMG_PATH"
else
  # Not notarising, still produce the friendly-named copy for upload.
  cp "$DMG_PATH" "$FRIENDLY_DMG_PATH"
  ok "Friendly DMG copy (not notarised): $FRIENDLY_DMG_PATH"
fi

# ── Final summary ─────────────────────────────────────────────────────
log "Build complete"
_UPDATER_TGZ="$(find "$BUNDLE_DIR/macos" -name "*.app.tar.gz" | head -1)"
_UPDATER_SIG="$(find "$BUNDLE_DIR/macos" -name "*.app.tar.gz.sig" | head -1)"
echo
echo "Raw DMG:        $DMG_PATH"
echo "Friendly DMG:   $FRIENDLY_DMG_PATH"
echo ".app:           $APP_PATH"
echo "Updater:        ${_UPDATER_TGZ}"
echo "Updater .sig:   ${_UPDATER_SIG}"
echo
if [[ "$NOTARISE" == "1" ]]; then
  echo "Status: Signed + Notarised + Stapled. Installable on any Mac."
else
  echo "Status: Signed (not notarised). Installable on YOUR Mac. Other Macs will see Gatekeeper warning."
fi
echo
echo "To install locally:"
echo "  open \"$DMG_PATH\""
echo
echo "---- Upload commands for gh release upload ----"
echo
echo "  # Friendly-named installer (what the release-body table links to):"
echo "  gh release upload ${_VER:+v${_VER}} \"${FRIENDLY_DMG_PATH}\" --repo Jura-Labs/jura-trace"
echo
echo "  # Updater archives — upload RAW, do NOT rename:"
echo "  #   The manifest job and Cloudflare worker match these by their raw Tauri suffix."
if [[ -n "${_UPDATER_TGZ}" ]]; then
  echo "  gh release upload ${_VER:+v${_VER}} \"${_UPDATER_TGZ}\" --repo Jura-Labs/jura-trace"
fi
if [[ -n "${_UPDATER_SIG}" ]]; then
  echo "  gh release upload ${_VER:+v${_VER}} \"${_UPDATER_SIG}\" --repo Jura-Labs/jura-trace"
fi
echo
echo "  # Replace v${_VER} with the actual tag if it differs (e.g. v${_VER}-rc.26)."
echo "------------------------------------------------"
