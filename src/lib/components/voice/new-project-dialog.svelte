<script lang="ts">
  import BookOpenIcon from "@lucide/svelte/icons/book-open";
  import MessagesSquareIcon from "@lucide/svelte/icons/messages-square";
  import ZapIcon from "@lucide/svelte/icons/zap";
  import { Dialog } from "#lib/components/ui/dialog/index.js";
  import { COPY, PROJECT_STARTS } from "#lib/constants.js";
  import { importer } from "#lib/voice/importer.svelte.js";
  import { voice } from "#lib/voice/store.svelte.js";
  import type { ProjectStart } from "#lib/voice/types.js";

  let { open = $bindable() }: { open: boolean } = $props();

  const copy = COPY.voice.starts;
  const ICONS = { quick: ZapIcon, dialogue: MessagesSquareIcon, book: BookOpenIcon };

  /** Every start opens the same editor; a book goes straight to choosing its file. */
  async function start(kind: ProjectStart) {
    open = false;
    if (kind === "book") importer.pick();
    await voice.newProject(kind);
  }
</script>

<Dialog bind:open title={copy.title} description={copy.description} close={COPY.dialog.close} size="lg">
  <div class="grid grid-cols-3 gap-3">
    {#each PROJECT_STARTS as kind (kind)}
      {@const Icon = ICONS[kind]}
      <button
        type="button"
        class="group flex flex-col items-start gap-3 rounded-2xl border bg-card p-4 text-left transition-colors outline-none hover:border-primary/50 hover:bg-accent/50 focus-visible:ring-3 focus-visible:ring-ring/40"
        onclick={() => start(kind)}
      >
        <span class="grid size-10 place-items-center rounded-xl bg-accent text-primary transition-transform group-hover:scale-105">
          <Icon class="size-5" />
        </span>
        <span class="flex flex-col gap-1">
          <span class="text-sm font-semibold">{copy.options[kind].title}</span>
          <span class="text-xs text-muted-foreground">{copy.options[kind].description}</span>
        </span>
      </button>
    {/each}
  </div>
</Dialog>
