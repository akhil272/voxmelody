use std::path::PathBuf;

use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_dialog::{DialogExt, FileDialogBuilder, FilePath};

use super::error::LibraryError;
use super::store::{Kind, Library, NewRecording, Recording, SaveFolder};
use crate::audio::wav;
use crate::takes::Take;

const CHANGED_EVENT: &str = "library://changed";
/// Stays in the file, so anyone can tell how it was made.
const CLONED_COMMENT: &str = "AI-generated speech in a cloned voice, made with VoxMelody";
const DESIGNED_COMMENT: &str = "AI-generated speech in a designed voice, made with VoxMelody";
const FOLDER_NAME: &str = "VoxMelody";

/// Recordings are ordinary files in the Music folder, so they outlive the app.
fn audio_dir(app: &AppHandle) -> tauri::Result<PathBuf> {
  #[cfg(debug_assertions)]
  if std::env::var_os("VOXMELODY_DATA_DIR").is_some() {
    return Ok(crate::models::commands::data_dir(app)?.join("audio"));
  }
  let folder = app.path().audio_dir().or_else(|_| app.path().app_local_data_dir())?;
  Ok(folder.join(FOLDER_NAME))
}

pub fn setup(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
  app.manage(Library::new(crate::models::commands::data_dir(app)?, audio_dir(app)?)?);
  Ok(())
}

/// Runs file work off the async threads.
async fn run<T: Send + 'static>(
  library: &Library,
  work: impl FnOnce(&Library) -> Result<T, LibraryError> + Send + 'static,
) -> Result<T, LibraryError> {
  let library = library.clone();
  tauri::async_runtime::spawn_blocking(move || work(&library)).await.map_err(|_| LibraryError::Storage)?
}

/// Tells the page to read the library again.
pub fn changed(app: &AppHandle) {
  let _ = app.emit(CHANGED_EVENT, ());
}

/// A take that is ready for the library.
pub struct Finished<'a> {
  pub kind: Kind,
  pub title: &'a str,
  pub source: PathBuf,
  pub duration_ms: u64,
  pub peaks: Vec<f32>,
  /// True when it contains a cloned voice.
  pub cloned: bool,
  /// True when it contains a voice designed from a description.
  pub designed: bool,
  /// The model that made it; none for a mix.
  pub model: Option<String>,
  /// The project whose Current render it is.
  pub project: Option<String>,
}

/// Says inside the file that the speech is AI-generated, when it is in a voice from My Voices.
fn mark(source: &std::path::Path, cloned: bool, designed: bool) -> Result<(), LibraryError> {
  if cloned {
    wav::add_comment(source, CLONED_COMMENT)?;
  } else if designed {
    wav::add_comment(source, DESIGNED_COMMENT)?;
  }
  Ok(())
}

/// Keeps a finished take for good.
pub async fn keep(app: &AppHandle, finished: Finished<'_>) -> Result<Take, LibraryError> {
  let Finished { kind, source, duration_ms, peaks, cloned, designed, model, project, .. } = finished;
  let title = finished.title.to_string();
  let recording = run(&app.state::<Library>(), move |library| {
    mark(&source, cloned, designed)?;
    let new = NewRecording { kind, title: &title, source: &source, duration_ms, peaks, cloned, designed, model, project };
    library.add(new)
  })
  .await?;
  let _ = app.emit(CHANGED_EVENT, ());
  Ok(Take { id: recording.id, duration_ms: recording.duration_ms, peaks: recording.peaks })
}

/// Puts a project's Current render in the library: in place of `current` when it is still there.
pub async fn keep_current(app: &AppHandle, current: Option<u64>, finished: Finished<'_>) -> Result<Take, LibraryError> {
  let Some(id) = current else { return keep(app, finished).await };
  let Finished { kind, source, duration_ms, peaks, cloned, designed, model, project, .. } = finished;
  let title = finished.title.to_string();
  let replaced = run(&app.state::<Library>(), move |library| {
    mark(&source, cloned, designed)?;
    let new = |peaks, model, project| NewRecording {
      kind,
      title: &title,
      source: &source,
      duration_ms,
      peaks,
      cloned,
      designed,
      model,
      project,
    };
    match library.replace(id, new(peaks.clone(), model.clone(), project.clone())) {
      // The card was deleted on its own; the render becomes a new one.
      Err(LibraryError::Missing) => library.add(new(peaks, model, project)),
      result => result,
    }
  })
  .await?;
  let _ = app.emit(CHANGED_EVENT, ());
  Ok(Take { id: replaced.id, duration_ms: replaced.duration_ms, peaks: replaced.peaks })
}

/// Waits for a system dialog. `None` when the user closes it.
async fn choose(
  app: &AppHandle,
  open: impl FnOnce(FileDialogBuilder<tauri::Wry>, Box<dyn FnOnce(Option<FilePath>) + Send>),
) -> Result<Option<PathBuf>, LibraryError> {
  let (sender, receiver) = tokio::sync::oneshot::channel();
  let done = Box::new(move |file| {
    let _ = sender.send(file);
  });
  open(app.dialog().file().add_filter("WAV", &["wav"]), done);
  let Ok(Some(file)) = receiver.await else { return Ok(None) };
  file.into_path().map(Some).map_err(|_| LibraryError::Storage)
}

#[tauri::command]
pub async fn list_recordings(library: State<'_, Library>) -> Result<Vec<Recording>, LibraryError> {
  run(&library, |library| library.list()).await
}

