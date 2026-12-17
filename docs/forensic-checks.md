# The forensic checks in Jura Trace 1.3

When you check a photo, Jura Trace runs a set of checks on it and shows you what each one found. This page lists every check in version 1.3: what it looks at, how it works, where the method comes from, and what it can miss.

There are 15: 14 for images and 1 for PDFs. A Deep check of a JPEG runs 11 of the image checks straight away. The other 3 you can start yourself from the result, when you want a closer look at something. Content Credentials and the watermark lookup appear in the results too, but they read the record a file carries about where it came from, so they are listed separately at the end.

No single check can tell you whether a picture is real. Any of them can be wrong, and the section for each one says how.

## How we counted

We count a check when it looks at a file's pixels or stored details for signs of editing or AI generation. Each image check shows as its own line in the results. The PDF details check reads the producer, dates, software and signatures recorded in a PDF, and counts as one.

| Group | Checks | Count |
|---|---|---|
| Run automatically in a Deep check of a JPEG | Camera metadata, ELA, noise, copy-move, AI classifier, AI image comparison, JPEG ghost, regional ELA, colour temperature, DCT, Fourier | 11 |
| Started by you, on demand | Neighbouring pixels, shadow consistency, splice boundary | 3 |
| Read from a PDF | PDF details (producer, creation and change dates, software named, signatures, AI tools named in metadata) | 1 |
| **Forensic checks, total** | 14 for images, 1 for PDFs | **15** |
| Provenance, counted apart | Content Credentials, watermark | 2 |

The preview comparison, which looks at the small thumbnail stored inside a photo next to the main picture, is part of the camera metadata check, so it is not counted on its own.

The list comes from the 1.3.0 code: the lineup table `MODE_MATRIX` in `src-tauri/src/gen_detectors.rs` (line 70), the Deep group in `src-tauri/src/verify/pipeline.rs` (lines 208 to 365), the on-demand commands in `src-tauri/src/lib.rs` (lines 2571 to 2650) and the PDF reader in `src-tauri/src/pdf_provenance.rs`.

## Quick and Deep

The app offers two modes.

**Quick** runs 4 image checks: camera metadata, ELA (JPEG only), the AI classifier and the AI image comparison. It also reads Content Credentials and looks for a watermark.

**Deep** runs everything in Quick, plus noise, copy-move, JPEG ghost, regional ELA, colour temperature, DCT and Fourier: 11 image checks in all (8 for a file that is not a JPEG, because ELA, JPEG ghost and regional ELA are JPEG only). From a Quick or Deep result you can also start the 3 on-demand checks yourself: neighbouring pixels, shadow consistency and splice boundary. They do not change the score.

**A PDF** gets the PDF details check and a Content Credentials read in either mode. The image checks do not run on a PDF. Video and audio files get a Content Credentials read only in this release.

Earlier pages gave 12 or 13 checks. Those counts left out DCT and Fourier and counted Content Credentials differently. This page replaces them.

## Summary

| Check (name in the app) | What it looks for | Modes | Feeds the score? |
|---|---|---|---|
| Camera metadata (`exif_anomaly`) | Gaps, contradictions and editing or AI software named in the stored details | Quick, Deep | Yes, 20 per cent of the base blend |
| ELA, error level analysis (`ela`) | Areas that change more than the rest when the JPEG is saved again | Quick, Deep, JPEG only | Yes, weight 1.0 |
| Noise analysis (`noise`) | Blocks of fine grain that do not match the rest | Deep | Yes, weight 1.0 |
| Copy-move check (`copy_move`) | Areas copied to another place in the same image | Deep | Yes, weight 1.0 |
| AI classifier (`deepfake`) | How close the image is to AI images, on measured features | Quick, Deep | Yes, as the AI reading |
| AI image comparison (`clip`) | The same question, from a learned probe | Quick, Deep | Only through the AI reading |
| JPEG ghost (`jpeg_ghost`) | Blocks with a different JPEG saving history | Deep, JPEG only | Yes, weight 0.5 scaled down for low quality |
| Regional ELA (`segmented_ela`) | Groups of squares that stand out in ELA | Deep, JPEG only | Yes, weight 1.5 |
| Colour temperature (`colour_temperature`) | Regions lit with a different colour cast | Deep | Yes, weight 1.5, only beside regional ELA |
| DCT analysis (`dct`) | Blocks compressed differently from the rest | Deep | No |
| Fourier analysis (`fourier`) | Repeating patterns in the image frequencies | Deep | No |
| Neighbouring pixels (`npr`) | Pixel patterns some AI tools leave when they enlarge an image | On demand | No |
| Shadow consistency (`shadow_consistency`) | Regions lit from very different directions | On demand | No |
| Splice boundary (`splice_boundary`) | Edges that show three signs of joining | On demand | No |
| PDF details (`pdf_provenance`) | The producer and creator software, creation and change dates, signatures, and any AI tool named in the file's details | Every mode, PDF only | No score from pixels. A named AI tool gives a Low Trust result |
| Content Credentials (`c2pa`), provenance | A signed record of how the file was made | Every mode | Adds 0.10 only for a valid record from a signer on a trust list |
| Watermark (`watermark`), provenance | An invisible TrustMark mark that Trace itself adds | Quick, Deep | No |

