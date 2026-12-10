<script lang="ts">
  import BrowseDialog from "#lib/components/shared/browse-dialog.svelte";
  import MusicSleeve from "#lib/components/music/music-sleeve.svelte";
  import { COPY } from "#lib/constants.js";
  import * as api from "#lib/music/api.js";
  import { music } from "#lib/music/store.svelte.js";
  import type { MusicSessionSummary } from "#lib/music/types.js";
  import { formatDate } from "#lib/utils.js";

  let { open = $bindable() }: { open: boolean } = $props();

  const copy = COPY.music.session;
  let list = $state<MusicSessionSummary[]>([]);
  let loaded = $state(false);
  const items = $derived(
    list
      .map(({ id, name, takes, updatedMs }) => ({
        id,
        title: name || copy.untitled,
        updatedMs,
        detail: copy.details(takes, formatDate(updatedMs)),
      }))
      .sort((one, other) => other.updatedMs - one.updatedMs),
  );

  $effect(() => {
    if (open) void api.listSessions().then((sessions) => (list = sessions)).catch(() => (list = [])).finally(() => (loaded = true));
  });
</script>

<!-- Every music session; one is deleted from its own menu once it is open. -->
<BrowseDialog
  bind:open
  title={copy.all}
  description={copy.allDescription}
  search={copy.search}
  none={loaded ? copy.none : ""}
  {items}
  current={music.session?.id ?? null}
  onopen={(id: string) => {
    open = false;
    void music.openSession(id);
  }}
>
  {#snippet art(id)}<MusicSleeve {id} class="w-8 rounded-md" />{/snippet}
</BrowseDialog>
