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

/** Pixels each waveform bar needs, its gap included. */
const BAR_PIXELS = 3;

/**
 * At most as many bars as fit in `pixels`, each the loudest of the peaks it covers, so a long
 * project still shows its shape when each sentence is only a few pixels wide.
 */
export function fitPeaks(peaks: number[], pixels: number): number[] {
  const count = Math.max(1, Math.min(peaks.length, Math.floor(pixels / BAR_PIXELS)));
  if (count >= peaks.length) return peaks;
  const size = peaks.length / count;
  return Array.from({ length: count }, (_, index) =>
    Math.max(...peaks.slice(Math.floor(index * size), Math.max(Math.floor((index + 1) * size), Math.floor(index * size) + 1))),
  );
}
