use serde::{Deserialize, Serialize};
use tauri::ipc::Response;
use tauri::{AppHandle, Emitter, Manager, State};

use super::render::{Piece, Start, join_files};
use super::speakers::{NewSpeaker, Speaker, SpeakerChange};
use super::store::{Change, Mode, Own, OwnChange, Project, ProjectError, Projects, Settings, Span, Summary};
use super::words::{self, Rule};
use crate::audio::wav;
use crate::jobs::Submission;
use crate::library::store::Library;
use crate::voice::voices;

/// A project can hold this many characters; it renders a sentence at a time.
pub const MAX_PROJECT_CHARACTERS: usize = 500_000;
/// Try 3 asks for this many.
const MAX_NEW_TAKES: u32 = 3;
/// New take on more sentences than this at once is refused.
const MAX_TAKE_SENTENCES: usize = 50;

/// A sentence as the editor shows it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SentenceView {
  pub id: u64,
  pub text: String,
  pub paragraph: bool,
  /// Its audio does not match its text and settings.
  pub out_of_date: bool,
  /// The last render of it failed; it waits for Retry.
  pub failed: bool,
  /// Its take, to play on its own; none before its first render.
  pub take: Option<String>,
  pub duration_ms: u64,
  pub peaks: Vec<f32>,
  pub own: Own,
  /// How many takes it has to choose from.
  pub take_count: usize,
  /// Its voice reads differently each time, so New take is offered.
  pub new_take: bool,
  /// Who says it, once the project has speakers.
  pub speaker: Option<u32>,
  /// How its voice can say it, for expressive voices.
  pub delivery: Option<crate::models::manifest::DeliveryOptions>,
  /// Its voice's pace can be set.
  pub speed: bool,
  /// What the listening check found that may not match the script; none when it sounds right or is marked OK.
  pub flag: Option<crate::listening::Flag>,
  /// When each of its words is said in its take, once heard; empty otherwise.
  pub words: Vec<crate::listening::WordTime>,
}

/// One of a sentence's takes, as the take list shows it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TakeView {
  pub key: String,
  /// Counted from the oldest, from 1.
  pub number: usize,
  pub duration_ms: u64,
  pub created_ms: u64,
  pub in_use: bool,
  pub keep: bool,
  pub silent: bool,
  /// What it says; differs from the sentence when the text was edited since.
  pub text: String,
  /// How it was spoken; none for takes made before this was recorded.
  pub settings: Option<Settings>,
  /// Made by New take or Try 3, not by a change.
  pub retake: bool,
  /// For a take cut from a conversation, the lines it was spoken with, counted from 1.
  #[serde(skip_serializing_if = "Option::is_none")]
  pub lines: Option<[usize; 2]>,
}

/// A version as the Versions list shows it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionView {
  pub id: u64,
  pub created_ms: u64,
  pub change: Change,
  pub exported: bool,
  /// Every take it used is still there, so it can be played and restored.
  pub available: bool,
  /// Matches the project as it is now.
  pub current: bool,
}

/// The delivery choices of a model, for expressive voices.
fn delivery_options(model: &str) -> Option<crate::models::manifest::DeliveryOptions> {
  crate::models::manifest::find(model)?.voice.as_ref()?.delivery.clone()
}

/// A project as Voice Studio shows it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectView {
  #[serde(flatten)]
  pub summary: Summary,
  pub script: String,
  pub voice: Settings,
  pub named: bool,
  pub sentences: Vec<SentenceView>,
  /// Where each sentence sits in the Current render.
  pub spans: Vec<Span>,
  /// Chapter headings found in the script, in order.
  pub chapters: Vec<String>,
  /// The choices of the last export.
  pub export: Option<crate::export::ExportChoices>,
  pub speakers: Vec<Speaker>,
  /// The offer to set up speakers was answered.
  pub dialogue_dismissed: bool,
  /// Speakers' lines are spoken together as a conversation.
  pub natural: bool,
}

