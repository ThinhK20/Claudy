import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export interface AvailableUpdate {
  version: string;
}

export interface UpdateProgress {
  downloaded: number;
  /** null when the server doesn't say how big the installer is. */
  total: number | null;
}

/** null = already on the newest published release. */
export const checkForUpdate = (): Promise<AvailableUpdate | null> =>
  invoke("check_for_update");

/** Resolves only by rejecting: on success the app closes and restarts. */
export const installUpdate = (): Promise<void> => invoke("install_update");

/** Opens the GitHub page of the release the last check found. */
export const openReleaseNotes = (): Promise<void> => invoke("open_release_notes");

export const onUpdateProgress = (
  cb: (progress: UpdateProgress) => void,
): Promise<UnlistenFn> => listen<UpdateProgress>("update-progress", (e) => cb(e.payload));