The combined signal score is shown as a number out of 100 and is not a probability. The bands are High Trust (70 and above), Uncertain (40 to 69) and Low Trust (under 40) (`src-tauri/src/verify/verdict.rs`, lines 23 to 25). The weights above are in `src-tauri/src/verify/trust.rs` (lines 20, 31, 38, 96, 103).

How the weighted checks combine, in short: ELA, noise, copy-move and JPEG ghost are averaged by weight into one manipulation reading. The AI reading is kept apart so that the manipulation checks cannot dilute it, and the lower of the two sets the forensic reading. Regional ELA and colour temperature form a regional reading, and the lower of that and the forensic reading is used again. The base score is 0.2 camera metadata plus 0.8 forensic reading, plus the Content Credentials adjustment. Caps then apply: 0.55 when both regional checks flag, 0.25, 0.35, 0.45 or 0.55 from the AI reading, and 0.55 for images under 768 pixels on the short side or under one megapixel (`trust.rs`, lines 38 to 88). Any cap that sets the final score is listed in the result.

## Camera metadata

**What it is.** A read of the details stored in an image file: camera make and model, dates, settings, location, the software that last saved it, and any statement about AI use.

**How it works.** Trace reads the EXIF and XMP details and looks for things that do not fit together. Examples are an editing or AI tool named in the file, a modified date before the original date, a size that differs from the image, a camera that always writes a maker's note but has none, and a statement in the file that it was made by AI. It also compares the small preview picture stored in the file with the main image. A preview that differs adds a note and takes nothing off the score, because merged shots and editing apps cause it too.

**Technical.** About 20 sub-checks run in `exif_anomaly::analyse` (`src-tauri/src/exif_anomaly.rs`, line 94). Each finding has a severity and takes a fixed amount off a score that starts at 1.0. That score gets 0.2 of the base blend (`trust.rs`, line 20). An AI declaration in XMP (`xmp_ai_digital_source` or `xmp_ai_creator_tool`, High severity) has its own effect: it counts as the file declaring AI use and applies a ceiling of 0.25 (`trust.rs`, line 109). The preview comparison measures a perceptual hash distance (limit 10 of 64 bits) and a mean squared difference in brightness (limit 0.02) after the pictures are turned the same way up and black bars are trimmed (`pipeline.rs`, lines 481 to 483). Quick mode runs this check.

**What it cannot tell you.** Anyone can write or copy these details, and sharing apps usually remove them, so missing details are common and say little. Details copied in full from a real photograph onto an AI image can pass the camera checks. The B2 model card reports that in a development test about 8 per cent of AI images with copied camera details reached High Trust, against about 15 per cent in 1.2.0, and says this is not a sealed result.

**Sources.** The checks are the project's own. They read the Exif standard (CIPA DC-008, Exif 3.0) and the IPTC photo metadata standard, but they are not a published detection method. Code: `src-tauri/src/exif_anomaly.rs` (line 94), `src-tauri/src/verify/pipeline.rs` (lines 485 to 700).

## ELA, error level analysis

**What it is.** A test of whether parts of a JPEG respond differently when the picture is saved again.