impl From<&Project> for ProjectView {
  fn from(project: &Project) -> Self {
    // A set, since long projects have thousands of sentences.
    let stale: std::collections::HashSet<usize> = project.out_of_date().into_iter().map(|(index, _)| index).collect();
    let sentences = project
      .sentences
      .iter()
      .enumerate()
      .map(|(index, sentence)| {
        let take = sentence.take.as_ref().and_then(|key| project.takes.get(key));
        SentenceView {
          id: sentence.id,
          text: sentence.text.clone(),
          paragraph: sentence.paragraph,
          out_of_date: stale.contains(&index),
          failed: sentence.failed.is_some(),
          take: sentence.take.clone().filter(|_| take.is_some_and(|take| !take.silent)),
          duration_ms: take.map_or(0, |take| take.duration_ms),
          peaks: take.map(|take| take.peaks.clone()).unwrap_or_default(),
          own: sentence.own.clone(),
          take_count: project.takes_of(sentence.id).len(),
          new_take: varies(&project.settings_of(sentence).model) || (project.in_conversation() && sentence.own.locked.is_none()),
          speaker: sentence.speaker,
          // A conversation is spoken as a whole, so its lines take no delivery of their own.
          delivery: if project.in_conversation() && sentence.own.locked.is_none() {
            None
          } else {
            delivery_options(&project.settings_of(sentence).model)
          },
          speed: crate::models::manifest::find(&project.settings_of(sentence).model)
            .and_then(|pack| pack.voice.as_ref())
            .is_none_or(|voice| voice.speed),
          // Both describe the take it plays, so neither applies while the text waits for a new one.
          flag: (!stale.contains(&index)).then(|| sentence.flag(&project.takes).map(crate::listening::Flag::from)).flatten(),
          words: take
            .filter(|take| !stale.contains(&index) && take.text == sentence.text)
            .and_then(|take| take.heard.as_ref())
            .map(|heard| heard.words.clone())
            .unwrap_or_default(),
        }
      })
      .collect();
    Self {
      summary: project.summary(),
      script: project.script.clone(),
      voice: project.voice.clone(),
      named: project.named,
      sentences,
      spans: project.current_render.as_ref().map(|current| current.spans.clone()).unwrap_or_default(),
      chapters: project.chapter_starts().into_iter().map(|(_, title)| title).collect(),
      export: project.export.clone(),
      speakers: project.speakers.clone(),
      dialogue_dismissed: project.dialogue_dismissed,
      natural: project.natural,
    }
  }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveRequest {
  /// None for a project that has not been saved yet.
  pub id: Option<String>,
  pub script: String,
  pub voice: Settings,
  /// Set on creation, or when the user switches between Quick Voice and Studio.
  #[serde(default)]
  pub mode: Option<Mode>,
}

pub fn setup(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
  let data = crate::models::commands::data_dir(app)?;
  app.manage(Projects::new(data.join("projects"), data)?);
  Ok(())
}

fn check(request: &SaveRequest) -> Result<(), ProjectError> {
  let voice = &request.voice;
  let valid = crate::voice::commands::is_valid_voicing(&voice.model, voice.speed, voice.pause, voice.steps)
    && request.script.chars().count() <= MAX_PROJECT_CHARACTERS;
  if valid { Ok(()) } else { Err(ProjectError::Storage) }
}

/// Opens a project, or the last one when no id is given. Takes left from earlier edits are removed.
#[tauri::command]
pub async fn open_project(projects: State<'_, Projects>, id: Option<String>) -> Result<Option<ProjectView>, ProjectError> {
  let Some(id) = id.or_else(|| projects.last()) else { return Ok(None) };
  projects.prune(&id)?;
  let project = projects.load(&id)?;
  projects.set_last(Some(&id));
  Ok(Some(ProjectView::from(&project)))
}

/// Saves the script and voice; a new project is created on its first words.
#[tauri::command]
pub async fn save_project(projects: State<'_, Projects>, request: SaveRequest) -> Result<Option<ProjectView>, ProjectError> {
  check(&request)?;
  let project = match &request.id {
    Some(id) => {
      projects
        .change(id, |project| {
          if let Some(mode) = request.mode {
            project.mode = mode;
          }
          project.update(&request.script, request.voice.clone());
        })?
        .0
    }
    None if request.script.trim().is_empty() => return Ok(None),
    None => {
      let created = projects.create(&request.script, request.voice.clone())?;
      match request.mode {
        Some(mode) if mode != created.mode => projects.change(&created.id, |project| project.mode = mode)?.0,
        _ => created,
      }
    }
  };
  projects.set_last(Some(&project.id));
  Ok(Some(ProjectView::from(&project)))
}

/// Starts a new, empty project; it is created by its first save.
#[tauri::command]
pub async fn new_project(projects: State<'_, Projects>, previous: Option<String>) -> Result<(), ProjectError> {
  if let Some(previous) = previous {
    // A project that is gone needs no tidying.
    let _ = projects.prune(&previous);
  }
  projects.set_last(None);
  Ok(())
}

/// Renames a project and its Library card.
#[tauri::command]
pub async fn rename_project(
  projects: State<'_, Projects>,
  library: State<'_, Library>,
  id: String,
  title: String,
) -> Result<ProjectView, ProjectError> {
  let (project, renamed) = projects.change(&id, |project| project.rename(&title))?;
  if !renamed {
    return Err(ProjectError::Storage);
  }
  if let Some(current) = &project.current_render {
    let _ = library.rename(current.library_id, &project.title);
  }
  Ok(ProjectView::from(&project))
}

/// A project as it is now, without tidying its takes.
#[tauri::command]
pub async fn read_project(projects: State<'_, Projects>, id: String) -> Result<ProjectView, ProjectError> {
  Ok(ProjectView::from(&projects.load(&id)?))
}

/// Changes the voice, speed, pause after or lock of some sentences.
#[tauri::command]
pub async fn change_sentences(
  projects: State<'_, Projects>,
  id: String,
  ids: Vec<u64>,
  change: OwnChange,
) -> Result<ProjectView, ProjectError> {
  let valid_speed = change.speed.flatten().is_none_or(|speed| crate::voice::commands::is_valid_voicing("voice", speed, 1.0, 0));
  let valid_pause = change.pause_after.flatten().is_none_or(|pause| (-1.0..=5.0).contains(&pause));
  let valid_voice = change.voice.as_ref().and_then(Option::as_ref).is_none_or(|voice| {
    crate::models::manifest::find(&voice.model).is_some_and(|pack| pack.voice.is_some())
  });
  if !(valid_speed && valid_pause && valid_voice) {
    return Err(ProjectError::Storage);
  }
  Ok(ProjectView::from(&projects.change(&id, |project| project.change_own(&ids, &change))?.0))
}

/// Lets failed sentences render again; no ids means every one.
#[tauri::command]
pub async fn retry_sentences(projects: State<'_, Projects>, id: String, ids: Vec<u64>) -> Result<ProjectView, ProjectError> {
  Ok(ProjectView::from(&projects.change(&id, |project| project.retry(&ids))?.0))
}

/// One sentence's take, to play on its own.
#[tauri::command]
pub async fn read_sentence_take(projects: State<'_, Projects>, id: String, key: String) -> Result<Response, ProjectError> {
  let path = projects.take_path(&id, &key)?;
  Ok(Response::new(tokio::fs::read(path).await.map_err(|_| ProjectError::Missing)?))
}

#[tauri::command]
pub async fn list_projects(projects: State<'_, Projects>) -> Result<Vec<Summary>, ProjectError> {
  Ok(projects.list())
}

/// Queues rendering of whatever is out of date and returns the job. `interactive` is for a few
/// edited sentences someone is waiting to hear; they go ahead of longer renders.
#[tauri::command]
pub fn render_project(app: AppHandle, id: String, interactive: bool) -> Result<u64, String> {
  let request = serde_json::json!({ "project": id, "interactive": interactive });
  crate::jobs::commands::submit(&app, Submission::Project, request)
}

fn varies(model: &str) -> bool {
  crate::models::manifest::find(model).is_some_and(|pack| voices::varies_each_take(pack))
}

/// A sentence's takes, oldest first.
#[tauri::command]
pub async fn list_takes(projects: State<'_, Projects>, id: String, sentence: u64) -> Result<Vec<TakeView>, ProjectError> {
  let project = projects.load(&id)?;
  let in_use = project.sentences.iter().find(|item| item.id == sentence).and_then(|item| item.take.clone());
  Ok(
    project
      .takes_of(sentence)
      .into_iter()
      .enumerate()
      .map(|(index, (key, take))| TakeView {
        key: key.to_string(),
        number: index + 1,
        duration_ms: take.duration_ms,
        created_ms: take.created_ms,
        in_use: in_use.as_deref() == Some(key),
        keep: take.keep,
        silent: take.silent,
        text: take.text.clone(),
        settings: take.settings.clone(),
        retake: take.run > 0,
        lines: take.window.as_ref().and_then(|window| {
          let line = |id: u64| project.sentences.iter().position(|sentence| sentence.id == id).map(|index| index + 1);
          Some([line(window.first)?, line(window.last)?])
        }),
      })
      .collect(),
  )
}

/// Plays one of a sentence's takes, bringing back the settings it was made with.
#[tauri::command]
pub async fn choose_take(projects: State<'_, Projects>, id: String, sentence: u64, key: String) -> Result<ProjectView, ProjectError> {
  let (project, chosen) = projects.change(&id, |project| project.choose(sentence, &key))?;
  if chosen { Ok(ProjectView::from(&project)) } else { Err(ProjectError::Missing) }
}

/// Removes a take from a sentence's list; the one in use cannot be removed.
#[tauri::command]
pub async fn remove_take(projects: State<'_, Projects>, id: String, sentence: u64, key: String) -> Result<ProjectView, ProjectError> {
  let (project, removed) = projects.change(&id, |project| project.remove_take(sentence, &key))?;
  if removed { Ok(ProjectView::from(&project)) } else { Err(ProjectError::Missing) }
}

/// Marks a take Keep, so tidying never removes it.
#[tauri::command]
pub async fn keep_take(projects: State<'_, Projects>, id: String, key: String, keep: bool) -> Result<ProjectView, ProjectError> {
  let (project, found) = projects.change(&id, |project| project.keep_take(&key, keep))?;
  if found { Ok(ProjectView::from(&project)) } else { Err(ProjectError::Missing) }
}

/// The takes as pieces to join, leaving out silent and missing ones.
fn pieces(projects: &Projects, project: &Project, takes: impl IntoIterator<Item = (u64, String, Start, f32)>) -> Vec<Piece> {
  takes
    .into_iter()
    .filter(|(_, key, _, _)| project.takes.get(key).is_some_and(|take| !take.silent))
    .filter_map(|(id, key, start, pause_after)| Some((id, projects.take_path(&project.id, &key).ok()?, start, pause_after)))
    .filter(|(_, path, _, _)| path.exists())
    .collect()
}

/// Joins pieces into a mono WAV in memory.
async fn joined(pieces: Vec<Piece>, pause: f32) -> Result<(Vec<u8>, Vec<Span>), ProjectError> {
  let work = move || -> Result<(Vec<u8>, Vec<Span>), ProjectError> {
    let (mono, rate, spans) = join_files(pieces, pause).map_err(|_| ProjectError::Missing)?;
    Ok((wav::mono(&mono, rate)?, spans))
  };
  tauri::async_runtime::spawn_blocking(work).await.map_err(|_| ProjectError::Storage)?
}

/// One take, with the sentences either side when `context` is set. The first 16 bytes are where
/// the take starts and ends in the clip, in milliseconds as little-endian u64; the WAV follows.
#[tauri::command]
pub async fn read_take_clip(
  projects: State<'_, Projects>,
  id: String,
  sentence: u64,
  key: String,
  context: bool,
) -> Result<Response, ProjectError> {
  let project = projects.load(&id)?;
  let index = project.sentences.iter().position(|item| item.id == sentence).ok_or(ProjectError::Missing)?;
  let range = if context { index.saturating_sub(1)..=(index + 1).min(project.sentences.len() - 1) } else { index..=index };
  let turns = project.turns();
  let takes = project.sentences[range.clone()].iter().zip(range).filter_map(|(item, at)| {
    let take = if item.id == sentence { Some(key.clone()) } else { item.take.clone() };
    let start = project.start_of(at, &turns);
    Some((item.id, take?, start, item.own.pause_after.unwrap_or_default()))
  });
  let pieces = pieces(&projects, &project, takes);
  if !pieces.iter().any(|(item, _, _, _)| *item == sentence) {
    return Err(ProjectError::Missing);
  }
  let (data, spans) = joined(pieces, project.voice.pause).await?;
  let span = spans.iter().find(|span| span.id == sentence).ok_or(ProjectError::Missing)?;
  let mut clip = Vec::with_capacity(data.len() + 16);
  clip.extend(span.start_ms.to_le_bytes());
  clip.extend(span.end_ms.to_le_bytes());
  clip.extend(data);
  Ok(Response::new(clip))
}

/// Queues new readings of some sentences: one plays at once, more wait to be compared.
#[tauri::command]
pub fn new_takes(app: AppHandle, id: String, sentences: Vec<u64>, count: u32) -> Result<u64, String> {
  if sentences.is_empty() || sentences.len() > MAX_TAKE_SENTENCES || !(1..=MAX_NEW_TAKES).contains(&count) {
    return Err("request".into());
  }
  let request = serde_json::json!({ "project": id, "interactive": true, "takes": { "sentences": sentences, "count": count } });
  crate::jobs::commands::submit(&app, Submission::Project, request)
}

/// The project's versions, newest first.
#[tauri::command]
pub async fn list_versions(projects: State<'_, Projects>, id: String) -> Result<Vec<VersionView>, ProjectError> {
  let project = projects.load(&id)?;
  let now: Vec<Option<&String>> = project.sentences.iter().map(|sentence| sentence.take.as_ref()).collect();
  let newest = project.versions.last().map(|version| version.id);
  Ok(
    project
      .versions
      .iter()
      .rev()
      .map(|version| {
        let takes: Vec<Option<&String>> = version.sentences.iter().map(|kept| kept.take.as_ref()).collect();
        VersionView {
          id: version.id,
          created_ms: version.created_ms,
          change: version.change.clone(),
          exported: version.exported,
          available: takes.iter().flatten().all(|key| project.takes.contains_key(*key)),
          current: Some(version.id) == newest && version.script == project.script && takes == now,
        }
      })
      .collect(),
  )
}

/// A version joined as it sounded, to play before restoring it.
#[tauri::command]
pub async fn read_version_audio(projects: State<'_, Projects>, id: String, version: u64) -> Result<Response, ProjectError> {
  let project = projects.load(&id)?;
  let version = project.versions.iter().find(|item| item.id == version).ok_or(ProjectError::Missing)?;
  let turns = super::speakers::turns(version.sentences.iter().map(|kept| (kept.id, kept.paragraph, kept.speaker)));
  let takes = version.sentences.iter().filter_map(|kept| {
    let start = Start::of(kept.paragraph, turns.contains(&kept.id));
    Some((kept.id, kept.take.clone()?, start, kept.own.pause_after.unwrap_or_default()))
  });
  let pieces = pieces(&projects, &project, takes);
  if pieces.is_empty() {
    return Err(ProjectError::Missing);
  }
  Ok(Response::new(joined(pieces, version.voice.pause).await?.0))
}

/// Brings back a version as a new one. The project as it was stays in the list.
#[tauri::command]
pub async fn restore_version(projects: State<'_, Projects>, id: String, version: u64) -> Result<ProjectView, ProjectError> {
  let (project, restored) = projects.change(&id, |project| project.restore(version))?;
  if restored { Ok(ProjectView::from(&project)) } else { Err(ProjectError::Missing) }
}

/// Where a word applies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Scope {
  Project,
  All,
}

