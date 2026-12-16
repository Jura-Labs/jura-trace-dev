<script lang="ts">
  import PageHeader from '$lib/components/ui/PageHeader.svelte';
</script>

<PageHeader title="Questions from journalists and human-rights defenders" description="For newsrooms, fact-checkers, freelance journalists, human-rights documenters and NGOs." />

<div class="earth-line mb-8" role="separator" aria-hidden="true"></div>

<nav aria-label="On this page" class="mb-8">
  <p class="text-xs section-label mb-3">On this page</p>
  <ol class="space-y-1 text-sm list-decimal pl-6">
    <li><a href="#q1" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">Can I rely on a Check result?</a></li>
    <li><a href="#q2" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">What do High Trust, Uncertain, Low Trust and Inconclusive mean?</a></li>
    <li><a href="#q3" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">What can the AI check miss? What about AI-edited pictures, screenshots and scans?</a></li>
    <li><a href="#q4" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">What are the Examination Record and the PDF report, and how do I cite them?</a></li>
    <li><a href="#q5" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">Does Jura Trace follow the Berkeley Protocol?</a></li>
    <li><a href="#q6" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">Does it work offline, and on an ordinary laptop?</a></li>
    <li><a href="#q7" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">What leaves my computer, and which features are optional?</a></li>
    <li><a href="#q8" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">How do I keep a source or myself out of a picture I share?</a></li>
    <li><a href="#q9" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">What does signing a picture when I receive it record?</a></li>
    <li><a href="#q10" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">What do valid, invalid and unknown signer mean on a picture I receive?</a></li>
    <li><a href="#q11" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">Can I search for other copies of a picture, and what does that send?</a></li>
    <li><a href="#q12" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">Does it work on photos from budget phones, and on text in other languages?</a></li>
  </ol>
</nav>

<section id="q1" aria-labelledby="heading-q1" class="mb-10">
  <h2 id="heading-q1" class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    1. Can I rely on a Check result?
  </h2>
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      A result gives you signals to weigh. It does not give certainty and it does not decide anything for you. No check can show for certain that a picture is genuine, and no check can show for certain that it is not. A High Trust result means the checks found nothing to flag. It does not mean the picture is real. A low result can come from ordinary processing, because platforms recompress, resize and strip details from pictures. Use a result alongside your own sourcing and judgement.
    </p>
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      If a result looks wrong, tell us through Feedback in the menu, or email feedback@juralabs.org. Nothing is sent automatically, and your file is not sent unless you choose to attach it.
    </p>
</section>

<section id="q2" aria-labelledby="heading-q2" class="mb-10">
  <h2 id="heading-q2" class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    2. What do High Trust, Uncertain, Low Trust and Inconclusive mean?
  </h2>
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      A Check ends in one of four bands, with a combined signal score shown as "NN out of 100".
    </p>
    <ul class="list-disc pl-6 space-y-2 text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      <li><strong class="text-text-light dark:text-text-dark font-semibold">High Trust (70 to 100).</strong> The checks found nothing that suggests editing or AI generation, and at least one positive sign, such as camera details or valid Content Credentials from a signer on a trust list. It does not mean the picture is real. If a check you asked for does not finish, a result that would have been High Trust is held at Uncertain, and the result says so.</li>
      <li><strong class="text-text-light dark:text-text-dark font-semibold">Uncertain (40 to 69).</strong> Mixed or limited evidence. This is a common result for real photographs, especially edited, cropped or compressed ones. It does not mean the picture was made with AI. Look closer.</li>
      <li><strong class="text-text-light dark:text-text-dark font-semibold">Low Trust (0 to 39).</strong> Several checks found signs of editing or AI generation. It is a reason to look closer, not a finding that AI made the picture.</li>
      <li><strong class="text-text-light dark:text-text-dark font-semibold">Inconclusive.</strong> The main checks could not run, so the score says little.</li>
    </ul>
</section>

<section id="q3" aria-labelledby="heading-q3" class="mb-10">
  <h2 id="heading-q3" class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    3. What can the AI check miss? What about AI-edited pictures, screenshots and scans?
  </h2>
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      It can miss things, and it can be wrong the other way too.
    </p>
    <ul class="list-disc pl-6 space-y-2 text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      <li>AI-edited photographs may not be detected.</li>
      <li>A picture altered on purpose to fool the check can defeat it.</li>
      <li>On MNW, a public benchmark, it put about two-thirds of AI images from tools it has never seen at Low Trust, and none at High Trust.</li>
      <li>A screenshot or scan of an AI image has its AI check set aside, so the result ends at Uncertain, not Low Trust. A screenshot, a print or a photo of a screen also removes Content Credentials and camera details.</li>
      <li>Small images (around 640 pixels on the long side) are checked less thoroughly, so fewer AI images are found.</li>
      <li>Camera details can be copied from a real photograph into an AI image, which can then reach High Trust.</li>
      <li>Stock photographs are the real pictures most likely to be flagged as AI.</li>
    </ul>
