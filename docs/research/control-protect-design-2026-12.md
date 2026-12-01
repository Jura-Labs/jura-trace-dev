# Protect: "Staying in control". What Trace writes today, and a design

**Date:** 1 December 2026. **Branch read:** `feat/b1-trustmark-port` at `45e6f091`.
**Scope:** code review and design proposal. No code was changed. Nothing here was run: every finding is from reading the code, and is marked where a run would settle it.
**Companion:** a separate note covers the standards (C2PA, CAWG, IPTC, soft bindings). Items that wait on it are marked **[standards]**.

Paths are relative to the repo root. `c2pa.rs` means `src-tauri/src/c2pa.rs`. `protect` means `ui/src/routes/protect/+page.svelte`. `verify` means `ui/src/routes/verify/+page.svelte`.

## Summary

1. A signed file names **Jura Labs CIC** as the signer, on every install. The name the user types is written into the manifest but is never shown back by Trace's own Verify page.
2. "I created this content" always writes `digitalCapture` (a camera photo). The form has no way to say AI was used. The help text tells users to pick it for scans too.
3. The name the user types is also copied into the actions assertion. Trace's own reader scans that assertion for AI product names. A signer called "Canva Community Trust" or "Leonardo Fund" would make Trace report its own file as AI-generated and cap it at 25.
4. AI training permission is derived from the licence. Only CC0 gives "allowed". The user cannot set it.
5. The watermark that the Protect page would call today is the old one, with a free-text payload such as an organisation name. The new TrustMark endpoints exist in the sidecar but nothing in Rust or the UI calls them.
6. Recommended ID: 61 random bits per signed file, kept in a private register on the device with a copy of the signed record. A lookup starts local and moves to the organisation's own website later.
7. Two further fields were added to the brief on 1 December. **Sharing** (Open, Members only, Private) should be a third control beside licence and AI use, not a replacement for either, and can only ever be a statement of intent. **Evidence** should be a small sealed bundle that lists each item by type, label and SHA-256, signed with the same detached-signature pattern as the Verification Record. The picture's credentials should carry one hash of the bundle, not the list. See 3.6 and 3.7.

## 1. What Protect writes today

### 1.1 Inputs

| Input | Where | Default | Notes |
|---|---|---|---|
| Creator Name (free text, required) | `protect:3286-3304` (single), `protect:1709-1730` (batch) | Pre-filled from the file's EXIF Artist field (`protect:691-693`) | Placeholder is "e.g. Jane Smith / National Archive UK" (`protect:3299`, `1721`, `3561`) |
| Licence (six options) | `protect:3313-3331` | "All Rights Reserved" (`protect:225`) | Values must match `license_to_uri` (`c2pa.rs:437-447`) |
| "What is this signature recording?" (two radios) | `protect:3340-3380` | "I created this content" (`protect:229`) | Maps to `SignAction::Created` or `Published` (`c2pa.rs:503-507`, `lib.rs:1094-1102`) |
| Timestamp yes or no (asked once, Standard network mode) | `protect:259-264`, `lib.rs:1108-1116` | Ask | Sends a hash of the signature to DigiCert (`c2pa.rs:373`) |
| Signing mode | Read-only on Protect (`protect:241`, `1206-1229`) | Local Signing | Conformant import is hidden: `V1_SHOW_CONFORMANT_SIGNING = false` (`ui/src/lib/featureFlags.ts:36`) |

The UI call is `signAsset(assetId, creatorName, license, action)` (`ui/src/lib/api.ts:427-435`), to the `sign_asset` command (`lib.rs:1031-1040`), to `sign_file_with_active_mode` (`c2pa.rs:2897-2905`), to `sign_file` (`c2pa.rs:529-538`).

### 1.2 What the manifest contains

Written by Trace in `sign_file`:

| Assertion or field | Content | From | Line |
|---|---|---|---|
| `claim_generator` | `Jura Trace/<version>` | Fixed | `c2pa.rs:569` |
| `claim_generator_info` | name "Jura Trace", version | Fixed | `c2pa.rs:566-568` |
| `title` | The source **file name** | The file | `c2pa.rs:539-542`, `639` |
| `c2pa.actions`, action | `c2pa.created`, or `c2pa.published` (with `c2pa.opened` put in front by the Edit intent) | Radio choice | `c2pa.rs:511-516`, `598`, `680-682` |
| `c2pa.actions`, `softwareAgent` | name "Jura Trace", version, operating system (for example "macos") | Fixed | `c2pa.rs:559-565`, `599` |
| `c2pa.actions`, `parameters.name` | The **creator name** | Creator field | `c2pa.rs:600-602` |
| `c2pa.actions`, `digitalSourceType` | `.../digitalsourcetype/digitalCapture`, on Created only | **Fixed** | `c2pa.rs:604-608` |
| `stds.schema-org.CreativeWork` | `creator` (the name as a plain string), `copyrightNotice` (the licence label), `license` (URI, for the five CC licences and CC0 only) | Creator and Licence fields | `c2pa.rs:583-591`, `625-627` |
| `c2pa.training-mining` | Four entries: `c2pa.ai_generative_training`, `c2pa.ai_inference`, `c2pa.ai_training`, `c2pa.data_mining`. All `allowed` for CC0, all `notAllowed` for everything else | **Derived from the licence** | `c2pa.rs:459-477`, `629-632` |
| Parent ingredient | `parentOf`, added when the source already has a manifest; under Published the Edit intent makes one from the source file itself | The file | `c2pa.rs:654-668`, `670-682` |
| Signature | ES256, optional RFC 3161 timestamp | Timestamp choice | `c2pa.rs:684-690` |

c2pa-rs adds its own binding and housekeeping assertions (the data hash; a thumbnail if its default is on; the ingredient and `c2pa.opened` under the Edit intent). The code confirms the Edit intent behaviour (`c2pa.rs:610-615`, `670-682`) and that Trace-signed files carry a data hash (`c2pa.rs:5585`). I did not dump a signed file, so the full list of library-added assertions is not confirmed here. One `c2patool` dump of a file signed by the current build would settle it, and the standards note should be checked against that dump, not against this table.

There is **no** CAWG identity assertion, **no** soft-binding assertion, and **no** field for an AI tool or model.

### 1.3 The certificate (who other tools say signed it)

`ensure_certificate` generates a two-certificate chain per install, valid ten years (`c2pa.rs:231`, `277-278`, `318-319`):

| Certificate | Common name | Organisation | Line |
|---|---|---|---|
| CA | "Jura Trace Local CA" | **"Jura Labs CIC"** | `c2pa.rs:258-265` |
| Signing (end entity) | "Jura Trace Signing Certificate" | **"Jura Labs CIC"** | `c2pa.rs:304-311` |

Every install has its own keys, but every install's certificate carries the same names. The user's organisation appears nowhere in the certificate. The keys are in `<data_dir>/certs/jura_cert.pem` and `jura_key.pem` (`c2pa.rs:233-234`).

### 1.4 Statements that may be untrue

