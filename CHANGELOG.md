# Changelog

All notable changes to Jura Trace (formerly Jura Archive) are documented here, organised by development phase and sprint.

Format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

---

## Unreleased: v1.3.1, Check from your file manager

No model, threshold or scoring rule changed in this release, so the score
and the band for a given image are the same as in v1.3.0. The basis is an
identity run: the same development files were checked with v1.3.0 and with
this release, and every field of every result was compared. Two things are
new in a result: an image that is too large to check is refused, and an AI
label the file carries about itself is reported. The public benchmark
figures published with v1.3.0 (MNW and Synthbuster) still describe this
release; they were not run again.

Video and audio, Content Credentials only:

- Jura Trace now accepts MP4 and MOV video and M4A audio in single and
  batch checks. It reads and validates any Content Credentials in the file.
  It does not examine the pictures or the sound for AI or editing. The
  result says that first and shows no score; its band comes from the
  Content Credentials alone. History and Home show the band without a
  score.
- When such a file carries no Content Credentials, the result says that
  most video and audio shared through messaging apps arrives with its
  credentials removed.
- Other video and audio (WebM, MKV, WAV, MP3, Opus) are still left out of
  the file picker. Sent through the REST API, or named on its own on the
  `jura` command line, such a file is read for Content Credentials only,
  with no score.

Check from your file manager:

- On macOS, Jura Trace now appears under Open With for JPEG, PNG, TIFF,
  WebP, HEIC and AVIF images, and you can drop images on its Dock icon. On
  Windows, the EXE installer adds "Check with Jura Trace" to the
  right-click menu for the same images. On Linux, the .deb package adds
  Jura Trace to Open With. Jura Trace does not become the default app for
  any file type, and uninstalling removes the Windows entry.
- Only one copy of Jura Trace runs at a time. Opening a file with Jura
  Trace while it is already open brings the open window forward and checks
  the file there. One file is checked straight away; several go to the
  batch list. Files Jura Trace does not check, folders and web addresses
  are left out with a message.
- A file opened while the Analysis Engine is starting, or while a check is
  running, waits, and the Check page says so.

AI labels a file declares (report only):

- When a file carries an AI label about itself, File details and the PDF
  report show it, with where it was found. Jura Trace reads China's AI
  content label (GB 45438-2025) and the IPTC 2025.1 AI fields. Provider
  codes show their length only.
- The label never changes the score or the band. Anyone can add or remove
  it, so read it with the other evidence. A file with no label shows no
  row, and a missing label tells you nothing.
- REST API: the result has a new key, `declaredAiLabels`, present only
  when a label is found.

Files too large to check:

- An image over 179 megapixels, or over 20,000 pixels on a side, is now
  refused with a message that gives its size, instead of failing inside
  the Analysis Engine. Smaller images are unaffected.
- In a batch, the other files are still checked, and the files that were
  too large are listed when the batch ends.
- Importing on the Protect page no longer stops at an image that is too
  large. That image is skipped and listed in one notice at the end.
- REST API: a file that is too large (an image over the pixel limit, or a
  PDF over 200 MB) now gets the code `FileTooLarge`, with the same message
  and the same status, 400. Before, the code was `BadRequest`. The `jura`
  command line exits 4 (file) for it, as its documentation says. A `jura`
  from before v1.3.1 still exits 1.

Memory:

- The on-demand shadow consistency check has a lower peak memory on large
  images. Its results are unchanged.
- The Analysis Engine's checks now share one copy of the file while they
  run side by side, instead of each holding its own.

Help and guidance:

- A new Help page, "Checking pictures in your work", has step-by-step
  guides for newsrooms and fact-checkers, human-rights documentation,
  charities whose pictures are copied, creators and tipline teams.
- A new Help page, "What a picture can and cannot tell you", explains what
  a picture file can carry, what messaging apps, social media, websites
  and screenshots remove, and what that means for each part of a Check
  result, with a section on PDF, video and audio.
- Help and the guides now say what happens to a file that is too large to
  check, show the AI label in the PDF report, describe video and audio
  checks as they work, and correct the description of PDF results and of
  the shared-copy clue.
- Model cards: the older AI image probe's AUC figure is now labelled as
  coming from a test split that overlaps its training data, so it is
  likely optimistic. The page no longer promises a training run in a later
  release.
- Help now matches the code on the number of checks: 15 forensic checks,
  14 for images and 1 for PDFs. A Deep check of a JPEG runs 11 image checks
  by itself (4 in Quick mode), and you can start 3 more yourself. The Quick
  and Deep lists now include DCT and Fourier, which are shown but do not
  change the score.
- Help says plainly that no score is shown for a PDF, on the screen or in
  the report, and the glossary uses "Result" in place of "Verdict" and adds
  an entry for "Signer".
- JPEG ghost: the result row shows the weight it really had in the
  combined signal score (0.15 to 0.5, lower for more compressed files)
  instead of a fixed 0.5. Help now describes how the pixel checks are
  combined (a weighted average, then the lowest of three readings), says
  the row does not appear for files that are not JPEG, and says that JPEG
  ghost finds little once a photo has been shared.

PDF report:

- There is now one PDF report. The Short and Full choice is gone: both
  printed the same report, and the hint for Full described pages it did
  not have. A longer report is planned for a later release.

Behind the scenes:

- Groundwork for a browser extension in a later release. The local API can
  issue check-only keys, which may check files and nothing else. It can
  accept requests from a paired browser extension, with a check-only key
  tied to that extension; such uploads are limited to 50 MB and never kept
  in History. It also has the server side of pairing: a short single-use
  code exchanged for such a key. Nothing changes on screen, and no
  extension can pair yet. The database moves to schema 15. An older
  version refuses check-only keys; full keys keep working.
- Update checks share one cached lookup of the latest release, and keep
  answering from the last good copy if GitHub is unavailable.
- Release workflow: the release tag and platform choice reach the build
  steps as environment values rather than script text, and the tag is
  checked once at the start.
- Release workflow: the tools that list the software in each release
  (the SBOM) are pinned again, so they install with hash checking.
- Four checks for a future retraining of the AI image probe are built and
  unit tested on made-up data. They were not run on any data, and no model
  was trained for this release.
- Tests: a comparison tool and run script for identity runs; a test that
  pins the shadow consistency answer; two tests that failed now and then
  under load are fixed.

Known limitations:

- On Windows 11, "Check with Jura Trace" is under Show more options. The
  MSI installer does not add the entry; the EXE installer does.
- The video and audio read was tested with files signed by a command-line
  tool. No real signed phone video has been tested.
- The form Jimeng uses for its AI label is unconfirmed, so a Jimeng label
  may not be found.
- DNG files are still read as TIFF images.
- The development files held no file that carries an AI label, so the
  label output was tested by unit tests only.
- Some older pages still say Jura Trace runs 15 checks.
- Carried from v1.3.0: certificate revocation is not checked; the AI checks
  are statistical and can be wrong in both directions; PDF signatures are
  not checked; images inside a PDF are not examined; a PDF with more than
  one set of Content Credentials cannot be read; PDFs over 200 MB are
  refused; the C2PA conformance listing covers JPEG, PNG, TIFF and WebP,
  not PDF; on macOS, an installation kept off the startup disk cannot
  update itself.

## 13 December 2026: v1.3.0, clearer evidence, fewer false alarms

Pictures on the Check page:

- A signed or watermarked copy checked from the Protect page now shows its preview. Before, a file that reached the Check page without being chosen or dropped there, and that was kept outside the usual folders (Desktop, Documents, Downloads, Pictures and so on), showed no preview. If a preview still cannot be loaded, the page says so.
- The Protect page shows thumbnails again for pictures kept outside the usual folders, and after Jura Trace restarts. The page now asks the app to allow each picture in your library as it scrolls into view, one file at a time, looked up by its library entry.
- The error level analysis (ELA) picture is no longer a dark box. Its brightness was set by the single largest difference in the image, which left an ordinary photo almost black. The picture now shows the local average, stretched so the pattern can be seen. The DCT picture is stretched in the same way. Scores and results are unchanged.
- The noise check now shows its picture, with a line on how to read it. The picture was made before but never shown.
- A file that is not a JPEG now says why it has no ELA picture, and a picture that can no longer be loaded is replaced by a sentence in place of an empty box.

New AI image detection (B2), with fewer false alarms on real photographs:

- A deep Check runs the AI image probe once instead of twice, and reads each image with CLIP once instead of five times. Results are unchanged on the 300 development files and on 12, 32 and 48 MP photos checked through the whole app. On an Apple M4 a Check is about 1 to 2 seconds faster; slower computers should gain more.
- The AI image check no longer quotes the older probe's AUC of 0.9929 in its result text. That figure came from a test split that overlaps the training data, and the check's description now says so. Results name the B2 model card as their evaluation reference.
- Checking a large photo needs less memory: the screenshot pre-check now works in place, and is skipped for camera photos whose result it could never change. Results are unchanged on the 300 development files.
- A new AI image check replaces the v10onnx probe. It reads each image
  with three image models instead of one (CLIP, as before, plus Meta's
  PE-Core and the Community Forensics model) and was trained on the
  earlier set plus AI images from generators released in 2026. Results
  name it `b2-probe-clip-pecore-commfor-2026-12`.
- A small learned check spots scans and screenshots that the existing
  rules called photographs. It runs only on an image with no camera
  metadata, and only when the rules said photograph. When it fires, the AI
  checks are set aside for that image, as they already were for
  screenshots, and the result says why.
- A photograph at a screen size (for example 1920x1080) with no camera
  metadata is no longer treated as a screenshot on its size alone. Shared
  and resized copies often end up at these sizes, and their AI check was
  being set aside. The size now counts only alongside a sign seen in the
  pixels (few colours, straight-edged interface lines) or a
  screenshot-tool tag.
- From v1.3.0, when the AI image probe is very sure (0.90 or more) about
  a small file (2.5 megapixels or less) with no camera metadata and no
  colour profile, the AI score is at least 0.67, so the older checks can
  no longer hold it under the line. The line for a synthetic reading is
  now 0.66. The camera-metadata caps still apply after it. It only raises
  scores, so it cannot put an AI image at High Trust. **This moves bands.**
- The rule and the line were chosen on development data, so the sealed run
  is their test on independent images. In that run no real group was worse
  than v1.2.0 and stock photographs fell from 30% to 9% at Low Trust. The
  run scored the whole app, so it does not isolate the effect of the floor.
- No model was retrained for this release after the B2 probe and the
  learned check were trained. GBM v4 (the AI classifier) is the same file
  as in v1.0.0 to v1.2.0.
