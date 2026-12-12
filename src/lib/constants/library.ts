import type { LibraryFilter, LibrarySort, RecordingKind } from "#lib/library/types.js";
import { COPY } from "./copy.js";

export const MAX_TITLE_LENGTH = 40;

export const DEFAULT_LIBRARY_FILTER: LibraryFilter = "all";

export const LIBRARY_FILTERS: { value: LibraryFilter; label: string }[] = [
  { value: "all", label: COPY.library.filters.all },
  { value: "voice", label: COPY.library.filters.voice },
  { value: "music", label: COPY.library.filters.music },
  { value: "mix", label: COPY.library.filters.mix },
];

/** Songs are music with singing, so they sit with music. */
export const FILTER_KINDS: Record<Exclude<LibraryFilter, "all">, RecordingKind[]> = {
  voice: ["voice"],
  music: ["music", "song"],
  mix: ["mix"],
};

export const DEFAULT_LIBRARY_SORT: LibrarySort = "newest";

export const LIBRARY_SORTS: { value: LibrarySort; label: string }[] = [
  { value: "newest", label: COPY.library.sorts.newest },
  { value: "oldest", label: COPY.library.sorts.oldest },
  { value: "title", label: COPY.library.sorts.title },
  { value: "longest", label: COPY.library.sorts.longest },
  { value: "largest", label: COPY.library.sorts.largest },
];
