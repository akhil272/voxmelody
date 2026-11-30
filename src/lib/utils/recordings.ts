import { COPY, FILTER_KINDS } from "#lib/constants.js";
import type { LibraryFilter, Recording } from "#lib/library/types.js";
import type { ModelInfo } from "#lib/models/types.js";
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
