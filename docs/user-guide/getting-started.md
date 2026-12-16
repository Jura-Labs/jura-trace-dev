---
title: "Getting Started with Jura Trace"
description: "Install Jura Trace, check a practice image, read the result, pass it on, and sign your own files."
last-updated: 1 December 2026
status: published
---

# Getting Started with Jura Trace

Jura Trace checks photos on your own computer. It reads a photo's Content
Credentials and looks for signs of editing and AI generation, then shows you
the evidence. The decision stays with you. It can also sign your own photos
so that other people can see where they came from.

Your files are checked on your computer and are not uploaded. A few
optional features use the internet; [What Jura Trace sends over the
network](#what-jura-trace-sends-over-the-network) lists each one.

This guide covers version 1.3.0.

## Contents

1. [Install](#install)
2. [The first screen](#the-first-screen)
3. [Check a photo](#check-a-photo)
4. [Read the result](#read-the-result)
5. [Pass a result on](#pass-a-result-on)
6. [Sign your own photos](#sign-your-own-photos)
7. [What Jura Trace sends over the network](#what-jura-trace-sends-over-the-network)
8. [For developers](#for-developers)
9. [Where to go next](#where-to-go-next)

## Install

You need:

- macOS 13 or later on an Apple silicon Mac, Windows 10 or later, or Linux
  (Ubuntu 22.04 or later)
- Designed for computers with 8 GB of memory. No graphics card is needed.

Nothing else. There is no model to download and no service to start.

Download the installer for your computer from the
[latest release](https://github.com/Jura-Labs/jura-trace/releases/latest),
then follow the short guide for your platform:

- [macOS](../install-guides/quickstart-macos.md)
- [Windows](../install-guides/quickstart-windows.md)
- [Linux](../install-guides/quickstart-linux.md)

To check that your download is the one Jura Labs published, see
[verifying your download](../install-guides/verify-downloads.md).

## The first screen

The first time you open Jura Trace, one screen asks one question: whether to
allow online features.

- **Allow online features.** Jura Trace checks for updates once a day and
  can look up historical weather for a photo.
- **Stay offline.** No automatic update check and no weather lookup. You can
  still check for updates by hand.

You can change this at any time in **Settings**, under Network Access.

Then choose **Try a sample image** or **Start with my own file**. We
suggest the sample image first, so you see what a result looks like before
you check something that matters.

The first check after starting the app can take up to a minute and a half
longer than usual, while the analysis engine starts in the background. This
is expected.

## Check a photo

### With a practice image

Jura Trace comes with four practice images. **Try a sample image** opens the
first one: an image made with OpenAI's image model that carries valid
Content Credentials. A note above each result says what the image is and
what it shows. Links under the note open the other three:

| Practice image | What it shows |
|---|---|
| AI image with Content Credentials | A valid credential tells you where an image came from, not that it is a real photograph |
| Re-saved photo | A real photo, made smaller and re-saved the way a messaging app would. Re-saving weakens the signals the checks rely on, so "Uncertain" here does not mean fake |
| Camera photo | What a clean, camera-original file looks like |
| Photo signed with Jura Trace | The camera photo, signed in Local Signing mode |

Checks on practice images are left out of the counts on Home.

If you skipped the first screen's sample, the empty **Check** page has a
**Try a practice image** link.

### With your own file

1. Click **Check**.
2. Drop a photo onto the panel, or click it to choose a file.
3. Wait for the result. A Standard check takes about 15 seconds.

Jura Trace checks JPEG, PNG, TIFF, WebP, HEIC and AVIF images. It also reads
PDF files, read only: it checks their structure, their recorded history and
any Content Credentials, but the image checks do not run on them. It does not
check video or audio files, or other documents. The in-app **Help** page
"Format Support" shows which checks run on each format.

You can also paste the address of an image on the web, in the **URL** tab.
Jura Trace downloads that image and checks it on your computer.

**Standard or Deep.** Standard runs the main checks. Deep adds more checks
and takes about a minute. Use Deep for anything you will act on or write
about.

## Read the result

The result has a headline, a score from 0 to 100, and the evidence behind
it.

| Headline | What it means |
|---|---|
| **High Trust** | The checks found nothing that suggests editing or AI generation |
| **Uncertain** | The evidence is mixed. This often means the file was re-saved, screenshotted or sent through a messaging app, not that it is fake |
| **Low Trust** | The checks found strong signs of editing or AI generation, or the file's own Content Credentials say it was made with AI |
| **Inconclusive** | Too few checks could run to say anything useful |

Under the headline, a short line says what the result rests on: Content
Credentials, the forensic checks, or both. If something held the score down,
such as a small image or the file's own label saying it was made with AI, a
line says so in plain words.

**Content Credentials.** These are signed records inside the file that say
who made it and how. When a file has valid credentials, the result shows who
signed them and whether that signer is on a recognised trust list. A valid
credential tells you where a file came from. It does not prove the picture
shows something real.

**No Content Credentials.** Most images have none, real or AI-made.
Credentials are often removed when an image is shared, so their absence
tells you nothing either way.

**Checks that did not run.** If a check could not run, the result names it
under "Not checked". A score worked out without some checks is weaker
evidence, and the result says so.

Jura Trace gives you a second opinion, not a verdict. Use it alongside your
other verification steps. The in-app **Help** page "How Analysis Works" explains every check and how the score is worked out.

## Pass a result on

The buttons under a result save it in three ways:

- **Export PDF** saves a readable report of the result.
- **Export Case** saves the result and its evidence together, for your own
  records.
- **Examination Record** saves a signed, tamper-evident record of the
  checks that ran. Someone else can check that it has not been changed, using
  OpenSSL rather than Jura Trace. See
  [Examination Record](../VERIFICATION_RECORD.md) for what it contains and
  how to check one.

An Examination Record shows which checks ran and what they found. It does
not say whether the picture shows what really happened.

## Sign your own photos

Signing adds Content Credentials to your own photo, so that anyone who
checks it can see who signed it and when, and whether it has changed since.

1. Click **Protect**.
2. Drop JPEG, PNG, TIFF or WebP files onto the panel.
3. Select a file. The panel shows what will be written into it, including
   your signing certificate's fingerprint.
4. Click **Sign**. Jura Trace saves a signed copy next to the original. The
   original is never changed.

**Local Signing.** Jura Trace signs with a certificate made on your own
computer. The signature is valid, and any tool that reads Content
Credentials can read it. Other tools may show the signer as "untrusted",
because your certificate is not on a shared trust list. That does not mean
the signature failed. The in-app **Help** page "Local and Conformant
Signing" explains when this matters.

**Trusted timestamp.** A trusted timestamp records when you signed, and lets
the signature be checked after your certificate expires. Getting one sends a
hash of the signature to DigiCert's timestamp service. No file content is
sent. If you chose **Stay offline**, Jura Trace asks before your first
signing whether to get one, and remembers your answer. With online
features on, every signature gets one.

## What Jura Trace sends over the network

Nothing you open, check or sign is uploaded. Jura Trace makes these network
calls, each one either something you asked for or something you can turn
off:

| Call | When | Can you turn it off? |
|---|---|---|
| Update check | Once a day at startup, and when you press Check for Updates. It names your operating system, processor, install type and version, and nothing else | Yes: Stay offline (Standard network mode) |
| Trusted timestamp | When you sign. Sends a hash of the signature, not the file | Yes, when you stay offline: Jura Trace asks before your first signing, and you can change the answer in Settings, Network Access. With online features on, every signature gets a timestamp |
| A web address you paste | When you check an image by URL | Only happens when you ask |
| Weather lookup | When a photo states a time and place, for one check | Yes: Stay offline (Standard network mode) |

The project's [README](../../README.md) keeps the full list, with the
addresses each call goes to.

## For developers

Every installer also includes the `jura` command-line client and
`jura-trace-api`, which runs the same checks without the window.

- [Command-line quick start](../CLI_QUICKSTART.md)
- [REST API reference](../API_WRAPPER.md)

## Where to go next

- [Check guide](./verify-guide.md): more on reading results
- [Protect guide](./protect-guide.md): signing in more depth
- [Protecting your own pictures](./protect-your-own-pictures.md): seven steps
  for photographers and other creators
- [Troubleshooting](./troubleshooting.md): if something will not run
- The in-app **Help** pages, which describe this exact version
