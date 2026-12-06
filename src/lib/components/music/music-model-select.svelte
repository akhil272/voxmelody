<script lang="ts">
  import CircleCheckIcon from "@lucide/svelte/icons/circle-check";
  import InfoIcon from "@lucide/svelte/icons/info";
  import { Select, SelectContent, SelectItem, SelectTrigger } from "#lib/components/ui/select/index.js";
  import { COPY } from "#lib/constants.js";
  import { models } from "#lib/models/store.svelte.js";
  import { music } from "#lib/music/store.svelte.js";
  import { preferences } from "#lib/preferences/store.svelte.js";
  import { cn, describeFit, describeMusic, familyKey, modelName, musicControls } from "#lib/utils.js";

  const copy = COPY.music.modelInfo;
  let highlighted = $state<string | null>(null);
  /** The graphics card is looked up once, the first time the list opens, before fit is shown. */
  let checked = $state(false);

  async function opened(open: boolean) {
    if (!open) {
      highlighted = null;
      return;
    }
    if (checked) return;
    await models.loadGraphics().catch(() => {});
    checked = true;
  }

  const selected = $derived(music.model);
  // One entry per family; the selected model stands for its own family.
  const installed = $derived(
    models
      .installedFamilies("music", music.fits)
      .map((model) => (selected && familyKey(model) === familyKey(selected) ? selected : model)),
  );
  /** The model under the pointer or keyboard, else the chosen one. */
  const shown = $derived(installed.find((model) => model.id === highlighted) ?? selected);
  const note = $derived(shown ? copy.notes[shown.id] : undefined);
  const fit = $derived(shown && checked ? describeFit(shown, models.system, models.graphics, preferences.avoidGraphics) : null);

</script>

{#if selected}
  <div class="flex flex-col gap-1.5">
    <Select
      type="single"
      value={selected.id}
      items={installed.map((model) => ({ value: model.id, label: modelName(model) }))}
      onValueChange={(id: string) => preferences.setModel("music", id)}
      onOpenChange={opened}
    >
      <SelectTrigger class="w-full" aria-label={COPY.models.model}>
        <span class="min-w-0 truncate">{modelName(selected)}</span>
      </SelectTrigger>
      <!-- Hovering a model tells what it is good at before choosing it. -->
      <SelectContent class="w-[min(34rem,calc(100vw-2rem))] max-w-none" align="end">
        <div class="flex min-h-56">
          <div class="flex w-60 shrink-0 flex-col gap-0.5 border-r p-1.5">
            {#each installed as model (model.id)}
              <SelectItem value={model.id} label={modelName(model)} onHighlight={() => (highlighted = model.id)}>
                <span class="flex min-w-0 flex-col gap-0.5 whitespace-normal">
                  <span class="font-medium">{modelName(model)}</span>
                  <span class="truncate text-xs text-muted-foreground">{describeMusic(model)}</span>
                </span>
              </SelectItem>
            {/each}
          </div>
          {#if shown}
            <aside class="flex min-w-0 flex-1 flex-col gap-3 p-4" aria-live="polite">
              <div class="flex flex-col gap-1">
                <p class="text-[0.625rem] font-semibold tracking-[0.14em] text-muted-foreground uppercase">{copy.goodFor}</p>
                <p class="font-heading text-base leading-snug font-semibold">
                  {note?.goodFor ?? COPY.models.descriptions[shown.id] ?? modelName(shown)}
                </p>
              </div>
              {#if note}
                <ul class="flex flex-col gap-1.5 text-sm">
                  {#each note.points as point (point)}
                    <li class="flex gap-2">
                      <CircleCheckIcon class="mt-0.5 size-3.5 shrink-0 text-secondary" />
                      <span>{point}</span>
                    </li>
                  {/each}
                </ul>
              {/if}
              <dl class="mt-auto grid grid-cols-[auto_1fr] gap-x-3 gap-y-1 border-t pt-3 text-xs">
                <dt class="text-muted-foreground">{copy.makes}</dt>
                <dd>{describeMusic(shown)}</dd>
                {#if musicControls(shown).length}
                  <dt class="text-muted-foreground">{copy.follows}</dt>
                  <dd>{musicControls(shown).join(", ")}</dd>
                {/if}
              </dl>
              {#if fit}
                <p class={cn("flex items-start gap-1.5 text-xs", fit.fit === "well" ? "text-success" : "text-warning")}>
                  <InfoIcon class="mt-px size-3.5 shrink-0" />
                  <span>{COPY.models.fits[fit.fit]}{fit.reason ? `. ${fit.reason}` : ""}</span>
                </p>
              {/if}
            </aside>
          {/if}
        </div>
      </SelectContent>
    </Select>
    <p class="text-xs text-muted-foreground">
      {[describeMusic(selected), ...musicControls(selected)].join(" · ")}
    </p>
  </div>
{/if}
