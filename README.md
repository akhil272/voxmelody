# VoxMelody

Generate voices. Create music. Transcribe audio. All on your device.

VoxMelody is a free desktop app that turns text into natural speech, descriptions into original music and songs, and recordings into text and subtitles. Everything runs on your computer: no account, no uploads, no subscription and no tracking.

## Features

- **Voice Studio**: natural speech in more than 30 languages, with adjustable speed and pauses.
- **My Voices**: create a voice from your own recording, with a recorded consent step. Recordings made with it are marked as cloned.
- **Music Studio**: instrumentals from a description, or songs from your own lyrics, from 10 seconds to 4 minutes.
- **Transcribe**: turn audio, video or your microphone into text in over 70 languages, edit it against the recording, and export text or subtitles (TXT, SRT, VTT).
- **Mix**: put a voice over music with automatic ducking, intro and outro, mastered to streaming loudness.
- **Library**: every recording is saved as a WAV file in a folder you choose, with tabs for voice, music and mixes.
- **Models**: download only the models you want, keep them on any drive, and see each model's licence first.
- **Claude Code and Codex connection**: generate speech, music and mixes from Claude Code or Codex, still on your computer.

## Download

| System | Download |
| --- | --- |
| Windows 10 and 11 (64-bit) | Installer (`.exe`) |
| macOS, Apple silicon (M series) | Disk image (`.dmg`) |

Download links are on [builtbyakhil.com](https://builtbyakhil.com). Models download inside the app the first time you need them.

## Privacy

VoxMelody only goes online when you download a model. Your scripts, lyrics, voices, recordings and transcripts never leave your computer. See the [privacy policy](PRIVACY.md).

## Develop

Requires Node 22, pnpm, Rust, and the [Tauri prerequisites](https://tauri.app/start/prerequisites/). The music, audio and Whisper engines also need CMake and Ninja; on Windows, use Visual Studio with the C++ workload and set `VULKAN_SDK`.

```sh
pnpm install
pnpm engines
pnpm tauri dev
```

Build the Windows installer with `pnpm tauri build --bundles nsis`.

## Support

VoxMelody is free. If it helped you create something, you can [buy me a coffee](https://buymeacoffee.com/builtbyakhil).

## Licence

GPL-3.0. Models keep their own licences; see [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).
