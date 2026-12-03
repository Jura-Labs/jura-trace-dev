<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!--
  The one error banner (DES-023, W48-17). Strips a leading label such as
  "Error:" or "Verification failed:" that the message already carries, so
  the banner never says it twice.
-->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import Banner from './Banner.svelte';
  import { stripLeadingLabel } from './bannerText';

  let {
    message,
    title = undefined,
    actions = undefined,
    ondismiss = undefined,
    ...rest
  }: {
    message: string;
    title?: string;
    actions?: Snippet;
    ondismiss?: () => void;
    [key: string]: unknown;
  } = $props();
</script>

<Banner tone="error" {title} {actions} {ondismiss} dismissLabel={ondismiss ? 'Dismiss this error' : undefined} {...rest}>
  {stripLeadingLabel(message)}
</Banner>
