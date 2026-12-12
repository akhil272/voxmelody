<script lang="ts">
  import { isTauri } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import { closeWindow, onCloseRequested } from "#lib/background/api.js";
  import { AlertDialog } from "#lib/components/ui/alert-dialog/index.js";
  import { Checkbox } from "#lib/components/ui/checkbox/index.js";
  import { COPY } from "#lib/constants.js";
  import { jobs } from "#lib/jobs/store.svelte.js";
  import { preferences } from "#lib/preferences/store.svelte.js";
  import { isMacPlatform } from "#lib/utils.js";

  const copy = COPY.rendering;
  const place = isMacPlatform() ? copy.places.mac : copy.places.windows;
  let open = $state(false);
  let remember = $state(false);
  const job = $derived(jobs.running[0] ?? jobs.waiting[0] ?? null);
  const summary = $derived(job ? `${job.title} · ${copy.tray.progress(1, jobs.active.length)}` : "");

  onMount(() => {
    if (!isTauri()) return;
    const stop = onCloseRequested(() => {
      remember = false;
      open = true;
    });
    return () => void stop.then((unlisten) => unlisten());
  });

  async function choose(background: boolean) {
    if (remember) preferences.setCloseAction(background ? "background" : "quit");
    open = false;
    await closeWindow(background);
  }
</script>

<AlertDialog
  bind:open
  title={copy.dialogTitle}
  description={copy.dialogDescription(place)}
  confirm={copy.keep}
  cancel={copy.stop}
  tone="default"
  onconfirm={() => choose(true)}
  oncancel={() => choose(false)}
>
  {#if summary}<p class="truncate text-sm font-medium">{summary}</p>{/if}
  <div class="mt-2"><Checkbox bind:checked={remember} label={copy.remember} /></div>
</AlertDialog>
