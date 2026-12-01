use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

use super::captions::{self, Cue};
use super::encode::{self, Format};
use super::{audiobook, m4b};
use super::error::ExportError;
use super::{ExportChoices, Range};
use crate::library::names;
use crate::projects::render::{Level, Piece, Start, join_levelled};
use crate::audio::{CHANNELS, resample};
use crate::projects::speakers::Speaker;
use crate::projects::store::{Project, Projects, Span};

/// A file to write: its name, and the sentences in it.
#[derive(Debug, Clone, PartialEq)]
pub struct Section {
  pub name: String,
  pub pieces: Vec<Piece>,
  /// What each sentence's audio says, for captions, by sentence.
  pub texts: HashMap<u64, String>,
  /// Who says each sentence, by speaker id, once a project has speakers.
  pub speakers: HashMap<u64, u32>,
  /// How each sentence's level is matched.
  pub levels: HashMap<u64, Level>,
  /// When each word is said, for sentences the listening check has heard.
  pub words: HashMap<u64, Vec<crate::listening::WordTime>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportRequest {
  pub id: String,
  pub choices: ExportChoices,
  /// The selected sentences, for a Selection range.
  #[serde(default)]
  pub sentences: Vec<u64>,
  /// Export the audio as it is even where it no longer matches the script.
  #[serde(default)]
  pub anyway: bool,
}

/// What was written.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Exported {
  pub files: usize,
}

/// Indexes of the sentences in the chosen range, grouped into files.
fn groups(project: &Project, choices: &ExportChoices, selected: &[u64]) -> Vec<(String, Vec<usize>)> {
  let count = project.sentences.len();
  let starts = project.chapter_starts();
  let chapter = |index: usize| {
    let start = starts[index].0;
    let end = starts.get(index + 1).map_or(count, |next| next.0);
    start..end
  };
  let chosen: Vec<usize> = match choices.range {
    Range::Whole => (0..count).collect(),
    Range::Selection => (0..count).filter(|index| selected.contains(&project.sentences[*index].id)).collect(),
    Range::Chapter if choices.chapter < starts.len() => chapter(choices.chapter).collect(),
    Range::Chapter => Vec::new(),
  };
  if !choices.per_chapter || starts.is_empty() {
    let name = match choices.range {
      Range::Chapter if choices.chapter < starts.len() => starts[choices.chapter].1.clone(),
      _ => project.title.clone(),
    };
    return vec![(name, chosen)];
  }
  // Text before the first heading is its own file, named after the project.
  let opening = 0..starts[0].0;
  let mut groups = vec![(project.title.clone(), opening.filter(|index| chosen.contains(index)).collect::<Vec<_>>())];
  for (index, (_, title)) in starts.iter().enumerate() {
    groups.push((title.clone(), chapter(index).filter(|index| chosen.contains(index)).collect()));
  }
  groups.into_iter().filter(|(_, indexes)| !indexes.is_empty()).collect()
}

/// The takes to join for each file, with the text each take was made from, so captions always
/// match what is heard. Sentences without audio are left out.
pub fn sections(projects: &Projects, project: &Project, choices: &ExportChoices, selected: &[u64]) -> Vec<Section> {
  let turns = project.turns();
  groups(project, choices, selected)
    .into_iter()
    .map(|(name, indexes)| {
      let levels = project.levels();
      let mut section = Section { name, pieces: Vec::new(), texts: HashMap::new(), speakers: HashMap::new(), levels, words: HashMap::new() };
      let speakers = &mut section.speakers;
      for index in indexes {
        let sentence = &project.sentences[index];
        let Some(key) = sentence.take.as_ref() else { continue };
        let Some(take) = project.takes.get(key).filter(|take| !take.silent) else { continue };
        let Ok(path) = projects.take_path(&project.id, key) else { continue };
        let pause_after = sentence.own.pause_after.unwrap_or_default();
        let start = Start::of(sentence.paragraph, turns.contains(&sentence.id));
        section.pieces.push((sentence.id, path, start, pause_after));
        let text = if take.text.is_empty() { sentence.text.clone() } else { take.text.clone() };
        if let Some(heard) = take.heard.as_ref().filter(|heard| !heard.words.is_empty() && take.text == text) {
          section.words.insert(sentence.id, heard.words.clone());
        }
        section.texts.insert(sentence.id, text);
        if let Some(speaker) = sentence.speaker.filter(|_| !project.speakers.is_empty()) {
          speakers.insert(sentence.id, speaker);
        }
      }
      section
    })
    .filter(|section| !section.pieces.is_empty())
    .collect()
}

