//! Rendering with the window closed: the close choice, the tray or menu bar icon,
//! the notification when the last job ends, and keeping the computer awake.

use std::collections::HashSet;
use std::sync::Mutex;

use serde::Deserialize;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, CloseRequestApi, Emitter, Manager, Window, Wry};
use tauri_plugin_notification::NotificationExt;
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};

use crate::jobs::queue::{Job, JobKind, JobState, Queue};
use crate::listening::listener::Listener;
use crate::power::KeepAwake;
use crate::preferences::{self, CloseAction};
use crate::voice::engine::VoiceEngine;

const WINDOW: &str = "main";
const TRAY: &str = "main";
const CLOSE_EVENT: &str = "app://close-requested";
const ACTIVITY_EVENT: &str = "activity://open";
const OPEN: &str = "open";
const PROGRESS: &str = "progress";
const CANCEL: &str = "cancel";
const QUIT: &str = "quit";
const DONE: &str = "{done}";
const TOTAL: &str = "{total}";
const TITLE: &str = "{title}";

/// Text from the page, so every word the user sees lives with the UI copy.
/// Templates mark their values as `{done}`, `{total}` and `{title}`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Copy {
  app_name: String,
  open: String,
  progress: String,
  cancel: String,
  quit: String,
  ready: String,
  failed: String,
}

#[derive(Default)]
struct State {
  copy: Copy,
  progress: Option<MenuItem<Wry>>,
  /// Jobs that ended since the queue was last empty, for "2 of 5".
  ended: HashSet<u64>,
}

pub struct Background {
  state: Mutex<State>,
  awake: KeepAwake,
  changes: UnboundedSender<Job>,
}

pub fn setup(app: &AppHandle) {
  let (changes, mut received) = unbounded_channel::<Job>();
  app.manage(Background { state: Mutex::default(), awake: KeepAwake::default(), changes });
  let app = app.clone();
  tauri::async_runtime::spawn(async move {
    while let Some(job) = received.recv().await {
      changed(&app, &job);
    }
  });
}

/// Runs `action` on the state; `None` when the app has no background state, as for the assistant.
fn with_state<T>(app: &AppHandle, action: impl FnOnce(&mut State) -> T) -> Option<T> {
  let background = app.try_state::<Background>()?;
  let mut state = background.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
  Some(action(&mut state))
}

/// Called by the queue for every change. Never touches the queue, whose lock is held.
pub fn report(app: &AppHandle, job: &Job) {
  if let Some(background) = app.try_state::<Background>() {
    let _ = background.changes.send(job.clone());
  }
}

/// Jobs the user is waiting on; samples do not count.
fn active(app: &AppHandle) -> usize {
  let queue = app.state::<Queue>();
  queue.active().into_iter().filter(|(_, kind)| *kind != JobKind::Preview).count()
}

fn is_seen(app: &AppHandle) -> bool {
  let window = app.get_webview_window(WINDOW);
  window.is_some_and(|window| window.is_visible().unwrap_or(false) && window.is_focused().unwrap_or(false))
}

fn fill(template: &str, values: &[(&str, &str)]) -> String {
  values.iter().fold(template.to_string(), |text, (mark, value)| text.replace(mark, value))
}

fn changed(app: &AppHandle, job: &Job) {
  let active = active(app);
  let notice = with_state(app, |state| {
    if job.kind != JobKind::Preview && job.state.is_done() {
      state.ended.insert(job.id);
    }
    let done = state.ended.len();
    let text = fill(&state.copy.progress, &[(DONE, &(done + 1).to_string()), (TOTAL, &(done + active).to_string())]);
    if let Some(progress) = &state.progress {
      let _ = progress.set_text(&text);
      let _ = progress.set_enabled(active > 0);
    }
    if let Some(tray) = app.tray_by_id(TRAY) {
      let tip = if active > 0 { format!("{} · {text}", state.copy.app_name) } else { state.copy.app_name.clone() };
      let _ = tray.set_tooltip(Some(tip));
    }
    if active == 0 {
      state.ended.clear();
    }
    let last = active == 0 && job.kind != JobKind::Preview;
    let template = match job.state {
      JobState::Finished => Some(&state.copy.ready),
      JobState::Failed => Some(&state.copy.failed),
      _ => None,
    };
    template.filter(|_| last).map(|template| (state.copy.app_name.clone(), fill(template, &[(TITLE, &job.title)])))
  });
  let Some(notice) = notice else { return };
  refresh(app);
  if let Some((title, body)) = notice.filter(|_| !is_seen(app)) {
    notify(app, &title, &body);
  }
}

fn notify(app: &AppHandle, title: &str, body: &str) {
  #[cfg(windows)]
  match crate::package::notify(title, body) {
    Ok(false) => {}
    Ok(true) => return,
    Err(error) => {
      log::warn!("notification not shown: {error}");
      return;
    }
  }
  if let Err(error) = app.notification().builder().title(title).body(body).show() {
    log::warn!("notification not shown: {error}");
  }
}

