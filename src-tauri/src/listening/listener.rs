//! Hears takes in the background, one at a time, only while no render is waiting or running, in a
//! low-priority audio engine that is closed as soon as the work runs out.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::process::{Child, ChildStdin, ChildStdout};
use tokio::sync::Notify;

use super::{HeardWord, PACK, VERSION};
use crate::audio::wav;
use crate::clones::store::Clones;
use crate::jobs::queue::Queue;
use crate::load::Priority;
use crate::models::manager::ModelManager;
use crate::models::manifest::{self, ListeningModel, PackKind};
use crate::projects::store::{Project, Projects};
use crate::voice::voices;

const CHANGED_EVENT: &str = "projects://changed";
/// How often a busy queue is looked at again.
const WAIT_FOR_QUEUE: Duration = Duration::from_secs(3);
/// After a render, the queue stays idle this long before the check loads its model again, so
/// editing one sentence after another never loads and unloads it each time.
const QUIET_AFTER_RENDER: Duration = Duration::from_secs(20);
/// Languages Qwen3 ASR hears, by code, with the names it takes.
const LANGUAGES: [(&str, &str); 30] = [
  ("zh", "Chinese"),
  ("en", "English"),
  ("yue", "Cantonese"),
  ("ar", "Arabic"),
  ("de", "German"),
  ("fr", "French"),
  ("es", "Spanish"),
  ("pt", "Portuguese"),
  ("id", "Indonesian"),
  ("it", "Italian"),
  ("ko", "Korean"),
  ("ru", "Russian"),
  ("th", "Thai"),
  ("vi", "Vietnamese"),
  ("ja", "Japanese"),
  ("tr", "Turkish"),
  ("hi", "Hindi"),
  ("ms", "Malay"),
  ("nl", "Dutch"),
  ("sv", "Swedish"),
  ("da", "Danish"),
  ("fi", "Finnish"),
  ("pl", "Polish"),
  ("cs", "Czech"),
  ("fil", "Filipino"),
  ("fa", "Persian"),
  ("el", "Greek"),
  ("ro", "Romanian"),
  ("hu", "Hungarian"),
  ("mk", "Macedonian"),
];
/// Languages the forced aligner times words in; the rest are heard but timed by sentence only.
const TIMED: [&str; 11] = ["zh", "en", "yue", "fr", "de", "it", "ja", "ko", "pt", "ru", "es"];

fn base(language: &str) -> String {
  language.split(['-', '_']).next().unwrap_or_default().to_lowercase()
}

/// The name the listening model takes for a voice's language, such as "en-gb", if it hears it.
pub fn heard_as(language: &str) -> Option<&'static str> {
  let base = base(language);
  LANGUAGES.iter().find(|(code, _)| *code == base).map(|(_, name)| *name)
}

/// Whether words in this language are timed.
fn timed(language: &str) -> bool {
  TIMED.contains(&base(language).as_str())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ListenRequest<'a> {
  op: &'static str,
  family: &'a str,
  file: &'a str,
  aligner: &'a str,
  language: &'a str,
  timed: bool,
  models: &'a Path,
  audio: &'a Path,
  rate: u32,
  threads: u32,
}

#[derive(Deserialize)]
#[serde(tag = "event", rename_all = "camelCase")]
enum Event {
  Done { heard: String, words: Vec<HeardWord> },
  Error { code: String },
  #[serde(other)]
  Other,
}

pub struct Process {
  child: Child,
  stdin: ChildStdin,
  stdout: Lines<BufReader<ChildStdout>>,
}

/// Projects waiting to be heard, in the order they changed.
#[derive(Default)]
pub struct Listener {
  pending: Mutex<VecDeque<String>>,
  wake: Notify,
  /// The engine while there is work; held by `suspend` so the model files can move.
  process: tokio::sync::Mutex<Option<Process>>,
}

impl Listener {
  /// Hears the project's new takes when the computer is free. Does nothing without the model.
  pub fn schedule(&self, project: &str) {
    let mut pending = self.pending.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if !pending.iter().any(|id| id == project) {
      pending.push_back(project.to_string());
    }
    drop(pending);
    self.wake.notify_one();
  }

