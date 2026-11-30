//! How fast each model renders on this computer, learned from finished jobs.
//! Nothing is guessed: a model that has not run here has no estimate.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const FILE: &str = "speeds.json";
const TEMPORARY: &str = "speeds.part";
/// How much a new render moves the average.
const WEIGHT: f64 = 0.3;

pub struct Speeds {
  file: Option<PathBuf>,
  /// Seconds of rendering per unit (a character of speech, a second of music), by key.
  rates: Mutex<HashMap<String, f64>>,
}

/// One model on one device under one load setting.
pub fn key(model: &str, device: &str, load: &str) -> String {
  format!("{model}|{device}|{load}")
}

/// How long a voice takes to say each character, learned from takes.
pub fn speaking_key(model: &str, voice: &str) -> String {
  format!("speaking|{model}|{voice}")
}

impl Speeds {
  /// The learned rate for a key: seconds per unit.
  pub fn rate(&self, key: &str) -> Option<f64> {
    self.rates().get(key).copied()
  }

  pub fn new(dir: Option<&Path>) -> Self {
    let file = dir.map(|dir| dir.join(FILE));
    let rates = file
      .as_deref()
      .and_then(|file| std::fs::read(file).ok())
      .and_then(|data| serde_json::from_slice(&data).ok())
      .unwrap_or_default();
    Self { file, rates: Mutex::new(rates) }
  }

  fn rates(&self) -> std::sync::MutexGuard<'_, HashMap<String, f64>> {
    self.rates.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
  }

  /// Learns from a finished render.
  pub fn record(&self, key: &str, units: f64, seconds: f64) {
    if units <= 0.0 || !seconds.is_finite() || seconds <= 0.0 {
      return;
    }
    let rate = seconds / units;
    let mut rates = self.rates();
    let average = rates.get(key).map_or(rate, |old| old + WEIGHT * (rate - old));
    rates.insert(key.to_string(), average);
    let Some(file) = &self.file else { return };
    let write = || -> std::io::Result<()> {
      let temporary = file.with_file_name(TEMPORARY);
      std::fs::write(&temporary, serde_json::to_vec(&*rates)?)?;
      std::fs::rename(temporary, file)
    };
    if let Err(error) = write() {
      log::warn!("speeds not saved: {error}");
    }
  }

  /// Seconds a render of `units` is expected to take, once the model has run here.
  pub fn estimate(&self, key: &str, units: f64) -> Option<u64> {
    self.rates().get(key).map(|rate| (rate * units).ceil().max(1.0) as u64)
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn learns_and_remembers() {
    let dir = tempfile::tempdir().unwrap();
    let speeds = Speeds::new(Some(dir.path()));
    let key = key("voice", "processor", "auto");
    assert_eq!(speeds.estimate(&key, 100.0), None);
    speeds.record(&key, 100.0, 10.0);
    assert_eq!(speeds.estimate(&key, 300.0), Some(30));
    speeds.record(&key, 100.0, 20.0);
    assert_eq!(speeds.estimate(&key, 100.0), Some(13));
    speeds.record(&key, 0.0, 5.0);
    let again = Speeds::new(Some(dir.path()));
    assert_eq!(again.estimate(&key, 100.0), Some(13));
    assert_eq!(again.estimate(&super::key("voice", "graphics", "auto"), 100.0), None);
  }
}
