<script lang="ts">
  import WordRow from "#lib/components/voice/word-row.svelte";
  import Switch from "#lib/components/ui/switch/switch.svelte";
  import { COPY } from "#lib/constants.js";
  import type { Rule } from "#lib/projects/types.js";
  import { sameWord, wordsIn } from "#lib/utils.js";
  import { voice } from "#lib/voice/store.svelte.js";
  import { words } from "#lib/voice/words.svelte.js";

  const copy = COPY.voice.words;
  let onlyHere = $state(true);
  const listed = $derived.by(() => {
    const own = words.project.map((rule) => ({ rule, scope: "project" as const }));
    const shared = words.all
      .filter((rule) => !words.project.some((item) => sameWord(item, rule)))
      .map((rule) => ({ rule, scope: "all" as const }));
    const every = [...own, ...shared];
    if (!onlyHere) return every;
    const here = new Set<Rule>(wordsIn(voice.script, every.map(({ rule }) => rule)));
    return every.filter(({ rule }) => here.has(rule));
  });
</script>

<div class="flex min-h-0 flex-col gap-3">
  <Switch checked={onlyHere} label={copy.onlyHere} onchange={(next: boolean) => (onlyHere = next)} />
  <div class="flex flex-col gap-0.5">
    {#each listed as { rule, scope } (scope + rule.word)}
      <WordRow {rule} scope={copy.scopes[scope]} remove={copy.remove(rule.word)} onremove={() => words.remove(rule, scope)} />
    {:else}
      <p class="py-2 text-sm text-muted-foreground">{words.effective.length > 0 && onlyHere ? copy.none : copy.empty}</p>
    {/each}
  </div>
</div>
