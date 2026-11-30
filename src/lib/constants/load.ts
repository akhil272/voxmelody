import type { LoadSetting } from "#lib/preferences/types.js";
import { COPY } from "./copy.js";

const copy = COPY.load;

export const LOAD_SETTINGS: { value: LoadSetting; label: string }[] = (
  ["auto", "light", "balanced", "full"] as const
).map((value) => ({ value, label: copy.loads[value].label }));

export const GRAPHICS_OPTIONS: { value: "use" | "avoid"; label: string }[] = [
  { value: "use", label: copy.graphicsOptions.use },
  { value: "avoid", label: copy.graphicsOptions.avoid },
];
