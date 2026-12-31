//! Runs against a real engine and voice pack when both are available:
//! VOXMELODY_TEST_ENGINE and VOXMELODY_TEST_VOICE, and for ZONOS3-Mini
//! VOXMELODY_TEST_AUDIO_ENGINE and VOXMELODY_TEST_ZONOS3.

use super::*;

fn plan() -> crate::load::Plan {
  crate::load::plan(crate::load::LoadSetting::Balanced, crate::load::Computer::now())
}

fn setup() -> Option<(VoiceEngine, PathBuf, tempfile::TempDir)> {
  let engine = std::env::var_os("VOXMELODY_TEST_ENGINE")?;
  let pack = std::env::var_os("VOXMELODY_TEST_VOICE")?;
  Some((VoiceEngine::new(engine.into(), PathBuf::new()), pack.into(), tempfile::tempdir().ok()?))
}

fn request<'a>(text: &'a str, output: &'a Path) -> Request<'a> {
  Request {
    family: "kokoro",
    model: "model.onnx",
    text,
    language: "en-us",
    speaker: 3,
    speed: 1.0,
    pause: 1.0,
    threads: 0,
    steps: 0,
    reference: None,
    embedding: None,
    expression: None,
    graphics_memory: 0,
    cpu_only: false,
    output,
  }
}

#[tokio::test]
async fn missing_engine_is_an_error() {
  let dir = tempfile::tempdir().unwrap();
  let engine = VoiceEngine::new(dir.path().join("nope.exe"), dir.path().join("nope.exe"));
  let output = dir.path().join("a.wav");
  let pack = dir.path().to_path_buf();
  let result = engine.speak(async { Ok(pack) }, &request("hi", &output), plan(), |_| {}).await;
  assert_eq!(result.unwrap_err(), VoiceError::Engine);
}

#[tokio::test]
async fn speaks_recovers_and_suspends() {
  let Some((engine, pack, dir)) = setup() else { return };
  let output = dir.path().join("é.wav");
  let speech = engine.speak(async { Ok(pack.clone()) }, &request("Hello there.", &output), plan(), |_| {}).await.unwrap();
  assert!(speech.duration_ms > 400 && !speech.peaks.is_empty() && output.exists());

  let empty = engine.speak(async { Ok(pack.clone()) }, &request("...", &output), plan(), |_| {}).await;
  assert_eq!(empty.unwrap_err(), VoiceError::NoSpeech);

  // A crash fails one request; the next starts a fresh process.
  engine.slot.lock().await.process.as_mut().unwrap().child.kill().await.unwrap();
  let again = engine.speak(async { Ok(pack.clone()) }, &request("Still here.", &output), plan(), |_| {}).await;
  assert!(again.is_ok());

  let suspended = engine.suspend().await;
  assert!(suspended.0.process.is_none());
}

#[tokio::test]
async fn cancels_running_and_queued_requests() {
  let Some((engine, pack, dir)) = setup() else { return };
  let long = "The river moved slowly past the old town. ".repeat(60);
  let (first, second) = (dir.path().join("a.wav"), dir.path().join("b.wav"));
  let (first_request, second_request) = (request(&long, &first), request("Queued.", &second));
  let started = std::time::Instant::now();
  let (running, queued, ()) = tokio::join!(
    engine.speak(async { Ok(pack.clone()) }, &first_request, plan(), |_| {}),
    engine.speak(async { Ok(pack.clone()) }, &second_request, plan(), |_| {}),
    async {
      tokio::time::sleep(Duration::from_secs(4)).await;
      engine.cancel();
    }
  );
  assert_eq!(running.unwrap_err(), VoiceError::Cancelled);
  assert_eq!(queued.unwrap_err(), VoiceError::Cancelled);
  assert!(started.elapsed() < Duration::from_secs(6));
  assert!(!first.exists() && !second.exists());
  assert!(engine.speak(async { Ok(pack.clone()) }, &request("After.", &second), plan(), |_| {}).await.is_ok());
}

#[tokio::test]
async fn releases_only_an_idle_engine() {
  let dir = tempfile::tempdir().unwrap();
  let engine = VoiceEngine::new(dir.path().join("nope.exe"), dir.path().join("nope.exe"));
  assert!(!engine.release_idle().await);
  let busy = engine.slot.lock().await;
  assert!(!engine.release_idle().await);
  drop(busy);
}

#[test]
fn keeps_the_natural_pace_at_normal_speed() {
  assert_eq!(speaking_rate(1.0), 0.0);
  assert!(speaking_rate(1.5) > speaking_rate(0.5));
}

