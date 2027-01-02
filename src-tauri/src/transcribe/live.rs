//! Recording from the microphone, with the text written while someone speaks.
//! The page sends the sound; it goes into the transcript's recording, which the engine reads as it grows.

use std::fs::File;
use std::io::Write;
use std::sync::{Arc, Mutex as StdMutex};
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::Mutex;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio::task::JoinHandle;

use super::commands::{changed, installed};
use super::decode::RATE;
use super::engine::{Command, Event, Installed, LanguagePack, Process, TranscribeEngine};
use super::error::TranscribeError;
use super::store::{Settings, SourceKind, Transcript, Transcripts};
use super::text::{self, Word};
use crate::audio::wav;

const LIVE_EVENT: &str = "transcribe://live";
/// The engine is told about new sound this often.
const STEP_BYTES: usize = RATE as usize * 2 / 4;
/// How long the last words may take before the recording is closed without them.
const LAST_WORDS: Duration = Duration::from_secs(8);

/// What was just heard. `text` will not change any more; `partial` replaces the one before.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Heard {
  id: String,
  text: String,
  partial: String,
  /// The text so far is replaced: another language was heard.
  restart: bool,
}

enum Step {
  More,
  Finish,
}

struct Active {
  id: String,
  file: File,
  unsaid: usize,
  steps: Option<UnboundedSender<Step>>,
  writer: Option<JoinHandle<()>>,
  words: Arc<StdMutex<Vec<Word>>>,
}

#[derive(Default)]
pub struct Live {
  active: Mutex<Option<Active>>,
}

/// The installed language packs that can write live, and the language to start in.
async fn packs(app: &AppHandle, settings: &Settings) -> Option<(Vec<Installed<'static>>, Vec<LanguagePack>, String)> {
  let mut found = Vec::new();
  let mut packs = Vec::new();
  for (folder, pack) in installed(app, None).await {
    let Some(model) = pack.transcribe.as_ref().filter(|model| model.live) else { continue };
    let wanted = |code: &&String| settings.language.is_empty() || **code == settings.language;
    let languages: Vec<String> = pack.languages.iter().filter(wanted).cloned().collect();
    if !languages.is_empty() {
      packs.push(LanguagePack { model: folder.join(&model.file), languages });
      found.push(Installed { folder, model });
    }
  }
  // The last language someone spoke is the likeliest now.
  let recent = app.state::<Transcripts>().list().unwrap_or_default().into_iter().map(|transcript| transcript.language);
  let known = |code: &String| packs.iter().any(|pack| pack.languages.contains(code));
  let first = packs.first()?.languages.first()?.clone();
  let start = recent.into_iter().find(known).unwrap_or(first);
  Some((found, packs, start))
}

impl Live {
  /// Starts recording. Without a model that writes live, only the sound is kept.
  pub async fn start(&self, app: &AppHandle, settings: Settings) -> Result<Transcript, TranscribeError> {
    let mut active = self.active.lock().await;
    if active.is_some() {
      return Err(TranscribeError::Request);
    }
    let store = app.state::<Transcripts>();
    let transcript = store.create("", SourceKind::Microphone, None, settings.clone())?;
    let path = store.audio(&transcript.id)?;
    let mut file = File::create(&path)?;
    file.write_all(&wav::header(0, RATE, 1))?;
    let words = Arc::new(StdMutex::new(Vec::new()));
    let (mut steps, mut writer) = (None, None);
    if let Some((found, packs, language)) = packs(app, &settings).await {
      let plan = crate::load::current(app);
      let first = &found[0];
      let several = packs.iter().map(|pack| pack.languages.len()).sum::<usize>() > 1;
      let command = Command::Live {
        audio: &path,
        vad: first.path(&first.model.vad),
        language,
        packs,
        detector: first.optional(&first.model.detector).filter(|_| several),
        vocabulary: &settings.vocabulary,
        threads: plan.threads,
      };
      let started = async {
        let mut process = Process::start(app.state::<TranscribeEngine>().live_program(), plan.priority).await?;
        process.send(&command).await?;
        Ok::<_, TranscribeError>(process)
      };
      // The recording goes on without live text when the engine cannot start.
      if let Ok(process) = started.await {
        let (sender, receiver) = unbounded_channel();
        steps = Some(sender);
        writer = Some(tokio::spawn(write(app.clone(), transcript.id.clone(), process, receiver, words.clone())));
      }
    }
    *active = Some(Active { id: transcript.id.clone(), file, unsaid: 0, steps, writer, words });
    Ok(transcript)
  }

