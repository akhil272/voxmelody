//! What an assistant can do. Voices from My Voices, cloned or designed, are left out on purpose,
//! so speech in a person's voice is only ever made by someone using the app.

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use tauri::{AppHandle, Manager};

use crate::jobs::Submission;
use crate::library::store::{Library, Recording};
use crate::mix::commands::MixRequest;
use crate::models::manager::{ModelManager, PackState};
use crate::models::manifest::{self, Pack, PackKind};
use crate::music::commands::MusicRequest;
use crate::music::song::LANGUAGES;
use crate::preferences;
use crate::takes::Take;
use crate::voice::commands::SpeechRequest;
use crate::voice::voices;

pub const SPEECH: &str = "generate_speech";
pub const MUSIC: &str = "generate_music";
pub const SONG: &str = "generate_song";
const MIX: &str = "create_mix";
const VOICES: &str = "list_voices";
const RECORDINGS: &str = "list_recordings";
const MAX_RECORDINGS: usize = 50;

pub fn definitions() -> Vec<Value> {
  let tool = |name: &str, description: &str, properties: Value, required: &[&str]| {
    // Lists only read; the rest add a recording to the library. Nothing leaves the computer.
    let reads = name == VOICES || name == RECORDINGS;
    json!({
      "name": name,
      "description": description,
      "inputSchema": { "type": "object", "properties": properties, "required": required, "additionalProperties": false },
      "annotations": { "readOnlyHint": reads, "destructiveHint": false, "idempotentHint": reads, "openWorldHint": false }
    })
  };
  vec![
    tool(
      VOICES,
      "Lists the voices that are ready to use. Filter by language or model to keep the list short.",
      json!({
        "language": { "type": "string", "description": "Only this language, such as en, en-us or fr" },
        "model": { "type": "string", "description": "Only this model's voices" }
      }),
      &[],
    ),
    tool(
      SPEECH,
      "Turns text into speech and saves it to the library as a WAV file.",
      json!({
        "text": { "type": "string", "maxLength": 10_000 },
        "voice": { "type": "string", "description": "A voice id from list_voices; omit for the default" },
        "model": { "type": "string", "description": "The model of that voice; omit to use the voice's own model" },
        "speed": { "type": "number", "minimum": 0.5, "maximum": 1.5, "default": 1 }
      }),
      &["text"],
    ),
    tool(
      MUSIC,
      "Creates an instrumental track and saves it to the library as a WAV file. This can take minutes.",
      json!({
        "prompt": { "type": "string", "maxLength": 500, "description": "Style, mood and instruments" },
        "seconds": { "type": "integer", "minimum": 10, "maximum": 240, "default": 30 },
        "bpm": { "type": "integer", "minimum": 30, "maximum": 300 },
        "key": { "type": "string", "description": "Such as C major or F# minor" }
      }),
      &["prompt"],
    ),
    tool(
      SONG,
      "Creates a song that sings the given lyrics and saves it to the library as a WAV file. This can take minutes.",
      json!({
        "prompt": { "type": "string", "maxLength": 500, "description": "Style, mood, instruments and kind of voice" },
        "lyrics": {
          "type": "string", "maxLength": 2500,
          "description": "Short lines, with section names such as [Verse], [Chorus] and [Bridge] on their own lines"
        },
        "language": { "type": "string", "enum": LANGUAGES, "description": "Omit for any other language" },
        "seconds": { "type": "integer", "minimum": 10, "maximum": 240, "description": "Omit to fit the lyrics" },
        "bpm": { "type": "integer", "minimum": 30, "maximum": 300 },
        "key": { "type": "string", "description": "Such as C major or F# minor" }
      }),
      &["prompt", "lyrics"],
    ),
    tool(
      MIX,
      "Combines a voice recording with a music recording and saves the mix as a WAV file.",
      json!({
        "voice": { "type": "integer", "description": "Recording id of kind voice" },
        "music": { "type": "integer", "description": "Recording id of kind music" },
        "volume": { "type": "number", "minimum": 0, "maximum": 1, "default": 0.5 },
        "intro": { "type": "number", "minimum": 0, "maximum": 10, "default": 2 },
        "outro": { "type": "number", "minimum": 1, "maximum": 10, "default": 3 },
        "duck": { "type": "boolean", "default": true, "description": "Lowers the music while the voice speaks" },
        "lift": {
          "type": "string", "enum": ["subtle", "balanced", "strong"], "default": "balanced",
          "description": "How much the music rises in pauses"
        },
        "fit": { "type": "boolean", "default": true, "description": "Repeats short music to the end" }
      }),
      &["voice", "music"],
    ),
    tool(RECORDINGS, "Lists the newest recordings in the library.", json!({}), &[]),
  ]
}

