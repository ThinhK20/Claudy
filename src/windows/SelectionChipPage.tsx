import { useEffect } from "react";
import { ThemeProvider } from "@/components/theme-provider";
import { onSelectionChipShown, openSelectionChip } from "@/lib/selection-chip-api";
import { useSettings } from "@/lib/settings-store";

/** The small icon that appears beside text selected with the mouse. */
export default function SelectionChipPage() {
  const load = useSettings((s) => s.load);

  useEffect(() => {
    load().catch(() => {});
    // This window outlives theme changes made in the main one.
    const un = onSelectionChipShown(() => void load().catch(() => {}));
    return () => {
      un.then((f) => f());
    };
  }, [load]);

  // Sized by itself rather than to the window: `on_chip` in auto_select/mod.rs
  // treats exactly this 36px square as the icon.
  return (
    <ThemeProvider>
      <button
        type="button"
        aria-label="Translate or ask about the selected text"
        title="Translate or ask"
        onClick={() => void openSelectionChip().catch(() => {})}
        className="bg-popover border-border hover:bg-accent flex size-9 items-center justify-center rounded-xl border outline-none"
      >
        {/* The logo's body is near-black, so it keeps a light tile in both themes. */}
        <span className="flex size-6 items-center justify-center rounded-md bg-white">
          <img src="/claudy-logo.svg" alt="" className="size-5" draggable={false} />
        </span>
      </button>
    </ThemeProvider>
  );
}
