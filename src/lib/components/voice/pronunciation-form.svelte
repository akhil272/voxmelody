<script lang="ts">
  import { untrack } from "svelte";
  import PlayIcon from "@lucide/svelte/icons/play";
  import SquareIcon from "@lucide/svelte/icons/square";
  import Checkbox from "#lib/components/ui/checkbox/checkbox.svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Input } from "#lib/components/ui/input/index.js";
  import Segmented from "#lib/components/ui/segmented/segmented.svelte";
  import { COPY } from "#lib/constants.js";
  import type { Rule, WordScope } from "#lib/projects/types.js";
  import { preferences } from "#lib/preferences/store.svelte.js";
  import { words } from "#lib/voice/words.svelte.js";

  interface Props {
    /** The word or few words selected. */
    word: string;
    /** The sentence it is heard in. */
    sentence: number;
    onclose: () => void;
  }

  let { word, sentence, onclose }: Props = $props();

  const copy = COPY.voice.words;
  // The form opens on the word selected, as it was saved if it was.
  const existing = untrack(() => words.find(word));
  let say = $state(untrack(() => existing?.rule.say ?? word.trim()));
  let scope = $state<WordScope>(existing?.scope ?? "project");
  let matchCase = $state(existing?.rule.matchCase ?? false);
  const rule = $derived<Rule>({ word: word.trim(), say: say.trim(), matchCase });
  const scopes = (["project", "all"] as const).map((value) => ({ value, label: copy.scopes[value] }));

  async function save(event: SubmitEvent) {
    event.preventDefault();
    if (!rule.say) return;
    await words.stop();
    if (await words.save(rule, scope, existing?.rule.word ?? null)) onclose();
  }

  function cancel() {
    void words.stop();
    onclose();
  }
</script>

<form class="flex flex-col gap-3" onsubmit={save}>
  <label class="flex flex-col gap-1.5">
    <span class="text-sm font-medium">{copy.title(word.trim())}</span>
    <Input bind:value={say} aria-label={copy.say} maxlength={200} autofocus />
  </label>
  <div class="flex items-center justify-between gap-2">
    <Button variant="outline" size="sm" type="button" disabled={!rule.say} onclick={() => words.hear(sentence, rule)}>
      {#if words.hearing}<SquareIcon />{:else}<PlayIcon />{/if}
      {words.hearing === "rendering" ? copy.hearing : words.hearing ? copy.stop : copy.hear}
    </Button>
    <Segmented label={copy.useIn} value={scope} options={scopes} onchange={(next: string) => (scope = next as WordScope)} />
  </div>
  <p class="text-xs text-muted-foreground">{copy.hearHint}</p>
  {#if preferences.advanced}<Checkbox bind:checked={matchCase} label={copy.matchCase} />{/if}
  {#if words.error}<p role="alert" class="text-sm text-destructive">{copy.error}</p>{/if}
  <div class="flex justify-end gap-2">
    <Button variant="outline" size="sm" type="button" onclick={cancel}>{copy.cancel}</Button>
    <Button size="sm" type="submit" disabled={!rule.say}>{copy.save}</Button>
  </div>
</form>
