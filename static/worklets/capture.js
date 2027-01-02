/* global AudioWorkletProcessor, registerProcessor, sampleRate */

/** Hands on the microphone's sound as 16-bit samples, a tenth of a second at a time. */
class Capture extends AudioWorkletProcessor {
  #length = Math.round(sampleRate / 10);
  #samples = new Int16Array(this.#length);
  #filled = 0;
  #loudest = 0;

  constructor() {
    super();
    // Asked for the rest when recording ends; an empty answer follows it.
    this.port.onmessage = () => {
      this.#send();
      this.port.postMessage(null);
    };
  }

  process([input]) {
    const [first, ...others] = input;
    for (let index = 0; index < (first?.length ?? 0); index++) {
      const sum = others.reduce((total, channel) => total + channel[index], first[index]);
      const sample = Math.max(-1, Math.min(1, sum / input.length));
      this.#loudest = Math.max(this.#loudest, Math.abs(sample));
      this.#samples[this.#filled++] = Math.round(sample * 32767);
      if (this.#filled === this.#length) this.#send();
    }
    return true;
  }

  #send() {
    const samples = this.#samples.slice(0, this.#filled).buffer;
    if (this.#filled > 0) this.port.postMessage({ samples, level: this.#loudest }, [samples]);
    this.#filled = 0;
    this.#loudest = 0;
  }
}

registerProcessor("capture", Capture);
