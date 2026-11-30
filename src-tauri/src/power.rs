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