- How well it works, from one scoring of the build that ships.

  The rules for this test were fixed before scoring, each set was scored
  once on the build that ships, and the results are published with their
  limits. When you read an accuracy figure for any AI image detector, three
  questions help: which images was it tested on, how many real photographs
  did it wrongly flag, and were the AI tools new to it? Our answers follow.
  Each result below comes from one test set and is never combined with
  another.

  The test sets are small (a few hundred photos per real group), so the
  figures are indicative. Full counts and ranges are in the research note
  and the exam log.
  - AI images, on MNW, a public benchmark of AI images, used for evaluation
    only (no MNW image was used in training; IEEE Intelligent Systems 2026,
    doi 10.1109/MIS.2026.3668398). MNW's README says: "We must recognize that
    too often, the performance of detectors, 'in the wild', does not match
    their performance 'in the lab'." MNW sets a higher, real-world bar.
    None of its AI images was marked High Trust. Jura Trace put about
    two-thirds of AI images from tools it had never seen at Low Trust (about
    66 to 68%; the range is because some folders cannot be sorted cleanly
    into seen and unseen families). The rest were left Uncertain, a prompt
    to look closer. Overall, about 64% of the images in the 89 AI tool
    folders were put at Low Trust. Part of that safeguard is a rule that
    keeps images without camera details or trusted Content Credentials below
    High Trust.
  - About 1 in 8 of those AI images got an AI check reading of "Looks like
    a camera photo". They were kept below High Trust by that rule, not by the
    detector.
  - 173 AI images (under 1%) were held at Low Trust because the file
    declares an AI source. That is a rule on the declaration, not detection.
  - MNW led us to look again at the screen-size rule and at how the AI
    scores are combined, so the MNW figures are not a blind test of those
    two fixes. There is no v1.2.0 figure on MNW in this release. These
    figures cannot be set beside accuracy figures published for other tools,
    which use different images and different measures. We make no
    comparison.
  - Uncertain is a result: a prompt to look closer.
  - Real camera photographs, on RAISE, a research collection of camera
    originals: 0.3% were flagged (put at Low Trust). These photographs have
    full camera details, so this is an easier test than photographs that
    have been edited or shared, and an easier one than the sealed
    real-photograph groups (1.1%). RAISE: Dang-Nguyen et al., ACM MMSys
    2015, http://mmlab.science.unitn.it/RAISE/. The RAISE data is
    non-commercial, must be cited and is not redistributed.
  - AI images, on Synthbuster, a standard lab benchmark of clean AI images
    from 8 well-known generators (Firefly left out because of provider
    terms; Bammey, IEEE Open Journal of Signal Processing, 2023): about 93%
    of the AI images were flagged and none was marked High Trust. It
    includes generator families Trace was trained on (DALL-E 3, Midjourney,
    Stable Diffusion). Of the two generators it was never trained on, GLIDE
    scored 97% and DALL-E 2 57%.
  - Real photographs, in our own sealed test: 1.1% were put at Low Trust,
    against 4.1% in v1.2.0, about a quarter as many. No real group is worse
    than v1.2.0 (none of 10). We report each of the 10 groups, not only the
    average.
    Stock photographs: 9%, against 30%. Phone, low-end Android, news and
    social media source photographs: none, as in v1.2.0. Copies sent
    through Signal, Telegram and WhatsApp: under 1%, against about 2%.
  - Earlier figures, from the build of 4 December, are withdrawn. They do
    not describe this release.
- **Cost, accepted for this release:** the two new image models add about
  210 MB to every installer (v1.3.0 installers are about 270 to 280 MB
  larger than v1.2.0 in all, with the watermark models and practice
  images), and about 0.1 s per image on an Apple M4, 0.25 s on a 4-core
  x86 Linux machine and 0.33 s on a 4-core Windows machine. Older
  computers will be slower.
- The models ship with the app and run on your computer; no image is sent
  anywhere. If either new model file is missing or fails its checksum, the
  AI check reports itself unavailable rather than falling back to the old
  probe.
- Model card: [`docs/model-cards/b2-probe.md`](docs/model-cards/b2-probe.md).
  Licences for PE-Core (Apache-2.0) and Community Forensics (MIT) are in
  `THIRD-PARTY-LICENSES.txt`.
- Each release now attaches `model-card-b2.json` next to the v10onnx and
  GBM cards: the B2 probe's training counts, its encoders, and the SHA-256
  of the probe, the content gate and each encoder file. Its evaluation figures
  come with the sealed test results.

Fewer real photos flagged (W48-17):

- The line for an AI result moves from 0.58 to 0.66, and the floor for
  small files the AI image comparison is very sure about moves from 0.60
  to 0.67. Both were chosen on development data on 11 December 2026. On
  that data about 9% of stock photos read Low Trust, against 32% in
  v1.2.0. Slightly fewer AI images are caught.
- A camera photo with an empty GPS position (written by cameras with no
  GPS fix) is no longer flagged as having coordinates out of range. Such
  photos can now reach High Trust.
- Colour temperature no longer decides the score on its own. It now
  counts only when regional ELA also ran, which it never does on files
  that are not JPEG; there, colour temperature alone set the whole
  regional result. It is still shown.

What the AI image check cannot do:

- About a third of the AI images on the MNW benchmark were left Uncertain,
  not flagged. About 1 in 8 got an AI check reading of "Looks like a camera
  photo". The AI check misses some AI images, and the High Trust rule, not
  the detector, kept them below High Trust.
- AI-edited and inpainted images were the weakest group on MNW. In the
  weakest folders only a few percent reached Low Trust.
- There is no sealed test of AI images that have been through phone and
  chat-app processing, so we cannot say how many are still flagged after
  being sent through those apps.
- Screenshots and scans have not yet been measured on new test images.
- The false alarm rate on camera photos of people with darker skin is not
  yet measured. Do not read a Low Trust result on such a photo as
  evidence on its own.
- Metadata copied in full from a real photograph can pass the camera
  checks. In a development test, about 8% of AI images with copied camera
  details were put at High Trust, against about 15% in v1.2.0. That is a
  development figure, not a sealed result.
- The AI check is less reliable on small images.
- AI-edited photographs may not be detected.
- Images altered on purpose to fool it can defeat it.
- Tools the check has not seen: about two-thirds of AI images from tools
  it had never seen were flagged on MNW (about 66 to 68%). Tools in
  families it was trained on were flagged about 59% of the time, so the
  figures do not show that unseen tools are caught less often. Both are
  indicative, and MNW is not a blind test of the two fixes it prompted.
- Stock photographs are the real images most likely to be flagged as AI
  (9% at Low Trust in the sealed test).
- A screenshot or scan of an AI image has its AI check set aside, so it
  ends Uncertain, not Low Trust.
- Some AI images are held at Low Trust because the file declares an AI
  source, not because of detection (173 on MNW, under 1%).
- No AI image reached High Trust. That is partly the work of a rule, not the
  detector: an image with no camera details and no Content Credentials
  from a trust-listed signer is held below High Trust however it scores.
- Adobe Firefly, Kling and Luma folders are left out of the published
  figures because of those providers' terms.

What comes next:

- v1.3.1 plans to train on a larger set of images, aimed at the gap MNW shows
  on tools the check has not seen. No date is set.
- Jura Labs aims to build its own detection probe: released free, under the
  same terms as the weights today, built only on material that allows the
  trained weights to be published openly, and designed for a computer with
  8 GB of memory. This is an ambition, with no date and no promised results.

Content Credentials and shared copies (provenance review):

- A signer on no trust list gets its own seal, never the green one, and
  no "Issued by"; the PDF report follows. A signer Jura Trace cannot match
  to the C2PA or Interim trust list is treated the same way.
- Only a signer on the C2PA or Interim trust list, or a credential made by
  this install with its own certificate, counts as positive evidence for
  High Trust. Any other signer counts for nothing, and signing never lifts
  an AI cap. **This moves bands.**
- Every check result has a new `credentials` block: state, signer,
  online address, read error, ingredients, AI declared, probably stripped
  and a sentence ready to show `[schema]`, additive. Field names and
  values are fixed for 1.x.
- Credentials a file keeps online are fetched only in Enhanced mode, and
  are reported, never scored. With Enhanced mode off the result says they
  were not read and how to read them.
- A JPEG photo with no credentials and no camera details is called a
  likely shared copy, with what to ask the sender for. JPEG quality is
  read from the file's own table (the old figure was about 100 minus the
  real quality) and shown for shared copies too. Platform labels such as
  "No social media processing detected" are withdrawn until rebuilt.
- Credentials that could not be read show as invalid or unreadable, not
  as none. Other signers' claims are attributed ("The signer says"), and
  the old verdict pill and "MakerNote signature verified" are gone.
- XMP is read when a file has no EXIF block, so AI declarations there are
  no longer missed. A missing EXIF block is one informational finding,
  not two.
- The URL check caps its download, checks the format and pins every
  redirect. A deep check with the analysis engine down says the AI checks
  did not run. c2pa-rs 0.92.3 to 0.92.5.
- The check that compares the small preview picture a camera stores in
  a file with the main image now runs. Before, it looked for the preview
  in the wrong place in a JPEG, compared nothing, and still said
  "Thumbnail matches". Now a result says "matches" when the two pictures
  were compared and agree, "differs" with the measurements when they were
  compared and do not, and "Not compared" with the reason otherwise: no
  embedded preview, a preview that cannot be read, a file type that has
  none, or a preview with a different shape from the image. Black bars
  on a preview are cut off and the two pictures are put the same way up
  before they are compared, so an untouched photo with a padded or
  turned preview is not reported as different. `thumbnailCheck` has new `status` and `reason` fields
  `[schema]`, additive. A preview that differs adds a note to File
  details. It carries no score and moves no band.

On-screen wording reviewed (copy review, W48-17):

- Every on-screen string was reviewed for plain English, accuracy and
  consistency. One name for each thing: the result is High Trust,
  Uncertain, Low Trust or Inconclusive, the two AI checks are the AI
  classifier and the AI image comparison, and the check modes are Quick
  and Deep. The vocabulary is in `docs/design/copy-vocabulary.md`.
- The old verdict badge beside the result is gone, and a card that could
  not tell either way no longer shows green.
- Privacy statements name the optional features that go online, instead
  of saying nothing ever leaves the computer. PDF reports and case ZIPs
  say which online lookups (weather, reverse image search) were used.
- Help pages now match the app: AI thresholds 0.58 and 0.25, Quick runs
  5 automatic checks and Deep 10, copy-move uses SIFT, and controls that
  do not exist are no longer described.
- Dark mode: links, headings and nav items no longer show as links all
  the time.
- Jura Trace and Jura Labs are described in the new words: the footer,
  the app description, the line printed on reports, the help index, the
  Protect help privacy line, the support text, the continuity page, the
  first-run screen (which now says no check can show for certain that a
  picture is genuine) and the user group invitation.
- Each check's score, the "flagged above" line, the content-type,
  camera-note and edit-boundary confidence figures and the PDF report's
  scores now read "NN out of 100" instead of a per cent figure. The
  "Uncertain" note now says it does not mean the image was made with
  AI, and the methods panel heading is now "What a check cannot show".
- Help describes the latest changes: the Protect step ticks, the File
  details sentences and preview picture check, the ELA and noise pictures,
  the export notes on pictures, the Analysis Engine status on Home, Check
  and Settings, the key store message, and History rows, pages and
  filters with Recent checks on Home.
- Help and report text say "check" where they said "verify" or
  "verification" in ordinary prose (check a URL, check history, check
  results). The methodology band table reads "70 to 100", its limits
  section is now "What a check cannot show", the glossary's PDF link
  lands on the PDF section of Checking a file, and Format support lists
  what Protect does with each type (HEIC and AVIF fingerprint only, BMP
  watermark and fingerprint, PDFs checked but not protected).

New layout (design review, W48-17):

- The menu is Home, Check, Protect, History, Settings, Help, and the verb
  for looking at a file is Check (it was Verify). Home, also reached from
  the wordmark, leads with checking a file, then your last five checks
  and any Watched Locations alerts. A new user sees three cards (check,
  protect, history) and a line saying files are checked on this computer,
  with a link to what connects.
