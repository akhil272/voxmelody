//! What differs when the app was installed from the Microsoft Store.

use std::path::PathBuf;

/// The name Windows runs the Store copy by; declared in `msstore/AppxManifest.xml`.
#[cfg(windows)]
const ALIAS: &str = r"Microsoft\WindowsApps\voxmelody.exe";

#[cfg(windows)]
fn is_store_install() -> bool {
  use windows::Win32::Foundation::APPMODEL_ERROR_NO_PACKAGE;
  use windows::Win32::Storage::Packaging::Appx::GetCurrentPackageFullName;
  let mut length = 0;
  // SAFETY: a zero length without a buffer only asks for the name's size.
  unsafe { GetCurrentPackageFullName(&mut length, None) != APPMODEL_ERROR_NO_PACKAGE }
}

/// The path other programs start the app by. A Store copy's own folder changes with every
/// update, so it is started by its alias instead.
pub fn program() -> Option<PathBuf> {
  #[cfg(windows)]
  if is_store_install() {
    return std::env::var_os("LOCALAPPDATA").map(|folder| PathBuf::from(folder).join(ALIAS));
  }
  std::env::current_exe().ok()
}

/// Shows a notification as the Store copy, which Windows only allows under the package's own name.
/// False when this is not a Store copy, so the usual way applies.
#[cfg(windows)]
pub fn notify(title: &str, body: &str) -> windows::core::Result<bool> {
  use windows::UI::Notifications::{ToastNotification, ToastNotificationManager, ToastTemplateType};
  use windows::core::HSTRING;
  if !is_store_install() {
    return Ok(false);
  }
  let content = ToastNotificationManager::GetTemplateContent(ToastTemplateType::ToastText02)?;
  let lines = content.GetElementsByTagName(&HSTRING::from("text"))?;
  for (index, text) in (0..).zip([title, body]) {
    lines.Item(index)?.AppendChild(&content.CreateTextNode(&HSTRING::from(text))?)?;
  }
  let toast = ToastNotification::CreateToastNotification(&content)?;
  ToastNotificationManager::CreateToastNotifier()?.Show(&toast)?;
  Ok(true)
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn an_ordinary_copy_starts_from_its_own_path() {
    assert_eq!(program(), std::env::current_exe().ok());
  }

  #[cfg(windows)]
  #[test]
  fn an_ordinary_copy_leaves_notifications_to_the_plugin() {
    assert!(!is_store_install());
    assert_eq!(notify("VoxMelody", "Ready."), Ok(false));
  }
}
