use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};

use super::store::{Project, ProjectError, Projects, Settings, Summary};
use crate::jobs::Submission;
use crate::library::store::Library;

/// A project as Voice Studio shows it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectView {
  #[serde(flatten)]
  pub summary: Summary,
  pub script: String,
  pub voice: Settings,
  pub named: bool,
}

impl From<&Project> for ProjectView {
  fn from(project: &Project) -> Self {
    Self { summary: project.summary(), script: project.script.clone(), voice: project.voice.clone(), named: project.named }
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

#[tauri::command]
pub async fn list_projects(projects: State<'_, Projects>) -> Result<Vec<Summary>, ProjectError> {
  Ok(projects.list())
}

/// Queues rendering of whatever is out of date and returns the job.
#[tauri::command]
pub fn render_project(app: AppHandle, id: String) -> Result<u64, String> {
  crate::jobs::commands::submit(&app, Submission::Project, serde_json::json!({ "project": id }))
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
