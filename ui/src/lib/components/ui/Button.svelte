<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!--
  One button (DES-040, DES-048, W48-17). Four variants, one radius, one
  focus ring, 44px minimum hit area. Give `href` to render a link that looks
  like a button.
    primary    the one main action on a screen
    secondary  other actions
    quiet      low-emphasis actions, text only
    danger     actions that delete or cannot be undone (red outline)
  size="sm" is for dense rows of small actions (grid cards): 28px high,
  still above the WCAG 2.2 AA 24px target minimum.
-->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { HTMLButtonAttributes } from 'svelte/elements';

  type Variant = 'primary' | 'secondary' | 'quiet' | 'danger';

  let {
    variant = 'secondary',
    size = 'md',
    href = undefined,
    target = undefined,
    rel = undefined,
    type = 'button',
    class: extra = '',
    children,
    ...rest
  }: {
    variant?: Variant;
    size?: 'md' | 'sm';
    href?: string;
    /** For links only, e.g. target="_blank" with rel="noopener noreferrer". */
    target?: string;
    rel?: string;
    type?: 'button' | 'submit' | 'reset';
    class?: string;
    children: Snippet;
  } & Omit<HTMLButtonAttributes, 'type' | 'class' | 'children'> = $props();

  const base =
    'inline-flex items-center justify-center gap-2 rounded font-medium ' +
    'transition-colors motion-reduce:transition-none ' +
    'focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 ' +
    'focus-visible:ring-offset-white dark:focus-visible:ring-offset-obsidian ' +
    'disabled:opacity-50 disabled:cursor-not-allowed';

  const variants: Record<Variant, string> = {
    primary: 'bg-lapis hover:bg-lapis-dark text-white dark:hover:bg-lapis-light dark:hover:text-obsidian',
    secondary:
      'border border-border-light dark:border-graphite-light text-text-light dark:text-quartz ' +
      'hover:border-lapis hover:text-lapis dark:hover:border-lapis-light dark:hover:text-lapis-light',
    quiet: 'px-2 text-lapis dark:text-lapis-light hover:underline underline-offset-2',
    danger:
      'border border-cinnabar-dark/60 dark:border-cinnabar-light/60 text-cinnabar-dark dark:text-cinnabar-light ' +
      'hover:bg-cinnabar/10 dark:hover:bg-cinnabar/15',
  };

  const sizes = { md: 'min-h-[44px] px-4 text-sm', sm: 'min-h-[28px] px-2 py-1 text-xs' };

  const cls = $derived(`${base} ${sizes[size]} ${variants[variant]} ${extra}`.trim());
</script>

{#if href}
  <a {href} {target} {rel} class={cls} aria-label={rest['aria-label'] as string | undefined}
     data-testid={(rest as Record<string, unknown>)['data-testid'] as string | undefined}>{@render children()}</a>
{:else}
  <button {type} class={cls} {...rest}>{@render children()}</button>
{/if}
