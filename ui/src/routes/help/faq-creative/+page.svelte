<script lang="ts">
  import PageHeader from '$lib/components/ui/PageHeader.svelte';
</script>

<PageHeader title="Questions from the creative sector" description="For photographers, illustrators, small studios and cultural heritage bodies. Jura Trace works with images today." />

<div class="earth-line mb-8" role="separator" aria-hidden="true"></div>

<nav aria-label="On this page" class="mb-8">
  <p class="text-xs section-label mb-3">On this page</p>
  <ol class="space-y-1 text-sm list-decimal pl-6">
    <li><a href="#q1" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">Can Jura Trace stop AI companies using my pictures?</a></li>
    <li><a href="#q2" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">Does signing show that I made a picture?</a></li>
    <li><a href="#q3" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">Will other apps recognise my signature?</a></li>
    <li><a href="#q4" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">What is the invisible watermark for?</a></li>
    <li><a href="#q5" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">Can it find copies of my pictures?</a></li>
    <li><a href="#q6" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">Can it tell me if my credentials were removed?</a></li>
    <li><a href="#q7" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">Can it take copies down or help with a claim?</a></li>
    <li><a href="#q8" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">My signed picture lost its credentials after I uploaded it. Why?</a></li>
    <li><a href="#q9" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">Does it send my pictures anywhere?</a></li>
    <li><a href="#q10" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">Can I say my work was made with AI help?</a></li>
  </ol>
</nav>

<section id="q1" aria-labelledby="heading-q1" class="mb-10">
  <h2 id="heading-q1" class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    1. Can Jura Trace stop AI companies using my pictures?
  </h2>
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      No. It can add a signed statement that you do not allow AI training or data mining. That statement is a request, and anyone can ignore it. Content Credentials do not stop copying, and Jura Trace cannot detect whether your pictures were used to train a model: training discards file details and invisible watermarks, so no traceable signal survives.
    </p>
</section>

<section id="q2" aria-labelledby="heading-q2" class="mb-10">
  <h2 id="heading-q2" class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    2. Does signing show that I made a picture?
  </h2>
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      No. It records who signed, when, how you say you made it, and whether the file changed after signing. Anyone can sign a picture, and Jura Trace does not check the name. Today Jura Trace signs JPEG, PNG, TIFF and WebP images.
    </p>
</section>

<section id="q3" aria-labelledby="heading-q3" class="mb-10">
  <h2 id="heading-q3" class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    3. Will other apps recognise my signature?
  </h2>
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      They will read it, and they will show your signer as untrusted or unknown. That is expected. Jura Trace signs with a certificate made on your computer, which is not on the C2PA trust list. It does not mean the signature failed, and the file itself is fine. You can set the organisation name that other apps show as the signer in Settings, Signing mode. It is your own statement and nobody checks it.
    </p>
</section>

<section id="q4" aria-labelledby="heading-q4" class="mb-10">
  <h2 id="heading-q4" class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    4. What is the invisible watermark for?
  </h2>
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      It hides a random ID, with no name in it, in a new copy of your picture. Your computer keeps the record linking the ID to the file. It usually survives saving again as a JPEG, resizing, flipping and trimming about a tenth off each edge. It is often lost with heavier cropping, rotation or a screenshot, and AI editing or deliberate removal can take it out.
    </p>
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      You choose it file by file. Add it before you sign, because a file that already has Content Credentials cannot be watermarked. Someone could copy an ID onto another picture, so Check reports a watermark only when it matches the file's own credentials or your computer's register, and shows the two pictures side by side. A match never changes the score.
    </p>
</section>

<section id="q5" aria-labelledby="heading-q5" class="mb-10">
  <h2 id="heading-q5" class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    5. Can it find copies of my pictures?
  </h2>
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      Not by itself. Jura Trace does not search the web. You can search for an image with your own Google key: the image goes to Google after you confirm, with its location, camera serial numbers and credentials removed, and Google may charge your account. HEIC and AVIF files cannot be searched. Separately, Jura Trace keeps fingerprints of the pictures in your library. They often still match after a picture is resized or saved again, so you can compare a copy you find with your original.
    </p>
</section>

<section id="q6" aria-labelledby="heading-q6" class="mb-10">
  <h2 id="heading-q6" class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    6. Can it tell me if my credentials were removed?
  </h2>
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      For addresses you list, yes. Watched Locations checks the address of an image you have published (the image itself, not the page it sits on), hourly, daily or weekly, while Jura Trace is open and in Enhanced network mode. It reports when credentials were removed or changed, with an alert in the app. It does not find new copies.
    </p>
</section>

<section id="q7" aria-labelledby="heading-q7" class="mb-10">
  <h2 id="heading-q7" class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    7. Can it take copies down or help with a claim?
  </h2>
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      No, and Jura Trace gives no legal advice. It has no takedown feature. Keep your signed originals, and keep your Jura Trace database, which holds your fingerprints and the watermark register. If you need to make a claim, ask a professional adviser or your professional body. The Examination Record, a signed record of the checks Jura Trace ran, shows the record is unchanged. It does not show who made a picture.
    </p>
</section>

<section id="q8" aria-labelledby="heading-q8" class="mb-10">
  <h2 id="heading-q8" class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    8. My signed picture lost its credentials after I uploaded it. Why?
  </h2>
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      Many apps remove them when a file is shared or compressed. Keep your signed original. You can open the published copy in Check to see whether its credentials are still there, and an invisible watermark may still match a copy.
    </p>
</section>

<section id="q9" aria-labelledby="heading-q9" class="mb-10">
  <h2 id="heading-q9" class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    9. Does it send my pictures anywhere?
  </h2>
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      Files are checked and signed on your computer, with no account. Optional features connect, such as the time-stamp when you sign, search for other copies, Watched Locations and the update check. The app lists every connection in Settings, Privacy and network, and Standard network mode turns off the automatic ones.
    </p>
</section>

<section id="q10" aria-labelledby="heading-q10" class="mb-10">
  <h2 id="heading-q10" class="text-xl font-heading text-text-light dark:text-text-dark tracking-heading mb-4">
    10. Can I say my work was made with AI help?
  </h2>
    <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-4">
      Yes. When you sign a file you created, Jura Trace asks how it was made: a camera or scanner, people using software, people with help from AI, or made by AI. Nothing is pre-selected. For the two AI answers you can name the tool. It is your statement, and Jura Trace records it without checking it.
    </p>
</section>
