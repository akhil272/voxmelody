//! Runs against a real engine and music pack when both are available:
//! VOXMELODY_TEST_MUSIC_ENGINE and VOXMELODY_TEST_MUSIC for ACE-Step,
//! VOXMELODY_TEST_AUDIO_ENGINE and VOXMELODY_TEST_MAGENTA for Magenta RealTime 2 Small.

use super::*;

fn plan() -> crate::load::Plan {
  crate::load::plan(crate::load::LoadSetting::Balanced, crate::load::Computer::now())
}

const MAGENTA: &str = "magenta-rt2-small";

fn setup() -> Option<(MusicEngine, PathBuf, tempfile::TempDir)> {
  let engine = std::env::var_os("VOXMELODY_TEST_MUSIC_ENGINE")?;
  let pack = std::env::var_os("VOXMELODY_TEST_MUSIC")?;
  Some((MusicEngine::new(engine.into(), PathBuf::new()), pack.into(), tempfile::tempdir().ok()?))
}

fn setup_audio() -> Option<(MusicEngine, PathBuf, tempfile::TempDir)> {
  let engine = std::env::var_os("VOXMELODY_TEST_AUDIO_ENGINE")?;
  let pack = std::env::var_os("VOXMELODY_TEST_MAGENTA")?;
  Some((MusicEngine::new(PathBuf::new(), engine.into()), pack.into(), tempfile::tempdir().ok()?))
}

fn model(id: &str) -> &'static MusicModel {
  crate::models::manifest::find(id).unwrap().music.as_ref().unwrap()
}

fn request(output: &Path) -> Request<'_> {
  Request {
    prompt: "Calm acoustic guitar",
    seconds: 10,
    bpm: 90,
    key: "G major",
    song: None,
    options: Options::default(),
    model: model("music"),
    output,
  }
}

#[tokio::test]
async fn missing_engine_is_an_error() {
  let dir = tempfile::tempdir().unwrap();
  let engine = MusicEngine::new(dir.path().join("nope.exe"), dir.path().join("nope.exe"));
  let pack = dir.path().to_path_buf();
  for id in ["music", MAGENTA] {
    let output = dir.path().join("a.wav");
    let result = engine.compose(async { Ok(pack.clone()) }, &Request { model: model(id), ..request(&output) }, plan(), |_| {}).await;
    assert_eq!(result.unwrap_err(), MusicError::Engine, "{id}");
  }
  assert_eq!(engine.graphics().await, None);
}

#[tokio::test]
async fn composes_background_music_with_audio_cpp() {
  let Some((engine, pack, dir)) = setup_audio() else { return };
  for cpu_only in [false, true] {
    let output = dir.path().join("é.wav");
    let options = Options { cpu_only, ..Default::default() };
    let request = Request { options, model: model(MAGENTA), ..request(&output) };
    let progress = std::sync::Mutex::new(Vec::new());
    let track = engine.compose(async { Ok(pack.clone()) }, &request, plan(), |value| progress.lock().unwrap().push(value)).await.unwrap();
    assert_eq!(track.duration_ms, 10_000);
    assert_eq!(std::fs::metadata(&output).unwrap().len(), 44 + 10 * 48_000 * 4);
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    // Progress moves forward while the track is made.
    let progress = progress.into_inner().unwrap();
    assert!(progress.len() > 2 && progress.windows(2).all(|pair| pair[0] <= pair[1]), "{progress:?}");
  }
}

#[tokio::test]
async fn composes_on_every_device() {
  let Some((engine, pack, dir)) = setup() else { return };
  for cpu_only in [false, true] {
    let output = dir.path().join("é.wav");
    let options = Options { cpu_only, ..Default::default() };
    let track = engine.compose(async { Ok(pack.clone()) }, &Request { options, ..request(&output) }, plan(), |_| {}).await.unwrap();
    assert_eq!(track.duration_ms, 10_000);
    // Exactly ten seconds of 16-bit stereo, and no leftover files.
    assert_eq!(std::fs::metadata(&output).unwrap().len(), 44 + 10 * 48_000 * 4);
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
  }
}

#[tokio::test]
async fn sings() {
  let Some((engine, pack, dir)) = setup() else { return };
  let output = dir.path().join("é.wav");
  let song = Some(Song { lyrics: "[Verse]\nMorning light is on the water\nLittle boats are coming home", language: "en" });
  let request = Request { seconds: 30, song, ..request(&output) };
  let track = engine.compose(async { Ok(pack.clone()) }, &request, plan(), |_| {}).await.unwrap();
  assert!((10_000..=38_000).contains(&track.duration_ms), "{}", track.duration_ms);
  assert_eq!(std::fs::metadata(&output).unwrap().len() / (48 * 4), track.duration_ms);
}

#[tokio::test]
async fn reports_missing_models() {
  let Some((engine, _, dir)) = setup() else { return };
  let (output, empty) = (dir.path().join("a.wav"), dir.path().to_path_buf());
  let result = engine.compose(async { Ok(empty) }, &request(&output), plan(), |_| {}).await;
  assert_eq!(result.unwrap_err(), MusicError::Model);
}

#[tokio::test]
async fn cancels_running_and_queued_requests() {
  let Some((engine, pack, dir)) = setup() else { return };
  let (first, second) = (dir.path().join("a.wav"), dir.path().join("b.wav"));
  let (first_request, second_request) = (request(&first), request(&second));
  let started = std::time::Instant::now();
  let (running, queued, ()) = tokio::join!(
    engine.compose(async { Ok(pack.clone()) }, &first_request, plan(), |_| {}),
    engine.compose(async { Ok(pack.clone()) }, &second_request, plan(), |_| {}),
    async {
      tokio::time::sleep(std::time::Duration::from_secs(3)).await;
      engine.cancel();
    }
  );
  assert_eq!(running.unwrap_err(), MusicError::Cancelled);
  assert_eq!(queued.unwrap_err(), MusicError::Cancelled);
  assert!(started.elapsed().as_secs() < 5);
  let _suspended = engine.suspend().await;
  assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
}
