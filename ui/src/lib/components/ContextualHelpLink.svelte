<script lang="ts">
  interface Props {
    href: string;
    label: string;
    /** Size variant.  `md` (default) is the card-header size used at the AI
        panel and similar.  `sm` is the dense-row size for the integrity-card
        detector rows where vertical space is tight. */
    size?: 'sm' | 'md';
  }
  let { href, label, size = 'md' }: Props = $props();

  // DES-047 (W48-17): the visible circle stays small so dense rows keep
  // their height, but a transparent ::before extends the hit area to 44px
  // (20px + 2 × 12px for sm, 24px + 2 × 10px for md). The link's own label
  // shows beside it on hover and keyboard focus, so the "?" says what it opens.
  const sizeClass = $derived(
    size === 'sm'
      ? 'w-5 h-5 text-xs before:-inset-3'
      : 'w-6 h-6 text-xs before:-inset-2.5'
  );
</script>

<a
  {href}
  class="group/help relative inline-flex items-center justify-center {sizeClass} rounded-full border border-flint/30 text-flint-dark dark:text-flint-light shrink-0
         before:absolute before:content-[''] before:rounded-full
         hover:border-lapis hover:text-lapis dark:hover:text-lapis-light motion-safe:transition-colors
         focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-obsidian"
  aria-label={label}
>?<span
    aria-hidden="true"
    data-help-label
    class="pointer-events-none absolute left-1/2 top-full z-30 mt-2 -translate-x-1/2 w-max max-w-[16rem]
           rounded px-2 py-1 text-xs font-normal normal-case tracking-normal leading-snug text-left
           bg-obsidian text-quartz dark:bg-quartz dark:text-obsidian shadow
           invisible opacity-0 group-hover/help:visible group-hover/help:opacity-100 group-focus-visible/help:visible group-focus-visible/help:opacity-100
           motion-safe:transition-opacity"
  >{label}</span></a>
