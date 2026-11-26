import { beforeEach, describe, expect, it, vi } from "vitest";
import { z } from "zod";
import { invoke } from "@tauri-apps/api/core";
import { action, call, invokeRaw, LangCraftError } from "./transport";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

beforeEach(() => {
  vi.mocked(invoke).mockReset();
  localStorage.removeItem("CONLANG_LOG");
});

describe("IPC transport compatibility", () => {
  it("passes the original command and arguments without trace fields", async () => {
    vi.mocked(invoke).mockResolvedValue({ value: "ok" });
    const args = { source: "original" };
    expect(await call("read", args, z.object({ value: z.string() }))).toEqual({ value: "ok" });
    expect(invoke).toHaveBeenCalledExactlyOnceWith("read", args);
  });

  it("retains validation failure code and message prefix", async () => {
    vi.mocked(invoke).mockResolvedValue({ value: 1 });
    await expect(call("read", {}, z.object({ value: z.string() }))).rejects.toMatchObject({
      code: "UI_SCHEMA_MISMATCH",
      message: expect.stringContaining("LangCraft 與核心契約不相容："),
    });
  });

  it.each([
    [{ code: "APP_NO_PROJECT", message: "no project" }, "APP_NO_PROJECT", "no project"],
    [new Error("offline"), "APP_CLIENT", "offline"],
    ["raw failure", "APP_CLIENT", "raw failure"],
  ])("retains error normalization for calls and actions", async (error, code, message) => {
    vi.mocked(invoke).mockRejectedValue(error);
    await expect(call("read", {}, z.string())).rejects.toMatchObject({ code, message });
    await expect(action("write")).rejects.toMatchObject({ code, message });
  });

  it("preserves existing client error identity on the validated call path", async () => {
    const error = new LangCraftError("CUSTOM", "original");
    vi.mocked(invoke).mockRejectedValue(error);
    await expect(call("read", {}, z.string())).rejects.toBe(error);
  });

  it("keeps the raw annotation path's rejection unnormalized", async () => {
    const error = { opaque: true };
    vi.mocked(invoke).mockRejectedValue(error);
    await expect(invokeRaw("read_annotation", { path: "note.md" })).rejects.toBe(error);
  });
});
