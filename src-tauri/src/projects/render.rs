use std::path::PathBuf;

use serde::Deserialize;
use tauri::{AppHandle, Emitter, Manager};

use super::store::{CurrentRender, Project, Projects, Settings, Span, TakeInfo, now_ms};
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
/// Bars kept per sentence for the timeline.
const TAKE_BARS: usize = 48;
/// Quieter than this counts as silence when a pause after a sentence is shortened.
const SILENCE: f32 = 0.01;
/// Tells Voice Studio that a project's sentences or render changed.
pub const CHANGED_EVENT: &str = "projects://changed";

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectRequest {
  pub project: String,
  /// Started by an edit someone is waiting to hear, so it goes ahead of longer renders.
  #[serde(default)]
  pub interactive: bool,
}

/// One sentence's audio, ready to join.
pub struct Part {
  pub id: u64,
  /// Interleaved stereo, as `wav::read` gives it.
  pub samples: Vec<f32>,
  pub rate: u32,
  pub paragraph: bool,
  /// Seconds added after it; below zero trims its trailing silence.
  pub pause_after: f32,
}

/// Mono samples at the end of `samples` that are silent, up to `limit`.
fn trailing_silence(samples: &[f32], limit: usize) -> usize {
  samples.iter().rev().take(limit).take_while(|sample| sample.abs() < SILENCE).count()
}

/// Joins sentences with gaps scaled by Pause, at the highest rate among them.
/// Returns mono audio, its rate, and where each sentence sits.
pub fn join(parts: Vec<Part>, pause: f32) -> (Vec<f32>, u32, Vec<Span>) {
  let rate = parts.iter().map(|part| part.rate).max().unwrap_or(24_000);
  let frames = |seconds: f32| crate::audio::frames(seconds.max(0.0), rate);
  let ms = |length: usize| length as u64 * 1000 / u64::from(rate);
  let mut joined: Vec<f32> = Vec::new();
  let mut spans = Vec::new();
  let mut after = 0.0f32;
  for (index, part) in parts.into_iter().enumerate() {
    if index > 0 {
      let base = if part.paragraph { PARAGRAPH_GAP * pause } else { SENTENCE_GAP * (pause - 1.0).max(0.0) };
      let gap = base + after;
      if gap < 0.0 {
        // A shorter pause trims the silence the last sentence ends with, never its speech.
        let trim = trailing_silence(&joined, frames(-gap));
        joined.truncate(joined.len() - trim);
        if let Some(last) = spans.last_mut() {
          let last: &mut Span = last;
          last.end_ms = last.end_ms.min(ms(joined.len()));
        }
      } else {
        joined.resize(joined.len() + frames(gap), 0.0);
      }
    }
    let start = joined.len();
    let stereo = resample::convert(part.samples, part.rate, rate);
    joined.extend(stereo.iter().step_by(CHANNELS));
    spans.push(Span { id: part.id, start_ms: ms(start), end_ms: ms(joined.len()) });
    after = part.pause_after;
  }
  (joined, rate, spans)
}

/// Fewer bars, keeping the loudest of each group.
fn shrink(peaks: &[f32], count: usize) -> Vec<f32> {
  let size = peaks.len().div_ceil(count).max(1);
  peaks.chunks(size).map(|group| group.iter().fold(0.0f32, |peak, value| peak.max(*value))).collect()
}

fn changed(app: &AppHandle, id: &str) {
  let _ = app.emit(CHANGED_EVENT, id);
}

