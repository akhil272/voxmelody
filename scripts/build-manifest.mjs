// Rebuilds src-tauri/models.json from pinned Hugging Face commits.
// Usage: node scripts/build-manifest.mjs
import { createHash } from "node:crypto";
import { writeFileSync } from "node:fs";

const HOST = "https://huggingface.co";
const ESPEAK = "espeak-ng-data";
const ESPEAK_FILES = [
  ...["intonations", "phondata", "phonindex", "phontab"],
  ...["en", "es", "fr", "hi", "it", "pt"].map((language) => `${language}_dict`),
  ...["en", "en-029", "en-GB-scotland", "en-GB-x-gbclan", "en-GB-x-gbcwmd", "en-GB-x-rp", "en-US", "en-US-nyc"].map(
    (voice) => `lang/gmw/${voice}`,
  ),
  ...["lang/inc/hi", "lang/roa/es", "lang/roa/fr", "lang/roa/it", "lang/roa/pt", "lang/roa/pt-BR"],
];

const GIB = 1024 ** 3;
const ENGLISH_ESPEAK = ESPEAK_FILES.filter((file) => !/_dict$|^lang\/(?!gmw)/.test(file) || file === "en_dict");
const SUPERTONIC_LANGUAGES =
  "en ar bg cs da de el es et fi fr hi hr hu id it ja ko lt lv nl pl pt ro ru sk sl sv tr uk vi".split(" ");

const APACHE = { licence: "Apache-2.0", restricted: false };
const ACE_STEP = {
  kind: "music",
  runsOn: "either",
  author: "ACE-Step",
  licence: "MIT",
  restricted: false,
  languages: [],
  repo: "Serveurperso/ACE-Step-1.5-GGUF",
  commit: "666ac70204440867d8c01ba4b119cc79c95b370a",
};

// Packs that share voices, controls, languages and licence, and differ only in size,
// are one family with a size choice. Pack ids stay the same.
const KITTEN_SIZES = ["nano", "micro", "mini"];

const kitten = (size, details) => ({
  id: `kitten-${size}`,
  kind: "voice",
  family: "kitten",
  variant: size,
  variantOrder: KITTEN_SIZES.indexOf(size),
  name: `Kitten ${size[0].toUpperCase()}${size.slice(1)} 0.8`,
  author: "KittenML",
  released: "2026-02-19",
  ...APACHE,
  languages: ["en-us"],
  recommendedMemory: 4 * GIB,
  files: ["LICENSE", "tokens.txt", ...ENGLISH_ESPEAK.map((file) => `${ESPEAK}/${file}`), "voices.bin", details.model],
  ...details,
  model: undefined,
  voice: { family: "kitten", file: details.model },
});

/** What a music model makes, and which Music Studio controls it follows. */
const ACE_STEP_CAPABILITIES = { instrumental: true, song: true, tempo: true, language: true, creativity: true };

const aceStep = ({ lm, dit, ...details }) => ({
  ...ACE_STEP,
  ...details,
  files: ["LICENSE", "vae-BF16.gguf", lm, "Qwen3-Embedding-0.6B-Q8_0.gguf", dit],
  music: { runtime: "aceStep", lm, dit, ...ACE_STEP_CAPABILITIES, ...details.music },
});

// audio.cpp packages carry everything a model needs in one file, and read their own settings.
const AUDIO_CPP_FIXED = { steps: 0, guidance: false, tempo: false, language: false, creativity: false };

const magenta = (size, details) => ({
  id: `magenta-rt2-${size}`,
  kind: "music",
  name: `Magenta RealTime 2 ${size[0].toUpperCase()}${size.slice(1)}`,
  author: "Google DeepMind",
  released: "2026-05-28",
  licence: "CC-BY-4.0",
  restricted: false,
  runsOn: "either",
  page: "google/magenta-realtime-2",
  precision: "8-bit",
  languages: [],
  repo: "audio-cpp/Magenta-RealTime-2-GGUF",
  commit: "16ebc99233e394fdb673ca1de94f1c81b560b5a0",
  files: [`magenta-rt2-${size}-q8_0.gguf`],
  ...details,
  music: {
    runtime: "audioCpp",
    family: "magenta_realtime_2",
    file: `magenta-rt2-${size}-q8_0.gguf`,
    ...AUDIO_CPP_FIXED,
    instrumental: true,
    song: false,
    ...details.music,
  },
});

