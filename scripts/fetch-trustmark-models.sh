#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
#
# Fetch Adobe's TrustMark variant Q weights into models/ and check them
# against scripts/trustmark-model-sha256.manifest (B1, BL-WM-001).
# A file whose hash does not match is deleted and the script fails.
#
# Usage: scripts/fetch-trustmark-models.sh [destination-dir]   (default: models)
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
DEST="${1:-$ROOT/models}"
BASE_URL="https://cai-watermark.adobe.net/watermarking/trustmark-models"
MANIFEST="$ROOT/scripts/trustmark-model-sha256.manifest"

sha256() {
  if command -v sha256sum >/dev/null 2>&1; then sha256sum "$1" | cut -d' ' -f1
  else shasum -a 256 "$1" | cut -d' ' -f1; fi
}

mkdir -p "$DEST"
grep -v '^\s*#' "$MANIFEST" | grep -v '^\s*$' | while read -r want path; do
  name="$(basename "$path")"
  out="$DEST/$name"
  if [ -f "$out" ] && [ "$(sha256 "$out")" = "$want" ]; then
    echo "ok (already present): $name"
    continue
  fi
  echo "fetching $name"
  curl --fail --silent --show-error --location --retry 3 -o "$out.part" "$BASE_URL/$name"
  got="$(sha256 "$out.part")"
  if [ "$got" != "$want" ]; then
    rm -f "$out.part"
    echo "SHA-256 mismatch for $name: got $got, want $want" >&2
    exit 1
  fi
  mv "$out.part" "$out"
  echo "ok: $name"
done