| # | Statement in the file | Why it may be untrue | Line |
|---|---|---|---|
| U1 | Source is `digitalCapture` | Fixed for every "Created" signing. Untrue for AI-generated images, AI-assisted edits, illustrations, composites and screenshots. The pre-seal summary shows it ("Source: digital camera capture", `protect:3423`, `1867`) but offers no other choice | `c2pa.rs:604-608` |
| U2 | Same, for scans | The form tells users to choose "created" for "digital scans of physical artefacts" (`protect:3358`, `1808`). A scan of a print or negative is not a digital capture in the IPTC vocabulary **[standards]** | `c2pa.rs:604-608` |
| U3 | Signer organisation is "Jura Labs CIC" | Jura Labs did not sign the file and holds none of the keys. Any validator that shows the certificate subject or issuer will name Jura Labs for a file signed by a charity or a newsroom | `c2pa.rs:262-265`, `308-311` |
| U4 | `c2pa.created` performed by `softwareAgent` Jura Trace | Trace did not create the content. It signed a file that already existed. Whether a sign-after-the-fact tool should write `c2pa.created` at all is a **[standards]** question | `c2pa.rs:597-603` |
| U5 | Training and mining "not allowed" on CC BY, CC BY-SA and similar | A policy the user never chose, attached to a licence that is itself permissive. The code comment calls per-file override "deferred to v1.1" | `c2pa.rs:454-458`, `467-471` |
| U6 | REST route always claims Created and `digitalCapture` | `POST` protect sign passes `SignAction::Created` with no way to change it | `src-tauri/src/api/routes.rs:652-657` |
| U7 | REST route ignores the signing mode | It calls `ensure_certificate` and `sign_file` directly, not `sign_file_with_active_mode`, so a Conformant install would still sign with the local certificate over the API | `src-tauri/src/api/routes.rs:645`, `652` |
| U8 | Audit log says `cert_type: "self-signed"` | Fixed text, wrong when Conformant mode is active. Local only, not in the file | `lib.rs:1145-1149` |

A related defect, not an untruth in the file but a wrong reading of it:

| # | Finding | Line |
|---|---|---|
| R1 | The creator name is copied into `c2pa.actions` as `parameters.name`. Trace's reader lower-cases the whole actions assertion and looks for AI product names as substrings: "canva", "leonardo", "flux", "copilot", "gemini", "firefly", "openai", "ideogram" and others. A signer whose name contains one is reported as "AI-generated (C2PA mentions ...)", takes the 0.25 penalty and the 25 cap. Names such as "Influx Press" match "flux". **From reading the code. Not run.** A one-line test with creator "Canva Community Trust" would confirm | write: `c2pa.rs:600-602`; read: `c2pa.rs:2206-2227`, `2281-2301`; cap: `src-tauri/src/verify/trust.rs:309-312`, `540-547` |

### 1.5 Identity information and personal data

| Data | Where it goes | Personal data? |
|---|---|---|
| Creator name | In the file, twice: `CreativeWork.creator` and `parameters.name` (`c2pa.rs:586`, `601`). Also in the local audit log as plain text (`lib.rs:1151-1156`) | **Yes when it names a person.** The placeholder invites one ("Jane Smith"), and the field is pre-filled from EXIF Artist (`protect:693`), which is usually a person. Once signed it cannot be edited out without breaking or redacting the credential |
| File name | In the file as the manifest `title` and the ingredient title (`c2pa.rs:639`, `658`) | Can be. File names often carry a photographer's or subject's name, a case number or a place |
| Operating system | In the file (`c2pa.rs:564`) | No, but it is a fact about the signer's device that nobody asked to publish |
| Certificate | In the file. Names Jura Labs CIC only (`c2pa.rs:258-265`, `304-311`) | No. The per-install key is a stable pseudonymous identifier: every file from one install can be linked to the others |
| Existing EXIF, GPS, XMP | Signing does not remove metadata. The pre-sign check warns about an existing Artist, Copyright or manifest only (`lib.rs:2269-2285`). It does not mention location | Yes when present. Signing then seals it in: removing GPS later breaks the hash |
| Timestamp request | A hash of the signature goes to DigiCert when chosen (`c2pa.rs:373`, `lib.rs:1108-1116`) | No content. The request shows DigiCert the device's IP address and the time |

### 1.6 The watermark, as it stands

| Fact | Line |
|---|---|
| The watermark UI is off: `V1_SHOW_WATERMARK = false` | `ui/src/lib/featureFlags.ts:74` |
| `watermark.rs` is the old DWT-DCT-SVD embedder, marked dead code. It describes its payload as "a 16-byte institution UUID" | `src-tauri/src/watermark.rs:3-6`, `93`, `177-178`, `283-284` |
| The live command sends the payload to the sidecar's **old** endpoint, `/forensics/watermark/embed` | `lib.rs:2326-2331`, `2381-2384`; `src-tauri/src/sidecar.rs:1411-1424` |
| The payload is free text, labelled "Institution Name or Identifier", placeholder "e.g. National Archive UK, 2026", "Max 64 characters" | `protect:3653-3675`, `2081` |
| The new endpoints exist: `/trustmark/embed` (1 to 61 bits, returns a **PNG**) and `/trustmark/read` (returns a candidate, "never a finding on its own") | `sidecar/app/api/forensics.py:474-500`, `503-522` |
| Packet: 61 data bits, 35 check bits, 4 version bits. The reader accepts BCH_5 only. Even then the result "is only a candidate: the caller must match it against an ID it can check" | `sidecar/app/services/trustmark/payload.py:6-20`, `31-37` |
| Unmarked images decoded to some payload in 3 of 20 cases in the spike before the BCH_5-only rule | `docs/release/spike-trustmark-2026-12.md:19`; `payload.py:10-12` |
| Nothing in Rust calls `/trustmark/*` | no match for "trustmark" in `src-tauri/src/sidecar.rs` or `src-tauri/src/verify/pipeline.rs` |
| The database records two booleans per asset, `c2pa_signed` and `watermarked`. There is no table for manifests or watermark IDs | `src-tauri/src/db.rs:216-217` |
| `set_c2pa_signed` and `set_watermarked` each overwrite the asset's `file_path` with the new output | `src-tauri/src/db.rs:612-632` |
| Verify does not list a watermark check as run | `src-tauri/src/verify/pipeline.rs:1497-1505` |

Three consequences for the design:

1. The old payload design puts the organisation's name inside the image. That is the opposite of "reveals nothing itself".
2. A watermark changes the pixels, so it must be embedded **before** signing. Today the two are separate buttons that each produce a different output file.
3. The TrustMark endpoint returns PNG. A JPEG in would come out as a much larger PNG, and the route as written does not carry EXIF or the colour profile across (`forensics.py:494-500`).

## 2. What Verify shows back