</section>

<section id="q4" aria-labelledby="heading-q4" class="mb-10">
  <h2 id="heading-q4" class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    4. What are the Examination Record and the PDF report, and how do I cite them?
  </h2>
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      After a Check, the Save evidence menu offers three things.
    </p>
    <ul class="list-disc pl-6 space-y-2 text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      <li><strong class="text-text-light dark:text-text-dark font-semibold">The PDF report</strong> (Short or Full). It holds the band, the combined signal score, the check mode, a summary of each check, camera details, any Content Credentials details, the Jura Trace version, and the date and time of the Check. You can add an analyst declaration (name, organisation, case reference, date), which appears at the top.</li>
      <li><strong class="text-text-light dark:text-text-dark font-semibold">The case ZIP.</strong> The result data (JSON), method notes and the pictures from the checks. It does not copy your original file, so add that yourself.</li>
      <li><strong class="text-text-light dark:text-text-dark font-semibold">The Examination Record.</strong> A signed record of the checks run on one file, saved as a ZIP. A HOW-TO-CHECK.txt inside explains how anyone can confirm, with OpenSSL and without Jura Trace, that it has not been altered. It is signed with a key made on your computer, so it shows the record is unchanged. It does not show who made it.</li>
    </ul>
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      No report makes a result legal evidence, and Jura Trace gives no format for citing one. What you can say accurately is what the report carries: Jura Trace and its version, the check mode, the date and time, the band and "NN out of 100". The result screen also shows the file's name, size and SHA-256, so note the SHA-256 and keep the original file, the PDF report and the Examination Record together, with copies outside this computer. Describe the result as signals, as above.
    </p>
</section>

<section id="q5" aria-labelledby="heading-q5" class="mb-10">
  <h2 id="heading-q5" class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    5. Does Jura Trace follow the Berkeley Protocol?
  </h2>
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      Help has a page that sets Jura Trace's features beside the Berkeley Protocol on Digital Open Source Investigations (published by the UN Human Rights Office and the Human Rights Center at UC Berkeley School of Law). It covers chain of custody, content integrity, methodology documentation, analyst accountability, privacy and security, and keeping original evidence unchanged, and it gives a five step workflow for documentation.
    </p>
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      It is a mapping, not a certification. Jura Trace does not claim certification against the Protocol, and the Protocol is a framework, not a certification scheme. Jura Labs makes no legal representation that using Jura Trace will satisfy any court, tribunal or UN mechanism, so check your own requirements and ask your legal adviser. A few limits the page states plainly:
    </p>
    <ul class="list-disc pl-6 space-y-2 text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      <li>Jura Trace has no user accounts, so it does not record who did the work. Note that in your own records.</li>
      <li>The activity log links each entry to the one before with a SHA-256 hash. That shows careless edits, not deliberate ones by someone with access to the database, so keep copies of your exports elsewhere.</li>
      <li>A PDF report laid out to follow the Protocol is planned but not available yet.</li>
    </ul>
</section>

<section id="q6" aria-labelledby="heading-q6" class="mb-10">
  <h2 id="heading-q6" class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    6. Does it work offline, and on an ordinary laptop?
  </h2>
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      Analysis runs on your own computer, with no account, and it needs no internet connection. Without a connection you can still check and sign files.
    </p>
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      Settings, Network access, has two modes. Enhanced is the default. Standard turns off the automatic update check, the weather lookup, scheduled checks of Watched Locations, fetching Content Credentials kept online, and reverse image search. In Standard mode, signing asks before it adds a trusted time-stamp. Things you start yourself still connect, such as checking for updates by hand, checking a web address and "Check now" in Watched Locations.
    </p>
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      Jura Trace is designed for computers with 8 GB of memory and needs no graphics card. It runs on macOS 13 or later (Apple silicon), Windows 10 or later, and Linux (Ubuntu 22.04 or later). If you also run the command line server `jura-trace-api` while the app is open, it starts a second analysis engine, which an 8 GB laptop may not have the memory for. Large photos use less memory in v1.3.0 than before.
    </p>
