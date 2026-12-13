
# Model card: B2 AI image probe

In plain words: the B2 probe is the part of Jura Trace that compares a picture with what AI-generated pictures tend to look like, and gives one reading. That reading is one part of the evidence. It never decides alone, and you decide what to do with the findings. The rest of this page is for readers who want the technical detail and the test results.

Documentation version 1.0, 12 December 2026. Describes the probe shipped in Jura Trace v1.3.0. It replaces the v10onnx probe described in [the v10onnx card](https://github.com/Jura-Labs/jura-trace-dev/blob/main/docs/model-cards/v10onnx.md). The other detection model, [GBM v4](https://github.com/Jura-Labs/jura-trace-dev/blob/main/docs/model-cards/gbm-v4.md), is the same file.

Copyright © 2025-2026 Paul Griffiths. Published by Jura Labs CIC with the copyright holder's permission. Jura Trace, this probe and the content gate are released under AGPL-3.0-or-later. The probe was trained partly on non-commercial and research-only data (section 5).

The card follows NIST's public-facing AI documentation zero draft (July 2026) and NIST AI 300-1 initial public draft, Table 2. It is not an attestation of conformity to that draft. For how the checks fit together and why they are built this way, read [How Jura Trace approaches detection](/jura-trace/how-trace-approaches-detection).

## 1. Identifying descriptors

| Field | Value |
|---|---|
| Name | B2 AI image probe |
| Version identifier in results | `b2-probe-clip-pecore-commfor-2026-12` |
| Shipped files | `univfd_probe_b2.joblib` (probe), `pe-core-b16-224-features-fp16.onnx` and `commfor-vits16-384-features-fp16.onnx` (encoders). The CLIP encoder is shared with v10onnx |
| SHA-256 of the probe | `de7c39875aa14ad5da58f89fc3719cdd6eca92469783c2408c0a84b2a643186a` |
| SHA-256 of the encoders | in `scripts/b2-model-sha256.manifest` in the source repository |
| Trained | 3 December 2026 |
| Developer | Jura Labs CIC |
| Publisher and licence | Copyright © 2025-2026 Paul Griffiths. Published by Jura Labs CIC with the copyright holder's permission. AGPL-3.0-or-later |
| Point of contact | feedback@juralabs.org |
| Lineage | v10onnx (11 May 2026), then B2 |

## 2. Intended use

One score from 0 to 1 for how closely a still image resembles AI-generated images. It is one input to the result, never a ruling on its own. People read it next to the Content Credentials result and the other checks, and make the decision themselves.

It is blended with GBM v4 and a heuristic score: 0.50 probe, 0.30 GBM v4, 0.20 heuristic, then the probe floor. From v1.3.0, when the AI image probe is very sure (0.90 or more) about a small file (2.5 megapixels or less) with no camera metadata and no colour profile, the blended AI score is raised to at least 0.67. The floor is applied before the camera-metadata caps, which still apply afterwards. It only raises scores, so it cannot put an AI image at High Trust. Larger files, files with a colour profile and probe scores under 0.90 are blended as before. The blended AI score reads as synthetic above 0.66 and as "Looks like a camera photo" below 0.25. The probe's own reading, shown on its row, uses its own lines. The bands of the combined signal score are unchanged (70 and 40).

The floor was added because a confident probe on small re-saved JPEGs could be held under the line by the older checks. The sealed run scored the whole app, so it does not separate the floor's effect from the effect of the other changes. The rule and the line were chosen on development data, and the sealed run is their test on independent images (section 6).

**Learned content gate (new in v1.3.0).** A second small model, `content_gate.joblib` (SHA-256 `b9d26881a69fa6ef6dd8dc96fbabb669c5db2acfe7b1c952709a7345fe140989`), reads the same CLIP embedding. When the existing checks call an image a photograph and it has no camera EXIF, the gate can route it to "document" (scans) or "screenshot". The AI checks are then set aside for that image, as they already were for screenshots, and the app says so.

**Screen sizes (changed in v1.3.0).** Before v1.3.0, a photograph with no camera EXIF at a listed screen size (for example 1920x1080) was routed as a screenshot on its size alone, and its AI check was set aside. Shared and resized copies often land on these sizes. A listed size now counts only with a sign in the pixels (fewer than 5,000 colours, or strong straight-edged interface lines) or a screenshot-tool tag. Screenshots and scans have not yet been measured on new test images.

**Out of scope.** Video, audio and text. Deciding whether a document is genuine: a document made with an AI image tool looks the same to this check. Images edited by hand rather than generated.

## 3. Usage rights

Copyright © 2025-2026 Paul Griffiths. Published by Jura Labs CIC with the copyright holder's permission. The probe, the content gate and the rest of Jura Trace are released under AGPL-3.0-or-later. The probe weights are released under that licence. The training images and the training scripts aren't published. [CHECK: no claims row says this yet; see the notes.] They were trained partly on non-commercial and research-only data (section 5). The two encoders are third-party, used unchanged except for conversion (full notices in `THIRD-PARTY-LICENSES.txt`):

| Encoder | Licence | Source |
|---|---|---|
| CLIP ViT-B/32 (OpenCLIP, LAION-2B) | MIT | as in v10onnx |
| PE-Core-B16-224, image tower (Meta) | Apache-2.0 | timm/vit_pe_core_base_patch16_224.fb, revision 0f9fb1ee |
| Community Forensics ViT-S/16-384 (Park and Owens, University of Michigan) | MIT, fine-tuned from an Apache-2.0 timm model | OwensLab/commfor-model-384, revision 6076002bf0 |

Residual risk, stated: the encoders were trained by their authors on large image sets that include web-scraped pairs (CLIP, PE-Core) and real photographs under non-commercial terms (Community Forensics: LAION, ImageNet, CelebA, FFHQ). None of those images ship with Jura Trace.

## 4. Design

Each image is encoded three times and the features joined into one vector of 1,664 numbers: CLIP (512, bicubic resize to 224), PE-Core (768, bicubic to 224) and Community Forensics (384, bilinear to 440 then a 384 centre crop). A StandardScaler and a logistic regression (C = 0.0005) turn the vector into the score. The encoders run as fp16 ONNX on onnxruntime, on your own computer. Jura Trace doesn't send the image anywhere for this check.

Precision: fp16 was checked against the training features on 325 images (JPEG, PNG, WebP, HEIC, TIFF): cosine similarity at least 0.9998 for every encoder, largest probe difference 0.004, no image crossing 0.60. int8 was rejected (probe differences up to 0.27).

**Other checks the result draws on.** The AI score is blended with GBM v4, a classifier on 80 forensic features, and a set of image heuristics. The forensic checks include error level analysis (ELA), noise, copy-move and JPEG ghost checks, which look for areas of a picture that differ from the rest. Some of them work only on JPEG files. These are described on [What Jura Trace checks, and how well it works](/jura-trace/how-trace-approaches-detection) in plain words.

Cost: about 219 MB more on disk (about 212 MB more in a compressed installer). Added time per image for the two encoders, median of 30 runs, 4 threads, 4 December 2026:

| Machine | PE-Core | Community Forensics | Added per image |
|---|---|---|---|
| Apple M4 (macOS) | 49 ms | 43 ms | about 0.1 s |
| GitHub Linux runner, x86-64, 4 vCPU | 127 ms | 124 ms | about 0.25 s |
| GitHub Windows runner, x86-64, 4 vCPU | 170 ms | 162 ms | about 0.33 s |

Older laptops will be slower.

Failure behaviour: if the probe file is present but either encoder is missing or fails its hash, the probe reports itself unavailable rather than falling back to v10onnx. If the probe file itself is missing or fails its hash, the v10onnx probe is used, and the floor is off.

The fixes made after 4 December (the screen-size rule, the probe floor and the move of the line for a synthetic reading to 0.66) changed no model file. The probe (trained on 3 December) and the gate are the files with the hashes above. A threshold change does not change the probe file.

## 5. Training

The probe was trained on 3 December 2026. The encoders were trained by others (section 3) and are used unchanged. The training examples number about 83,000, about 39,000 real and about 45,000 AI [CHECK: CK12, from the 4 December training record and the 8 December family mapping; not recounted against the manifest for this card]. They are examples, not unique images. No new real photographs were added. No training images are published or shipped.

**Training sets.** Real photographs came from the v10 training set: public photograph collections, openly licensed photographs and photographs given with consent, with the licence recorded for each set. Wikimedia Commons photographs are CC BY-SA, per file, with an attribution record kept. Jura Labs' own documents and screenshots were used for the content gate. JPEG quality 75 copies of the real photographs were added.

AI images came from earlier AI-generated image folders from public datasets and from images made by others, and from 2026 generators, each as published and as a JPEG quality 75 copy. Qwen-Image-Bench (Alibaba, 2026; dataset tagged Apache-2.0) holds images from Qwen-Image and from 17 further generators, open models and closed commercial services. Some providers' terms limit training on their output. Jura Labs chose to train on images made by others, and some of those images came only from copies made by others. Jura Labs did not use those generators itself. [CHECK: CK17, licence tag read at source; CK8 and CK13, per-provider checks stay in the internal record.]

Improved using Qwen.

**Sets used for testing, not training.** DeepShield (CC BY 4.0) was used to select settings and to test. Four other published benchmarks were used for testing only [CHECK: CK14, names to be confirmed]. AIGCGuard is not in this build and is planned for v1.3.1 only.

**Non-commercial and research-only data.** The probe was trained partly on non-commercial and research-only data. Flickr8k is recorded for research use only. [CHECK: CK11, confirm the other non-commercial or research-only sets in this build, and their terms.] The trained weights are published openly under AGPL-3.0-or-later, so anyone can read and use them on those terms. [CHECK: CK4 and CK7, Unsplash Lite and Unsplash Full: until settled from the training manifest, this card says nothing about Unsplash.]

**What can be said now.**

- The probe was chosen on development data only (a separate 250-prompt holdout and DeepShield).
- The 150 prompts per generator used for the earlier sealed exam were never used in training, for any generator.
- No MNW image was used in training, tuning or choosing any rule. MNW is used for evaluation only. MNW did prompt two fixes, so its figures are not blind for those fixes (section 6).
- A test on whole generator families held out of training is planned for v1.3.1. Until then, the only figures on generators the probe has not seen are the MNW figures in section 6.

**Help improve the probe.** We'd like to work with partners on Jura Trace: newsrooms, human rights groups, archives, photographers, camera and phone owners, and researchers. The most useful help is training material we're allowed to use openly. That means real photographs, especially from budget phones and of people with a wide range of skin tones, and AI images from new tools, given with consent and on terms that let us publish the trained model openly. If you can help, email feedback@juralabs.org.

## 6. Evaluation

The rules for this test were fixed before scoring, each set was scored once on the build that ships, and the results are published with their limits. When you read an accuracy figure for any AI image detector, three questions help: which images was it tested on, how many real photographs did it wrongly flag, and were the AI tools new to it? Our answers follow.

Each set was scored once, on the version released (main commit fd1b70f6, sealed run of 12 December 2026), beside v1.2.0 on the same images. The whole app was scored: probe, GBM v4, heuristic, content gate, screen-size rule and caps, in deep mode. A "flagged" AI image is one put at Low Trust. A "false alarm" is a real photograph put at Low Trust.

**In short.**

- Real photographs: 1.1% (32 of 2,872) were put at Low Trust, against 4.1% (117 of 2,872) in v1.2.0, about a quarter as many. Stock photographs fell from 30% to 9%. No real group is worse than v1.2.0 (none of 10). We report each of the 10 groups, not only the average.
- AI images: on MNW, a public benchmark of AI images, Jura Trace flagged about two-thirds of AI images from tools it hasn't been trained on. None was marked High Trust: the remaining images received an Uncertain result, a prompt to look closer. Part of that safeguard is a rule that keeps images without camera details or trusted Content Credentials below High Trust. A typical AI image in the benchmark scored 35 out of 100 (the median, Low Trust; middle half 25 to 54; 22,250 images). A typical real photograph in our test scored 77 out of 100 (the median, High Trust; middle half 55 to 86; 2,872 photographs). [CHECK: the two medians are in the 12 Dec sealed result addendum (research/2026-12-12-v130-sealed-results.md). They still have no claims row.]
- Uncertain is a result: a prompt to look closer.
- About 1 in 8 of the AI images on that benchmark got an AI check reading of "Looks like a camera photo". They were kept below High Trust by that rule, not by the detector.

The test sets are small (a few hundred photos per real group, and about 60 in each of the two HD chat-app groups), so the figures are indicative. The MNW set is much larger, but it is one benchmark, so its figures are indicative too. Full counts and 95% ranges: [PUBLISH: add the counts and 95% ranges table to this card. It exists only in the internal research note and the exam log, which are not public.]

Compared with v1.2.0 on the same images, this release is no worse in any of the 10 real groups. A group that was worse would be published here as a limitation. None is. A few photos did move to Low Trust (in stock, Telegram and WhatsApp), and more moved away from it in each of those groups. Every real photograph was scored by both builds and none failed. 72 real photographs over 40 megapixels were left out of both.

**Real photographs, sealed groups.** Collected for this test, never used in training or in choosing a setting, and scored once. The figure is the share put at Low Trust. "None" means no photo in the group.

| Group | v1.2.0 | v1.3.0 | Against v1.2.0 |
|---|---|---|---|
| Stock photos (free stock sites; 299 photographs) | 30% | 9% | no worse |
| Signal copies | 2% | none | no worse |
| Telegram copies | 2% | under 1% | no worse |
| Telegram copies, HD (about 60 photos) | none | none | no worse |
| WhatsApp copies | 2% | under 1% | no worse |
| WhatsApp copies, HD (about 60 photos) | none | none | no worse |
| All real photographs (about 2,900) | 4.1% | 1.1% | no worse |

Four groups had no photo put at Low Trust in either version: phone photos, low-end Android phone photos, news event photos, and the originals of the photos later sent through chat apps.

These groups are kinds of photo, not groups of people.

The two HD groups are very small, so a result of none there says little. The real photographs put at High Trust, group by group, are not in the sealed result note, so no High Trust figure is given for them. [SEALED: real photographs at High Trust per group, not in the result note.]

Stock photographs are the real group most likely to be put at Low Trust, at 9%.

Not yet measured on new test images: screenshots, scans, and camera photos of people with darker skin. Until a consented test set is scored [CONFIRM: C9, how much to say about the fairness slice in public], this card makes no claim about false alarms by skin tone.

**Two public benchmarks, read together.** A standard lab benchmark (including tools Trace was trained on) and MNW (real-world, never-seen tools reported separately). The standard benchmark was scored once, in one extra evaluation run.

Lab results look like this; real-world results look like this (MNW, below); we publish both.

On Synthbuster, a standard lab benchmark of clean AI images from 8 well-known generators (Firefly is left out because of provider terms), Jura Trace v1.3.0 flagged about 93% of the AI images (1,858 of 2,000) and marked none High Trust. It flagged 0.3% of 1,999 real camera photographs from RAISE (6 photographs). It includes generator families Trace was trained on (DALL-E 3, Midjourney and Stable Diffusion). Of the two generators it was never trained on, GLIDE scored 97% and DALL-E 2 57%. The 93% is a rate on this set, not a general accuracy figure. The RAISE photographs are camera originals with full camera details, an easier test than the sealed real-photograph groups, where 1.1% were put at Low Trust. The test sets are small, a few hundred images per generator, so the figures are indicative.

Per generator, 250 images each, chosen at random. Ranges are Wilson 95%.

| Generator | Put at Low Trust | Uncertain | High Trust | Trained on this generator? |
|---|---|---|---|---|
| DALL-E 2 | 142 of 250 (56.8%; 50.6 to 62.8%) | 108 | 0 | No |
| DALL-E 3 | 250 of 250 (100%; 98.5 to 100%) | 0 | 0 | Yes (v10) |
| GLIDE | 242 of 250 (96.8%; 93.8 to 98.4%) | 8 | 0 | No |
| Midjourney v5 | 246 of 250 (98.4%; 96.0 to 99.4%) | 4 | 0 | Family yes (v6, not v5) |
| Stable Diffusion 1.3 | 249 of 250 (99.6%; 97.8 to 99.9%) | 1 | 0 | Family yes |
| Stable Diffusion 1.4 | 249 of 250 (99.6%; 97.8 to 99.9%) | 1 | 0 | Family yes |
| Stable Diffusion 2 | 233 of 250 (93.2%; 89.4 to 95.7%) | 17 | 0 | Family yes |
| Stable Diffusion XL | 247 of 250 (98.8%; 96.5 to 99.6%) | 3 | 0 | Family yes |
| All 8 | 1,858 of 2,000 (92.9%; 91.7 to 93.9%) | | 0 | |

Ranges are Wilson 95%. Real photographs (RAISE): 6 of 1,999 put at Low Trust (0.3%; 0.14 to 0.65%). One corrupt RAISE file was excluded.

The run is Synthbuster (Bammey, IEEE Open Journal of Signal Processing, 2023; CC BY-NC-SA 4.0) for the AI images, with RAISE-2k real photographs (Dang-Nguyen et al., ACM MMSys 2015, http://mmlab.science.unitn.it/RAISE/). The RAISE licence allows non-commercial research use only, requires citation, and does not allow the data to be redistributed. The RAISE photographs are not published or shipped with Jura Trace.

**AI images from AI tools the probe hasn't been trained on: MNW.** MNW is a public benchmark of AI images. Its AI images came from 89 AI tool folders, about 22,000 images. We use it for evaluation only, and no MNW image was used in training. Citation: IEEE Intelligent Systems 2026, doi 10.1109/MIS.2026.3668398 [CHECK: CK18, author list and form of citation as the MNW repository gives them]. MNW's README says: "We must recognize that too often, the performance of detectors, 'in the wild', does not match their performance 'in the lab'." MNW sets a higher, real-world bar than a lab benchmark. These figures cannot be set beside accuracy figures published for other tools, which use different images and different measures. We make no comparison. There is no v1.2.0 figure on MNW in this release, because v1.2.0 was not scored on it.

MNW led us to look again at the screen-size rule and at how the AI scores are combined. Those changes were chosen on our own development data, never on MNW, but these MNW figures are not a blind test of those two fixes. They are a held-out test of everything else.

| Group of AI images on MNW | Put at Low Trust | Images |
|---|---|---|
| All images scored | about 64% | 14,144 of 22,250 |
| AI tools it hasn't been trained on | about 66 to 68% | 5,924 of 9,000 (65.8%), up to 7,499 of 11,000 (68.2%) with the unclear folders added |
| Tools in families it was trained on | about 59% | 5,795 of 9,750 (59.4%) |
| Put at High Trust, all groups | none | 0 of 22,250 |

These are shares of all images in each group, not an average per tool. A generator from a family that was in training is never counted as unseen.

**Why the never-seen figure is a range.** Some MNW folders cannot be sorted cleanly into "family in training" and "family not in training". The lower figure (about 66%) counts only the folders that are clearly not in training. The upper figure (about 68%) adds the folders whose family is unclear, and two folders of a family that our development work touched. We publish both because we cannot say which is right. [CHECK: the sealed note says 36 scored folders and 8 added; the rules file says 38 folders and a range of 38 to 46. Reconcile before publishing any folder counts. This card gives none.]

**Per AI tool, tools not in training.** [SEALED: per-AI-tool table. It is in the sealed scorer's file `sealed-result.md`, which was not opened. Fill it as rounded percentages, one row per scored tool, weakest rows first. This is an evaluation table, so it may name tools. Firefly, Kling and Luma rows are not included.]

**What the AI check said on its own.** On all MNW images, the AI check's own reading was "synthetic" for about 64% (close to the share the app put at Low Trust), "inconclusive" for about 24%, and "Looks like a camera photo" for about 12%, which is about 1 in 8. On the never-seen tools it was "synthetic" for about two in three, "inconclusive" for about 20% and "Looks like a camera photo" for about 13%. The images with a "Looks like a camera photo" reading ended Uncertain overall only because of the High Trust rule: an image with no camera details and no Content Credentials from a trust-listed signer is held below High Trust however its AI checks score. That is why no image reached High Trust. It is not the detector's work alone.

**Detection and AI declarations, reported apart.** 173 of the 22,250 AI images (under 1% of the set) were held at Low Trust because the file itself declares an AI source, in its Content Credentials or metadata. Reading what a file says about itself is different from judging the picture. This is a rule on the declaration, not detection, and the output cannot show whether detection alone would have flagged them. None of the images carried a Content Credentials manifest naming an AI source, so the declarations were in the file's metadata.

**What is left out of the published figures.**

- Adobe Firefly, Kling and Luma folders are left out of the published figures because of those providers' terms. In the MNW copies, Firefly v2 and v4 also carry Content Credentials declaring AI generation, so their catches would come from that declaration, not from the detector. [CHECK: CK3, Paul to approve this wording.] This describes an exclusion from the figures. It is not a statement about training.
- Eight MNW folders are left out in all (Firefly, Luma and Kling).
- Two Baidu ERNIE folders were not scored. They were left out by mistake, under a file-selection rule meant for locally generated images.

**What the figures do not cover.**

- No sealed test of AI images that have been through phone and chat-app processing exists. The earlier set built for this was used up in the 4 December run, and there is no new one. The chat-app copies above test false alarms only, so we cannot say how many AI images are still flagged after being sent through those apps.
- AI-edited and inpainted images were the weakest on MNW: in the weakest folders only a few percent of images reached Low Trust.
- Small images. The AI check is less reliable on small images. Development tests on small copies found that it flags fewer AI images at small sizes. Those rates are not published. [SEALED: small-image rate, not in the result note. The sealed set has no small-size group, so this stays in words.]
- Copied camera details. High Trust depends partly on camera details, and those can be copied from a real photograph onto an AI image. In a development test (not a sealed result), about 8% of AI images with copied camera details were put at High Trust, against about 15% in v1.2.0. Metadata copied in full can still pass the camera checks. The "none at High Trust" result above is for MNW images, which are not that test. [CHECK: CK2, the figure is Paul's, approved for this limits section only.]
- Stock photographs. 9% of the sealed stock photographs were put at Low Trust. That is lower than v1.2.0 but higher than any other real group.
- Generators released after MNW was gathered are not covered. Images altered on purpose to fool the check are not measured here.

A check cannot show for certain that an image is genuine. If no credentials are found, that does not show the image was manipulated. A detector result is one part of the evidence. Today it works with images.

## 7. Maintenance and monitoring

Same process as v10onnx. The real-photograph groups in section 6 have now been used for their one scoring of v1.3.0. A reserve of each group is kept unopened [CONFIRM: C8, reserve held for every slice]. GBM v4 has not been retrained.

**What comes next.** Jura Labs plans to train on a larger set of images in v1.3.1, aimed at the gap MNW shows on AI tools the probe hasn't been trained on. That will need its own sealed set, including whole generator families held out of training. No date is given. Our longer-term goal is a detection model of our own: released free, under the same terms as the weights today, built only on training material that allows the trained weights to be published openly, and designed to run on a computer with 8 GB of memory. This is a goal, not a commitment. It has no date and no promised results.

## 8. Governance

Evaluation protocol: BL-DET-001 (development set, fixed checkpoints, one sealed scoring per final candidate, every scoring logged). Release decision: Paul Griffiths, director, Jura Labs CIC.
