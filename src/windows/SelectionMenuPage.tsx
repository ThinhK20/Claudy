import { useEffect, useRef, useState } from "react";
import { ChevronLeft, ChevronRight, Languages, MessageCircleQuestion } from "lucide-react";
import { ThemeProvider } from "@/components/theme-provider";
import { languageChoices } from "@/lib/languages";
import {
  askAboutSelection,
  closeSelectionMenu,
  onSelectionMenuOpened,
  resizeSelectionMenu,
  translateSelection,
} from "@/lib/selection-menu-api";
import { useSettings } from "@/lib/settings-store";
import { cn } from "@/lib/utils";

type View = "actions" | "languages";

const ITEM =
  "flex h-9 w-full items-center gap-2.5 rounded-md px-2 text-left text-sm outline-none hover:bg-accent hover:text-accent-foreground focus-visible:bg-accent focus-visible:text-accent-foreground focus-visible:ring-ring focus-visible:ring-1";

const ICON = "w-9 shrink-0 justify-center px-0";

export default function SelectionMenuPage() {
  return (
    <ThemeProvider>
      <SelectionMenu />
    </ThemeProvider>
  );
}

function SelectionMenu() {
  const load = useSettings((s) => s.load);
  const [view, setView] = useState<View>("actions");
  const [preview, setPreview] = useState("");
  const [language, setLanguage] = useState("Vietnamese");
  const [iconsOnly, setIconsOnly] = useState(false);
  const [passive, setPassive] = useState(false);
  // Bumped per open, so focus returns to the first row even when neither the
  // view nor the text changed since last time.
  const [opened, setOpened] = useState(0);
  const listRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    load().catch(() => {});
    const un = onSelectionMenuOpened((menu) => {
      setView("actions");
      setPreview(menu.preview);
      setLanguage(menu.targetLanguage);
      setIconsOnly(menu.iconsOnly);
      setPassive(menu.passive);
      setOpened((n) => n + 1);
      // This window outlives theme changes made in the main one.
      load().catch(() => {});
    });
    return () => {
      un.then((f) => f());
    };
  }, [load]);

  const items = () =>
    Array.from(
      listRef.current?.querySelectorAll<HTMLButtonElement>("[role=menuitem]") ?? [],
    );

  // The first row is the likely one, so shortcut → Enter translates. Focused
  // again on the next frame: WebView2 can drop focus on a just-shown window.
  // A menu that opened by itself has no keyboard, so a highlighted row would
  // promise an Enter that goes to the app underneath.
  useEffect(() => {
    if (passive && view === "actions") return;
    const focus = () => items()[0]?.focus();
    focus();
    const raf = requestAnimationFrame(focus);
    return () => cancelAnimationFrame(raf);
  }, [view, opened, passive]);

  const openView = (next: View) => {
    setView(next);
    void resizeSelectionMenu(next === "languages").catch(() => {});
  };

  const onKeyDown = (e: React.KeyboardEvent) => {
    const all = items();
    const at = all.indexOf(document.activeElement as HTMLButtonElement);
    const focus = (i: number) => all[(i + all.length) % all.length]?.focus();
    switch (e.key) {
      case "ArrowDown":
        focus(at + 1);
        break;
      case "ArrowUp":
        focus(at < 0 ? -1 : at - 1);
        break;
      case "Home":
        focus(0);
        break;
      case "End":
        focus(-1);
        break;
      case "ArrowRight":
        if (view === "actions" && iconsOnly) {
          focus(at + 1);
          break;
        }
        if (view !== "actions" || at !== 0) return;
        openView("languages");
        break;
      case "ArrowLeft":
        if (view === "actions" && iconsOnly) {
          focus(at < 0 ? -1 : at - 1);
          break;
        }
        if (view !== "languages") return;
        openView("actions");
        break;
      case "Escape":
        if (view === "languages") openView("actions");
        else void closeSelectionMenu();
        break;
      default:
        return;
    }
    e.preventDefault();
  };

  return (
    <div
      ref={listRef}
      onKeyDown={onKeyDown}
      className="bg-popover text-popover-foreground border-border flex h-screen flex-col gap-0.5 overflow-hidden rounded-xl border p-1.5"
    >
      {view === "actions" && iconsOnly ? (
        <div key={opened} role="menu" aria-label="Selected text" className="flex gap-0.5">
          <button
            type="button"
            role="menuitem"
            aria-label={`Translate to ${language}`}
            title={`Translate to ${language}`}
            className={cn(ITEM, ICON)}
            onClick={() => void translateSelection(language).catch(() => {})}
          >
            <Languages className="text-primary size-4 shrink-0" aria-hidden="true" />
          </button>
          {/* Here ← and → walk the row, so this is a stop on it. */}
          <button
            type="button"
            role="menuitem"
            aria-label="Translate to another language"
            title="Another language"
            className={cn(ITEM, ICON, "text-muted-foreground w-6")}
            onClick={() => openView("languages")}
          >
            <ChevronRight className="size-4" aria-hidden="true" />
          </button>
          <button
            type="button"
            role="menuitem"
            aria-label="Ask about this"
            title="Ask about this…"
            className={cn(ITEM, ICON)}
            onClick={() => void askAboutSelection().catch(() => {})}
          >
            <MessageCircleQuestion className="text-primary size-4 shrink-0" aria-hidden="true" />
          </button>
        </div>
      ) : view === "actions" ? (
        <>
          {/* No tooltip: opened from the icon, the menu lands under the cursor,
              and one would cover the actions right away. */}
          <p className="text-muted-foreground shrink-0 truncate px-2 pt-1 pb-1.5 text-xs select-none">
            “{preview}”
          </p>
          {/* Keyed per open: a reused row can come back still painted as
              focused from last time. */}
          <div key={opened} role="menu" aria-label="Selected text" className="flex flex-col gap-0.5">
            <div role="none" className="flex gap-0.5">
              <button
                type="button"
                role="menuitem"
                className={cn(ITEM, "min-w-0 flex-1")}
                onClick={() => void translateSelection(language).catch(() => {})}
              >
                <Languages className="text-primary size-4 shrink-0" aria-hidden="true" />
                <span className="truncate">Translate to {language}</span>
              </button>
              {/* Not a menuitem: arrow keys walk the actions, and → opens this. */}
              <button
                type="button"
                aria-label="Translate to another language"
                title="Another language (→)"
                className={cn(ITEM, ICON, "text-muted-foreground")}
                onClick={() => openView("languages")}
              >
                <ChevronRight className="size-4" aria-hidden="true" />
              </button>
            </div>
            <button
              type="button"
              role="menuitem"
              className={ITEM}
              onClick={() => void askAboutSelection().catch(() => {})}
            >
              <MessageCircleQuestion className="text-primary size-4 shrink-0" aria-hidden="true" />
              Ask about this…
            </button>
          </div>
        </>
      ) : (
        <>
          <button
            type="button"
            className={cn(ITEM, "text-muted-foreground shrink-0 text-xs font-medium")}
            onClick={() => openView("actions")}
          >
            <ChevronLeft className="size-4 shrink-0" aria-hidden="true" />
            Translate to
          </button>
          <div
            role="menu"
            aria-label="Translate to"
            className="min-h-0 flex-1 overflow-y-auto p-px"
          >
            {languageChoices(language).map((l) => (
              <button
                key={l}
                type="button"
                role="menuitem"
                className={ITEM}
                onClick={() => void translateSelection(l).catch(() => {})}
              >
                <span className="min-w-0 flex-1 truncate">{l}</span>
                {l === language && (
                  <span className="text-muted-foreground text-xs">Default</span>
                )}
              </button>
            ))}
          </div>
        </>
      )}
    </div>
  );
}
