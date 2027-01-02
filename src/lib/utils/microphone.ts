import { CAPTURE_RATE, CAPTURE_WORKLET } from "#lib/constants.js";

/** The microphone as it sounds: processing made for calls changes a voice. Throws "microphone". */
export async function openMicrophone(autoGainControl = false) {
  try {
    return await navigator.mediaDevices.getUserMedia({
      audio: { echoCancellation: false, noiseSuppression: false, autoGainControl },
    });
  } catch {
    throw new Error("microphone");
  }
}

interface Sound {
  samples: ArrayBuffer;
  /** The loudest sample, from 0 to 1. */
  level: number;
}

/** Streams the microphone as 16 kHz mono 16-bit samples. */
export class Microphone {
  #stream: MediaStream | null = null;
  #context: AudioContext | null = null;
  #capture: AudioWorkletNode | null = null;
  /** Answers once the last sound was handed on. */
  #ended: (() => void) | null = null;
  paused = false;

  /** Asks for the microphone; throws "microphone". `onlost` runs when it is unplugged. */
  async open(onlost: () => void) {
    this.#stream = await openMicrophone(true);
    this.#stream.getAudioTracks()[0]?.addEventListener("ended", onlost);
    try {
      // The browser converts to the context's rate.
      this.#context = new AudioContext({ sampleRate: CAPTURE_RATE });
      await this.#context.audioWorklet.addModule(CAPTURE_WORKLET);
      this.#capture = new AudioWorkletNode(this.#context, "capture", { numberOfOutputs: 0 });
    } catch {
      this.close();
      throw new Error("microphone");
    }
  }

  start(onsound: (sound: Sound) => void) {
    if (!this.#context || !this.#stream || !this.#capture) return;
    this.#capture.port.onmessage = ({ data }: MessageEvent<Sound | null>) => {
      if (!data) this.#ended?.();
      else if (!this.paused) onsound(data);
    };
    this.#context.createMediaStreamSource(this.#stream).connect(this.#capture);
  }

  /** Resolves once the last sound was handed on. */
  async stop() {
    const capture = this.#capture;
    if (capture) {
      await new Promise<void>((resolve) => {
        this.#ended = resolve;
        capture.port.postMessage(null);
        // A context the system has suspended never answers.
        setTimeout(resolve, 500);
      });
    }
    this.close();
  }

  close() {
    this.#stream?.getTracks().forEach((track) => track.stop());
    void this.#context?.close();
    this.#stream = this.#context = this.#capture = null;
  }
}
