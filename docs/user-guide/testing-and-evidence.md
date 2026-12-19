---
title: "What has been tested, and by whom: Jura Trace"
last-updated: 14 December 2026
status: published
---

# What has been tested, and by whom

Some of what is said about Jura Trace has been tested by people outside Jura Labs. Some has been tested only by us. This page keeps the two apart, and says what each test does and does not cover.

A note on the numbers. They are simple rounded percentages. The test sets are small, so every figure is indicative. A figure from one test set is never added to a figure from another.

## Independent

**The C2PA Validator-Conformant record.** Jura Trace is listed on the public C2PA Conforming Products List as a Validator-Conformant product. The record is `019d8d83-ed1c-787c-920c-8fad67b55cbe`, against version 2.2 of the C2PA specification, for JPEG, PNG, TIFF and WebP files. The listing dates from 6 May 2026 and has been publicly searchable since 31 May 2026. It does not cover PDF, HEIC or AVIF, and Help says so for PDF results.

What it covers: that Jura Trace reads and validates Content Credentials correctly. What it does not cover: how accurate the forensic checks or the AI check are. Conformance says nothing about whether a picture is real or AI-made. Nobody at the C2PA tested that.

The record was awarded against an earlier build. Each later move to a new version of the C2PA library is re-checked by us against the record before release. That re-check is our own work, and the write-ups are in the source repository.

**The OpenUK Awards 2026, Security award.** Jura Labs CIC won the Security award at the OpenUK Awards 2026 for Jura Trace. It is an award from outside judges. It is not a test of the forensic or AI checks, and it gives no accuracy figure.

## Outside benchmarks

These are public sets of images made by other people. We used them to test, not to train. Each was scored once, on the build that ships, with the whole app in Deep mode. "Flagged" means put at Low Trust. None of these figures can be set beside accuracy figures published for other tools, which use different images and different measures. We make no comparison.

