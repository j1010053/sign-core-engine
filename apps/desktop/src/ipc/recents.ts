/** Recent-project persistence. Enable CONLANG_LOG=desktop::recents=debug in browser storage. */
import { load } from "@tauri-apps/plugin-store";
import type { ProjectSummary } from "../contracts";
import { withTrace } from "../debug";

function openStore() {
  return load("recents.json", { autoSave: false, defaults: {} });
}

export type RecentProject = Pick<ProjectSummary, "path" | "name"> & { openedAt: string };

export async function readRecents(): Promise<RecentProject[]> {
  try {
    return await withTrace("desktop::recents", "read", async () => {
      const store = await openStore();
      return (await store.get<RecentProject[]>("projects")) ?? [];
    });
  } catch {
    return [];
  }
}

export async function rememberProject(project: ProjectSummary): Promise<void> {
  return withTrace("desktop::recents", "remember", async () => {
    const store = await openStore();
    const current = (await store.get<RecentProject[]>("projects")) ?? [];
    const next = [
      { path: project.path, name: project.name, openedAt: new Date().toISOString() },
      ...current.filter((item) => item.path !== project.path),
    ].slice(0, 12);
    await store.set("projects", next);
    await store.save();
  });
}

export async function forgetRecent(path: string): Promise<void> {
  return withTrace("desktop::recents", "forget", async () => {
    const store = await openStore();
    const current = (await store.get<RecentProject[]>("projects")) ?? [];
    await store.set("projects", current.filter((item) => item.path !== path));
    await store.save();
  });
}
