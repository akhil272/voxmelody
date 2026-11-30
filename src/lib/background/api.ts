import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { COPY } from "#lib/constants.js";

const tray = COPY.rendering.tray;

/** Gives the tray menu and notifications their text. */
export function setBackgroundCopy() {
  return invoke<void>("set_background_copy", {
    copy: {
      appName: COPY.appName,
      open: tray.open,
      progress: tray.progress("{done}", "{total}"),
      cancel: tray.cancel,
      quit: tray.quit,
      ready: tray.ready("{title}"),
      failed: tray.failed("{title}"),
    },
  });
}

/** Keeps rendering with the window hidden, or stops and quits. */
export function closeWindow(background: boolean) {
  return invoke<void>("close_window", { background });
}

/** The window was closed while something renders, and the choice is not remembered. */
export function onCloseRequested(handler: () => void) {
  return listen("app://close-requested", handler);
}

/** The tray asked for the activity list. */
export function onActivityRequested(handler: () => void) {
  return listen("activity://open", handler);
}