#[tokio::test]
async fn speaks_with_zonos3() {
  let (Some(engine), Some(pack)) = (std::env::var_os("VOXMELODY_TEST_AUDIO_ENGINE"), std::env::var_os("VOXMELODY_TEST_ZONOS3"))
  else {
    return;
  };
  let engine = VoiceEngine::new(PathBuf::new(), engine.into());
  let (dir, pack) = (tempfile::tempdir().unwrap(), PathBuf::from(pack));
  let output = dir.path().join("é.wav");
  let voice = crate::voice::voices::preset("zonos3", 0).unwrap();
  let request = Request {
    family: "zonos3",
    model: "gguf/backbone-ptq.gguf",
    embedding: Some(&voice),
    ..request("Chapter one. The morning train arrived beside the river.", &output)
  };
  let speech = engine.speak(async { Ok(pack.clone()) }, &request, plan(), |_| {}).await.unwrap();
  assert!(speech.duration_ms > 2000 && !speech.peaks.is_empty() && output.exists());
  assert!(!output.with_extension("raw").exists());
}

/// Set VOXMELODY_TEST_AUDIO_ENGINE and VOXMELODY_TEST_EXPRESSIVE (a folder with the Qwen3-TTS
/// CustomVoice package) to run Qwen3-TTS with and without a delivery through one engine process.
#[tokio::test]
async fn speaks_with_qwen3_and_a_delivery() {
  let (Some(engine), Some(pack)) =
    (std::env::var_os("VOXMELODY_TEST_AUDIO_ENGINE"), std::env::var_os("VOXMELODY_TEST_EXPRESSIVE"))
  else {
    return;
  };
  let engine = VoiceEngine::new(PathBuf::new(), engine.into());
  let (dir, pack) = (tempfile::tempdir().unwrap(), PathBuf::from(pack));
  let excited = super::super::engine::Expression { instruct: Some("Very excited and happy.".into()), ..Default::default() };
  let mut seconds = Vec::new();
  for (index, expression) in [None, Some(&excited)].into_iter().enumerate() {
    let output = dir.path().join(format!("{index}.wav"));
    let request = Request {
      family: "qwen3_tts",
      model: "Qwen3-TTS-12Hz-1.7B-CustomVoice-GGUF/qwen3-tts-12hz-1.7b-customvoice-q8_0.gguf",
      embedding: Some("Ryan"),
      expression,
      graphics_memory: 3 << 30,
      ..request("We won the final game.", &output)
    };
    let started = std::time::Instant::now();
    let speech = engine.speak(async { Ok(pack.clone()) }, &request, plan(), |_| {}).await.unwrap();
    seconds.push(started.elapsed().as_secs_f32());
    assert!(speech.duration_ms > 1000 && output.exists());
  }
  // The second sentence reuses the loaded model.
  assert!(seconds[1] < seconds[0], "{seconds:?}");
}

/// Set VOXMELODY_TEST_AUDIO_ENGINE, and VOXMELODY_TEST_PHONON or VOXMELODY_TEST_MING (folders laid out
/// as the packs), to speak in two voices of each model, and in a recording with Ming.
#[tokio::test]
async fn speaks_with_phonon_and_ming() {
  let Some(engine) = std::env::var_os("VOXMELODY_TEST_AUDIO_ENGINE") else { return };
  let engine = VoiceEngine::new(PathBuf::new(), engine.into());
  let dir = tempfile::tempdir().unwrap();
  for (variable, id) in [("VOXMELODY_TEST_PHONON", "phonon-31m"), ("VOXMELODY_TEST_MING", "ming3-tts")] {
    let Some(pack) = std::env::var_os(variable).map(PathBuf::from) else { continue };
    let voice = crate::models::manifest::find(id).unwrap().voice.as_ref().unwrap();
    let mut spoken = Vec::new();
    for speaker in [0, 2] {
      let output = dir.path().join(format!("{id}-{speaker}.wav"));
      let preset = crate::voice::voices::preset(&voice.family, speaker);
      let request = Request {
        family: &voice.family,
        model: &voice.file,
        embedding: preset.as_deref(),
        graphics_memory: voice.graphics_memory,
        ..request("The meeting is on November 25th, 2026, at 7:45 AM.", &output)
      };
      let speech = engine.speak(async { Ok(pack.clone()) }, &request, plan(), |_| {}).await.unwrap();
      assert!((3000..12_000).contains(&speech.duration_ms), "{id}: {}", speech.duration_ms);
      spoken.push(output);
    }
    // The second voice is a different one, though the model stayed loaded.
    assert_ne!(speech_bytes(&spoken[0]), speech_bytes(&spoken[1]), "{id}");
    if !voice.recorded_languages.is_empty() {
      let output = dir.path().join("recorded.wav");
      let request = Request {
        family: &voice.family,
        model: &voice.file,
        language: "de",
        reference: Some(&spoken[0]),
        graphics_memory: voice.graphics_memory,
        ..request("Guten Morgen, der Zug nach Berlin fährt gleich ab.", &output)
      };
      let speech = engine.speak(async { Ok(pack.clone()) }, &request, plan(), |_| {}).await.unwrap();
      assert!(speech.duration_ms > 1500, "{id}: {}", speech.duration_ms);
    }
  }
}

fn speech_bytes(path: &Path) -> Vec<u8> {
  std::fs::read(path).unwrap()
}
