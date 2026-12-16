<script lang="ts">
  import PageHeader from '$lib/components/ui/PageHeader.svelte';
</script>

<PageHeader title="What a picture can and cannot tell you" description="What a file carries, what sharing removes, and what that means for each part of a Check result." />

<div class="earth-line mb-8" role="separator" aria-hidden="true"></div>

<p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">A photo that reaches you through a chat app is rarely the file the camera saved. It is usually a smaller copy with most of its details removed. This page explains what a file can carry, what is lost on the way, and how that changes what a Check can show you.</p>

<nav aria-label="On this page" class="mb-8">
  <p class="text-xs section-label mb-3">On this page</p>
  <ul role="list" class="space-y-1 text-sm">
    <li><a href="#what-a-file-carries" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">What can a picture file carry?</a></li>
    <li><a href="#what-sharing-removes" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">What happens when a picture is shared?</a></li>
    <li><a href="#each-part-of-the-result" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">What does that mean for each part of the result?</a></li>
    <li><a href="#other-content" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">What about PDFs, video and audio?</a></li>
    <li><a href="#what-still-helps" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">What can I do when the details are gone?</a></li>
  </ul>
</nav>

<section id="what-a-file-carries" aria-labelledby="heading-what-a-file-carries" class="mb-10">
  <h2 id="heading-what-a-file-carries" class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    What can a picture file carry?
  </h2>
  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">Besides the picture itself, a file straight from a camera or an editing app can carry several kinds of information.</p>
  <ul class="list-disc pl-6 space-y-2 text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    <li><strong class="font-medium">Camera details.</strong> The camera make and model, when the photo was taken, the exposure settings, sometimes the location, and the software that last saved it. None of this is signed, and free tools can rewrite all of it.</li>
    <li><strong class="font-medium">A statement of how it was made.</strong> Some AI tools write a field into the file's metadata saying the picture was made with AI. Like camera details, it is easy to add or remove. When the file's IPTC digital source type, or the creator tool its XMP names, says AI made it, Jura Trace counts that in the result. Other AI labels, such as China's AI content label and the IPTC AI system fields, are shown in File details and never change the score or the band. A missing label tells you nothing.</li>
    <li><strong class="font-medium">Content Credentials.</strong> A signed record that some cameras and editing tools attach to a picture. It records who signed, when, the tool used, and what the signer declared about how the picture was made. Because it is signed, a change to the file after signing shows as a failed signature when the file is checked.</li>
    <li><strong class="font-medium">An invisible watermark.</strong> A pattern hidden in the pixels. The Protect page can add one, and Check looks for that kind.</li>
  </ul>
  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">Even a full set of details describes the file, not the scene. Content Credentials record who signed and what they declared. They do not show whether what the picture shows is true.</p>
</section>

<section id="what-sharing-removes" aria-labelledby="heading-what-sharing-removes" class="mb-10">
  <h2 id="heading-what-sharing-removes" class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    What happens when a picture is shared?
  </h2>
  <ul class="list-disc pl-6 space-y-2 text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    <li><strong class="font-medium">Messaging apps</strong> usually send a new, smaller copy of a photo, saved again at a lower quality. The camera details and any Content Credentials are usually removed on the way. Many apps send the file unchanged if you send it as a document or file instead of as a photo.</li>
    <li><strong class="font-medium">Social media platforms</strong> make their own resized copy when a picture is uploaded, and usually remove the metadata. Some read Content Credentials at upload to show a label beside the post. A label on the page is not the same as credentials in the file you download.</li>
    <li><strong class="font-medium">Websites and content systems</strong> often make several resized copies of each upload. Those copies often lose Content Credentials, even when the original upload keeps them. Some image services can keep them when they are set up to.</li>
    <li><strong class="font-medium">A screenshot</strong> is a new picture. It carries none of the original's camera details or Content Credentials.</li>
  </ul>
  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">So a picture with no camera details and no Content Credentials is the normal state of a shared copy. On its own, that tells you nothing about where it came from or whether it was edited.</p>
</section>

