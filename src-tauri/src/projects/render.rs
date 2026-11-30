use std::path::PathBuf;

use serde::Deserialize;
use tauri::{AppHandle, Manager};

use super::store::{CurrentRender, Project, Projects, TakeInfo, now_ms};
use crate::audio::{CHANNELS, resample, wav};
use crate::jobs::queue::Queue;
use crate::library::commands as library;
use crate::library::store::Kind;
use crate::takes::{Take, Takes};
use crate::voice::commands::{Voicing, synthesize};
use crate::voice::error::VoiceError;
use crate::voice::voices;

/// Added between sentences for each step of Pause above normal; each take keeps its own edges.
const SENTENCE_GAP: f32 = 0.3;
/// Between paragraphs at normal Pause. To be tuned by listening.
const PARAGRAPH_GAP: f32 = 0.5;
const WAVEFORM_BARS: usize = 160;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectRequest {
  pub project: String,
}

/// One sentence's audio, ready to join.
pub struct Part {
  /// Interleaved stereo, as `wav::read` gives it.
  pub samples: Vec<f32>,
  pub rate: u32,
  pub paragraph: bool,
}

/// Joins sentences with gaps scaled by Pause, at the highest rate among them. Returns mono.
pub fn join(parts: Vec<Part>, pause: f32) -> (Vec<f32>, u32) {
  let rate = parts.iter().map(|part| part.rate).max().unwrap_or(24_000);
  let silence = |seconds: f32| vec![0.0f32; crate::audio::frames(seconds, rate)];
  let mut joined = Vec::new();
  for (index, part) in parts.into_iter().enumerate() {
    if index > 0 {
      let gap = if part.paragraph { PARAGRAPH_GAP * pause } else { SENTENCE_GAP * (pause - 1.0).max(0.0) };
      joined.extend(silence(gap));
    }
    let stereo = resample::convert(part.samples, part.rate, rate);
    joined.extend(stereo.iter().step_by(CHANNELS));
  }
  (joined, rate)
}

/// The whole job: renders sentences that are out of date, then joins the Current render.
/// A cancelled job stops between sentences; finished takes are kept.
pub async fn render(
  app: &AppHandle,
  request: ProjectRequest,
  job: u64,
  report: impl Fn(f32),
) -> Result<Take, VoiceError> {
  let projects = app.state::<Projects>();
  let id = request.project;
  let load = || projects.load(&id).map_err(|_| VoiceError::Request);
  let total = load()?.out_of_date().len().max(1);
  let mut done = 0usize;
  loop {
    if app.state::<Queue>().is_cancelling(job) {
      return Err(VoiceError::Cancelled);
    }
    let project = load()?;
    let Some((index, key)) = project.out_of_date().into_iter().next() else { break };
    if !project.takes.contains_key(&key) {
      let sentence = project.sentences[index].text.clone();
      let progress = |value: f32| report(((done as f32 + value) / total as f32).min(1.0) * 0.95);
      let info = render_sentence(app, &project, &sentence, &key, progress).await?;
      projects.change(&id, |project| project.takes.insert(key.clone(), info)).map_err(|_| VoiceError::Output)?;
    }
    // Every sentence that now has this take plays it, including repeats of the same text.
    projects
      .change(&id, |project| {
        let keys = project.keys();
        for (sentence, current) in project.sentences.iter_mut().zip(keys) {
          if current == key && project.takes.contains_key(&key) {
            sentence.take = Some(key.clone());
          }
        }
      })
      .map_err(|_| VoiceError::Output)?;
    done += 1;
    report((done as f32 / total as f32).min(1.0) * 0.95);
  }
  let project = load()?;
  if project.sentences.is_empty() {
    return Err(VoiceError::NoSpeech);
  }
  publish(app, &project).await
}

async fn render_sentence(
  app: &AppHandle,
  project: &Project,
  text: &str,
  key: &str,
  report: impl Fn(f32),
) -> Result<TakeInfo, VoiceError> {
  let projects = app.state::<Projects>();
  let path = projects.take_path(&project.id, key).map_err(|_| VoiceError::Output)?;
  let partial = path.with_extension("part");
  let voice = &project.voice;
  let voicing =
    Voicing { model: &voice.model, voice: &voice.voice, speed: voice.speed, pause: 1.0, threads: 0, steps: voice.steps };
  match synthesize(app, &voicing, text, &partial, report).await {
    Ok((speech, _)) => {
      tokio::fs::rename(&partial, &path).await.map_err(|_| VoiceError::Output)?;
      Ok(TakeInfo { duration_ms: speech.duration_ms, created_ms: now_ms(), silent: false })
    }
    // A line with nothing to say, such as "* * *", adds no audio.
    Err(VoiceError::NoSpeech) => Ok(TakeInfo { duration_ms: 0, created_ms: now_ms(), silent: true }),
    Err(error) => {
      let _ = tokio::fs::remove_file(&partial).await;
      Err(error)
    }
  }
}

