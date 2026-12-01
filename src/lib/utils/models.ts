import { ALL, COPY, MAX_MODEL_BYTES } from "#lib/constants.js";
import type { ModelFilter, ModelInfo, ModelSort } from "#lib/models/types.js";
import { modelName } from "./families.js";
import type { MusicMode } from "#lib/music/types.js";

/** Pocket TTS and IndexTTS2 speak in the voices made in My Voices. */
export function speaksRecordedVoices(model: ModelInfo) {
  const family = model.voice?.family;
  return family === "pocket" || family === "index_tts2";
}

function compare(sort: ModelSort, sizeOf: (id: string) => number) {
  return (a: ModelInfo, b: ModelInfo) => {
    if (sort === "newest") return b.released.localeCompare(a.released);
    if (sort === "smallest") return sizeOf(a.id) - sizeOf(b.id);
    if (sort === "name") return a.name.localeCompare(b.name);
    // The catalog already lists recommended models first.
    return 0;
  };
}

export function filterModels(
  models: ModelInfo[],
  filter: ModelFilter,
  sizeOf: (id: string) => number,
  isFavourite: (model: ModelInfo) => boolean,
) {
  const search = filter.search.trim().toLowerCase();
  return models
    .filter(
      (model) =>
        `${model.name} ${modelName(model)} ${model.author}`.toLowerCase().includes(search) &&
        (filter.kind === ALL || model.kind === filter.kind) &&
        (filter.licence === ALL || model.licence === filter.licence) &&
        sizeOf(model.id) < MAX_MODEL_BYTES[filter.size] &&
        (!filter.favourites || isFavourite(model)),
    )
    .sort(compare(filter.sort, sizeOf));
}

/** One option per model; a family shows its own name. */
export function toModelOptions(models: ModelInfo[]) {
  return models.map((model) => ({ value: model.id, label: modelName(model) }));
}

/** What a music model makes, such as "Instrumentals, songs"; empty for voice models. */
export function describeMusic(model: ModelInfo) {
  const { makes } = COPY.models;
  const kinds = [model.music?.instrumental && makes.instrumental, model.music?.song && makes.song].filter(Boolean);
  return kinds.join(", ").replace(/^./, (letter) => letter.toUpperCase());
}

/** The model can make this kind of track. */
export function makesMusic(mode: MusicMode) {
  return (model: ModelInfo) => (mode === "song" ? !!model.music?.song : !!model.music?.instrumental);
}