| Item | What Trace shows | Source of the value | Line |
|---|---|---|---|
| Signer ("Issued by") | `signedBy`, else the claim generator. For a Trace-signed file that is the certificate common name, "Jura Trace Signing Certificate", then "via Jura Labs CIC" | `signature_info.common_name` and `.issuer` | `c2pa.rs:1381-1388`; `verify:558-562`, `3614-3617`, `3708-3716`; PDF report `ui/src/lib/pdf.ts:735-737` |
| Creator (the typed name) | **Not shown as a field.** No code in `verify` reads `CreativeWork.creator` or `parameters.name`. The value exists only inside the raw assertion JSON carried in `assertions` | `c2pa.rs:1344-1357` | A grep for "creator" in `verify` finds only the PDF document field at `verify:4286-4289` |
| App or device | "Jura Trace" | `claim_generator_info[0].name` | `c2pa.rs:1041-1052`; `verify:3699-3702` |
| Summary sentence | For a Trace "Created" file: "Captured with a digital camera by Jura Trace." | `build_content_summary` | `c2pa.rs:1089`, `1211-1216`; `verify:3626-3628` |
| Actions | Label, description, "Source: Digital capture", "Tool: Jura Trace <version>" | `c2pa.actions` | `verify:664-685`, `3735-3766` |
| Digital source type | First `digitalSourceType` found walking the active manifest then ingredients, as a label such as "Digital capture" or "Trained algorithmic media" | Assertions | `verify:687-739`, `3768-3773` |
| Self-declared AI, score | `trainedAlgorithmicMedia` anywhere in an assertion, or an AI keyword or product name in the actions assertion or claim generator, across the whole chain: penalty of 0.25 and a cap at 25 | `detect_ai_from_assertions`, `detect_ai_generator` | `c2pa.rs:2233-2241`, `2257-2305`; `pipeline.rs:791-804`, `1305`; `trust.rs:50`, `109`, `309-312`, `540-547` |
| Self-declared composite, score | `compositeWithTrainedAlgorithmicMedia` anywhere in the chain: cap at 55. If both are set the 25 cap wins | `detect_composite_ai_from_assertions` | `c2pa.rs:2322-2330`; `pipeline.rs:1314-1320`, `1341`; `trust.rs:117`, `540-546` |
| Self-declared, wording | "Capped at 25 because the file's own metadata says it was made with AI." and the 55 equivalent. Basis line: "Based on Content Credentials: they say this was made with an AI tool." | `ScoreCapKind::SelfDeclaredAi`, `SelfDeclaredComposite` | `src-tauri/src/verify/types.rs:292-295`; `ui/src/lib/resultWording.ts:46-58`, `78-81`; `verify:473` |
| Valid credential, score | A valid manifest with no AI declaration adds 0.1. **"Valid" includes untrusted**: a manifest whose only failure is `signingCredential.untrusted` is valid | `C2PA_VALID_BONUS` | `trust.rs:44`, `309-315`; `c2pa.rs:705-706`, `742`; `pipeline.rs:770-772` |
| Training and mining | Four rows, each Allowed, Not allowed or Allowed with constraints. Active manifest only | `c2pa.training-mining` | `verify:741-761`, `3775-3800`; `ui/src/lib/c2pa-labels.ts:196-211`, `220-238` |
| CAWG identity | Count kept in `assertion_count`. Status is "not checked" (Trace holds no list of trusted identity issuers) or "failed". It never makes the manifest invalid | `cawg_identity_status` | `c2pa.rs:151-175`, `1247-1257`, `1265-1300`; `c2pa-labels.ts:131-139`; `verify:4059-4063` |
| Trust source | C2PA trust list, Interim Trust List, other, or none. A line is shown only for the first three | `trust_source` | `c2pa.rs:1591-1600`, `1670-1683`; `resultWording.ts:124-135`; `verify:3650-3653` |
| Watermark | Nothing | Extract runs but is not reported | `pipeline.rs:1497-1505` |

What this means for "staying in control":

- **The round trip is broken for the signer's name.** An organisation signs as "Example Trust". A colleague opens the file in Trace. They see "Issued by Jura Trace Signing Certificate, via Jura Labs CIC" and "Captured with a digital camera by Jura Trace." The words "Example Trust" do not appear.
- **A self-signed "camera" claim raises the score.** Anyone can sign any image with Trace as "Created". Verify then adds 0.1 and says "Captured with a digital camera". The credential is self-attested and untrusted, so it should inform, not lift. This matters more once "How this was made" offers a "no AI" choice.
- **An honest AI declaration is handled, but bluntly.** "Made by AI" will cap at 25 and "edited with AI help" at 55. That is the intended "disclosure, not condemnation" (`trust.rs:111-117`), but the wording should make clear the signer said so openly.
- **A model name would be misread.** If "edited with AI help" writes a tool name such as "Adobe Firefly" into the actions assertion, the product-name scan fires first, sets the pure-AI flag, and the file caps at 25, not 55 (`c2pa.rs:2297-2301`, `trust.rs:540-546`). The design below needs a small Verify change so that an explicit source type beats a name match.

## 3. Design: a "Staying in control" section on Protect

### 3.0 Shape

One section in the signing panel, above the Sign button, with four short parts (a to d), followed by two more that were added to the brief later: Sharing (3.6) and What supports this (3.7). The same four parts appear in the batch panel. The pre-seal summary ("What this signature embeds in the file", `protect:3391-3432`) stays and lists every choice in the same order.

Section introduction (proposed copy):

> **Staying in control**
> These choices are written into the file's Content Credentials and signed. They are your statements. Jura Trace records them. It does not check them.

Copy rules applied to all proposed text below: no em dashes, the word "compliant" is not used, Trace is not described as an AI detection tool, no law is named, and Trace is never said to verify, prove or guarantee a fact (AGENTS.md). The mode is called "Local Signing" throughout (BL-UX-003).

Two fixes come first, whatever else is decided, because they are wrong today:

- **F1.** Stop writing the creator name into `c2pa.actions` `parameters.name` (R1).
- **F2.** Stop writing a fixed `digitalCapture` (U1). Until part (b) ships, write no source type at all.

### 3.1 (a) Who is signing

| | |
|---|---|
| **Field** | "Organisation name". Set once in Settings, shown read-only on Protect with a "Change" link. A second, optional field: "Credit a person (optional)", empty by default |
| **Default** | Empty on first use, and signing asks for it once. Never pre-filled from EXIF Artist |
| **Written** | The organisation name as the declared author **[standards: which assertion. `stds.schema-org.CreativeWork` may no longer be the current home for this]**. The same name as the Organisation in a re-issued Local Signing certificate, in place of "Jura Labs CIC" (U3). A person's name only if the optional field is filled |
| **Not written** | The name is no longer copied into the actions assertion (F1). The operating system is dropped from `softwareAgent`. The file name stays as the title by default, with a tick box "Leave the file name out of the credentials" |
| **Verify shows** | A new "Signed as" row with the declared name, next to the existing "Issued by" row. For an untrusted signer: "Signed as: Example Trust. This name was typed by the signer. No trust list vouches for it." For a signer the user has added to "Signers you know" (below): "Signed as: Example Trust. This matches a signer you added on 3 December 2026." |
| **Privacy** | An organisation name is not personal data, except for a sole trader or a one-person organisation trading under their own name, and the copy should say so. A person's name is personal data, travels with every copy, and cannot be withdrawn after publication. The certificate key links all files from one install; after this change it also names the organisation, which is the purpose |
| **Out of scope until Conformant signing** | The name showing as trusted in other validators. Any identity that a third party has checked (trust-list certificate, or a CAWG organisation identity **[standards]**) |