/// The whole job: renders sentences that are out of date, then joins the Current render.
/// A cancelled job stops between sentences; finished takes are kept. A sentence that fails keeps
/// its old audio and is marked, and the rest still render.
pub async fn render(
  app: &AppHandle,
  request: ProjectRequest,
  job: u64,
  report: impl Fn(f32),
) -> Result<Take, VoiceError> {
  let projects = app.state::<Projects>();
  let id = request.project;
  let load = || projects.load(&id).map_err(|_| VoiceError::Request);
  let total = load()?.to_render().len().max(1);
  let mut done = 0usize;
  let mut failure = None;
  loop {
    if app.state::<Queue>().is_cancelling(job) {
      return Err(VoiceError::Cancelled);
    }
    let project = load()?;
    let Some((index, key)) = project.to_render().into_iter().next() else { break };
    if !project.takes.contains_key(&key) {
      let sentence = project.sentences[index].clone();
      let settings = project.settings_for(&sentence.own);
      let progress = |value: f32| report(((done as f32 + value) / total as f32).min(1.0) * 0.95);
      match render_sentence(app, &project.id, &settings, &sentence.text, &key, progress).await {
        Ok(info) => {
          projects.change(&id, |project| project.takes.insert(key.clone(), info)).map_err(|_| VoiceError::Output)?;
        }
        Err(error @ (VoiceError::Cancelled | VoiceError::NotInstalled)) => return Err(error),
        Err(error) => {
          log::warn!("sentence {} not rendered: {error:?}", sentence.id);
          projects.change(&id, |project| project.mark_failed(sentence.id, &key)).map_err(|_| VoiceError::Output)?;
          failure = failure.or(Some(error));
        }
      }
    }
    projects.change(&id, |project| project.use_take(&key)).map_err(|_| VoiceError::Output)?;
    changed(app, &id);
    done += 1;
    report((done as f32 / total as f32).min(1.0) * 0.95);
  }
  let project = load()?;
  if project.sentences.is_empty() {
    return Err(VoiceError::NoSpeech);
  }
  let result = if project.render_out_of_date() || project.current_render.is_none() {
    publish(app, &project).await
  } else {
    current(app, &project).await
  };
  changed(app, &id);
  // Every sentence failed: say why instead of showing old audio as new.
  match (result, failure) {
    (Ok(_), Some(error)) if project.sentences.iter().all(|sentence| sentence.take.is_none()) => Err(error),
    (result, _) => result,
  }
}

async fn render_sentence(
  app: &AppHandle,
  project: &str,
  voice: &Settings,
  text: &str,
  key: &str,
  report: impl Fn(f32),
) -> Result<TakeInfo, VoiceError> {
  let projects = app.state::<Projects>();
  let path = projects.take_path(project, key).map_err(|_| VoiceError::Output)?;
  let partial = path.with_extension("part");
  let voicing =
    Voicing { model: &voice.model, voice: &voice.voice, speed: voice.speed, pause: 1.0, threads: 0, steps: voice.steps };
  match synthesize(app, &voicing, text, &partial, report).await {
    Ok((speech, _)) => {
      tokio::fs::rename(&partial, &path).await.map_err(|_| VoiceError::Output)?;
      let peaks = shrink(&speech.peaks, TAKE_BARS);
      Ok(TakeInfo { duration_ms: speech.duration_ms, created_ms: now_ms(), silent: false, peaks })
    }
    // A line with nothing to say, such as "* * *", adds no audio.
    Err(VoiceError::NoSpeech) => Ok(TakeInfo { duration_ms: 0, created_ms: now_ms(), silent: true, peaks: Vec::new() }),
    Err(error) => {
      let _ = tokio::fs::remove_file(&partial).await;
      Err(error)
    }
  }
}

/// The Current render as it is, when nothing needed joining.
async fn current(app: &AppHandle, project: &Project) -> Result<Take, VoiceError> {
  let id = project.current_render.as_ref().map(|current| current.library_id).ok_or(VoiceError::Output)?;
  let library = app.state::<crate::library::store::Library>();
  let recording = library.list().ok().and_then(|list| list.into_iter().find(|recording| recording.id == id));
  match recording {
    Some(recording) => Ok(Take { id, duration_ms: recording.duration_ms, peaks: recording.peaks }),
    None => publish(app, project).await,
  }
}

