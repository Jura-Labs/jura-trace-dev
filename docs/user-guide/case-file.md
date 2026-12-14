---
title: "Keeping a check fit for a case file: Jura Trace"
last-updated: 14 December 2026
status: published
---

# Keeping a check fit for a case file

Months after you checked a photo, someone asks which file you looked at, which version of the app you used, and whether the copy in your folder is the one you received. Jura Trace keeps some of that for you. The rest has to be in your own notes, written at the time.

This page says which is which.

## What does Trace record, and what is left to you?

| | Jura Trace | You |
|---|---|---|
| The file's SHA-256 at the moment you receive it | Not involved. | Compute it with your operating system and write it down. |
| Where the file came from | Not recorded. | Note the address, the sender and the time you got it. |
| The SHA-256 of the file Trace checked | Computed at the start of every check. Shown on the result screen. | Compare it with your own. |
| Who ran the check | Not recorded. There are no user accounts. | Put your name in the notes, and in the report dialog. |
| When the check ran | Written to the activity log and to each export, from the computer's own clock. | Note the date from a source other than that computer too. |
| Which version and models produced the result | Printed in the exports (see below). | Copy them into your notes. |
| The original file | Never changed by a check. Not copied either. | Keep it somewhere separate. |

## When you receive the file

Hash it before you do anything else. On macOS or Linux, run `shasum -a 256 file.jpg` (or `sha256sum file.jpg`). In Windows PowerShell, run `Get-FileHash file.jpg -Algorithm SHA256`. Write the result in your notes with the file name, the address or sender it came from, and the date and time.

If you downloaded the file, hash the downloaded copy, not a later copy that has been through a messaging app or an editor. Any change to a single byte gives a different hash.

Then keep the original where you will not open it by accident, and check a working copy. Signing is the reason to be careful: Protect writes a new file with Content Credentials added, and the new file has a different hash. Hash and store the original before you sign anything.

## Does Trace change the file when it checks it?

The check opens the file for reading to compute the SHA-256 and to run the checks. Nothing in the check writes to, renames or deletes the file being checked. Trace does not make the file read-only for you, so the separate working copy above is still your safeguard.

If you check by web address, Trace downloads a temporary copy, checks it, and deletes it afterwards. The SHA-256 on the result is then the hash of that download. Save the file yourself if you need to keep it.

## Where is the file's hash after a check?

The result screen shows the first 12 characters of the SHA-256 beside the file name, with a Copy button that copies the full value. Compare it with the hash you took on receipt. If they match, Trace checked the file you received.

The full hash is also in the files below that hold the result. It is not printed in the PDF report in the current build (see "Open questions").

## What does each export hold?

All three come from **Save evidence** at the bottom of the result.