// ZONOS3-Mini's preset English voices, as speaker embeddings beside the model.
const ZONOS3_VOICES = [
  "Imogen_en-British_F_1",
  "Rupert_en-British_M_1",
  "Cillian_en-Irish_M_1",
  "Savannah_en-American_F_1",
  "Wyatt_en-American_M_1",
  "Jett_en-energetic_M_1",
  "Thaddeus_en-announcervoice_M_1",
  "Willow_en-asrm_F_1",
  "Morgana_en-witch_F_1",
  "Sakura_en-anime_F_1",
];

const SMALL_LM = "acestep-5Hz-lm-0.6B-Q8_0.gguf";
const MEDIUM_LM = "acestep-5Hz-lm-1.7B-Q8_0.gguf";

// The first pack of each kind is the recommended one; its id is also its folder name.
const PACKS = [
  {
    id: "voice",
    kind: "voice",
    name: "Kokoro 1.0",
    author: "hexgrad",
    released: "2025-01-27",
    ...APACHE,
    page: "hexgrad/Kokoro-82M",
    parameters: "82M",
    precision: "32-bit",
    languages: ["en-us", "en-gb", "es", "fr", "hi", "it", "pt-br"],
    voice: { family: "kokoro", file: "model.onnx" },
    repo: "csukuangfj/kokoro-multi-lang-v1_0",
    commit: "f7b96bb6bef5c5da4d3aa4f4e0498fbbf62dc78b",
    recommendedMemory: 4 * GIB,
    files: [
      "LICENSE",
      "tokens.txt",
      "lexicon-us-en.txt",
      "lexicon-gb-en.txt",
      ...ESPEAK_FILES.map((file) => `${ESPEAK}/${file}`),
      "voices.bin",
      "model.onnx",
    ],
  },
  {
    id: "supertonic-3",
    kind: "voice",
    name: "Supertonic 3",
    author: "Supertone",
    released: "2026-04-29",
    licence: "OpenRAIL-M",
    restricted: true,
    page: "Supertone/supertonic-3",
    parameters: "99M",
    precision: "8-bit",
    languages: SUPERTONIC_LANGUAGES,
    // Two runs differ by 113 cents median pitch, so another take is worth hearing.
    voice: { family: "supertonic", file: "", variesEachTake: true },
    repo: "csukuangfj2/sherpa-onnx-supertonic-3-tts-int8-2026-05-11",
    commit: "cca5a0e6c96e1d2c720986bf7e75fcc81dee3ae4",
    recommendedMemory: 4 * GIB,
    files: [
      "duration_predictor.int8.onnx",
      "text_encoder.int8.onnx",
      "tts.json",
      "unicode_indexer.bin",
      "vector_estimator.int8.onnx",
      "vocoder.int8.onnx",
      "voice.bin",
    ],
  },
  kitten("mini", {
    page: "KittenML/kitten-tts-mini-0.8",
    parameters: "80M",
    precision: "Mixed",
    repo: "csukuangfj2/kitten-mini-en-v0_8",
    commit: "5e67e1579d5119f606e95632a4852b6af936e765",
    model: "model.onnx",
  }),
  kitten("micro", {
    page: "KittenML/kitten-tts-micro-0.8",
    parameters: "40M",
    precision: "Mixed",
    repo: "csukuangfj2/kitten-micro-en-v0_8",
    commit: "7131b31e5fbe7da21e32f84899d1d273a1477e15",
    model: "model.onnx",
  }),
  kitten("nano", {
    page: "KittenML/kitten-tts-nano-0.8-fp32",
    parameters: "15M",
    precision: "32-bit",
    repo: "csukuangfj2/kitten-nano-en-v0_8-fp32",
    commit: "eb4fe4f70801b2eb1c3f45be046ccd553c7575e7",
    model: "model.fp32.onnx",
  }),
  {
    id: "pocket-tts",
    kind: "voice",
    name: "Pocket TTS",
    author: "Kyutai",
    released: "2026-01-13",
    licence: "CC-BY-4.0",
    restricted: true,
    page: "kyutai/pocket-tts",
    parameters: "100M",
    precision: "8-bit",
    languages: ["en-us"],
    // Two runs differ by 203 cents and up to 0.25 s in length.
    // Speaks the voices made in My Voices (D034).
    voice: { family: "pocket", file: "", variesEachTake: true, recordedLanguages: ["en-us"] },
    repo: "csukuangfj2/sherpa-onnx-pocket-tts-int8-2026-01-26",
    commit: "4145e1e8ec6c81dc73a28641c6ab031ab57ea5b3",
    recommendedMemory: 4 * GIB,
    files: [
      "LICENSE",
      "decoder.int8.onnx",
      "encoder.onnx",
      "lm_flow.int8.onnx",
      "lm_main.int8.onnx",
      "text_conditioner.onnx",
      "token_scores.json",
      "vocab.json",
    ],
  },
  {
    id: "zonos3-mini",
    kind: "voice",
    name: "ZONOS3-Mini",
    author: "Zyphra",
    released: "2026-11-11",
    ...APACHE,
    // Speech stays on the processor, which is fast enough and leaves the graphics card to music.
    runsOn: "processor",
    // 103 s of speech took 26 s on the test PC's processor.
    processorSeconds: 0.25,
    page: "Zyphra/ZONOS3-Mini",
    parameters: "800M",
    precision: "4-bit",
    // Indian languages are listed once a native listener has checked each (D061).
    languages: ["en-gb", "en-us"],
    // Speaks the voices made in My Voices too, in the languages the Phase 21 spike checked; Hindi
    // waits for a native listener.
    voice: {
      family: "zonos3",
      file: "gguf/backbone-ptq.gguf",
      recordedLanguages: ["en-gb", "en-us", "es", "fr", "de"],
    },
    repo: "Zyphra/ZONOS3-Mini",
    commit: "2921b8821772b0bd10a04456863d21abf9d2f283",
    recommendedMemory: 4 * GIB,
    files: [
      "gguf/backbone-ptq.gguf",
      "gguf/zac-keep2.gguf",
      "gguf/spk-encoder.gguf",
      ...ZONOS3_VOICES.map((name) => `gguf/voices/English/${name}.embedding.npy`),
    ],
  },
  {
    id: "qwen3-tts",
    kind: "voice",
    name: "Qwen3-TTS 1.7B",
    author: "Qwen",
    released: "2026-01-22",
    ...APACHE,
    // Faster than real time on a graphics card; about twice real time on the test PC's processor.
    runsOn: "either",
    processorSeconds: 2.1,
    page: "Qwen/Qwen3-TTS-12Hz-1.7B-CustomVoice",
    parameters: "1.7B",
    precision: "8-bit",
    languages: ["en-us", "zh", "ja", "ko"],
    repo: "audio-cpp/audio.cpp-gguf",
    commit: "260c7cdefe0c7508190235869deae079782dd5e4",
    recommendedMemory: 8 * GIB,
    files: ["Qwen3-TTS-12Hz-1.7B-CustomVoice-GGUF/qwen3-tts-12hz-1.7b-customvoice-q8_0.gguf"],
    voice: {
      family: "qwen3_tts",
      file: "Qwen3-TTS-12Hz-1.7B-CustomVoice-GGUF/qwen3-tts-12hz-1.7b-customvoice-q8_0.gguf",
      variesEachTake: true,
      graphicsMemory: 3 * GIB,
      speed: false,
      // Warm and Soft sounded like Calm in the spike, so they are not offered.
      delivery: { choices: ["natural", "excited", "calm", "serious"], intensity: false, instruction: true },
    },
  },
  {
    id: "indextts2",
    kind: "voice",
    name: "IndexTTS2",
    author: "bilibili",
    released: "2025-09-08",
    licence: "bilibili Model Use License",
    restricted: true,
    // About 4.5 s per second of speech on a 6 GB card, and 20 s on the processor.
    runsOn: "graphics",
    processorSeconds: 20,
    page: "IndexTeam/IndexTTS-2",
    parameters: "1.5B",
    precision: "8-bit",
    languages: ["en-us", "zh"],
    repo: "audio-cpp/audio.cpp-gguf",
    commit: "260c7cdefe0c7508190235869deae079782dd5e4",
    recommendedMemory: 8 * GIB,
    files: ["IndexTTS2-GGUF/index-tts2-q8_0.gguf"],
    conditions: {
      licence: "bilibili Model Use License",
      version: "740dcaff396282ffb241903d150ac011cd4b1ede",
      url: "https://huggingface.co/IndexTeam/IndexTTS-2/blob/740dcaff396282ffb241903d150ac011cd4b1ede/LICENSE.txt",
    },
    voice: {
      family: "index_tts2",
      file: "IndexTTS2-GGUF/index-tts2-q8_0.gguf",
      variesEachTake: true,
      graphicsMemory: 5.5 * GIB,
      speed: false,
      recordedLanguages: ["en-us", "zh"],
      // Warm and Soft sounded like Calm in the spike, so they are not offered.
      delivery: { choices: ["natural", "excited", "calm", "serious"], intensity: true, instruction: false },
    },
  },
  {
    // The listening check (Phase 19): Qwen3 ASR hears each take, and the forced aligner times
    // the words it heard. Both Apache-2.0; about 3 s of processor time per short sentence.
    id: "listening",
    kind: "tool",
    name: "Listening check",
    author: "Qwen",
    released: "2026-01-28",
    ...APACHE,
    page: "Qwen/Qwen3-ASR-0.6B",
    parameters: "0.6B + 0.6B",
    precision: "8-bit",
    languages: [],
    repo: "audio-cpp/audio.cpp-gguf",
    commit: "260c7cdefe0c7508190235869deae079782dd5e4",
    recommendedMemory: 4 * GIB,
    files: [
      "Qwen3-ASR-0.6B-GGUF/qwen3-asr-0.6b-q8_0.gguf",
      "Qwen3-ForcedAligner-0.6B-GGUF/qwen3-forced-aligner-0.6b-q8_0.gguf",
    ],
    listening: {
      family: "qwen3_asr",
      file: "Qwen3-ASR-0.6B-GGUF/qwen3-asr-0.6b-q8_0.gguf",
      aligner: "Qwen3-ForcedAligner-0.6B-GGUF/qwen3-forced-aligner-0.6b-q8_0.gguf",
    },
  },
  {
    // Design a voice (Phase 21): Qwen3-TTS VoiceDesign speaks a line in a voice described in words.
    // In the spike it followed four descriptions, read every line right, and took about 7 s a line
    // on the test PC's graphics card.
    id: "voice-design",
    kind: "tool",
    name: "Voice design",
    author: "Qwen",
    released: "2026-01-21",
    ...APACHE,
    runsOn: "either",
    page: "Qwen/Qwen3-TTS-12Hz-1.7B-VoiceDesign",
    parameters: "1.7B",
    precision: "8-bit",
    languages: ["en-us", "zh", "ja", "ko", "de", "fr", "ru", "pt", "es", "it"],
    repo: "audio-cpp/audio.cpp-gguf",
    commit: "260c7cdefe0c7508190235869deae079782dd5e4",
    recommendedMemory: 8 * GIB,
    files: ["Qwen3-TTS-12Hz-1.7B-VoiceDesign-GGUF/qwen3-tts-12hz-1.7b-voicedesign-q8_0.gguf"],
    design: {
      family: "qwen3_tts",
      file: "Qwen3-TTS-12Hz-1.7B-VoiceDesign-GGUF/qwen3-tts-12hz-1.7b-voicedesign-q8_0.gguf",
      graphicsMemory: 3.5 * GIB,
    },
  },
  {
    // Clean up (Phase 21): Inworld Voice Isolator takes noise and room echo out of a recording made
    // for My Voices. It beat MossFormer2 SE in the spike and runs on the processor.
    id: "voice-cleanup",
    kind: "tool",
    name: "Voice clean-up",
    author: "Inworld",
    released: "2026-11-14",
    ...APACHE,
    page: "inworld/voice-isolator",
    parameters: "64M",
    precision: "32-bit",
    languages: [],
    repo: "Etherll/voice-isolator-GGUF",
    commit: "76a44d3262a3f248f02d34142857af0cec9c91ce",
    recommendedMemory: 2 * GIB,
    files: ["voice-isolator-offline-f32.gguf"],
    cleanup: { family: "voice_isolator", file: "voice-isolator-offline-f32.gguf" },
  },
  {
    // Natural conversation (Phase 22): VibeVoice speaks a whole dialogue of up to four speakers in
    // one pass, from one sample per speaker. In the spike it read 46 s of a two-person podcast with
    // 2% word errors in 270 s on the test PC's processor; it did not fit the 6 GB card. Microsoft
    // describes the release as for research, so its terms are shown before download (D059).
    id: "conversation",
    kind: "tool",
    name: "Natural conversation",
    author: "Microsoft",
    released: "2025-08-25",
    licence: "MIT",
    restricted: true,
    runsOn: "either",
    processorSeconds: 6,
    page: "microsoft/VibeVoice-1.5B",
    parameters: "1.5B",
    precision: "8-bit",
    languages: ["en-us", "zh"],
    repo: "audio-cpp/audio.cpp-gguf",
    commit: "260c7cdefe0c7508190235869deae079782dd5e4",
    recommendedMemory: 8 * GIB,
    files: ["VibeVoice-1.5B-GGUF/vibevoice-1.5b-q8_0.gguf"],
    conditions: {
      licence: "VibeVoice model card",
      version: "c00898d257e6b46004e3e2866a47534085fb685a",
      url: "https://huggingface.co/microsoft/VibeVoice-1.5B/blob/c00898d257e6b46004e3e2866a47534085fb685a/README.md",
    },
    conversation: {
      family: "vibevoice",
      file: "VibeVoice-1.5B-GGUF/vibevoice-1.5b-q8_0.gguf",
      graphicsMemory: 7 * GIB,
      speakers: 4,
    },
  },
  aceStep({
    id: "music",
    name: "ACE-Step 1.5 Turbo",
    released: "2026-01-23",
    page: "ACE-Step/Ace-Step1.5",
    parameters: "2B",
    precision: "4-bit",
    recommendedMemory: 8 * GIB,
    lm: SMALL_LM,
    dit: "acestep-v15-turbo-Q4_K_M.gguf",
    // A 62 s track took 149 s on the test PC's processor.
    processorSeconds: 2.4,
    music: { steps: 8, guidance: false, graphicsMemory: 3.5 * GIB },
  }),
  aceStep({
    id: "ace-step-turbo-hq",
    name: "ACE-Step 1.5 Turbo HQ",
    released: "2026-01-23",
    page: "ACE-Step/Ace-Step1.5",
    parameters: "2B",
    precision: "8-bit",
    recommendedMemory: 12 * GIB,
    lm: MEDIUM_LM,
    dit: "acestep-v15-turbo-Q8_0.gguf",
    music: { steps: 8, guidance: false, graphicsMemory: 5.5 * GIB },
  }),
  aceStep({
    id: "ace-step-sft",
    name: "ACE-Step 1.5 SFT",
    released: "2026-01-23",
    page: "ACE-Step/acestep-v15-sft",
    parameters: "2B",
    precision: "4-bit",
    recommendedMemory: 8 * GIB,
    lm: SMALL_LM,
    dit: "acestep-v15-sft-Q4_K_M.gguf",
    music: { steps: 50, guidance: true, graphicsMemory: 3.5 * GIB },
  }),
  aceStep({
    id: "ace-step-xl",
    name: "ACE-Step 1.5 XL Turbo",
    released: "2026-04-02",
    page: "ACE-Step/acestep-v15-xl-turbo",
    parameters: "4B",
    precision: "4-bit",
    recommendedMemory: 12 * GIB,
    lm: MEDIUM_LM,
    dit: "acestep-v15-xl-turbo-Q4_K_M.gguf",
    music: { steps: 8, guidance: false, graphicsMemory: 5.5 * GIB },
  }),
  // Base ran on a 6 GB graphics card in testing.
  magenta("base", { parameters: "2.4B", recommendedMemory: 8 * GIB, music: { graphicsMemory: 5 * GIB } }),
  magenta("small", { parameters: "230M", recommendedMemory: 4 * GIB, music: { graphicsMemory: 2 * GIB } }),
  {
    id: "heartmula-3b",
    kind: "music",
    // The processor is a very slow fallback: about 20 minutes per minute of song on the test PC.
    runsOn: "graphics",
    processorSeconds: 20,
    name: "HeartMuLa 3B",
    author: "HeartMuLa",
    released: "2026-01-14",
    ...APACHE,
    page: "HeartMuLa/HeartMuLa-oss-3B",
    parameters: "3B",
    precision: "8-bit",
    languages: ["en", "zh", "ja", "ko", "es"],
    repo: "audio-cpp/audio.cpp-gguf",
    commit: "260c7cdefe0c7508190235869deae079782dd5e4",
    recommendedMemory: 16 * GIB,
    files: ["HeartMuLa-GGUF/heartmula-q8_0.gguf"],
    // A 6 GB graphics card ran out of memory, so smaller cards use the CPU.
    music: {
      runtime: "audioCpp",
      family: "heartmula",
      file: "HeartMuLa-GGUF/heartmula-q8_0.gguf",
      ...AUDIO_CPP_FIXED,
      instrumental: false,
      song: true,
      graphicsMemory: 10 * GIB,
    },
  },
];

