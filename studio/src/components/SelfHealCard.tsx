import React, { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { AlertTriangle, CheckCircle2, Cpu, RefreshCw, ShieldCheck, Wifi, WifiOff, Wrench } from "lucide-react";

interface DiagnosticIssue {
  id: string;
  severity: "critical" | "warning" | "info" | string;
  category: string;
  title: string;
  detail: string;
  auto_fixable: boolean;
  suggested_action: string;
}

interface DiagnosticReport {
  firma_version: string;
  internet_online: boolean;
  cloud_ai_configured: boolean;
  local_ai_endpoint?: string | null;
  local_ai_model?: string | null;
  recommended_mode: string;
  available_solvers: number;
  total_solvers: number;
  update_available: boolean;
  latest_version?: string | null;
  issues: DiagnosticIssue[];
  summary: string;
}

interface AutoRepairResult {
  ok: boolean;
  engine_used: string;
  verified_by_compiler: boolean;
  repaired_code?: string | null;
  applied_fixes: string[];
  remaining_error?: string | null;
  summary: string;
}

interface Props {
  dark: boolean;
  currentCode?: string;
  onApplyCode?: (newCode: string) => void;
}

export const SelfHealCard: React.FC<Props> = ({ dark, currentCode, onApplyCode }) => {
  const [report, setReport] = useState<DiagnosticReport | null>(null);
  const [repairRes, setRepairRes] = useState<AutoRepairResult | null>(null);
  const [busy, setBusy] = useState<"diag" | "repair" | null>(null);
  const [err, setErr] = useState<string | null>(null);

  const runDiagnostics = async () => {
    setBusy("diag");
    setErr(null);
    setRepairRes(null);
    try {
      const r = await invoke<DiagnosticReport>("run_self_diagnostics", {
        currentCode: currentCode ?? null,
      });
      setReport(r);
    } catch (e) {
      setErr(String(e));
    } finally {
      setBusy(null);
    }
  };

  const runAutoRepair = async () => {
    if (!currentCode) return;
    setBusy("repair");
    setErr(null);
    try {
      const modelIssue = report?.issues.find((i) => i.category === "model");
      const res = await invoke<AutoRepairResult>("auto_repair_bugs", {
        code: currentCode,
        errorContext: modelIssue?.detail ?? null,
      });
      setRepairRes(res);
      if (res.repaired_code && onApplyCode && res.verified_by_compiler) {
        onApplyCode(res.repaired_code);
      }
    } catch (e) {
      setErr(String(e));
    } finally {
      setBusy(null);
    }
  };

  const cardCls = dark
    ? "bg-slate-900/80 border-slate-800 text-slate-100"
    : "bg-white border-slate-200 text-slate-900";

  return (
    <div className={`w-full rounded-2xl border p-4 space-y-3 text-left text-xs ${cardCls}`}>
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex items-center gap-2">
          <ShieldCheck className="w-4 h-4 text-emerald-400" />
          <div>
            <div className="font-bold">Model Diagnostics &amp; Auto-Repair</div>
            <div className="text-[10px] text-slate-400">
              Check compiler diagnostics, solver availability, and apply automated fixes
            </div>
          </div>
        </div>
        <div className="flex items-center gap-1.5">
          <button
            onClick={() => void runDiagnostics()}
            disabled={busy !== null}
            className={`px-2.5 py-1.5 rounded-lg border text-[11px] font-semibold flex items-center gap-1 ${
              dark ? "border-slate-700 hover:bg-slate-800" : "border-slate-300 hover:bg-slate-100"
            } disabled:opacity-50`}
          >
            <RefreshCw className={`w-3.5 h-3.5 ${busy === "diag" ? "animate-spin" : ""}`} />
            Check Bugs
          </button>
          <button
            onClick={() => void runAutoRepair()}
            disabled={busy !== null || !currentCode}
            className="px-2.5 py-1.5 rounded-lg bg-emerald-600 hover:bg-emerald-500 text-white text-[11px] font-semibold flex items-center gap-1 disabled:opacity-50"
          >
            <Wrench className={`w-3.5 h-3.5 ${busy === "repair" ? "animate-pulse" : ""}`} />
            Auto-Repair
          </button>
        </div>
      </div>

      {err && (
        <div className="p-2.5 rounded-lg border border-rose-500/40 bg-rose-500/10 text-rose-300 text-[11px]">
          {err}
        </div>
      )}

      {report && (
        <div className="space-y-2">
          <div className="flex flex-wrap items-center gap-2 text-[10px]">
            <span className={`px-2 py-0.5 rounded-full border flex items-center gap-1 ${report.internet_online ? "border-emerald-500/40 text-emerald-400" : "border-slate-700 text-slate-400"}`}>
              {report.internet_online ? <Wifi className="w-3 h-3" /> : <WifiOff className="w-3 h-3" />}
              {report.internet_online ? "Internet Online" : "Offline"}
            </span>
            <span className="px-2 py-0.5 rounded-full border border-slate-700 flex items-center gap-1">
              <Cpu className="w-3 h-3 text-brand-400" />
              Engine: {report.recommended_mode}
            </span>
            <span className="px-2 py-0.5 rounded-full border border-slate-700">
              Solvers: {report.available_solvers}/{report.total_solvers}
            </span>
            {report.local_ai_endpoint && (
              <span className="px-2 py-0.5 rounded-full border border-sky-500/40 text-sky-400">
                Local Engine: {report.local_ai_model ?? "detected"}
              </span>
            )}
          </div>

          <div className="text-[11px] opacity-90">{report.summary}</div>

          {report.issues.length > 0 && (
            <div className="space-y-1.5 max-h-40 overflow-y-auto">
              {report.issues.map((issue) => (
                <div
                  key={issue.id}
                  className={`p-2 rounded-lg border text-[11px] flex items-start gap-2 ${
                    issue.severity === "critical"
                      ? "border-rose-500/40 bg-rose-500/10"
                      : issue.severity === "warning"
                      ? "border-amber-500/40 bg-amber-500/10"
                      : "border-sky-500/30 bg-sky-500/10"
                  }`}
                >
                  <AlertTriangle className="w-3.5 h-3.5 shrink-0 mt-0.5" />
                  <div>
                    <div className="font-semibold">{issue.title}</div>
                    <div className="opacity-85">{issue.detail}</div>
                  </div>
                </div>
              ))}
            </div>
          )}
        </div>
      )}

      {repairRes && (
        <div
          className={`p-2.5 rounded-lg border text-[11px] space-y-1 ${
            repairRes.ok
              ? "border-emerald-500/40 bg-emerald-500/10 text-emerald-300"
              : "border-amber-500/40 bg-amber-500/10 text-amber-300"
          }`}
        >
          <div className="font-semibold flex items-center gap-1.5">
            {repairRes.ok ? <CheckCircle2 className="w-3.5 h-3.5" /> : <AlertTriangle className="w-3.5 h-3.5" />}
            {repairRes.summary} ({repairRes.engine_used})
          </div>
          {repairRes.applied_fixes.map((f, i) => (
            <div key={i} className="opacity-90">• {f}</div>
          ))}
        </div>
      )}
    </div>
  );
};
