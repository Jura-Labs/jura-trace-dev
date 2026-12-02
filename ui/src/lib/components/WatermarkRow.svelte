<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!--
  The Verify row for the TrustMark-Q watermark check (B1 phase 4b).

  A mark counts only when it matches the file's Content Credentials or this
  computer's register. A match shows this file beside the register's
  thumbnail, because a watermark can be copied onto a different picture.
  The mark ID never reaches the page, in any state.
-->
<script lang="ts">
  import type { WatermarkCheck } from '$lib/types';
  import { base64ToBlobUrl } from '$lib/blob';
  import ImageZoom from './ImageZoom.svelte';
  import {
    WATERMARK_COMPARE_NOTE,
    WATERMARK_MANIFEST_ONLY_NOTE,
    WATERMARK_IN_MANIFEST,
    WATERMARK_NO_MARK,
    WATERMARK_NO_PREVIEW,
    WATERMARK_NO_THUMBNAIL,
    WATERMARK_NOT_MATCHED,
    WATERMARK_NOT_RUN,
    WATERMARK_REGISTER_THUMBNAIL,
    WATERMARK_THIS_FILE,
    trustSourceLine,
    watermarkManifestCaveat,
    watermarkRegisterLine,
  } from '$lib/resultWording';

  interface Props {
    check: WatermarkCheck;
    /** The page's preview of the checked file, or null when there is none. */
    checkedSrc: string | null;
    /** The register thumbnail for a mark, as base64 JPEG, or null. */
    loadThumbnail: (markId: string) => Promise<string | null>;
    /** Validity of the file's Content Credentials, shown next to a manifest match. */
    c2paValid?: boolean | null;
    /** Which trust list vouches for the active manifest's signer. */
    trustSource?: string | null;
  }

  let { check, checkedSrc, loadThumbnail, c2paValid = null, trustSource = null }: Props = $props();

  const matched = $derived(check.state === 'matched');

  /** The line for a check that did not run; null hides the row. */
  const notRunLine = $derived(
    check.state === 'notRun' && check.notRunReason && check.notRunReason !== 'unsupportedFormat'
      ? (WATERMARK_NOT_RUN[check.notRunReason] ?? null)
      : null
  );

  const visible = $derived(
    check.state === 'matched' || check.state === 'notMatched' || check.state === 'noMark' || notRunLine !== null
  );

  const manifestCaveat = $derived(
    matched && check.inManifest ? watermarkManifestCaveat(c2paValid, trustSource) : null
  );
  const manifestTrustLine = $derived(
    matched && check.inManifest && manifestCaveat === null ? trustSourceLine(trustSource) : null
  );
  const registerLine = $derived(
    matched && check.register
      ? watermarkRegisterLine(check.register.fileName, check.register.markedAt, !!check.register.signedAt)
      : null
  );

  // Register thumbnail as a blob: URL (the CSP allows blob:, not data:).
  // Loaded only for a match with a register entry; revoked when the check
  // changes or the row goes away.
  let thumbUrl = $state<string | null>(null);

  $effect(() => {
    const markId = check.state === 'matched' ? check.register?.markId : undefined;
    if (!markId) return;
    let cancelled = false;
    let url: string | null = null;
    loadThumbnail(markId)
      .then((b64) => {
        if (cancelled || !b64) return;
        url = base64ToBlobUrl(b64, 'image/jpeg');
        thumbUrl = url;
      })
      .catch(() => {
        // No thumbnail; the fallback text stays.
      });
    return () => {
      cancelled = true;
      if (url) URL.revokeObjectURL(url);
      thumbUrl = null;
    };
  });

  const thumbClass =
    'w-full h-32 object-contain rounded border border-border-light dark:border-border-dark bg-black/5';
</script>

{#if visible}
  <li class="px-5 py-4 {matched ? 'bg-malachite/[0.03]' : ''}" data-testid="watermark-row">
    <div class="flex items-start gap-3">
      <svg class="w-4 h-4 mt-0.5 flex-shrink-0 text-flint-dark dark:text-flint-light" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <path d="M12 2L2 7l10 5 10-5-10-5z"/><path d="M2 17l10 5 10-5"/><path d="M2 12l10 5 10-5"/>
      </svg>
      <div class="flex-1 min-w-0">
        <div class="flex items-center gap-2 mb-1">
          <span class="text-sm font-medium text-obsidian dark:text-quartz">Watermark</span>
        </div>

        {#if matched}
          {#if check.inManifest}
            <p class="text-xs text-obsidian dark:text-quartz leading-relaxed">{WATERMARK_IN_MANIFEST}</p>
            {#if manifestCaveat}
              <p class="text-xs text-amber-dark dark:text-amber-light leading-relaxed mt-1">{manifestCaveat}</p>
            {:else if manifestTrustLine}
              <p class="text-xs text-flint-dark dark:text-flint-light leading-relaxed mt-1">{manifestTrustLine}</p>
            {/if}
          {/if}
          {#if registerLine}
            <p class="text-xs text-obsidian dark:text-quartz leading-relaxed {check.inManifest ? 'mt-1' : ''}">{registerLine}</p>
          {/if}
          {#if !check.register}
            <p class="text-xs text-flint-dark dark:text-flint-light leading-relaxed mt-1">{WATERMARK_MANIFEST_ONLY_NOTE}</p>
          {:else}
          <p class="text-xs text-flint-dark dark:text-flint-light leading-relaxed mt-1">{WATERMARK_COMPARE_NOTE}</p>

          <div class="grid grid-cols-2 gap-3 mt-3" data-testid="watermark-compare">
            <figure class="min-w-0">
              <figcaption class="text-[11px] font-medium text-flint-dark dark:text-flint-light mb-1">{WATERMARK_THIS_FILE}</figcaption>
              {#if checkedSrc}
                <ImageZoom
                  src={checkedSrc}
                  alt={WATERMARK_THIS_FILE}
                  label="{WATERMARK_THIS_FILE}. Click to enlarge."
                  {thumbClass}
                />
              {:else}
                <p class="text-xs text-flint-dark dark:text-flint-light italic">{WATERMARK_NO_PREVIEW}</p>
              {/if}
            </figure>
            <figure class="min-w-0">
              <figcaption class="text-[11px] font-medium text-flint-dark dark:text-flint-light mb-1">{WATERMARK_REGISTER_THUMBNAIL}</figcaption>
              {#if thumbUrl}
                <ImageZoom
                  src={thumbUrl}
                  alt={WATERMARK_REGISTER_THUMBNAIL}
                  label="{WATERMARK_REGISTER_THUMBNAIL}. Click to enlarge."
                  {thumbClass}
                />
              {:else}
                <p class="text-xs text-flint-dark dark:text-flint-light italic">{WATERMARK_NO_THUMBNAIL}</p>
              {/if}
            </figure>
          </div>
          {/if}
        {:else if check.state === 'notMatched'}
          <p class="text-xs text-flint-dark dark:text-flint-light leading-relaxed">{WATERMARK_NOT_MATCHED}</p>
        {:else if check.state === 'noMark'}
          <p class="text-xs text-flint-dark dark:text-flint-light leading-relaxed">{WATERMARK_NO_MARK}</p>
        {:else if notRunLine}
          <p class="text-xs text-flint-dark dark:text-flint-light leading-relaxed">{notRunLine}</p>
        {/if}
      </div>
    </div>
  </li>
{/if}
