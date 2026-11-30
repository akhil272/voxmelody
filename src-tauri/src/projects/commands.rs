use serde::{Deserialize, Serialize};
use tauri::ipc::Response;
use tauri::{AppHandle, Manager, State};

use super::store::{Own, OwnChange, Project, ProjectError, Projects, Settings, Span, Summary};
use crate::jobs::Submission;
use crate::library::store::Library;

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
}

impl From<&Project> for ProjectView {
  fn from(project: &Project) -> Self {
    let stale: Vec<usize> = project.out_of_date().into_iter().map(|(index, _)| index).collect();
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
}

pub fn setup(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
  app.manage(Projects::new(crate::models::commands::data_dir(app)?.join("projects"))?);
  Ok(())
}

fn check(request: &SaveRequest) -> Result<(), ProjectError> {
  let voice = &request.voice;
  let valid = crate::voice::commands::is_valid_voicing(&voice.model, voice.speed, voice.pause, voice.steps)
    && request.script.chars().count() <= crate::voice::commands::MAX_CHARACTERS;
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
    Some(id) => projects.change(id, |project| project.update(&request.script, request.voice.clone()))?.0,
    None if request.script.trim().is_empty() => return Ok(None),
    None => projects.create(&request.script, request.voice.clone())?,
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