</section>

<section id="q7" aria-labelledby="heading-q7" class="mb-10">
  <h2 id="heading-q7" class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    7. What leaves my computer, and which features are optional?
  </h2>
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      Your files and results stay on your computer unless you choose a feature that sends something. Jura Trace has no telemetry, no usage analytics and no crash reporting, and it needs no account. The connections it can make are optional or started by you, and Settings, Privacy and network, keeps a Network activity list of every one (what it was for, the site, what was sent and the result).
    </p>
    <ul class="list-disc pl-6 space-y-2 text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      <li><strong class="text-text-light dark:text-text-dark font-semibold">Update check.</strong> In Enhanced mode, at most once a day at launch. The address names your operating system, processor, install type and version. It carries no identifier and no file.</li>
      <li><strong class="text-text-light dark:text-text-dark font-semibold">Time-stamp when you sign.</strong> A hash of the signature goes to DigiCert's time-stamp service, never the file. The request is plain HTTP, so someone watching the network can see that this computer signed something, and when, but not what. If that matters, sign without a time-stamp (Standard mode asks), or sign on a network you trust.</li>
      <li><strong class="text-text-light dark:text-text-dark font-semibold">A web address you check.</strong> The file is fetched from your device.</li>
      <li><strong class="text-text-light dark:text-text-dark font-semibold">Weather lookup.</strong> Only when you press the button. It sends the picture's GPS position and date to the Open-Meteo archive. Opening the map sends the location to OpenStreetMap.</li>
      <li><strong class="text-text-light dark:text-text-dark font-semibold">Watched Locations.</strong> Downloads the image addresses you list, while the app is open.</li>
      <li><strong class="text-text-light dark:text-text-dark font-semibold">Content Credentials kept online.</strong> In Enhanced mode only. Whoever runs that address can see that someone opened the file.</li>
      <li><strong class="text-text-light dark:text-text-dark font-semibold">Reverse image search.</strong> Only when you ask, with your own Google key (<a href="#q11" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">question 11</a>).</li>
    </ul>
</section>

<section id="q8" aria-labelledby="heading-q8" class="mb-10">
  <h2 id="heading-q8" class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    8. How do I keep a source or myself out of a picture I share?
  </h2>
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      Three choices change what a shared picture carries. None of them is a guarantee, so read the limits.
    </p>
    <ul class="list-disc pl-6 space-y-2 text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      <li><strong class="text-text-light dark:text-text-dark font-semibold">Leave the watermark off.</strong> Jura Trace adds an invisible watermark only when you ask, file by file. Leave it off for any picture that must not be traceable to you or to a source. The mark is a random ID with no name in it, but this computer's register links the ID to the file, and anyone with the open TrustMark reader can read the ID.</li>
      <li><strong class="text-text-light dark:text-text-dark font-semibold">Leave out the location and camera serial number when you sign.</strong> When a picture carries where it was taken or a camera's serial number, the signing panel offers to leave them out of the signed copy. The switch is off unless you turn it on. It leaves out the GPS block, camera and lens serial numbers, the camera owner's name and the maker note, in EXIF and XMP. Your original is not changed, and the credential records that metadata was removed. Not covered: place names in captions or keywords, the file name, and anything inside Content Credentials the file already carried. For the evidence copy, leave the switch off, because the location is often the point.</li>
      <li><strong class="text-text-light dark:text-text-dark font-semibold">Check the name you sign as.</strong> Signing records the organisation name set in Settings, Signing mode. A new install signs as "Jura Trace Local Signing" until you set one. The name is your own statement and nobody checks it.</li>
    </ul>
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      Reverse image search is a fourth case: it sends a copy of the picture to Google, so do not use it on a picture that could put a source at risk (<a href="#q11" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">question 11</a>).
    </p>
</section>

<section id="q9" aria-labelledby="heading-q9" class="mb-10">
  <h2 id="heading-q9" class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    9. What does signing a picture when I receive it record?
  </h2>
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      You can sign a copy of a file when it reaches you. On the Protect page, import the file, choose Sign and fill in the panel, which asks whether you created the content or are re-distributing existing content. Jura Trace saves a signed copy beside the original and never overwrites the original. If the file already carried Content Credentials, they are kept as its parent record.
    </p>
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      The credential records the signer name you set, the time of signing, a hash of the content, the tool and its version, and what you declared in the panel. If the file changes afterwards, a Check shows the signature failing.
    </p>
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      It does not record when or how you received the file, who made it, or whether what it shows is true. Other tools will show your signer as untrusted or unknown (question 10 explains why). Keep the original with the signed copy.
    </p>
</section>

<section id="q10" aria-labelledby="heading-q10" class="mb-10">
  <h2 id="heading-q10" class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    10. What do valid, invalid and unknown signer mean on a picture I receive?
  </h2>
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      Check reads any Content Credentials in the file. Most pictures have none, real or AI-made, and many platforms remove them on upload, so "Not found" says nothing either way. When it finds some, the status is one of these.
    </p>
    <ul class="list-disc pl-6 space-y-2 text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      <li><strong class="text-text-light dark:text-text-dark font-semibold">Signature valid.</strong> The file still matches what was signed. It does not show the content is true. If the signer is on the C2PA or Interim trust list, that counts as a positive sign. A signer on no trust list, which is the usual case for a signer using a certificate made on their own computer, counts for nothing. Check shows it with its own seal, never the green one, and attributes the claims to the signer ("The signer says"). That is an unknown signer. It does not mean the credential is false, and Jura Trace does not check who the signer is.</li>
      <li><strong class="text-text-light dark:text-text-dark font-semibold">Signature failed.</strong> The file or the signature no longer matches. That means the file changed after signing or the credential is damaged. Re-saving or converting a file can do this, so it does not show deliberate editing. A failed credential holds the result at Uncertain at most.</li>
      <li><strong class="text-text-light dark:text-text-dark font-semibold">Could not be read.</strong> The credentials could not be read. This is reported as unreadable, not as none.</li>
      <li><strong class="text-text-light dark:text-text-dark font-semibold">Declares AI.</strong> If the credentials say AI was used, that counts against the score.</li>
    </ul>
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      Jura Trace does not contact certificate authorities. It checks any certificate status response stored in the file, and otherwise says it did not check whether the certificate was withdrawn.
    </p>
</section>

<section id="q11" aria-labelledby="heading-q11" class="mb-10">
  <h2 id="heading-q11" class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    11. Can I search for other copies of a picture, and what does that send?
  </h2>
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      Yes, with your own Google Cloud Vision key, saved in Settings, Reverse image search, and kept in your operating system's key store. Jura Trace ships no key and Jura Labs does not see your searches. It works only in Enhanced mode, and only for an image file on your computer.
    </p>
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      Choose Search with Google under the result. Jura Trace asks before every search and sends nothing until you choose "Send to Google and search". It sends a copy of the picture to Google under your Google account, after removing the location, camera serial numbers and Content Credentials from the copy. The picture itself, any caption, the time it was taken and the camera model still go. If the details cannot be removed, nothing is sent. Google's terms apply, and Google may charge your account. Jura Trace allows 50 searches a day, up to 7 MB per image, and HEIC and AVIF files cannot be searched.
    </p>
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      Results list pages where Google found the same picture, part of it or similar ones. They show where else a picture appears. They do not show whether it is real or who made it, and they do not change the score. If the picture is confidential, unpublished or could put someone at risk, do not search with it.
    </p>
</section>

<section id="q12" aria-labelledby="heading-q12" class="mb-10">
  <h2 id="heading-q12" class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    12. Does it work on photos from budget phones, and on text in other languages?
  </h2>
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      <strong class="text-text-light dark:text-text-dark font-semibold">Phones.</strong> The false alarm rate for photos from phones common in the Global Majority (Tecno, Infinix, Samsung A-series, Xiaomi Redmi, Realme C) has not been measured family by family at this release, and Help says so. If a photo from one of these devices reads Uncertain or lower, do not rely on that result alone as evidence of AI generation. Open the rows under the result and see which checks drove it. Many budget phones never write the camera's maker note, and shared copies usually lose their camera details, so a missing detail tells you little either way.
    </p>
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      <strong class="text-text-light dark:text-text-dark font-semibold">Languages.</strong> Jura Trace checks pictures and does not say whether text was written by AI. The methods that can run privately on your own computer wrongly flag human writing far too often, or miss most text from current AI systems, and this is worst for short, translated and non-English text. For a PDF, Jura Trace reads any Content Credentials, which can show who signed the file and whether they declared AI use, and shows what the file says about itself, such as the software that made it and its dates. Anyone who edits the file can change those details.
    </p>
</section>
