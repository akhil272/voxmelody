use std::path::PathBuf;

use serde::Deserialize;
use tauri::{AppHandle, Emitter, Manager};

use super::store::{CurrentRender, Project, Projects, Settings, Span, TakeInfo, now_ms, run_key};
use crate::audio::limiter::CEILING;
use crate::clones::store::Origin;
use crate::audio::{CHANNELS, from_db, loudness, peak, resample, wav};
use crate::jobs::queue::Queue;
use crate::jobs::speeds::{self, Speeds};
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
/// Between one speaker's line and the next speaker's, shorter than a paragraph. To be tuned by listening.
const TURN_GAP: f32 = 0.35;
const WAVEFORM_BARS: usize = 160;
/// Bars kept per sentence for the timeline.
pub(super) const TAKE_BARS: usize = 48;
/// Quieter than this counts as silence when a pause after a sentence is shortened.
const SILENCE: f32 = 0.01;
/// Takes further than this from the project's median loudness are matched to it.
const LEVEL_TOLERANCE_LU: f64 = 2.0;
/// Try 3 asks for this many at most.
const MAX_NEW_TAKES: u32 = 3;
/// Tells Voice Studio that a project's sentences or render changed.
pub const CHANGED_EVENT: &str = "projects://changed";

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectRequest {
  pub project: String,
  /// Started by an edit someone is waiting to hear, so it goes ahead of longer renders.
  #[serde(default)]
  pub interactive: bool,
  /// New readings of some sentences, asked for by New take or Try 3.
  #[serde(default)]
  pub takes: Option<NewTakes>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewTakes {
  pub sentences: Vec<u64>,
  /// One plays at once; more wait to be compared.
  pub count: u32,
}

/// What a sentence starts, which sets the gap before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Start {
  Sentence,
  Paragraph,
  /// A paragraph by another speaker than the one before.
  Turn,
  /// Cut from the same conversation as the sentence before, whose gap is in its audio already.
  Flowing,
}

impl Start {
  pub fn of(paragraph: bool, turn: bool) -> Self {
    match (paragraph, turn) {
      (false, _) => Self::Sentence,
      (true, false) => Self::Paragraph,
      (true, true) => Self::Turn,
    }
  }
}

/// A take to join: its sentence, file, what it starts, and its pause after.
pub type Piece = (u64, PathBuf, Start, f32);

/// How a take's level is matched: against which speaker's takes, and whether it is left as it is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Level {
  pub speaker: Option<u32>,
  /// Said with a delivery on purpose, such as Excited or Calm, so its level is its own.
  pub own: bool,
}

/// One sentence's audio, ready to join.
pub struct Part {
  pub id: u64,
  /// Interleaved stereo, as `wav::read` gives it.
  pub samples: Vec<f32>,
  pub rate: u32,
  pub start: Start,
  /// Seconds added after it; below zero trims its trailing silence.
  pub pause_after: f32,
  /// In LUFS; none for a clip too short to measure.
  pub loudness: Option<f64>,
  pub level: Level,
}

/// The middle of the measured loudnesses.
fn median(mut values: Vec<f64>) -> Option<f64> {
  values.sort_by(f64::total_cmp);
  let middle = values.len() / 2;
  match values.len() {
    0 => None,
    length if length % 2 == 0 => Some((values[middle - 1] + values[middle]) / 2.0),
    _ => Some(values[middle]),
  }
}

/// Takes rendered apart can differ in level; those far from their speaker's median are brought to
/// it, never louder than the ceiling allows. A take with its own delivery keeps its level, and is
/// left out of the median so a deliberate Calm never pulls the others down.
fn match_levels(parts: &mut [Part]) {
  let takes: Vec<(Level, Option<f64>, f32)> =
    parts.iter().map(|part| (part.level, part.loudness, peak(&part.samples))).collect();
  for (part, gain) in parts.iter_mut().zip(level_gains(&takes)) {
    if gain != 1.0 {
      part.samples.iter_mut().for_each(|sample| *sample *= gain);
    }
  }
}

