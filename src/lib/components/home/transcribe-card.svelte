<script lang="ts">
  import CaptionsIcon from "@lucide/svelte/icons/captions";
  import FileUpIcon from "@lucide/svelte/icons/file-up";
  import MicIcon from "@lucide/svelte/icons/mic";
  import { goto } from "$app/navigation";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Card } from "#lib/components/ui/card/index.js";
  import { COPY, ROUTES } from "#lib/constants.js";
  import { transcribe } from "#lib/transcribe/store.svelte.js";

  const copy = COPY.home;

  /** Without a model the page offers one instead. */
  async function start(action: () => Promise<void>) {
    await goto(ROUTES.transcribe);
    await action();
  }
</script>

<Card class="flex-row items-center justify-between gap-4">
  <div class="min-w-0">
    <h2 class="flex items-center gap-3 font-semibold">
      <CaptionsIcon class="size-5 text-primary" />
      {copy.transcribeTitle}
    </h2>
    <p class="mt-1 text-sm text-muted-foreground">{copy.transcribeDescription}</p>
  </div>
  <div class="flex shrink-0 gap-2">
    <Button variant="outline" onclick={() => start(() => transcribe.record())}>
      <MicIcon />
      {COPY.transcribe.record}
    </Button>
    <Button onclick={() => start(() => transcribe.choose())}>
      <FileUpIcon />
      {COPY.transcribe.choose}
    </Button>
  </div>
</Card>