Proposed copy:

> **Who is signing**
> Organisation name: [ Example Trust ]
> This name is written into the credentials and into your signing certificate. Other tools will show it with a note that the signer is not on a public trust list. That is expected with Local Signing.
>
> Credit a person (optional): [ ]
> A person's name stays in every copy of the file and cannot be taken back once shared. Leave this empty unless the person has agreed.

**How the name becomes checkable later, in three steps:**

1. **Now, with Local Signing: publish a fingerprint.** Settings already has the certificate fingerprint (`c2pa.rs:385`, shown before signing at `protect:3430`). Add "Copy our signing details": the organisation name, the fingerprint and the date, as text the organisation can put on its own website. Anyone can compare that with what a validator shows. The organisation's own domain is what vouches for it.
2. **Next: "Signers you know" in Verify.** A person receiving files imports an organisation's certificate, or pastes its fingerprint, once. Verify then says the file matches a signer they added. This is a local list, checked after validation, in the same way `trust_source` is worked out after validation and never changes a validity result (`c2pa.rs:41-46`). It does not alter the C2PA trust decision and must not be worded as "trusted".
3. **Later: Conformant signing.** A trust-list certificate carries a name that a certificate authority has checked. The mode exists in code (`c2pa.rs:2346-2349`, `2513`) and is hidden. At that point the same field becomes a display of the certificate's own subject, not free text.

Certificate change, in detail: existing installs hold a certificate that says Jura Labs CIC. On first save of an organisation name, issue a new CA and signing certificate with Common Name "<Organisation> (Jura Trace Local Signing)" and Organisation "<Organisation>". Keep the old files under a dated name. Files already signed stay valid, because the chain travels inside each file. Record every fingerprint the install has used, with dates, so published fingerprints can be kept current. Changing the organisation name later issues a new certificate, with a warning that the fingerprint changes.

### 3.2 (b) How this was made

| | |
|---|---|
| **Field** | One required choice, replacing the fixed source type. Shown only when "I created this content" is selected. Under "I am publishing content from someone else" nothing is written, as today (`c2pa.rs:593-608`) |
| **Default** | **None selected.** The Sign button stays disabled until one is picked. A pre-selected "camera" is how the present untrue statements arise (U1). In batch, one choice applies to the whole batch and the panel says so |
| **Model name** | Optional free text, shown for the two AI choices: "Which AI tool or model? (optional)", for example "Adobe Firefly Image 4". Capped at 80 characters |
| **Privacy** | No personal data, unless the user types some into the model field. The choice is a public statement about working practice, and the copy says it cannot be changed after signing without signing again |

Choices and what each writes. The IPTC terms are my reading of the vocabulary; the exact term per choice, and whether the term may sit on the action Trace writes, are **[standards]**.

| Choice (proposed copy) | Helper text | Source type written | Verify today would show |
|---|---|---|---|
| **A camera or scanner. No AI.** | "A photo, a recording or a scan, with ordinary adjustments such as cropping or colour." | `digitalCapture`. A sub-choice "This is a scan of a print or film" writes the matching scan term **[standards]** | "Digital capture". No cap |
| **People, using software. No AI.** | "A design, an illustration, or a photo that people have edited or combined." | The human-edit or digital-creation term **[standards]** | The raw term name. Needs a label added to the map at `verify:688-701` |
| **People, with help from AI.** | "Made by people, with parts added, removed or changed by an AI tool." | `compositeWithTrainedAlgorithmicMedia`, plus the model name | "Composite with trained algorithmic media". Cap at 55 |
| **AI.** | "Generated by an AI tool from a prompt or from other images." | `trainedAlgorithmicMedia`, plus the model name | "Trained algorithmic media". Cap at 25 |
| **I would rather not say.** | "Nothing about how this was made is written." | No source type | "Created and signed by Jura Trace." (`c2pa.rs:1223-1228`) |

That is four statements and one opt-out. If four is the limit, merge the first two as "People. No AI." with the camera, scan and software detail as a sub-choice.

**Where the model name goes** is **[standards]**. Candidates: the `softwareAgent` of the created action (the common pattern for generator manifests, but then Trace must not also name itself there, see U4), a description on the action, or an IPTC AI-system field in a metadata assertion. Whichever it is, write it as a field of its own. Do not fold it into free text.

**What Verify must change for this part:**

1. **Explicit source type beats name matching.** When any action in a manifest carries a `digitalSourceType`, classify from that alone. Run the keyword and product-name scan (`c2pa.rs:2281-2301`) only when no source type is present. Without this, "People, with help from AI" plus a model name caps at 25.
2. **Plain labels.** Replace "Trained algorithmic media" and similar (`verify:688-701`) with the same words the Protect choices use. The basis line is switched on by comparing against that exact label (`verify:473`), so that comparison must move to the raw term at the same time.
3. **Show the model name** when present: "AI tool named by the signer: Adobe Firefly Image 4".
4. **Say who said it.** For a self-declared cap, add: "The signer stated this when signing." This keeps an honest declaration from reading as a fault.
5. **Decide on the 0.1 bonus for untrusted signers** (`trust.rs:309-315`). Recommended: give the bonus only when the signer is on a trust list or in "Signers you know". Otherwise a "no AI" choice becomes a free way to raise a score. This changes scores on the golden set, so it needs a run and Paul's decision. It is separable from the rest.
6. **Summary sentence.** "Captured with a digital camera by Jura Trace." (`c2pa.rs:1211-1216`) should become "The signer says this was made with a camera or scanner, without AI." Trace did not capture anything.

**Out of scope until Conformant signing:** any wording that lets a reader rely on the statement because of who made it. Under Local Signing the statement is as good as the reader's own knowledge of the signer. Also out of scope at any time: Trace confirming the statement. Trace's own checks run on Verify and are shown separately from what the signer said.

### 3.3 (c) AI use of this file

| | |
|---|---|
| **Field** | One choice per file, separate from the licence. Remembered as the default for next time. An "Advanced" link opens the four separate rows |
| **Default** | "Please do not use this for AI training or data mining", for every licence including CC0. This matches today's result for every licence except CC0 (`c2pa.rs:467-471`) |
| **Written** | The four training-and-mining entries, set from the choice, no longer from the licence. **[standards: whether the label is still `c2pa.training-mining` or has moved to a CAWG label, and the exact shape of the constraint text]** |
| **Verify shows** | Already built: four rows with Allowed, Not allowed or Allowed with constraints (`verify:3775-3800`). Add the constraint text when present, and one line: "This is what the signer asked. Jura Trace cannot tell whether anyone has followed it." |
| **Privacy** | No personal data unless a personal email address is typed as the contact. The copy steers to a shared address or a web page |
| **Out of scope** | Any enforcement. Other opt-out signals outside the credentials (website-level reservations, metadata fields) **[standards]**. Checking that the choice and the licence agree in law |