/// The words a project uses, and those for every project.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WordsView {
  pub project: Vec<Rule>,
  pub all: Vec<Rule>,
}

#[tauri::command]
pub async fn list_words(projects: State<'_, Projects>, id: Option<String>) -> Result<WordsView, ProjectError> {
  let project = match id {
    Some(id) => projects.load(&id)?.words,
    None => Vec::new(),
  };
  Ok(WordsView { project, all: projects.words.load() })
}

/// The project as its words now say it, with sentences whose take for that exists playing it.
fn reread(projects: &Projects, id: Option<&str>) -> Result<Option<ProjectView>, ProjectError> {
  let Some(id) = id else { return Ok(None) };
  let (project, ()) = projects.change(id, Project::follow_takes)?;
  Ok(Some(ProjectView::from(&project)))
}

/// Saves how a word is said, in this project or every one. `previous` is the word being edited;
/// the same word in the other list is removed, so the new one applies.
#[tauri::command]
pub async fn save_word(
  projects: State<'_, Projects>,
  id: Option<String>,
  rule: Rule,
  scope: Scope,
  previous: Option<String>,
) -> Result<Option<ProjectView>, ProjectError> {
  if !rule.is_valid() || (scope == Scope::Project && id.is_none()) {
    return Err(ProjectError::Storage);
  }
  let rule = Rule { word: rule.word.trim().to_string(), say: rule.say.trim().to_string(), ..rule };
  let old = previous.map(|word| Rule { word, say: String::new(), match_case: false });
  let forget = |list: &mut Vec<Rule>| {
    list.retain(|other| !other.same_word(&rule) && old.as_ref().is_none_or(|old| !other.same_word(old)));
  };
  let saved = projects.words.change(|all| {
    forget(all);
    scope == Scope::Project || words::put(all, rule.clone())
  })?;
  if let Some(id) = &id {
    let (_, kept) = projects.change(id, |project| {
      forget(&mut project.words);
      scope == Scope::All || words::put(&mut project.words, rule.clone())
    })?;
    if !kept {
      return Err(ProjectError::Storage);
    }
  }
  if !saved {
    return Err(ProjectError::Storage);
  }
  reread(&projects, id.as_deref())
}

