import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

/** Swap the icon for the selection menu. */
export const openSelectionChip = (): Promise<void> => invoke("open_selection_chip");

/** Whether this build can watch for selections at all (Windows only so far). */
export const autoSelectSupported = (): Promise<boolean> => invoke("auto_select_supported");

export const onSelectionChipShown = (cb: () => void): Promise<UnlistenFn> =>
  listen("selection-chip-shown", () => cb());