- The result screen leads with the band name and the combined signal
  score, shown as "NN out of 100" in a small labelled ring. Under them,
  four rows (Content Credentials, Signs of editing, Signs of AI, File
  details) each give one status word and one line; a row opens its card.
  Every finding opens the same way: what was checked, what was found,
  what it means, its limits, and the method and version. A strip gives
  the file's name, size and SHA-256, the check mode and the time, and one
  Save evidence menu holds the PDF (now the Content Check Report), the
  case ZIP and the signed Examination Record.
- One set of status words everywhere: Found, Not found, Could not be
  read, Not checked, Signature valid, Signature failed, Flagged, Nothing
  flagged, Inconclusive. The AI check's low reading is "Looks like a
  camera photo". "Trust score" is now the combined signal score.
- When a file has no Content Credentials, a panel lists other clues about
  where it came from (watermark, your register, your library, reverse
  image search, signs of a shared copy, file details), each on its own
  with what it can and cannot show. They are never added up.
- Protect runs as five steps, ending with "Check the signed copy" for one
  file or each file in a batch.
- Each Protect step shows a tick and a darker border once you have
  completed it at least once on this computer: files added, a reading
  step passed with Next, a copy signed, the signed copy checked. Signing
  a copy also ticks the steps before it. The ticks are kept between
  launches. Screen readers hear "done" after the step's name, and the
  step you are on keeps its own blue box.
- Settings is in five groups: Analysis; Signing; Privacy and network;
  Data and backups; About. Enhanced mode is marked "Connects to the
  internet". Help opens on three common tasks.
- Buttons that delete or cannot be undone share one red outline style.
  Help pages keep green, amber and red for results only.
- The window title is now "Jura Trace".
- Check history now keeps each file's name and the band its result
  showed. Home lists recent checks by name with that band, and
  History counts results by it, Inconclusive included. Checks made
  before this version kept no band: they show their score only and are
  counted apart, never sorted by score. For a web address only the last part of
  its path is kept, never its query. The result shows the file's size.
- The app follows your system's light or dark setting until you choose
  one. Text is never smaller than 12px, and labels are no longer in
  capitals.

Easier to read (W48-17):

- The Signs of editing pictures and their words now agree. The error
  level (ELA) picture no longer draws very small differences in full
  white, so an untouched photo stays mostly dark, and the words under it
  say what bright areas mean without saying that nothing stands out. When
  the differences are too small to show, a sentence takes the place of a
  black box. The enlarged ELA picture is up to 1600 pixels on its long
  side. The noise picture says that its colours compare blocks within
  that picture. Pictures in the PDF report and the ZIP export carry a
  line saying they are brightened or scaled for display. On Home and
  Check, the Analysis Engine status reads "Starting the Analysis Engine"
  in grey until the engine has answered, and turns red when the engine
  has been reported as not running. No score, flag or result changed.
- Text is drawn at its full weight on macOS. The app had been thinning
  it, which made body text look pale in light mode and left headings and
  blue link text with thin strokes in dark mode.
- The selected menu item has a straight underline. A rounded corner was
  bending its ends and leaving faint marks around the word.
- Secondary text (page introductions, the line under a file name, the
  score line, the note about what connects) is darker in light mode,
  lighter in dark mode and a little heavier at small sizes.
- Light mode has clearer blocks, as dark mode does: the page is a shade
  darker than its white cards, and cards and boxes have a clearly
  visible grey border. Cards have no shadow. A shadow now marks a
  dialog or pop-over that sits above the page.
- Faint text is now clear in both modes: small hints, severity labels,
  status pills, text on green, red and amber fills, and the white text
  on a blue button when you hover over it in dark mode. The pairs found
  below a contrast of 4.5 to 1 were changed, and a test now checks text
  and background colours in light and dark mode.
- Text boxes and drop-down lists have a darker outline, and the keyboard
  focus ring is brighter in dark mode.
- A revoked API key row is no longer greyed out. Its Revoked badge says
  what it is.
- The Analysis Engine status on Home and Check is green with the
  words "Analysis Engine running", and red with "Analysis Engine not
  running" when it is offline.
- When the key store cannot be used for a reverse image search key, the
  message names the store on your system (the macOS keychain, Windows
  Credential Manager, or a Secret Service on Linux). Mac and Windows users
  no longer see Linux instructions.
- History, "Everything that happened here", reads as plain sentences: for
  example "Signed photo.jpg as Sam Lee" or "Searched Google for copies of
  an image". It no longer shows internal action names or blocks of
  technical data. A check shows the result it gave (the band in words and
  "NN out of 100"), and the latest check has an "Open result" link while
  its full result is still open on the Check page. A signed file links to
  its place in Protect, or says it is no longer in the library. Technical
  values sit under a Details link with labels. The filters are All,
  Check, Files, Sign, Search and Export. What is recorded has not changed.
  A score is always shown between 0 and 100, on every page and in the PDF
  report and case ZIP.
- A PDF result shows what the PDF records about itself in the File
  details row: the software it names, the dates it gives for when it was
  created and last changed, its PDF version and its number of pages. The
  row reads Found in place of "Not checked", and says that camera details
  do not apply to PDF files. Dates in the PDF details are written in
  words. The sentence about the C2PA conformance listing moves from the
  result to Help (Checking a file, Content Credentials in PDF files); the
  result, the PDF report and the case ZIP now carry a short line that
  points there.
- PDF names written by Word and other Office apps are now read properly.
  They are stored as UTF-16 text, which Jura Trace read as garbled
  characters. A PDF whose Producer or Creator names an AI tool in such
  text is now recognised, so its band can change to Low Trust, as it
  already did for the same name in plain text.
- "Saved more than once" is no longer an amber tag on a PDF result.
  Office writes two saved sections in a single save, so untouched Word
  PDFs showed the tag. The PDF details now carry a plain line that says
  the file has more than one saved section and that this alone says
  nothing about editing.
- The PDF details on a Check result show more of what the file states:
  its title and author, its XMP record beside the document information
  (with one plain sentence when the two disagree on the software, or
  give dates more than one day apart), the number of redaction marks not yet applied, and how much of
  the file each signature covers, with the saves added after signing.
  None of this changes a band or a score, and nothing is flagged. The
  author and signer names are shown on screen and left out of the PDF
  report. Jura Trace does not check who a signer is or whether their
  certificate is trusted.
- File details in a Check result read as sentences. A file with no
  camera details says so, reads Inconclusive in place of Flagged, and has
  no warning tag. Findings start with "Does not fit", "Worth a look" or
  "Note". The file name line drops the "unknown" label and the confidence
  figure. Camera details show dates in words, units for shutter speed,
  aperture and focal length, and a note beside a location that it is
  stored in the file and that opening the map sends it to OpenStreetMap.
  JPEG quality says what the figure means. The report no longer says a
  preview picture matches when it could not be compared.
- History, "Everything that happened here", is shown 10 rows to a page,
  with Previous and Next, a line such as "Showing 11 to 20 of 64", and a
  choice of 10, 20 or 50 rows per page that is remembered. You can search
  by file name, list the checks that gave one result (High Trust,
  Uncertain, Low Trust or Inconclusive), and set a From and To date, with
  shortcuts for today and the last 7 or 30 days. These work together with
  the All, Check, Files, Sign, Search and Export filters, and Clear
  filters removes them. Home, Recent checks, shows the last five with a
  "See all history" link. The search and counts are done in the database,
  so they stay quick with a long history. What is recorded has not
  changed.
- The Check batch table and the Protect library are paged the same way as
  History: 10 rows to a page, Previous and Next, "Page 2 of 7", and 10, 20
  or 50 rows per page, remembered for each list. A running batch stays on
  the page you chose, and the totals and CSV still cover every file. In
  Protect, a filter, search or sort goes back to page 1, a selection is
  kept as you move between pages, and the select all box selects every
  matching file on every page.

Network activity (W48-17):

- Settings, Privacy and network, has a Network activity list: every
  connection Jura Trace made, newest first, with what it was for, the
  site (host name only), what was sent, who started it and the result.
  It covers Watched Locations, URL checks, online Content Credentials,
  signing time-stamps, weather, reverse image search, and the update
  check and download. A globe marks rows that only happen in Enhanced
  mode. Filter, save as CSV, or clear the list; Clear library clears it
  too. Rows are kept for 90 days, at most 5,000.
- Database schema v12 adds the `network_events` table.
- A test lists every part of the code allowed to connect out, so a new
  connection cannot be added without being reviewed and listed.

Setting up the command line and API keys (W48-17):

- Help, Settings, "API keys and the command line" now gives commands that run as written on macOS, Windows and Linux, using the full path to `jura`, since the macOS and Windows installers do not put it on the PATH. It also shows how to add it to the PATH, how to check a folder of pictures, and what to do about a lost key.
- One line makes a key and stores it for `jura` without the key appearing on screen: `jura-trace-api keys add --name my-laptop | jura auth set-key -` (macOS and Linux).
- Settings, API keys says what to do next after a key is made, and shows "No active API keys" when none is active.
- The app no longer makes a key named `bootstrap` at start. Its value was never shown, so nobody could use it, and it hid the Settings hint and the `jura-trace-api` warning that no key exists. Upgrading the database (schema version 13) revokes an existing one. Other keys are not changed. A key someone named `bootstrap` themselves, before any other key on an install, is revoked too; make a new one.
- **For API users:** a 401 answer still has the code `Unauthorized`, and now also a `reason` (`missing_key`, `malformed_key`, `unknown_key` or `revoked_key`) and a different `message` for each, saying what to do. The old message, "Valid API key required...", is gone; a client that matched on it should match on `code` and `reason`.
- `jura` with no key names both places to make one (Settings, API keys, or `jura-trace-api keys add`) and how to store it. When nothing answers, it says to open the app or start `jura-trace-api`, with the port. Exit codes are unchanged.
- The API reference, README, command-line quickstart and Linux server README now agree. The API examples read the key from `JURA_API_KEY`, the variable `jura` uses, instead of `JT_KEY`.
- `jura auth setup` makes a key for this computer and stores it for `jura` in one step, on macOS, Windows and Linux. It runs the `jura-trace-api` installed beside `jura`, adds the key to the app's database (safe while the app is open), stores it in the system's key store without showing it, and checks that the app accepts it. The key is named after the computer, so Settings, API keys shows which computer it belongs to. If a key is already stored it changes nothing unless given `--force`. Where there is no key store (a Linux server with no desktop), it makes no key unless given `--print-key`, which prints the key alone so a script can put it in `JURA_API_KEY`. Exit codes: 0 a key is stored, 1 setup could not finish, 3 the app refused the key.
- `jura verify` takes folders and wildcard patterns. A folder is read one level deep, or all the way down with `--recursive`. Patterns such as `*.jpg` are expanded by `jura` itself, so they work in PowerShell and cmd as well as bash and zsh. Files found this way are limited to the types Check reads (JPEG, PNG, TIFF, WebP, HEIC, AVIF and PDF); others are skipped and counted, and hidden files are left out. Files are checked one at a time in sorted order, results are written as each one finishes, and a summary line at the end gives the counts.
- The exit code for several files is unchanged and now documented with folders: the code of the earliest failure (1 to 8), otherwise 20 if any file met `--fail-on`, otherwise 0. A folder with no file Check reads, or a pattern that matches none, exits 4. When the app's rate limit is reached, `jura verify` waits and tries again.

Windows updates from the setup .exe (BL-TEST-001):

