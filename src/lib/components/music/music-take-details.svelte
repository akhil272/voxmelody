<script lang="ts">
  import { Dialog } from "#lib/components/ui/dialog/index.js";
  import { AUTO_LENGTH, COPY, PROCESSORS, SONG_LANGUAGES } from "#lib/constants.js";
  import { models } from "#lib/models/store.svelte.js";
  import { music } from "#lib/music/store.svelte.js";
  import type { MusicTake } from "#lib/music/types.js";
  import { formatBytes, formatTime, keyLabel, takeName } from "#lib/utils.js";

  let { open = $bindable(), take }: { open: boolean; take: MusicTake } = $props();

  const copy = COPY.music.recipe;
  const recipe = $derived(take.recipe);
  const model = $derived(models.catalog.find((item) => item.id === recipe.model));
  const installed = $derived(models.isInstalled(recipe.model));
  const rows = $derived.by(() => {
    const options = recipe.options;
    const song = recipe.song;
    const length = formatTime(take.recording.durationMs / 1000);
    const list: [string, string][] = [
      [copy.description, recipe.prompt],
      [copy.type, COPY.music.modes[song ? "song" : "instrumental"]],
      [copy.model, `${model?.name ?? recipe.model}${installed ? "" : ` · ${copy.removed}`}`],
      [copy.duration, song && recipe.seconds === AUTO_LENGTH ? `${length} · ${COPY.music.fitLyrics}` : length],
    ];
    if (model?.music?.tempo) {
      list.push([copy.tempo, recipe.bpm ? COPY.music.bpm(recipe.bpm) : COPY.music.auto]);
      list.push([copy.key, recipe.key ? keyLabel(recipe.key) : COPY.music.auto]);
    }
    if (song) {
      if (model?.music?.language) {
        const language = SONG_LANGUAGES.find((item) => item.value === song.language)?.label ?? COPY.music.auto;
        list.push([copy.language, song.language ? language : COPY.music.auto]);
      }
      list.push([copy.lyrics, song.lyrics]);
    }
    list.push([copy.seed, options.seed === null ? COPY.music.random : String(options.seed)]);
    if (options.steps) list.push([copy.steps, String(options.steps)]);
    if (options.creativity) list.push([copy.creativity, options.creativity.toFixed(2)]);
    if (options.guidance) list.push([copy.guidance, options.guidance.toFixed(1)]);
    list.push([copy.processor, PROCESSORS.find((item) => item.value === (options.cpuOnly ? "cpu" : "auto"))?.label ?? ""]);
    list.push([copy.size, formatBytes(take.recording.bytes ?? 0)]);
    return list;
  });
</script>

<!-- The settings that made a take, to read and to reuse in this session or a new one. -->
<Dialog
  bind:open
  title={copy.title(takeName(take.number))}
  close={copy.close}
  confirm={copy.use}
  onconfirm={() => music.reuse(take, false)}
  secondary={{ label: copy.newSession, onclick: () => music.reuse(take, true) }}
>
  <dl class="grid grid-cols-[minmax(7rem,auto)_1fr] gap-x-4 gap-y-2.5 text-sm">
    {#each rows as [label, value] (label)}
      <dt class="text-muted-foreground">{label}</dt>
      <dd class="min-w-0 break-words whitespace-pre-line select-text">{value}</dd>
    {/each}
  </dl>
</Dialog>
