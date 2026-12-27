import { useEffect, useState } from "react";
import { AppSidebar, type PageKey, type PageProps } from "@/components/app-sidebar";
import { ThemeProvider } from "@/components/theme-provider";
import { useSettings } from "@/lib/settings-store";
import { onNavigate } from "@/lib/dictation-api";
import { useAutoUpdateCheck } from "@/lib/use-auto-update-check";
import PromptsPage from "@/pages/PromptsPage";
import TranscriptionPage from "@/pages/TranscriptionPage";
import AssistantSettingsPage from "@/pages/AssistantSettingsPage";
import RemindersPage from "@/pages/RemindersPage";
import UsagePage from "@/pages/UsagePage";
import ProvidersPage from "@/pages/ProvidersPage";
import SettingsPage from "@/pages/SettingsPage";

const PAGES: Record<PageKey, React.ComponentType<PageProps>> = {
  prompts: PromptsPage,
  transcription: TranscriptionPage,
  assistant: AssistantSettingsPage,
  reminders: RemindersPage,
  usage: UsagePage,
  providers: ProvidersPage,
  settings: SettingsPage,
};

export default function MainApp() {
  const [page, setPage] = useState<PageKey>("prompts");
  const load = useSettings((s) => s.load);

  // The failure is kept in the store; each page shows it with a Retry.
  useEffect(() => {
    load().catch(() => {});
  }, [load]);

  useEffect(() => {
    const unlisten = onNavigate((page) => {
      if (page in PAGES) setPage(page as PageKey);
    });
    return () => {
      unlisten.then((f) => f());
    };
  }, []);

  useAutoUpdateCheck();

  const Page = PAGES[page];
  return (
    <ThemeProvider>
      {/* The page curves away from the ink sidebar like the belly in the logo. */}
      <div className="bg-sidebar text-foreground flex h-screen">
        <AppSidebar page={page} onNavigate={setPage} />
        <main className="bg-background flex-1 overflow-y-auto rounded-tl-[2.25rem]">
          <Page onNavigate={setPage} />
        </main>
      </div>
    </ThemeProvider>
  );
}