/// Each take's gain, from how its level is matched, its loudness and its peak.
pub(super) fn level_gains(takes: &[(Level, Option<f64>, f32)]) -> Vec<f32> {
  let medians: std::collections::HashMap<Option<u32>, f64> = takes
    .iter()
    .filter_map(|(level, _, _)| {
      let levels = takes.iter().filter(|(other, _, _)| other.speaker == level.speaker && !other.own);
      Some((level.speaker, median(levels.filter_map(|(_, loudness, _)| *loudness).collect())?))
    })
    .collect();
  takes
    .iter()
    .map(|(level, loudness, loudest)| {
      let (Some(target), Some(loudness)) = (medians.get(&level.speaker).copied(), *loudness) else { return 1.0 };
      if level.own || (loudness - target).abs() <= LEVEL_TOLERANCE_LU {
        return 1.0;
      }
      // In steps of 0.1 dB, so an edit that moves the median a little leaves other chapters' joins as they are.
      let wanted = from_db(((target - loudness) * 10.0).round() as f32 / 10.0);
      let headroom = (CEILING / loudest.max(f32::MIN_POSITIVE)).max(1.0);
      if wanted > 1.0 { wanted.min(headroom) } else { wanted }
    })
    .collect()
}

/// A take ready for the streaming join: its sentence, file, what it starts, pause after and gain.
pub(super) struct Measured {
  pub id: u64,
  pub path: PathBuf,
  pub start: Start,
  pub pause_after: f32,
  pub gain: f32,
}

/// The gap before a take, in seconds: from what it starts, the project's Pause and the pause
/// after the take before it. Below zero trims that take's trailing silence.
pub(super) fn gap_before(start: Start, pause: f32, after: f32) -> f32 {
  let base = match start {
    Start::Sentence => SENTENCE_GAP * (pause - 1.0).max(0.0),
    Start::Paragraph => PARAGRAPH_GAP * pause,
    Start::Turn => TURN_GAP * pause,
    Start::Flowing => 0.0,
  };
  base + after
}

/// Where a sentence sits in a joined file, in frames.
pub(super) type FrameSpan = (u64, u64, u64);

/// Writes takes one after another into `writer` at `rate`, one take in memory at a time. Returns
/// where each sits, in frames from the writer's start.
pub(super) fn write_takes(
  takes: Vec<Measured>,
  pause: f32,
  rate: u32,
  writer: &mut wav::MonoWriter,
) -> Result<Vec<FrameSpan>, VoiceError> {
  let frames = |seconds: f32| crate::audio::frames(seconds.max(0.0), rate);
  let mut written = 0u64;
  // The last take waits unwritten, so a shorter pause can still trim its trailing silence.
  let mut pending: Vec<f32> = Vec::new();
  let mut spans: Vec<FrameSpan> = Vec::new();
  let mut after = 0.0f32;
  for (index, take) in takes.into_iter().enumerate() {
    if index > 0 {
      let gap = gap_before(take.start, pause, after);
      if gap < 0.0 {
        let trim = trailing_silence(&pending, frames(-gap));
        pending.truncate(pending.len() - trim);
        if let Some(last) = spans.last_mut() {
          last.2 = last.2.min(written + pending.len() as u64);
        }
      }
      writer.append(&pending).map_err(|_| VoiceError::Output)?;
      written += pending.len() as u64;
      if gap > 0.0 {
        writer.silence(frames(gap)).map_err(|_| VoiceError::Output)?;
        written += frames(gap) as u64;
      }
    }
    let audio = wav::read(&take.path).map_err(|_| VoiceError::Output)?;
    let stereo = resample::convert(audio.samples, audio.rate, rate);
    pending = stereo.iter().step_by(CHANNELS).map(|sample| sample * take.gain).collect();
    spans.push((take.id, written, written + pending.len() as u64));
    after = take.pause_after;
  }
  writer.append(&pending).map_err(|_| VoiceError::Output)?;
  Ok(spans)
}

/// Frames as milliseconds at `rate`.
pub(super) fn to_ms(frames: u64, rate: u32) -> u64 {
  frames * 1000 / u64::from(rate)
}

