<script lang="ts">
  import ArrowUpRightIcon from "@lucide/svelte/icons/arrow-up-right";
  import SlidersHorizontalIcon from "@lucide/svelte/icons/sliders-horizontal";
  import type { Snippet } from "svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Card } from "#lib/components/ui/card/index.js";
  import { ROUTES } from "#lib/constants.js";
  import { cn } from "#lib/utils.js";

  interface Props {
    title: string;
    /** Labels the link to the models page. */
    models: string;
    tone?: "voice" | "music";
    children: Snippet;
  }

  let { title, models, tone = "voice", children }: Props = $props();
</script>

<!-- A studio's settings, beside its editor. -->
<Card class="max-h-full min-h-0 w-80 shrink-0 gap-0 self-start p-0">
  <header class="flex items-center justify-between gap-2 border-b px-4 py-2.5">
    <h2 class="flex items-center gap-2 font-heading text-lg font-semibold">
      <SlidersHorizontalIcon class={cn("size-4.5", tone === "voice" ? "text-primary" : "text-secondary")} />
      {title}
    </h2>
    <Button variant="ghost" size="sm" class="-mr-1 text-secondary hover:text-secondary-hover" href={ROUTES.models}>
      {models}
      <ArrowUpRightIcon />
    </Button>
  </header>
  <div class="flex min-h-0 flex-col gap-4 overflow-y-auto p-4 [scrollbar-width:thin]">{@render children()}</div>
</Card>