| Choice (proposed copy) | Entries written |
|---|---|
| **Please do not use this for AI training or data mining.** | All four `notAllowed` |
| **Ask us first.** With a field: "How to reach you (a web page or a shared email address)" | All four `constrained`, with the contact as the constraint text |
| **AI use is fine.** | All four `allowed` |
| Advanced | Each of the four set separately. The useful split: training not allowed, but "AI tools may read or describe this file (for example to write alt text)" allowed |

Proposed copy under the choices:

> This is a request written into the file. Tools that read Content Credentials can see it. It does not stop a tool that ignores it, and it is lost if the credentials are removed.

Two notes shown only when they apply:

- Licence is CC0 and the choice is not "fine": "CC0 gives up your rights in this file, so this request may carry no legal weight. It is still recorded." This replaces today's forced "Allowed" (`protect:3414-3420`), which the code justifies as honesty about CC0 (`c2pa.rs:454-458`). A preference and a legal right are different things, and the user should be the one to state the preference. Worth a second opinion before changing.
- The watermark is on: "If the credentials are removed, the watermark can lead back to this request." This is the one place the four parts reinforce each other, and it is true only for someone who can reach the register (3.4).

### 3.4 (d) Invisible watermark

| | |
|---|---|
| **Field** | A switch: "Add an invisible watermark". Images only (`watermark.rs:147`). A link: "What the watermark is and is not" |
| **Default** | Off until the robustness report has been re-run on the release build (v1.3.0 plan, B1). Then on, for images inside the size and format limits |
| **Written to the pixels** | 61 random bits. Nothing else |
| **Written to the manifest** | A soft-binding assertion naming the algorithm and the 61-bit value, and an action recording that a watermark was added **[standards: assertion label and version, the registered algorithm name for TrustMark-Q with BCH_5, the encoding of the value, the action name, and whether an unregistered or untrusted signer may declare one]** |
| **Written to the device** | One row in a new private register (below), with a copy of the signed record |
| **Order** | Watermark first, then sign. One button, one output file. The signature then covers the watermarked pixels |
| **Verify shows** | See "What Verify says" below. Never "watermark found" on a bare read |
| **Privacy** | The ID is random and carries no meaning. The same ID in two copies shows they came from the same signed file, which is its purpose. The register holds file names and the declared name and stays on the device |
| **Out of scope until Conformant signing** | Any public lookup that another vendor's validator would query **[standards]**. Being listed as a soft-binding resolver. Wording that suggests the watermark shows who made the file |

Proposed copy:

> **Invisible watermark**
> [ ] Add an invisible watermark
> A random number is hidden in the picture. The number says nothing about you or the file. Jura Trace keeps a private list on this computer that links the number to the signed record. If the credentials are later removed, the number can lead you back to the record.

Behind "What the watermark is and is not":

> **It is** a pointer to a record that you hold.
> **It is not** a lock. It does not stop copying.
> **It is not** a tracker. It does not report where the file goes.
> **It is not** a secret. Anyone with the right software can read the number, remove it, or copy it onto another picture. That is why Jura Trace compares the picture with your record before it says they match.
> **It may not survive** [the list from the re-run robustness report].
> A picture with no watermark tells you nothing. Most pictures have none.

The "may not survive" list must come from the re-run, not from this note. The spike found 20 of 20 at JPEG quality 70 and one miss in 20 on a 20% crop, with crop the weak point (`docs/release/spike-trustmark-2026-12.md:13`, `120`, `128`, `178`).

#### The 61-bit ID: recommendation

Two constraints decide it. The ID must reveal nothing itself. And a read is only ever a candidate (`payload.py:19-20`), so every read must be matched against an ID that Trace can look up. A register is needed whichever scheme is chosen. Once there is a register, the ID has no need to carry meaning.

| Scheme | Reveals | Needs a register | Verdict |
|---|---|---|---|
| **Random 61 bits per signed file**, from the operating system's secure random source | Nothing | Yes | **Recommended** |
| Hash of the image, truncated | Lets anyone holding a candidate original confirm the link without the register. Must be computed before the watermark changes the pixels, so it never matches the signed file's own hash | Yes, in practice | No |
| Keyed hash (organisation secret plus the manifest ID), truncated | Nothing without the key | Yes for lookup. The ID column could be rebuilt from the manifests | No. Circular: the manifest must contain the ID, and the ID would be derived from the manifest. Adds a secret to manage for little gain |
| Organisation prefix plus counter | The organisation, and how many files it has signed | Yes | No. Fails "reveals nothing" |

Details of the recommended scheme:

- **One ID per signed image.** If a source image already carries an ID that matches this install's register, reuse it and add the new signing to that record. Do not watermark twice.
- **Collisions.** Within one register, check for a duplicate before use and draw again. Across organisations, 61 bits gives a one in two chance of any collision only at about 1.5 billion IDs (2^30.5), which is far beyond this use.
- **False matches.** A stray decode matches one of N stored IDs with probability N in 2^61. With a million records that is about one in two million million reads. The match against the register is what makes a read safe to report.
- **No structure, no version bits, no checksum inside the 61.** The packet already carries its own check bits and version (`payload.py:6-8`).

#### Where it is stored

A new table in the existing local database (`src-tauri/src/db.rs`), for example `signed_records`:

| Column | Purpose |
|---|---|
| `watermark_id` | The 61 bits. Indexed. Empty when no watermark was added |
| `asset_id` | Link to the asset row |
| `manifest_label` | The manifest's own identifier |
| `manifest_store` | **A copy of the signed credentials themselves.** This is what turns "found" into "recovered" |
| `signed_file_sha256` | To recognise an untouched copy |
| `perceptual_hash` | To compare a returned picture with the one that was signed. Trace already computes these for the `fingerprints` table (`db.rs:223`) |
| `signing_cert_fingerprint`, `signed_at` | Which certificate, when |
| `declared_name`, `how_made`, `ai_tool`, `ai_use` | The four choices, so the register can be read without parsing manifests |

Also needed: stop `set_c2pa_signed` and `set_watermarked` overwriting the one `file_path` (`db.rs:612-632`), so the original and the signed output are both kept on record. And an "Export register" and "Import register" pair in Settings, as a single file, so the register can be backed up and shared with a colleague's install. Without export, a lost laptop loses every lookup.

#### How a later lookup could work, keeping the organisation in control

| Stage | Who can look up | How | Who holds the data | When |
|---|---|---|---|---|
| **1. On this device** | The person who signed | Verify reads a candidate, looks in the local register, compares the picture | The organisation, on the device | With B1 |
| **2. Inside the organisation** | Colleagues | Import the exported register, or point Trace at a shared folder | The organisation | Shortly after |
| **3. On the organisation's website** | Anyone who already suspects the file is the organisation's | Trace exports a folder of static files, one per ID, each holding the credentials. The organisation uploads it to its own site. In Verify: "Check a watermark with an organisation", and the user gives the organisation's web address | The organisation, on its own domain. It chooses which records to publish and can take them down | Later. Needs a decision on file layout **[standards]** |
| **4. A public directory** | Anyone, with no idea whose file it is | A directory that maps an ID to the organisation's address and holds no content | Whoever runs the directory, which is the cost | Out of scope. Needs a service, a privacy assessment (each query shows the directory who is asking about which ID), and probably Conformant status **[standards]** |

