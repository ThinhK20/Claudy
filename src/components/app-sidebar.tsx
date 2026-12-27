import { Button } from "@/components/ui/button";
import { UpdateNotice } from "@/components/updates/update-notice";
import { cn } from "@/lib/utils";
import {
  AlarmClock,
  ChartColumn,
  MessageSquareText,
  Mic,
  Plug,
  Settings,
  Sparkles,
} from "lucide-react";

/** Page ids. Kept stable: the Rust side navigates by these strings, so a
 *  rename here is a label change only. */
export type PageKey =
  | "prompts"
  | "transcription"
  | "assistant"
  | "reminders"
  | "usage"
  | "providers"
  | "settings";

/** Props every main-window page receives. */
export interface PageProps {
  onNavigate: (page: PageKey) => void;
}

export const NAV: { key: PageKey; label: string; icon: React.ElementType }[] = [
  { key: "prompts", label: "Prompts", icon: MessageSquareText },
  { key: "transcription", label: "Dictation", icon: Mic },
  { key: "assistant", label: "Assistant", icon: Sparkles },
  { key: "reminders", label: "Reminders", icon: AlarmClock },
  { key: "usage", label: "Usage", icon: ChartColumn },
  { key: "providers", label: "Providers", icon: Plug },
  { key: "settings", label: "General", icon: Settings },
];

export function AppSidebar({
  page,
  onNavigate,
}: {
  page: PageKey;
  onNavigate: (page: PageKey) => void;
}) {
  // `dark` pins the theme tokens: the sidebar is ink in both themes.
  return (
    <aside className="dark bg-sidebar text-sidebar-foreground flex w-52 shrink-0 flex-col gap-1 p-3">
      <div className="flex items-center gap-2.5 px-1.5 pt-2 pb-4">
        {/* The logo's body is near-black, so it needs a light tile here. */}
        <span className="flex size-8 items-center justify-center rounded-lg bg-white">
          <img src="/claudy-logo.svg" alt="" className="size-6.5" draggable={false} />
        </span>
        <span className="font-heading text-xl font-bold">Claudy</span>
      </div>
      <nav aria-label="Main" className="flex flex-col gap-1">
        {NAV.map(({ key, label, icon: Icon }) => {
          const isActive = page === key;
          return (
            <Button
              key={key}
              variant="ghost"
              onClick={() => onNavigate(key)}
              aria-current={isActive ? "page" : undefined}
              className={cn(
                "h-9 justify-start gap-2.5",
                isActive
                  ? "bg-sidebar-accent text-sidebar-accent-foreground hover:bg-sidebar-accent dark:hover:bg-sidebar-accent"
                  : "text-sidebar-foreground/75 hover:bg-sidebar-accent/70 hover:text-sidebar-accent-foreground dark:hover:bg-sidebar-accent/70",
              )}
            >
              <Icon
                className={cn("h-4 w-4", isActive && "text-sidebar-primary")}
                aria-hidden="true"
              />
              {label}
            </Button>
          );
        })}
      </nav>
      <UpdateNotice />
    </aside>
  );
}