async function fetchOk(url) {
  const response = await fetch(url);
  if (!response.ok) throw new Error(`${response.status} ${url}`);
  return response;
}

async function listTree({ repo, commit }) {
  const entries = [];
  let url = `${HOST}/api/models/${repo}/tree/${commit}?recursive=true`;
  while (url) {
    const response = await fetchOk(url);
    entries.push(...(await response.json()));
    url = response.headers.get("link")?.match(/<([^>]+)>;\s*rel="next"/)?.[1];
  }
  return new Map(entries.map((entry) => [entry.path, entry]));
}

async function describeFile(base, entry) {
  if (entry.lfs) return { path: entry.path, size: entry.lfs.size, sha256: entry.lfs.oid };
  const data = Buffer.from(await (await fetchOk(base + entry.path)).arrayBuffer());
  return { path: entry.path, size: data.length, sha256: createHash("sha256").update(data).digest("hex") };
}

const packs = [];
for (const { repo, commit, page, files: paths, ...info } of PACKS) {
  const base = `${HOST}/${repo}/resolve/${commit}/`;
  const tree = await listTree({ repo, commit });
  const files = [];
  for (const path of paths) {
    const entry = tree.get(path);
    if (!entry) throw new Error(`Missing ${path} in ${repo}`);
    files.push(await describeFile(base, entry));
  }
  // Where a model runs: "processor", "either" (graphics card or processor) or "graphics" (recommended).
  const runsOn = info.runsOn ?? "processor";
  packs.push({ ...info, runsOn, processorSeconds: info.processorSeconds ?? null, pageUrl: `${HOST}/${page}`, sources: [base], files });
}

writeFileSync(new URL("../src-tauri/models.json", import.meta.url), `${JSON.stringify({ packs }, null, 2)}\n`);
