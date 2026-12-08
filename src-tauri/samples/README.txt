Jura Trace - Practice Images
============================

Four files that show what each kind of result looks like, so you can
recognise them before checking your own pictures. Open Check and drop each
file in. Results depend on the model versions in your build.

1. camera-photo.jpg
   A photo taken on a Google Pixel 8 in February 2025. Location and serial
   metadata were removed; the camera details were kept.
   Expected result: High Trust. Camera metadata present, no sign of
   editing or AI.

2. ai-generated-openai.png
   An image made with OpenAI's image model. It carries valid C2PA Content
   Credentials issued by the OpenAI Media Service API (8 June 2026) that
   declare it as made by AI.
   Expected result: Low Trust. The AI check reads it as AI-generated, and
   the Content Credentials say it was made with AI.
   The lesson: a valid Content Credential shows where an image came from,
   not that it is a photograph of a real scene. Here the credential is
   valid and it tells you the image was made with AI.

3. resaved-uncertain.jpg
   The camera photo above, made smaller and re-saved the way a messaging
   app or social platform would, with its metadata removed.
   Expected result: Uncertain. Re-saving weakened the signals the checks
   rely on.
   The lesson: "Uncertain" is not a finding against the picture. It often
   means the file was re-saved, cropped, screenshotted or forwarded through
   a messaging app. Where you can, check the original file.

4. jura-trace-signed.jpg
   The camera photo, signed with Jura Trace in Local Signing mode (the
   Protect tab).
   Expected result: High Trust, with Jura Trace Content Credentials shown.
   Other tools may mark the signer "untrusted" because the certificate is
   not on a shared trust list. That is expected in Local Signing mode and
   does not mean the signature failed.

Provenance and licence
----------------------
The AI image was generated via OpenAI; the output is owned by the generator
under OpenAI's terms and is used here with permission. The camera photo is
shared under CC0-1.0. No identifiable private individual is the subject of
these images (the AI image shows people made by AI).