pub fn exists(name: &str) -> bool {
  [VOICES, SPEECH, MUSIC, SONG, MIX, RECORDINGS].contains(&name)
}

/// Explains an error code.
fn explain(code: impl Serialize) -> String {
  let code = serde_json::to_value(code).ok().and_then(|value| value.as_str().map(String::from)).unwrap_or_default();
  let reason = match code.as_str() {
    "notInstalled" => "Download a model in VoxMelody first.",
    "licence" => "Accept this model's licence conditions in VoxMelody first.",
    "noSpeech" => "The text has nothing to speak.",
    "tooLong" => "The text is too long.",
    "missing" => "The recording was not found, or is of another kind.",
    "request" => "Check the arguments: one of them is not supported.",
    "cancelled" => "Cancelled.",
    "output" | "diskFull" | "storage" => "The recording could not be saved.",
    _ => "Generation failed.",
  };
  format!("{reason} ({code})")
}

/// Fills in what the assistant left out. Only documented arguments count, and
/// their values are checked by the same commands the app uses. Returns the request for `T`.
fn arguments<T: DeserializeOwned>(tool: &str, mut defaults: Value, given: Value) -> Result<Value, String> {
  let documented = definitions().into_iter().find(|definition| definition["name"] == tool).unwrap_or_default();
  let is_documented = |name: &str| documented["inputSchema"]["properties"].get(name).is_some();
  if let (Some(values), Value::Object(given)) = (defaults.as_object_mut(), given) {
    values.extend(given.into_iter().filter(|(name, value)| is_documented(name) && !value.is_null()));
  }
  serde_json::from_value::<T>(defaults.clone()).map_err(|error| format!("Check the arguments: {error}"))?;
  Ok(defaults)
}

/// Runs through the same queue as the app's studios.
async fn render(app: &AppHandle, submission: Submission, request: Value) -> Result<Take, String> {
  crate::jobs::commands::render(app, submission, request).await.map_err(explain)
}

async fn installed(app: &AppHandle, kind: PackKind) -> Vec<&'static Pack> {
  let models = app.state::<ModelManager>();
  let mut packs = Vec::new();
  // Speech models need voices of their own: voices from My Voices are never offered here (D037).
  let usable = |pack: &&Pack| pack.kind == kind && (kind != PackKind::Voice || !voices::of(pack).is_empty());
  for pack in manifest::packs().iter().filter(usable) {
    if models.status(pack).await.state == PackState::Installed {
      packs.push(pack);
    }
  }
  packs
}

/// The model chosen in the app, or the first that is ready, among those that fit.
async fn preferred(app: &AppHandle, kind: PackKind, fits: impl Fn(&Pack) -> bool) -> Result<&'static Pack, String> {
  let packs: Vec<_> = installed(app, kind).await.into_iter().filter(|pack| fits(pack)).collect();
  let chosen = preferences::model(app, kind);
  let pack = packs.iter().find(|pack| pack.id == chosen).or(packs.first());
  pack.copied().ok_or_else(|| explain("notInstalled"))
}

fn saved(app: &AppHandle, take: Take) -> Result<Value, String> {
  let (path, title) = app.state::<Library>().open(take.id).map_err(explain)?;
  Ok(json!({ "id": take.id, "title": title, "durationMs": take.duration_ms, "path": path }))
}

/// Whether a voice speaks `asked`: "en" matches every English voice, "en-gb" only British ones.
fn speaks(voice: &str, asked: &str) -> bool {
  let (voice, asked) = (voice.to_lowercase(), asked.to_lowercase().replace('_', "-"));
  voice == asked || (!asked.contains('-') && voice.split('-').next() == Some(asked.as_str()))
}

async fn list_voices(app: &AppHandle, given: &Value) -> Vec<voices::Voice> {
  let (language, model) = (given["language"].as_str(), given["model"].as_str());
  let packs = installed(app, PackKind::Voice).await.into_iter().filter(|pack| model.is_none_or(|model| pack.id == model));
  let all = packs.flat_map(|pack| voices::of(pack));
  all.filter(|voice| language.is_none_or(|language| speaks(&voice.language, language))).collect()
}

