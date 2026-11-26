import { afterEach, describe, expect, it, vi } from "vitest";
import { debugEnabled, withTrace } from "./debug";

afterEach(() => {
  localStorage.removeItem("CONLANG_LOG");
  vi.unstubAllEnvs();
  vi.restoreAllMocks();
});

describe("module debugging", () => {
  it("supports independent parent and child switches", () => {
    const config = "desktop=debug,desktop::recents=off";
    expect(debugEnabled("desktop::ipc", config)).toBe(true);
    expect(debugEnabled("desktop::recents", config)).toBe(false);
    expect(debugEnabled("desktop::recents::read", config)).toBe(false);
    expect(debugEnabled("language", config)).toBe(false);
    expect(debugEnabled("desktopExtra", config)).toBe(false);
    expect(debugEnabled("desktop::ipc", "desktop=invalid")).toBe(false);
  });

  it("is silent by default and preserves return values and rejection identity", async () => {
    vi.stubEnv("VITE_CONLANG_LOG", "");
    const output = vi.spyOn(console, "debug").mockImplementation(() => undefined);
    const value = { unchanged: true };
    const error = { code: "ORIGINAL" };
    expect(await withTrace("desktop::ipc", "read", async () => value)).toBe(value);
    await expect(withTrace("desktop::ipc", "fail", async () => { throw error; })).rejects.toBe(error);
    expect(output).not.toHaveBeenCalled();
  });

  it("correlates concurrent calls without mixing their error and completion events", async () => {
    localStorage.setItem("CONLANG_LOG", "desktop::ipc=debug");
    const output = vi.spyOn(console, "debug").mockImplementation(() => undefined);
    const error = new Error("original failure");
    await Promise.allSettled([
      withTrace("desktop::ipc", "ok", async () => 7),
      withTrace("desktop::ipc", "fail", async () => { throw error; }),
      withTrace("desktop::recents", "hidden", async () => 0),
    ]);
    const events = output.mock.calls.map(([event]) => event as { traceId: string; operation: string; event: string });
    expect(events).toHaveLength(4);
    for (const operation of ["ok", "fail"]) {
      const own = events.filter((event) => event.operation === operation);
      expect(own).toHaveLength(2);
      expect(own[0].traceId).toBe(own[1].traceId);
      expect(own[0].event).toBe("entry");
      expect(own[1].event).toBe(operation === "ok" ? "complete" : "error");
    }
    expect(events[0].traceId).not.toBe(events[1].traceId);
  });

  it("does not let a broken logging sink change business behavior", async () => {
    localStorage.setItem("CONLANG_LOG", "debug");
    vi.spyOn(console, "debug").mockImplementation(() => { throw new Error("sink unavailable"); });
    expect(await withTrace("desktop::ipc", "ok", async () => 9)).toBe(9);
  });

  it("preserves synchronous throws and unprintable rejection objects", async () => {
    localStorage.setItem("CONLANG_LOG", "debug");
    vi.spyOn(console, "debug").mockImplementation(() => undefined);
    const error = { toString() { throw new Error("cannot stringify"); } };
    let caught: unknown;
    try {
      withTrace("desktop::ipc", "sync", () => { throw error; });
    } catch (value) {
      caught = value;
    }
    expect(caught).toBe(error);
    await expect(withTrace("desktop::ipc", "async", async () => { throw error; })).rejects.toBe(error);
  });
});