  /// The transcript being recorded now.
  pub async fn current(&self) -> Option<String> {
    self.active.lock().await.as_ref().map(|active| active.id.clone())
  }

  /// Adds sound: 16 kHz mono 16-bit samples.
  pub async fn push(&self, samples: &[u8]) -> Result<(), TranscribeError> {
    let mut active = self.active.lock().await;
    let active = active.as_mut().ok_or(TranscribeError::Request)?;
    active.file.write_all(samples)?;
    active.unsaid += samples.len();
    if active.unsaid >= STEP_BYTES {
      active.unsaid = 0;
      if let Some(steps) = &active.steps {
        let _ = steps.send(Step::More);
      }
    }
    Ok(())
  }

  /// Ends the recording and keeps what was written so far.
  pub async fn stop(&self, app: &AppHandle) -> Result<Transcript, TranscribeError> {
    let Active { id, file, steps, writer, words, .. } = self.active.lock().await.take().ok_or(TranscribeError::Request)?;
    drop(file);
    if let (Some(steps), Some(mut writer)) = (steps, writer) {
      let _ = steps.send(Step::Finish);
      if tokio::time::timeout(LAST_WORDS, &mut writer).await.is_err() {
        writer.abort();
      }
    }
    let store = app.state::<Transcripts>();
    let transcript = store.close_recording(&id)?;
    let words = std::mem::take(&mut *words.lock().unwrap_or_else(std::sync::PoisonError::into_inner));
    if words.is_empty() {
      return Ok(transcript);
    }
    let (transcript, ..) = store.change_lines(&id, |_, lines| {
      *lines = text::lines(words);
      Ok(())
    })?;
    changed(app, &transcript);
    Ok(transcript)
  }

  /// Closes the engine so its model files can be moved or deleted. The recording goes on.
  pub async fn release(&self) {
    let writer = self.active.lock().await.as_mut().and_then(|active| {
      active.steps = None;
      active.writer.take()
    });
    if let Some(writer) = writer {
      let _ = writer.await;
    }
  }
}

/// Passes the steps to the engine and its words to the page, until the recording ends.
async fn write(app: AppHandle, id: String, mut process: Process, mut steps: UnboundedReceiver<Step>, all: Arc<StdMutex<Vec<Word>>>) {
  let mut finishing = false;
  loop {
    let event = tokio::select! {
      event = process.next() => event,
      step = steps.recv(), if !finishing => {
        let sent = match step {
          Some(Step::More) => process.send(&Command::More).await,
          Some(Step::Finish) => {
            finishing = true;
            process.send(&Command::Finish).await
          }
          // Released: the models are needed elsewhere.
          None => break,
        };
        if sent.is_err() {
          break;
        }
        continue;
      }
    };
    let mut heard = Heard { id: id.clone(), ..Heard::default() };
    let mut kept = all.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    match event {
      Some(Event::Words { words }) if !words.is_empty() => {
        let spaced = !kept.is_empty() && !words[0].join;
        heard.text = format!("{}{}", if spaced { " " } else { "" }, text::join(&words));
        kept.extend(words);
      }
      Some(Event::Partial { words }) => {
        let spaced = !kept.is_empty() && words.first().is_some_and(|word| !word.join);
        heard.partial = format!("{}{}", if spaced { " " } else { "" }, text::join(&words));
      }
      Some(Event::Restart) => {
        kept.clear();
        heard.restart = true;
      }
      Some(Event::Done | Event::Error { .. }) | None => break,
      Some(_) => continue,
    }
    drop(kept);
    let _ = app.emit(LIVE_EVENT, heard);
  }
  process.stop().await;
}