/// Sentences in the range whose audio does not match the script.
fn stale(project: &Project, choices: &ExportChoices, selected: &[u64]) -> usize {
  let out_of_date: Vec<usize> = project.out_of_date().into_iter().map(|(index, _)| index).collect();
  groups(project, choices, selected)
    .into_iter()
    .flat_map(|(_, indexes)| indexes)
    .filter(|index| out_of_date.contains(index) || project.sentences[*index].failed.is_some())
    .count()
}

/// Where files go: one file, or a folder with numbered files for chapters and named files for speakers.
#[derive(Debug, Clone)]
struct Target {
  path: PathBuf,
  folder: bool,
}

impl Target {
  /// The file for a section, numbered when there are several.
  fn file(&self, number: usize, count: usize, name: &str, extension: &str) -> PathBuf {
    match (self.folder, count > 1) {
      (false, _) => self.path.clone(),
      (true, true) => self.path.join(format!("{:02} {}.{extension}", number + 1, names::stem(name))),
      (true, false) => self.path.join(format!("{}.{extension}", names::stem(name))),
    }
  }
}

/// Mono samples of the spans whose sentences another speaker says, made silent.
fn only_speaker(stereo: &[f32], rate: u32, spans: &[Span], speakers: &HashMap<u64, u32>, speaker: u32) -> Vec<f32> {
  let mut out = stereo.to_vec();
  let frame = |ms: u64| (ms * u64::from(rate) / 1000) as usize * CHANNELS;
  for span in spans.iter().filter(|span| speakers.get(&span.id) != Some(&speaker)) {
    let (start, end) = (frame(span.start_ms).min(out.len()), frame(span.end_ms).min(out.len()));
    out[start..end].fill(0.0);
  }
  out
}

/// Joins, levels, encodes and captions one section. `speakers` name the lines in captions; with
/// `per_speaker`, each gets a file the length of the whole, silent where others speak, so the files
/// line up and add up to the whole. Blocking. Returns the last file written and how many were.
fn write_section(
  section: Section,
  choices: &ExportChoices,
  pause: f32,
  path: &Path,
  speakers: &[Speaker],
  per_speaker: bool,
) -> Result<(PathBuf, usize), ExportError> {
  let (mono, rate, spans) = join_levelled(section.pieces, pause, &section.levels).map_err(|_| ExportError::Missing)?;
  let stereo = encode::prepare(&mono, rate, choices.loudness);
  drop(mono);
  // Room tone moves the speech later by its head, so captions move with it.
  let (stereo, rate, shift) = if choices.room_tone {
    (audiobook::prepare(stereo, rate), audiobook::RATE, audiobook::head_ms())
  } else {
    (stereo, rate, 0)
  };
  let spans: Vec<Span> =
    spans.into_iter().map(|span| Span { start_ms: span.start_ms + shift, end_ms: span.end_ms + shift, ..span }).collect();
  let names: HashMap<u32, &str> = speakers.iter().map(|speaker| (speaker.id, speaker.name.as_str())).collect();
  let mut written = (path.to_path_buf(), 0);
  if !per_speaker {
    encode::write(path, stereo, rate, choices.format, choices.bitrate, &section.name)?;
    written.1 = 1;
  } else {
    let extension = choices.format.extension();
    let stem = path.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
    for speaker in speakers.iter().filter(|speaker| section.speakers.values().any(|id| *id == speaker.id)) {
      let file = path.with_file_name(format!("{stem} - {}.{extension}", names::stem(&speaker.name)));
      let alone = only_speaker(&stereo, rate, &spans, &section.speakers, speaker.id);
      encode::write(&file, alone, rate, choices.format, choices.bitrate, &format!("{} - {}", section.name, speaker.name))?;
      written = (file, written.1 + 1);
    }
  }
  if let Some(format) = choices.captions {
    let cues: Vec<Cue> = spans
      .iter()
      .flat_map(|span| {
        let text = section.texts.get(&span.id).cloned().unwrap_or_default();
        let speaker = section.speakers.get(&span.id).and_then(|id| names.get(id)).map(|name| (*name).to_string());
        let cue = Cue { start_ms: span.start_ms, end_ms: span.end_ms, text, speaker };
        match section.words.get(&span.id).filter(|_| choices.phrases) {
          Some(words) => captions::phrases(&cue, words),
          None => captions::split(cue),
        }
      })
      .collect();
    std::fs::write(path.with_extension(format.extension()), captions::write(format, &cues))?;
  }
  Ok(written)
}

