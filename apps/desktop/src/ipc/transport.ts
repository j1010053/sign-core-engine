/** IPC transport only; DTO contracts remain in ../contracts. */
import { invoke } from "@tauri-apps/api/core";
import type { ZodType } from "zod";
import { uiErrorSchema, type UiError } from "../contracts";
import { withTrace } from "../debug";

export class LangCraftError extends Error implements UiError {
  readonly code: string;

  constructor(code: string, message: string) {
    super(message);
    this.name = "LangCraftError";
    this.code = code;
  }
}

function normalizeError(error: unknown): LangCraftError {
  const parsed = uiErrorSchema.safeParse(error);
  if (parsed.success) return new LangCraftError(parsed.data.code, parsed.data.message);
  if (error instanceof Error) return new LangCraftError("APP_CLIENT", error.message);
  return new LangCraftError("APP_CLIENT", String(error));
}

export async function call<T>(command: string, args: Record<string, unknown>, schema: ZodType<T>): Promise<T> {
  return withTrace("desktop::ipc", command, async () => {
    try {
      const raw = await invoke<unknown>(command, args);
      const parsed = schema.safeParse(raw);
      if (!parsed.success) {
        throw new LangCraftError(
          "UI_SCHEMA_MISMATCH",
          `LangCraft 與核心契約不相容：${parsed.error.issues[0]?.message ?? "unknown shape"}`,
        );
      }
      return parsed.data;
    } catch (error) {
      if (error instanceof LangCraftError) throw error;
      throw normalizeError(error);
    }
  });
}

export async function action(command: string, args: Record<string, unknown> = {}): Promise<void> {
  return withTrace("desktop::ipc", command, async () => {
    try {
      await invoke(command, args);
    } catch (error) {
      throw normalizeError(error);
    }
  });
}

/** This path deliberately keeps the original raw rejection shape. */
export function invokeRaw<T>(command: string, args: Record<string, unknown>): Promise<T> {
  return withTrace("desktop::ipc", command, () => invoke<T>(command, args));
}
