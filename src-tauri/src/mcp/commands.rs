use serde::Deserialize;

use super::ARGUMENT;

/// A coding assistant that can start the app as a tool server.
#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Client {
  Claude,
  Codex,
}

/// The command that adds the app to `client`. Neither needs a `--`, which PowerShell removes:
/// Codex reads every word after the program as part of the command.
fn command_for(client: Client, program: &str) -> String {
  match client {
    Client::Claude => format!("claude mcp add --scope user voxmelody \"{program}\" {ARGUMENT}"),
    Client::Codex => format!("codex mcp add voxmelody \"{program}\" {ARGUMENT}"),
  }
}

#[tauri::command]
pub fn assistant_command(client: Client) -> Option<String> {
  let program = std::env::current_exe().ok()?;
  Some(command_for(client, &program.display().to_string()))
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn builds_a_command_for_each_client() {
    let program = r"C:\Program Files\VoxMelody\voxmelody.exe";
    assert_eq!(
      command_for(Client::Claude, program),
      format!("claude mcp add --scope user voxmelody \"{program}\" mcp")
    );
    assert_eq!(command_for(Client::Codex, program), format!("codex mcp add voxmelody \"{program}\" mcp"));
  }

  #[test]
  fn reads_the_client_name() {
    assert_eq!(serde_json::from_str::<Client>("\"codex\"").unwrap(), Client::Codex);
    assert!(serde_json::from_str::<Client>("\"other\"").is_err());
  }
}
