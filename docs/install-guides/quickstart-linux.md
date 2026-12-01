# Jura Trace Quick Start (Linux)

## Install (1 minute)

You need Ubuntu 22.04 or later, or a distribution of the same age. Ubuntu 20.04 is not supported.

### AppImage (works on most distributions)

1. Download `JuraTrace-X.Y.Z-Linux-x86_64.AppImage` from the [latest release](https://github.com/Jura-Labs/jura-trace/releases/latest).
2. Make it executable and run it:

```bash
chmod +x JuraTrace-X.Y.Z-Linux-x86_64.AppImage
./JuraTrace-X.Y.Z-Linux-x86_64.AppImage
```

### Debian and Ubuntu (.deb)

```bash
sudo apt install ./JuraTrace-X.Y.Z-Linux-x86_64.deb
```

Linux downloads are not signed. Check them against `SHA256SUMS.txt` as described in [verifying your download](./verify-downloads.md).

## Check your first image (1 minute)

1. The first screen asks whether to allow online features. Choose, then click **Try a sample image**.
2. Jura Trace checks a practice image and explains what its result shows. Links under the note open three more practice images.
3. To check your own file, click **Verify** and drop a JPEG, PNG, TIFF, WebP, HEIC or AVIF image onto the panel.
4. Read the headline: **High Trust**, **Uncertain**, **Low Trust**, or **Inconclusive** when too few checks could run. "Uncertain" often means a file was re-saved or forwarded, not that it is fake.

The first check after starting the app can take up to a minute and a half longer while the analysis engine starts.

## Sign your own photos (1 minute)

1. Click **Protect**.
2. Drop JPEG, PNG, TIFF or WebP files onto the panel.
3. Select a file and click **Sign**. Jura Trace saves a signed copy next to the original.

Signing uses Local Signing: a certificate made on your computer. Other tools may show the signer as "untrusted" because that certificate is not on a shared trust list. The signature is still valid.

## Next

- [Getting Started](../user-guide/getting-started.md), the full guide
- [Verifying your download](./verify-downloads.md)
- [Linux requirements and troubleshooting](./linux-requirements.md)
- The in-app **Help** pages

---

*Jura Trace, from Jura Labs CIC (UK). AGPL-3.0-or-later. Your files are checked on your computer and are not uploaded.*
