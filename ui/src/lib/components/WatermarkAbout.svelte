<!--
  SPDX-License-Identifier: AGPL-3.0-or-later

  What a Jura Trace watermark is, said once for the single and batch
  panels on Protect (B1 phase 3). TrustMark-Q carries a random number and
  nothing else; the meaning lives in this computer's watermark register.
-->
<script lang="ts">
  let { testid = 'watermark-about' }: { testid?: string } = $props();
</script>

<div class="space-y-2 text-xs muted-help leading-relaxed" data-testid={testid}>
  <p>
    <span class="font-semibold text-text-light dark:text-quartz">What it carries:</span>
    a random number and nothing else. No name or organisation goes into the
    image. This computer's watermark register links the number to the file
    and, once you sign it, to its Content Credentials.
  </p>
  <p>
    <span class="font-semibold text-text-light dark:text-quartz">Order:</span>
    add the watermark first, then sign. A file that already has Content
    Credentials cannot be watermarked, because new pixels would remove them.
  </p>
  <div class="px-3 py-2 rounded border border-amber/30 bg-amber/5 text-[11px] text-amber-dark dark:text-amber-light">
    <strong class="font-semibold">Limits.</strong>
    In our tests the watermark survived JPEG re-saves, resizing, trimming
    10% from each edge, and screenshots. Heavier cropping, AI regeneration
    or deliberate removal can take it out, so a missing watermark proves
    nothing. Anyone with a TrustMark reader can see the number, and every
    copy of the file carries the same one, so copies can be linked to each
    other. Do not watermark images whose copies must not be traceable, for
    example photos that could identify a source.
  </div>
  <p>
    <span class="font-semibold text-text-light dark:text-quartz">Output:</span>
    a new copy beside the original, which is not changed. JPEG stays JPEG;
    other formats are saved as PNG, which may be larger.
  </p>
</div>
