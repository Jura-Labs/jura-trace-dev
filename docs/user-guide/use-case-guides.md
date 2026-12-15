---
title: "Checking pictures in your work"
description: "Practical steps for newsrooms and fact-checkers, human-rights documenters, charities whose pictures are copied, creators and tipline teams."
status: published
---

# Checking pictures in your work

A Check gives signals for a person to weigh. It does not decide whether a picture is true. Each guide below starts from a situation, lists the steps, and says what a result cannot tell you.

## A picture arrives from a source. What do I do first?

Steps

1. Drop the file on the Check page, or paste its web address on the URL tab.
2. Start with Quick for a first look. Run Deep if the result is inconclusive.
3. Read the band and the score, written "NN out of 100". Then open the rows under the result to see which checks drove it.
4. Look at the Content Credentials. "Not found" says nothing either way, because most pictures have none and many platforms remove them.
5. If you need to know where else the picture appears, you can search with your own Google key. That sends a copy of the picture to Google, so do not use it on a picture that could put a source at risk.
6. Save evidence: the PDF report and the Examination Record. Note the SHA-256 on the result screen, and keep the original file, the report and the record together, with copies outside this computer.

What a result cannot tell you

- Uncertain is a common result for real photographs, especially edited, cropped or compressed ones. It does not mean the picture was made with AI.
- AI-edited photographs may not be detected, and a picture altered on purpose to fool the check can defeat it.
- No report makes a result legal evidence.

## I document abuses and must not alter the originals. How do I work?

Steps

1. Keep the original exactly as you received it. Signing on the Protect page saves a signed copy beside the original and never overwrites it.
2. Sign as early as you can. The credential records the signer name you set, the time of signing, a hash of the content, the tool and its version, and what you declared. It does not record when or how you received the file, who made it, or whether what it shows is true.
3. For the evidence copy, leave the option to remove the location and camera serial numbers switched off, because the location is often the point.
4. Leave the invisible watermark off for any picture that must not be traceable to you or to a source.
5. Analysis runs on your own computer. Reverse image search and checking a web address connect to other sites, so avoid both for material from hostile or restricted places.
6. Save the case file and the Examination Record, and keep copies of your exports somewhere else. The activity log links each entry to the one before with a SHA-256 hash. That shows careless edits, not deliberate ones by someone with access to the database.

What a result cannot tell you

- Jura Trace has no user accounts, so it does not record who did the work. Note that in your own records.
- The Berkeley Protocol page sets features beside the Protocol. It is a mapping, not a certification, and it is not legal advice. Ask your legal adviser about your own requirements.

## Someone is using our pictures or our name. What can Jura Trace do?

Steps

1. Sign your originals before you publish them. Keep the signed originals and your Jura Trace database, which holds your fingerprints and the watermark register.
2. If you want a way to match copies later, add the invisible watermark before you sign. You choose it file by file. It usually survives saving again as a JPEG and resizing, and it is often lost with heavier cropping, rotation or a screenshot.
3. List the addresses of images you have published in Watched Locations. It reports when credentials were removed or changed. It does not find new copies.
4. When you find a copy, open it in Check. You can see whether its credentials are still there and whether a watermark matches. Fingerprints of the pictures in your library often still match after a resize, so you can compare the copy with your original.
5. If you suspect a picture of your people or your brand was made with AI, a Check gives signals. A Low Trust result is a reason to look closer, not a finding that AI made the picture.

What a result cannot tell you

- Jura Trace does not search the web, has no takedown feature and gives no legal advice. If you need to make a claim, ask a professional adviser.
- Signing does not show that you made a picture. It records who signed, when, and whether the file changed afterwards.

## I make pictures for a living. How do I record how mine were made?

Steps

1. Sign each picture on the Protect page. The panel asks how it was made: a camera or scanner, people using software, people with help from AI, or made by AI. Nothing is pre-selected, and for the two AI answers you can name the tool. It is your statement, and Jura Trace records it without checking it.
2. Set the organisation name in Settings, Signing mode. A new install signs as "Jura Trace Local Signing" until you set one.
3. If you want to say you do not allow AI training, add that statement when you sign. It is a request, and anyone can ignore it.
4. Add the invisible watermark before you sign if you want it, because a file that already has Content Credentials cannot be watermarked.
5. Publish a copy, then open it in Check to see whether its credentials are still there. Many apps remove them, so keep your signed original.

What a result cannot tell you

- Other apps will read your signature and show your signer as untrusted or unknown. That is expected, and it does not mean the signature failed.
- Today Jura Trace signs JPEG, PNG, TIFF and WebP images.

## Pictures arrive all day from many people. How do we work through them?

Steps

1. For a batch of files, use the Batch tab on the Check page.
2. To hand files to a script or a form, use the `jura` command or the local API. The `jura` client sends a file to Jura Trace, waits for the analysis, prints the result and exits with a code a script can act on. The analysis runs on your own machine.
3. A script can act on the exit code. The client exits 0 whenever an analysis was produced. With `--fail-on uncertain` it exits 20 for an uncertain or untrusted result, and 8 when there is no usable verdict.
4. The batch route of the API takes at most 20 files per request and checks them one after another. A file that fails does not fail the rest.
5. For checks a person has not chosen to keep, send `record=none`. No history row is written, and the audit log keeps one line saying a check was made, with no file name, path, hash, score or finding.
6. Pass each result on as a signal for a person to weigh, with the band and "NN out of 100".

What a result cannot tell you

- Uncertain is a common result for real photographs. Shared copies usually lose their camera details, so a missing detail tells you little either way.
- The score does not show that a file is real or that it was made up. Use it to decide what to look at next, not to end the work.