#[tauri::command]
pub async fn remove_word(
  projects: State<'_, Projects>,
  id: Option<String>,
  word: String,
  scope: Scope,
) -> Result<Option<ProjectView>, ProjectError> {
  let rule = Rule { word, say: String::new(), match_case: false };
  match (scope, &id) {
    (Scope::All, _) => projects.words.change(|all| all.retain(|other| !other.same_word(&rule)))?,
    (Scope::Project, Some(id)) => projects.change(id, |project| project.words.retain(|other| !other.same_word(&rule))).map(|_| ())?,
    (Scope::Project, None) => return Err(ProjectError::Missing),
  }
  reread(&projects, id.as_deref())
}

/// Renders one sentence with a word said the new way, before it is saved, as a preview.
#[tauri::command]
pub fn hear_word(app: AppHandle, id: String, sentence: u64, rule: Rule) -> Result<u64, String> {
  if !rule.is_valid() {
    return Err("request".into());
  }
  let project = app.state::<Projects>().load(&id).map_err(|_| "request".to_string())?;
  let found = project.sentences.iter().find(|item| item.id == sentence).ok_or("request")?;
  let settings = project.settings_of(found);
  let text = words::apply(&found.text, &[std::slice::from_ref(&rule), &project.words, &project.common]);
  let request = serde_json::json!({
    "text": text,
    "model": settings.model,
    "voice": settings.voice,
    "speed": settings.speed,
    "preview": true,
    "pause": 1.0,
    "threads": 0,
    "steps": settings.steps,
  });
  crate::jobs::commands::submit(&app, Submission::Speech, request)
}

