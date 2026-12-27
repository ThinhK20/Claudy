import { beforeEach, describe, expect, test, vi } from "vitest";
import {
  isCheckDue,
  progressPercent,
  RECHECK_AFTER_MS,
  useUpdates,
} from "@/lib/updates-store";
import { checkForUpdate, installUpdate } from "@/lib/updates-api";

vi.mock("@/lib/updates-api", () => ({
  checkForUpdate: vi.fn(),
  installUpdate: vi.fn(),
  onUpdateProgress: vi.fn(async () => () => {}),
}));

const initial = useUpdates.getState();

beforeEach(() => {
  vi.resetAllMocks();
  useUpdates.setState(initial, true);
});

describe("progressPercent", () => {
  test("rounds down and never passes 100", () => {
    expect(progressPercent({ downloaded: 999, total: 1000 })).toBe(99);
    expect(progressPercent({ downloaded: 1200, total: 1000 })).toBe(100);
  });

  test("has no answer without a total", () => {
    expect(progressPercent({ downloaded: 5, total: null })).toBeNull();
    expect(progressPercent({ downloaded: 5, total: 0 })).toBeNull();
  });
});

describe("isCheckDue", () => {
  test("is due at startup and again after the interval", () => {
    expect(isCheckDue(null, 0)).toBe(true);
    expect(isCheckDue(1000, 1000 + RECHECK_AFTER_MS - 1)).toBe(false);
    expect(isCheckDue(1000, 1000 + RECHECK_AFTER_MS)).toBe(true);
  });
});

describe("check", () => {
  test("offers a newer version", async () => {
    vi.mocked(checkForUpdate).mockResolvedValue({ version: "0.2.0" });
    await useUpdates.getState().check();
    expect(useUpdates.getState()).toMatchObject({ phase: "available", version: "0.2.0" });
  });

  test("says so when there is nothing newer", async () => {
    vi.mocked(checkForUpdate).mockResolvedValue(null);
    await useUpdates.getState().check();
    expect(useUpdates.getState()).toMatchObject({ phase: "upToDate", version: null });
  });

  test("reports a failure only when the user asked", async () => {
    vi.mocked(checkForUpdate).mockRejectedValue("offline");
    await useUpdates.getState().check({ quiet: true });
    expect(useUpdates.getState()).toMatchObject({ phase: "idle", error: null });
    await useUpdates.getState().check();
    expect(useUpdates.getState().error).toContain("offline");
  });

  test("keeps an update found earlier when a re-check fails", async () => {
    vi.mocked(checkForUpdate).mockResolvedValueOnce({ version: "0.2.0" });
    await useUpdates.getState().check();
    vi.mocked(checkForUpdate).mockRejectedValueOnce("offline");
    await useUpdates.getState().check({ quiet: true });
    expect(useUpdates.getState()).toMatchObject({ phase: "available", version: "0.2.0" });
  });
});

describe("install", () => {
  test("does nothing before an update is found", async () => {
    await useUpdates.getState().install();
    expect(installUpdate).not.toHaveBeenCalled();
  });

  test("a failed install can be retried", async () => {
    vi.mocked(checkForUpdate).mockResolvedValue({ version: "0.2.0" });
    vi.mocked(installUpdate).mockRejectedValue("bad signature");
    await useUpdates.getState().check();
    await useUpdates.getState().install();
    expect(useUpdates.getState()).toMatchObject({ phase: "available" });
    expect(useUpdates.getState().error).toContain("bad signature");
  });
});
