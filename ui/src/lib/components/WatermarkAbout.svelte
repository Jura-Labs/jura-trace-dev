<!--
  SPDX-License-Identifier: AGPL-3.0-or-later

  What a Jura Trace watermark is, said once for the single and batch
  panels on Protect. TrustMark-Q carries a random number and nothing else;
  the meaning lives in this computer's watermark register.

  Marking is a choice made per file (Paul, 1 December 2026): the panel's
  button stays off until the person ticks the sensitive-work box, which
  the parent binds through `confirmed` and resets each time the panel opens.
  Copy from the TrustMark approach review, suggested app copy.

  Limits follow the December 2026 robustness re-run
  (scripts/test_watermark_robustness.py, docs/watermark-robustness-report.json):
  JPEG Q95 to Q60, resizing and flips read back on 102 to 104 of 104 images,
  a 20% crop on 101; 30% and 40% crops and rotation on none; a whole phone
  screenshot on 25 of 104. So screenshots are named as a way it is lost.
-->
<script lang="ts">
  let {
    testid = 'watermark-about',
    confirmed = $bindable(false),
    plural = false,
  }: { testid?: string; confirmed?: boolean; plural?: boolean } = $props();
</script>

<div class="space-y-2 text-xs muted-help leading-relaxed" data-testid={testid}>
  <p>
    <span class="font-semibold text-text-light dark:text-quartz">What it adds:</span>
    an invisible ID. The ID is a random number that carries no name. Anyone
    with the open TrustMark reader can read it, and every copy of this file
    will carry the same one. It stays in the picture when other information
    is removed. This computer's watermark register links the ID to the file
    and keeps a small thumbnail of the copy.
  </p>
  <p>
    <span class="font-semibold text-text-light dark:text-quartz">Order:</span>
    add the watermark first, then sign. The Content Credentials then record
    the watermark, and the register keeps a copy of them. A file that already
    has Content Credentials cannot be watermarked, because new pixels would
    remove them.
  </p>
  <div class="px-3 py-2 rounded border border-amber/30 bg-amber/5 text-[11px] text-amber-dark dark:text-amber-light space-y-2">
    <p>
      <strong class="font-semibold">Limits.</strong>
      In our tests the watermark usually survived saving again as a JPEG,
      resizing, flipping left to right and trimming about a tenth off each
      edge. It was often lost when a picture was cropped further, rotated or
      captured in a screenshot, and AI editing or deliberate removal can take
      it out, so a missing watermark proves nothing. Someone could also copy
      the ID onto a different picture.
    </p>
    <p>
      <strong class="font-semibold">Sensitive work.</strong>
      Leave this off if the published picture must not be traceable to you or
      to your source.
    </p>
    <label class="flex items-start gap-2 text-text-light dark:text-quartz cursor-pointer">
      <input
        type="checkbox"
        class="mt-0.5 h-4 w-4 flex-shrink-0 accent-lapis"
        bind:checked={confirmed}
        data-testid="{testid}-confirm"
      />
      <span>
        {plural ? 'None of these pictures needs' : 'This picture does not need'}
        to stay untraceable to me or to a source.
      </span>
    </label>
  </div>
  <p>
    <span class="font-semibold text-text-light dark:text-quartz">Output:</span>
    a new copy beside the original, which is not changed. JPEG stays JPEG;
    other formats are saved as PNG, which may be larger.
  </p>
</div>