/// Writes every section into one M4B, each section a chapter, one section in memory at a time.
fn write_book(sections: Vec<Section>, choices: &ExportChoices, pause: f32, path: &Path, title: &str) -> Result<(), ExportError> {
  let mut writer = m4b::Writer::create(path, choices.bitrate)?;
  let mut chapters = Vec::with_capacity(sections.len());
  for section in sections {
    let (mono, rate, _) = join_levelled(section.pieces, pause, &section.levels).map_err(|_| ExportError::Missing)?;
    let stereo = encode::prepare(&mono, rate, choices.loudness);
    drop(mono);
    let stereo = if choices.room_tone { audiobook::prepare(stereo, rate) } else { resample::convert(stereo, rate, m4b::RATE) };
    chapters.push((writer.position_ms(), section.name));
    writer.append(&stereo)?;
  }
  writer.finish(&chapters, title)
}

/// Asks where to save: a file, or a folder for one file per chapter. The path comes from the
/// system picker, never from the page.
async fn choose(app: &AppHandle, name: &str, choices: &ExportChoices, folder: bool) -> Option<PathBuf> {
  // Debug builds can skip the picker, so tests can export without a person.
  #[cfg(debug_assertions)]
  if let Some(dir) = std::env::var_os("VOXMELODY_TEST_EXPORT_DIR").map(PathBuf::from) {
    let file = format!("{}.{}", names::stem(name), choices.format.extension());
    return Some(if folder { dir } else { dir.join(file) });
  }
  let (sender, receiver) = tokio::sync::oneshot::channel();
  let dialog = app.dialog().file();
  if folder {
    dialog.pick_folder(move |picked| {
      let _ = sender.send(picked);
    });
  } else {
    let extension = choices.format.extension();
    let file = format!("{}.{extension}", names::stem(name));
    dialog.add_filter(choices.format.label(), &[extension]).set_file_name(file).save_file(move |picked| {
      let _ = sender.send(picked);
    });
  }
  let mut path = receiver.await.ok()??.into_path().ok()?;
  if !folder && path.extension().is_none() {
    path.set_extension(choices.format.extension());
  }
  Some(path)
}

/// Exports a project's audio, and captions if chosen. Returns none when the save dialog is
/// closed. Audio that is out of date is exported only when asked for (`anyway`).
#[tauri::command]
pub async fn export_project(app: AppHandle, request: ExportRequest) -> Result<Option<Exported>, ExportError> {
  let projects = app.state::<Projects>();
  let ExportRequest { id, choices, sentences, anyway } = request;
  let project = projects.load(&id).map_err(|_| ExportError::Request)?;
  // Remembered even if the export is then cancelled, as the dialog was answered.
  let remembered = choices.clone();
  let _ = projects.change(&id, move |project| project.export = Some(remembered));
  if !anyway && stale(&project, &choices, &sentences) > 0 {
    return Err(ExportError::OutOfDate);
  }
  // An M4B is one file with each chapter marked.
  let book = choices.format == Format::M4b;
  let grouping = ExportChoices { per_chapter: book || choices.per_chapter, ..choices.clone() };
  let sections = sections(&projects, &project, &grouping, &sentences);
  if sections.is_empty() {
    return Err(ExportError::Empty);
  }
  // Every speaker, for captions; their own files only when asked for.
  let speakers = project.speakers.clone();
  let per_speaker = choices.per_speaker && speakers.len() > 1 && !book;
  let folder = !book && (sections.len() > 1 || per_speaker);
  let name = if book { project.title.clone() } else { sections[0].name.clone() };
  let Some(path) = choose(&app, &name, &choices, folder).await else { return Ok(None) };
  let target = Target { path, folder };
  let pause = project.voice.pause;
  let work = {
    let choices = choices.clone();
    move || -> Result<(PathBuf, usize), ExportError> {
      if book {
        write_book(sections, &choices, pause, &target.path, &name)?;
        return Ok((target.path.clone(), 1));
      }
      let count = sections.len();
      let extension = choices.format.extension();
      let mut last = (target.path.clone(), 0);
      for (number, section) in sections.into_iter().enumerate() {
        let file = target.file(number, count, &section.name, extension);
        let (written, files) = write_section(section, &choices, pause, &file, &speakers, per_speaker)?;
        last = (written, last.1 + files);
      }
      Ok(last)
    }
  };
  let (written, files) = tauri::async_runtime::spawn_blocking(work).await.map_err(|_| ExportError::Output)??;
  let format = choices.format.label().to_string();
  if let Err(error) = projects.change(&id, |project| project.record_export(&format)) {
    log::warn!("export of project {id} not recorded: {error:?}");
  }
  if let Err(error) = app.opener().reveal_item_in_dir(&written) {
    log::warn!("export folder not shown: {error}");
  }
  Ok(Some(Exported { files }))
}

