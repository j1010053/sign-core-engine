import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { load } from "@tauri-apps/plugin-store";
import type { ProjectSummary } from "../contracts";
import { forgetRecent, readRecents, rememberProject } from "./recents";

const store = vi.hoisted(() => ({ get: vi.fn(), set: vi.fn(), save: vi.fn() }));
vi.mock("@tauri-apps/plugin-store", () => ({ load: vi.fn(async () => store) }));

beforeEach(() => {
  vi.clearAllMocks();
  vi.mocked(load).mockResolvedValue(store as unknown as Awaited<ReturnType<typeof load>>);
  store.get.mockResolvedValue(null);
  localStorage.removeItem("CONLANG_LOG");
});
afterEach(() => vi.useRealTimers());

describe("recent-project persistence", () => {
  it("returns the same empty fallback for absent and unreadable storage", async () => {
    expect(await readRecents()).toEqual([]);
    vi.mocked(load).mockRejectedValueOnce(new Error("unavailable"));
    expect(await readRecents()).toEqual([]);
  });

  it("keeps newest first, removes the existing duplicate, and retains at most 12", async () => {
    vi.useFakeTimers();
    vi.setSystemTime(new Date("2026-10-02T00:00:00Z"));
    store.get.mockResolvedValue(Array.from({ length: 14 }, (_, i) => ({ path: `p${i}`, name: "old" })));
    await rememberProject({ path: "p5", name: "new" } as ProjectSummary);
    const entries = store.set.mock.calls[0][1] as Array<{ path: string }>;
    expect(entries).toHaveLength(12);
    expect(entries[0]).toEqual({ path: "p5", name: "new", openedAt: "2026-10-02T00:00:00.000Z" });
    expect(entries.filter((entry) => entry.path === "p5")).toHaveLength(1);
    expect(entries[1].path).toBe("p0");
    expect(store.save).toHaveBeenCalledOnce();
  });

  it("deletes only matching paths and preserves unrelated order", async () => {
    store.get.mockResolvedValue([{ path: "a" }, { path: "b" }, { path: "a" }, { path: "c" }]);
    await forgetRecent("a");
    expect(store.set).toHaveBeenCalledWith("projects", [{ path: "b" }, { path: "c" }]);
    expect(store.save).toHaveBeenCalledOnce();
  });

  it("propagates write failures without turning them into read fallbacks", async () => {
    const error = new Error("write blocked");
    vi.mocked(load).mockRejectedValue(error);
    await expect(forgetRecent("a")).rejects.toBe(error);
    await expect(rememberProject({ path: "a" } as ProjectSummary)).rejects.toBe(error);
  });
});
