import type { Graphics, ModelFit, ModelInfo, SystemInfo } from "#lib/models/types.js";
import { hasEnoughMemory } from "./memory.js";

/**
 * How a model suits this computer: it needs more memory, it falls back to the
 * processor, or its device is present with enough memory.
 */
export function modelFit(
  model: ModelInfo,
  system: SystemInfo | null,
  graphics: Graphics | null,
  avoidGraphics: boolean,
): ModelFit | null {
  if (!system) return null;
  if (!hasEnoughMemory(system.memoryBytes, model.recommendedMemory)) return "memory";
  if (model.runsOn === "processor") return "well";
  const holds = !!graphics && graphics.memoryBytes >= (model.music?.graphicsMemory ?? 0);
  return holds && !avoidGraphics ? "well" : "slowly";
}
