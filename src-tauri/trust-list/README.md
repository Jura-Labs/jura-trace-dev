# C2PA Trust Lists — Vendored PEM Bundles

This directory contains the four official C2PA trust list PEM bundles that
Jura Trace compiles into the validator binary via `include_str!` in
`src/c2pa.rs`. They are loaded into `c2pa::Settings` at Reader construction
so well-known signers (Google, Adobe, Truepic, etc.) resolve as trusted
rather than `signingCredential.untrusted`.

## Sources

| File | Source | Purpose |
|------|--------|---------|
| `C2PA-TRUST-LIST.pem` | `raw.githubusercontent.com/c2pa-org/conformance-public/main/trust-list/C2PA-TRUST-LIST.pem` | Current signing CAs (34 certs) |
| `C2PA-TSA-TRUST-LIST.pem` | `raw.githubusercontent.com/c2pa-org/conformance-public/main/trust-list/C2PA-TSA-TRUST-LIST.pem` | Current timestamp authorities (24 certs) |
| `ITL-anchors.pem` | `raw.githubusercontent.com/contentauth/verify-site/main/static/trust/anchors.pem` | Interim Trust List anchors — legacy, frozen Jan 2026, required for content signed before then (27 certs) |
| `ITL-allowed.pem` | `raw.githubusercontent.com/contentauth/verify-site/main/static/trust/allowed.pem` | Interim Trust List end-entity allowlist (115 certs) |
| `valid_eku_oids.cfg` | c2pa-rs 0.91.3, `src/crypto/cose/valid_eku_oids.cfg` (identical in 0.90.20 and 0.92.3) | The signing-certificate EKUs c2pa-rs accepts by default. Passed as `trust.trust_config`, because 0.91 drops this default once trust anchors are set (0.92 keeps it; see `trust_settings` in `src/c2pa.rs`) |

## How the bundles are registered

All four bundles together are one `manifest` trust anchor: claim signers are
checked against all 200 certificates. `C2PA-TSA-TRUST-LIST.pem` and
`ITL-anchors.pem` are registered a second time as a `tsa` trust anchor,
because from c2pa-rs 0.92 a time-stamp is checked against `tsa` anchors only.
Jura Trace's own time-stamps come from DigiCert's public TSA, whose root is in
`ITL-anchors.pem`, not in the C2PA TSA list.

## Refresh Policy

**Last fetched**: 2026-12-01

The current C2PA Trust List and TSA Trust List are live documents — new CAs
are added as vendors complete the Conformance Program. Refresh cadence:

- Refresh on every minor release (e.g. 0.9 → 1.0, 1.0 → 1.1).
- Refresh out-of-band if a Validator conformance round flags a missing CA.
- Run `scripts/refresh-trust-lists.sh` to refresh the two live lists. It
  names every certificate added or removed and writes the date to
  `FETCHED`, which the app reports as `provenance.trustListFetched`.
- `scripts/refresh-trust-lists.sh --check` compares without installing. The
  weekly `trust-list-drift` workflow runs it and fails, naming the
  certificates, when upstream has changed.

The ITL bundles are frozen as of January 2026 and should not change, but we
still ship them because third-party assets signed before Jan 2026 continue
to chain to them.

## Verification

After refreshing, verify each file parses cleanly:

```bash
for f in *.pem; do
  echo "$f: $(grep -c 'BEGIN CERTIFICATE' $f) certs"
done
```

Expected counts after the 2026-12-01 refresh: 34 / 24 / 27 / 115
(total 200 trust anchors). The ITL bundles are unchanged since 2026-04-22.
