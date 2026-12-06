# Jura Trace copy review: shared vocabulary (W48-17)

Every worker uses these words. Where a finding's proposed text uses a different
name for the same thing, use the name below instead and say so in your ledger.

## Verdict bands (the headline result)
- High Trust, Uncertain, Low Trust, Inconclusive. Source: `trustLevelLabel()` in ui/src/lib/types.ts.
- Never use as verdict labels: Authentic, Review, Suspicious, Insufficient signal, Moderate, Concern, verified.
- The small pill/badge beside the headline is REMOVED (VER-001, VER-002, DES-003). Help text that describes
  the badge (HLP1-061, HLP1-065) must instead say the headline shows the band name and a plain next step.
- Authentic / Inconclusive / Synthetic are the AI check's own readings only, never the headline result.

## Status words (rows and card headers, decision 4, W48-17 P8)
One map in ui/src/lib/scoring.ts (`DETECTOR_STATUS`, `CREDENTIALS_STATUS`). Import it; do not retype the words.
- Content Credentials: **Found**, **Not found**, **Could not be read**, **Not checked**, **Signature valid**,
  **Signature failed**; with a valid signature, **Signer on a trust list** or **Signer not on a trust list**.
  "Not found" is never "Not checked": with no credentials the check still ran (`credentialsRowState()`).
- Detector rows (editing, AI, file details): **Flagged**, **Nothing flagged**, **Inconclusive**, **Not checked**.
- Never as a status: Clear, Not run, Concern, Pass, Triggered, Clean, Invalid, Not present
  (a design-rules test fails on "Clear" and "Not run").
- Colour: amber for Flagged and for a signer no trust list vouches for (or valid credentials that say AI was
  used); cinnabar only for Signature failed; lapis for a signature made on this computer; no green (green
  belongs to the band); Not checked is never a warning colour.

## Check (detector) names
Full names: `DETECTOR_ID_LABELS`; Signal Map short names: `DETECTOR_SHORT_LABELS`
(both in ui/src/lib/detectorLabels.ts, already updated on this branch). Import them; do not retype names.
- deepfake (GBM): **AI classifier**. Not Deepfake, Machine learning classifier, AI Generation Detection, GBM v4.
- clip (UnivFD probe): **AI image comparison**. Not CLIP, CLIP Detection, Visual embedding probe, UnivFD.
  Help may add once, in a technical section: "(a probe on image features from three encoders, CLIP, PE-Core and
  Community Forensics, in the manner of UnivFD in the research)". From v1.3.0 this is the B2 probe.
- exif_anomaly: Camera metadata. c2pa: Content Credentials. ela: Error level analysis (ELA).
  noise: Noise analysis. copy_move: Copy-move check. jpeg_ghost: JPEG ghost. segmented_ela: Regional ELA.
  colour_temperature: Colour temperature. npr / shadow_consistency / splice_boundary: Neighbouring pixels,
  Shadow consistency, Splice boundary, each "(on demand)" where the list mixes them with automatic checks.

## Other terms
- Check depth: **Quick** and **Deep** (VER-015). "Standard" is the network mode only.
- Network modes: **Standard** (offline) and **Enhanced** (allows online features).
- Report formats: **Short** and **Full**.
- Signature on a file: **Content Credentials** (not seal, manifest, credential, provenance). "C2PA" may appear
  once per page as "(the C2PA standard)".
- Signing mode: **Local Signing**. "Sovereign" only once, in help, as the older name. Conformant Signing is not offered.
- The list of files on Protect/Monitor: **library** (not collection, catalogue, archive, asset database).
- URL monitoring: **Watched Locations** (not Monitor URLs, URL Watchlist).
- Audit log: **activity log**.
- Engine status: **Analysis Engine running** / **Analysis Engine not running**.
- Organisation: **Jura Labs CIC** (not Juralabs).
- Never write that Trace can verify, prove or guarantee a fact; it shows evidence for a person to judge.

## Style
- Sentence case for headings, buttons and labels. No all-caps micro-labels.
- Number ranges with "to", not dashes. No em dashes, and no hyphen or dash used to break a sentence.
- Plain English for non-native readers; short sentences.
- Privacy claims are never absolute: name the optional features that go online
  (reverse image search, Watched Locations, URL checks, update checks, certificate timestamps).