/// Joins the takes into the Current render and puts it in the Library, replacing the last one.
async fn publish(app: &AppHandle, project: &Project) -> Result<Take, VoiceError> {
  let projects = app.state::<Projects>();
  let current = project.current_render.as_ref().map(|current| current.library_id);
  let keys = project.render_keys();
  let sounding: Vec<(u64, PathBuf, bool, f32)> = project
    .sentences
    .iter()
    .filter_map(|sentence| {
      let key = sentence.take.as_ref()?;
      let silent = project.takes.get(key).is_none_or(|take| take.silent);
      let path = projects.take_path(&project.id, key).ok()?;
      let pause_after = sentence.own.pause_after.unwrap_or_default();
      (!silent).then_some((sentence.id, path, sentence.paragraph, pause_after))
    })
    .collect();
  if sounding.is_empty() {
    return Err(VoiceError::NoSpeech);
  }
  let (output_id, output) = app.state::<Takes>().reserve();
  let pause = project.voice.pause;
  let work = {
    let output = output.clone();
    move || -> Result<(u64, Vec<f32>, Vec<Span>), VoiceError> {
      let mut parts = Vec::new();
      for (id, path, paragraph, pause_after) in sounding {
        let audio = wav::read(&path).map_err(|_| VoiceError::Output)?;
        parts.push(Part { id, samples: audio.samples, rate: audio.rate, paragraph, pause_after });
      }
      let (mono, rate, spans) = join(parts, pause);
      wav::write_mono(&output, &mono, rate).map_err(|_| VoiceError::Output)?;
      Ok((mono.len() as u64 * 1000 / u64::from(rate), wav::peaks(&mono, WAVEFORM_BARS), spans))
    }
  };
  let (duration_ms, peaks, spans) = tauri::async_runtime::spawn_blocking(work).await.map_err(|_| VoiceError::Engine)??;
  let cloned = project.sentences.iter().any(|sentence| {
    let model = project.settings_for(&sentence.own).model;
    crate::models::manifest::find(&model).is_some_and(|pack| voices::can_clone(pack))
  });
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
  let render = CurrentRender { library_id: take.id, keys, pause, spans };
  projects.change(&project.id, |project| project.current_render = Some(render)).map_err(|_| VoiceError::Output)?;
  Ok(take)
}

#[cfg(test)]
mod tests {
  use super::*;

  fn part(id: u64, seconds: f32, rate: u32, paragraph: bool, pause_after: f32) -> Part {
    let frames = crate::audio::frames(seconds, rate);
    Part { id, samples: vec![0.5; frames * CHANNELS], rate, paragraph, pause_after }
  }

  #[test]
  fn joins_with_gaps_scaled_by_pause() {
    let rate = 24_000;
    let parts = || vec![part(1, 1.0, rate, true, 0.0), part(2, 1.0, rate, false, 0.0), part(3, 1.0, rate, true, 0.0)];
    let (joined, out, spans) = join(parts(), 1.0);
    assert_eq!(out, rate);
    // Sentences touch at normal pause; a paragraph adds half a second.
    assert_eq!(joined.len(), crate::audio::frames(3.5, rate));
    let starts: Vec<u64> = spans.iter().map(|span| span.start_ms).collect();
    assert_eq!(starts, [0, 1000, 2500]);
    let (longer, _, _) = join(parts(), 2.0);
    assert_eq!(longer.len(), crate::audio::frames(3.0 + 0.3 + 1.0, rate));
  }

  #[test]
  fn pause_after_one_sentence_moves_only_what_follows() {
    let rate = 24_000;
    let (joined, _, spans) = join(vec![part(1, 1.0, rate, true, 0.4), part(2, 1.0, rate, false, 0.0)], 1.0);
    assert_eq!(joined.len(), crate::audio::frames(2.4, rate));
    assert_eq!((spans[0].end_ms, spans[1].start_ms), (1000, 1400));
    // Shorter trims trailing silence only.
    let mut quiet = part(1, 1.0, rate, true, -0.5);
    let frames = crate::audio::frames(0.2, rate) * CHANNELS;
    let length = quiet.samples.len();
    quiet.samples[length - frames..].fill(0.0);
    let (joined, _, _) = join(vec![quiet, part(2, 1.0, rate, false, 0.0)], 1.0);
    assert_eq!(joined.len(), crate::audio::frames(1.8, rate));
  }

  #[test]
  fn joins_takes_of_different_rates() {
    let (joined, rate, _) = join(vec![part(1, 1.0, 24_000, true, 0.0), part(2, 1.0, 44_100, false, 0.0)], 1.0);
    assert_eq!(rate, 44_100);
    let seconds = joined.len() as f32 / rate as f32;
    assert!((seconds - 2.0).abs() < 0.01, "{seconds}");
    assert!(join(Vec::new(), 1.0).0.is_empty());
    assert_eq!(shrink(&[0.1, 0.5, 0.2, 0.9], 2), [0.5, 0.9]);
  }
}