async fn speech(app: &AppHandle, given: Value) -> Result<Value, String> {
  let asked = given["voice"].as_str().filter(|voice| !voice.is_empty());
  let model = match (given["model"].as_str().map(manifest::find), asked) {
    (Some(model), _) => model.filter(|model| !voices::of(model).is_empty()).ok_or_else(|| explain("request"))?,
    // A voice without its model: the app's chosen model if it has that voice, else the one that does.
    (None, Some(voice)) => preferred(app, PackKind::Voice, |pack| voices::find(pack, voice).is_some()).await?,
    (None, None) => preferred(app, PackKind::Voice, |_| true).await?,
  };
  let voice = voices::of(model).first().map(|voice| voice.id.clone()).unwrap_or_default();
  let defaults = json!({
    "text": "", "model": model.id, "voice": voice, "speed": 1, "preview": false, "pause": 1, "threads": 0, "steps": 0
  });
  let request = arguments::<SpeechRequest>(SPEECH, defaults, given)?;
  // Only the model's own voices: a voice from My Voices is refused like any unknown voice.
  if voices::find(model, request["voice"].as_str().unwrap_or_default()).is_none() {
    return Err(explain("request"));
  }
  saved(app, render(app, Submission::Speech, request).await?)
}

async fn music(app: &AppHandle, tool: &str, mut given: Value) -> Result<Value, String> {
  let mut seconds = 30;
  let mut song = Value::Null;
  if tool == SONG {
    seconds = 0;
    song = json!({ "lyrics": given["lyrics"].take(), "language": given["language"].as_str().unwrap_or_default() });
  }
  let is_song = tool == SONG;
  let fits = |pack: &Pack| pack.music.as_ref().is_some_and(|music| if is_song { music.song } else { music.instrumental });
  let model = preferred(app, PackKind::Music, fits).await?;
  let defaults = json!({
    "model": model.id, "prompt": "", "seconds": seconds, "song": song, "bpm": 0, "key": "",
    "options": { "seed": null, "steps": 0, "guidance": 0, "creativity": 0, "cpuOnly": false }
  });
  let request = arguments::<MusicRequest>(tool, defaults, given)?;
  saved(app, render(app, Submission::Music, request).await?)
}

async fn mix(app: &AppHandle, given: Value) -> Result<Value, String> {
  let defaults = json!({ "volume": 0.5, "intro": 2, "outro": 3, "duck": true, "lift": "balanced", "fit": true });
  let request = arguments::<MixRequest>(MIX, defaults, given)?;
  saved(app, render(app, Submission::Mix, request).await?)
}

fn recordings(app: &AppHandle) -> Result<Value, String> {
  let library = app.state::<Library>();
  let describe = |recording: Recording| {
    let path = library.open(recording.id).ok().map(|(path, _)| path);
    json!({
      "id": recording.id, "kind": recording.kind, "title": recording.title,
      "durationMs": recording.duration_ms, "path": path
    })
  };
  Ok(library.list().map_err(explain)?.into_iter().take(MAX_RECORDINGS).map(describe).collect())
}

pub async fn call(app: &AppHandle, name: &str, given: Value) -> Result<Value, String> {
  match name {
    VOICES => Ok(json!(list_voices(app, &given).await)),
    SPEECH => speech(app, given).await,
    MUSIC | SONG => music(app, name, given).await,
    MIX => mix(app, given).await,
    _ => recordings(app),
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn fills_in_defaults() {
    let defaults = || json!({ "volume": 0.5, "intro": 2, "outro": 3 });
    assert!(arguments::<MixRequest>(MIX, defaults(), json!({ "voice": 1, "music": 2, "volume": null })).is_ok());
    assert!(arguments::<MixRequest>(MIX, defaults(), json!({ "voice": 1 })).is_err());
    assert!(arguments::<MixRequest>(MIX, defaults(), json!({ "voice": "x", "music": 2 })).is_err());
  }

  #[test]
  fn ignores_undocumented_arguments() {
    let given = json!({ "text": "Hi", "preview": true, "reference": "x" });
    let defaults = json!({
      "text": "", "model": "m", "voice": "v", "speed": 1, "preview": false, "pause": 1, "threads": 0, "steps": 0
    });
    let request = arguments::<SpeechRequest>(SPEECH, defaults, given).unwrap();
    let request: SpeechRequest = serde_json::from_value(request).unwrap();
    assert!(!request.preview && request.text == "Hi");
  }

  #[test]
  fn matches_languages_by_family_or_region() {
    assert!(speaks("en-us", "en") && speaks("en-gb", "EN") && speaks("en-gb", "en_gb"));
    assert!(!speaks("en-gb", "en-us") && !speaks("fr", "en") && !speaks("en-us", "e"));
  }

  #[test]
  fn list_tools_are_marked_read_only() {
    for definition in definitions() {
      let reads = definition["annotations"]["readOnlyHint"].as_bool().unwrap();
      assert_eq!(reads, [VOICES, RECORDINGS].contains(&definition["name"].as_str().unwrap()));
      assert_eq!(definition["annotations"]["openWorldHint"], false);
    }
  }

  #[test]
  fn explains_codes() {
    assert_eq!(explain(crate::voice::error::VoiceError::NoSpeech), "The text has nothing to speak. (noSpeech)");
    assert_eq!(explain("engine"), "Generation failed. (engine)");
  }
}
