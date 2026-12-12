import type { CloseAction } from "#lib/preferences/types.js";
import { COPY } from "./copy.js";

const actions = COPY.rendering.closeActions;

export const CLOSE_ACTIONS: { value: CloseAction; label: string }[] = [
  { value: "ask", label: actions.ask },
  { value: "background", label: actions.background },
  { value: "quit", label: actions.quit },
];