/// Most chapter markers a project keeps.
const MAX_CHAPTERS: usize = 10_000;

/// Keeps the headings of an imported script as chapter markers, replacing or adding to them.
#[tauri::command]
pub async fn set_chapters(projects: State<'_, Projects>, id: String, chapters: Vec<String>, add: bool) -> Result<(), ProjectError> {
  projects.change(&id, |project| {
    if !add {
      project.chapters.clear();
    }
    let room = MAX_CHAPTERS.saturating_sub(project.chapters.len());
    project.chapters.extend(chapters.into_iter().map(|chapter| chapter.trim().to_string()).filter(|chapter| !chapter.is_empty()).take(room));
    project.retitle();
  })?;
  Ok(())
}

/// Adds a speaker with a voice; the first adds the project's own voice as `narrator` too.
#[tauri::command]
pub async fn add_speaker(
  projects: State<'_, Projects>,
  id: String,
  name: String,
  narrator: String,
  model: String,
  voice: String,
) -> Result<ProjectView, ProjectError> {
  let (project, added) = projects.change(&id, |project| project.add_speaker(&name, &narrator, &model, &voice))?;
  if added.is_some() { Ok(ProjectView::from(&project)) } else { Err(ProjectError::Storage) }
}

/// Renames a speaker or changes their voice or speed; their lines follow.
#[tauri::command]
pub async fn change_speaker(
  projects: State<'_, Projects>,
  id: String,
  speaker: u32,
  change: SpeakerChange,
) -> Result<ProjectView, ProjectError> {
  let (project, changed) = projects.change(&id, |project| project.change_speaker(speaker, &change))?;
  if changed { Ok(ProjectView::from(&project)) } else { Err(ProjectError::Storage) }
}

