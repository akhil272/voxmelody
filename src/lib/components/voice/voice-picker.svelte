<script lang="ts">
  import SearchIcon from "@lucide/svelte/icons/search";
  import { tick, untrack } from "svelte";
  import OptionSelect from "#lib/components/shared/option-select.svelte";
  import VoiceRow from "#lib/components/voice/voice-row.svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Input } from "#lib/components/ui/input/index.js";
  import { Segmented } from "#lib/components/ui/segmented/index.js";
  import { ALL_LANGUAGES, COPY, ROUTES, VOICE_FILTERS } from "#lib/constants.js";
  import { preferences } from "#lib/preferences/store.svelte.js";
  import { isReviewed, toLanguageOptions, voiceSections } from "#lib/utils.js";
  import { voice } from "#lib/voice/store.svelte.js";
  import type { VoiceChoice } from "#lib/voice/types.js";

  /** Shared by the studio now and by sentences and speakers later. */
  let { onchoose, onclose }: { onchoose: (choice: VoiceChoice) => void; onclose: () => void } = $props();

  const copy = COPY.voice.picker;
  const LIST_ID = "voice-picker-list";

  const languages = $derived([
    { value: ALL_LANGUAGES, label: copy.allLanguages },
    ...toLanguageOptions(voice.choices.map(({ voice }) => voice)),
  ]);
  // Opens on the chosen voice's language: a voice belongs to a language.
  const start = voice.current && !voice.current.cloned ? voice.current.voice.language : ALL_LANGUAGES;

  let search = $state("");
  let language = $state(start);
  let filter = $state<(typeof VOICE_FILTERS)[number]>("all");
  let active = $state(0);
  let list = $state<HTMLElement | null>(null);
  /**
   * Voices listed under Favourites when it opened. One unstarred there stays until the view changes,
   * so the list never jumps under the pointer and the star can be put back.
   */
  let listed = $state<string[]>([]);

  const sections = $derived(
    voiceSections(voice.choices, preferences.recentVoices, {
      search,
      language,
      favourites: filter === "favourites",
      isFavourite: (key) => preferences.isFavourite(key) || listed.includes(key),
    }),
  );
  const flat = $derived(sections.flatMap(({ choices }) => choices));
  const rowId = (index: number) => `${LIST_ID}-${index}`;

  // The chosen voice starts active, so arrows move from it. Only a new view resets it, never a star.
  $effect.pre(() => {
    void language;
    void filter;
    untrack(() => {
      active = Math.max(flat.findIndex(({ key }) => key === voice.current?.key), 0);
      scrollTo(active);
    });
  });

  /** Brings a row into view; only keyboard moves and a new view scroll the list. */
  function scrollTo(index: number) {
    void tick().then(() => document.getElementById(rowId(index))?.scrollIntoView({ block: "nearest" }));
  }

  function move(step: number) {
    if (flat.length === 0) return;
    active = Math.min(Math.max(active + step, 0), flat.length - 1);
    scrollTo(active);
  }

  function show(next: string) {
    filter = next === "favourites" ? "favourites" : "all";
    listed = filter === "favourites" ? voice.choices.filter(({ key }) => preferences.isFavourite(key)).map(({ key }) => key) : [];
  }

  function choose(choice: VoiceChoice | undefined) {
    if (choice) onchoose(choice);
  }

  function onSearchKey(event: KeyboardEvent) {
    if (event.key === "ArrowDown") {
      event.preventDefault();
      list?.focus();
    } else if (event.key === "Enter") {
      event.preventDefault();
      choose(flat[active]);
    }
  }

  function onListKey(event: KeyboardEvent) {
    const choice = flat[active];
    const keys: Record<string, () => void> = {
      ArrowDown: () => move(1),
      ArrowUp: () => (active === 0 ? document.getElementById(`${LIST_ID}-search`)?.focus() : move(-1)),
      Home: () => move(-flat.length),
      End: () => move(flat.length),
      " ": () => choice && void voice.toggleSample(choice),
      Enter: () => choose(choice),
    };
    const action = keys[event.key];
    if (!action) return;
    event.preventDefault();
    action();
  }
</script>

<div class="flex max-h-[min(32rem,calc(var(--bits-popover-content-available-height)-1rem))] flex-col">
  <div class="flex flex-col gap-2 border-b p-3">
    <div class="relative">
      <SearchIcon class="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-muted-foreground" />
      <Input
        id={`${LIST_ID}-search`}
        class="pl-9"
        bind:value={search}
        placeholder={copy.search}
        aria-label={copy.search}
        aria-controls={LIST_ID}
        aria-activedescendant={flat.length > 0 ? rowId(active) : undefined}
        autocomplete="off"
        spellcheck={false}
        oninput={() => {
          active = 0;
          scrollTo(0);
        }}
        onkeydown={onSearchKey}
      />
    </div>
    <div class="flex items-center gap-2">
      {#if languages.length > 2}
        <div class="min-w-0 flex-1">
          <OptionSelect
            label={COPY.voice.language}
            value={language}
            options={languages}
            onchange={(value: string) => (language = value)}
          />
        </div>
      {/if}
      <Segmented
        label={copy.show}
        value={filter}
        options={VOICE_FILTERS.map((value) => ({ value, label: copy.filters[value] }))}
        onchange={show}
      />
    </div>
  </div>
  <div
    bind:this={list}
    id={LIST_ID}
    role="listbox"
    tabindex="0"
    aria-label={copy.choose}
    aria-activedescendant={flat.length > 0 ? rowId(active) : undefined}
    class="min-h-0 flex-1 overflow-y-auto p-2 outline-none [scrollbar-width:thin] focus-visible:ring-3 focus-visible:ring-ring/30"
    onkeydown={onListKey}
  >
    {#each sections as section (section.id)}
      <div role="group" aria-label={copy.sections[section.id]} class="flex flex-col">
        <p class="px-2 pt-2 pb-1 text-xs font-medium tracking-wide text-muted-foreground uppercase">
          {copy.sections[section.id]}
        </p>
        {#each section.choices as choice (choice.key)}
          {@const index = flat.indexOf(choice)}
          <VoiceRow
            id={rowId(index)}
            {choice}
            active={index === active}
            chosen={choice.key === voice.current?.key}
            onchoose={() => choose(choice)}
            onhover={() => (active = index)}
          />
        {/each}
      </div>
    {:else}
      <p class="px-2 py-6 text-center text-sm text-muted-foreground">
        {filter === "favourites" && !search ? copy.noFavourites : copy.empty}
      </p>
    {/each}
  </div>
  <div class="flex items-center justify-between gap-3 border-t p-2">
    <Button variant="link" size="sm" href={ROUTES.models} onclick={onclose}>{copy.more}</Button>
    {#if language !== ALL_LANGUAGES && !isReviewed(language)}
      <p class="truncate px-2 text-xs text-muted-foreground">{copy.unreviewed}</p>
    {/if}
  </div>
</div>
