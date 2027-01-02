# Third-party software and models

VoxMelody is licensed under GPL-3.0; see `LICENSE`. Source: https://github.com/akhil272/voxmelody

## Included in the app

| Component | Licence | Source |
| --- | --- | --- |
| sherpa-onnx 1.13.8 | Apache-2.0 | https://github.com/k2-fsa/sherpa-onnx/tree/v1.13.8 |
| eSpeak NG | GPL-3.0-or-later | https://github.com/csukuangfj/espeak-ng/tree/ed530aa113046142eb5115cf2fc9157854d0ffe1 |
| piper-phonemize | MIT | https://github.com/csukuangfj/piper-phonemize/tree/f3ff95afc03640bc1399e113e83361192a2fafb4 |
| ONNX Runtime | MIT | https://github.com/microsoft/onnxruntime |
| acestep.cpp | MIT | https://github.com/ServeurpersoCom/acestep.cpp/tree/973517be024ff8b6bbd50e0adc9e308ab2ed71b3 |
| ggml | MIT | https://github.com/ServeurpersoCom/ggml/tree/ef4555b7aede4467a5de803b103615e0a5f30dd8 |
| yyjson | MIT | https://github.com/ibireme/yyjson |
| audio.cpp 0.9.6 | Apache-2.0 | https://github.com/0xShug0/audio.cpp/tree/04a37f2e80ff2dbcdd84cc67848a970bd02a73e0 |
| ggml, as bundled with audio.cpp | MIT | https://github.com/0xShug0/audio.cpp/tree/04a37f2e80ff2dbcdd84cc67848a970bd02a73e0/external/ggml |
| ZONOS3 runtime, ported into audio.cpp | MIT | https://github.com/Zyphra/ZONOS3-Mini |
| SentencePiece | Apache-2.0 | https://github.com/0xShug0/audio.cpp/tree/04a37f2e80ff2dbcdd84cc67848a970bd02a73e0/external/sentencepiece |
| cJSON | MIT | https://github.com/0xShug0/audio.cpp/tree/04a37f2e80ff2dbcdd84cc67848a970bd02a73e0/external/cJSON |
| libyaml | MIT | https://github.com/0xShug0/audio.cpp/tree/04a37f2e80ff2dbcdd84cc67848a970bd02a73e0/external/libyaml |
| LZ4 | BSD-2-Clause | https://github.com/0xShug0/audio.cpp/tree/04a37f2e80ff2dbcdd84cc67848a970bd02a73e0/external/lz4 |
| utf8proc | MIT | https://github.com/0xShug0/audio.cpp/tree/04a37f2e80ff2dbcdd84cc67848a970bd02a73e0/external/utf8proc |
| llama.cpp tokenizer code, as bundled with audio.cpp | MIT | https://github.com/0xShug0/audio.cpp/tree/04a37f2e80ff2dbcdd84cc67848a970bd02a73e0/external/llama_tokenizer |
| whisper.cpp 1.9.6 | MIT | https://github.com/ggml-org/whisper.cpp/tree/96ec4d9823e9d0211944172da35f9f29134af990 |
| ggml, as bundled with whisper.cpp | MIT | https://github.com/ggml-org/whisper.cpp/tree/96ec4d9823e9d0211944172da35f9f29134af990/ggml |
| tinyasr | Apache-2.0 | https://github.com/dkaraush/tinyasr/tree/17d480f8b9fba8cce6e46d91e4c66a339df0e00a |
| flate2, miniz_oxide, crc32fast, serde, serde_json | MIT or Apache-2.0 | https://github.com/rust-lang/flate2-rs, https://github.com/Frommi/miniz_oxide, https://github.com/srijs/rust-crc32fast, https://github.com/serde-rs/serde, https://github.com/serde-rs/json |
| simd-adler32 | MIT | https://github.com/mcountryman/simd-adler32 |
| zlib-rs | Zlib | https://github.com/trifectatechfoundation/zlib-rs |
| Symphonia 0.6.1 (reads audio and video files), unchanged | MPL-2.0 | https://github.com/pdeljanov/Symphonia |
| opus-decoder 0.1.1, based on libopus | MIT or Apache-2.0 (libopus BSD-3-Clause) | https://github.com/TadeuszWolfGang/Rusopus, https://gitlab.xiph.org/xiph/opus |
| Microsoft OpenMP runtime (`vcomp140.dll`, Windows) | Microsoft Visual C++ redistributable | https://learn.microsoft.com/cpp/windows/redistributing-visual-cpp-files |
| Tauri | MIT or Apache-2.0 | https://github.com/tauri-apps/tauri |
| Tauri tray icon support (tray-icon, muda) | MIT or Apache-2.0 | https://github.com/tauri-apps/tray-icon, https://github.com/tauri-apps/muda |
| Tauri notification plugin (notify-rust, tauri-winrt-notification, mac-notification-sys) | MIT or Apache-2.0 | https://github.com/tauri-apps/plugins-workspace/tree/v2/plugins/notification |
| http-range (Tauri asset protocol, streams recordings from disk) | MIT | https://github.com/bancek/rust-http-range |
| Svelte | MIT | https://github.com/sveltejs/svelte |
| shadcn-svelte, Bits UI | MIT | https://github.com/huntabyte/shadcn-svelte |
| LAME 4.0 (MP3 encoder), through mp3lame-sys and mp3lame-encoder | LGPL-2.0-or-later (bindings LGPL-3.0) | https://lame.sourceforge.io, https://github.com/DoumanAsh/mp3lame-sys, https://github.com/DoumanAsh/mp3lame-encoder |
| flacenc (FLAC encoder) | Apache-2.0 | https://github.com/yotarok/flacenc-rs |
| Lucide | ISC | https://github.com/lucide-icons/lucide |
| Manrope, Sora | OFL-1.1 | https://github.com/sharanda/manrope, https://github.com/sora-xor/sora-font |
| Simple Icons (X and LinkedIn marks) | CC0-1.0 | https://github.com/simple-icons/simple-icons |