/// Removes a speaker and gives their lines to another.
#[tauri::command]
pub async fn remove_speaker(projects: State<'_, Projects>, id: String, speaker: u32, to: u32) -> Result<ProjectView, ProjectError> {
  let (project, removed) = projects.change(&id, |project| project.remove_speaker(speaker, to))?;
  if removed { Ok(ProjectView::from(&project)) } else { Err(ProjectError::Storage) }
}

/// Gives the paragraphs of these sentences to a speaker.
#[tauri::command]
pub async fn set_speaker(projects: State<'_, Projects>, id: String, ids: Vec<u64>, speaker: u32) -> Result<ProjectView, ProjectError> {
  let (project, set) = projects.change(&id, |project| project.set_speaker(&ids, speaker))?;
  if set { Ok(ProjectView::from(&project)) } else { Err(ProjectError::Storage) }
}

/// Replaces a labelled script with its lines and sets up a speaker for each name.
#[tauri::command]
pub async fn set_up_dialogue(
  projects: State<'_, Projects>,
  id: String,
  script: String,
  speakers: Vec<NewSpeaker>,
  paragraphs: Vec<usize>,
) -> Result<ProjectView, ProjectError> {
  if script.chars().count() > MAX_PROJECT_CHARACTERS {
    return Err(ProjectError::Storage);
  }
  let (project, done) = projects.change(&id, |project| project.set_up_dialogue(&script, &speakers, &paragraphs))?;
  if done { Ok(ProjectView::from(&project)) } else { Err(ProjectError::Storage) }
}