<section id="each-part-of-the-result" aria-labelledby="heading-each-part-of-the-result" class="mb-10">
  <h2 id="heading-each-part-of-the-result" class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    What does that mean for each part of the result?
  </h2>
  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">A Check result opens with four rows: Content Credentials, Signs of editing, Signs of AI and File details. Each is affected by sharing in its own way.</p>

  <h3 class="text-sm font-semibold text-text-light dark:text-text-dark mb-2">Content Credentials</h3>
  <ul class="list-disc pl-6 space-y-2 text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    <li>"Not found" is the usual reading for a shared copy. Most files have none, so it tells you nothing either way.</li>
    <li>When a JPEG has neither Content Credentials nor camera details, the result says it looks like a shared copy and suggests asking the sender for the original file, or for the photo sent as a document.</li>
    <li>When credentials are not found, the result lists other clues one by one, such as a Jura Trace watermark or a match in your own library. They are never added up into an answer.</li>
    <li>A Jura Trace watermark usually survives saving again as a JPEG and resizing. It is often lost with heavier cropping, rotation or a screenshot. A missing watermark tells you nothing.</li>
  </ul>

  <h3 class="text-sm font-semibold text-text-light dark:text-text-dark mb-2">File details</h3>
  <ul class="list-disc pl-6 space-y-2 text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    <li>A file with little or no camera information reads Inconclusive, not Flagged, because shared copies usually lose their camera details.</li>
    <li>Camera details that are present are easy to change, so they are leads, not a record.</li>
    <li>A picture can reach High Trust only with a positive sign: a camera maker's note in the metadata, valid Content Credentials from a signer on a trust list or from this computer's own signing, or a known camera make and model with the exposure details a camera records. A shared copy has usually lost all of these, so it is held at Uncertain at most, however its other checks read. Uncertain is a common result for real photographs.</li>
  </ul>

  <h3 class="text-sm font-semibold text-text-light dark:text-text-dark mb-2">Signs of editing</h3>
  <ul class="list-disc pl-6 space-y-2 text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    <li>Every time a picture is saved again, its compression changes. On its own, error level analysis cannot tell an edited image from one that was simply saved again.</li>
    <li>Several rounds of compression can raise the error levels evenly across the whole picture, which makes an edited area harder to see.</li>
    <li>Error level analysis runs on JPEG files only.</li>
    <li>When error level analysis and the AI check find nothing, but noise analysis or copy-move flags something, Jura Trace gives those two findings less weight, because heavy compression often causes them.</li>
  </ul>

  <h3 class="text-sm font-semibold text-text-light dark:text-text-dark mb-2">Signs of AI</h3>
  <ul class="list-disc pl-6 space-y-2 text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    <li>Sharing makes most pictures smaller. On small copies the AI check finds fewer AI images, because some measures have little to work with. A small image that is not flagged has been checked less thoroughly.</li>
    <li>In the v1.3.0 test of real photographs sent through chat apps, few were put at Low Trust: none of the Signal copies, and under 1% of the Telegram and WhatsApp copies. The test sets are small, so these figures are indicative.</li>
    <li>AI images that have been through phone and chat-app processing have not yet been measured. There is no figure for how many are still flagged after sharing.</li>
    <li>For screenshots and scans, the AI checks are set aside, because they often get these wrong, and the row says so.</li>
    <li>When a file's own Content Credentials or metadata say AI was used, the row is flagged. Sharing usually removes those statements too, so their absence says nothing.</li>
  </ul>
  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">See also: <a href="/help/verify#reading-results" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">Reading the results</a>, <a href="/help/model-cards" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">Model cards</a>.</p>
</section>

<section id="other-content" aria-labelledby="heading-other-content" class="mb-10">
  <h2 id="heading-other-content" class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    What about PDFs, video and audio?
  </h2>
  <ul class="list-disc pl-6 space-y-2 text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    <li><strong class="font-medium">PDF files</strong> get no score. Jura Trace checks the file's structure and recorded history and reads any Content Credentials. The File details row shows what the PDF says about itself: the software it names as its creator and producer, its dates, its PDF version and its number of pages. A PDF that names an AI image tool as that software is put at Low Trust. The image checks do not run, and images inside the PDF are not examined. What a PDF records about itself, such as the software that made it, can be changed by anyone who edits the file.</li>
    <li><strong class="font-medium">MP4 and MOV video, and M4A audio,</strong> get Content Credentials only and no score. Jura Trace does not look at the pictures or listen to the sound. Most video and audio shared through messaging apps or social media arrives with its Content Credentials removed, so finding none tells you nothing about the recording itself.</li>
    <li>Jura Trace is a C2PA Conformant Validator for JPEG, PNG, TIFF and WebP. That listing does not cover PDF, video or audio.</li>
  </ul>
  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">See also: <a href="/help/verify#video-and-audio" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">File scope</a>, <a href="/help/verify#pdf-content-credentials" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">Content Credentials in PDF files</a>.</p>
</section>

<section id="what-still-helps" aria-labelledby="heading-what-still-helps" class="mb-10">
  <h2 id="heading-what-still-helps" class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    What can I do when the details are gone?
  </h2>
  <ol class="list-decimal pl-6 space-y-2 text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    <li>Ask the sender for the original file, or for the photo sent as a document, which many apps send unchanged. Then Check that file.</li>
    <li>Look for earlier or larger copies, which may still carry their Content Credentials. Reverse image search can find them on the web, but you choose whether to send the image to Google.</li>
    <li>If the picture may be one of yours, compare it with your own library on this computer.</li>
    <li>Read each row as a signal for a person to weigh. The original file, or the person who made it, is still the best source.</li>
  </ol>
  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">See also: <a href="/help/use-cases" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">Checking pictures in your work</a>.</p>
</section>
