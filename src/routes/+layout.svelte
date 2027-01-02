<script lang="ts">
  import "./layout.css";
  import { isTauri } from "@tauri-apps/api/core";
  import { setBackgroundCopy } from "#lib/background/api.js";
  import CloseDialog from "#lib/components/layout/close-dialog.svelte";
  import Sidebar from "#lib/components/layout/sidebar.svelte";
  import TitleBar from "#lib/components/layout/title-bar.svelte";
  import { onMount } from "svelte";
  import { voice } from "#lib/voice/store.svelte.js";
  import { library } from "#lib/library/store.svelte.js";
  import { jobs } from "#lib/jobs/store.svelte.js";
  import { preferences } from "#lib/preferences/store.svelte.js";
  import { models } from "#lib/models/store.svelte.js";
  import { transcribe } from "#lib/transcribe/store.svelte.js";
  import type { LayoutProps } from "./$types";

  let { children }: LayoutProps = $props();

  onMount(() => {
    // The studio opens the last project, which sets the model, once preferences are read.
    void preferences.init().then(() => voice.init());
    void models.init();
    void library.init();
    void jobs.init();
    void transcribe.init();
    if (isTauri()) void setBackgroundCopy();
  });
</script>

<div class="flex h-full flex-col">
  <TitleBar />
  <div class="flex min-h-0 flex-1">
    <Sidebar />
    <main class="min-w-0 flex-1 overflow-y-auto">{@render children()}</main>
  </div>
</div>
<CloseDialog />