The trade-off should be stated to the product owner plainly. A watermark that reveals nothing cannot tell a stranger whom to ask. Either the ID says whose it is (rejected), or the finder already has a guess (stage 3), or someone runs a directory (stage 4). Stages 1 to 3 keep everything in the organisation's hands and need no service from Jura Labs.

#### What Verify says

| Situation | Proposed wording |
|---|---|
| No candidate, or a candidate that matches nothing | Nothing. No row at all |
| Credentials present, soft binding in them matches the read | "This picture carries an invisible watermark that matches its Content Credentials." |
| No credentials, candidate matches a register record, picture is close to the record | "The Content Credentials are missing from this copy. An invisible watermark in the picture matches a record you signed on 3 December 2026 as Example Trust." With a "Show the record" button |
| Candidate matches a register record, picture is not close | "A watermark in this picture has the same number as one of your records, but the picture looks different from the one you signed. The number may have been copied." |

A match must not change the score or the band in v1. It is information about the organisation's own record, not evidence about the picture.

#### Engineering points the UI depends on

- **Format.** Re-encode to the source format after embedding, at a quality the robustness run supports, and carry the colour profile across. Decide deliberately whether EXIF is carried or dropped, and say which in the pre-seal summary. PNG-only output (`forensics.py:494-496`, and the old path at `watermark.rs:158`) is not acceptable for a newsroom's JPEG workflow.
- **Rust client.** `sidecar.rs` needs `trustmark_embed` and `trustmark_read`. The weights may be absent, and the endpoint then returns 503 (`forensics.py:488-489`). The switch must be disabled with a reason, not fail at signing.
- **The old path.** Remove the free-text payload UI (`protect:3653-3675`, `2071-2085`) and the old endpoint call (`lib.rs:2381-2384`) in the same change, so two watermark designs never ship together.
- **Size limits.** The old 20 megapixel limit (`watermark.rs:215-229`) does not apply to TrustMark, which works on a 256 pixel model input (`sidecar/app/services/trustmark/codec.py:42`). The run should set the new limits.

### 3.5 What changes outside the Protect page

| Place | Change |
|---|---|
| REST API and CLI | The same four inputs on the sign route, the active signing mode honoured, and no default source type (U6, U7; `src-tauri/src/api/routes.rs:645-657`) |
| Batch panel | The same section. One set of choices per batch, stated in the summary (`protect:1840-1870`) |
| Help pages | `/help/protect` and the Local Signing help page. The published claims about watermarking (BL-WM-001, claims row 7) |
| Audit log | Record the four choices and the real certificate type (U8; `lib.rs:1145-1156`). Do not store a person's name in plain text when the optional credit is used, or say in the privacy page that it does |

### 3.6 Sharing (added to the brief, 1 December)

The signer states, per file, who the file is meant for: **Open**, **Members only** or **Private**.

#### What a manifest can honestly carry

A statement of intent, and nothing more. The file is not encrypted. Anyone who holds it can open it, copy it and pass it on, whatever the credentials say. The statement travels only while the credentials stay attached. With the watermark on, the organisation can still recover its own statement from the register (3.4), but a stranger cannot.

So the copy must never suggest a lock. Words to avoid in this part: "restricted", "protected", "access", "only members can". Words that fit: "meant for", "intended", "the signer asks".

One risk to state plainly: a file marked Private, with the organisation's name beside it, tells whoever finds it that it was not meant to be out. That helps an honest finder do the right thing. It also labels the file as sensitive for a dishonest one. The choice "keep this in my register only" (below) is for organisations that do not want that label to travel.

#### How it relates to licence and AI use

They answer three different questions.

| Control | Question | Addressed to | Today |
|---|---|---|---|
| Licence | What may someone who has the file lawfully do with it? | People who reuse it | `protect:3313-3331`, written at `c2pa.rs:583-591` |
| AI use | May software train on it or mine it? | Automated tools | Derived from the licence (`c2pa.rs:459-477`). Section 3.3 makes it a choice |
| Sharing | Who was the file meant to reach at all? | Whoever is holding it | Does not exist |

**Could one control replace two? No, but one can set the other two.** A file can be Open and All Rights Reserved (a press photo). It can be Members only and still allow AI use inside the membership. Folding them together would force combinations nobody chose, which is exactly the fault in today's licence-to-AI-use link (U5).

Recommended: Sharing comes first in the section and **sets defaults** for the other two, which the user can change.

| Sharing | Licence default | AI use default | Note shown when the user picks a clashing combination |
|---|---|---|---|
| Open | Unchanged (last used) | Unchanged (last used) | None |
| Members only | All Rights Reserved | Please do not use | With any Creative Commons licence: "A Creative Commons licence lets anyone who receives the file share it further. That does not fit 'Members only'." |
| Private | All Rights Reserved | Please do not use | Same note. With CC0: the choice is refused, with the reason |

This gives the simplicity of one control for most users (pick Sharing, accept the defaults) without losing the two separate statements in the file.

#### The field

| | |
|---|---|
| **Field** | "Who is this file for?" Three choices and "I would rather not say". For Members only, an optional short text: "Who counts as a member (optional)", for example "Members of Example Trust". 60 characters |
| **Default** | "I would rather not say" on first use, then the last choice. In batch, one choice for the batch |
| **Written** | One small assertion under Jura Labs' own label, holding the choice and the optional member text. **[standards: whether any existing C2PA, CAWG or IPTC field already carries an intended audience. If none does, a vendor-labelled assertion is the fallback, and other validators will show it as unknown or not at all]** |
| **Register only** | A tick box: "Keep this in my records only. Do not write it into the file." The choice is then stored in the register row (3.4) and nowhere else |
| **Where Trace can act on it** | In its own register, and only there. The website export in stage 3 of 3.4 includes Open records only. Members only and Private records are never exported to a public folder. This is the one place the setting does more than state an intent |
| **Verify shows** | A row "Who this file is for, as stated by the signer", with: "Open." or "Members only (Members of Example Trust)." or "Private." Then one fixed line: "This is what the signer intended. The file is not locked, and Jura Trace cannot tell how this copy reached you." No effect on the score or the band |
| **Privacy** | No personal data, unless the member text names people. The setting itself discloses that the organisation has material it treats as private |
| **Out of scope** | Encryption, passwords, expiry, any list of who the members are, any check that the person opening the file is a member. None of these depend on Conformant signing. They are a different product |

Proposed copy:

