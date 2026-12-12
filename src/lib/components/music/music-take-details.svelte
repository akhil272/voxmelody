<script lang="ts">
  import { Dialog } from "#lib/components/ui/dialog/index.js";
  import { COPY } from "#lib/constants.js";
  import { models } from "#lib/models/store.svelte.js";
  import { music } from "#lib/music/store.svelte.js";
  import type { MusicTake } from "#lib/music/types.js";
  import { takeName, takeSettings } from "#lib/utils.js";

  let { open = $bindable(), take }: { open: boolean; take: MusicTake } = $props();

  const copy = COPY.music.recipe;
  const rows = $derived(takeSettings(take, models.find(take.recipe.model), models.isInstalled(take.recipe.model)));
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
