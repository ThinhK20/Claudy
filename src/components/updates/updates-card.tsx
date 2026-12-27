import { useEffect, useState } from "react";
import { getVersion } from "@tauri-apps/api/app";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { InlineStatus } from "@/components/inline-status";
import { Label } from "@/components/ui/label";
import { ToggleRow } from "@/components/toggle-row";
import { openReleaseNotes } from "@/lib/updates-api";
import { useUpdates, type UpdatePhase } from "@/lib/updates-store";

function statusText(phase: UpdatePhase, version: string | null, percent: number | null): string {
  switch (phase) {
    case "checking":
      return "Checking for updates…";
    case "upToDate":
      return "You have the latest version.";
    case "available":
      return `Version ${version} is available.`;
    case "installing":
      return percent === null
        ? `Updating to ${version}…`
        : `Updating to ${version}… ${percent}%`;
    case "idle":
      return "Updates come from Claudy's releases on GitHub.";
  }
}

interface UpdatesCardProps {
  autoCheck: boolean;
  onAutoCheckChange: (on: boolean) => void;
}

export function UpdatesCard({ autoCheck, onAutoCheckChange }: UpdatesCardProps) {
  const { phase, version, percent, error, check, install } = useUpdates();
  const [current, setCurrent] = useState<string | null>(null);

  useEffect(() => {
    getVersion().then(setCurrent).catch(() => {});
  }, []);

  return (
    <Card>
      <CardHeader>
        <CardTitle>Updates</CardTitle>
        <CardDescription>
          Claudy restarts to finish an update. Your settings and downloaded models stay.
        </CardDescription>
      </CardHeader>
      <CardContent className="flex flex-col gap-5">
        <div className="flex flex-col gap-2">
          <div className="flex items-center justify-between gap-4">
            <div>
              <Label>{current ? `Claudy ${current}` : "Claudy"}</Label>
              <p role="status" className="text-muted-foreground text-sm">
                {statusText(phase, version, percent)}
              </p>
            </div>
            <div className="flex shrink-0 gap-2">
              {phase === "available" ? (
                <>
                  <Button variant="outline" onClick={() => void openReleaseNotes().catch(() => {})}>
                    What's new
                  </Button>
                  <Button onClick={() => void install()}>Update and restart</Button>
                </>
              ) : (
                <Button
                  variant="outline"
                  disabled={phase === "checking" || phase === "installing"}
                  onClick={() => void check()}
                >
                  Check for updates
                </Button>
              )}
            </div>
          </div>
          {error && <InlineStatus>{error}</InlineStatus>}
        </div>
        <ToggleRow
          label="Check for updates automatically"
          description="Ask GitHub for a newer version when Claudy opens. Nothing is installed until you say so."
          checked={autoCheck}
          onChange={onAutoCheckChange}
        />
      </CardContent>
    </Card>
  );
}
