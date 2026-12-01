<script lang="ts">
  // SPDX-License-Identifier: AGPL-3.0-or-later
  //
  // "How was this made?" for the Protect sign forms (v1.3.0). No choice is
  // pre-selected: a pre-selected camera is how untrue statements got into
  // signed files. The two AI choices offer a list of common tools and a
  // text field for any other.
  import {
    COMMON_AI_TOOLS,
    MODEL_NAME_MAX_CHARS,
    OTHER_TOOL,
    SOURCE_CHOICES,
    usesAi,
    type SourceKind,
  } from '$lib/howMade';

  interface Props {
    idPrefix: string;
    kind: SourceKind | null;
    toolChoice: string;
    otherTool: string;
    batch?: boolean;
  }
  let {
    idPrefix,
    kind = $bindable(),
    toolChoice = $bindable(),
    otherTool = $bindable(),
    batch = false,
  }: Props = $props();
</script>

<fieldset class="mt-3" data-testid="{idPrefix}-how-made">
  <legend class="text-xs section-label uppercase tracking-wide mb-1.5">
    How was this made?
  </legend>
  <p class="text-xs muted-help mb-1.5 leading-relaxed">
    {batch ? 'This applies to every file in the batch. ' : ''}Your answer is written into
    the file as your own statement. Jura Trace does not check it. To change it, sign the
    file again.
  </p>
  <div class="space-y-1.5">
    {#each SOURCE_CHOICES as choice (choice.value)}
      <label class="flex items-start gap-2 cursor-pointer text-sm text-text-light dark:text-quartz leading-snug">
        <input
          type="radio"
          name="{idPrefix}-how-made"
          value={choice.value}
          bind:group={kind}
          class="mt-0.5 accent-lapis dark:accent-lapis-light focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis"
          data-testid="{idPrefix}-how-made-{choice.value}"
        />
        <span>
          <span class="font-medium">{choice.title}</span>
          <span class="block text-xs muted-help">{choice.help}</span>
        </span>
      </label>
    {/each}
  </div>

  {#if usesAi(kind)}
    <div class="mt-2 pl-6">
      <label for="{idPrefix}-ai-tool" class="block text-xs font-medium text-text-light dark:text-quartz mb-1">
        Which AI tool or model? (optional)
      </label>
      <select
        id="{idPrefix}-ai-tool"
        bind:value={toolChoice}
        class="w-full max-w-xs px-2 py-1.5 min-h-[36px] text-sm rounded border border-border-light dark:border-border-dark bg-white dark:bg-obsidian text-text-light dark:text-quartz
               focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis"
      >
        <option value="">Not named</option>
        {#each COMMON_AI_TOOLS as tool (tool)}
          <option value={tool}>{tool}</option>
        {/each}
        <option value={OTHER_TOOL}>Other (type its name)</option>
      </select>
      {#if toolChoice === OTHER_TOOL}
        <input
          type="text"
          id="{idPrefix}-ai-tool-other"
          bind:value={otherTool}
          maxlength={MODEL_NAME_MAX_CHARS}
          placeholder="For example: Krea 2"
          aria-label="Name of the AI tool or model"
          class="mt-1.5 w-full max-w-xs px-2 py-1.5 min-h-[36px] text-sm rounded border border-border-light dark:border-border-dark bg-white dark:bg-obsidian text-text-light dark:text-quartz
                 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis"
        />
      {/if}
      <p class="mt-1 text-[11px] muted-help leading-relaxed">
        Shown to anyone who checks the file as the AI tool you named.
      </p>
    </div>
  {/if}
</fieldset>