/// Joins the takes into the Current render and puts it in the Library, replacing the last one.
async fn publish(app: &AppHandle, project: &Project) -> Result<Take, VoiceError> {
  let projects = app.state::<Projects>();
  let current = project.current_render.as_ref().map(|current| current.library_id);
  let keys = project.render_keys();
  let sounding: Vec<(PathBuf, bool)> = project
    .sentences
    .iter()
    .filter_map(|sentence| {
      let key = sentence.take.as_ref()?;
      let silent = project.takes.get(key).is_none_or(|take| take.silent);
      (!silent).then(|| projects.take_path(&project.id, key).ok().map(|path| (path, sentence.paragraph)))?
    })
    .collect();
  if sounding.is_empty() {
    return Err(VoiceError::NoSpeech);
  }
  let (output_id, output) = app.state::<Takes>().reserve();
  let pause = project.voice.pause;
  let work = {
    let output = output.clone();
    move || -> Result<(u64, Vec<f32>), VoiceError> {
      let mut parts = Vec::new();
      // A paragraph mark on a silent sentence moves to the next one that sounds.
      for (path, paragraph) in sounding {
        let audio = wav::read(&path).map_err(|_| VoiceError::Output)?;
        parts.push(Part { samples: audio.samples, rate: audio.rate, paragraph });
      }
      let (mono, rate) = join(parts, pause);
      wav::write_mono(&output, &mono, rate).map_err(|_| VoiceError::Output)?;
      Ok((mono.len() as u64 * 1000 / u64::from(rate), wav::peaks(&mono, WAVEFORM_BARS)))
    }
  };
  let (duration_ms, peaks) = tauri::async_runtime::spawn_blocking(work).await.map_err(|_| VoiceError::Engine)??;
  let cloned = crate::models::manifest::find(&project.voice.model).is_some_and(|pack| voices::can_clone(pack));
  let finished = library::Finished {
    kind: Kind::Voice,
    title: &project.title,
    source: output,
    duration_ms,
    peaks,
    cloned,
    model: Some(project.voice.model.clone()),
    project: Some(project.id.clone()),
  };
  let take = library::keep_current(app, current, finished).await.map_err(|_| {
    app.state::<Takes>().discard(output_id);
    VoiceError::Output
  })?;
  let render = CurrentRender { library_id: take.id, keys, pause };
  projects.change(&project.id, |project| project.current_render = Some(render)).map_err(|_| VoiceError::Output)?;
  Ok(take)
}

#[cfg(test)]
mod tests {
  use super::*;

  fn part(seconds: f32, rate: u32, paragraph: bool) -> Part {
    let frames = crate::audio::frames(seconds, rate);
    Part { samples: vec![0.5; frames * CHANNELS], rate, paragraph }
  }

  #[test]
  fn joins_with_gaps_scaled_by_pause() {
    let rate = 24_000;
    let (joined, out) = join(vec![part(1.0, rate, true), part(1.0, rate, false), part(1.0, rate, true)], 1.0);
    assert_eq!(out, rate);
    // Sentences touch at normal pause; a paragraph adds half a second.
    assert_eq!(joined.len(), crate::audio::frames(3.5, rate));
    let (longer, _) = join(vec![part(1.0, rate, true), part(1.0, rate, false), part(1.0, rate, true)], 2.0);
    assert_eq!(longer.len(), crate::audio::frames(3.0 + 0.3 + 1.0, rate));
  }

  #[test]
  fn joins_takes_of_different_rates() {
    let (joined, rate) = join(vec![part(1.0, 24_000, true), part(1.0, 44_100, false)], 1.0);
    assert_eq!(rate, 44_100);
    let seconds = joined.len() as f32 / rate as f32;
    assert!((seconds - 2.0).abs() < 0.01, "{seconds}");
    assert!(join(Vec::new(), 1.0).0.is_empty());
  }
}
