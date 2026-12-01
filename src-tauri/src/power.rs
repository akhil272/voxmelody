//! Keeps the computer from sleeping while a job runs. The display may still turn off.

use std::sync::Mutex;

#[cfg(windows)]
mod system {
  use std::sync::mpsc::{Sender, channel};

  const ES_CONTINUOUS: u32 = 0x8000_0000;
  const ES_SYSTEM_REQUIRED: u32 = 0x0000_0001;

  #[link(name = "kernel32")]
  unsafe extern "system" {
    fn SetThreadExecutionState(flags: u32) -> u32;
  }

  /// The request belongs to the thread that made it, so one thread holds it until dropped.
  pub struct Hold(Sender<()>);

  impl Hold {
    pub fn new() -> Option<Self> {
      let (sender, receiver) = channel::<()>();
      std::thread::spawn(move || {
        // SAFETY: takes plain flags and has no other effect on this process.
        unsafe { SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED) };
        let _ = receiver.recv();
        // SAFETY: as above; clears this thread's request.
        unsafe { SetThreadExecutionState(ES_CONTINUOUS) };
      });
      Some(Self(sender))
    }
  }

  impl Drop for Hold {
    fn drop(&mut self) {
      let _ = self.0.send(());
    }
  }
}

#[cfg(target_os = "macos")]
mod system {
  use std::process::{Child, Command, Stdio};

  /// `caffeinate` holds a power assertion until it exits, and exits with the app.
  pub struct Hold(Child);

  impl Hold {
    pub fn new() -> Option<Self> {
      let pid = std::process::id().to_string();
      let child = Command::new("/usr/bin/caffeinate").args(["-i", "-w", &pid]).stdin(Stdio::null()).spawn().ok()?;
      Some(Self(child))
    }
  }

  impl Drop for Hold {
    fn drop(&mut self) {
      let _ = self.0.kill();
      let _ = self.0.wait();
    }
  }
}

#[cfg(not(any(windows, target_os = "macos")))]
mod system {
  pub struct Hold;

  impl Hold {
    pub fn new() -> Option<Self> {
      None
    }
  }
}

#[derive(Default)]
pub struct KeepAwake(Mutex<Option<system::Hold>>);

impl KeepAwake {
  /// Holds the system awake while `on` is true; releases it otherwise.
  pub fn set(&self, on: bool) {
    let mut hold = self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if on && hold.is_none() {
      *hold = system::Hold::new();
    } else if !on {
      *hold = None;
    }
  }
}

/// Whether the computer runs on its battery now. Read from the operating system only, and
/// remembered for a few seconds since every job asks.
pub mod battery {
  use std::sync::Mutex;
  use std::time::{Duration, Instant};

  const FRESH: Duration = Duration::from_secs(10);
  static LAST: Mutex<Option<(Instant, bool)>> = Mutex::new(None);

  #[cfg(windows)]
  fn read() -> bool {
    #[repr(C)]
    #[derive(Default)]
    struct SystemPowerStatus {
      ac_line_status: u8,
      battery_flag: u8,
      battery_life_percent: u8,
      system_status_flag: u8,
      battery_life_time: u32,
      battery_full_life_time: u32,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
      fn GetSystemPowerStatus(status: *mut SystemPowerStatus) -> i32;
    }
    const OFFLINE: u8 = 0;
    const NO_BATTERY: u8 = 128;
    let mut status = SystemPowerStatus::default();
    // SAFETY: fills the struct it is given and nothing else.
    let read = unsafe { GetSystemPowerStatus(&raw mut status) } != 0;
    read && status.ac_line_status == OFFLINE && status.battery_flag & NO_BATTERY == 0
  }

  #[cfg(target_os = "macos")]
  fn read() -> bool {
    // `pmset` names the power source on its first line.
    std::process::Command::new("/usr/bin/pmset")
      .args(["-g", "batt"])
      .output()
      .is_ok_and(|output| String::from_utf8_lossy(&output.stdout).contains("'Battery Power'"))
  }

  #[cfg(not(any(windows, target_os = "macos")))]
  fn read() -> bool {
    false
  }

  pub fn on_battery() -> bool {
    let mut last = LAST.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some((when, value)) = *last
      && when.elapsed() < FRESH
    {
      return value;
    }
    let value = read();
    *last = Some((Instant::now(), value));
    value
  }
}

/// The power source, for the Models page.
#[tauri::command]
pub fn on_battery() -> bool {
  battery::on_battery()
}
