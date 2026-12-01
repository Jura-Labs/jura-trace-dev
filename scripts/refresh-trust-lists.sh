#!/usr/bin/env bash
# refresh-trust-lists.sh: compare or refresh the two live C2PA trust lists.
#
# Usage:
#   ./scripts/refresh-trust-lists.sh           # refresh: install the upstream copies
#   ./scripts/refresh-trust-lists.sh --check   # compare only; exit 1 if upstream differs
#
# Live lists, compared and refreshed:
#   src-tauri/trust-list/C2PA-TRUST-LIST.pem       signing CAs
#   src-tauri/trust-list/C2PA-TSA-TRUST-LIST.pem   timestamp authorities
#
# The Interim Trust List bundles (ITL-anchors.pem, ITL-allowed.pem) were
# frozen in January 2026 and are left as they are (BL-C2PA-001). Content
# signed before then still chains to them.
#
# Both modes print the before and after counts and name every certificate
# added or removed, by subject and SHA-256 fingerprint. A refresh also writes
# today's date to src-tauri/trust-list/FETCHED (compiled into the app and
# reported as `provenance.trustListFetched`) and to the README.
#
# After a refresh, update the expected counts in src-tauri/src/c2pa.rs
# (search for "trust bundles") and in src-tauri/trust-list/README.md, then
# run the conformance vectors and the 217-image golden set.

set -euo pipefail

MODE="refresh"
if [[ "${1:-}" == "--check" ]]; then
  MODE="check"
elif [[ -n "${1:-}" ]]; then
  echo "usage: $0 [--check]" >&2
  exit 2
fi

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"
TRUST_DIR="${PROJECT_ROOT}/src-tauri/trust-list"
BASE="https://raw.githubusercontent.com/c2pa-org/conformance-public/main/trust-list"
LISTS=("C2PA-TRUST-LIST.pem" "C2PA-TSA-TRUST-LIST.pem")

command -v openssl >/dev/null || { echo "error: openssl is required" >&2; exit 1; }

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "${TMP_DIR}"' EXIT

# One line per certificate: "<sha256 fingerprint>  <subject>", sorted.
describe() {
  local pem="$1" out="$2" dir
  dir="$(mktemp -d "${TMP_DIR}/split.XXXX")"
  awk -v dir="${dir}" '
    /-----BEGIN CERTIFICATE-----/ { n++; f = sprintf("%s/%04d.pem", dir, n) }
    f { print > f }
    /-----END CERTIFICATE-----/ { close(f); f = "" }
  ' "${pem}"
  : > "${out}"
  for c in "${dir}"/*.pem; do
    [[ -e "${c}" ]] || continue
    fp="$(openssl x509 -in "${c}" -noout -fingerprint -sha256 | sed 's/^.*=//')"
    subj="$(openssl x509 -in "${c}" -noout -subject -nameopt oneline | sed 's/^subject= *//')"
    echo "${fp}  ${subj}" >> "${out}"
  done
  sort -o "${out}" "${out}"
}

differs=0
for name in "${LISTS[@]}"; do
  url="${BASE}/${name}"
  curl -sSfL --retry 3 -o "${TMP_DIR}/${name}" "${url}" || { echo "error: failed to fetch ${url}" >&2; exit 1; }
  new_count="$(grep -c 'BEGIN CERTIFICATE' "${TMP_DIR}/${name}" || true)"
  if [[ "${new_count}" -lt 1 ]]; then
    echo "error: ${url} contains no certificates; refusing to use it" >&2
    exit 1
  fi
  old_count="$(grep -c 'BEGIN CERTIFICATE' "${TRUST_DIR}/${name}" || true)"

  describe "${TRUST_DIR}/${name}" "${TMP_DIR}/${name}.old.txt"
  describe "${TMP_DIR}/${name}" "${TMP_DIR}/${name}.new.txt"
  added="$(comm -13 "${TMP_DIR}/${name}.old.txt" "${TMP_DIR}/${name}.new.txt")"
  removed="$(comm -23 "${TMP_DIR}/${name}.old.txt" "${TMP_DIR}/${name}.new.txt")"

  if [[ -z "${added}" && -z "${removed}" ]]; then
    echo "${name}: unchanged (${old_count} certificates)"
    continue
  fi
  differs=1
  echo "${name}: ${old_count} vendored, ${new_count} upstream"
  [[ -n "${added}" ]] && echo "${added}" | sed 's/^/  + /'
  [[ -n "${removed}" ]] && echo "${removed}" | sed 's/^/  - /'
done

if [[ "${MODE}" == "check" ]]; then
  if [[ "${differs}" -eq 1 ]]; then
    echo ""
    echo "The vendored trust lists differ from upstream. Run scripts/refresh-trust-lists.sh."
    exit 1
  fi
  echo "The vendored trust lists match upstream."
  exit 0
fi

if [[ "${differs}" -eq 0 ]]; then
  echo "Nothing to refresh."
  exit 0
fi

for name in "${LISTS[@]}"; do
  cp "${TMP_DIR}/${name}" "${TRUST_DIR}/${name}"
done
today="$(date -u +%Y-%m-%d)"
printf '%s\n' "${today}" > "${TRUST_DIR}/FETCHED"
tmp_readme="$(mktemp)"
sed "s/^\*\*Last fetched\*\*:.*/**Last fetched**: ${today}/" "${TRUST_DIR}/README.md" > "${tmp_readme}"
mv "${tmp_readme}" "${TRUST_DIR}/README.md"

echo ""
echo "Installed. FETCHED and the README now say ${today}."
echo "Next: update the expected counts in src-tauri/src/c2pa.rs and the README,"
echo "then run the conformance vectors and the golden set."
