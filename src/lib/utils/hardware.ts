import { COPY } from "#lib/constants.js";
import type { Graphics, SystemInfo } from "#lib/models/types.js";
import { formatMemory } from "./format.js";

/** "8 cores · 16 threads", or the threads alone when cores are unknown. */
export function describeProcessor(system: SystemInfo) {
  const copy = COPY.system;
  return system.physicalCores > 0 ? copy.cores(system.physicalCores, system.cpuThreads) : copy.threads(system.cpuThreads);
}

/** "GTX 1060 · 6 GB", or "Apple M2 · 16 GB shared memory" for a built-in card. */
export function describeGraphics(graphics: Graphics) {
  const copy = COPY.system;
  const memory = formatMemory(graphics.memoryBytes);
  return graphics.integrated ? copy.sharedMemory(graphics.name, memory) : copy.graphicsMemory(graphics.name, memory);
}