/// Applies the settings to what is running now.
pub fn refresh(app: &AppHandle) {
  let Some(background) = app.try_state::<Background>() else { return };
  let busy = active(app) > 0;
  background.awake.set(busy && preferences::read(app).keep_awake);
  let visible = app.get_webview_window(WINDOW).is_some_and(|window| window.is_visible().unwrap_or(true));
  if visible && !busy {
    remove_tray(app);
  }
}

fn tray(app: &AppHandle) -> tauri::Result<()> {
  if app.tray_by_id(TRAY).is_some() {
    return Ok(());
  }
  let Some(copy) = with_state(app, |state| state.copy.clone()) else { return Ok(()) };
  let open = MenuItem::with_id(app, OPEN, &copy.open, true, None::<&str>)?;
  let progress = MenuItem::with_id(app, PROGRESS, "", true, None::<&str>)?;
  let cancel = MenuItem::with_id(app, CANCEL, &copy.cancel, true, None::<&str>)?;
  let leave = MenuItem::with_id(app, QUIT, &copy.quit, true, None::<&str>)?;
  let menu = Menu::with_items(app, &[&open, &progress, &cancel, &leave])?;
  let mut builder = TrayIconBuilder::with_id(TRAY).menu(&menu).show_menu_on_left_click(false).tooltip(&copy.app_name);
  if let Some(icon) = app.default_window_icon() {
    builder = builder.icon(icon.clone());
  }
  builder
    .on_menu_event(|app, event| match event.id.as_ref() {
      OPEN => show(app),
      PROGRESS => {
        show(app);
        let _ = app.emit(ACTIVITY_EVENT, ());
      }
      CANCEL => cancel_all(app),
      QUIT => quit(app),
      _ => {}
    })
    .on_tray_icon_event(|tray, event| {
      if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
        show(tray.app_handle());
      }
    })
    .build(app)?;
  with_state(app, |state| state.progress = Some(progress));
  Ok(())
}

fn remove_tray(app: &AppHandle) {
  if app.remove_tray_by_id(TRAY).is_some() {
    with_state(app, |state| state.progress = None);
  }
}

fn hide(app: &AppHandle) {
  if let Err(error) = tray(app) {
    log::warn!("tray icon not shown: {error}");
    return;
  }
  if let Some(window) = app.get_webview_window(WINDOW) {
    let _ = window.hide();
  }
  // Fills in the progress text.
  if let Some(job) = app.state::<Queue>().list().pop() {
    changed(app, &job);
  }
}

fn show(app: &AppHandle) {
  if let Some(window) = app.get_webview_window(WINDOW) {
    let _ = window.unminimize();
    let _ = window.show();
    let _ = window.set_focus();
  }
  refresh(app);
}

fn cancel_all(app: &AppHandle) {
  for (id, _) in app.state::<Queue>().active() {
    crate::jobs::commands::cancel(app, id);
  }
}

/// Unfinished jobs are offered again at the next start.
fn quit(app: &AppHandle) {
  crate::jobs::commands::stop_all(app);
  app.exit(0);
}

/// Closing the window while something renders asks, hides the window or quits, as chosen.
pub fn on_close(window: &Window, api: &CloseRequestApi) {
  let app = window.app_handle();
  if window.label() != WINDOW || app.try_state::<Background>().is_none() || active(app) == 0 {
    return;
  }
  match preferences::read(app).close_action {
    CloseAction::Ask => {
      api.prevent_close();
      let _ = app.emit(CLOSE_EVENT, ());
    }
    CloseAction::Background => {
      api.prevent_close();
      hide(app);
    }
    CloseAction::Quit => crate::jobs::commands::stop_all(app),
  }
}

/// Stops anything still running before the app exits, so it is offered again, and unloads the
/// models kept ready between renders, so memory and the graphics card are free at once.
pub fn on_exit(app: &AppHandle) {
  if app.try_state::<Queue>().is_some_and(|queue| queue.is_busy()) {
    crate::jobs::commands::stop_all(app);
  }
  tauri::async_runtime::block_on(async {
    if let Some(voice) = app.try_state::<VoiceEngine>() {
      voice.release_idle().await;
    }
    if let Some(listener) = app.try_state::<Listener>() {
      listener.release_idle().await;
    }
  });
}

#[tauri::command]
pub fn set_background_copy(app: AppHandle, copy: Copy) {
  with_state(&app, |state| state.copy = copy);
}

/// The answer to the close question: keep rendering with the window hidden, or stop and quit.
#[tauri::command]
pub fn close_window(app: AppHandle, background: bool) {
  if background && active(&app) > 0 {
    hide(&app);
  } else {
    quit(&app);
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn fills_templates() {
    assert_eq!(fill("Rendering {done} of {total}", &[(DONE, "2"), (TOTAL, "5")]), "Rendering 2 of 5");
    assert_eq!(fill("{title} is ready.", &[(TITLE, "Intro")]), "Intro is ready.");
  }
}
