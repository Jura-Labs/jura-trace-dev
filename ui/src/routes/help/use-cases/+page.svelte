<script lang="ts">
  import PageHeader from '$lib/components/ui/PageHeader.svelte';
</script>

<PageHeader title="Checking pictures in your work" description="Practical steps for newsrooms and fact-checkers, human-rights documenters, charities whose pictures are copied, creators and tipline teams." />

<div class="earth-line mb-8" role="separator" aria-hidden="true"></div>

<p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">A Check gives signals for a person to weigh. It does not decide whether a picture is true. Each guide below starts from a situation, lists the steps, and says what a result cannot tell you.</p>

<nav aria-label="On this page" class="mb-8">
  <p class="text-xs section-label mb-3">On this page</p>
  <ul role="list" class="space-y-1 text-sm">
    <li><a href="#newsrooms" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">A picture arrives from a source. What do I do first?</a></li>
    <li><a href="#human-rights" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">I document abuses and must not alter the originals. How do I work?</a></li>
    <li><a href="#copied-pictures" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">Someone is using our pictures or our name. What can Jura Trace do?</a></li>
    <li><a href="#creators" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">I make pictures for a living. How do I record how mine were made?</a></li>
    <li><a href="#tiplines" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">Pictures arrive all day from many people. How do we work through them?</a></li>
  </ul>
</nav>

<section id="newsrooms" aria-labelledby="heading-newsrooms" class="mb-10">
  <h2 id="heading-newsrooms" class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    A picture arrives from a source. What do I do first?
  </h2>
  <h3 class="text-sm font-semibold text-text-light dark:text-text-dark mb-2">Steps</h3>
  <ol class="list-decimal pl-6 space-y-2 text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    <li>Drop the file on the Check page, or paste its web address on the URL tab.</li>
    <li>Start with Quick for a first look. Run Deep if the result is inconclusive.</li>
    <li>Read the band and the score, written "NN out of 100". Then open the rows under the result to see which checks drove it.</li>
    <li>Look at the Content Credentials. "Not found" says nothing either way, because most pictures have none and many platforms remove them.</li>
    <li>If you need to know where else the picture appears, you can search with your own Google key. That sends a copy of the picture to Google, so do not use it on a picture that could put a source at risk.</li>
    <li>Save evidence: the PDF report and the Examination Record. Note the SHA-256 on the result screen, and keep the original file, the report and the record together, with copies outside this computer.</li>
  </ol>
  <h3 class="text-sm font-semibold text-text-light dark:text-text-dark mb-2">What a result cannot tell you</h3>
  <ul class="list-disc pl-6 space-y-2 text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    <li>Uncertain is a common result for real photographs, especially edited, cropped or compressed ones. It does not mean the picture was made with AI.</li>
    <li>AI-edited photographs may not be detected, and a picture altered on purpose to fool the check can defeat it.</li>
    <li>No report makes a result legal evidence.</li>
  </ul>
  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">See also: <a href="/help/faq-journalists" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">Questions from journalists and human-rights defenders</a>.</p>
</section>

<section id="human-rights" aria-labelledby="heading-human-rights" class="mb-10">
  <h2 id="heading-human-rights" class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    I document abuses and must not alter the originals. How do I work?
  </h2>
  <h3 class="text-sm font-semibold text-text-light dark:text-text-dark mb-2">Steps</h3>
  <ol class="list-decimal pl-6 space-y-2 text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    <li>Keep the original exactly as you received it. Signing on the Protect page saves a signed copy beside the original and never overwrites it.</li>
    <li>Sign as early as you can. The credential records the signer name you set, the time of signing, a hash of the content, the tool and its version, and what you declared. It does not record when or how you received the file, who made it, or whether what it shows is true.</li>
    <li>For the evidence copy, leave the option to remove the location and camera serial numbers switched off, because the location is often the point.</li>
    <li>Leave the invisible watermark off for any picture that must not be traceable to you or to a source.</li>
    <li>Analysis runs on your own computer. Reverse image search and checking a web address connect to other sites, so avoid both for material from hostile or restricted places.</li>
    <li>Save the case file and the Examination Record, and keep copies of your exports somewhere else. The activity log links each entry to the one before with a SHA-256 hash. That shows careless edits, not deliberate ones by someone with access to the database.</li>
  </ol>
  <h3 class="text-sm font-semibold text-text-light dark:text-text-dark mb-2">What a result cannot tell you</h3>
  <ul class="list-disc pl-6 space-y-2 text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    <li>Jura Trace has no user accounts, so it does not record who did the work. Note that in your own records.</li>
    <li>The Berkeley Protocol page sets features beside the Protocol. It is a mapping, not a certification, and it is not legal advice. Ask your legal adviser about your own requirements.</li>
  </ul>
  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">See also: <a href="/help/berkeley-protocol" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">Berkeley Protocol</a>, <a href="/help/faq-journalists" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">Questions from journalists and human-rights defenders</a>.</p>
</section>