**How it works.** Trace saves the image again as a JPEG at quality 90 and subtracts the new copy from the file. A picture saved once tends to change evenly. A pasted or painted area often changes more or less than the rest. The ELA picture in the results is a smoothed and brightened view for people to read. The score comes from the raw difference.

**Technical.** Re-save at quality 90, mean absolute difference over all pixels. The reading is the mean difference divided by 25, capped at 1. Flagged when the mean difference is above 12 (`sidecar/app/services/ela.py`, lines 105 and 108). It runs on JPEG files only (`src-tauri/src/format_router.rs`, line 115), because on other formats there is no JPEG saving history to recover. Weight 1.0 in the manipulation reading.

**What it cannot tell you.** Cropping, a contrast change, or saving in another format can raise the reading on a picture with no other edit. A picture saved many times in ordinary work can look uneven. A clean ELA picture does not rule out careful editing.

**Sources.** Krawetz, N. (2007). "A Picture's Worth... Digital Image Analysis and Forensics". Black Hat Briefings USA 2007 white paper. https://www.blackhat.com/presentations/bh-usa-07/Krawetz/Whitepaper/bh-usa-07-krawetz-WP.pdf. This is a conference white paper, not a peer reviewed paper, and the score and thresholds above are the project's own. Code: `sidecar/app/services/ela.py` (lines 36 to 116).

## Noise analysis

**What it is.** A comparison of the fine grain (noise) across the image.

**How it works.** Camera sensors leave a fairly even grain. A pasted or painted area can have grain of a different strength. Trace splits the picture into square blocks, measures the grain in each, and flags blocks that are far from the typical one.

**Technical.** Greyscale, Laplacian filter, variance in 32 by 32 pixel blocks. A block is anomalous when its modified z score (median and median absolute deviation) is above 4.5. The reading is a sigmoid of the anomalous share, centred at 30 per cent. Flagged when more than 25 per cent of blocks are anomalous (`sidecar/app/services/noise_analysis.py`, lines 33, 99, 122). Weight 1.0.

**What it cannot tell you.** Heavy JPEG compression, portrait blur and a camera's own noise reduction can make grain uneven with no edit.

**Sources.** The idea of finding edited areas from local noise differences follows Mahdian, B. and Saic, S. (2009). "Using noise inconsistencies for blind image forensics". Image and Vision Computing 27(10), 1497 to 1503. https://doi.org/10.1016/j.imavis.2009.02.001. Their method estimates noise from wavelet coefficients and segments the image. Trace uses a simpler block variance method of its own, so it is informed by the paper and does not implement it. Code: `sidecar/app/services/noise_analysis.py`.

## Copy-move check

**What it is.** A search for an area that appears twice in the same picture, as when an object is cloned.

**How it works.** Trace finds distinctive points in the picture and matches them against each other. It keeps only matches that fit one consistent shift, turn or size change, groups them into regions, and scores how much of the picture those regions cover.

**Technical.** SIFT keypoints, brute force matching, Lowe's ratio test, a minimum distance between a pair (the larger of 40 pixels and 3 per cent of the diagonal), RANSAC fits of a partial affine transform (up to 10 passes, at least 8 inliers each), and DBSCAN clustering (`min_samples` 8). The reading is a sigmoid of the covered share, centred at 2 per cent. Flagged when there are 2 or more regions and the reading is above 0.3 (`sidecar/app/services/copy_move.py`, lines 5 to 25 and 223). The code sets a size limit of 12 million pixels (line 90). Weight 1.0.

**What it cannot tell you.** Repeating textures such as brickwork, fabric and leaves, and very symmetrical subjects, can match with no edit. A copied area that has been changed enough may not match.

**Sources.** Lowe, D. G. (2004). "Distinctive Image Features from Scale-Invariant Keypoints". International Journal of Computer Vision 60(2), 91 to 110. https://doi.org/10.1023/B:VISI.0000029664.99615.94. This is the source of SIFT and the ratio test. Using matches inside one image to find cloned areas, with RANSAC and DBSCAN, is the project's own assembly of standard parts. Code: `sidecar/app/services/copy_move.py`.

## AI classifier

**What it is.** One of two AI checks. It gives a reading of how closely the picture's measured texture resembles the AI images the model was trained on. The result reads "Looks like a camera photo" when the reading is low.