  /// Stops the engine and keeps it stopped until the guard is dropped, so the model can be removed or moved.
  pub async fn suspend(&self) -> tokio::sync::MutexGuard<'_, Option<Process>> {
    let mut process = self.process.lock().await;
    stop(&mut process).await;
    process
  }

  /// The words heard in mono `samples` and when, for cutting a conversation into its sentences.
  /// `work` holds the engine's input file. Fails when the listening model is not installed.
  pub async fn time(&self, app: &AppHandle, work: &Path, samples: &[f32], rate: u32, language: &str) -> Result<Vec<HeardWord>, String> {
    let (dir, pack) = app.state::<ModelManager>().installed(PACK, PackKind::Tool).await.ok_or("notInstalled")?;
    let model = pack.listening.as_ref().ok_or("notInstalled")?;
    let raw = work.join("conversation.listen");
    let bytes: Vec<u8> = samples.iter().flat_map(|sample| sample.to_le_bytes()).collect();
    tokio::fs::write(&raw, bytes).await.map_err(|_| "output")?;
    let request = ListenRequest {
      op: "listen",
      family: &model.family,
      file: &model.file,
      aligner: &model.aligner,
      language: heard_as(language).unwrap_or_default(),
      timed: timed(language),
      models: &dir,
      audio: &raw,
      rate,
      threads: 0,
    };
    let mut process = self.process.lock().await;
    let result = ask(&mut process, &request).await;
    if result.is_err() {
      stop(&mut process).await;
    }
    drop(process);
    let _ = tokio::fs::remove_file(&raw).await;
    result.map(|(_, words)| words)
  }

  fn next(&self) -> Option<String> {
    self.pending.lock().unwrap_or_else(std::sync::PoisonError::into_inner).pop_front()
  }
}

/// The language a sentence's voice speaks, where it is known.
pub fn language(app: &AppHandle, model: &str, voice: &str) -> Option<String> {
  let pack = manifest::find(model)?;
  if voices::is_recorded(pack, voice) {
    return app.state::<Clones>().find(voice).ok().map(|clone| clone.voice(pack).language);
  }
  voices::find(pack, voice).map(|voice| voice.language)
}

/// The next take to hear in a project: the one a sentence plays, not yet heard by this version.
fn unheard(app: &AppHandle, project: &Project) -> Option<(String, String, String)> {
  project.sentences.iter().find_map(|sentence| {
    let key = sentence.take.as_ref()?;
    let take = project.takes.get(key)?;
    if take.silent || take.heard.as_ref().is_some_and(|heard| heard.version == VERSION) {
      return None;
    }
    let settings = project.settings_of(sentence);
    let language = language(app, &settings.model, &settings.voice)?;
    heard_as(&language).map(|_| (key.clone(), take.text.clone(), language))
  })
}

async fn stop(process: &mut Option<Process>) {
  if let Some(mut done) = process.take() {
    let _ = done.child.kill().await;
  }
}

/// Rendering always comes first: the check stops while anything renders, then waits for a quiet spell.
async fn wait_for_quiet(app: &AppHandle, listener: &Listener) {
  let mut quiet_since: Option<Instant> = None;
  let mut interrupted = false;
  loop {
    if app.state::<Queue>().is_busy() {
      stop(&mut *listener.process.lock().await).await;
      interrupted = true;
      quiet_since = None;
    } else if !interrupted || quiet_since.get_or_insert_with(Instant::now).elapsed() >= QUIET_AFTER_RENDER {
      return;
    }
    tokio::time::sleep(WAIT_FOR_QUEUE).await;
  }
}

