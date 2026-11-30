import { COPY } from "#lib/constants.js";

const MINUTE = 60;

/** "About 40 s" or "About 3 min". */
export function formatEstimate(seconds: number) {
  const copy = COPY.activity;
  const time = seconds < MINUTE ? copy.seconds(Math.max(1, Math.round(seconds))) : copy.minutes(Math.round(seconds / MINUTE));
  return copy.estimate(time);
}
