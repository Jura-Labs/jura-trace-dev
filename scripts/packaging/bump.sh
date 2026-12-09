#!/bin/bash
# Write the winget manifests and the Homebrew cask for a published release.
# Usage: scripts/packaging/bump.sh 1.3.0
# Reads asset SHA-256 digests from the GitHub release (no download).
set -euo pipefail
V=${1:?version, e.g. 1.3.0}
REPO=Jura-Labs/jura-trace
cd "$(dirname "$0")/../.."
assets=$(gh api "repos/$REPO/releases/tags/v$V" --jq '.assets[] | [.name, (.digest // "")] | @tsv')
dg() { printf '%s\n' "$assets" | awk -F'\t' -v n="$1" '$1==n {sub(/^sha256:/,"",$2); print $2}'; }
exe=$(dg "JuraTrace-$V-Windows-x64-setup.exe"); msi=$(dg "JuraTrace-$V-Windows-x64.msi"); dmg=$(dg "JuraTrace-$V-macOS-AppleSilicon.dmg")
for x in exe msi dmg; do [ -n "${!x}" ] || { echo "no digest for the $x asset of v$V" >&2; exit 1; }; done
date=$(gh api "repos/$REPO/releases/tags/v$V" --jq '.published_at[0:10]')
src=$(ls -d packaging/winget/manifests/j/JuraLabs/JuraTrace/*/ | sort -V | tail -1)
dst=packaging/winget/manifests/j/JuraLabs/JuraTrace/$V
[ "${src%/}" = "$dst" ] || cp -R "$src" "$dst"
up() { tr '[:lower:]' '[:upper:]' <<<"$1"; }
for f in "$dst"/*.yaml; do
  sed -i '' -E "s/^PackageVersion: .*/PackageVersion: $V/; s#/v[0-9][^/]*/JuraTrace-[0-9][^-]*-#/v$V/JuraTrace-$V-#; s#releases/tag/v.*#releases/tag/v$V#; s/^ReleaseDate: .*/ReleaseDate: $date/" "$f"
done
f="$dst/JuraLabs.JuraTrace.installer.yaml"
awk -v e="$(up "$exe")" -v m="$(up "$msi")" '/InstallerSha256/ {n++; sub(/: .*/, ": " (n==1 ? e : m))} {print}' "$f" > "$f.new" && mv "$f.new" "$f"
c=packaging/homebrew/Casks/jura-trace.rb
sed -i '' -E "s/^  version \".*\"/  version \"$V\"/; s/^  sha256 \".*\"/  sha256 \"$dmg\"/" "$c"
echo "winget: $dst"; echo "cask:   $c (version $V)"
