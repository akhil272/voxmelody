//! What the page asks of the listening check.

use tauri::{AppHandle, Emitter, Manager, State};

use crate::projects::store::{ProjectError, Projects};

const CHANGED_EVENT: &str = "projects://changed";
/// Tries in all, the first render included, before a flagged sentence is left to the person.
pub const MAX_TRIES: usize = 3;

/// Marks flagged sentences as fine; they are not flagged again until their text changes.
#[tauri::command]
pub async fn mark_fine(app: AppHandle, projects: State<'_, Projects>, id: String, sentences: Vec<u64>) -> Result<(), ProjectError> {
  projects.change(&id, |project| {
    for sentence in project.sentences.iter_mut().filter(|sentence| sentences.contains(&sentence.id)) {
      sentence.fine = Some(sentence.text.clone());
    }
  })?;
  let _ = app.emit(CHANGED_EVENT, &id);
  Ok(())
}

/// Hears the project's takes that have not been heard yet, when the computer is free.
#[tauri::command]
pub fn listen_project(app: AppHandle, id: String) {
  app.state::<super::listener::Listener>().schedule(&id);
}

/// With Try again automatically on, a flagged sentence whose voice reads differently each time
/// gets one more take, until it has three.
pub fn retry(app: &AppHandle, id: &str, key: &str) {
  if !crate::preferences::read(app).retry_misread {
    return;
  }
  let Ok(project) = app.state::<Projects>().load(id) else { return };
  let Some(sentence) = project.sentences.iter().find(|sentence| sentence.take.as_deref() == Some(key)) else { return };
  if sentence.flag(&project.takes).is_none() {
    return;
  }
  let settings = project.settings_of(sentence);
  let varies = crate::models::manifest::find(&settings.model).is_some_and(|pack| crate::voice::voices::varies_each_take(pack));
  let base = project.takes.get(key).map_or(key, |take| if take.base.is_empty() { key } else { take.base.as_str() });
  let tries = project.takes_of(sentence.id).iter().filter(|(other, take)| *other == base || take.base == base).count();
  if varies
    && tries < MAX_TRIES
    && let Err(code) = crate::projects::commands::new_takes(app.clone(), id.to_string(), vec![sentence.id], 1)
  {
    log::warn!("sentence {} not tried again: {code}", sentence.id);
  }
}