> **Who is this file for?**
> ( ) Open. Anyone may see it.
> ( ) Members only. Meant for our members or partners.
> ( ) Private. Not meant to be shared.
> ( ) I would rather not say.
> This records what you intend. It does not lock the file. Anyone who has the file can still open it and pass it on.

### 3.7 What supports this: evidence (added to the brief, 1 December)

A way to record what stands behind the file's claims: an invoice, the producer's voice note, field notes. Each item is listed by **type**, a **short label** and the **SHA-256** of the evidence file. The evidence files stay outside the picture, in any format, wherever the organisation keeps them.

A wording point first. "Evidence" has a legal ring, and the repo rules bar saying Trace can verify or prove a fact. The Verification Record already uses "supporting evidence" with care (`docs/VERIFICATION_RECORD.md:3-7`). Suggested heading in the app: **"What supports this"**, with "evidence" used in the help text only.

#### The existing pattern: how the Verification Record is sealed

| Fact | Line |
|---|---|
| A ZIP of four files: `record.json`, `record.json.sig`, `signer-cert.pem`, `HOW-TO-CHECK.txt` | `docs/VERIFICATION_RECORD.md:23-28`; `src-tauri/src/verification_record.rs:39-42` |
| The signature is detached, ECDSA P-256 with SHA-256, ASN.1 DER, over the exact bytes of `record.json`. Nothing is canonicalised | `docs/VERIFICATION_RECORD.md:95-96`; `verification_record.rs:55`, `232-252` |
| Anyone can check it with two OpenSSL commands, with no Jura Labs software | `docs/VERIFICATION_RECORD.md:33-36`. A test runs those commands on a real export and on a tampered one (`verification_record.rs:486`) |
| It is signed with the install's Local Signing key and certificate | `verification_record.rs:93-94` |
| The record must name the SHA-256 of the file it is about, or the export is refused | `verification_record.rs:84-86`, `429` |
| The export is checked against its own certificate before it is handed over | `verification_record.rs:101-106` |
| Stated limits: it does not show who made it (local key), and it carries no independent time (the maker's own clock) | `docs/VERIFICATION_RECORD.md:66-73` |
| `sign` and `verify` take plain bytes, a key and a certificate. They know nothing about verification results | `verification_record.rs:232`, `258` |

#### Could that pattern seal an evidence bundle? Yes

The pattern signs a JSON file. What the JSON describes is up to Trace. `sign` and `verify` can be reused as they are. A bundle would be a second format beside the record, with the same four-file ZIP and the same OpenSSL check.

Proposed format `jura-trace-evidence-bundle`, version 1, file `bundle.json`:

| Field | Content |
|---|---|
| `format`, `formatVersion`, `notice` | As in the record. The notice says what a passing check does and does not mean |
| `createdAtUtc`, `createdAtNote`, `generator`, `signing` | As in the record |
| `subject` | The SHA-256 and type of the file the evidence supports. For a picture that Trace will sign, the hash of the file **as chosen, before signing** (see "Order" below). Optional file name, off by default |
| `declaredBy` | The organisation name from 3.1 |
| `statements` | Optional. The same choices as the signing panel: how this was made, AI use, sharing. Used for files Trace cannot sign (below) |
| `items` | A list. Each item: `type`, `label`, `sha256`, `sizeBytes`. No file name and no path |
| `nonce` | 32 random bytes. This is what stops the bundle's hash being guessed |
| `addsTo` | Optional. The SHA-256 of an earlier bundle that this one extends |

Item types (a short fixed list plus Other): Invoice or receipt. Voice note or recording. Field notes. Consent or release form. Contract or agreement. Original or raw file. Message or email. Other.

#### Formats Trace cannot C2PA-sign

This is where the bundle earns its place. `supports_signing` accepts images and lists MP4, MOV, WAV and MPEG audio with a comment that errors are "possible and expected" (`c2pa.rs:2184-2203`). PDF is not accepted at all. Video and audio were dropped from the v1 product.

For those files, a **standalone bundle** gives a signed statement without touching the file: `subject` is the PDF or the recording, `statements` carries who, how it was made, AI use and sharing, and `items` may be empty. It is the same seal as the Verification Record, with the same limits:

- It is **detached**. It does not travel inside the file. The recipient needs the ZIP as well as the file.
- It matches **byte-identical copies only**. A voice note re-compressed by a messaging app, or a PDF re-saved, no longer matches.
- It shows the bundle is unchanged since that key signed it. It does not show who holds the key, as the record's own page says (`docs/VERIFICATION_RECORD.md:66-69`).
- It has **no independent time**. Sealing is only worth something if it happened before a dispute, so this limit matters more here than for the record. Adding an RFC 3161 timestamp over the bundle, under the same yes or no choice as signing (`lib.rs:1108-1116`), is the main improvement to consider. It adds a second file and a third OpenSSL step.

#### Should the picture's manifest reference the bundle by hash? Yes, and only by hash

Recommended: the credentials carry **one reference**: the SHA-256 of `bundle.json` and the number of items. The list of items stays in the bundle, which the organisation holds.

| Option | In the picture | For | Against |
|---|---|---|---|
| **Bundle hash only** (recommended) | One hash, one count | Fixes the evidence list at the moment of signing: it cannot be swapped later without the hash failing. Reveals almost nothing, provided the bundle carries a random `nonce`. Without one, someone who guessed the item list could try likely times against the published certificate fingerprint and confirm the guess | A reader learns only that something is held. They must ask the organisation for the bundle |
| Full list in the picture | Every type, label and hash | Self-contained | Labels are published with every copy ("Consent form, J. Smith" is personal data, and "Invoice" tells a competitor something). The hash of a predictable document, such as a blank standard form, can be confirmed by anyone who has a copy |
| Nothing in the picture | Nothing | Simplest | The bundle can be rewritten at any time and nobody could tell. Loses the point |

A tick box, off by default, can add the types and labels to the credentials for organisations that want an open list.

**Order.** The bundle is sealed first, naming the picture as chosen. Its hash then goes into the credentials, and the picture is signed. The bundle cannot name the signed file's hash, because the signed file contains the bundle's hash. Evidence that arrives after signing goes into a new bundle with `addsTo` set and `subject` set to the signed file. That later bundle is kept in the register and is not in the picture, so the Verify wording must distinguish "referenced in the credentials" from "added later by the holder".

How the reference is written is **[standards]**: whether C2PA has a defined way to point at external supporting material by hash, or whether a vendor-labelled assertion is the route, as for Sharing.

#### The field

| | |
|---|---|
| **Field** | "What supports this (optional)". An "Add item" row: type, label (60 characters), and "Choose file". Trace reads the file once, on the device, to compute the hash. It does not copy, open or keep the file |
| **Default** | Empty. Nothing is written when the list is empty |
| **Written to the picture** | The bundle's SHA-256 and the item count |
| **Written beside the picture** | The bundle ZIP, saved next to the signed file, named to match it |
| **Written to the register** | The bundle itself, linked to the record row (3.4), so it can be exported and re-issued |
| **Verify shows** | With credentials only: "The signer says 3 supporting items are held, sealed under the reference ab12...9f. Jura Trace has not seen them." With a bundle supplied ("Check a bundle" button): "This bundle is unchanged since it was sealed, and it matches the reference in the picture's credentials." Then the list. Then "Check a file against this list": the user picks a file, and each row shows "This file matches item 2" or "No item matches this file." |
| **Privacy** | Labels are free text and may name people: the copy asks for a description, not a name. Hashes of the evidence files leave the device only inside the bundle, which the organisation chooses to share or not. The evidence files never leave. The bundle's existence discloses what kinds of record the organisation keeps |
| **Out of scope** | Storing or hosting evidence files. Any view on whether an item supports the claim: Trace checks that a file matches a hash, not that an invoice is genuine. A shared or public register of bundles, which belongs to a separate project. Trust-list signing of bundles, until Conformant signing exists |

Proposed copy:

> **What supports this (optional)**
> List the documents or recordings that back up this file, such as an invoice, a voice note or field notes. Jura Trace records a fingerprint of each one. The documents themselves stay where you keep them and are not added to the picture.
> Keep the originals unchanged. If a document is edited or re-saved, it will no longer match its fingerprint.
> Describe each item without naming a person, for example "Consent form" and not the signer's name.

Two cautions for the help page. A fingerprint shows that a file is the same file. It says nothing about whether the file is true. And an item that the organisation later loses supports nothing: the list is only as good as the organisation's own record keeping.

## 4. Effort

Rough working days for one person. Ranges, not promises.

| Part | Work | Days | Depends on standards answers? |
|---|---|---|---|
| **Fixes first** | F1 (creator out of the actions assertion), F2 (no fixed source type), a test for R1, REST route honours signing mode, audit log certificate type | 1 to 1.5 | No |
| **(a) Who is signing** | Organisation field in Settings; "Signed as" row in Verify and the PDF; optional person credit; file-name tick box | 1.5 to 2 | Yes: which assertion carries the author |
| | Re-issue the local certificate with the organisation's name; keep fingerprint history; "Copy our signing details" | 1.5 to 2 | No |
| | "Signers you know" in Verify | 2 to 3 | No. Can ship later |
| **(b) How this was made** | Backend type, manifest, UI (single and batch), pre-seal summary, tests | 2 to 2.5 | Yes: the term for each choice, which action it sits on, where the model name goes, and whether Trace should write `c2pa.created` at all |
| | Verify: source type beats name match, plain labels, model name shown, summary sentence, "the signer stated this" | 1.5 to 2 | Partly: labels follow the terms |
| | Bonus only for known or trusted signers, with a golden-set run | 1 | No. Needs Paul's decision |
| **(c) AI use** | Per-file choice, advanced rows, constraint text, CC0 note, Verify line | 1.5 to 2 | Yes: label and constraint shape |
| **(d) Watermark** | Rust client; watermark-then-sign as one step; format and metadata handling; remove the old path | 3 to 4 | No |
| | Register table, credentials copy, perceptual comparison, export and import | 2.5 to 3 | No |
| | Soft-binding assertion and watermark action in the manifest | 0.5 to 1 | **Yes, fully.** Do not start before the answer |
| | Verify: read, match, compare, the four wordings | 1.5 to 2 | Partly |
| | Stage 3 website export and "check with an organisation" | 2 to 3 | Yes: layout. Can ship later |
| **Sharing (3.6)** | Field (single and batch), defaults for licence and AI use, clash notes, register-only option, assertion, Verify row | 1.5 to 2 | Yes: whether a standard field exists, else a vendor label |
| | Website export honours the setting | 0.5 | No. Ships with stage 3 |
| **Evidence (3.7)** | "What supports this" list, local hashing, single and batch | 1.5 to 2 | No |
| | Bundle format, seal with the existing `sign` and `verify`, ZIP, how-to-check text, OpenSSL test, register storage | 2.5 to 3 | No |
| | Bundle reference in the picture's credentials | 0.5 | **Yes, fully** |
| | Verify: reference row, "Check a bundle", "Check a file against this list" | 2 to 2.5 | No |
| | Standalone bundle for files Trace cannot sign (PDF, audio, video) | 1.5 to 2 | No. Can ship later |
| | Independent timestamp on the bundle | 1 to 1.5 | No. Can ship later |
| **Around it** | REST and CLI parity, help pages, claims rows, robustness wording | 2 | No |

Totals for the fixes, parts (a) to (d) and the work around them: about **23.5 to 31 days** for everything except stage 4. Without the three "can ship later" items (Signers you know, website export, bonus change) about **18.5 to 24 days**. Part (d) overlaps the 11 to 15 days already planned for B1 (`docs/release/v1.3.0-plan.md:86`): roughly 7 to 9 of the days above are B1 work that was coming anyway, so the new work is nearer **11.5 to 15 days**.

Sharing adds **2 to 2.5 days**. Evidence adds **9 to 11.5 days**, or **6.5 to 8** without the standalone bundle and the timestamp. With both fields the whole design is about **34.5 to 45 days**, and the core without any "can ship later" item about **26.5 to 34 days**.

### What waits on the standards answers

| Question | Blocks |
|---|---|
| Is `stds.schema-org.CreativeWork` still the right place for the author and licence, or has it moved? | (a) author field. Today's output too (`c2pa.rs:625`) |
| Is `c2pa.training-mining` still the current label and shape? | (c). Today's output too (`c2pa.rs:629`) |
| Which source-type term fits each of the five choices, including scans? | (b), U2 |
| May a tool that signs after the fact write `c2pa.created`, and may it carry a source type? If not, what is the right first action? | (b), U4 |
| Where does an AI tool or model name belong? | (b) |
| Soft binding: assertion label and version, registered algorithm name for TrustMark-Q with BCH_5, value encoding, and the watermark action name | (d) manifest part |
| May a signer that is not on the trust list declare a soft binding, and would any other validator act on it? | (d), and how the feature is described |
| Is there a defined layout for an organisation hosting its own credentials for lookup by ID? | (d) stage 3 |
| Can an organisation identity be attached in a form another party has checked, short of a trust-list certificate? | (a) step 3 |
| Does any existing field carry an intended audience (open, members, private)? If not, what are the rules for a vendor-labelled assertion, and how do other validators treat one? | Sharing (3.6) |
| Is there a defined way for a manifest to reference external supporting material by hash? | Evidence (3.7), the reference in the picture |

### What does not wait

The fixes (F1, F2, R1 test, U6 to U8), the organisation name in the certificate, the per-file AI-use control in the UI, the watermark-then-sign pipeline, the register, the Verify matching, the Sharing field, and the whole evidence bundle (format, seal, checking) can all start now. Only the exact labels written into the manifest need the answers.

### Checks that would firm this note up

1. Dump one file signed by the current build with `c2patool`, to confirm section 1.2 and to see exactly what c2pa-rs adds.
2. One unit test signing with creator "Canva Community Trust", then running `detect_ai_from_assertions`, to confirm R1.
3. Open a Trace-signed file in Verify and screenshot the credentials panel, to confirm the "Issued by" wording in section 2.
