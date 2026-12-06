<!--
  ProtectSteps.svelte (W48-17 P12, design pass item 6)
  ─────────────────────────────────────────────────────────────────────
  A stepper over the existing Protect panels, for one file or a batch.
  It marks where the person is (aria-current="step") and carries the
  text for each step. It does not hold back the signing form: steps 2 and
  3 are for reading, and the page says so. Next and Back move focus to the step heading; the signing panels below are unchanged. Step 3 is
  a placeholder until the signing-privacy research (W50).
-->
<script lang="ts">
  import { tick } from 'svelte';
  import {
    CHECK_SIGNED_SECOND_LINE,
    LOCAL_SIGNING_BADGE_LINE,
    LOCAL_SIGNING_EXPLAINER,
    PROTECT_STEPS,
    SIGN_TIMESTAMP_LINE,
    STEPS_OPTIONAL_LINE,
    type ProtectStep,
  } from '$lib/protectSteps';
  import Button from './ui/Button.svelte';

  interface Props {
    current: ProtectStep;
    /** A time-stamp will be requested when signing. */
    usesTimestamp?: boolean;
    /** Move between steps 2, 3 and 4. */
    ongo?: (step: 2 | 3 | 4) => void;
    /** Open the signed copy in Check (step 5). */
    oncheck?: (() => void) | null;
  }

  const { current, usesTimestamp = false, ongo, oncheck = null }: Props = $props();

  let headings: HTMLElement[] = $state([]);

  // Focus moves to the step heading only when the person presses Next or
  // Back here. Steps that change because the page changed (a sign form
  // opening, Sign pressed) leave focus where it is.
  function go(step: 2 | 3 | 4) {
    ongo?.(step);
    void tick().then(() => headings[step - 1]?.focus());
  }
</script>

<nav aria-label="Protect steps" data-testid="protect-steps">
  <ol class="grid grid-cols-1 md:grid-cols-5 gap-2">
    {#each PROTECT_STEPS as step (step.n)}
      {@const isCurrent = step.n === current}
      <li
        class="rounded-lg border px-3 py-2 {isCurrent
          ? 'border-lapis/40 bg-lapis/5'
          : 'border-border-light dark:border-border-dark bg-white dark:bg-graphite'}"
        aria-current={isCurrent ? 'step' : undefined}
        data-testid="protect-step-{step.n}"
      >
        <h2
          bind:this={headings[step.n - 1]}
          tabindex="-1"
          class="text-sm font-medium focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded
                 {isCurrent ? 'text-obsidian dark:text-quartz' : 'text-flint-dark dark:text-flint-light'}"
        >{step.n}. {step.heading}</h2>
        <p class="mt-0.5 text-xs text-flint-dark dark:text-flint-light leading-snug">{step.line}</p>
      </li>
    {/each}
  </ol>

  {#if current === 2 || current === 3}
    <p class="mt-2 text-xs muted-help max-w-prose" data-testid="protect-steps-optional">{STEPS_OPTIONAL_LINE}</p>
  {/if}

  {#if current === 2}
    <div class="mt-3 text-xs text-text-light dark:text-quartz leading-relaxed max-w-prose space-y-1.5" data-testid="protect-step-detail">
      <p class="font-medium">{LOCAL_SIGNING_BADGE_LINE}</p>
      <p>
        {LOCAL_SIGNING_EXPLAINER}
        <a href="/help/bedrock-signing#untrusted" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">Why?</a>
      </p>
      <div class="pt-1"><Button variant="primary" onclick={() => go(3)}>Next</Button></div>
    </div>
  {:else if current === 3}
    <!-- PLACEHOLDER W50: final content from signing-privacy research. -->
    <div class="mt-3 text-xs text-text-light dark:text-quartz leading-relaxed max-w-prose space-y-1.5" data-testid="protect-step-detail" data-placeholder="W50">
      <div class="flex gap-2 pt-1">
        <Button onclick={() => go(2)}>Back</Button>
        <Button variant="primary" onclick={() => go(4)}>Next</Button>
      </div>
    </div>
  {:else if current === 4}
    <div class="mt-3 text-xs text-text-light dark:text-quartz leading-relaxed max-w-prose space-y-1.5" data-testid="protect-step-detail">
      {#if usesTimestamp}<p>{SIGN_TIMESTAMP_LINE}</p>{/if}
      <div class="pt-1"><Button onclick={() => go(3)}>Back</Button></div>
    </div>
  {:else if current === 5 && oncheck}
    <div class="mt-3 text-xs text-text-light dark:text-quartz leading-relaxed max-w-prose space-y-1.5" data-testid="protect-step-detail">
      <p>{CHECK_SIGNED_SECOND_LINE}</p>
      <div class="pt-1"><Button variant="primary" onclick={oncheck}>Check the signed copy</Button></div>
    </div>
  {/if}
</nav>
