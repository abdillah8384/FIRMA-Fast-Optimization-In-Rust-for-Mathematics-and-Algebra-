export type ProblemClass =
  | "LP"
  | "MILP"
  | "QP"
  | "MIQP"
  | "SOCP"
  | "MISOCP"
  | "SDP"
  | "NLP"
  | "MINLP";

export type SolverKind =
  | "NativeRust"
  | "OpenSource"
  | "CommercialPlugin"
  | "ExternalDriver"
  | "GpuCloud";

export type CommercialVendor =
  | "Gurobi"
  | "Cplex"
  | "Xpress"
  | "Copt"
  | "Mosek"
  | "Knitro";

export interface SolverInfo {
  id: string;
  name: string;
  kind: SolverKind;
  available: boolean;
  version: string;
  supported_classes: ProblemClass[];
  dll_path: string | null;
  description: string;
}

export interface SolverCatalogEntry {
  id: string;
  name: string;
  category: "open_source" | "commercial";
  license: string;
  capabilities: string;
  usage_example: string;
  note: string;
  website_url: string;
  download_url: string;
  can_auto_download: boolean;
  installed: boolean;
  installed_path: string | null;
  can_remove: boolean;
  binary_hint: string;
}

export interface SolverActionResult {
  ok: boolean;
  solver_id: string;
  message: string;
  installed_path: string | null;
  elapsed_ms: number | null;
}

export interface BridgeConfig {
  enable_outer_approximation: boolean;
  initial_facets: number;
  tolerance: number;
  max_iterations: number;
}

export interface BridgeWarning {
  model_class: ProblemClass;
  solver_id: string;
  solver_name: string;
  solver_capabilities: ProblemClass[];
  reason: string;
  recommended_solvers: string[];
  can_bridge_outer_approx: boolean;
  bridge_description: string;
}

export interface TelemetryPoint {
  iteration: number;
  primal_bound: number;
  dual_bound: number;
  gap: number;
  cone_violation: number;
  time_ms: number;
}

export interface VarSolution {
  index: number;
  name: string;
  base_name: string;
  indices: string[];
  var_type: string;
  value: number;
  lower: number;
  upper: number;
}

export type SolveStatus =
  | "Optimal"
  | "Suboptimal"
  | "Infeasible"
  | "Unbounded"
  | "BridgeRequired"
  | "Error";

export interface SolveResponse {
  status: SolveStatus;
  solver_used: string;
  model_class: ProblemClass;
  objective: number | null;
  primal_values: number[];
  var_solutions: VarSolution[];
  solve_time_ms: number;
  iterations: number;
  mip_gap: number | null;
  bridge_used: string | null;
  bridge_warning: BridgeWarning | null;
  telemetry: TelemetryPoint[];
  logs: string[];
  infeasible_constraints: string[];
  /** Charts from the model's `plot` statements */
  plots?: PlotData[];
  /** Embedded solver pipeline diagnostics report */
  agent_report?: AgentReport | null;
}

export interface AgentSolverCandidate {
  solver_id: string;
  score: number;
  rationale: string;
}

export interface AgentRoutingDecision {
  primary_solver: string;
  fallback_chain: string[];
  recommended_threads: number;
  enable_outer_approximation: boolean;
  ranked_candidates: AgentSolverCandidate[];
}

export interface AgentCertificate {
  verified: boolean;
  solver_used: string;
  primal_residual: number;
  dual_residual: number;
  integrality_violation: number;
  mip_gap: number;
  notes: string[];
}

export interface AgentRepairAction {
  constraint_name: string;
  slack_var_name: string;
  max_allowed_slack: number;
  penalty_weight: number;
}

export interface AgentRepairPlan {
  auto_repair_allowed: boolean;
  escalates_to_hitl: boolean;
  hard_conflicts: string[];
  actions: AgentRepairAction[];
  explanation: string;
}

export interface AgentMessageItem {
  seq?: number;
  from: string;
  to: string;
  kind?: string;
  summary?: string;
  payload?: Record<string, unknown>;
}

export interface AgentBlackboard {
  run_id: string;
  license_tier?: string;
  messages?: AgentMessageItem[];
  [key: string]: unknown;
}

export interface AgentReport {
  status: string;
  routing: AgentRoutingDecision;
  certificate?: AgentCertificate | null;
  repair_plan?: AgentRepairPlan | null;
  executive_report: string;
  blackboard?: AgentBlackboard;
}

export interface SpyPoint {
  row: number;
  col: number;
  val: number;
}

export interface SparsityStats {
  n_rows: number;
  n_cols: number;
  nnz: number;
  density: number;
  min_abs_coeff: number;
  max_abs_coeff: number;
  condition_ratio: number;
  ill_conditioned: boolean;
  warning: string | null;
  spy_points: SpyPoint[];
}

export interface PreviewResult {
  ok: boolean;
  error: string | null;
  latex: string;
  unicode: string;
  model_name: string | null;
  problem_class: ProblemClass | null;
  model_tags: string[];
  reformulation_notes: string[];
  n_vars: number;
  n_constraints: number;
  n_soc_cones: number;
  n_psd_cones: number;
  compile_time_ms: number;
  sparsity: SparsityStats | null;
  requested_solver: string | null;
  /** `plot` statements; charts of variables have null values until solved */
  plots?: PlotData[];
  /** valid, but in the older FIRMA 2 layout (problem P { ... }) */
  legacy_syntax?: boolean;
}

export interface ColumnStats {
  name: string;
  is_numeric: boolean;
  count: number;
  numeric_count: number;
  min: number | null;
  max: number | null;
  mean: number | null;
  std_dev: number | null;
}

export interface TabularDataset {
  file_path: string;
  file_name: string;
  format: string;
  sheets: string[];
  active_sheet: string;
  headers: string[];
  rows: string[][];
  total_rows: number;
  column_stats: ColumnStats[];
}

export interface DataBinding {
  target_kind: "set" | "param";
  target_name: string;
  file_path: string;
  sheet: string | null;
  column: string;
}

export interface CommercialPluginConfig {
  vendor: CommercialVendor;
  dll_path: string;
  license_path: string | null;
  enabled: boolean;
  detected_version: string | null;
  symbols_ok: boolean;
}

export interface SymbolCheck {
  symbol: string;
  found: boolean;
}

export interface PluginProbeReport {
  vendor: CommercialVendor;
  dll_path: string;
  file_exists: boolean;
  library_loaded: boolean;
  detected_version: string | null;
  symbols: SymbolCheck[];
  all_required_found: boolean;
  message: string;
}

/** A chart from a `plot ...;` statement, with values filled in (null = not solved yet). */
export interface PlotData {
  kind: "bar" | "stacked" | "line" | "area" | "step" | "scatter" | "pie" | "heatmap" | "histogram";
  title: string;
  xlabel: string;
  ylabel: string;
  x: string[];
  series: { name: string; values: (number | null)[] }[];
  options: [string, string][];
  complete: boolean;
}
