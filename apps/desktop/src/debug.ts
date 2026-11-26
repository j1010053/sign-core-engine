/**
 * Browser debugging: localStorage.setItem("CONLANG_LOG", "desktop::ipc=debug")
 * or set VITE_CONLANG_LOG before starting Vite. Use "off" to disable logging.
 * This observes calls only: it never adds fields to IPC requests or responses.
 */
let sequence = 0;

function configuredTargets(): string {
  try {
    return localStorage.getItem("CONLANG_LOG") ?? import.meta.env.VITE_CONLANG_LOG ?? "";
  } catch {
    return import.meta.env.VITE_CONLANG_LOG ?? "";
  }
}

export function debugEnabled(module: string, configuration = configuredTargets()): boolean {
  let enabled = false;
  let specificity = -1;
  for (const raw of configuration.split(",")) {
    const directive = raw.trim();
    const [target, level, extra] = directive.split("=");
    if (extra !== undefined) continue;
    if (level === undefined) {
      if (specificity < 0 && ["off", "debug", "trace"].includes(target)) {
        enabled = target !== "off";
      }
      continue;
    }
    if (target && (module === target || module.startsWith(`${target}::`)) && target.length >= specificity) {
      if (!["off", "debug", "trace"].includes(level)) continue;
      enabled = level !== "off";
      specificity = target.length;
    }
  }
  return enabled;
}

function emit(event: Record<string, unknown>): void {
  try {
    console.debug(event);
  } catch {
    // An unavailable or replaced console must not alter business behavior.
  }
}

function errorMessage(error: unknown): string {
  try {
    return error instanceof Error ? error.message : String(error);
  } catch {
    // Even a throwing message getter/toString must preserve the original error.
    return "[unprintable error]";
  }
}

export function withTrace<T>(module: string, operation: string, work: () => Promise<T>): Promise<T> {
  if (!debugEnabled(module)) return work();
  const traceId = `ui-${++sequence}`;
  const context = { module, operation, traceId };
  emit({ ...context, event: "entry" });
  const failed = (error: unknown): never => {
    emit({ ...context, event: "error", error: errorMessage(error) });
    throw error;
  };
  let pending: Promise<T>;
  try {
    pending = work();
  } catch (error) {
    return failed(error); // Preserve a synchronous throw as well as rejections.
  }
  return pending.then((result) => {
    emit({ ...context, event: "complete" });
    return result;
  }, failed);
}
