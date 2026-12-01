use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

use super::captions::{self, Cue};
use super::encode;
use super::error::ExportError;
use super::{ExportChoices, Range};
use crate::library::names;
use crate::projects::render::{Piece, join_files};
use crate::projects::store::{Project, Projects};

/// A file to write: its name, and the sentences in it.
#[derive(Debug, Clone, PartialEq)]
pub struct Section {
  pub name: String,
  pub pieces: Vec<Piece>,
  /// What each sentence's audio says, for captions, by sentence.
  pub texts: HashMap<u64, String>,
  /// Who says each sentence, once a project has speakers.
  pub speakers: HashMap<u64, String>,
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
  groups(project, choices, selected)
    .into_iter()
    .map(|(name, indexes)| {
      let mut section = Section { name, pieces: Vec::new(), texts: HashMap::new(), speakers: HashMap::new() };
      for index in indexes {
        let sentence = &project.sentences[index];
        let Some(key) = sentence.take.as_ref() else { continue };
        let Some(take) = project.takes.get(key).filter(|take| !take.silent) else { continue };
        let Ok(path) = projects.take_path(&project.id, key) else { continue };
        let pause_after = sentence.own.pause_after.unwrap_or_default();
        section.pieces.push((sentence.id, path, sentence.paragraph, pause_after));
        let text = if take.text.is_empty() { sentence.text.clone() } else { take.text.clone() };
        section.texts.insert(sentence.id, text);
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

/// Joins, levels, encodes and captions one file. Blocking.
fn write_section(section: Section, choices: &ExportChoices, pause: f32, path: &Path) -> Result<(), ExportError> {
  let (mono, rate, spans) = join_files(section.pieces, pause).map_err(|_| ExportError::Missing)?;
  let stereo = encode::prepare(&mono, rate, choices.loudness);
  drop(mono);
  encode::write(path, stereo, rate, choices.format, choices.bitrate, &section.name)?;
  if let Some(format) = choices.captions {
    let cues: Vec<Cue> = spans
      .iter()
      .flat_map(|span| {
        let text = section.texts.get(&span.id).cloned().unwrap_or_default();
        let speaker = section.speakers.get(&span.id).cloned();
        captions::split(Cue { start_ms: span.start_ms, end_ms: span.end_ms, text, speaker })
      })
      .collect();
    std::fs::write(path.with_extension(format.extension()), captions::write(format, &cues))?;
  }
  Ok(())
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
  let sections = sections(&projects, &project, &choices, &sentences);
  if sections.is_empty() {
    return Err(ExportError::Empty);
  }
  let folder = sections.len() > 1;
  let Some(target) = choose(&app, &sections[0].name, &choices, folder).await else { return Ok(None) };
  let pause = project.voice.pause;
  let extension = choices.format.extension();
  let files = sections.len();
  let work = {
    let choices = choices.clone();
    let target = target.clone();
    move || -> Result<PathBuf, ExportError> {
      let mut last = target.clone();
      for (number, section) in sections.into_iter().enumerate() {
        last = if folder {
          target.join(format!("{:02} {}.{extension}", number + 1, names::stem(&section.name)))
        } else {
          target.clone()
        };
        write_section(section, &choices, pause, &last)?;
      }
      Ok(last)
    }
  };
  let written = tauri::async_runtime::spawn_blocking(work).await.map_err(|_| ExportError::Output)??;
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
    }
  }

  fn project() -> (tempfile::TempDir, Projects, Project) {
    let dir = tempfile::tempdir().unwrap();
    let projects = Projects::new(dir.path().join("projects"), dir.path().to_path_buf()).unwrap();
    let voice = Settings { model: "kokoro".into(), voice: "af_heart".into(), speed: 1.0, pause: 1.0, steps: 0 };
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
  fn counts_out_of_date_sentences_in_range_only() {
    let (_dir, projects, project) = project();
    // Nothing is rendered, so everything is out of date and there is nothing to export.
    assert_eq!(stale(&project, &choices(Range::Whole, false), &[]), project.sentences.len());
    assert_eq!(stale(&project, &choices(Range::Selection, false), &[project.sentences[0].id]), 1);
    assert!(sections(&projects, &project, &choices(Range::Whole, false), &[]).is_empty());
  }
}
