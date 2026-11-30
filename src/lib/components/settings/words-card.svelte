<script lang="ts">
  import { onMount } from "svelte";
  import WordRow from "#lib/components/voice/word-row.svelte";
  import { Card } from "#lib/components/ui/card/index.js";
  import { COPY } from "#lib/constants.js";
  import { words } from "#lib/voice/words.svelte.js";

  const copy = COPY.pronunciation;

  onMount(() => void words.load(null));
</script>

<Card class="gap-3">
  <p class="text-sm text-muted-foreground">{copy.description}</p>
  <div class="flex flex-col gap-0.5">
    {#each words.all as rule (rule.word)}
      <WordRow {rule} remove={copy.remove(rule.word)} onremove={() => words.remove(rule, "all")} />
    {:else}
      <p class="py-2 text-sm text-muted-foreground">{copy.empty}</p>
    {/each}
  </div>
</Card>