**How it works.** Trace measures about 80 features of the picture: how fine detail, grain, colour and JPEG traces are distributed. A trained model turns them into one number. That number is then blended with the AI image comparison (next section) and a set of simple image rules. The blend is the AI reading the score uses.

**Technical.** The model is GBM v4, a gradient boosted classifier on 80 features (200 trees, depth 4). The blend is 0.50 AI image comparison, 0.30 GBM v4 and 0.20 heuristic score, or 0.70 and 0.30 when GBM is missing (`sidecar/app/services/deepfake.py`, line 1206). The blended reading counts as synthetic above 0.66 and as a camera photo below 0.25 (lines 696 and 697). A probe floor applies from 1.3.0: when the AI image comparison reads 0.90 or more, the file is 2.5 megapixels or smaller, and it has no camera metadata and no colour profile, the blended reading is raised to at least 0.67 (lines 701 to 703). The floor only raises readings. In the score, the AI reading is a separate branch: the lower of the manipulation reading and the AI reading is used, and the AI verdict sets a ceiling of 0.25, 0.35, 0.45 or 0.55 by confidence (`trust.rs`, lines 54 to 71). Screenshots and documents are set aside, because the models were trained on photographs (`trust.rs`, lines 227 to 260).

**What it cannot tell you.** It is weaker on shared, resized or heavily edited copies, and images from AI tools it was not trained on can be missed. Documents made with an AI image tool look the same to this check. It is not a reading for video, audio or text.

**What the model cards say.** The GBM v4 card (`docs/model-cards/gbm-v4.md`) gives for the classifier alone an AUC of 0.9868 by 5 fold cross validation on 10,712 training images, and says the false positive rate (4.54 per cent) and recall (92.52 per cent) at threshold 0.5 are probably not independent of the training data. The test of the whole app in 1.3.0 is described under the next check.

**Sources.** The gradient boosting algorithm is Friedman, J. H. (2001). "Greedy Function Approximation: A Gradient Boosting Machine". Annals of Statistics 29(5), 1189 to 1232. https://doi.org/10.1214/aos/1013203451. That paper is the algorithm only. The 80 features and the classifier are the project's own. Code: `sidecar/app/services/deepfake.py`, `src-tauri/src/verify/trust.rs`.

## AI image comparison

**What it is.** The second AI check. It compares the picture, as three image recognition models see it, with a learned boundary between camera photos and AI images. In the app this row shows the probe's own reading.

**How it works.** Three image models each describe the picture as a list of numbers. Trace joins the three lists and a small trained classifier turns them into one reading. It runs on your own computer and nothing is sent anywhere. Its reading goes into the AI classifier blend above with the largest share (0.50). The row on its own does not add a second weight to the score.

**Technical.** The B2 probe: a StandardScaler and logistic regression (C = 0.0005) on 1,664 features joined from CLIP ViT-B/32 (512), PE-Core-B16 (768) and Community Forensics ViT-S/16 (384), as fp16 ONNX models. The probe file and both encoders are checked by SHA-256 at load. If the probe file is present but an encoder is missing or fails its hash, the probe reports unavailable and nothing falls back. If the probe file itself is missing, the older v10onnx probe is used and the floor is off. The probe's own row uses the lines 0.60 (synthetic) and 0.35 (camera photo) (`sidecar/app/services/clip_detector.py`, lines 91 to 103 and 123 to 124). A second small model, the content gate, can set the AI checks aside for scans and screenshots.

**What it cannot tell you.** The B2 model card (`docs/model-cards/b2-probe.md`) states its limits, and they are quoted here as it states them. No sealed test exists of AI images that have been through phone and chat app processing. AI edited and inpainted images were the weakest on MNW, and in the weakest folders only a few per cent reached Low Trust. The check is less reliable on small images. Generators released after the test sets were gathered are not covered, and neither are images altered on purpose to fool the check. Screenshots, scans and camera photos of people with darker skin have not been measured on new test images, so the card makes no claim about false alarms by skin tone.

**What the model card says about results.** The test sets are small, so the figures are indicative. Each set was scored once on the version released.

