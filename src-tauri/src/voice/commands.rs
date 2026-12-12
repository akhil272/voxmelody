use serde::Deserialize;
use tauri::{AppHandle, Manager, State};

use super::engine::{Request, VoiceEngine};
use super::error::VoiceError;
use super::samples::{SampleKey, Samples};
use super::voices::{self, Voice};
use crate::clones::store::{Clones, Origin};
use crate::library::commands as library;
use crate::library::names;
use crate::library::store::Kind;
use crate::models::manager::ModelManager;
use crate::models::manifest::{self, Pack, PackKind};
use crate::takes::{Take, Takes};

pub const MAX_CHARACTERS: usize = 10_000;
const PREVIEW_CHARACTERS: usize = 160;
const SPEED: std::ops::RangeInclusive<f32> = 0.5..=1.5;
/// Below 1 shortens the gaps between sentences: within one render, and in a project by trimming
/// the silence each sentence ends with. Above 1 lengthens them.
const PAUSE: std::ops::RangeInclusive<f32> = 0.5..=5.0;
const MAX_THREADS: u32 = 64;
const MAX_STEPS: u32 = 32;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpeechRequest {
  pub text: String,
  pub model: String,
  pub voice: String,
  pub speed: f32,
  pub preview: bool,
  /// Length of the pauses between sentences, where 1 is normal.
  pub pause: f32,
  /// Zero lets the engine choose.
  pub threads: u32,
  /// Zero uses the model's own number.
  pub steps: u32,
  /// A voice sample: kept in the sample cache, never in the library.
  #[serde(default)]
  pub sample: bool,
}

/// Whether a voice's settings are in range, for a speech request or a project.
pub fn is_valid_voicing(model: &str, speed: f32, pause: f32, steps: u32) -> bool {
  let is_voice = manifest::find(model).is_some_and(|pack| pack.voice.is_some());
  is_voice && SPEED.contains(&speed) && PAUSE.contains(&pause) && steps <= MAX_STEPS
}

impl SpeechRequest {
  /// Previews and samples are short and played at once.
  pub fn is_preview(&self) -> bool {
    self.preview || self.sample
  }

  fn is_valid(&self) -> bool {
    SPEED.contains(&self.speed) && PAUSE.contains(&self.pause) && self.threads <= MAX_THREADS && self.steps <= MAX_STEPS
  }
}

pub fn setup(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
  let audio = crate::engine::path_in("audio", "voxmelody-audio")?;
  app.manage(VoiceEngine::new(crate::engine::path("voxmelody-voice")?, audio));
  app.manage(Samples::new(crate::models::commands::data_dir(app)?.join("cache").join("samples"))?);
  Ok(())
}

/// The opening of a script, cut at a sentence or word where possible.
fn preview_text(text: &str) -> &str {
  let text = text.trim();
  let Some((limit, _)) = text.char_indices().nth(PREVIEW_CHARACTERS) else { return text };
  let head = &text[..limit];
  let end = head
    .rfind(['.', '!', '?', '\n', '।'])
    .map(|index| index + head[index..].chars().next().map_or(1, char::len_utf8))
    .or_else(|| head.rfind(char::is_whitespace))
    .unwrap_or(limit);
  &head[..end]
}

#[tauri::command]
pub fn list_voices(clones: State<'_, Clones>) -> Vec<Voice> {
  let cloned = clones.list().unwrap_or_default();
  let of = |pack: &'static Pack| {
    let mut list = voices::of(pack);
    if voices::speaks_recordings(pack) {
      list.extend(cloned.iter().map(|clone| clone.voice(pack)));
    }
    list
  };
  manifest::packs().iter().flat_map(of).collect()
}

/// Speech in a model that uses the graphics card runs in the graphics lane, so it never shares
/// the card with music.
pub fn uses_graphics<'a>(app: &AppHandle, models: impl IntoIterator<Item = &'a str>) -> bool {
  let avoid = crate::preferences::read(app).avoid_graphics;
  !avoid
    && models.into_iter().any(|model| {
      manifest::find(model).and_then(|pack| pack.voice.as_ref()).is_some_and(|voice| voice.graphics_memory > 0)
    })
}

/// Refuses a request before it is queued.
pub fn check(request: &SpeechRequest) -> Result<(), VoiceError> {
  let model = manifest::find(&request.model).ok_or(VoiceError::Request)?;
  if !request.is_valid() || model.voice.is_none() {
    return Err(VoiceError::Request);
  }
  if request.text.chars().count() > MAX_CHARACTERS {
    return Err(VoiceError::TooLong);
  }
  Ok(())
}

/// The text that is spoken: the opening alone for a preview.
pub fn spoken(request: &SpeechRequest) -> &str {
  if request.is_preview() { preview_text(&request.text) } else { request.text.as_str() }
}

/// What the job is called in the activity list and the library.
pub fn title(request: &SpeechRequest) -> String {
  names::title(spoken(request)).unwrap_or_default()
}

/// The voice that speaks a text, as a request or a project sets it.
pub struct Voicing<'a> {
  pub model: &'a str,
  pub voice: &'a str,
  pub speed: f32,
  pub pause: f32,
  /// Zero lets the load setting decide.
  pub threads: u32,
  pub steps: u32,
  /// How it is said, for expressive voices.
  pub delivery: Option<&'a super::delivery::Delivery>,
}