/// Joins takes straight into a mono file with only one take in memory at a time: the same audio
/// as `join_levelled`, for projects as long as a book. Returns the rate, frames written and spans.
pub fn join_to_file(
  pieces: Vec<Piece>,
  pause: f32,
  levels: &std::collections::HashMap<u64, Level>,
  output: &std::path::Path,
) -> Result<(u32, u64, Vec<Span>), VoiceError> {
  // First pass: each take's rate, loudness and peak.
  let mut takes = Vec::with_capacity(pieces.len());
  let mut rate = 0;
  for (id, path, _, _) in &pieces {
    let audio = wav::read(path).map_err(|_| VoiceError::Output)?;
    let level = levels.get(id).copied().unwrap_or_default();
    takes.push((level, loudness::measure(&audio.samples, audio.rate), peak(&audio.samples)));
    rate = rate.max(audio.rate);
  }
  let gains = level_gains(&takes);
  let rate = if rate == 0 { 24_000 } else { rate };
  let measured = pieces
    .into_iter()
    .zip(gains)
    .map(|((id, path, start, pause_after), gain)| Measured { id, path, start, pause_after, gain })
    .collect();
  let mut writer = wav::MonoWriter::create(output, rate).map_err(|_| VoiceError::Output)?;
  let spans = write_takes(measured, pause, rate, &mut writer)?;
  let total = writer.finish().map_err(|_| VoiceError::Output)?;
  let spans = spans
    .into_iter()
    .map(|(id, start, end)| Span { id, start_ms: to_ms(start, rate), end_ms: to_ms(end, rate) })
    .collect();
  Ok((rate, total, spans))
}

/// Reads and measures takes, then joins them. Blocking: run it off the async runtime.
pub fn join_files(pieces: Vec<Piece>, pause: f32) -> Result<(Vec<f32>, u32, Vec<Span>), VoiceError> {
  join_levelled(pieces, pause, &std::collections::HashMap::new())
}

/// The same, with how each sentence's level is matched.
pub fn join_levelled(
  pieces: Vec<Piece>,
  pause: f32,
  levels: &std::collections::HashMap<u64, Level>,
) -> Result<(Vec<f32>, u32, Vec<Span>), VoiceError> {
  let mut parts = Vec::new();
  for (id, path, start, pause_after) in pieces {
    let audio = wav::read(&path).map_err(|_| VoiceError::Output)?;
    let loudness = loudness::measure(&audio.samples, audio.rate);
    let level = levels.get(&id).copied().unwrap_or_default();
    parts.push(Part { id, samples: audio.samples, rate: audio.rate, start, pause_after, loudness, level });
  }
  Ok(join(parts, pause))
}

/// Mono samples at the end of `samples` that are silent, up to `limit`.
pub(super) fn trailing_silence(samples: &[f32], limit: usize) -> usize {
  samples.iter().rev().take(limit).take_while(|sample| sample.abs() < SILENCE).count()
}