The voice engine (`voxmelody-voice`) statically links sherpa-onnx with eSpeak NG. Its complete source is in `engines/voice` and at the links above.

The audio engine (`voxmelody-audio`) is built from `engines/audio` and the audio.cpp source above, without eSpeak NG.

The transcription engines are built from `engines/transcribe` (`voxmelody-transcribe`, with the tinyasr source in `vendor`) and `engines/whisper` (`voxmelody-whisper`) and the sources above.

## Downloaded by the user

| Model | Licence | Source |
| --- | --- | --- |
| Kokoro-82M | Apache-2.0 | https://huggingface.co/hexgrad/Kokoro-82M |
| eSpeak NG language data | GPL-3.0-or-later | https://github.com/espeak-ng/espeak-ng |
| Qwen3-Embedding-0.6B | Apache-2.0 | https://huggingface.co/Qwen/Qwen3-Embedding-0.6B |
| ACE-Step 1.5 | MIT | https://huggingface.co/ACE-Step/Ace-Step1.5 |
| Kitten TTS 0.8 (Nano, Micro, Mini) | Apache-2.0 | https://huggingface.co/KittenML/kitten-tts-mini-0.8 |
| Pocket TTS, by Kyutai, converted to ONNX | CC-BY-4.0, with prohibited uses | https://huggingface.co/kyutai/pocket-tts, https://huggingface.co/csukuangfj2/sherpa-onnx-pocket-tts-int8-2026-01-26 |
| Qwen3-TTS 1.7B CustomVoice, by Qwen, as GGUF by audio.cpp | Apache-2.0 | https://huggingface.co/Qwen/Qwen3-TTS-12Hz-1.7B-CustomVoice/tree/0c0e3051f131929182e2c023b9537f8b1c68adfe, https://huggingface.co/audio-cpp/audio.cpp-gguf/tree/260c7cdefe0c7508190235869deae079782dd5e4 |
| IndexTTS2, by bilibili, as GGUF by audio.cpp | bilibili Model Use License (conditions apply: accepted in the app before download, licence installed with the model) | https://huggingface.co/IndexTeam/IndexTTS-2/tree/740dcaff396282ffb241903d150ac011cd4b1ede, https://huggingface.co/audio-cpp/audio.cpp-gguf/tree/260c7cdefe0c7508190235869deae079782dd5e4 |
| Qwen3-ASR 0.6B, by Qwen, as GGUF by audio.cpp (listening check) | Apache-2.0 | https://huggingface.co/Qwen/Qwen3-ASR-0.6B/tree/5eb144179a02acc5e5ba31e748d22b0cf3e303b0, https://huggingface.co/audio-cpp/audio.cpp-gguf/tree/260c7cdefe0c7508190235869deae079782dd5e4 |
| Qwen3-ForcedAligner 0.6B, by Qwen, as GGUF by audio.cpp (listening check) | Apache-2.0 | https://huggingface.co/Qwen/Qwen3-ForcedAligner-0.6B/tree/c7cbfc2048c462b0d63a45797104fc9db3ad62b7, https://huggingface.co/audio-cpp/audio.cpp-gguf/tree/260c7cdefe0c7508190235869deae079782dd5e4 |
| ZONOS3-Mini and its preset voices, by Zyphra | Apache-2.0 | https://huggingface.co/Zyphra/ZONOS3-Mini/tree/2921b8821772b0bd10a04456863d21abf9d2f283 |
| Phonon 31M English and its voices, by Gradium, as GGUF by Gradium; built on Kyutai's Pocket TTS and Mimi | Apache-2.0 | https://huggingface.co/gradium/phonon-31m-en/tree/a924866d9e6e2ad91fc3c797d3ef28587f021026, https://huggingface.co/gradium/phonon-31m-en-audiocpp/tree/55e1eabdb970e2bc5e8e5578f80798f0487ea5fa, https://huggingface.co/gradium/phonon-voices/tree/6eb682034a8b7ddf8b0cc14664975b93f1bcb403 |
| Ming 3.0 TTS 0.5B, by inclusionAI, as GGUF by audio.cpp | MIT | https://huggingface.co/inclusionAI/Ming-3.0-tts-0.5B/tree/ffd36ab5764c39c7e5565dfed66a3aeeced58ab9, https://huggingface.co/audio-cpp/Ming-3.0-TTS-0.5B-GGUF/tree/2eb8d37c7f10672e69c8aa33091baa04c461b66c |
| Qwen3-TTS 1.7B VoiceDesign, by Qwen, as GGUF by audio.cpp (voice design) | Apache-2.0 | https://huggingface.co/Qwen/Qwen3-TTS-12Hz-1.7B-VoiceDesign/tree/5ecdb67327fd37bb2e042aab12ff7391903235d3, https://huggingface.co/audio-cpp/audio.cpp-gguf/tree/260c7cdefe0c7508190235869deae079782dd5e4 |
| Inworld Voice Isolator v1, by Inworld AI, as GGUF by Etherll (voice clean-up); trained on Inworld's own data, VocalSet (CC BY 4.0), IndicVoices-R (CC BY 4.0) and VCTK (ODC-By 1.0) | Apache-2.0 | https://huggingface.co/inworld/voice-isolator/tree/9b0285b3fe8403aa8e2f1dbb2165a80a4294c970, https://huggingface.co/Etherll/voice-isolator-GGUF/tree/76a44d3262a3f248f02d34142857af0cec9c91ce |
| Supertonic 3 | OpenRAIL-M, with use restrictions | https://huggingface.co/Supertone/supertonic-3/blob/main/LICENSE |
| ACE-Step 1.5 SFT and XL Turbo | MIT | https://huggingface.co/ACE-Step |
| Magenta RealTime 2 (Base and Small), by Google DeepMind, converted to GGUF by audio.cpp | CC-BY-4.0 | https://huggingface.co/google/magenta-realtime-2, https://huggingface.co/audio-cpp/Magenta-RealTime-2-GGUF |
| HeartMuLa-oss-3B and HeartCodec-oss, converted to GGUF by audio.cpp | Apache-2.0 | https://huggingface.co/HeartMuLa/HeartMuLa-oss-3B, https://huggingface.co/HeartMuLa/HeartCodec-oss-20260123, https://huggingface.co/audio-cpp/audio.cpp-gguf/tree/main/HeartMuLa-GGUF |
| TinyASR language packs, language detector and paragraph model, by Telegram Messenger | Apache-2.0 (licence installed with the model) | https://huggingface.co/TelegramMessenger/TinyASR/tree/c9188f4fb1fc75333a4e3141d91e841c4d7965c9 |
| Whisper Large v3 Turbo, by OpenAI, converted to ggml by whisper.cpp | MIT | https://huggingface.co/openai/whisper-large-v3-turbo, https://huggingface.co/ggerganov/whisper.cpp/tree/5359861c739e955e79d9a303bcbc70fb988958b1 |
| Whisper Small, by OpenAI, converted to ggml by whisper.cpp | Apache-2.0 | https://huggingface.co/openai/whisper-small, https://huggingface.co/ggerganov/whisper.cpp/tree/5359861c739e955e79d9a303bcbc70fb988958b1 |
| Silero VAD 6.2 (finds speech; included with TinyASR and Whisper), by Silero Team | MIT | https://github.com/snakers4/silero-vad, https://huggingface.co/ggml-org/whisper-vad/tree/9ffd54a1e1ee413ddf265af9913beaf518d1639b |