**MNW** (the Microsoft-Northwestern-WITNESS benchmark). A public benchmark of AI images from many AI tools, described in Roca et al. (2026), [The Microsoft-Northwestern-WITNESS Benchmark for Deepfake Detection](https://www.microsoft.com/en-us/research/publication/the-microsoft-northwestern-witness-benchmark-for-deepfake-detection/), IEEE Intelligent Systems 41(2), 15 to 23, doi 10.1109/MIS.2026.3668398. We tested on the AI images of version 3.0 (November 2026) of the data at [github.com/microsoft/MNW](https://github.com/microsoft/MNW), commit 55aa8c6. No MNW image was used in training, in tuning, or in choosing a rule.

- About 64% of all its AI images were flagged.
- For tools Jura Trace had not been trained on, about 66 to 68% were flagged. It is a range because some folders cannot be sorted cleanly into trained and not trained. We publish both ends.
- For tools in families it was trained on, about 59%.
- None was put at High Trust. Part of that is a rule that keeps a file with no camera details and no trusted credentials below High Trust. About 1 in 8 of the AI images got "Looks like a camera photo" from the AI check. The rule kept them out of High Trust, not the detector.
- AI-edited and inpainted images were the weakest group.

One caveat. MNW made us look again at two rules, the screen-size rule and how the AI scores are combined. We chose those changes on our own development images. So the MNW figures are a held-out test of everything else, and not a blind test of those two fixes.

**Synthbuster.** A public benchmark of clean AI images from 8 well-known generators (Bammey, IEEE Open Journal of Signal Processing, 2023), with real camera photographs from RAISE (Dang-Nguyen et al., ACM MMSys 2015).

- About 93% of the AI images were flagged, and none was put at High Trust.
- It includes generator families Jura Trace was trained on. Of the two generators it was not trained on, GLIDE scored 97% and DALL-E 2 57%.
- 0.3% of the real RAISE photographs were flagged. These are camera originals with full camera details, an easier test than our own real-photograph groups.
- The 93% is a rate on this set. It is not a general accuracy figure.

## Our own tests

These are not independent. We collected the images, ran the test and wrote up the result. The rules were fixed before scoring, each set was scored once, and the build was the one released.

**The sealed real-photograph run.** Real photographs we collected, kept out of training and out of the choice of any setting, in groups such as stock photographs, phone photographs and copies sent through chat apps. We compared v1.3.0 with v1.2.0 on the same photographs, and report every group, not only the average.

- 1.1% of real photographs were put at Low Trust, against 4.1% in v1.2.0.
- Stock photographs went from 30% to 9%. They remain the real group most likely to be put at Low Trust.
- No group was worse than v1.2.0.
- The groups are kinds of photo, not groups of people.

**What none of these tests cover.**

- Screenshots and scans, and camera photographs of people with darker skin, have not yet been measured on new test images. We make no claim about false alarms by skin tone.
- No sealed test exists of AI images that went through phone and chat-app processing.
- The AI check is less reliable on small images.
- In a development test, which is not a sealed result, about 8% of AI images carrying camera details copied from a real photograph reached High Trust, against about 15% in v1.2.0.
- Images altered on purpose to fool the check, and AI tools released after the benchmarks were gathered, are not covered.

The test sets are small, so these figures are indicative. The sealed test log in the source repository holds the full counts and ranges.

## Want to test it yourself?

You are welcome to. The most useful outside tests are the ones we cannot run ourselves: your own photographs, from your own devices, and AI images from tools we have not seen. If a result looks wrong to you, tell us. We would like to know where.

Write to hello@juralabs.org. Say what you tested, and what you saw. Do not send images you are not free to share. If you can offer training material that we may use openly, that means real photographs, or AI images from new tools, given with consent and on terms that let us publish the trained model, say so in the same email.

The source is open under AGPL-3.0-or-later, and the model cards and the scoring rules are published, so you can check how a result was reached.

## Sources

For the reviewer. The page body stays plain.

- Conformance record, spec version, formats, dates: `README.md:224-226`; `docs/methodology.md:15` (also: awarded against an earlier build; re-checks of each c2pa-rs move before release, written up in `docs/c2pa-conformance/sr-34-recheck-c2pa-0.92.md`). Evidence bundle note on the award being a point-in-time record: `docs/c2pa-conformance/evidence-bundle/README.md:1-40`. PDF excluded from the listing: `docs/user-guide/verify-guide.md:250`; `ui/src/lib/documentMode.ts:72-73`, `137-151` (listing claimed only for JPEG, PNG, TIFF, WebP; HEIC and AVIF get no line).
- OpenUK: `README.md:26` ("Jura Labs CIC won the Security award at the OpenUK Awards 2026 ... for Jura Trace").
- Method (whole app, Deep mode, scored once, flagged = Low Trust, no comparison with other tools, small test sets): `docs/model-cards/b2-probe.md:100-102`, `111`, `159`; `docs/methodology.md:62`.
- MNW figures: `b2-probe.md:163-168` (64%, 66 to 68%, 59%, none at High Trust), `172` (why a range), `174` (about 1 in 8; High Trust rule), `185` (AI-edited and inpainted weakest), `159` (citation, evaluation only), `93` (no MNW image used in training, tuning or choosing a rule), `161` (two fixes not blind); `docs/methodology.md:64`, `336`.
- Synthbuster figures: `b2-probe.md:139` (about 93%, none at High Trust, 0.3% on RAISE, GLIDE 97%, DALL-E 2 57%, families trained on, easier test), `157` (citations and licence); `docs/methodology.md:65`, `349`.
- Sealed real photographs: `b2-probe.md:106` (1.1% vs 4.1%, 30% to 9%, no group worse), `113`, `115-127`, `129` (kinds of photo, not groups of people), `133` (stock most likely); `docs/methodology.md:66`.
- Not measured: `b2-probe.md:135` (screenshots, scans, skin tone), `184` (chat-app AI images), `186` (small images), `187` (about 8% vs about 15%, development test), `189` (post-MNW generators, altered images); `methodology.md:335-339`.
- Invitation and the training-material ask: `b2-probe.md:96`; `docs/methodology.md:330`. Source licence: `methodology.md:254`. Contact addresses: see open question 3.
