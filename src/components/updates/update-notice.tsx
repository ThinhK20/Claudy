import { Button } from "@/components/ui/button";
import { InlineStatus } from "@/components/inline-status";
import { Progress } from "@/components/ui/progress";
import { useUpdates } from "@/lib/updates-store";

/** Foot of the sidebar: appears on every page once there is an update. */
export function UpdateNotice() {
  const { phase, version, percent, error, install } = useUpdates();
  if (!version) return null;
  const installing = phase === "installing";

  return (
    <section
      aria-label="Update"
      className="border-sidebar-border mt-auto flex flex-col gap-2 rounded-md border p-3 text-sm"
    >
      <p role="status" className="font-medium">
        {installing ? `Updating to ${version}…` : `Claudy ${version} is available`}
      </p>
      {installing ? (
        <Progress value={percent ?? 0} aria-label="Update download" />
      ) : (
        <Button size="sm" disabled={phase !== "available"} onClick={() => void install()}>
          Update and restart
        </Button>
      )}
      {error && <InlineStatus>{error}</InlineStatus>}
    </section>
  );
}
