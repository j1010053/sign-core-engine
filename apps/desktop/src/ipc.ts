/** Public facade: request shapes and exported API names are unchanged. */
import { action, call, invokeRaw } from "./ipc/transport";
export { LangCraftError } from "./ipc/transport";
export { readRecents, rememberProject, forgetRecent } from "./ipc/recents";
export type { RecentProject } from "./ipc/recents";
import {
  authoringCatalogSchema,
  authoringMoveOptionsSchema,
  derivationViewSchema,
  evolutionTreeSchema,
  groupingViewSchema,
  intelligibilityViewSchema,
  lexiconViewSchema,
  nodeDetailSchema,
  packageCatalogSchema,
  pendingChangeSchema,
  projectSummarySchema,
  proposalsViewSchema,
  rebasePreviewSchema,
  sourceReconcileSchema,
  sourceViewSchema,
  statsViewSchema,
  weightConfigSchema,
  type EvolutionState,
  type GroupingQuery,
  type LexiconQuery,
  type PackageSelection,
  type ProposalQuery,
  type SegmentWeight,
  type StructuredEditInput,
} from "./contracts";

const optionalSummarySchema = projectSummarySchema.nullable();

export const api = {
  summary: () => call("project_summary", {}, optionalSummarySchema),
  openProject: (path: string, discardDirty = false) =>
    call("open_project", { path, discardDirty }, projectSummarySchema),
  createProject: (input: {
    path: string;
    /** 省略 ⇒ 空白專案(引擎的 canonical empty root,P28)。 */
    sourcePath?: string;
    name?: string;
    namespace: string;
    discardDirty?: boolean;
  }) => call("create_project", { ...input, discardDirty: input.discardDirty ?? false }, projectSummarySchema),
  closeProject: (discardDirty = false) => action("close_project", { discardDirty }),
  packageCatalog: () => call("package_catalog", {}, packageCatalogSchema),
  configurePackages: (input: PackageSelection) =>
    call("configure_packages", { input }, projectSummarySchema),
  weightConfig: () => call("weight_config", {}, weightConfigSchema),
  setWeights: (entries: SegmentWeight[]) => call("set_weights", { entries }, weightConfigSchema),
  tree: () => call("tree", {}, evolutionTreeSchema),
  selectNode: (id: string) => call("select_node", { id }, nodeDetailSchema),
  lexicon: (query: LexiconQuery) => call("lexicon", { query }, lexiconViewSchema),
  nodeDetail: () => call("node_detail", {}, nodeDetailSchema),
  setLabel: (label?: string) => call("set_label", { label: label || null }, nodeDetailSchema),
  setState: (value: EvolutionState) => call("set_state", { value }, nodeDetailSchema),
  readAnnotation: (path: string) => invokeRaw<string>("read_annotation", { path }),
  writeAnnotation: (path: string, content: string) =>
    call("write_annotation", { path, content }, nodeDetailSchema),
  beginEdit: (namespace: string) => call("begin_edit", { namespace }, pendingChangeSchema),
  pendingChange: () => call("pending_change", {}, pendingChangeSchema),
  replacePendingSource: (source: string) =>
    call("replace_pending_source", { source }, pendingChangeSchema),
  authoringCatalog: () => call("authoring_catalog", {}, authoringCatalogSchema),
  authoringMoveOptions: (target: string, revision: string) =>
    call(
      "authoring_move_options",
      { target, revision },
      authoringMoveOptionsSchema,
    ),
  stageStructuredEdit: (input: StructuredEditInput) =>
    call("stage_structured_edit", { input }, pendingChangeSchema),
  stageSoundChange: (rule: string, home = "Core", revision?: string) =>
    call(
      "stage_sound_change",
      { input: { rule, home, ...(revision ? { revision } : {}) } },
      pendingChangeSchema,
    ),
  discardLastEdit: () => call("discard_last_edit", {}, pendingChangeSchema),
  saveWorkingCopy: (path: string) => action("save_working_copy", { path }),
  saveWorkingCopySource: (path: string, source: string) =>
    call("save_working_copy_source", { path, source }, pendingChangeSchema),
  loadWorkingCopy: (path: string) => call("load_working_copy", { path }, pendingChangeSchema),
  commit: (label?: string) => call("commit_change", { label: label || null }, nodeDetailSchema),
  saveProject: () => call("save_project", {}, projectSummarySchema),
  undo: () => call("undo_navigation", {}, nodeDetailSchema),
  redo: () => call("redo_navigation", {}, nodeDetailSchema),
  removeActiveLeaf: () => call("remove_active_leaf", {}, evolutionTreeSchema),
  propose: (query: ProposalQuery) => call("propose", { query }, proposalsViewSchema),
  adoptProposal: (query: ProposalQuery, index: number) =>
    call("adopt_proposal", { query, index }, pendingChangeSchema),
  stats: (inventory: string[]) => call("stats", { inventory }, statsViewSchema),
  grouping: (query: GroupingQuery) => call("grouping", { query }, groupingViewSchema),
  assignGroup: (query: GroupingQuery, node: string, group: string) =>
    call("assign_group", { query, node, group }, groupingViewSchema),
  labelGroup: (query: GroupingQuery, group: string, label: string) =>
    call("label_group", { query, group, label }, groupingViewSchema),
  intelligibility: (source: string, target: string) =>
    call("intelligibility", { source, target }, intelligibilityViewSchema),
  derivation: (sign: string) => call("derivation", { sign }, derivationViewSchema),
  source: () => call("source", {}, sourceViewSchema),
  reconcileSource: (source: string) =>
    call("reconcile_source", { source }, sourceReconcileSchema),
  previewRebase: (node: string, onto: string) =>
    call("preview_rebase", { node, onto }, rebasePreviewSchema),
  applyRebase: (node: string, onto: string) =>
    call("apply_rebase", { node, onto }, rebasePreviewSchema),
};