- Real photographs: 1.1 per cent (32 of 2,872) were put at Low Trust, against 4.1 per cent (117 of 2,872) in 1.2.0. No real group is worse than 1.2.0 (none of 10). Stock photographs, the group most likely to be put at Low Trust, went from 30 per cent to 9 per cent.
- On MNW, a public benchmark of AI images from 89 tool folders, about 64 per cent (14,144 of 22,250) were put at Low Trust and none at High Trust. For tools the probe was not trained on, the figure is about 66 to 68 per cent, a range because some folders cannot be sorted cleanly.
- On the Synthbuster benchmark, 1,858 of 2,000 AI images (about 93 per cent) were put at Low Trust, and 6 of 1,999 real RAISE photographs (0.3 per cent). DALL-E 2, which the probe was not trained on, scored 57 per cent and GLIDE 97 per cent.
- About 1 in 8 of the MNW images got an AI reading of "Looks like a camera photo". They stayed below High Trust only because of a rule that keeps images with no camera details and no trusted Content Credentials below High Trust.

The full counts and 95 per cent ranges are in the sealed test log (`docs/calibration/b2-sealed-exam-log.md`).

**Sources.** Ojha, U., Li, Y. and Lee, Y. J. (2023). "Towards Universal Fake Image Detectors that Generalize Across Generative Models". IEEE/CVF Conference on Computer Vision and Pattern Recognition (CVPR) 2023. arXiv:2302.10174, https://arxiv.org/abs/2302.10174. The paper uses the features of a large pretrained image model with a linear probe, which is the starting idea. The title is quoted as published. Trace's probe uses three encoders and its own training data, so it extends the paper's method and does not reproduce it. Community Forensics: Park and Owens, University of Michigan (model OwensLab/commfor-model-384). Code: `sidecar/app/services/clip_detector.py`, `docs/model-cards/b2-probe.md`.

## JPEG ghost

**What it is.** A test of whether parts of a JPEG were saved at a different quality earlier in their history.

**How it works.** Trace saves the picture again at many qualities and finds, for each 16 by 16 pixel block, the quality at which the saved copy is closest to the original. In an untouched JPEG the blocks agree. A block pasted from another JPEG can show a different best fit.

**Technical.** Qualities 50 to 95 in steps of 5, block size 16, a block deviates when its best quality is more than 10 steps from the most common one. The reading is 0.4 times the quality variance plus 0.6 times the share of deviating blocks. Flagged above 0.3 (`sidecar/app/services/jpeg_ghost.py`, lines 40 to 50 and 193 to 194). JPEG only. Weight 0.5 times the larger of the quality factor and 0.3 (`trust.rs`, lines 96 and 103). The quality factor comes from a size based estimate (bytes per pixel), not from the file's real quantisation table (`src-tauri/src/verify/input_quality.rs`).

**What it cannot tell you.** A picture saved many times in ordinary work can show the same pattern, and heavy platform re-saving wipes the signal. It sees a splice only when the pasted part came from a JPEG saved differently from its new home.

**Sources.** Farid, H. (2009). "Exposing Digital Forgeries From JPEG Ghosts". IEEE Transactions on Information Forensics and Security 4(1), 154 to 160. https://doi.org/10.1109/TIFS.2008.2012215. Trace uses a block wise scoring rule of its own on top of the paper's idea. Code: `sidecar/app/services/jpeg_ghost.py`. The weight is discussed in `docs/calibration/s28-jpeg-ghost-weight.md`.

## Regional ELA

**What it is.** ELA applied to an 8 by 8 grid of squares, to find groups of neighbouring squares that stand out together.

**How it works.** Each square gets its own ELA reading. Trace flags squares that are well above the average square, and looks for three or more flagged squares that touch. A cluster can mark a pasted area.

**Technical.** Quality 90 recompression, 8 by 8 grid, anomalous when more than 2 standard deviations above the mean cell, cluster of 3 or more adjacent cells by flood fill. The reading is 0.3 plus twice the anomalous share when there is a cluster, capped at 1, and at most 0.6 without one. Flagged above 0.4 with a cluster (`sidecar/app/services/segmented_ela.py`, lines 102 to 158). JPEG only. Weight 1.5 (`trust.rs`, line 31). When this check and colour temperature both read above 0.5, the score is capped at 0.55.

**What it cannot tell you.** Text, logos, watermarks and sharp graphics in a photo often make squares stand out with no edit.

