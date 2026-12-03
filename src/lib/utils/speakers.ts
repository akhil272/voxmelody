import type { Project, Sentence, Speaker } from "#lib/projects/types.js";
import type { VoiceChoice } from "#lib/voice/types.js";

/** A speaker tag in the editor gutter. */
export interface SpeakerTag {
  name: string;
  colour: number;
  /** The same speaker as the paragraph before, shown as a quiet mark instead of the name again. */
  continued: boolean;
}

/** The voice a speaker uses, as the picker lists it. */
export function speakerChoice(choices: VoiceChoice[], speaker: Pick<Speaker, "model" | "voice">) {
  return choices.find(({ voice }) => voice.model === speaker.model && voice.id === speaker.voice);
}

/** Tags for sentences that start a paragraph, by sentence; none for a single voice. */
export function speakerTags(project: Project | null): Record<number, SpeakerTag> {
  if (!project || project.speakers.length < 2) return {};
  const byId = new Map(project.speakers.map((speaker) => [speaker.id, speaker]));
  const tags: Record<number, SpeakerTag> = {};
  let previous: number | null = null;
  for (const sentence of project.sentences) {
    const speaker = sentence.speaker === null ? undefined : byId.get(sentence.speaker);
    if (!sentence.paragraph || !speaker) continue;
    tags[sentence.id] = { name: speaker.name, colour: speaker.colour, continued: speaker.id === previous };
    previous = speaker.id;
  }
  return tags;
}

/** Each sentence's speaker colour, for the timeline; none for a single voice. */
export function speakerColours(project: Project | null): Record<number, number> {
  if (!project || project.speakers.length < 2) return {};
  const colours = new Map(project.speakers.map(({ id, colour }) => [id, colour]));
  return Object.fromEntries(
    project.sentences.flatMap(({ id, speaker }) => {
      const colour = speaker === null ? undefined : colours.get(speaker);
      return colour === undefined ? [] : [[id, colour]];
    }),
  );
}

/** The speaker after this sentence's, in the list's order, going round. */
export function nextSpeaker(project: Project, sentence: Sentence): Speaker | undefined {
  const { speakers } = project;
  const index = speakers.findIndex(({ id }) => id === sentence.speaker);
  return speakers[(index + 1) % speakers.length];
}

/** The sentences of a line's paragraph with the paragraphs before and after it. */
export function contextSentences(sentences: Sentence[], id: number): number[] {
  const index = sentences.findIndex((sentence) => sentence.id === id);
  if (index < 0) return [];
  const starts = sentences.flatMap((sentence, at) => (sentence.paragraph ? [at] : []));
  const paragraph = starts.findLastIndex((start) => start <= index);
  const from = starts[Math.max(0, paragraph - 1)] ?? 0;
  const to = starts[paragraph + 2] ?? sentences.length;
  return sentences.slice(from, to).map((sentence) => sentence.id);
}

/** A name for a new speaker that the project does not use yet. */
export function newSpeakerName(speakers: Speaker[], name: (number: number) => string): string {
  const taken = new Set(speakers.map((speaker) => speaker.name));
  let number = Math.max(2, speakers.length + 1);
  while (taken.has(name(number))) number += 1;
  return name(number);
}