- A copy installed from the setup .exe is now offered the setup .exe as
  its update. Before, it was offered the MSI, which installed a second,
  per-machine copy beside it. The update list has a
  `windows-x86_64-nsis` entry for it, in the release's `latest.json` and
  on juralabs.org. MSI installs are unchanged.

Release builds:

- macOS signing now retries a file up to four times when Apple's
  timestamp service does not answer. A smoke build on 7 December signed
  498 files and then stopped on the 499th for that reason.

High Trust needs every check to finish (Paul, 9 December):

- If a check that was asked for does not finish (an error, a timeout, or
  the analysis engine stopping), a result that would have been High Trust
  is now held at Uncertain, and the result says so. Before, the score was
  worked out from the checks that did finish, so a High Trust result could
  rest on fewer checks, and a file could be made to break a check on
  purpose. In one development case five checks did not finish and a phone
  photo read High Trust at 98; with every check it scores 66. Uncertain
  and Low Trust results are unchanged. The API reports the cap as
  `checksDidNotFinish`.
- Through the API and CLI, a video or audio file got a score of 50 and
  Uncertain, although Trace reads only its Content Credentials and runs
  no AI or editing check on the picture or sound. It now takes the PDF
  rule: AI declared, or credentials that fail validation, give Low
  Trust; valid credentials from a signer on a trust list give Uncertain
  at most; anything else gives Inconclusive. The API reports this as
  `credentialsOnly`, and no score should be shown. The app does not
  accept video or audio yet.
- iPhone HEIC files with no camera metadata were scored more harshly
  than intended. The lighter rule for formats that often carry no
  metadata (AVIF, WebP, HEIC, PNG) missed HEIC when the file's contents
  named it `image/heif`, which is what Trace usually reads.
- A small PDF built to expand while it is read could take Trace to
  gigabytes of memory: a 1 MB test file reached 1.4 GB. Each internal
  stream is now limited to 16 MB as it is read, and the same file stays
  at the app's normal size.
- A photo whose editing history names software with an accented or
  non-Latin name (for example "Café") could stop the Check with an error.
  It now reads normally.
- The screen-size rule for the AI score applies only when the new AI
  image check is the one in use. If its model file is missing, the older
  check's scores are used, as before, with no floor.
- Reverse image search now sends Google a copy with the location, camera
  serial numbers and Content Credentials removed. The picture is not
  changed or re-encoded. Captions, the capture time and the camera model
  still go.
  If they cannot be removed, nothing is sent. The dialog says so.
- Reverse image search says plainly, next to the button and at the top of
  its dialog, that using it sends the image to Google, and shows in its own
  box what is removed first to protect sensitive details and what still
  goes. After a search, a line says what was removed, or that the image
  had nothing to remove.
- A link, or a file that points to Content Credentials stored online, can
  no longer make Trace contact devices on your own network when an
  address cannot be looked up. Trace now stops and says it could not look
  up the address. If you use a proxy, the proxy still looks the address up
  for you, as before.
- With a proxy set in the environment (`HTTP_PROXY`) and no `NO_PROXY`
  for localhost, Trace's analysis engine never started, because Trace sent
  its own calls to the engine through the proxy. Calls to the engine, and
  `jura` calls to a server on the same machine, now never use a proxy.

Large photos use less memory (8 GB laptops):

- The JPEG ghost check now works through a large photo in strips. On a
  48 MP phone photo it needed about 6.3 GB and now needs about 1.2 GB. Its
  results are unchanged: on 300 development JPEGs every field was
  identical.
- The copy-move check now works on a copy of at most 12 megapixels and
  reports the regions it finds in the original's pixels. On a 48 MP photo
  it needed about 9.6 GB. Photos of 12 MP or less are checked as before.
  Larger ones can get a slightly different copy-move result: on 413
  development photos over 12 MP, 53 copy-move scores changed, Trust fell
  by at most 0.09, and no result changed band.
- Error level analysis, segmented error level analysis and colour
  temperature no longer make a full-size decimal copy of the photo. On a
  48 MP photo they now need about 1.2 GB, 0.7 GB and 1.6 GB, down from
  about 2.5 GB, 2.9 GB and 3.5 GB. Their results are unchanged: on 300
  development files every field was identical. Noise analysis frees the
  colour image earlier, with results unchanged.
- With all of these changes, a whole Check of a 48 MP phone photo peaked at
  about 5.7 GB in testing, and every check finished.

Updates run in Rust:

- The update check and download now run in Rust, not in the web view,
  which no longer has updater permission. Each endpoint tried is listed
  in Network activity.
- The automatic check runs in Enhanced mode only, at most once a day,
  counted from the last automatic check that got an answer, and never
  installs. Every outcome, a skip included, is written to the app log.
  It used to keep its own once-a-day mark in the web view, which an
  earlier install on the same computer could leave behind, so the check
  at start was skipped with nothing logged. While the app stays open it
  asks again every six hours.

The analysis engine stops with the app:

- When Jura Trace is ended by SIGTERM or SIGINT (for example `pkill`, a
  logout, or Ctrl+C), it stops its analysis engine before exiting. The
  engine also watches the app's process and exits when it is gone, which
  covers a crash or SIGKILL. Before, the engine kept running on its own.

