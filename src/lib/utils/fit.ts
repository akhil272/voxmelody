import { COPY } from "#lib/constants.js";
import type { FitReport, Graphics, ModelFit, ModelInfo, SlowReason, SystemInfo } from "#lib/models/types.js";
import { formatEstimate } from "./estimate.js";
import { formatMemory } from "./format.js";
import { hasEnoughMemory } from "./memory.js";

const MINUTE = 60;

/** The graphics memory a model wants, or zero when it needs no card. */
function graphicsNeed(model: ModelInfo) {
  return model.music?.graphicsMemory ?? model.voice?.graphicsMemory ?? model.transcribe?.graphicsMemory ?? 0;
}

/** Why a model that could use a graphics card runs on the processor here, if it does. */
function slowReason(model: ModelInfo, graphics: Graphics | null, avoidGraphics: boolean): SlowReason | null {
  if (model.runsOn === "processor") return null;
  if (avoidGraphics) return "avoided";
  if (!graphics) return "noGraphics";
  return graphics.memoryBytes >= graphicsNeed(model) ? null : "smallGraphics";
}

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
  return slowReason(model, graphics, avoidGraphics) ? "slowly" : "well";
}

/** The fit with the reason in a sentence and, for a slow model, a measured time per minute of audio. */
export function describeFit(
  model: ModelInfo,
  system: SystemInfo | null,
  graphics: Graphics | null,
  avoidGraphics: boolean,
): FitReport | null {
  const fit = modelFit(model, system, graphics, avoidGraphics);
  if (!fit || !system) return null;
  const copy = COPY.models.fitReasons;
  if (fit === "memory") {
    const reason = copy.memory(formatMemory(model.recommendedMemory), formatMemory(system.memoryBytes));
    return { fit, reason, estimate: null };
  }
  const why = slowReason(model, graphics, avoidGraphics);
  if (fit === "well" || !why) return { fit, reason: null, estimate: null };
  const reason =
    why === "smallGraphics" && graphics
      ? copy.smallGraphics(formatMemory(graphics.memoryBytes), formatMemory(graphicsNeed(model)))
      : copy[why === "avoided" ? "avoided" : "noGraphics"];
  const seconds = model.processorSeconds;
  const estimate = seconds ? copy.perMinute(formatEstimate(seconds * MINUTE)) : copy.unmeasured;
  return { fit, reason, estimate };
}

/** The same models with those this computer cannot run moved to the end, otherwise in order. */
export function runnableFirst(list: ModelInfo[], cannotRun: (model: ModelInfo) => boolean) {
  return [...list.filter((model) => !cannotRun(model)), ...list.filter(cannotRun)];
}
