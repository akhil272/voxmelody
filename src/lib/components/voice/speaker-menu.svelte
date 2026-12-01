<script lang="ts">
  import CheckIcon from "@lucide/svelte/icons/check";
  import { onMount } from "svelte";
  import { COPY } from "#lib/constants.js";
  import { speakers } from "#lib/voice/speakers.svelte.js";
  import { voice } from "#lib/voice/store.svelte.js";

  interface Props {
    /** A sentence of the paragraph whose speaker changes. */
    sentence: number;
    anchor: { left: number; top: number };
    onclose: () => void;
  }

  let { sentence, anchor, onclose }: Props = $props();

  let menu = $state<HTMLDivElement | null>(null);
  const current = $derived(voice.project?.sentences.find(({ id }) => id === sentence)?.speaker ?? null);

  function choose(id: number) {
    // Read before closing: closing removes this menu and its props.
    const [target, changed] = [sentence, id !== current];
    onclose();
    if (changed) void speakers.assign([target], id);
  }

  function key(event: KeyboardEvent) {
    const items = [...(menu?.querySelectorAll<HTMLButtonElement>("button") ?? [])];
    const index = items.indexOf(document.activeElement as HTMLButtonElement);
    if (event.key === "Escape") onclose();
    else if (event.key === "ArrowDown") items[(index + 1) % items.length]?.focus();
    else if (event.key === "ArrowUp") items[(index - 1 + items.length) % items.length]?.focus();
    else return;
    event.preventDefault();
  }

  // Opens with the current speaker focused; clicking elsewhere closes it.
  onMount(() => {
    menu?.querySelector<HTMLButtonElement>("[aria-checked=true]")?.focus();
    const away = (event: PointerEvent) => {
      if (!menu?.contains(event.target as Node)) onclose();
    };
    document.addEventListener("pointerdown", away, true);
    return () => document.removeEventListener("pointerdown", away, true);
  });
</script>

<div
  bind:this={menu}
  class="absolute z-20 flex w-48 flex-col rounded-xl border bg-popover p-1 shadow-lg"
  style:left="{Math.max(anchor.left, 8)}px"
  style:top="{anchor.top + 4}px"
  role="menu"
  tabindex="-1"
  aria-label={COPY.voice.speakers.title}
  onkeydown={key}
>
  {#each speakers.list as speaker (speaker.id)}
    <button
      type="button"
      role="menuitemradio"
      aria-checked={speaker.id === current}
      class="flex items-center gap-2 rounded-lg px-2 py-1.5 text-left text-sm outline-none hover:bg-muted focus-visible:bg-muted"
      onclick={() => choose(speaker.id)}
    >
      <span class="size-2.5 shrink-0 rounded-full" style:background-color="var(--speaker-{speaker.colour})"></span>
      <span class="min-w-0 flex-1 truncate">{speaker.name}</span>
      {#if speaker.id === current}<CheckIcon class="size-4 shrink-0 text-primary" />{/if}
    </button>
  {/each}
</div>
