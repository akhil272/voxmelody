import { invoke } from "@tauri-apps/api/core";

export type AssistantClient = "claude" | "codex";

export function getAssistantCommand(client: AssistantClient) {
  return invoke<string | null>("assistant_command", { client });
}
