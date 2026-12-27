import { create } from "zustand";
import { errorMessage } from "@/lib/error-message";
import {
  checkForUpdate,
  installUpdate,
  onUpdateProgress,
  type UpdateProgress,
} from "@/lib/updates-api";

export type UpdatePhase = "idle" | "checking" | "upToDate" | "available" | "installing";

interface UpdatesState {
  phase: UpdatePhase;
  /** The newer version, once a check has found one. */
  version: string | null;
  /** 0–100 while downloading; null when the size is unknown. */
  percent: number | null;
  error: string | null;
  /** Epoch ms of the last attempt, successful or not. */
  lastCheckedAt: number | null;
  /** A quiet check keeps failures to itself: being offline at startup is not
   *  worth an error nobody asked about. */
  check: (options?: { quiet?: boolean }) => Promise<void>;
  install: () => Promise<void>;
}

/** Whole percent, or null when there is no usable total to divide by. */
export function progressPercent({ downloaded, total }: UpdateProgress): number | null {
  if (!total) return null;
  return Math.min(100, Math.floor((downloaded / total) * 100));
}

/** Claudy sits in the tray for days, so one check at startup isn't enough. */
export const RECHECK_AFTER_MS = 6 * 60 * 60 * 1000;

export function isCheckDue(lastCheckedAt: number | null, now: number): boolean {
  return lastCheckedAt === null || now - lastCheckedAt >= RECHECK_AFTER_MS;
}

export const useUpdates = create<UpdatesState>((set, get) => ({
  phase: "idle",
  version: null,
  percent: null,
  error: null,
  lastCheckedAt: null,
  check: async ({ quiet = false } = {}) => {
    const before = get();
    if (before.phase === "checking" || before.phase === "installing") return;
    set({ phase: "checking", error: null, lastCheckedAt: Date.now() });
    try {
      const update = await checkForUpdate();
      set({
        phase: update ? "available" : "upToDate",
        version: update?.version ?? null,
      });
    } catch (e: unknown) {
      set({
        // A failed re-check doesn't unfind the update found earlier.
        phase: before.version ? "available" : "idle",
        error: quiet ? null : `Couldn't check for updates: ${errorMessage(e)}`,
      });
    }
  },
  install: async () => {
    if (get().phase !== "available") return;
    set({ phase: "installing", percent: null, error: null });
    let unlisten: (() => void) | undefined;
    try {
      unlisten = await onUpdateProgress((p) => set({ percent: progressPercent(p) }));
      await installUpdate();
    } catch (e: unknown) {
      set({ phase: "available", error: `Couldn't update: ${errorMessage(e)}` });
    } finally {
      unlisten?.();
    }
  },
}));