/// Runs for the life of the app.
pub async fn run(app: AppHandle) {
  let listener = app.state::<Listener>();
  loop {
    let Some(id) = listener.next() else {
      // Nothing left: the engine's memory goes back to the computer.
      stop(&mut *listener.process.lock().await).await;
      listener.wake.notified().await;
      continue;
    };
    let Some((dir, pack)) = app.state::<ModelManager>().installed(PACK, PackKind::Tool).await else { continue };
    let Some(model) = pack.listening.as_ref() else { continue };
    loop {
      wait_for_quiet(&app, &listener).await;
      let projects = app.state::<Projects>();
      let Ok(project) = projects.load(&id) else { break };
      let Some((key, text, language)) = unheard(&app, &project) else { break };
      let mut process = listener.process.lock().await;
      let result = hear(&app, &mut process, &dir, model, &language, &id, &key, &text).await;
      let heard = match result {
        Ok(heard) => heard,
        Err(error) => {
          log::warn!("take {key} of project {id} not heard: {error}");
          stop(&mut process).await;
          // An empty result is stored, so a take the model cannot hear is not tried forever.
          super::Heard { version: VERSION, ..Default::default() }
        }
      };
      drop(process);
      let flagged = heard.is_flagged();
      let stored = projects.change(&id, |project| {
        if let Some(take) = project.takes.get_mut(&key) {
          take.heard = Some(heard);
        }
      });
      if stored.is_err() {
        break;
      }
      let _ = app.emit(CHANGED_EVENT, &id);
      if flagged {
        super::commands::retry(&app, &id, &key);
      }
    }
  }
}

#[allow(clippy::too_many_arguments)]
async fn hear(
  app: &AppHandle,
  process: &mut Option<Process>,
  dir: &Path,
  model: &ListeningModel,
  language: &str,
  project: &str,
  key: &str,
  text: &str,
) -> Result<super::Heard, String> {
  let path = app.state::<Projects>().take_path(project, key).map_err(|_| "take")?;
  let raw: PathBuf = path.with_extension("listen");
  let (source, target) = (path.clone(), raw.clone());
  let (samples, rate) = tauri::async_runtime::spawn_blocking(move || -> Result<(Vec<f32>, u32), String> {
    let audio = wav::read(&source).map_err(|_| "take")?;
    // Takes are read as stereo; both sides are the same.
    let mono: Vec<f32> = audio.samples.iter().step_by(2).copied().collect();
    let bytes: Vec<u8> = mono.iter().flat_map(|sample| sample.to_le_bytes()).collect();
    std::fs::write(&target, bytes).map_err(|_| "output")?;
    Ok((mono, audio.rate))
  })
  .await
  .map_err(|_| "engine")??;
  let request = ListenRequest {
    op: "listen",
    family: &model.family,
    file: &model.file,
    aligner: &model.aligner,
    language: heard_as(language).unwrap_or_default(),
    timed: timed(language),
    models: dir,
    audio: &raw,
    rate,
    threads: 0,
  };
  let result = ask(process, &request).await;
  let _ = tokio::fs::remove_file(&raw).await;
  let (heard, words) = result?;
  Ok(super::judge(text, &heard, &words, &samples, rate))
}

async fn ask(process: &mut Option<Process>, request: &ListenRequest<'_>) -> Result<(String, Vec<HeardWord>), String> {
  let alive = match process.as_mut() {
    Some(running) => running.child.try_wait().map_err(|error| error.to_string())?.is_none(),
    None => false,
  };
  if !alive {
    let program = crate::engine::path_in("audio", "voxmelody-audio").map_err(|error| error.to_string())?;
    let mut child = crate::engine::command(&program, Priority::Low).spawn().map_err(|error| error.to_string())?;
    let stdin = child.stdin.take().ok_or("stdin")?;
    let stdout = child.stdout.take().ok_or("stdout")?;
    *process = Some(Process { child, stdin, stdout: BufReader::new(stdout).lines() });
  }
  let running = process.as_mut().ok_or("engine")?;
  let mut line = serde_json::to_vec(request).map_err(|error| error.to_string())?;
  line.push(b'\n');
  running.stdin.write_all(&line).await.map_err(|error| error.to_string())?;
  running.stdin.flush().await.map_err(|error| error.to_string())?;
  loop {
    let Some(line) = running.stdout.next_line().await.map_err(|error| error.to_string())? else {
      return Err("engine stopped".into());
    };
    match serde_json::from_str(&line) {
      Ok(Event::Done { heard, words }) => return Ok((heard, words)),
      Ok(Event::Error { code }) => return Err(code),
      Ok(Event::Other) | Err(_) => {}
    }
  }
}