/// Joins sentences with gaps scaled by Pause, at the highest rate among them.
/// Returns mono audio, its rate, and where each sentence sits.
pub fn join(mut parts: Vec<Part>, pause: f32) -> (Vec<f32>, u32, Vec<Span>) {
  match_levels(&mut parts);
  let rate = parts.iter().map(|part| part.rate).max().unwrap_or(24_000);
  let frames = |seconds: f32| crate::audio::frames(seconds.max(0.0), rate);
  let ms = |length: usize| length as u64 * 1000 / u64::from(rate);
  let mut joined: Vec<f32> = Vec::new();
  let mut spans = Vec::new();
  let mut after = 0.0f32;
  for (index, part) in parts.into_iter().enumerate() {
    if index > 0 {
      let base = match part.start {
        Start::Sentence => SENTENCE_GAP * (pause - 1.0).max(0.0),
        Start::Paragraph => PARAGRAPH_GAP * pause,
        Start::Turn => TURN_GAP * pause,
        Start::Flowing => 0.0,
      };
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
  let wanted = request.takes.filter(|new| !new.sentences.is_empty());
  let extra = wanted.as_ref().map_or(0, |new| new.sentences.len() * new.count.clamp(1, MAX_NEW_TAKES) as usize);
  let total = (load()?.to_render().len() + extra).max(1);
  let mut done = 0usize;
  let mut failure = None;
  let asked: Vec<(u64, u32)> =
    wanted.map(|new| new.sentences.into_iter().map(|id| (id, new.count)).collect()).unwrap_or_default();
  for (sentence_id, count) in asked {
    for _ in 0..count.clamp(1, MAX_NEW_TAKES) {
      if app.state::<Queue>().is_cancelling(job) {
        return Err(VoiceError::Cancelled);
      }
      let project = load()?;
      let Some(index) = project.sentences.iter().position(|sentence| sentence.id == sentence_id) else { break };
      let sentence = project.sentences[index].clone();
      let settings = project.settings_of(&sentence);
      if project.in_conversation() && sentence.own.locked.is_none() {
        // A new reading of a line in a conversation is a new pass over its window.
        let lines = super::conversation::lines(&project);
        let range = super::conversation::window(&lines, index, super::conversation::speakers());
        let progress = |value: f32| report(((done as f32 + value) / total as f32).min(1.0) * 0.95);
        match super::conversation::render_window(app, &id, range, progress).await {
          Ok(()) => {}
          Err(error @ (VoiceError::Cancelled | VoiceError::NotInstalled)) => return Err(error),
          Err(error) => {
            log::warn!("new conversation take around sentence {sentence_id} not rendered: {error:?}");
            failure = failure.or(Some(error));
          }
        }
        changed(app, &id);
        done += count.clamp(1, MAX_NEW_TAKES) as usize;
        break;
      }
      if !crate::models::manifest::find(&settings.model).is_some_and(|pack| voices::varies_each_take(pack)) {
        break;
      }
      let base = project.keys().swap_remove(index);
      let run = project.next_run(&base);
      let key = run_key(&base, run);
      let progress = |value: f32| report(((done as f32 + value) / total as f32).min(1.0) * 0.95);
      let spoken = project.spoken(&sentence.text);
      let take = Fresh { voice: &settings, text: &sentence.text, spoken: &spoken, base: &base, run, key: &key };
      match render_sentence(app, &project.id, &take, progress).await {
        Ok(info) => {
          let play = count == 1;
          projects.change(&id, |project| project.add_take(sentence_id, &key, info, play)).map_err(|_| VoiceError::Output)?;
        }
        Err(error @ (VoiceError::Cancelled | VoiceError::NotInstalled)) => return Err(error),
        Err(error) => {
          log::warn!("new take of sentence {sentence_id} not rendered: {error:?}");
          failure = failure.or(Some(error));
          break;
        }
      }
      changed(app, &id);
      done += 1;
      report((done as f32 / total as f32).min(1.0) * 0.95);
    }
  }
  loop {
    if app.state::<Queue>().is_cancelling(job) {
      return Err(VoiceError::Cancelled);
    }
    let project = load()?;
    let Some((index, key)) = project.to_render().into_iter().next() else { break };
    let lines = project.in_conversation().then(|| super::conversation::lines(&project));
    if let Some(lines) = lines.filter(|lines| !lines[index].locked && lines[index].speaks) {
      // Natural conversation: the sentence is spoken with the lines around it, as one pass.
      let range = super::conversation::window(&lines, index, super::conversation::speakers());
      let count = range.len();
      let progress = |value: f32| report(((done as f32 + value * count as f32) / total as f32).min(1.0) * 0.95);
      if let Err(error) = super::conversation::render_window(app, &id, range.clone(), progress).await {
        if matches!(error, VoiceError::Cancelled | VoiceError::NotInstalled) {
          return Err(error);
        }
        log::warn!("conversation window of sentences {range:?} not rendered: {error:?}");
        let keys = project.keys();
        projects
          .change(&id, |project| {
            for index in range.clone() {
              let sentence = project.sentences[index].id;
              project.mark_failed(sentence, &keys[index]);
            }
          })
          .map_err(|_| VoiceError::Output)?;
        failure = failure.or(Some(error));
      }
      changed(app, &id);
      done += count;
      report((done as f32 / total as f32).min(1.0) * 0.95);
      continue;
    }
    if !project.takes.contains_key(&key) {
      let sentence = project.sentences[index].clone();
      let settings = project.settings_of(&sentence);
      let progress = |value: f32| report(((done as f32 + value) / total as f32).min(1.0) * 0.95);
      let spoken = project.spoken(&sentence.text);
      let take = Fresh { voice: &settings, text: &sentence.text, spoken: &spoken, base: &key, run: 0, key: &key };
      match render_sentence(app, &project.id, &take, progress).await {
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
  // Up to date again: the project as it now sounds becomes a version.
  if result.is_ok() {
    let saved = projects.change(&id, |project| {
      if project.out_of_date().is_empty() && !project.render_out_of_date() {
        project.save_version(None);
      }
    });
    if let Err(error) = saved {
      log::warn!("version of project {id} not saved: {error:?}");
    }
  }
  changed(app, &id);
  // New takes are heard back once rendering is done, when the listening check is installed.
  app.state::<crate::listening::listener::Listener>().schedule(&id);
  // Every sentence failed: say why instead of showing old audio as new.
  match (result, failure) {
    (Ok(_), Some(error)) if project.sentences.iter().all(|sentence| sentence.take.is_none()) => Err(error),
    (result, _) => result,
  }
}

/// A take about to be rendered.
struct Fresh<'a> {
  voice: &'a Settings,
  text: &'a str,
  /// The text with its words said another way, as the voice is asked to say it.
  spoken: &'a str,
  /// The key its text and settings call for, and which reading of it this is.
  base: &'a str,
  run: u32,
  key: &'a str,
}

async fn render_sentence(app: &AppHandle, project: &str, take: &Fresh<'_>, report: impl Fn(f32)) -> Result<TakeInfo, VoiceError> {
  let projects = app.state::<Projects>();
  let path = projects.take_path(project, take.key).map_err(|_| VoiceError::Output)?;
  let partial = path.with_extension("part");
  let voice = take.voice;
  let voicing =
    Voicing {
      model: &voice.model,
      voice: &voice.voice,
      speed: voice.speed,
      pause: 1.0,
      threads: 0,
      steps: voice.steps,
      delivery: voice.delivery.as_ref(),
    };
  let info = TakeInfo {
    created_ms: now_ms(),
    base: if take.base == take.key { String::new() } else { take.base.to_string() },
    run: take.run,
    text: take.text.to_string(),
    settings: Some(voice.clone()),
    ..TakeInfo::default()
  };
  match synthesize(app, &voicing, take.spoken, &partial, report).await {
    Ok((speech, _)) => {
      tokio::fs::rename(&partial, &path).await.map_err(|_| VoiceError::Output)?;
      // Seconds of speech per character at normal speed, for the length shown under the script.
      let seconds = speech.duration_ms as f64 / 1000.0 * f64::from(voice.speed);
      let characters = take.text.chars().count() as f64;
      app.state::<Speeds>().record(&speeds::speaking_key(&voice.model, &voice.voice), characters, seconds);
      Ok(TakeInfo { duration_ms: speech.duration_ms, peaks: shrink(&speech.peaks, TAKE_BARS), ..info })
    }
    // A line with nothing to say, such as "* * *", adds no audio.
    Err(VoiceError::NoSpeech) => Ok(TakeInfo { silent: true, ..info }),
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
  let turns = project.turns();
  let starts: Vec<usize> = project.chapter_starts().into_iter().map(|(index, _)| index).collect();
  let mut audible_ms = 0u64;
  let sounding: Vec<(usize, Piece)> = project
    .sentences
    .iter()
    .enumerate()
    .filter_map(|(index, sentence)| {
      let key = sentence.take.as_ref()?;
      let info = project.takes.get(key);
      let silent = info.is_none_or(|take| take.silent);
      audible_ms += info.map_or(0, |take| take.duration_ms);
      let path = projects.take_path(&project.id, key).ok()?;
      let pause_after = sentence.own.pause_after.unwrap_or_default();
      let start = project.start_of(index, &turns);
      let chapter = starts.iter().filter(|first| **first <= index).count();
      (!silent).then_some((chapter, (sentence.id, path, start, pause_after)))
    })
    .collect();
  if sounding.is_empty() {
    return Err(VoiceError::NoSpeech);
  }
  let (output_id, output) = app.state::<Takes>().reserve();
  let pause = project.voice.pause;
  let levels = project.levels();
  // A long book is joined chapter by chapter, so an edit re-joins only its chapter.
  let joins = projects.joins_path(&project.id).map_err(|_| VoiceError::Output)?;
  let by_chapter = starts.len() > 1 && audible_ms >= super::joins::CHAPTER_JOIN_MS;
  let work = {
    let output = output.clone();
    move || -> Result<(u64, Vec<f32>, Vec<Span>), VoiceError> {
      // Streams to the file, so a book-length project never sits in memory whole.
      let (rate, frames, spans) = if by_chapter {
        let mut chapters: Vec<Vec<Piece>> = Vec::new();
        for (chapter, piece) in sounding {
          chapters.resize_with(chapters.len().max(chapter + 1), Vec::new);
          chapters[chapter].push(piece);
        }
        super::joins::join_chapters(chapters, pause, &levels, &joins, &output)?
      } else {
        let _ = std::fs::remove_dir_all(&joins);
        join_to_file(sounding.into_iter().map(|(_, piece)| piece).collect(), pause, &levels, &output)?
      };
      let peaks = wav::file_peaks(&output, frames, WAVEFORM_BARS).map_err(|_| VoiceError::Output)?;
      Ok((frames * 1000 / u64::from(rate), peaks, spans))
    }
  };
  let (duration_ms, peaks, spans) = tauri::async_runtime::spawn_blocking(work).await.map_err(|_| VoiceError::Engine)??;
  // Where each sentence's voice came from, for the Library's Cloned and Designed marks.
  let clones = app.state::<crate::clones::store::Clones>();
  let origins: Vec<Origin> = project
    .sentences
    .iter()
    .filter_map(|sentence| {
      let Settings { model, voice, .. } = project.settings_of(sentence);
      let pack = crate::models::manifest::find(&model)?;
      if !voices::is_recorded(pack, &voice) {
        return None;
      }
      // A voice deleted since still came from a recording or a description; count it as cloned.
      Some(clones.find(&voice).map_or(Origin::Cloned, |clone| clone.origin))
    })
    .collect();
  let cloned = origins.contains(&Origin::Cloned);
  let designed = origins.contains(&Origin::Designed);
  let finished = library::Finished {
    kind: Kind::Voice,
    title: &project.title,
    source: output,
    duration_ms,
    peaks,
    cloned,
    designed,
    model: Some(project.voice.model.clone()),
    project: Some(project.id.clone()),
  };
  let take = library::keep_current(app, current, finished).await.map_err(|_| {
    app.state::<Takes>().discard(output_id);
    VoiceError::Output
  })?;
  let render = CurrentRender { library_id: take.id, keys, pause, turns, spans };
  projects.change(&project.id, |project| project.current_render = Some(render)).map_err(|_| VoiceError::Output)?;
  Ok(take)
}

#[cfg(test)]
mod tests {
  use super::*;

  fn part(id: u64, seconds: f32, rate: u32, paragraph: bool, pause_after: f32) -> Part {
    let frames = crate::audio::frames(seconds, rate);
    let start = Start::of(paragraph, false);
    Part { id, samples: vec![0.5; frames * CHANNELS], rate, start, pause_after, loudness: None, level: Level::default() }
  }

  #[test]
  fn streaming_join_matches_the_join_in_memory() {
    let dir = tempfile::tempdir().unwrap();
    let rate = 24_000;
    let tone = |amplitude: f32, seconds: f32, rate: u32| -> Vec<f32> {
      (0..crate::audio::frames(seconds, rate))
        .flat_map(|index| [amplitude * (index as f32 * 220.0 * std::f32::consts::TAU / rate as f32).sin(); CHANNELS])
        .collect()
    };
    let mut pieces = Vec::new();
    for (index, (amplitude, seconds, take_rate, paragraph, after)) in
      [(0.2, 1.0, rate, false, 0.0), (0.05, 0.7, 22_050, true, -0.2), (0.21, 1.2, rate, false, 0.3), (0.2, 0.5, rate, true, 0.0)]
        .into_iter()
        .enumerate()
    {
      let path = dir.path().join(format!("{index}.wav"));
      let mut samples = tone(amplitude, seconds, take_rate);
      // Trailing silence, which a shorter pause trims.
      samples.extend(vec![0.0; crate::audio::frames(0.3, take_rate) * CHANNELS]);
      wav::write(&path, &samples, take_rate).unwrap();
      pieces.push((index as u64, path, Start::of(paragraph, false), after));
    }
    let levels = std::collections::HashMap::new();
    let (memory, memory_rate, memory_spans) = join_levelled(pieces.clone(), 1.2, &levels).unwrap();
    let output = dir.path().join("joined.wav");
    let (streamed_rate, frames, streamed_spans) = join_to_file(pieces, 1.2, &levels, &output).unwrap();
    assert_eq!((streamed_rate, frames as usize), (memory_rate, memory.len()));
    assert_eq!(streamed_spans, memory_spans);
    let written = wav::read(&output).unwrap().samples;
    let close = written.iter().step_by(CHANNELS).zip(&memory).all(|(a, b)| (a - b.clamp(-1.0, 1.0)).abs() < 1e-3);
    assert!(close);
    let peaks = wav::file_peaks(&output, frames, 16).unwrap();
    assert_eq!(peaks.len(), 16);
    assert!(peaks.iter().all(|peak| *peak <= 0.25));
  }

  #[test]
  fn matches_far_levels_to_the_median() {
    let rate = 24_000;
    let tone = |amplitude: f32| -> Vec<f32> {
      (0..crate::audio::frames(2.0, rate))
        .flat_map(|index| {
          let sample = amplitude * (index as f32 * 440.0 * std::f32::consts::TAU / rate as f32).sin();
          [sample; CHANNELS]
        })
        .collect()
    };
    let mut parts: Vec<Part> = [0.2, 0.2, 0.05, 0.22]
      .into_iter()
      .enumerate()
      .map(|(index, amplitude)| {
        let samples = tone(amplitude);
        let loudness = loudness::measure(&samples, rate);
        Part { id: index as u64, samples, rate, start: Start::Sentence, pause_after: 0.0, loudness, level: Level::default() }
      })
      .collect();
    let before = parts[3].samples.clone();
    match_levels(&mut parts);
    let levels: Vec<f64> = parts.iter().map(|part| loudness::measure(&part.samples, rate).unwrap()).collect();
    // The quiet one joins within 1 LU of its neighbours; one within 2 LU is left alone.
    assert!((levels[2] - levels[0]).abs() < 1.0, "{levels:?}");
    assert_eq!(parts[3].samples, before);
    assert_eq!(median(vec![3.0, 1.0, 2.0]), Some(2.0));
    // A deliberately quiet take keeps its level, and so does each speaker's own median.
    let mut quiet: Vec<Part> = [0.2, 0.2, 0.05]
      .into_iter()
      .enumerate()
      .map(|(index, amplitude)| {
        let samples = tone(amplitude);
        let loudness = loudness::measure(&samples, rate);
        let level = Level { speaker: Some(1), own: index == 2 };
        Part { id: index as u64, samples, rate, start: Start::Sentence, pause_after: 0.0, loudness, level }
      })
      .collect();
    let kept = quiet[2].samples.clone();
    match_levels(&mut quiet);
    assert_eq!(quiet[2].samples, kept);
    let mut speakers: Vec<Part> = [(0.2, 1), (0.05, 2), (0.05, 2)]
      .into_iter()
      .enumerate()
      .map(|(index, (amplitude, speaker))| {
        let samples = tone(amplitude);
        let loudness = loudness::measure(&samples, rate);
        let level = Level { speaker: Some(speaker), own: false };
        Part { id: index as u64, samples, rate, start: Start::Sentence, pause_after: 0.0, loudness, level }
      })
      .collect();
    let second = speakers[1].samples.clone();
    match_levels(&mut speakers);
    assert_eq!(speakers[1].samples, second);
    assert_eq!(median(Vec::new()), None);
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
    // Another speaker's line follows after the turn gap.
    let mut turn = parts();
    turn[2].start = Start::Turn;
    let (joined, _, _) = join(turn, 1.0);
    assert_eq!(joined.len(), crate::audio::frames(3.0 + TURN_GAP, rate));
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

#[cfg(test)]
mod long {
  use super::*;

  /// An hour of takes joined straight to a file; run by hand to time it.
  #[test]
  #[ignore]
  fn joins_an_hour() {
    let dir = tempfile::tempdir().unwrap();
    let rate = 24_000;
    let samples: Vec<f32> =
      (0..rate as usize * 10).flat_map(|index| [0.2 * (index as f32 * 0.05).sin(); CHANNELS]).collect();
    let mut pieces = Vec::new();
    for index in 0..360u64 {
      let path = dir.path().join(format!("{index}.wav"));
      wav::write(&path, &samples, rate).unwrap();
      pieces.push((index, path, Start::Sentence, 0.0));
    }
    let started = std::time::Instant::now();
    let output = dir.path().join("joined.wav");
    let (_, frames, spans) = join_to_file(pieces, 1.0, &std::collections::HashMap::new(), &output).unwrap();
    let peaks = wav::file_peaks(&output, frames, WAVEFORM_BARS).unwrap();
    println!("hour joined in {:?}, {} spans, {} peaks, {} MB", started.elapsed(), spans.len(), peaks.len(), std::fs::metadata(&output).unwrap().len() / 1_000_000);
  }
}