**Sources.** A regional use of ELA as described by Krawetz (2007), see the ELA section. The grid and cluster rule are the project's own. Code: `sidecar/app/services/segmented_ela.py`.

## Colour temperature

**What it is.** A comparison of the colour of the light across the picture.

**How it works.** Trace divides the picture into a 4 by 4 grid, works out the colour cast of each region, and flags regions with a clearly different cast from the whole. A group of such regions can mean parts came from different photos.

**Technical.** CIELAB colour space, mean a and b of each region against the global mean, anomalous beyond 20 LAB units, and a cluster of at least 3 adjacent regions covering more than 15 per cent of the image. The reading is 0.2 plus 0.8 times the anomalous share, capped at 1, or at most 0.4 without a cluster. Flagged above 0.5 with a cluster (`sidecar/app/services/colour_temperature.py`, lines 62 to 120). Weight 1.5, and in 1.3.0 it counts towards the score only when regional ELA also ran, which means JPEG files (`trust.rs`, lines 436 to 438). On other files it is still shown and recorded.

**What it cannot tell you.** Mixed light, such as a person indoors near a window, or a landscape at sunrise, can change the colour across a photo with no edit.

**Sources.** Informed by de Carvalho, T. J., Riess, C., Angelopoulou, E., Pedrini, H. and Rocha, A. (2013). "Exposing Digital Image Forgeries by Illumination Color Classification". IEEE Transactions on Information Forensics and Security 8(7), 1182 to 1194. https://doi.org/10.1109/TIFS.2013.2265677. That paper estimates the illuminant of each object with machine learning classifiers. Trace does a plain grid comparison in colour space, so it is informed by the paper and does not implement it. Code: `sidecar/app/services/colour_temperature.py`.

## DCT analysis

**What it is.** A look at the 8 by 8 pixel blocks that JPEG compression uses, for blocks compressed differently from the rest.

**How it works.** Trace measures how much fine detail energy each block holds and how much that varies across the picture. An evenly compressed picture varies little. A picture assembled from sources compressed differently varies more.

**Technical.** Block DCT, the coefficient of variation of AC energy, flagged above 0.5. The code comment gives 0.15 to 0.35 as typical for ordinary JPEGs and 0.50 to 1.20 for spliced ones, from the project's own testing (`sidecar/app/services/dct_analysis.py`, lines 91 to 96). It runs in Deep mode and does not change the score (`ui/src/routes/verify/+page.svelte`, lines 4961 to 4976).

**What it cannot tell you.** Images cropped and saved again, or built from tiles by a website, can show this with no edit. It does not change the score.

**Sources.** The project's own heuristic. No published method is followed. Code: `sidecar/app/services/dct_analysis.py`, `src-tauri/src/verify/pipeline.rs` (lines 301 to 342).

## Fourier analysis

**What it is.** A look for repeating patterns in the image's frequencies.

**How it works.** Trace takes the picture's frequency spectrum and counts sharp peaks. Some AI tools leave regular patterns. So do screens, scans and enlarging.

**Technical.** 2D FFT, peaks counted above the mean plus 3 standard deviations of the non-central spectrum, flagged above 20 peaks. The reading is the peak count divided by 100, capped at 1 (`sidecar/app/services/fourier_analysis.py`, lines 89 to 97). It runs in Deep mode and does not change the score.

**What it cannot tell you.** Scans, photos through patterned glass or fabric, and screenshots of grids or tables can trigger it. A clean reading does not rule out AI generation.

**Sources.** The project's own heuristic. No published method is followed. Code: `sidecar/app/services/fourier_analysis.py`.

## Neighbouring pixels (on demand)

**What it is.** A check on how each pixel relates to its neighbours, looking for the even patterns some AI tools leave when they enlarge an image.

**How it works.** You start it from the results ("Further investigation"). Trace compares differences between neighbouring pixels in four directions and combines three signs: low variation in the differences, strong coupling of horizontal and vertical differences, and little high frequency energy.

**Technical.** Image resized to at most 512 pixels on the long side. Lines: variance ratio below 0.4, horizontal and vertical correlation above 0.50, high frequency ratio below 0.04, each as a soft threshold. Flagged above 0.5 (`sidecar/app/services/npr.py`, lines 56 to 58, 135 to 137 and 173). It is a set of fixed rules, not a trained model, and it does not change the score.

