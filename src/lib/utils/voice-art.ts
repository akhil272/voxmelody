/** A stable number from 0 to 1 for a voice, so each voice keeps its own ribbon. */
export function artSeed(key: string): number {
  let hash = 0x811c9dc5;
  for (let index = 0; index < key.length; index += 1) {
    hash ^= key.charCodeAt(index);
    hash = Math.imul(hash, 0x01000193);
  }
  return (hash >>> 0) / 0xffffffff;
}

/** Eases a value toward a target, by the time since the last frame, so starts and stops never jump. */
export function easeToward(value: number, target: number, elapsedMs: number, halfLifeMs = 260): number {
  const next = target + (value - target) * Math.pow(0.5, elapsedMs / halfLifeMs);
  return Math.abs(next - target) < 0.001 ? target : next;
}

const LINES = 46;
const STEPS = 90;

/**
 * Draws the voice's ribbon: fine lines that fold over each other.
 * `phase` moves the waves along; `energy` (0 to 1) lifts them while the voice speaks.
 */
export function drawVoiceArt(canvas: HTMLCanvasElement, seed: number, phase = 0, energy = 0) {
  const ratio = window.devicePixelRatio || 1;
  const width = Math.round(canvas.clientWidth * ratio);
  const height = Math.round(canvas.clientHeight * ratio);
  if (!width || !height) return;
  if (canvas.width !== width || canvas.height !== height) {
    canvas.width = width;
    canvas.height = height;
  }
  const context = canvas.getContext("2d");
  if (!context) return;
  context.clearRect(0, 0, width, height);
  context.globalCompositeOperation = "lighter";
  context.lineWidth = Math.max(1, ratio * 0.9);

  const twist = 1.6 + seed * 2.2;
  const offset = seed * Math.PI * 2;
  const base = height * (0.36 + seed * 0.08);
  // The lines fan out from each other, and lift further while the voice speaks.
  const fan = height * (0.3 + 0.06 * energy);
  const amplitude = height * (0.2 + 0.08 * energy);

  for (let line = 0; line < LINES; line += 1) {
    const t = line / (LINES - 1);
    // Violet at the back, lilac at the front, as on the brand mark.
    const hue = 258 + t * 26;
    const alpha = (0.08 + 0.32 * Math.sin(t * Math.PI)) * (0.85 + 0.15 * energy);
    context.strokeStyle = `hsla(${hue}, 85%, ${68 + t * 12}%, ${alpha})`;
    context.beginPath();
    for (let step = 0; step <= STEPS; step += 1) {
      const u = step / STEPS;
      const x = u * width;
      // The ribbon is thin at the edges and full in the middle.
      const envelope = Math.sin(Math.PI * (0.15 + u * 0.85));
      const wave =
        Math.sin(u * twist * Math.PI + phase + offset + t * 1.4) * 0.65 +
        Math.sin(u * (twist * 0.55) * Math.PI - phase * 0.6 + t * 2.6 + offset * 0.5) * 0.35;
      const lift = energy * 0.18 * Math.sin(u * 9 + phase * 2.3 + t * 3);
      const y = base + (t - 0.5) * fan * envelope + (wave + lift) * amplitude * envelope;
      if (step === 0) context.moveTo(x, y);
      else context.lineTo(x, y);
    }
    context.stroke();
  }
  context.globalCompositeOperation = "source-over";
}
