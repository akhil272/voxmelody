<script lang="ts">
  import PlayIcon from "@lucide/svelte/icons/play";
  import PronunciationForm from "#lib/components/voice/pronunciation-form.svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { COPY } from "#lib/constants.js";
  import { flaggedWord } from "#lib/utils.js";
  import { listening } from "#lib/voice/listening.svelte.js";
  import { voice } from "#lib/voice/store.svelte.js";

  const copy = COPY.voice.check;
  /** The sentence whose Pronunciation form is open. */
  let editing = $state<number | null>(null);
</script>

<!-- The Check tab: sentences the listening check heard differently, each with a way to fix it. -->
{#if listening.flagged.length === 0}
  <p class="py-2 text-sm text-muted-foreground">{voice.project?.libraryId ? copy.clear : copy.waiting}</p>
{:else}
  <div class="flex flex-col gap-3">
    <h2 class="text-sm font-semibold">{copy.title(listening.flagged.length)}</h2>
    <ul class="flex flex-col gap-4">
      {#each listening.flagged as { sentence, number } (sentence.id)}
        {@const flag = sentence.flag}
        {@const word = flaggedWord(sentence)}
        <li class="flex flex-col gap-2 border-l-2 border-warning pl-3 text-sm">
          <div class="flex items-center justify-between gap-2">
            <span class="font-medium">{copy.sentence(number)}</span>
            <Button
              variant="ghost"
              size="icon"
              class="size-7"
              aria-label={copy.play(number)}
              title={copy.play(number)}
              onclick={() => voice.playSentences([sentence.id])}
            >
              <PlayIcon />
            </Button>
          </div>
          {#if flag && flag.differences.length > 0}
            <dl class="grid grid-cols-[auto_1fr] gap-x-2 gap-y-1 text-xs">
              <dt class="text-muted-foreground">{copy.script}</dt>
              <dd class="line-clamp-3">“{sentence.text}”</dd>
              <dt class="text-muted-foreground">{copy.heard}</dt>
              <dd class="line-clamp-3">{flag.heard ? `“${flag.heard}”` : copy.nothing}</dd>
            </dl>
          {/if}
          {#if flag?.clipped}<p class="text-xs text-muted-foreground">{copy.clipped}</p>{/if}
          {#if flag?.longSilence}<p class="text-xs text-muted-foreground">{copy.longSilence}</p>{/if}
          <div class="flex flex-wrap gap-2">
            {#if sentence.newTake}
              <Button size="sm" variant="outline" disabled={voice.rendering} onclick={() => voice.newTakes([sentence.id], 1)}>
                {copy.newTake}
              </Button>
            {:else if word}
              <Button size="sm" variant="outline" onclick={() => (editing = editing === sentence.id ? null : sentence.id)}>
                {copy.pronunciation}
              </Button>
            {/if}
            <Button size="sm" variant="ghost" title={copy.okHint} onclick={() => listening.markFine([sentence.id])}>
              {copy.ok}
            </Button>
          </div>
          {#if editing === sentence.id && word}
            <PronunciationForm {word} sentence={sentence.id} onclose={() => (editing = null)} />
          {/if}
        </li>
      {/each}
    </ul>
  </div>
{/if}