#[cfg(test)]
mod tests {
  use super::super::captions::CaptionFormat;
  use super::super::encode::{Format, Loudness};
  use super::*;
  use crate::projects::store::Settings;

  fn choices(range: Range, per_chapter: bool) -> ExportChoices {
    ExportChoices {
      format: Format::Wav,
      captions: Some(CaptionFormat::Srt),
      loudness: Loudness::Standard,
      bitrate: 192,
      range,
      chapter: 1,
      per_chapter,
      per_speaker: false,
      phrases: false,
      room_tone: false,
    }
  }

  fn project() -> (tempfile::TempDir, Projects, Project) {
    let dir = tempfile::tempdir().unwrap();
    let projects = Projects::new(dir.path().join("projects"), dir.path().to_path_buf()).unwrap();
    let voice = Settings { model: "kokoro".into(), voice: "af_heart".into(), speed: 1.0, pause: 1.0, steps: 0, delivery: None };
    let script = "Opening words.\n\nChapter One\n\nFirst. Second.\n\nChapter Two\n\nThird.";
    let mut project = projects.create(script, voice).unwrap();
    project.chapters = vec!["Chapter One".into(), "Chapter Two".into()];
    (dir, projects, project)
  }

  fn texts(project: &Project, groups: &[(String, Vec<usize>)]) -> Vec<(String, Vec<String>)> {
    groups
      .iter()
      .map(|(name, indexes)| (name.clone(), indexes.iter().map(|index| project.sentences[*index].text.clone()).collect()))
      .collect()
  }

  #[test]
  fn groups_by_range_and_chapter() {
    let (_dir, _projects, project) = project();
    let starts: Vec<usize> = project.chapter_starts().into_iter().map(|(index, _)| index).collect();
    assert_eq!(starts, [1, 4]);
    let whole = groups(&project, &choices(Range::Whole, false), &[]);
    assert_eq!(whole[0].1.len(), project.sentences.len());
    let chapter = groups(&project, &choices(Range::Chapter, false), &[]);
    assert_eq!(texts(&project, &chapter), [("Chapter Two".to_string(), vec!["Chapter Two".to_string(), "Third.".to_string()])]);
    let each = texts(&project, &groups(&project, &choices(Range::Whole, true), &[]));
    let names: Vec<&str> = each.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, [project.title.as_str(), "Chapter One", "Chapter Two"]);
    assert_eq!(each[1].1, ["Chapter One", "First.", "Second."]);
    let second = project.sentences[3].id;
    let selection = groups(&project, &choices(Range::Selection, false), &[second]);
    assert_eq!(texts(&project, &selection)[0].1, ["Second."]);
  }

  #[test]
  fn speaker_files_add_up_to_the_whole() {
    let rate = 1000;
    let stereo = vec![0.5f32; 3 * rate as usize * CHANNELS];
    let spans = [Span { id: 1, start_ms: 0, end_ms: 1000 }, Span { id: 2, start_ms: 1000, end_ms: 2000 }, Span { id: 3, start_ms: 2000, end_ms: 3000 }];
    let speakers = HashMap::from([(1, 7), (2, 8), (3, 7)]);
    let seven = only_speaker(&stereo, rate, &spans, &speakers, 7);
    let eight = only_speaker(&stereo, rate, &spans, &speakers, 8);
    assert_eq!(seven.len(), stereo.len());
    assert!(seven.iter().zip(&eight).zip(&stereo).all(|((a, b), whole)| (a + b - whole).abs() < f32::EPSILON));
    assert_eq!(seven[1500 * CHANNELS], 0.0);
    assert_eq!(eight[1500 * CHANNELS], 0.5);
    let target = Target { path: PathBuf::from("out"), folder: true };
    assert_eq!(target.file(0, 3, "Chapter One", "mp3"), PathBuf::from("out").join("01 Chapter One.mp3"));
    assert_eq!(target.file(0, 1, "Story", "mp3"), PathBuf::from("out").join("Story.mp3"));
  }

  #[test]
  fn counts_out_of_date_sentences_in_range_only() {
    let (_dir, projects, project) = project();
    // Nothing is rendered, so everything is out of date and there is nothing to export.
    assert_eq!(stale(&project, &choices(Range::Whole, false), &[]), project.sentences.len());
    assert_eq!(stale(&project, &choices(Range::Selection, false), &[project.sentences[0].id]), 1);
    assert!(sections(&projects, &project, &choices(Range::Whole, false), &[]).is_empty());
  }
}
