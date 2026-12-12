interface WaveOptions {
  width: number;
  baseline: number;
  amplitude: number;
  cycles: number;
  phase: number;
}

const WAVE_STEPS = 48;

function wavePoints({ width, baseline, amplitude, cycles, phase }: WaveOptions) {
  return Array.from({ length: WAVE_STEPS + 1 }, (_, step) => {
    const progress = step / WAVE_STEPS;
    const envelope = 0.35 + 0.65 * Math.sin(Math.PI * (0.15 + progress * 0.7));
    const y = baseline + Math.sin(progress * cycles * 2 * Math.PI + phase) * amplitude * envelope;
    return `${(progress * width).toFixed(1)} ${y.toFixed(1)}`;
  });
}

export function wavePath(options: WaveOptions) {
  return `M${wavePoints(options).join("L")}`;
}

/** Closed area between two waves. */
export function waveBand(upper: WaveOptions, lower: WaveOptions) {
  return `${wavePath(upper)}L${wavePoints(lower).reverse().join("L")}Z`;
}

/** Deterministic bar heights from 0.15 to 1, tallest near the middle. */
export function waveformHeights(count: number) {
  return Array.from({ length: count }, (_, index) => {
    const envelope = Math.sin((Math.PI * (index + 0.5)) / count);
    const texture = 0.45 + 0.55 * Math.abs(Math.sin(index * 2.4));
    return Number(Math.max(0.15, envelope * texture).toFixed(3));
  });
}

/**
 * The loudest peak across all groups, never below `floor`.
 * A loop, because spreading a long book's peaks into Math.max exceeds the argument limit.
 */
export function loudestPeak(groups: readonly (readonly number[])[], floor = 0.01): number {
  let loudest = floor;
  for (const peaks of groups) {
    for (const peak of peaks) if (peak > loudest) loudest = peak;
  }
  return loudest;
}

/** Pixels each waveform bar needs, its gap included. */
const BAR_PIXELS = 3;

/**
 * As many bars as fit in `pixels`, so every sentence of a project draws bars of the same width.
 * Fewer peaks than bars are spread out smoothly; more are each the loudest of the peaks they cover,
 * so a long project still shows its shape when each sentence is only a few pixels wide.
 */
export function fitPeaks(peaks: number[], pixels: number): number[] {
  const count = Math.max(1, Math.floor(pixels / BAR_PIXELS));
  if (peaks.length === 0) return [];
  if (count === peaks.length) return peaks;
  if (count > peaks.length) {
    const last = peaks.length - 1;
    return Array.from({ length: count }, (_, index) => {
      const at = count === 1 ? 0 : (index / (count - 1)) * last;
      const low = Math.floor(at);
      const high = Math.min(low + 1, last);
      return peaks[low] + (peaks[high] - peaks[low]) * (at - low);
    });
  }
  const size = peaks.length / count;
  return Array.from({ length: count }, (_, index) => {
    const start = Math.floor(index * size);
    const end = Math.max(Math.floor((index + 1) * size), start + 1);
    return loudestPeak([peaks.slice(start, end)], -Infinity);
  });
}
