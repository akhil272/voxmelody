import { COPY } from "#lib/constants.js";
import type { ProjectVoice, TakeClip, TakeLabel, TakeView, VersionChange } from "#lib/projects/types.js";
import { toAudioUrl } from "./audio.js";
import { deliveryLabel } from "./delivery.js";
import { formatClock } from "./time.js";

/** Speeds closer than this are the same speed. */
const SAME_SPEED = 0.004;
/** Bytes before the WAV in a take clip: where the take starts and ends, in milliseconds. */
const CLIP_HEADER = 16;

/** Splits a take clip into its audio and where the take sits in it. */
export function readTakeClip(data: ArrayBuffer): TakeClip {
  const view = new DataView(data);
  const startMs = Number(view.getBigUint64(0, true));
  const endMs = Number(view.getBigUint64(8, true));
  return { url: toAudioUrl(data.slice(CLIP_HEADER)), startMs, endMs };
}

/** What sets a take apart from the sentence as it is now: its text, voice, speed, or when it was made. */
export function takeLabel(take: TakeView, text: string, settings: ProjectVoice | null): TakeLabel {
  const made = take.settings;
  if (take.text && take.text !== text) return { kind: "text" };
  if (made && settings && (made.model !== settings.model || made.voice !== settings.voice)) {
    return { kind: "voice", model: made.model, voice: made.voice };
  }
  if (made && settings && Math.abs(made.speed - settings.speed) > SAME_SPEED) return { kind: "speed", speed: made.speed };
  if (made?.delivery) return { kind: "delivery", name: deliveryLabel(made.delivery) };
  return { kind: "time", createdMs: take.createdMs };
}

/** Where to start the next take so the same moment of the sentence is heard. */
export function sameMoment(from: { positionMs: number; startMs: number; endMs: number } | null, to: TakeClip) {
  if (!from) return 0;
  const into = from.positionMs - from.startMs;
  if (into < 0 || from.positionMs > from.endMs) return 0;
  return Math.min(to.startMs + into, to.endMs);
}

const RELATIVE = new Intl.RelativeTimeFormat(undefined, { numeric: "auto" });
const UNITS: [Intl.RelativeTimeFormatUnit, number][] = [
  ["day", 86_400_000],
  ["hour", 3_600_000],
  ["minute", 60_000],
];

/** "2 minutes ago", or "now" within the last minute. */
export function formatAgo(milliseconds: number, now = Date.now()) {
  const age = now - milliseconds;
  for (const [unit, size] of UNITS) {
    if (age >= size) return RELATIVE.format(-Math.floor(age / size), unit);
  }
  return RELATIVE.format(0, "second");
}

/** A take's length with tenths, like "0:03.1", so close takes can be told apart. */
export function formatTakeLength(milliseconds: number) {
  const tenths = Math.max(0, Math.round(milliseconds / 100));
  const seconds = Math.floor(tenths / 10);
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}.${tenths % 10}`;
}

/** What a version changed, in words; `voiceName` names a voice from its model and id. */
export function describeChange(change: VersionChange, voiceName: (model: string, voice: string) => string) {
  const words = COPY.voice.versions.changes;
  switch (change.kind) {
    case "first":
      return words.first;
    case "edited":
      return words.edited(change.count);
    case "voice":
      return words.voice(voiceName(change.model, change.voice));
    case "speed":
      return words.speed(change.speed);
    case "takes":
      return words.takes(change.count);
    case "settings":
      return words.settings;
    case "restored":
      return words.restored(formatClock(change.fromMs));
    case "exported":
      return words.exported(change.format);
  }
}