/// Speaks `text` into `output`, with where its voice came from when it is one from My Voices.
pub async fn synthesize(
  app: &AppHandle,
  voicing: &Voicing<'_>,
  text: &str,
  output: &std::path::Path,
  report: impl Fn(f32),
) -> Result<(super::engine::Speech, Option<Origin>), VoiceError> {
  let (engine, models, clones) = (app.state::<VoiceEngine>(), app.state::<ModelManager>(), app.state::<Clones>());
  let model = manifest::find(voicing.model).ok_or(VoiceError::Request)?;
  // A model with conditions speaks only once they are accepted, also when installed before they were shown.
  if let Some(conditions) = &model.conditions
    && !crate::preferences::accepted(app, &model.id, &conditions.version)
  {
    return Err(VoiceError::Licence);
  }
  let (voice, reference, origin) = if voices::is_recorded(model, voicing.voice) {
    let clone = clones.find(voicing.voice).map_err(|_| VoiceError::Reference)?;
    (clone.voice(model), Some(clones.path(&clone)), Some(clone.origin))
  } else {
    (voices::find(model, voicing.voice).ok_or(VoiceError::Request)?, None, None)
  };
  let engine_model = model.voice.as_ref().ok_or(VoiceError::Request)?;
  let plan = crate::load::current(app);
  let locate = async {
    models.installed(&model.id, PackKind::Voice).await.map(|(dir, _)| dir).ok_or(VoiceError::NotInstalled)
  };
  // A preset's embedding file for ZONOS3, a built-in voice's name for Qwen3-TTS; a voice from My
  // Voices has its recording instead.
  let embedding = match engine_model.family.as_str() {
    _ if reference.is_some() => None,
    "qwen3_tts" => voices::built_in(voice.speaker),
    _ => voices::embedding(voice.speaker),
  };
  let expression = voicing.delivery.map(|delivery| delivery.expression(&engine_model.family));
  let request = Request {
    family: &engine_model.family,
    model: &engine_model.file,
    text,
    language: &voice.language,
    speaker: voice.speaker,
    speed: voicing.speed,
    pause: voicing.pause,
    // Advanced keeps its own choice; otherwise the load setting decides.
    threads: if voicing.threads == 0 { plan.threads } else { voicing.threads },
    steps: voicing.steps,
    reference: reference.as_deref(),
    embedding: embedding.as_deref(),
    expression: expression.as_ref(),
    graphics_memory: engine_model.graphics_memory,
    cpu_only: crate::preferences::read(app).avoid_graphics,
    output,
  };
  let speech = engine.speak(locate, &request, plan, report).await?;
  Ok((speech, origin))
}

/// Speaks a queued request; a finished recording goes to the library.
pub async fn render(app: &AppHandle, request: SpeechRequest, report: impl Fn(f32)) -> Result<Take, VoiceError> {
  check(&request)?;
  let takes = app.state::<Takes>();
  let model = manifest::find(&request.model).ok_or(VoiceError::Request)?;
  let preview = request.is_preview();
  let text = spoken(&request);
  let sample = request.sample.then(|| SampleKey {
    model: model.id.clone(),
    voice: request.voice.clone(),
    speed: request.speed,
    text: request.text.clone(),
  });
  let (id, output) = takes.reserve();
  let voicing = Voicing {
    model: &request.model,
    voice: &request.voice,
    speed: request.speed,
    pause: request.pause,
    threads: request.threads,
    steps: request.steps,
    delivery: None,
  };
  match synthesize(app, &voicing, text, &output, report).await {
    Ok((speech, _)) if preview => {
      // A sample that cannot be cached still plays; it is rendered again next time.
      if let Some(key) = &sample
        && let Err(error) = app.state::<Samples>().store(key, &output)
      {
        log::warn!("voice sample not cached: {error}");
      }
      takes.keep(id);
      Ok(Take { id, duration_ms: speech.duration_ms, peaks: speech.peaks })
    }
    Ok((speech, origin)) => {
      let finished = library::Finished {
        kind: Kind::Voice,
        title: text,
        source: output.clone(),
        duration_ms: speech.duration_ms,
        peaks: speech.peaks,
        cloned: origin == Some(Origin::Cloned),
        designed: origin == Some(Origin::Designed),
        model: Some(model.id.clone()),
        project: None,
      };
      library::keep(app, finished).await.map_err(|_| {
        takes.discard(id);
        VoiceError::Output
      })
    }
    Err(error) => {
      takes.discard(id);
      Err(error)
    }
  }
}

/// Queues speech and returns the job.
#[tauri::command]
pub fn speak(app: AppHandle, request: serde_json::Value) -> Result<u64, String> {
  crate::jobs::commands::submit(&app, crate::jobs::Submission::Speech, request)
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn previews_whole_sentences() {
    assert_eq!(preview_text("  Short one.  "), "Short one.");
    let text = format!("First sentence. {}", "word ".repeat(60));
    assert_eq!(preview_text(&text), "First sentence.");
    let words = "word ".repeat(60);
    assert!(preview_text(&words).ends_with("word"));
    let accents = "é".repeat(400);
    assert_eq!(preview_text(&accents).chars().count(), PREVIEW_CHARACTERS);
    let hindi = format!("नमस्ते। {}", "शब्द ".repeat(60));
    assert_eq!(preview_text(&hindi), "नमस्ते।");
  }
}