<section id="copied-pictures" aria-labelledby="heading-copied-pictures" class="mb-10">
  <h2 id="heading-copied-pictures" class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    Someone is using our pictures or our name. What can Jura Trace do?
  </h2>
  <h3 class="text-sm font-semibold text-text-light dark:text-text-dark mb-2">Steps</h3>
  <ol class="list-decimal pl-6 space-y-2 text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    <li>Sign your originals before you publish them. Keep the signed originals and your Jura Trace database, which holds your fingerprints and the watermark register.</li>
    <li>If you want a way to match copies later, add the invisible watermark before you sign. You choose it file by file. It usually survives saving again as a JPEG and resizing, and it is often lost with heavier cropping, rotation or a screenshot.</li>
    <li>List the addresses of images you have published in Watched Locations. It reports when credentials were removed or changed. It does not find new copies.</li>
    <li>When you find a copy, open it in Check. You can see whether its credentials are still there and whether a watermark matches. Fingerprints of the pictures in your library often still match after a resize, so you can compare the copy with your original.</li>
    <li>If you suspect a picture of your people or your brand was made with AI, a Check gives signals. A Low Trust result is a reason to look closer, not a finding that AI made the picture.</li>
  </ol>
  <h3 class="text-sm font-semibold text-text-light dark:text-text-dark mb-2">What a result cannot tell you</h3>
  <ul class="list-disc pl-6 space-y-2 text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    <li>Jura Trace does not search the web, has no takedown feature and gives no legal advice. If you need to make a claim, ask a professional adviser.</li>
    <li>Signing does not show that you made a picture. It records who signed, when, and whether the file changed afterwards.</li>
  </ul>
  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">See also: <a href="/help/faq-creative" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">Questions from the creative sector</a>.</p>
</section>

<section id="creators" aria-labelledby="heading-creators" class="mb-10">
  <h2 id="heading-creators" class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    I make pictures for a living. How do I record how mine were made?
  </h2>
  <h3 class="text-sm font-semibold text-text-light dark:text-text-dark mb-2">Steps</h3>
  <ol class="list-decimal pl-6 space-y-2 text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    <li>Sign each picture on the Protect page. The panel asks how it was made: a camera or scanner, people using software, people with help from AI, or made by AI. Nothing is pre-selected, and for the two AI answers you can name the tool. It is your statement, and Jura Trace records it without checking it.</li>
    <li>Set the organisation name in Settings, Signing mode. A new install signs as "Jura Trace Local Signing" until you set one.</li>
    <li>If you want to say you do not allow AI training, add that statement when you sign. It is a request, and anyone can ignore it.</li>
    <li>Add the invisible watermark before you sign if you want it, because a file that already has Content Credentials cannot be watermarked.</li>
    <li>Publish a copy, then open it in Check to see whether its credentials are still there. Many apps remove them, so keep your signed original.</li>
  </ol>
  <h3 class="text-sm font-semibold text-text-light dark:text-text-dark mb-2">What a result cannot tell you</h3>
  <ul class="list-disc pl-6 space-y-2 text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    <li>Other apps will read your signature and show your signer as untrusted or unknown. That is expected, and it does not mean the signature failed.</li>
    <li>Today Jura Trace signs JPEG, PNG, TIFF and WebP images.</li>
  </ul>
  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">See also: <a href="/help/faq-creative" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">Questions from the creative sector</a>, <a href="/help/protect" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">Protect</a>.</p>
</section>

<section id="tiplines" aria-labelledby="heading-tiplines" class="mb-10">
  <h2 id="heading-tiplines" class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    Pictures arrive all day from many people. How do we work through them?
  </h2>
  <h3 class="text-sm font-semibold text-text-light dark:text-text-dark mb-2">Steps</h3>
  <ol class="list-decimal pl-6 space-y-2 text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    <li>For a batch of files, use the Batch tab on the Check page.</li>
    <li>To hand files to a script or a form, use the <code class="font-mono text-xs">jura</code> command or the local API. The <code class="font-mono text-xs">jura</code> client sends a file to Jura Trace, waits for the analysis, prints the result and exits with a code a script can act on. The analysis runs on your own machine.</li>
    <li>A script can act on the exit code. The client exits 0 whenever an analysis was produced. With <code class="font-mono text-xs">--fail-on uncertain</code> it exits 20 for an uncertain or untrusted result, and 8 when there is no usable verdict.</li>
    <li>The batch route of the API takes at most 20 files per request and checks them one after another. A file that fails does not fail the rest.</li>
    <li>For checks a person has not chosen to keep, send <code class="font-mono text-xs">record=none</code>. No history row is written, and the audit log keeps one line saying a check was made, with no file name, path, hash, score or finding.</li>
    <li>Pass each result on as a signal for a person to weigh, with the band and "NN out of 100".</li>
  </ol>
  <h3 class="text-sm font-semibold text-text-light dark:text-text-dark mb-2">What a result cannot tell you</h3>
  <ul class="list-disc pl-6 space-y-2 text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
    <li>Uncertain is a common result for real photographs. Shared copies usually lose their camera details, so a missing detail tells you little either way.</li>
    <li>The score does not show that a file is real or that it was made up. Use it to decide what to look at next, not to end the work.</li>
  </ul>
  <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">See also: <a href="/help/verify" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">Check</a>.</p>
</section>
