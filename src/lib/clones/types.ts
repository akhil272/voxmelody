export type CloneConsent = "own" | "permission";

/** Made from a person's recording, or from a written description. */
export type VoiceOrigin = "cloned" | "designed";

export type CloneError =
  | "tooShort"
  | "tooQuiet"
  | "audio"
  | "microphone"
  | "consent"
  | "name"
  | "description"
  | "realPerson"
  | "line"
  | "notInstalled"
  | "cancelled"
  | "engine"
  | "missing"
  | "storage";

export interface ClonedVoice {
  id: string;
  name: string;
  /** Absent for voices made before designing existed, which are all cloned. */
  origin?: VoiceOrigin;
  /** Whose voice a cloned voice is; designed voices have none. */
  consent?: CloneConsent;
  /** What a designed voice was made from. */
  description?: string;
  createdMs: number;
  durationMs: number;
  peaks: number[];
}

/** A checked recording that is not saved yet. */
export interface Sample {
  durationMs: number;
  peaks: number[];
  /** Noise or room echo is heard in the pauses, so Clean up is offered. */
  noisy: boolean;
}

/** One version of a described voice, speaking the sample line. */
export interface DesignVersion {
  index: number;
  durationMs: number;
  peaks: number[];
}
