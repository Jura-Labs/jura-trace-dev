<!-- W48-17 P11: the local-processing line (approved 5.4), on Home and Check. -->
<script lang="ts">
  import { LOCAL_PROCESSING_HREF, LOCAL_PROCESSING_LINK_TEXT, LOCAL_PROCESSING_TEXT } from '$lib/localProcessing';
  const { class: cls = '' }: { class?: string } = $props();
</script>

<p class="text-xs text-flint-dark dark:text-flint-light leading-relaxed {cls}" data-testid="local-processing-line">
  {LOCAL_PROCESSING_TEXT}
  <a
    href={LOCAL_PROCESSING_HREF}
    class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded"
  >{LOCAL_PROCESSING_LINK_TEXT}</a>
</p>