/// Where a recording's audio is, so the page streams it from disk instead of holding it in memory.
/// Only this file is opened to the page.
#[tauri::command]
pub async fn recording_source(app: AppHandle, library: State<'_, Library>, id: u64) -> Result<PathBuf, LibraryError> {
  let (path, _) = run(&library, move |library| library.open(id)).await?;
  app.asset_protocol_scope().allow_file(&path).map_err(|_| LibraryError::Storage)?;
  Ok(path)
}

#[tauri::command]
pub async fn rename_recording(
  app: AppHandle,
  library: State<'_, Library>,
  id: u64,
  title: String,
) -> Result<(), LibraryError> {
  let name = title.clone();
  run(&library, move |library| library.rename(id, &name)).await?;
  // A project's card and the project share one title.
  for project in run(&library, move |library| library.projects_of(&[id])).await? {
    crate::projects::commands::rename_with(&app, &project, &title);
  }
  Ok(())
}

/// Deleting a project's card deletes the project and its takes too; a music take leaves its session.
async fn delete(app: &AppHandle, library: &Library, ids: Vec<u64>) -> Result<(), LibraryError> {
  let listed = ids.clone();
  let projects = run(library, move |library| library.projects_of(&listed)).await?;
  let deleted = ids.clone();
  let result = run(library, move |library| library.delete_many(&ids)).await;
  crate::projects::commands::delete_with(app, &projects);
  if let Err(error) = app.state::<crate::music::sessions::MusicSessions>().forget(&deleted) {
    log::warn!("music sessions kept deleted takes: {error:?}");
  }
  result
}

/// Deletes recordings as the Library's Delete does, for a project deleted in Voice Studio, and tells the Library.
pub async fn remove(app: &AppHandle, ids: Vec<u64>) -> Result<(), LibraryError> {
  let result = delete(app, &app.state::<Library>(), ids).await;
  let _ = app.emit(CHANGED_EVENT, ());
  result
}

/// Deletes recordings a music session let go of, and tells the Library.
pub async fn discard(app: &AppHandle, ids: Vec<u64>) -> Result<(), LibraryError> {
  if ids.is_empty() {
    return Ok(());
  }
  let result = run(&app.state::<Library>(), move |library| library.delete_many(&ids)).await;
  let _ = app.emit(CHANGED_EVENT, ());
  result
}

/// Recordings by id, for a music session's takes.
pub async fn find(app: &AppHandle, ids: Vec<u64>) -> Result<Vec<Recording>, LibraryError> {
  run(&app.state::<Library>(), move |library| library.find_many(&ids)).await
}

#[tauri::command]
pub async fn delete_recordings(app: AppHandle, library: State<'_, Library>, ids: Vec<u64>) -> Result<(), LibraryError> {
  delete(&app, &library, ids).await
}

/// Returns false when the user closes the save dialog.
#[tauri::command]
pub async fn export_recording(
  app: AppHandle,
  library: State<'_, Library>,
  id: u64,
  name: String,
) -> Result<bool, LibraryError> {
  let (source, _) = run(&library, move |library| library.open(id)).await?;
  let Some(mut target) = choose(&app, |dialog, done| dialog.set_file_name(name).save_file(done)).await? else {
    return Ok(false);
  };
  if target.extension().is_none() {
    target.set_extension("wav");
  }
  // Copying a file onto itself would empty it.
  if std::fs::canonicalize(&source).ok() != std::fs::canonicalize(&target).ok() {
    tokio::fs::copy(source, target).await?;
  }
  Ok(true)
}

/// Copies several recordings into a folder the person picks. Returns false when they close the picker.
#[tauri::command]
pub async fn export_recordings(app: AppHandle, library: State<'_, Library>, ids: Vec<u64>) -> Result<bool, LibraryError> {
  let Some(folder) = pick_folder(&app).await? else { return Ok(false) };
  run(&library, move |library| library.export_many(&ids, &folder)).await?;
  Ok(true)
}

/// Waits for the system folder picker. `None` when the user closes it.
async fn pick_folder(app: &AppHandle) -> Result<Option<PathBuf>, LibraryError> {
  let (sender, receiver) = tokio::sync::oneshot::channel();
  app.dialog().file().pick_folder(move |folder| {
    let _ = sender.send(folder);
  });
  let Ok(Some(folder)) = receiver.await else { return Ok(None) };
  folder.into_path().map(Some).map_err(|_| LibraryError::Storage)
}

/// The path comes from the system file picker, never from the page.
#[tauri::command]
pub async fn relink_recording(app: AppHandle, library: State<'_, Library>, id: u64) -> Result<bool, LibraryError> {
  let Some(path) = choose(&app, |dialog, done| dialog.pick_file(done)).await? else { return Ok(false) };
  run(&library, move |library| library.relink(id, &path)).await?;
  Ok(true)
}

#[tauri::command]
pub async fn save_folder(library: State<'_, Library>) -> Result<SaveFolder, LibraryError> {
  run(&library, |library| Ok(library.save_folder())).await
}

/// Returns false when the user closes the folder picker. The path comes from the picker, never from the page.
#[tauri::command]
pub async fn change_save_folder(app: AppHandle, library: State<'_, Library>) -> Result<bool, LibraryError> {
  let Some(folder) = pick_folder(&app).await? else { return Ok(false) };
  run(&library, move |library| library.set_save_folder(Some(&folder))).await?;
  Ok(true)
}

#[tauri::command]
pub async fn restore_save_folder(library: State<'_, Library>) -> Result<(), LibraryError> {
  run(&library, |library| library.set_save_folder(None)).await
}
