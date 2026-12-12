//! Shared by every engine process.

use std::path::{Path, PathBuf};
use std::process::Stdio;

use tokio::process::{Child, Command};

use crate::load::Priority;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
#[cfg(windows)]
const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x0000_4000;
#[cfg(windows)]
const IDLE_PRIORITY_CLASS: u32 = 0x0000_0040;
/// `nice` replaces itself with the engine, so the engine keeps its process.
#[cfg(unix)]
const NICE: &str = "/usr/bin/nice";

/// Engines sit beside the app executable.
pub fn path(name: &str) -> std::io::Result<PathBuf> {
  let program = std::env::current_exe()?;
  Ok(program.with_file_name(format!("{name}{}", std::env::consts::EXE_SUFFIX)))
}

/// On Windows an engine with its own libraries sits in a folder of the same name,
/// so it never loads another engine's copy of them.
pub fn path_in(folder: &str, name: &str) -> std::io::Result<PathBuf> {
  if cfg!(windows) {
    let program = std::env::current_exe()?;
    Ok(program.with_file_name(folder).join(format!("{name}{}", std::env::consts::EXE_SUFFIX)))
  } else {
    path(name)
  }
}

/// A hidden process that takes requests on stdin and stops with the app.
pub fn command(program: &Path, priority: Priority) -> Command {
  #[cfg(unix)]
  let mut command = match priority {
    Priority::Normal => Command::new(program),
    Priority::BelowNormal | Priority::Low => {
      let mut nice = Command::new(NICE);
      nice.args(["-n", if priority == Priority::Low { "19" } else { "10" }]).arg(program);
      nice
    }
  };
  #[cfg(not(unix))]
  let mut command = Command::new(program);
  command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).kill_on_drop(true);
  #[cfg(windows)]
  command.creation_flags(
    CREATE_NO_WINDOW
      | match priority {
        Priority::Low => IDLE_PRIORITY_CLASS,
        Priority::BelowNormal => BELOW_NORMAL_PRIORITY_CLASS,
        Priority::Normal => 0,
      },
  );
  command
}

/// Starts an engine made by `command`. Engines also stop when the app closes their input; on
/// Windows they join a job that ends with the app, so a model never stays in memory or on the
/// graphics card after the app is gone, even when it was stopped from outside.
pub fn spawn(command: &mut Command) -> std::io::Result<Child> {
  let child = command.spawn()?;
  #[cfg(windows)]
  if let Some(process) = child.raw_handle() {
    job::assign(process);
  }
  Ok(child)
}

#[cfg(windows)]
mod job {
  use std::ffi::c_void;
  use std::sync::OnceLock;

  use windows::Win32::Foundation::{CloseHandle, HANDLE};
  use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JobObjectExtendedLimitInformation, SetInformationJobObject,
  };
  use windows::core::PCWSTR;

  /// The job's handle, held for the life of the app; the system closes it at exit, ending every engine.
  static JOB: OnceLock<Option<usize>> = OnceLock::new();

  fn create() -> Option<usize> {
    // SAFETY: plain Win32 calls on a handle this function owns; the limits outlive the call.
    unsafe {
      let job = CreateJobObjectW(None, PCWSTR::null()).ok()?;
      let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
      limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
      let size = u32::try_from(size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>()).ok()?;
      let limits = (&raw const limits).cast::<c_void>();
      if SetInformationJobObject(job, JobObjectExtendedLimitInformation, limits, size).is_err() {
        let _ = CloseHandle(job);
        return None;
      }
      Some(job.0 as usize)
    }
  }

  pub fn assign(process: std::os::windows::io::RawHandle) {
    let Some(job) = *JOB.get_or_init(create) else { return };
    // SAFETY: both handles are open: the job for the life of the app, the process while its child is held.
    if let Err(error) = unsafe { AssignProcessToJobObject(HANDLE(job as *mut c_void), HANDLE(process)) } {
      log::warn!("engine not tied to the app: {error}");
    }
  }
}