Reverse image search costs (#311):

- Each search is a paid Google API call. The app says so plainly and
  shows how many searches were made this month.

AI image check summaries (W48-17):

- The summary line now changes at the same score as the reading. A score
  between 0.25 and 0.35 used to show "Inconclusive" beside a low summary.
- Low summaries say "Few synthetic indicators", and the probe and CLIP
  summaries say the score is in the range seen for camera photos, instead
  of naming the picture real.

Signing time-stamps (#313):

- The time-stamp request goes to DigiCert over plain HTTP, and the
  time-stamp service is not on the C2PA trust list. Help says so in a
  note on the limits of time-stamps, and the result and the PDF read
  "Timestamp signature valid".

Camera make and model no longer unlock High Trust on their own (W48-17):

- A file needs a positive sign before it can be rated High Trust. One of
  those signs was a recognised camera make, a model and no serious
  metadata finding. Two fields typed with a common metadata tool met it,
  so an AI image could reach High Trust that way. The make and model now
  count only together with the exposure details a camera records with
  every photo: exposure time, aperture, ISO, focal length and capture
  time. Budget phones that never write a maker note keep this route.
- The metadata row turns green on the same rule.
- Metadata copied in full from a real photograph can still pass this
  check, as it can pass the maker note check. The help pages say so.

Practice images (W48-17):

- The camera photo in the practice pack is now called camera-photo.jpg
  (was authentic.jpg). Its notes and the pack's readme describe each
  result without approximate percentages, which move with the models.

Location and camera serial numbers in signed copies (W48-17):

- When a picture carries where it was taken or the camera's serial
  number, the signing panel offers to leave them out of the signed copy.
  The switch is off unless you turn it on, so the signed copy keeps every
  field by default, as before. The batch panel, the REST API
  (`remove_location=yes`) and `jura sign --remove-location` have the same
  choice.
- Left out: the GPS block, camera and lens serial numbers, the camera
  owner's name and the maker note, in EXIF and XMP. Values are overwritten
  in a temporary copy at the same length, so pixels, other metadata and
  any Content Credentials already in the file stay as they were. The
  original file is not changed. The credential records the removal as a
  `c2pa.edited.metadata` action.
- Not covered: place names in captions or keywords, the file name, and
  anything inside Content Credentials the file already had. PDFs are not
  signed, so they are not affected.

Method text (#312, #314):

- The Methodology page describes the B2 AI image check as the code runs
  it, and copy-move as RANSAC then DBSCAN. Stale accuracy figures are
  removed. Second-stage figures are marked as measured on training
  images, and the past retraining date is dropped.

History (#310):

- "Show more" reaches older activity, and the filters search the whole
  log, not only the page shown.

Provenance follow-ups (#307, #308):

- Follow-ups that do not move scores: PDF trust colours, the shared-copy
  note, `record=none` and the own-install certificate path. Help says
  what Jura Trace can and cannot do with eyeWitness material.

Wording (#306, #315 and the design pass):

- On-screen text no longer claims more than a check can show about
  whether a file is real. Signers that other C2PA tools do not recognise
  are described in plain words, not as a raw code.

Start-up fix:

- Jura Trace no longer crashes at start on a database touched by an
  rc.25-era test build. That build used schema version 8 for a different
  table, so the watermark register was never created and start-up
  stopped. The register is now created whenever it is missing.

The probe's hash in results:

- `provenance.modelHashes.univfdProbe` now gives the SHA-256 of the AI
  image probe that produced the score: `univfd_probe_b2.joblib` when it is
  installed, otherwise `univfd_probe.joblib`. It had kept naming the older
  file's hash after the B2 probe was added.

C2PA library (SR-34):

- Trace now uses c2pa-rs 0.92.5 (was 0.92.3). The patch releases move
  ed25519-dalek to 3.0, which clears RUSTSEC-2026-0620, and fix ZIP and
  Office signing, which Trace does not use. Validation results and the
  217-image golden set are unchanged
  (`docs/c2pa-conformance/sr-34-recheck-c2pa-0.92.md`).

Current C2PA trust lists:

- The C2PA trust lists are refreshed (fetched 1 December 2026, were
  22 April): 34 signing CAs (was 19) and 24 timestamp authorities (was 14),
  including Samsung, NETLOCK, TrustAsia, Castlabs and Encypher. Content
  Credentials from these signers no longer show as untrusted. The frozen
  Interim Trust List is unchanged.
- The credentials panel and the PDF report say when the trust list was
  fetched, and the API reports it as `provenance.trustListFetched`
  `[schema]`, additive.
- `scripts/refresh-trust-lists.sh` names every certificate added or
  removed, and a weekly check fails when upstream has changed.
- The credentials panel and the PDF say which list vouches for the signer:
  the C2PA trust list, or the older Interim Trust List, which closed in
  January 2026. Both are still trusted. New `c2paManifest.trustSource`
  field `[schema]`, additive. No validity result changes.

Checks that did not finish are reported:

- When a detector errors or times out, the result now names it in a new
  `failedDetectors` list, the API marks the response `degraded`, and the
  app and the PDF report say it was not checked. Until now a timed-out
  detector was left out silently: the score was computed without it and
  the response still said `degraded: false`. `[schema]`, additive.
- `degraded` follows one rule on every route. A non-image item in a batch
  is no longer reported as degraded just because ELA and the deepfake
  classifier were not run on it.
- The `jura` CLI prints a "not checked" line naming them. With
  `--require-complete` such a result now exits 8, as any degraded result
  does.

Verify reads Jura Trace watermarks (B1 phase 4b):

- In standard and deep mode, Verify reads a TrustMark-Q watermark on JPEG,
  PNG, TIFF, WebP and BMP images and matches it against the file's own
  Content Credentials and this computer's register of marked files. The
  result is a new `watermarkCheck` field with a `state` of `matched`,
  `notMatched`, `noMark` or `notRun` `[schema]`. A mark that matches
  neither is reported as `notMatched` without its ID. `detectorsRun`
  includes `watermark` when the reader ran. The check does not change the
  score, the verdict or `degraded`.
- **Changed:** `watermarkExtractResult` is replaced by `watermarkCheck` in
  the verification result `[schema]`. The old field was always `null` or
  carried the withdrawn DWT watermark, which was never shown.
- Exports carry only the outcome (`state` and `inManifest`): the case ZIP,
  the PDF and the verification record leave out the mark ID and the
  register's file name and dates, which stay on screen and in the API.
- **Removed:** the old DWT-DCT-SVD watermark extract, in the Analysis
  Engine (`/forensics/watermark/embed` and `/extract`) and the REST stub
  `POST /api/v1/protect/watermark/extract`, which was compiled out of
  release builds. The Analysis Engine reports the `watermark` capability
  when the TrustMark weights are installed.
- The Verify watermark row is built: each outcome in plain words, and for a
  match this file beside the register's thumbnail, so a copied watermark
  can be spotted.

A failed Content Credential caps the verdict:

- When a file's own Content Credentials fail validation, or leave part of
  the file outside their signature, the verdict is capped at Uncertain /
  Review (`uncertain`) whatever the other checks found, and the result says
  why. Until now such a file could still reach High Trust on its forensic
  scores. Two new `ceilingApplied` values, `credentialRejected` and
  `credentialPartlyUnsigned` `[schema]`. Files with no credentials, or with
  valid ones from a signer not on the trust list, are not affected.

Results say what they rest on:

- A name that contains an AI tool's name no longer makes a file read as
  AI-generated. Verify matched tool names anywhere in a Content Credential's
  list of actions, including the signer's own name, so a file signed by
  "Influx Press" was capped at 25 as if made with Flux. Names now match as
  whole words, and only where the credential names software or describes
  what was done.
- A valid Content Credential raises the score only when its signer is on a
  C2PA trust list. A self-signed credential, including Jura Trace's Local
  Signing, no longer adds 0.10: it does not say who signed.
- Under the headline, a line says what the verdict is based on: Content
  Credentials, or our statistical checks only.
- When a cap holds the score down, the result says which one and why, for
  example "Capped at 55 because this image is small". The result leads with
  the AI check's own finding, so two images held to the same score read
  differently. New `scoreCaps` field in the API `[schema]`, additive, also
  printed by the `jura` CLI and the PDF report. The cap values are
  unchanged.
- When the AI checks alone point to AI, the result says this is a
  statistical signal, not proof.
- "No Content Credentials attached" now explains that most images have
  none, real or AI-made, so their absence tells you nothing either way. In
  the app, the help page and the PDF.
- The credentials panel says what revocation check was made: c2pa-rs reads
  an OCSP response stored in the file, offline, and nothing is fetched in
  any mode. Shown as information, not a warning.
- The middle band is called "Uncertain" everywhere: the headline, the PDF
  report and the help. It was "Moderate Trust" in some places and
  "Uncertain" in others. The headline now always agrees with the badge; a
  result in the Uncertain band could say "Low Trust" above a "Review"
  badge.

Reverse image search (B3):

- Verify can search the web for other copies of an image, using Google
  Cloud Vision. You bring your own API key, saved in Settings. It is kept
  in your operating system's key store (Keychain, Credential Manager or
  Secret Service), never in the database or the log, and never shown
  again. Jura Trace ships no key. On Linux without a Secret Service, a key
  cannot be saved, and Settings says why.
- It runs in Enhanced network mode only. Each search asks first, and only
  then sends that one image to `vision.googleapis.com` under your Google
  account. Google's terms apply and Google may charge you.
- Results list the pages where Google found the image or similar ones,
  grouped as full, partial and similar matches, as text links. They show
  where else the image appears. They do not show whether it is real.
  No images from the results are loaded.
- Limits: JPEG, PNG, GIF, WebP, BMP, TIFF and ICO, up to 7 MB, 50 searches
  a day and a 2 second pause between searches. HEIC and AVIF files cannot
  be searched.
- Each search is written to the audit log by the image's SHA-256, with no
  file path, before the image is sent. If no connection to Google could be
  made, the search is not counted and a second entry says it was not sent.
  Saving and removing the key are logged too, without the key.
- Database schema v10 adds a daily search count.
- Not in the REST API or the `jura` command line in this release.

AI-made receipts and documents:

- The EXIF Software and XMP CreatorTool checks now also recognise OpenAI,
  GPT Image and Nano Banana, and XMP recognises ChatGPT. Before, only the
  Content Credentials check knew OpenAI.
- When AI detection is turned off because an image looks like a document,
  the banner and the result now say that a document made with an AI image
  tool, such as a made-up receipt, looks the same to this check. Before, the
  banner did not say what the missing AI result could not rule out.
- New help section, Receipts, Invoices and Other Documents, on How
  Analysis Works: what Jura Trace can and cannot show about a receipt.

PDF analysis, read only (B5):

- Verify reads PDF files in a new document mode, in single and bulk
  verify, the `jura` command line and the REST API. Jura Trace checks the
  file's structure and its recorded history (producer, creator and dates
  as the file states them, saves after the first, signature fields,
  redaction marks, a PDF/A declaration, embedded fonts) and reads its
  Content Credentials if it has any. The image checks do not run, and
  images inside the PDF are not examined.
- A PDF gets no score. Its band comes from its Content Credentials alone:
  credentials that declare AI generation, or that fail validation, give
  Low Trust; valid credentials from a signer on a C2PA trust list give
  Uncertain at most; anything else gives Inconclusive. A signer on no
  trust list adds nothing. `verdict.ceilingApplied` is the new value
  `documentMode` on every PDF `[schema]`, additive. The app, bulk results,
  the trust report, the CSV and the CLI show the band and no score.
- A PDF whose Producer or Creator field names an AI tool (OpenAI,
  ChatGPT, GPT Image, DALL-E, Midjourney, Stable Diffusion, Ideogram or
  Nano Banana) now counts as declaring AI use, as an XMP declaration
  already did, and gets Low Trust. The result lists the field as the file
  states it. Canva and Copilot are not on that list, because ordinary PDFs
  name them too.
- When Content Credentials cannot be read from a PDF, the result says so
  in a new `c2paReadError` field `[schema]`, additive, instead of
  reporting that the file has none.
- Signature fields in a PDF are listed, and the app says that Jura Trace
  has not checked the signature.
- The trust report has a "Document provenance" section for a PDF. The
  case ZIP's `methodology.txt` states the C2PA conformance listing only for
  JPEG, PNG, TIFF and WebP, and says it does not cover PDF.
- **Changed:** other documents (DOCX, ODT, EPUB, RTF, Office spreadsheets
  and presentations) are refused everywhere; the API answers
  `422 UnsupportedFormat`. PDFs over 200 MB are refused before they are
  opened.
- **Changed:** Jura Trace never signs or watermarks PDF files. Protect,
  `POST /api/v1/protect/sign` (`422 UnsupportedFormat`) and `jura sign`
  refuse them. The on-demand tools (NPR, shadow, splice) refuse anything
  that is not an image.
- **Changed:** a PDF with valid Content Credentials from a signer on no
  trust list now scores as one with none (0.50, was 0.82). The REST API
  and the command line scored PDFs before this release.

Screenshots and documents:

- On a screenshot or document the AI check is already left out of the
  score, because its models were trained on photographs. Its verdict now no
  longer lowers the band either (Paul, 1 December 2026). A screenshot that
  scores 70% or more was held at Uncertain when the AI check was
  inconclusive or said synthetic; it is now High Trust, unless another rule
  applies.

The help matches the code:

- The Methodology, Format Support and Glossary help pages now give the
  numbers the code uses: band boundaries at 70% and 40%, ELA weighted 1.0
  (not 2.0), every score cap including the low-resolution one, which
  detectors run in Standard and Deep, and that ELA runs on JPEG only. They
  no longer say the AI models are retrained regularly, that CLIP is an
  optional download, or that HEIC and AVIF can be signed. New glossary
  entries for the API key, `jura`, the REST API, network modes, the
  Verification Record, trust lists and revocation.
- A test reads the scoring constants from the code and fails when the
  Methodology page quotes different numbers.
- What This Does Not Prove, on the How Analysis Works page, now says Jura
  Trace does not say whether text was written by AI, and why: methods that
  run privately on your own computer wrongly flag human writing far too
  often or miss most text from current AI systems, worst for short,
  translated and non-English text. Format Support points to it. For a
  PDF, the Content Credentials are the text evidence Trace reads.

Invisible watermarks:

- The watermark is now on: Protect offers it file by file, and Verify shows
  the watermark row and its signal dot (B1 phase 5).
- Watermarks move to Adobe's TrustMark-Q, run by the Analysis Engine. Each
  marked file carries a random 61-bit number and nothing else: no name, no
  organisation. A new local watermark register links the number to the
  file, the hashes of the original and the marked copy and, once the copy
  is signed, a copy of its Content Credentials. The register stays on the
  computer.
- Mark first, then sign. A file that already has Content Credentials is
  not marked, because new pixels would remove them. Every marked copy is
  read back before it is kept.
- A JPEG stays a JPEG; other formats are saved as PNG. The copy keeps the
  original's orientation, colour profile, transparency and camera
  metadata. Images under 256 pixels on the shorter side are not marked.
- The old frequency-domain watermark code and its `blind_watermark`
  dependency are removed.
- Signing a marked copy writes the watermark into its Content Credentials:
  a `c2pa.soft-binding` assertion (`com.adobe.trustmark.Q`) and a
  `c2pa.watermarked` action. The copy is recognised by its exact bytes, so
  a marked copy that was edited since is signed without them. This also
  applies to `POST /api/v1/protect/sign`.
- The register keeps a small thumbnail of each marked copy (database
  schema 9), for comparing a match by eye. Deleting an asset keeps its
  register entry, so copies already shared can still be traced.
- Marking is chosen file by file: each panel asks you to confirm that the
  picture does not need to stay untraceable to you or to a source, and
  batch marking works on selected files only.
- After marking, the copy's PSNR against the original is measured. Under
  38 dB the copy is still kept, and Protect says the watermark changed the
  picture more than usual and asks you to compare the two before sharing.
- A picture more than twice as long as it is wide carries the mark only in
  its centred square, as in Adobe's reference. Protect now says so, and
  that cropping the centre away removes it.
- The watermark panel no longer lists screenshots among what the mark
  survived, until our own harsher screenshot test passes.
- The third-party notices now carry Adobe's TrustMark licence as
  published, the SHA-256 of the two weight files and the maintainer's
  confirmation that the weights are MIT. A test keeps Adobe's `bchecc.py`
  and the `trustmark` Python package out of the Analysis Engine.

Watched Locations is on (B4, BL-MON-001):

- The Monitor tab's Watched Locations section is back. Add the address of
  an image you have published; while Jura Trace is open it fetches that
  address hourly, daily or weekly (daily by default) and tells you if the
  image's Content Credentials have been removed or changed. It checks
  only the addresses on the list. It is not a web search.
- Alerts are in the app only: the address shows its status, and the
  Monitor menu item shows how many removed or changed credentials are
  waiting for review. There are no system notifications.
- Scheduled checks run only in Enhanced network mode. In Standard mode the
  section says they are off and keeps the list. Check now checks one
  address straight away, in either mode.
- The scheduler now runs on every install. A stripped manifest is reported as
  removed credentials even though the file bytes changed too. The first
  check is a baseline and raises no alert, and a failed check never
  becomes the baseline.
- Only image addresses are checked: when an address answers with a web
  page, the check is recorded as an error and the address shows "This
  address is a web page. Add the address of the image itself." Addresses
  must be http or https and public, and a label is up to 200 characters.
- Each check downloads at most 50 MB with the User-Agent
  `JuraTrace/<version> (Watched Locations)`, checks every redirect, and
  reads the file on this computer. Scheduled checks are not added to
  Verify history or the Activity record.
- A watermark in a watched image is shown only when it matches a picture
  marked on this computer or the picture's own Content Credentials, and
  never with its ID.
- New IPC commands `check_monitor_url_now` and `get_monitor_alert_counts`.
  Monitor events carry `errorMessage` on a failed check, saying why.

Saying how a file was made:

- Signing a file you created now asks how it was made: a camera or
  scanner, people using software, people with help from AI, or made by
  AI. Nothing is pre-selected. For the two AI answers you can pick a
  common tool or type any other. Until now every file was declared a
  camera capture, including scans and work made with AI.
- **API change:** `POST /api/v1/protect/sign` needs a `made_with` field
  (`capture`, `digital_creation`, `ai_assisted` or `ai_generated`), with
  an optional `model`. Without it the route refuses with `400`. `jura sign`
  takes the same answer as `--made-with` (and `--model`), and needs it.
- The AI training permission is written under its current label,
  `cawg.training-mining` (CAWG 1.1). The old `c2pa.training-mining` was
  removed from C2PA in version 2.0. Verify reads both.
- Verify shows how a file was made in the same plain words, with the AI
  tool the signer named, and says it is the signer's statement. A
  camera's own "digital capture" no longer turns the Content Credentials
  dot amber: only a statement involving AI does.
- A file signed with Jura Trace no longer reads "Captured with a digital
  camera by Jura Trace". Trace signs; it does not capture.

Signing in your own name:

- Settings, Signing Mode, has a new field for the organisation that
  signs. Saving it issues a new local signing certificate that names the
  organisation, so other tools show it as the signer. Until now every
  install's certificate named Jura Labs CIC, so a charity's signed photo
  read "via Jura Labs CIC". The old certificate and key are kept in
  `certs/retired`; files signed earlier keep their signer. Changing the
  name changes the certificate fingerprint.
- New installs sign as "Jura Trace Local Signing" until a name is set.
  Existing installs keep their certificate until someone sets a name.
- The Protect page shows the signer name other tools will see, read from
  the certificate.

Which files can be protected:

- The Protect drop zone now says which files it takes: JPEG, PNG, TIFF and WebP images can be signed and watermarked, BMP images can be watermarked but not signed, HEIC and AVIF images can be added for fingerprinting but not signed, and PDF files can be checked on the Check page, but not protected. A dropped PDF is refused with a button that opens it on the Check page. A dropped GIF, video, audio file or any other file is refused with a message too. Before, these files were added to the library with no Sign or Watermark button. They are no longer added to the library from Protect.
- HEIC and AVIF pictures now get fingerprints. Before, they joined the library but their fingerprints always failed, because the app's image reader does not open either format. The Analysis Engine now decodes them, one at a time, and the app makes the fingerprints from those pixels in the usual way, so they match a JPEG or PNG copy of the same picture. A picture added before the engine is running says "Fingerprinting waits for the Analysis Engine." and is fingerprinted once it is. Check also finds library matches for a HEIC or AVIF file it is given. A 12 MP HEIC takes about 0.4 seconds. The drop zone heading reads "Drop files here", because a dropped folder was never imported. The file picker now lists BMP. Help, Protecting your content, has a table of what each file type allows.
- **Change for REST API and CLI users:** `POST /api/v1/protect/sign` and `jura sign` now sign JPEG, PNG, TIFF and WebP images, the formats in Jura Trace's C2PA conformance listing, and nothing else. AVIF, HEIC, HEIF, MP4, QuickTime, WAV and MPEG audio, which they signed before, are now refused with `422 UnsupportedFormat` and "Jura Trace signs JPEG, PNG, TIFF and WebP images only." (`jura sign` exits 5). Reading Content Credentials is unchanged for every format.

A first run you can finish in one screen:

- First launch is one screen instead of a three-slide welcome and a
  two-step setup: what Jura Trace does, the choice to allow online features
  or stay offline, and a "Try a sample image" button.
- Four practice images ship with the app: an AI image with Content
  Credentials, a re-saved photo, a camera photo, and the same photo signed
  with Jura Trace. The button checks the AI image; each result explains
  what the image teaches and links to the others. Practice checks are kept
  in history but left out of the dashboard statistics.
- The setup wizard no longer reopens after every update.
- The Analysis Engine reminder no longer appears five seconds after launch
  while the engine is still starting. It appears only after a check ran
  without the engine, and goes away once a check reaches it.
- The "Hear when a new version is out" card on the Dashboard waits until
  you have checked a file of your own.

User group:

- Using Jura Trace in your organisation? Join the user group and tell us
  how you use it: <https://juralabs.org/jura-trace/users>.
- A "What's new" screen shows this invitation once, after updating to
  v1.3.0 or on first run of a new install, and the Help menu has a "Join
  the User Group…" item with the same link. Either one opens the page in your browser.

Ollama is dropped:

- Jura Trace no longer talks to Ollama, and nothing in it needs a language
  model. Claim checking, AI image descriptions and Read Text (all switched
  off since v1.0) are removed from the app, the analysis engine and the
  help pages, with the Ollama settings, model downloads and install
  buttons, the deployment profiles that only stored Ollama settings, and
  the Ollama port in the app's content security policy.
- The REST API: `POST /api/v1/claims/check` is gone (`404`; it returned
  `503` on every normal install), and the verification result no longer
  has `claimCheckResult` or `aiDescription`. Both were always `null`.
- The analysis engine's `/health` no longer reports `ollama`,
  `ollama_models` or the `rag` capability.

The update check:

- The update check now tells the update service which platform it is on
  and which version it is running. Up to v1.2.0 every install asked
  `juralabs.org/api/updates/latest.json`, one address for everyone, so the
  service could not tell a macOS install from a Linux one or v1.0.0 from
  v1.2.0. From v1.3.0 the app asks
  `juralabs.org/api/updates/<os>-<arch>-<install type>/<version>`, for
  example `linux-x86_64-deb/1.3.0` or `windows-x86_64-msi/1.3.0`. The
  variables are filled in by Tauri's updater from the build itself; the
  GitHub Releases `latest.json` stays as the fallback.
- What that request carries: operating system, processor architecture,
  install type (`app`, `msi`, `nsis`, `appimage` or `deb`) and the version
  you are running, in the web address, and nothing else. No identifier of
  the computer or the install, no header the service reads, no setting, no
  file. Trace still collects nothing from your device. The service counts
  requests per day, per platform and version, which is how many installs of
  each version are still in use, and nothing finer: two installs are
  indistinguishable, and one install checking twice is indistinguishable
  from two checking once.
- Why: that count is the only way to know whether people have moved off a
  release with a known fault, and which installer types are in use. Until
  now the answer was a single number across every version.
- A `.deb` install asks as `linux-x86_64-deb` and is offered the `.deb`; an
  AppImage asks as `linux-x86_64-appimage` and is offered the AppImage; a
  setup `.exe` install asks as `windows-x86_64-nsis` and is offered the
  MSI, as it was before. The update service (the Cloudflare worker in
  `infrastructure/cloudflare-worker-updater`) learns the
  `<os>-<arch>-<install type>` form in this change and must be deployed
  before the v1.3.0 tag is cut; until then a v1.3.0 install falls back to
  GitHub, uncounted. The `latest.json` route stays for every install up to
  v1.2.0.
- When you are already on the latest version the service answers
  204 No Content, and the app shows up to date. In Standard network mode
  nothing changes: the automatic check stays off.


Content Credentials (BL-C2PA-004):

- A Content Credential whose data hash leaves part of the image out of
  the hash is no longer read as valid. In "How to Hack Time, With C2PA"
  (2 October 2026), David Buchanan showed a signed photo whose hash
  exclusion covers the whole file, so the signature covers no pixels.
  c2pa-rs already rejects that layout. It still passes a manifest that
  excludes its own location exactly plus a second range over the pixels,
  even after those pixels change, reporting only the informational
  `assertion.dataHash.additionalExclusionsPresent`. Trace now measures
  the excluded bytes against the manifest store itself. When the gap is
  more than container overhead (64 bytes plus 1 per KiB of manifest;
  every legitimate file measured excludes 4 to 12), the result's
  `c2paValid` is false, the trust score gets no provenance bonus, and the
  validation summary says part of the image is not covered by the
  signature. The manifest's own `isValid` and validation codes are
  reported exactly as c2pa-rs gives them.
- The validation summary no longer says "Data integrity confirmed: file
  has not been modified" when c2pa-rs reports a data hash failure next to
  a data hash pass, as it does for Buchanan's file. A failure always wins.
- `[schema]` A manifest in a verification result has a new optional
  `unsignedBytes`: the bytes its data hash leaves unsigned beyond the
  manifest store, present only when that is more than container overhead.

C2PA library (BL-C2PA-003, SR-34):

- Trace now uses c2pa-rs 0.92.3 (was 0.91.3). 0.92 removes every API
  deprecated in 0.91; Trace called none of them.
- c2pa-rs now checks a time-stamp only against time-stamping trust
  anchors. Trace passed its trust lists as one set of signer anchors, so
  on 0.92 every time-stamp would have read `timeStamp.untrusted`, and a
  photo from a Google Pixel, whose signing certificate is short-lived and
  has usually expired, would have read as invalid. Trace now also passes
  the C2PA time-stamping list and the interim trust list's anchors as
  time-stamping anchors. Validation results on the C2PA test vectors, the
  conformance evidence files and the sample images are unchanged, apart
  from three changes c2pa-rs made on purpose (see
  `docs/c2pa-conformance/sr-34-recheck-c2pa-0.92.md`).
- Published mode still writes `c2pa.opened` then `c2pa.published` in one
  actions assertion. Trace's actions assertion is now marked as one Trace
  makes itself, so it is listed among the claim's created assertions
  rather than its gathered ones.
- A CAWG identity assertion (who the signer says they are) no longer makes
  a Content Credential read as invalid. Jura Trace holds no list of trusted
  identity issuers, so it cannot check the identity, and c2pa-rs keeps
  identity results out of the manifest's own validity. Trace now does the
  same. The validation summary, on screen and in the PDF report, says
  "Named identity not checked" instead of counting the identity as a
  failure. If the identity assertion fails its own check, for example its
  signature does not match, the summary says so.
- `[schema]` A manifest in a verification result has a new optional
  `cawgIdentity` (`status`: `notChecked` or `failed`, `assertionCount`,
  `codes`), present only when the manifest carries a CAWG identity
  assertion. See `docs/API_WRAPPER.md`.

The local API refuses requests for other host names:

- The REST API answers only requests addressed to `localhost`,
  `127.0.0.1` or `[::1]`. Anything else gets `403` with the code
  `HostNotAllowed`, the routes that need no key included. This closes DNS
  rebinding, where a web page makes its own name point at your computer and
  then reads the API's open routes, such as health and the API description.
  The API still listens on this computer only.

The local API refuses requests from web pages, and can be used without a key
(W48-17):

- **Change for API users:** a request that carries an `Origin` header, or a
  `Sec-Fetch-Site` other than `none` or `same-origin`, now gets `403`
  (`OriginNotAllowed` or `CrossSiteRequest`), with a key or without. A web
  page could send a file upload to the API before, because a form post
  needs no CORS preflight. Browser-based clients are now refused, including
  pages on `localhost:1420` that the old CORS list named. The Swagger UI the
  API serves still works. To allow a browser client, name its origin with
  `jura-trace-api --allow-origin <origin>` or `JURA_API_ALLOW_ORIGINS`; it
  still needs a key. The `jura` CLI, curl, Python and other programs send no
  `Origin` and are not affected.
- New setting, off by default: Settings, API keys, **Let programs on this
  computer use the API without a key**. For the headless server,
  `jura-trace-api serve --no-key-local` (or `JURA_API_NO_KEY_LOCAL=1`), which
  it announces on stderr at start-up. When on, `POST /api/v1/verify` and
  `/api/v1/verify/batch` take a request with no key if it sends an
  `X-Jura-Client` header. Such checks are not saved to History. Checking a
  URL, signing, fingerprints, keys and stats still need a key. Any program
  or other user account on the computer can use it, and the Settings switch
  says so.
- `[schema]` `GET /api/v1/health` and `GET /api/v1/ready` have a new field,
  `keylessLocal`. New error codes: `OriginNotAllowed`, `CrossSiteRequest`,
  `ClientHeaderRequired`, `KeyRequired`. `jura-trace-api serve` now works
  as another way to start the server.
- The `jura` CLI, with no key, asks the server whether keyless checks are on
  and, if so, checks files without a key. It sends `X-Jura-Client` on every
  request.

The headless server:

- Starting `jura-trace-api` no longer ends the analysis engine of another
  `jura-trace-api` that is already running. At start-up the server ends
  analysis engines left over from earlier runs, and until now it picked
  them by name alone, so a second server ended the first one's engine
  mid-run. The first server carried on with degraded results; the only
  sign was `degraded: true`. On 5 October 2026 this cost a test run its
  CLIP results on 63 of 217 images. Now only an engine with no running
  Jura Trace app or server above it is ended. The desktop app was already
  protected, by a check on port 8300, which this replaces.

Downloads:

- Each file the release workflow builds now carries a signed build
  provenance attestation, which you check with
  `gh attestation verify <file> -R Jura-Labs/jura-trace-dev`, and each
  release carries a software bill of materials in CycloneDX JSON for the
  Rust app, the Python sidecar and the interface, listed in
  `SHA256SUMS.txt` with the installers. Windows and Linux files are always
  attested; macOS files only when the workflow built them, not when they
  were built locally and attached by hand. See `SECURITY.md`, "Verifying a
  download".

Documentation:

- Published model cards for the two detection models,
  [`docs/model-cards/v10onnx.md`](docs/model-cards/v10onnx.md) and
  [`docs/model-cards/gbm-v4.md`](docs/model-cards/gbm-v4.md). Every figure
  names its source file. They state that the UnivFD test split shares source
  images with its training set, that GBM v4's false positive figures were
  probably measured on its training images, and that no fairness evaluation
  by skin tone or device exists for either model.
- The in-app Model Cards page and the user guides now give the shipped
  models' figures. The guides quoted the previous probe, v9 (AUC 0.9933,
  false positives 4.12%, recall 95.70%); the shipped v10onnx figures are
  0.9929, 3.87% and 95.77%. On the Model Cards page: the GBM file size is
  474 KB, not about 1.2 MB; its feature list now matches the 80 features the
  model uses; its false positive and recall figures say they were measured
  on its training images; the threshold row shows the app's thresholds
  (0.58 and 0.25), not 0.49; the April demographic check is labelled as run
  on v9; and the device-category rates are labelled as GBM v4 alone on its
  training images (26 of 295 and 13 of 126), not "both classifiers, n>500".
  The verify guide's verdict thresholds were 0.65 and 0.30; the code uses
  0.58 and 0.25. The UnivFD result summary now quotes AUC 0.9929.

Known limitations:

- Certificate revocation is not checked. Jura Trace does not contact
  certificate authorities, so a signing certificate withdrawn after it was
  issued still shows as valid.
- The AI checks are statistical. They can be wrong in both directions,
  and the shipped models are the v1.0.0 models.
- Video and audio files get a Content Credentials check only, with no
  forensic or AI analysis.
- PDF signatures are not checked. Signature fields are listed, but
  Jura Trace does not check the signature.
- Images inside a PDF are not examined.
- A PDF with more than one set of Content Credentials cannot be read. The
  result says the credentials could not be read.
- PDFs over 200 MB are refused.
- The C2PA conformance listing covers JPEG, PNG, TIFF and WebP. It does not
  cover PDF.
- Files signed in Published mode between 22 May 2026 and v1.2.0 show as
  not valid (`assertion.action.malformed`) and need re-signing. Carried
  from v1.2.0.
- On macOS, an installation kept off the startup disk still cannot update
  itself. Move Jura Trace to the Applications folder on the startup disk.
  Carried from v1.2.0.

## 20 October 2026: v1.2.0, Verification Record

Updating to v1.2.0:

- From v1.1.0, the update installs and Jura Trace restarts by itself.
- On macOS, from v1.0.0: the update installs, but the app does not restart
  by itself, because the update runs v1.0.0's code. Quit Jura Trace and
  open it again.

Verification Record:

- New **Verification Record** export on the verify page: a signed,
  tamper-evident record of the checks that were run on a file, saved as a
  ZIP. Someone else can confirm it has not been altered with OpenSSL, without
  Jura Trace. It is signed in Sovereign mode, with a key made on your
  computer, so it shows the record is unchanged and does not prove who made
  it or when. It does not determine, certify, or guarantee compliance with
  anything. See `docs/VERIFICATION_RECORD.md`.

Release news:

- An optional way to hear when a new version is out: a one-time card on
  the Dashboard and a permanent row in Settings, About. Either opens the
  sign-up page on juralabs.org in your browser. The app never collects,
  stores or sends an email address. "No thanks" hides the card for good.

Command-line client:

- New `jura` CLI: `jura verify` (files or `--url`), `jura version` and
  `jura auth` (`set-key`, `show-key`, `status`, `clear-key`), with the
  exit-code contract in `docs/API_WRAPPER.md`. `--fail-on` exits 20 on a
  band and 8 on an inconclusive one; `--require-complete` exits 8 on a
  degraded result; `--wait-ready` waits for the analysis engine.
- Every installer now includes `jura` and `jura-trace-api` (the analysis
  server without the window) beside the app. See `docs/CLI_QUICKSTART.md`.
- `jura sign` adds Content Credentials from the command line.
- `jura verify --format ndjson`: one line per file with its own exit code.
- `jura-trace-api --ephemeral`: a session whose database is deleted when it
  stops.
- A Linux server tarball (`JuraTrace-<version>-Linux-x86_64-server.tar.gz`)
  with `jura-trace-api`, `jura`, the analysis engine and models, for
  servers without a desktop.
- `[schema]` `POST /api/v1/protect/sign` takes an optional `timestamp`
  field (`yes`/`no`) that answers the Standard-mode timestamp question for
  one request when nobody has.

Installers:

- Linux: a `.deb` install now updates itself. Until now the update
  service offered it the AppImage, which it refused to install, so a
  `.deb` install never updated. It is now offered the `.deb`, and asks for
  your password to install it, as any system package does. This reaches
  existing v1.0.0 and v1.1.0 `.deb` installs without a reinstall.
- Windows: the app is ready much sooner after launch. On GitHub's Windows
  machines the analysis engine went from 39 seconds to 7.1 on first launch
  and from 28 seconds to 3.7 after that. Those machines run without virus
  scanning, so a normal PC will be slower than these figures. The engine is
  no longer unpacked again on every launch, and the readiness check no
  longer waits about two seconds for Ollama when Ollama is not running.
- The log file now records information as well as errors, with millisecond
  timestamps. That means it includes the paths of local images you verify
  and the URLs you verify, with query strings removed. It stays on your
  computer. Setting `RUST_LOG` still overrides the level.
- Windows: the app's own executables are now signed. In v1.1.0 the
  installers were signed and the sidecar was signed, but `jura-trace.exe`
  inside them was not, which Smart App Control can block.
- `gen-detectors`, a build tool, is no longer installed.
- Smaller downloads on every platform: the CLIP text encoder (243 MiB) is
  no longer shipped. It only ever encoded five fixed prompts, whose
  embeddings now ship precomputed (10 KB). This change leaves verdicts and
  scores unchanged: the CLIP verdict does not use these embeddings, a
  217-image golden set gives identical results with and without the
  encoder, and each platform's build checks the shipped embeddings against
  a fresh encoding. That check allows a difference of 1e-6, because the
  encoder's output varies by about 3e-7 between processors.
- macOS: the analysis engine is built from the same pinned dependency list
  as Windows and Linux, not from the build machine's Python. The macOS app
  loses about 258 MiB of libraries nothing used (pyarrow, chromadb,
  sentence-transformers), and its onnxruntime moves from 1.23.2 to the
  pinned 1.24.4. On macOS only, the AI-detection score can differ slightly
  from v1.1.0 as a result: on the 217-image golden set it moved on 68
  images (median 0.003, largest 0.056) and one verdict changed, from
  Uncertain to Low Trust.
- Screenshots and documents: AI-detection scores are now left out of the
  trust score, as intended since April and never in effect until now. A
  parsing fault meant every image was scored as a photograph. Verdicts
  change on screenshots and documents only: on the 217-image golden set,
  18 authentic screenshots move from Low Trust to Uncertain and 4 more
  change score within Uncertain; no photograph changes. The verification
  page shows the notice explaining why, and `[schema]`
  `contentTypeResult` is now filled in, where it was always `null`.
- The analysis engine's numerical libraries are updated: numpy 2.5.4,
  scipy 1.18.1, OpenCV 5.0 and pillow-avif-plugin 1.6.0. Scores and
  verdicts are unchanged on the 84-image drift set
  (`docs/calibration/numerical-stack-drift-oct2026.md`). One detector
  changes: GAN fingerprint analysis now runs on AVIF images, where it
  reported an error before.

In the app:

- The note that Jura Trace gives a second opinion, not a verdict, now sits
  in the verdict card under every result and cannot be dismissed. It was a
  first-run card above the upload area.
- Signing in Standard network mode asks once whether to add a trusted
  timestamp, which sends a hash of the signature to a timestamp service.
  Until v1.2.0 it always did, while Settings said Standard mode made no
  outbound connections. Settings, Network Access changes the answer or
  makes the app ask again.
- Settings, API Keys is shown in every edition, and its keys now work. A
  key made there could never authenticate, because it was hashed with its
  `jt_` prefix and the server checks it without one. Help explains keys,
  where `jura` and `jura-trace-api` are installed, and a first
  verification.
- The UnivFD model card shows the figures of the model that ships (AUC
  0.9929, false positives 3.87%, recall 95.77%). It showed the previous
  model's.
- The Content Credentials panel no longer shows "Tool: [object Object]"
  where a manifest records its software agent as a structured value. This
  was a known limitation of v1.1.0.
- An installation kept off the startup disk still cannot update itself, a
  known limitation of v1.1.0, but the app now says so: move Jura Trace to
  the Applications folder on the startup disk and try again. The current
  version is left unchanged.
- Each release now carries the model-card metadata files the help pages
  link to.

Content Credentials (C2PA):

- Signing in **Published** mode now writes a manifest that meets the C2PA
  2.x rule that the first action is `c2pa.created` or `c2pa.opened`. It
  records `c2pa.opened`, pointing at the file being published, then
  `c2pa.published`. Since 22 May 2026 Published mode wrote
  `c2pa.published` alone. **Files signed that way now show as not valid**,
  in Jura Trace and in other validators that apply the rule, with
  `assertion.action.malformed`. Re-signing such a file in Published mode
  gives it a valid manifest that keeps the earlier one as its parent.
  Created mode is unchanged.
- The C2PA library moves from c2pa-rs 0.90 to 0.91.3, which brings
  hardening against malformed files (path traversal in manifest references,
  integer underflow in TIFF, BMFF, XMP and ID3 parsing), and the `zip`
  security fixes in RUSTSEC-2026-0367, -0368 and -0369. It now checks every
  manifest after signing it, which is what found the Published-mode fault.
- Content Credentials results can include `signingCredential.ocsp.skipped`
  as information. Jura Trace does not contact certificate authorities to
  check for revocation, and the result now says so. A revocation response
  embedded in a file is now only reported (`signingCredential.ocsp.notRevoked`)
  when its responder chains to a trusted root; OpenAI's, for example, no
  longer is. Whether credentials are valid is unchanged on every C2PA test
  file in `docs/c2pa-conformance/test-vectors`, and verdicts and scores are
  unchanged on the 217-image golden set.
- Building from source needs Rust 1.96 (was 1.90).

Local REST API (`docs/API_WRAPPER.md`):

- `[schema]` Every verification result has a new `verdict` object: `band`
  (`trusted`, `uncertain`, `untrusted`, `inconclusive`), `score`,
  `ceilingApplied` and `bandBoundaries`. It is the band the app shows, now
  computed once in the backend. Additive.
- `[schema]` New endpoint `GET /api/v1/ready`: the analysis engine's state
  (`starting`, `ready`, `absent`, `failed`) without a call to it. No key.
- `[schema]` Error codes. A missing multipart field is `MissingField` and an
  empty upload is `EmptyFile`, where both were `BadRequest`. An oversized
  body is `413 PayloadTooLarge` with a JSON body, where it had none. New:
  `InvalidParameter`, `UnsupportedParameter`. HTTP statuses are unchanged.
- `[schema]` `POST /api/v1/verify` and `/verify/batch` refuse content the
  pipeline does not analyse with `422 UnsupportedFormat` (per item in a
  batch). They used to answer `200` with a score no detector stood behind.
- `mode` is read from the query string on the three verify routes. It was
  ignored there. Query and body must agree if both are sent.
- An unknown or wrong-case `mode` (`Deep`, `fast2`) is refused with
  `400 InvalidParameter`. It ran `standard` without saying so.
- `mime_type` and `concurrency` as query parameters are refused with `400`.
  They were ignored.
- `[schema]` The two watermark routes, which could only answer `503`, are
  no longer served or listed in the OpenAPI document.
- Trust band: valid Content Credentials that declare a camera capture
  (`digitalCapture` or `computationalCapture`) now count as positive
  evidence of authenticity, as credentials declaring no source type
  already did. A high-scoring image
  with such credentials reads "High Trust", where it was capped at
  "Moderate Trust".
- URL verification, in the app and on `POST /api/v1/verify/url`, refuses a
  URL whose host is, or resolves to, this machine or a private address. The
  old check compared text, so it missed every IPv6 form (`[::1]`) and never
  looked a hostname up.
- The PDF report and case export print the same trust band as the screen.
  They banded the raw score, so a capped result read "High Trust" on paper
  and "Moderate Trust" in the app.

## 11 September 2026: v1.1.0, auto-update works

Jura Trace v1.0.0 was published in June 2026, and until now no update has
ever reached anyone who installed it. The update path looked as though it
worked and did not. The manifest the app fetched carried a link where a
signature belonged, Windows update packages were signed before they were
countersigned and so failed verification, Linux was dropped from the
manifest without any error, and nothing inside the app ever asked whether an
update existed. This release repairs that path, proves it against a real
v1.0.0 installation, and carries the security and dependency work that had
been waiting on the main branch since June.

The forensic detectors and the models behind them are unchanged from
v1.0.0. Content Credentials verification is stricter in one respect, which
is described under Security and dependencies below.

### Action for anyone already running v1.0.0

**When the update finishes installing, quit Jura Trace and open it again.**
Your copy will download and install v1.1.0 correctly, but v1.0.0's own code
does not restart the app afterwards, so the button stays on "Installing,
restarting shortly..." with nothing happening behind it. The new version is
already on disk at that point, and reopening the app is the only step left.
From v1.1.0 onwards the app restarts itself, so this is the last release
that asks for it.

If the update fails rather than stalls, download the installer again from
juralabs.org/downloads/ and install it over the existing copy. Your
settings and your saved work are kept.

### Auto-update

- Jura Trace checks for a new version when it starts, at most once a day.
  It does not download or install anything on its own: it tells you a
  version is available and waits for you. In Standard network mode, which
  keeps the app entirely offline, no check is made at all.
- Check for Updates in the menu used to begin an install immediately, with
  the progress reported into nothing. It now opens Settings, where the
  check runs with its status visible.
- The update manifest carries the signature itself, for each platform,
  rather than a link pointing at one. No update could pass signature
  verification before this.
- Windows update packages are signed after Azure Trusted Signing has
  countersigned the installer rather than before, so the signature covers
  the bytes that are actually shipped. Every Windows automatic update since
  May 2026 failed verification for this reason.
- A manifest that is missing a platform, or that carries something other
  than a signature in the signature field, now stops the release rather
  than being published. A missing platform used to tell everyone on it that
  they were up to date, indefinitely and with no error anywhere. That is
  how Linux received nothing for eleven weeks.
- The fallback update address that the app has always declared, on the
  GitHub release itself, now exists. It previously returned 404.
- Once an update has installed, the app restarts itself. If the restart
  fails, it says so and tells you to quit and reopen, rather than showing a
  spinner that never ends.
- Update checks are counted at the server as a daily total per route. No
  address, no request header, no identifier and nothing from your device is
  recorded, and one installation cannot be told apart from another. The
  count answers whether anyone is running the software, and nothing finer.

### Linux

- The AppImage is built and published again, alongside the .deb. It had
  been listed on the release page since June without ever having been
  built, so the link returned 404 for every Linux visitor who took it.
- The release page is now built from what was actually uploaded, and a
  check before publication fails the release if any file it links is
  missing.
- Linux automatic updates need a release containing an AppImage to update
  from, so v1.1.0 is the starting point rather than the first update. The
  first Linux update that can be taken automatically is v1.1.0 to the
  release after it.

### Security and dependencies

- Every advisory that was reachable in the shipped v1.0.0 binary is
  resolved. `cargo audit` and `pip-audit` both report no known
  vulnerabilities on this release. Among the packages moved: openssl,
  Pillow to 12.3.0, lopdf to 0.42, pillow-heif, quick-xml, Tauri, and the
  c2pa crate to 0.90.
- One advisory is accepted rather than fixed, and the reasons are recorded
  in the repository at `src-tauri/.cargo/audit.toml`. It concerns the `rsa`
  crate, which every current release of c2pa depends on and for which no
  fixed version exists.
- Content Credentials verification runs on c2pa 0.90. That version enforces
  a C2PA 2.x rule the previous one did not, that a recorded creation action
  must state the type of its source, so a small number of older manifests
  that used to validate will now report a malformed action. The C2PA
  conformance test vectors were run on both versions, and two internal test
  fixtures signed in April 2026 by a pre-audit build were regenerated. The
  conformance evidence bundle submitted for the Validator listing is
  unchanged.
- Files dragged onto the Verify page are now limited to the formats the
  file picker accepts. Dropping a PDF used to run the full analysis
  pipeline through a route the help page said did not exist, and reached a
  PDF parser with a known crash on deeply nested documents.
- If the saved network-mode setting cannot be read or understood, Jura
  Trace falls back to Standard, which makes no network calls, rather than
  to Enhanced. A damaged settings file could previously reverse a
  deliberate choice to stay offline without saying anything, and the app
  now tells you when the setting is unreadable.

### What the product says about itself

- The exported PDF report no longer states that certificate revocation was
  checked. It now records two things separately: which provenance checks
  were performed (the signing certificate chain is validated against the
  C2PA trust list held on the device, and revocation status is not checked)
  and which network mode was selected at the time. Every report exported in
  Enhanced mode since April asserted a check that does not run.
- Enhanced mode is described by what it actually controls, the optional
  historical weather lookup and the Watched Locations scheduler. It does
  not change how Content Credentials are verified. The banner that asked
  users to enable Enhanced mode for revocation checking is gone, and the
  Standard mode description no longer implies that the other mode performs
  them.

### Source and licence

- The source is published at github.com/Jura-Labs/jura-trace-dev, and the
  Open Source page inside the app links there. The Codeberg mirror is
  retired. Only a release can change that link inside copies that are
  already installed, which is why it is in this one.
- LICENSE now holds the AGPL-3.0 text and nothing else, so licence
  detectors recognise the project as AGPL instead of reporting no licence
  at all. The copyright notice and the AI
  training statement move to NOTICE, unchanged in substance. The request
  that this code is not used as training data without written permission
  stands, and is now stated as a request rather than as a term added to the
  licence.

### Testing and release process

- The test suite runs on every push to the main branch, not only on pull
  requests. It had not run since April.
- The end-to-end browser tests, which previously ran in no workflow at all,
  now run in continuous integration.
- The weekly supply-chain scan produces a report again, and fails when it
  produces none. An invalid option had left it scanning nothing since July.
- A new workflow installs the built Windows and Linux packages on a clean
  machine, launches them, and confirms the installed product asks the
  update service for a manifest. Until now nothing tested the installed
  product, only the source it was built from.
- Every GitHub Action used by the build is pinned to a specific commit, and
  the build fails if one is not.
- Dependency update pull requests are no longer capped at five per
  ecosystem, a cap that had been hiding newly published advisories.

### Known limitations

- **An installation kept off the startup disk cannot update itself.** On
  macOS, a copy of Jura Trace on an external drive, a second volume or a
  network share reports "Cross-device link (os error 18)" and the update
  stops there. Move the app to the Applications folder on the startup disk,
  or install the new version by hand.
- **The first Linux automatic update is the one after this release**, for
  the reason given under Linux above.
- **The Content Credentials panel can show "Tool: [object Object]"** where
  a manifest records its software agent as a structured value rather than
  as plain text. The manifests most likely to do this are those written by
  other conformant C2PA tools. Only that line of the display is affected,
  not the verification behind it.
- **The documentation page for the local REST API loads its interface from
  a third-party CDN.** Your files and everything Jura Trace does with them
  stay on your device. This one developer-facing page, opened in a browser
  against localhost, is the exception, and the assets are being brought
  into the app.
- The Verification Record Export, and read-only Content Credentials for PDF
  documents, are not in this release.

### Platforms

- **macOS**: Apple Silicon, macOS 13.0 or later. Signed with an Apple
  Developer ID certificate and notarised by Apple.
- **Windows**: 64-bit. MSI and NSIS installers, both signed with Azure
  Trusted Signing.
- **Linux**: x86_64. A .deb package and an AppImage, both self-signed from
  the AGPL source build.

## 18 June 2026: v1.0.0, first public release

First public release of Jura Trace for macOS (Apple silicon), Windows and
Linux. It reads and validates Content Credentials (C2PA 2.2), runs local
forensic and AI-image checks, and signs files with Content Credentials.

Development notes from the release candidates before v1.0.0 are in the git
history, not in this file.
