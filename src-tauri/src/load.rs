//! How hard the engines may work: threads, priority, whether both lanes run at once,
//! and how long an idle engine stays loaded. Never shown to the user.

use std::time::Duration;

use serde::{Deserialize, Serialize};
use sysinfo::{MemoryRefreshKind, RefreshKind, System};

const GIB: u64 = 1024 * 1024 * 1024;
/// Memory kept free for the system and the user's other apps.
const HEADROOM: u64 = 2 * GIB;
/// Below this much free memory, Auto treats the computer as busy.
const LOW_MEMORY: u64 = 3 * GIB;

/// The person's choice on the Models page.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LoadSetting {
  #[default]
  Auto,
  Light,
  Balanced,
  Full,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Priority {
  Low,
  BelowNormal,
  Normal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Plan {
  /// Processor threads for each engine.
  pub threads: u32,
  pub priority: Priority,
  /// The processor and graphics lanes may run at once when both jobs fit.
  pub both_lanes: bool,
  /// Engines release each stage after use to lower graphics memory.
  pub save_graphics_memory: bool,
  /// How long the voice engine stays loaded after its last job.
  pub voice_idle: Duration,
}

/// What the computer has now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Computer {
  pub physical_cores: u32,
  pub available_memory: u64,
}

impl Computer {
  pub fn now() -> Self {
    let system = System::new_with_specifics(RefreshKind::nothing().with_memory(MemoryRefreshKind::nothing().with_ram()));
    let logical = std::thread::available_parallelism().map_or(1, usize::from);
    let physical = System::physical_core_count().unwrap_or(logical);
    Self { physical_cores: physical.max(1) as u32, available_memory: system.available_memory() }
  }
}

/// Auto starts from Balanced and gives way when memory runs low.
pub fn plan(setting: LoadSetting, computer: Computer) -> Plan {
  let cores = computer.physical_cores.max(1);
  let tight = computer.available_memory < LOW_MEMORY;
  match setting {
    LoadSetting::Light => Plan {
      threads: (cores / 4).max(1),
      priority: Priority::Low,
      both_lanes: false,
      save_graphics_memory: true,
      voice_idle: Duration::from_secs(30),
    },
    LoadSetting::Balanced => Plan {
      threads: (cores / 2).max(1),
      priority: Priority::BelowNormal,
      both_lanes: true,
      save_graphics_memory: false,
      voice_idle: Duration::from_secs(120),
    },
    LoadSetting::Full => Plan {
      threads: cores,
      priority: Priority::Normal,
      both_lanes: true,
      save_graphics_memory: false,
      voice_idle: Duration::from_secs(600),
    },
    LoadSetting::Auto => Plan {
      both_lanes: !tight,
      save_graphics_memory: tight,
      voice_idle: Duration::from_secs(if tight { 30 } else { 120 }),
      ..plan(LoadSetting::Balanced, computer)
    },
  }
}

/// True when a job needing `needed` bytes fits beside what already runs, with room to spare.
pub fn fits(needed: u64, computer: Computer) -> bool {
  computer.available_memory >= needed.saturating_add(HEADROOM)
}

/// The setting in force: on battery, Auto behaves like Light, and so does a manual choice when
/// the person asked for Light on battery.
pub fn effective(setting: LoadSetting, light_on_battery: bool, on_battery: bool) -> LoadSetting {
  if on_battery && (setting == LoadSetting::Auto || light_on_battery) { LoadSetting::Light } else { setting }
}

/// The plan for the saved setting and this moment.
pub fn current(app: &tauri::AppHandle) -> Plan {
  let preferences = crate::preferences::read(app);
  let setting = effective(preferences.load, preferences.light_on_battery, crate::power::battery::on_battery());
  plan(setting, Computer::now())
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn battery_turns_auto_light_and_respects_manual_choices() {
    assert_eq!(effective(LoadSetting::Auto, false, true), LoadSetting::Light);
    assert_eq!(effective(LoadSetting::Auto, false, false), LoadSetting::Auto);
    assert_eq!(effective(LoadSetting::Full, false, true), LoadSetting::Full);
    assert_eq!(effective(LoadSetting::Full, true, true), LoadSetting::Light);
    assert_eq!(effective(LoadSetting::Balanced, true, false), LoadSetting::Balanced);
  }

  fn computer(cores: u32, free_gib: u64) -> Computer {
    Computer { physical_cores: cores, available_memory: free_gib * GIB }
  }

  #[test]
  fn follows_the_table() {
    let roomy = computer(8, 12);
    assert_eq!(plan(LoadSetting::Light, roomy).threads, 2);
    assert_eq!(plan(LoadSetting::Balanced, roomy).threads, 4);
    assert_eq!(plan(LoadSetting::Full, roomy).threads, 8);
    assert_eq!(plan(LoadSetting::Light, computer(2, 12)).threads, 1);
    assert!(!plan(LoadSetting::Light, roomy).both_lanes);
    assert_eq!(plan(LoadSetting::Full, roomy).voice_idle, Duration::from_secs(600));
  }

  #[test]
  fn auto_gives_way_under_pressure() {
    let roomy = plan(LoadSetting::Auto, computer(8, 12));
    assert_eq!(roomy, plan(LoadSetting::Balanced, computer(8, 12)));
    let tight = plan(LoadSetting::Auto, computer(8, 2));
    assert!(!tight.both_lanes && tight.save_graphics_memory);
    assert_eq!(tight.voice_idle, Duration::from_secs(30));
    assert_eq!(tight.priority, Priority::BelowNormal);
  }

  #[test]
  fn keeps_headroom() {
    assert!(fits(4 * GIB, computer(8, 6)));
    assert!(!fits(4 * GIB, computer(8, 5)));
  }
}