**What it cannot tell you.** Strong resizing, heavy sharpening or strong noise reduction can make a camera photo look like this.

**Sources.** Adapted from Tan, C., Zhao, H., Wei, S., Gu, G., Liu, P. and Wei, Y. (2024). "Rethinking the Up-Sampling Operations in CNN-based Generative Network for Generalizable Deepfake Detection". IEEE/CVF Conference on Computer Vision and Pattern Recognition (CVPR) 2024, 28130 to 28139. https://openaccess.thecvf.com/content/CVPR2024/html/Tan_Rethinking_the_Up-Sampling_Operations_in_CNN-based_Generative_Network_for_Generalizable_CVPR_2024_paper.html. The paper trains a network on a pixel relationship representation. Trace uses the idea in a hand written rule, so it is adapted from the paper. (A comment in the code names the venue as AAAI. The venue is CVPR.) Code: `sidecar/app/services/npr.py`, `src-tauri/src/lib.rs` (line 2571).

## Shadow consistency (on demand)

**What it is.** An estimate of which way the light falls in each area, to find areas lit from very different directions.

**How it works.** You start it from the results. Trace estimates the direction of the brightness change in the picture and in each separate object, and flags objects whose direction is far from the whole.

**Technical.** Sobel gradients, a magnitude weighted circular mean of gradient angles, objects from an Otsu threshold, flagged objects deviate by more than 80 degrees, and the result is flagged when 2 or more objects are inconsistent and the reading is above 0.4 (`sidecar/app/services/shadow_consistency.py`, lines 16, 89 and 115). It does not change the score.

**What it cannot tell you.** Several light sources, overcast light and shiny surfaces can make the light seem to fall different ways in a photo with no edit.

**Sources.** Adapted from the idea in Kee, E., O'Brien, J. F. and Farid, H. (2013). "Exposing Photo Manipulation with Inconsistent Shadows". ACM Transactions on Graphics 32(3), Article 28. https://doi.org/10.1145/2487228.2487236. That method needs a person to match each shadow to the object that casts it and solves a linear programme. Trace estimates light direction from image gradients without any person's input, so the two differ a good deal. Code: `sidecar/app/services/shadow_consistency.py`.

## Splice boundary (on demand)

**What it is.** A search for edges where two images may have been joined.

**How it works.** You start it from the results. An edge is a candidate only when three signs appear together: alignment with the JPEG block grid, different grain on each side, and a smoothed edge.

**Technical.** Edge contours are checked for the three signals (`sidecar/app/services/splice_boundary.py`, lines 3 to 17). The code sets the flag to off in every case, because the check alone was not reliable enough, so the result shows a count of candidate edges and a heatmap but never a Flagged state (line 103 to 106). It does not change the score.

**What it cannot tell you.** Sharp natural edges, such as a person against a bright sky, can show one or two of the signs with no edit. Careful joins can avoid all three.

**Sources.** The project's own heuristic. The code names no external method. Code: `sidecar/app/services/splice_boundary.py`.

## PDF details

**What it is.** A read of the details a PDF file states about itself: the software that made and last saved it, when, and whether it carries signatures.

**How it works.** For a PDF, Trace reads the producer and creator software, the creation and change dates, the page count, signatures, marked redactions, embedded fonts and the PDF version. If the Producer or Creator field names an AI tool, such as ChatGPT or Midjourney, the PDF counts as declaring AI use and gets a Low Trust result. Everything else it reads is shown as information. Several edit saves in a PDF are shown as a neutral note, because Office and linearised files have them by design.

**Technical.** `analyse_pdf` in `src-tauri/src/pdf_provenance.rs` (line 183) reads the Info dictionary and the file structure with the lopdf library. The AI tool list is narrow: OpenAI, ChatGPT, GPT Image, DALL-E, Midjourney, Stable Diffusion, Ideogram and Nano Banana. Names such as Canva or Copilot are left out, because PDFs made without any AI image tool carry them too (lines 771 to 792). Signatures are listed with the bytes each one covers, and no certificate or digest is checked. Up to 200 MB (`format_router.rs`, line 79). A PDF's band comes from the document rule in `verdict.rs`, with the credentials rule given under Content Credentials below.

