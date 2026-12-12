import { COPY } from "#lib/constants.js";
import type { ModelInfo } from "#lib/models/types.js";

/** One key per family, or the pack id for a model on its own. */
export function familyKey(model: ModelInfo) {
  return model.family ?? model.id;
}

/** Models grouped by family in catalog order, each group's sizes in their own order. */
export function groupFamilies(models: ModelInfo[]) {
  const groups = new Map<string, ModelInfo[]>();
  for (const model of models) {
    const key = familyKey(model);
    groups.set(key, [...(groups.get(key) ?? []), model]);
  }
  return [...groups.values()].map((group) =>
    group.toSorted((a, b) => (a.variantOrder ?? 0) - (b.variantOrder ?? 0)),
  );
}

/** The size to show: the preferred one when given, otherwise the first. */
export function pickVariant(variants: ModelInfo[], preferred: string | undefined) {
  return variants.find((model) => model.id === preferred) ?? variants[0];
}

/** A model with its size, such as "Kitten Mini", so recordings from two sizes can be told apart. */
export function modelLabel(model: ModelInfo) {
  const family = model.family && COPY.models.families[model.family];
  const size = model.variant && COPY.models.variants[model.variant];
  return family && size ? `${family.short} ${size}` : modelName(model);
}

/** The family's name for a size of a family, otherwise the model's own. */
export function modelName(model: ModelInfo) {
  return (model.family && COPY.models.families[model.family]?.name) || model.name;
}
