import { COPY, FILTER_KINDS, RECORDING_UI } from "#lib/constants.js";
import type { LibraryFilter, LibrarySort, Recording } from "#lib/library/types.js";
import type { ModelInfo } from "#lib/models/types.js";
import { matchesSearch } from "./browse.js";
import { modelLabel } from "./families.js";
import { formatTime } from "./time.js";

/** The chosen recording, or the newest when it is gone. */
export function findRecording(recordings: Recording[], id: number | null): Recording | undefined {
  return recordings.find((recording) => recording.id === id) ?? recordings[0];
}

export function toRecordingOptions(recordings: Recording[]) {
  return recordings.map(({ id, title, durationMs }) => ({
    value: String(id),
    label: COPY.mix.option(title, formatTime(durationMs / 1000)),
  }));
}

export function filterRecordings(recordings: Recording[], filter: LibraryFilter): Recording[] {
  if (filter === "all") return recordings;
  const kinds = FILTER_KINDS[filter];
  return recordings.filter(({ kind }) => kinds.includes(kind));
}

/** The name of the model that made a recording, when it is known and still in the catalogue. */
export function recordingModel(catalog: ModelInfo[], recording: Recording) {
  const model = catalog.find(({ id }) => id === recording.model);
  return model ? modelLabel(model) : undefined;
}

const SORTS: Record<LibrarySort, (one: Recording, other: Recording) => number> = {
  newest: (one, other) => other.createdMs - one.createdMs,
  oldest: (one, other) => one.createdMs - other.createdMs,
  title: (one, other) =>
    one.title.localeCompare(other.title, undefined, { numeric: true }) || other.createdMs - one.createdMs,
  longest: (one, other) => other.durationMs - one.durationMs,
  largest: (one, other) => other.bytes - one.bytes,
};

export function sortRecordings(recordings: Recording[], sort: LibrarySort): Recording[] {
  return [...recordings].sort(SORTS[sort]);
}

/** Recordings whose title, type or model matches every word. */
export function searchRecordings(recordings: Recording[], query: string, catalog: ModelInfo[]): Recording[] {
  const words = query.trim();
  if (!words) return recordings;
  return recordings.filter((recording) =>
    matchesSearch(
      [recording.title, RECORDING_UI[recording.kind].title, recordingModel(catalog, recording) ?? ""].join(" "),
      words,
    ),
  );
}

/** What recordings take up on disk. */
export function recordingsBytes(recordings: Recording[]) {
  return recordings.reduce((total, { bytes }) => total + bytes, 0);
}
