<script lang="ts">
  import XIcon from "@lucide/svelte/icons/x";
  import { Badge } from "#lib/components/ui/badge/index.js";
  import { Button } from "#lib/components/ui/button/index.js";
  import { COPY } from "#lib/constants.js";
  import type { Rule } from "#lib/projects/types.js";

  interface Props {
    rule: Rule;
    /** Where it applies, when the list mixes both. */
    scope?: string;
    remove: string;
    onremove: () => void;
  }

  let { rule, scope, remove, onremove }: Props = $props();
</script>

<div class="flex items-center gap-2 rounded-lg py-1.5 pr-1 pl-2 hover:bg-muted">
  <span class="flex min-w-0 flex-1 flex-col">
    <span class="truncate text-sm font-medium">{rule.word}</span>
    <span class="truncate text-xs text-muted-foreground">{COPY.voice.words.saidAs(rule.say)}</span>
  </span>
  {#if scope}<Badge>{scope}</Badge>{/if}
  <Button variant="ghost" size="icon" aria-label={remove} title={remove} onclick={onremove}><XIcon /></Button>
</div>