| Export | What is inside | What it leaves out |
|---|---|---|
| **PDF report** (Short or Full) | Trace version, the Analysis Engine version, mode, the band and the score as "NN out of 100", each check's findings, the Content Credentials result, the methods used and their limits. Name, organisation and case reference if you fill them in. The first 12 characters of the AI classifier's model hash. A footer saying the checks ran on this computer. | The file's SHA-256. The full model hashes. The AI image comparison's hash. |
| **Case files (ZIP)** | `README.txt`, `report.json` (the whole result, including the file's SHA-256, the Trace and engine versions, the full model hashes and the Content Credentials block), `methodology.txt`, `detectors-run.json` (the exact checks that ran) and a `heatmaps` folder with the pictures and a note on reading them. | The PDF report. A copy of the original file: add it yourself if you want it in the same archive. The watermark ID and the register entry stay on your computer. |
| **Examination Record** (listed as "Signed record") | A ZIP with `record.json`, `record.json.sig`, `signer-cert.pem` and `HOW-TO-CHECK.txt`. The record holds the file name, its SHA-256, the band and score, the checks that ran, the full result, the Trace version and platform, and the time. Paths on your computer are replaced with "[local path left out]". | The file itself. A check that has no file hash is refused, so the record is always tied to a file. |

The Examination Record is signed with a key made on your computer (Local Signing), and nobody vouches for that key. A recipient can use the OpenSSL commands in `HOW-TO-CHECK.txt`, without Jura Trace, to see that `record.json` is unchanged since it was signed, and to compare the file hash with their own copy of the file. That shows the record has not been altered. It does not show who made it, and the time inside it is your computer's clock. The signing certificate's SHA-256 is shown when you save the record, so you can send it to the recipient by a separate route.

## What does the activity log hold?

Trace keeps an activity log in its local database. Each entry holds:

- the action (for example a check, an import, a signing, a watermark, a backup restore or an Examination Record export);
- the target: for a check, the full path of the file on your computer; for an Examination Record export, the file's SHA-256;
- details: for a check, the mode, the score from each check, whether the Content Credentials were valid and how many findings there were;
- the time in UTC, to the millisecond, from the computer's clock;
- the SHA-256 of the previous entry and of this one.

Two things are not in a check's entry: the file's SHA-256 and the Trace version. The entry also stores a fixed placeholder, `local_user`, where an operator would go, and the Help page says plainly "Operator: not recorded". Treat it as not recorded, and name yourself in your notes.

Exporting a PDF report or a ZIP does not write an entry. Exporting an Examination Record does.

Each entry's hash includes the one before it, so editing or reordering an old entry breaks the chain. The chain is checked when you restore a backup in Settings, and Trace refuses to restore one that fails. There is no separate check you can run in the app yet. Three limits follow from how it works. Entries from before the hashes were added are skipped. Removing the newest entries would not break the chain. Anyone with access to the database file could rebuild it. So keep copies of your exports somewhere else, and back up the database.

A check sent through the API with `record=none` leaves one line saying a check happened, with the mode only. It has no file name, path, hash or result.

## What about the time a file was signed?

When Trace signs a file in Protect, it asks DigiCert's time-stamp service (`timestamp.digicert.com`) for a time-stamp. The request goes over plain HTTP and carries a hash of the signature, never the file. The reply is signed, so it cannot be altered unnoticed, but someone watching the network can see that this computer signed something, and when.

In Enhanced mode the request is sent. In Standard mode Trace asks you once, and will not sign until you answer. If you say no, the credential has no time-stamp.

DigiCert's service is not on the C2PA list of trusted time-stamp services, so other C2PA tools may show the time as untrusted. The time in an Examination Record and in the activity log is a different thing: it is your computer's clock, and the record says so.

## Will the same file give the same result?

The pipeline is designed to give the same result for the same file, mode and version of Jura Trace. Jura Labs' own drift tests found identical outputs on repeated runs of a fixed set of images. Nothing more is published, so do not claim more in a case file.

Results can change between versions. Version 1.3.0 replaced the AI image comparison that earlier versions used, so a file checked on 1.2.0 can read differently on 1.3.0. Write down the Trace version and keep the report. `report.json` in the ZIP, and the result inside `record.json`, carry the Trace and engine versions and the full SHA-256 of each model file. The PDF prints only the first 12 characters of the classifier's hash.

## What should go in your case notes?

1. The file's name, its SHA-256 on receipt, and where, when and from whom you got it.
2. The folder where the original is kept, and that you checked a copy.
3. The Trace version, the mode (Quick or Deep) and the date and time of the check.
4. The SHA-256 shown on the result screen, and that it matches the one from step 1.
5. The band and the score as shown, and what the result said held the score down, if anything.
6. The Content Credentials state, using the table below.
7. The names of the exports you saved and their own hashes.
8. Your name and role. Trace does not record who you are.
9. Anything you did to the file outside Trace.

## What do the Content Credentials states mean?

The result carries a `credentials` block. Its `state` has six values, and its `signer` has four. The signer value applies only when the credentials were read. The seal colour is what the result screen shows. The state names appear as written in `report.json` and `record.json`.

| `state` | `signer` | Seal on screen | What it means |
|---|---|---|---|
| `none` | none | No seal | No Content Credentials in the file, and none kept online. Most files have none, real or AI-made, so this says nothing either way. A JPEG with no camera details as well is flagged as probably a shared copy. |
| `valid` | `trustListed` | Green | The credentials pass validation and the signer is on the C2PA or Interim trust list. What they say about the file is the signer's account. |
| `valid` | `ownInstall` | Own label | Signed by this Jura Trace install with its own certificate (Local Signing). That counts as evidence on this computer. On other computers the signer shows as not on a trust list. |
| `valid` | `otherAnchor` | Amber | They pass validation, but the signer's certificate chains to an anchor on neither list. It does not count as evidence. |
| `valid` | `untrusted` | Amber | They pass validation, but no trust list vouches for the signer, so Trace cannot say who signed. The screen shows "Name in the certificate", not "Issued by". |
| `invalid` | none, or the signer as read | Invalid | Credentials are present but fail validation. The file or the credentials may have changed after signing, or been damaged. It can also be a save, a compression or a platform that altered the file. |
| `unreadable` | none | No seal | Trace could not check the credentials, so nothing is known either way. The reason is in `readError`. |
| `remoteNotFetched` | none | No seal | The file points to credentials kept online. Trace fetches them only in Enhanced mode, which is off, so the result cannot say whether they are valid. |
| `remoteUnavailable` | none | No seal | Enhanced mode is on and the credentials kept online could not be fetched. |

Two further points. A valid credential that declares AI generation sets `aiDeclared` and holds the score low, whoever signed it. A valid credential on a certificate that has since expired can read "Valid at signing" (see below).

## What if a signing key is stolen, or the certificate has expired?

A stolen key signs validly. Anyone holding it can make credentials that pass validation, and Trace has no way to know the key was taken. Trace makes no OCSP or CRL request to a certificate authority, in either network mode. It reads only a certificate status response stapled inside the file, and does that offline. The response says the certificate had not been revoked when the file was signed, so a later revocation would not show. If the file has no such response, the result says revocation was not checked. For an expired certificate, Trace reads "Valid at signing" when the credential carries a time-stamp that validates and a valid claim signature. With no validated time-stamp, an expired certificate reads as invalid.

## Sources

For the reviewer only. All paths are in `mainsrc`.

- File opened read-only for the hash: `src-tauri/src/verify/pipeline.rs:917`. No write, rename or delete of the input path found in `pipeline.rs` or in `sidecar/app` (the only `unlink` calls are on temporary files: `video_frames.py:74`, `audio_deepfake.py:415`, `video_metadata.py:102`, `audio_metadata.py:98`).
- URL check downloads to a temporary file deleted afterwards: `pipeline.rs:2410`, `2431-2432`.
- SHA-256 on screen, first 12 characters and Copy button: `ui/src/routes/verify/+page.svelte:2973-2978`.
- PDF report: Berkeley-only `Input SHA-256` rows at `ui/src/lib/pdf.ts:718-723`; `ReportFormat` is `'standard' | 'berkeley'` at `pdf.ts:144`; the format menu sends `standard` or `detailed` at `+page.svelte:2249-2250` and nothing maps `detailed` to `berkeley`, so no menu choice reaches the `berkeley` branches (`pdf.ts:375, 542, 718, 1818`). Classifier hash cut to 12 characters: `pdf.ts:1565`. Methodology rows (Trace version, engine version, mode, completeness, detectors run, date): `pdf.ts:1598-1611`. Header with name, organisation, case reference: `pdf.ts:473-530`. Footer: `pdf.ts:203`. Mode label prints "Standard": `pdf.ts:1511-1514`.
- ZIP: `ui/src/lib/zip.ts:39-130` (README, `report.json`, `methodology.txt`, `detectors-run.json`, `heatmaps/`); original not copied: `zip.ts:70`; watermark ID left out: `zip.ts:79-81`. Menu labels: `+page.svelte:5633, 5644`.
- Examination Record: `src-tauri/src/verification_record.rs` (`build_record` 124-170, `scrub` 216, `createdAtNote` 153, mode description 52, instructions 280-340); packed files: `ui/src/lib/verificationRecord.ts:20-40`; refuses a result with no SHA-256: `verification_record.rs:132-140`; audit entry written: `src-tauri/src/lib.rs:3556-3563`; message after saving with certificate hash: `+page.svelte:1928`.
- Audit log: schema `src-tauri/src/db.rs:416-425`; `log_action`/`append_audit` `db.rs:1895-1976`; `local_user` default `db.rs:1935`; chain check `db.rs:2184-2290` (rows without hashes skipped at 2244; walks existing rows only, so trailing deletions are not detected); check entry contents `pipeline.rs:2039-2063` (path as target, no file hash, no version); `record=none` entry `pipeline.rs:849-851, 2066-2075`; other actions: import `lib.rs:569`, fingerprint `765`, sign `1500`, clear library `2154`, false positive `2877`, backup restored `4368`, watermark `watermark.rs:543`.
- Chain checked on restore: `lib.rs:4234-4244`; restore button disabled when the chain fails: `ui/src/routes/settings/+page.svelte:2547, 2577`. `verify_audit_integrity` command registered (`lib.rs:2913, 5527`) but not called from `ui/src`. Help text: `ui/src/routes/help/berkeley-protocol/+page.svelte:245, 254`.
- Time-stamp: `src-tauri/src/c2pa.rs:475` (`TSA_URL`); mode rule `src-tauri/src/network_mode.rs:237-246`; refusal to sign until answered `lib.rs:1295, 1431-1438`; Help wording `ui/src/routes/help/protect/+page.svelte:119-126`; `docs/methodology.md` section 1, "Signing", and section 5 table.
- Repeatability: `ui/src/routes/help/berkeley-protocol/+page.svelte:466-470`; `docs/calibration/numerical-stack-drift-sep2026.md` ("every metric was identical between the two baseline runs"); `docs/methodology.md` v1.3.0 probe change; model hashes `src-tauri/src/verify/types.rs:65-108`.
- Credentials states: `src-tauri/src/verify/credentials.rs:23-66` (state and signer enums), `156-175` (sentences), `235-312` (how each state is chosen, `probablyStripped` at 309); remote lines `src-tauri/src/c2pa.rs:2480-2500`; seal states `ui/src/lib/resultWording.ts:173-232`; labels "Issued by" / "Name in the certificate" `+page.svelte:3540`; own-install line `resultWording.ts:179`.
- Revocation: `ui/src/lib/resultWording.ts:28-52`; `c2pa.rs:116-118, 2643-2644`; `docs/methodology.md` section 1 "Revocation".
- Expiry: `c2pa.rs:1175-1222` (`derive_validity`); test for expiry without a time-stamp `c2pa.rs:4094`; wording `ui/src/lib/c2pa-labels.ts:167-182`. Local Signing certificates run for 10 years: `c2pa.rs:374, 424`.