/// Turns Natural conversation on or off. Each sentence plays the take it already has for the new
/// way, where there is one; the rest render on the next Generate.
#[tauri::command]
pub async fn set_natural(app: AppHandle, projects: State<'_, Projects>, id: String, on: bool) -> Result<(), ProjectError> {
  projects.change(&id, |project| {
    project.natural = on;
    project.follow_takes();
  })?;
  let _ = app.emit(super::render::CHANGED_EVENT, &id);
  Ok(())
}

/// The offer to set up speakers is not shown again for this project.
#[tauri::command]
pub async fn dismiss_dialogue(projects: State<'_, Projects>, id: String) -> Result<(), ProjectError> {
  projects.change(&id, |project| project.dialogue_dismissed = true)?;
  Ok(())
}

/// Seconds a voice takes per character at normal speed, once it has spoken here.
#[tauri::command]
pub fn speaking_rate(speeds: State<'_, crate::jobs::speeds::Speeds>, model: String, voice: String) -> Option<f64> {
  speeds.rate(&crate::jobs::speeds::speaking_key(&model, &voice))
}

/// Deletes the projects of recordings deleted from the Library.
pub fn delete_with(app: &AppHandle, ids: &[String]) {
  let projects = app.state::<Projects>();
  for id in ids {
    if let Err(error) = projects.delete(id) {
      log::warn!("project {id} not deleted: {error:?}");
    }
    if projects.last().as_deref() == Some(id) {
      projects.set_last(None);
    }
  }
}

/// Keeps a project's title in step when its Library card is renamed.
pub fn rename_with(app: &AppHandle, id: &str, title: &str) {
  let _ = app.state::<Projects>().change(id, |project| project.rename(title));
}

/// Reads a DOCX or EPUB book sent as the request's bytes, named in the `name` header.
#[tauri::command]
pub async fn read_document(request: tauri::ipc::Request<'_>) -> Result<super::documents::Document, super::documents::DocumentError> {
  use super::documents::{self, DocumentError};
  let name = request.headers().get("name").and_then(|value| value.to_str().ok()).unwrap_or_default().to_string();
  let tauri::ipc::InvokeBody::Raw(data) = request.body() else { return Err(DocumentError::Unreadable) };
  if data.len() > documents::MAX_BYTES {
    return Err(DocumentError::TooLarge);
  }
  let data = data.clone();
  tauri::async_runtime::spawn_blocking(move || documents::read(&name, data)).await.map_err(|_| DocumentError::Unreadable)?
}
