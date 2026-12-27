import { useEffect } from "react";
import { useSettings } from "@/lib/settings-store";
import { isCheckDue, useUpdates } from "@/lib/updates-store";

/**
 * Looks for a newer release when Claudy starts, and again when the window is
 * brought back after a while. Does nothing when the setting is off.
 */
export function useAutoUpdateCheck(): void {
  const enabled = useSettings((s) => s.settings?.autoUpdateCheck ?? false);

  useEffect(() => {
    // A dev build can't be updated in place, so don't ask.
    if (!enabled || import.meta.env.DEV) return;
    const checkIfDue = () => {
      const { lastCheckedAt, check } = useUpdates.getState();
      if (isCheckDue(lastCheckedAt, Date.now())) void check({ quiet: true });
    };
    checkIfDue();
    window.addEventListener("focus", checkIfDue);
    return () => window.removeEventListener("focus", checkIfDue);
  }, [enabled]);
}