**What it cannot tell you.** These are only the details the file states about itself, and anyone can write, copy or remove them. A clean set of details does not show who made the file or what it says. A PDF made with an AI tool that does not name itself, or one whose details were cleaned, looks the same. It does not read the words in the document and does not judge whether text was written by AI.

**Sources.** The project's own check. No published method is followed. Code: `src-tauri/src/pdf_provenance.rs`.

## Content Credentials (provenance)

**What it is.** The signed record, if the file has one, of who made it and what was done to it, in the C2PA format.

**How it works.** Trace reads the record, checks that its signature is intact and that the file has not changed since it was signed, and shows whether the signer is on a trust list or is this computer. The statuses are Found, Not found, Could not be read, and Signature valid or Signature failed. It reads records in images and PDFs. A record that points to an online copy is fetched only when Enhanced mode is on.

**Technical.** A valid record adds 0.10 to the base score only when the signer is on the C2PA or interim trust list. A record signed with a self made certificate adds nothing. A record or XMP that declares AI use takes 0.25 off and caps the score at 0.25 (pure AI) or 0.55 (AI composited into a real capture) (`trust.rs`, lines 44, 50, 109 and 117). For a PDF, the score is set from the record alone: 0.82 for a valid record from a trusted signer, 0.50 for a valid record from another signer or no record, 0.25 for a failed signature and 0.10 when AI use is declared (`trust.rs`, line 603).

**What it cannot tell you.** A record shows how a file says it was made, not that what it shows happened. Most files have none, and a missing record tells you nothing.

**Sources.** Coalition for Content Provenance and Authenticity, "C2PA Technical Specification", version 2.2 (2025). https://spec.c2pa.org/specifications/specifications/2.2/specs/C2PA_Specification.html. Code: `src-tauri/src/c2pa.rs`, `src-tauri/src/verify/credentials.rs`.

## Watermark (provenance)

**What it is.** A look for the invisible mark that the Protect page of Trace adds to your own images.

**How it works.** Trace reads the picture for a TrustMark watermark. A mark carries a random number. The number means something only if it matches the file's own Content Credentials or the register kept on this computer. A match means this computer or the file's credentials recorded that mark. Treat it as a lead and compare the two pictures, because a mark can be copied onto another image.

**Technical.** Adobe TrustMark variant Q with BCH_5 error correction, a 61 bit random ID (`src-tauri/src/watermark.rs`, lines 1 to 50). It runs in Quick and Deep mode on JPEG, PNG, TIFF, WebP and BMP, and shows Not checked for other formats (`watermark.rs`, line 361). It never changes the score.

**What it cannot tell you.** A missing watermark tells you nothing. It reads only marks of the kind Trace adds, and heavy cropping, rotation or a screenshot often remove them.

**Sources.** Bui, T., Agarwal, S. and Collomosse, J. (2023). "TrustMark: Universal Watermarking for Arbitrary Resolution Images". arXiv:2311.18297, https://arxiv.org/abs/2311.18297. Later published at ICCV 2025 as "TrustMark: Robust Watermarking and Watermark Removal for Arbitrary Resolution Images". Code: `src-tauri/src/watermark.rs`, `sidecar/app/services/trustmark/`.

## PDFs and other files

A PDF gets the PDF details check (above) and a Content Credentials read, in every mode. None of the pixel checks above run on a PDF, and the on-demand checks refuse one. The AI checks are also not used on documents, and a document made with an AI image tool looks the same to them.

Other documents (Word, spreadsheets, text and so on) are refused. Video and audio files get a Content Credentials read only in this release.

## What these checks leave out

Version 1.3 does not judge whether text was written by AI. It does not read video or audio. An earlier "platform fingerprint" check, which tried to guess whether a picture had been through a messaging app, was withdrawn in 1.3.0 because its profiles were guesses (`pipeline.rs`, lines 1350 to 1361).

## Sources for the models

- `docs/model-cards/b2-probe.md`: the B2 probe and the content gate, with test results.
- `docs/model-cards/gbm-v4.md`: the GBM classifier.
- `docs/calibration/b2-sealed-exam-log.md`: the sealed test log.
