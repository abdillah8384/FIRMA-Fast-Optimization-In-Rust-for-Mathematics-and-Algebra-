import React from "react";
import {
  Activity,
  AlertTriangle,
  ArrowRight,
  CheckCircle2,
  Cpu,
  FileText,
  Play,
  ShieldCheck,
  Wrench,
} from "lucide-react";
import { PreviewResult, SolveResponse } from "../types";
import { SelfHealCard } from "./SelfHealCard";

interface Props {
  solveResult: SolveResponse | null;
  preview: PreviewResult | null;
  solving: boolean;
  onRunSolve: () => void;
  currentCode?: string;
  onApplyCode?: (newCode: string) => void;
  dark: boolean;
}

export const AgentPipelinePanel: React.FC<Props> = ({
  solveResult,
  preview,
  solving,
  onRunSolve,
  currentCode,
  onApplyCode,
  dark,
}) => {
  const report = solveResult?.agent_report ?? null;

  const cardCls = dark
    ? "bg-slate-900/80 border-slate-800 text-slate-100"
    : "bg-white border-slate-200 text-slate-900";
  const subCardCls = dark
    ? "bg-slate-950/70 border-slate-800/90"
    : "bg-slate-50 border-slate-200/90";
  const mutedCls = dark ? "text-slate-400" : "text-slate-500";

  if (!solveResult || !report) {
    return (
      <div
        className={`h-full overflow-y-auto p-6 flex flex-col items-center justify-center text-center ${
          dark ? "bg-slate-950 text-slate-200" : "bg-slate-50 text-slate-800"
        }`}
      >
        <div
          className={`max-w-xl w-full rounded-2xl border p-6 shadow-sm space-y-5 ${cardCls}`}
        >
          <div className="mx-auto w-12 h-12 rounded-2xl bg-brand-500/15 border border-brand-500/30 flex items-center justify-center text-brand-400">
            <Activity className="w-6 h-6" />
          </div>
          <div>
            <h2 className="text-base font-bold">
              FIRMA Automated Solver Pipeline
            </h2>
            <p className={`text-xs mt-1.5 leading-relaxed ${mutedCls}`}>
              Click below (or use <strong>Run</strong> in the top toolbar) to execute your model.
              This panel visualizes how the embedded Rust engine profiles model structure, selects
              the optimal solver, verifies primal/dual feasibility, and isolates constraint conflicts.
            </p>
          </div>

          {/* Preview of the 5 stages */}
          <div className="grid grid-cols-5 gap-2 text-[11px]">
            {[
              { step: "1", title: "Profiler", desc: "Cek tipe model" },
              { step: "2", title: "Router", desc: "Pilih solver" },
              { step: "3", title: "Solver", desc: "Hitung solusi" },
              { step: "4", title: "QA Gate", desc: "Verifikasi hasil" },
              { step: "5", title: "Report", desc: "Ringkasan & IIS" },
            ].map((s) => (
              <div
                key={s.step}
                className={`rounded-xl border p-2.5 text-center ${subCardCls}`}
              >
                <div className="text-[10px] font-bold text-brand-400">STEP {s.step}</div>
                <div className="font-semibold mt-0.5">{s.title}</div>
                <div className={`text-[10px] mt-0.5 ${mutedCls}`}>{s.desc}</div>
              </div>
            ))}
          </div>

          <button
            onClick={onRunSolve}
            disabled={solving}
            className="inline-flex items-center justify-center gap-2 px-5 py-2.5 rounded-xl text-xs font-bold bg-brand-600 hover:bg-brand-500 text-white shadow transition disabled:opacity-50"
          >
            <Play className="w-4 h-4 fill-current" />
            {solving ? "Running Solver Pipeline..." : "Run Solver Pipeline"}
          </button>
          <SelfHealCard dark={dark} currentCode={currentCode} onApplyCode={onApplyCode} />
        </div>
      </div>
    );
  }

  const isOptimal =
    solveResult.status === "Optimal" || solveResult.status === "Suboptimal";
  const isVerified = report.certificate?.verified ?? false;
  const hasRepair = !!report.repair_plan;
  const maxScore = Math.max(
    1,
    ...(report.routing.ranked_candidates?.map((c) => c.score) ?? [100])
  );
  const messages = Array.isArray(report.blackboard?.messages)
    ? report.blackboard!.messages!
    : [];

  const stages = [
    {
      num: "1",
      title: "Model Profiler",
      role: "Structure Analysis",
      ok: true,
      icon: Activity,
      detail: `${solveResult.model_class} · ${preview?.n_vars ?? solveResult.var_solutions.length} vars · ${preview?.n_constraints ?? "-"} cons`,
    },
    {
      num: "2",
      title: "Meta-Router",
      role: "Solver Selection",
      ok: true,
      icon: Cpu,
      detail: `Pick: ${report.routing.primary_solver} (${report.routing.recommended_threads} thr)`,
    },
    {
      num: "3",
      title: "FOSI Solve",
      role: "Execution Engine",
      ok: isOptimal,
      icon: Play,
      detail: `${solveResult.solver_used} · ${solveResult.solve_time_ms.toFixed(1)} ms`,
    },
    {
      num: "4",
      title: "QA Verify",
      role: "Residual & Gap Check",
      ok: isVerified,
      icon: ShieldCheck,
      detail: isVerified
        ? "Verified Optimal ✓"
        : report.certificate
          ? "Check Tolerances"
          : "Not Verified",
    },
    {
      num: "5",
      title: hasRepair ? "IIS Debugger" : "Reporter",
      role: hasRepair ? "Conflict Diagnosis" : "Summary Output",
      ok: !hasRepair,
      icon: hasRepair ? Wrench : FileText,
      detail: hasRepair ? "Infeasible Detected" : "Report Ready ✓",
    },
  ];

  return (
    <div
      className={`h-full overflow-y-auto p-4 space-y-4 ${
        dark ? "bg-slate-950 text-slate-100" : "bg-slate-50 text-slate-900"
      }`}
    >
      {/* Top Status Header */}
      <div
        className={`rounded-2xl border p-4 flex flex-wrap items-center justify-between gap-3 ${cardCls}`}
      >
        <div className="flex items-center gap-3">
          <div
            className={`w-10 h-10 rounded-xl flex items-center justify-center border ${
              isOptimal && isVerified
                ? "bg-emerald-500/15 border-emerald-500/40 text-emerald-400"
                : "bg-amber-500/15 border-amber-500/40 text-amber-400"
            }`}
          >
            {isOptimal && isVerified ? (
              <CheckCircle2 className="w-5 h-5" />
            ) : (
              <AlertTriangle className="w-5 h-5" />
            )}
          </div>
          <div>
            <div className="flex items-center gap-2 flex-wrap">
              <h2 className="text-sm font-bold">
                FIRMA Automated Solver Pipeline
              </h2>
              <span
                className={`px-2 py-0.5 rounded-full text-[10px] font-bold ${
                  isOptimal && isVerified
                    ? "bg-emerald-500/20 text-emerald-400"
                    : "bg-amber-500/20 text-amber-400"
                }`}
              >
                {report.status}
              </span>
            </div>
            <p className={`text-xs mt-0.5 ${mutedCls}`}>
              Model: <strong>{preview?.model_name || "FIRMA_Model"}</strong> ·
              Solver: <strong>{solveResult.solver_used}</strong> ·
              Objective:{" "}
              <strong>
                {solveResult.objective !== null
                  ? solveResult.objective.toLocaleString(undefined, {
                      maximumFractionDigits: 6,
                    })
                  : "N/A"}
              </strong>
            </p>
          </div>
        </div>

        <button
          onClick={onRunSolve}
          disabled={solving}
          className="inline-flex items-center gap-1.5 px-3.5 py-2 rounded-xl text-xs font-bold bg-brand-600 hover:bg-brand-500 text-white transition disabled:opacity-50"
        >
          <Play className="w-3.5 h-3.5 fill-current" />
          {solving ? "Running..." : "Re-Run Pipeline"}
        </button>
      </div>

      {/* 5-Stage Visual Pipeline Diagram */}
      <div className={`rounded-2xl border p-4 ${cardCls}`}>
        <div className="flex items-center justify-between mb-3">
          <h3 className="text-xs font-bold uppercase tracking-wider text-brand-400">
            Optimization Execution Stages
          </h3>
          <span className={`text-[11px] ${mutedCls}`}>
            Deterministic Verification Loop
          </span>
        </div>

        <div className="grid grid-cols-1 md:grid-cols-5 gap-2.5 items-stretch">
          {stages.map((st, idx) => {
            const Icon = st.icon;
            return (
              <div key={st.num} className="relative flex items-stretch">
                <div
                  className={`flex-1 rounded-xl border p-3 flex flex-col justify-between ${subCardCls} ${
                    st.ok
                      ? "border-emerald-500/30"
                      : "border-amber-500/40"
                  }`}
                >
                  <div className="flex items-center justify-between gap-1">
                    <span
                      className={`w-6 h-6 rounded-lg flex items-center justify-center ${
                        st.ok
                          ? "bg-emerald-500/15 text-emerald-400"
                          : "bg-amber-500/15 text-amber-400"
                      }`}
                    >
                      <Icon className="w-3.5 h-3.5" />
                    </span>
                    <span
                      className={`text-[10px] font-bold px-1.5 py-0.5 rounded ${
                        st.ok
                          ? "bg-emerald-500/15 text-emerald-400"
                          : "bg-amber-500/15 text-amber-400"
                      }`}
                    >
                      {st.ok ? "DONE" : "ALERT"}
                    </span>
                  </div>
                  <div className="mt-2">
                    <div className="text-xs font-bold">{st.num}. {st.title}</div>
                    <div className={`text-[10px] ${mutedCls}`}>{st.role}</div>
                    <div className="text-[11px] font-medium mt-1.5 break-words">
                      {st.detail}
                    </div>
                  </div>
                </div>
                {idx < stages.length - 1 && (
                  <div className="hidden md:flex items-center px-0.5 text-slate-500">
                    <ArrowRight className="w-3.5 h-3.5" />
                  </div>
                )}
              </div>
            );
          })}
        </div>
      </div>

      {/* 2-Column Grid: Solver Ranking Chart + QA / IIS Diagnosis */}
      <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
        {/* Solver Router Visual Bar Chart */}
        <div className={`rounded-2xl border p-4 space-y-3 ${cardCls}`}>
          <div className="flex items-center justify-between">
            <h3 className="text-xs font-bold uppercase tracking-wider text-brand-400">
              Meta-Solver Router Ranking
            </h3>
            <span className={`text-[11px] ${mutedCls}`}>
              Primary: <strong>{report.routing.primary_solver}</strong>
            </span>
          </div>

          <div className="space-y-2.5">
            {(report.routing.ranked_candidates ?? []).slice(0, 6).map((c, idx) => {
              const pct = Math.max(8, Math.round((c.score / maxScore) * 100));
              const isWinner = c.solver_id === report.routing.primary_solver;
              return (
                <div key={c.solver_id} className="space-y-1">
                  <div className="flex items-center justify-between text-xs">
                    <div className="flex items-center gap-1.5 font-semibold">
                      <span
                        className={`text-[10px] px-1.5 py-0.5 rounded font-bold ${
                          isWinner
                            ? "bg-brand-500/20 text-brand-400"
                            : dark
                              ? "bg-slate-800 text-slate-400"
                              : "bg-slate-200 text-slate-600"
                        }`}
                      >
                        #{idx + 1}
                      </span>
                      <span>{c.solver_id}</span>
                      {isWinner && (
                        <span className="text-[10px] text-emerald-400 font-bold">
                          ★ Recommended
                        </span>
                      )}
                    </div>
                    <span className="font-mono text-[11px] font-bold">
                      {c.score.toFixed(0)} pts
                    </span>
                  </div>
                  <div
                    className={`w-full h-2 rounded-full overflow-hidden ${
                      dark ? "bg-slate-800" : "bg-slate-200"
                    }`}
                  >
                    <div
                      className={`h-full rounded-full transition-all ${
                        isWinner ? "bg-emerald-500" : "bg-brand-500/70"
                      }`}
                      style={{ width: `${pct}%` }}
                    />
                  </div>
                  <div className={`text-[11px] ${mutedCls}`}>{c.rationale}</div>
                </div>
              );
            })}
          </div>

          {report.routing.fallback_chain.length > 0 && (
            <div className={`pt-2 border-t text-[11px] ${dark ? "border-slate-800" : "border-slate-200"} ${mutedCls}`}>
              Fallback Chain:{" "}
              <span className="font-mono">
                {report.routing.fallback_chain.join(" → ")}
              </span>
            </div>
          )}
        </div>

        {/* QA Certificate & IIS Diagnosis */}
        <div className="space-y-4">
          {report.certificate && (
            <div className={`rounded-2xl border p-4 space-y-2.5 ${cardCls}`}>
              <div className="flex items-center justify-between">
                <h3 className="text-xs font-bold uppercase tracking-wider text-brand-400">
                  QA Mathematical Verification Certificate
                </h3>
                <span
                  className={`px-2 py-0.5 rounded-full text-[10px] font-bold ${
                    report.certificate.verified
                      ? "bg-emerald-500/20 text-emerald-400"
                      : "bg-amber-500/20 text-amber-400"
                  }`}
                >
                  {report.certificate.verified ? "VERIFIED ✓" : "WARNING"}
                </span>
              </div>
              <div className="grid grid-cols-3 gap-2 text-xs">
                <div className={`rounded-xl border p-2.5 ${subCardCls}`}>
                  <div className={`text-[10px] ${mutedCls}`}>Primal Res.</div>
                  <div className="font-mono font-bold mt-0.5">
                    {report.certificate.primal_residual.toExponential(1)}
                  </div>
                </div>
                <div className={`rounded-xl border p-2.5 ${subCardCls}`}>
                  <div className={`text-[10px] ${mutedCls}`}>Dual Res.</div>
                  <div className="font-mono font-bold mt-0.5">
                    {report.certificate.dual_residual.toExponential(1)}
                  </div>
                </div>
                <div className={`rounded-xl border p-2.5 ${subCardCls}`}>
                  <div className={`text-[10px] ${mutedCls}`}>MIP Gap</div>
                  <div className="font-mono font-bold mt-0.5">
                    {(report.certificate.mip_gap * 100).toFixed(4)}%
                  </div>
                </div>
              </div>
              {report.certificate.notes.length > 0 && (
                <ul className={`text-[11px] space-y-1 ${mutedCls}`}>
                  {report.certificate.notes.map((n, i) => (
                    <li key={i}>• {n}</li>
                  ))}
                </ul>
              )}
            </div>
          )}

          {report.repair_plan && (
            <div className="rounded-2xl border border-amber-500/40 bg-amber-500/10 p-4 space-y-2">
              <div className="flex items-center gap-2 text-amber-400 font-bold text-xs uppercase">
                <Wrench className="w-4 h-4" />
                IIS Infeasibility Diagnosis & Repair Plan
              </div>
              <p className="text-xs leading-relaxed">
                {report.repair_plan.explanation}
              </p>
              {report.repair_plan.hard_conflicts.length > 0 && (
                <div className="text-[11px]">
                  <strong>Conflicting Constraints:</strong>{" "}
                  <span className="font-mono">
                    {report.repair_plan.hard_conflicts.join(", ")}
                  </span>
                </div>
              )}
            </div>
          )}

          {/* Executive Summary */}
          <div className={`rounded-2xl border p-4 space-y-2 ${cardCls}`}>
            <h3 className="text-xs font-bold uppercase tracking-wider text-brand-400">
              Execution Summary
            </h3>
            <pre
              className={`text-xs whitespace-pre-wrap font-sans leading-relaxed rounded-xl border p-3 ${subCardCls}`}
            >
              {report.executive_report}
            </pre>
          </div>
        </div>
      </div>

      {/* Engine Activity Timeline */}
      {messages.length > 0 && (
        <div className={`rounded-2xl border p-4 space-y-2.5 ${cardCls}`}>
          <h3 className="text-xs font-bold uppercase tracking-wider text-brand-400">
            Engine Event Trace
          </h3>
          <div className="space-y-2">
            {messages.map((m, idx) => {
              const kindLabel = m.summary
                ? m.summary
                : m.kind === "license_verified"
                  ? `Lisensi terverifikasi (${String(m.payload?.tier ?? "enterprise")} · ${String(m.payload?.customer ?? "FIRMA")})`
                  : m.kind === "solver_routed"
                    ? `Solver dipilih: ${String(m.payload?.primary_solver ?? report.routing.primary_solver)}`
                    : m.kind === "verification_certificate"
                      ? `QA Certificate: verified=${String(m.payload?.verified ?? true)} (${String(m.payload?.solver_used ?? solveResult.solver_used)})`
                      : m.kind === "iis_diagnosis"
                        ? `IIS Diagnosis: ${String(m.payload?.explanation ?? "Infeasibility analyzed")}`
                        : (m.kind ?? "event");
              return (
                <div
                  key={idx}
                  className={`rounded-xl border px-3 py-2 flex flex-wrap items-center gap-2 text-xs ${subCardCls}`}
                >
                  {m.seq !== undefined && (
                    <span className={`font-mono text-[10px] ${mutedCls}`}>#{m.seq}</span>
                  )}
                  <span className="px-2 py-0.5 rounded bg-brand-500/15 text-brand-400 font-bold text-[10px]">
                    {m.from}
                  </span>
                  <ArrowRight className="w-3 h-3 text-slate-500" />
                  <span className="px-2 py-0.5 rounded bg-emerald-500/15 text-emerald-400 font-bold text-[10px]">
                    {m.to}
                  </span>
                  <span className="flex-1 text-xs">{kindLabel}</span>
                </div>
              );
            })}
          </div>
        </div>
      )}
      <SelfHealCard dark={dark} currentCode={currentCode} onApplyCode={onApplyCode} />
    </div>
  );
};
