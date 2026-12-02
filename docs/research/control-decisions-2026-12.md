# Staying in control: decisions (1 December 2026)

Paul's decisions on the two research notes in this folder,
`control-identity-standards-2026-12.md` and `control-protect-design-2026-12.md`.

## For v1.3.0

1. Fix the false "AI-generated" result: Verify matched AI tool names as
   substrings anywhere in a `c2pa.actions` assertion, including the signer's
   name (`c2pa.rs` `detect_ai_from_assertions`), so "Influx Press" read as
   Flux.
2. Stop declaring every "created" file a camera capture: add "How this was
   made" (human-made, edited with AI help, AI-generated) with an optional model
   name, written as the IPTC digital source type and `softwareAgent`.
3. Write the AI training permission under the current label,
   `cawg.training-mining`, not `c2pa.training-mining` (removed in C2PA 2.0).
4. Put the signing organisation's name in the per-install certificate instead
   of "Jura Labs CIC".
5. The TrustMark-Q watermark carries a random 61-bit ID per signed file, kept
   in a local register with a copy of the credentials. Nothing identifying
   goes in the mark.
6. A valid C2PA credential from a signer that is not trusted no longer adds
   to the score.
7. How the watermark goes into Content Credentials (Paul, 1 December 2026,
   on the TrustMark approach review):
   1. The soft-binding `alg` is Adobe's registered `com.adobe.trustmark.Q`,
      not a Jura-named entry. The review suggests asking the C2PA Technical
      Working Group and Adobe two sets of questions before the v1.3.0 tag,
      since the answers could change this; the questions are drafted and
      sending them is Paul's call.
   2. The value is a CBOR byte string holding the UTF-8 text `1*` followed by
      the 61 bits, after Adobe's `<schema>*<bits>` form. The register keeps
      the ID itself, so the form can change later at no cost.
   3. The action is `c2pa.watermarked` (C2PA 2.2, where Trace's manifests
      are), moving to `c2pa.watermarked.bound` when the claim version moves.
   4. The register keeps a small thumbnail of each marked copy, shown beside
      the checked picture on a register match. A picture fingerprint later.
   5. Marking is chosen file by file, with a sensitive-work warning and a box
      to tick. Batch marking works on selected files only.

## Later

- Sharing (open, members only, private) as a stated intent beside licence and
  AI use.
- The evidence bundle: type, label and SHA-256 of supporting files, sealed
  with the Verification Record's signature pattern, referenced by one hash in
  the image's credentials.
- Verified organisation identity through a CAWG identity assertion. **To be
  reviewed again in more detail before any release plans it, to decide
  whether it is still needed** (Paul, 1 December 2026).
- Watermark lookups beyond this install (Paul, 1 December 2026). A mark
  carries a random ID that only the install that made it can resolve, unless
  the credentials are still attached. Two routes to look at:
  1. Sharing register entries: the owner exports an ID with its credentials
     (a `.c2pa` manifest store plus a small index) for a partner to import.
  2. A shared lookup service that installs can publish to and query, along
     the lines of the C2PA soft-binding resolution API.
- Investigate Jura Labs acting as a content credentials soft-binding
  resolution provider, after the release (Paul, 1 December 2026).
