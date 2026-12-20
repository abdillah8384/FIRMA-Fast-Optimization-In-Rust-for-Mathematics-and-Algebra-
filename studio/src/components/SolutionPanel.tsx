import React, { useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { save } from "@tauri-apps/plugin-dialog";
import { CheckCircle2, Download, FileSpreadsheet, Search, Terminal, XCircle } from "lucide-react";
import { SolveResponse } from "../types";

interface Props {
  solveResult: SolveResponse | null;
  modelName: string;
  dark: boolean;
}

export const SolutionPanel: React.FC<Props> = ({ solveResult, modelName, dark }) => {
  const [search, setSearch] = useState("");
  const [nonZeroOnly, setNonZeroOnly] = useState(false);

  const filteredVars = useMemo(() => {
    if (!solveResult) return [];
    return solveResult.var_solutions.filter((v) => {
      if (nonZeroOnly && Math.abs(v.value) < 1e-7) return false;
      if (search.trim() && !v.name.toLowerCase().includes(search.toLowerCase())) return false;
      return true;
    });
  }, [solveResult, search, nonZeroOnly]);

  const handleExport = async (fmt: "csv" | "xlsx") => {
    if (!solveResult) return;
    const outPath = await save({
      defaultPath: `${modelName || "FIRMA"}_solution.${fmt}`,
      filters: [
        {
          name: fmt === "xlsx" ? "Excel Workbook" : "CSV Table",
          extensions: [fmt],
        },
      ],
    });
    if (!outPath) return;
    try {
      await invoke("export_solution_file", {
        outputPath: outPath,
        format: fmt,
        modelName: modelName || "FIRMA_Model",
        solverName: solveResult.solver_used,
        status: solveResult.status,
        objective: solveResult.objective,
        solveTimeMs: solveResult.solve_time_ms,
        varSolutions: solveResult.var_solutions,
      });
      alert(`Exported solution to ${outPath}`);
    } catch (e) {
      alert(`Export error: ${e}`);
    }
  };

  if (!solveResult) {
    return (
      <div className="h-full flex flex-col items-center justify-center p-8 text-center text-slate-400">
        <Terminal className="w-10 h-10 mb-3 opacity-40" />
        <p className="text-sm font-medium">No Optimization Solution Yet</p>
        <p className="text-xs mt-1">Click <strong>Run Solve</strong> (or press Ctrl+Enter) to optimize your model.</p>
      </div>
    );
  }

  const isOk = solveResult.status === "Optimal" || solveResult.status === "Suboptimal";

  return (
    <div className="h-full flex flex-col p-4 gap-3.5 overflow-y-auto">
      {/* Top KPI Cards */}
      <div className="grid grid-cols-2 md:grid-cols-4 gap-2.5">
        <div
          className={`p-3 rounded-xl border ${
            isOk
              ? "bg-emerald-500/10 border-emerald-500/30 shadow-card"
              : "bg-rose-500/10 border-rose-500/30 shadow-card"
          }`}
        >
          <div className="text-[11px] font-semibold text-slate-400 uppercase tracking-wider">Status</div>
          <div className="text-sm font-bold mt-0.5 flex items-center gap-1.5">
            {isOk ? (
              <CheckCircle2 className="w-4 h-4 text-emerald-400" />
            ) : (
              <XCircle className="w-4 h-4 text-rose-400" />
            )}
            {solveResult.status}
          </div>
        </div>

        <div
          className={`p-3 rounded-xl border ${
            dark ? "bg-slate-900/70 border-slate-800" : "bg-white border-slate-200 shadow-card"
          }`}
        >
          <div className="text-[11px] font-semibold text-slate-400 uppercase tracking-wider">Objective Value</div>
          <div className="text-base font-bold font-mono text-brand-400 mt-0.5 truncate">
            {solveResult.objective !== null ? solveResult.objective.toFixed(6) : "N/A"}
          </div>
        </div>

        <div
          className={`p-3 rounded-xl border ${
            dark ? "bg-slate-900/70 border-slate-800" : "bg-white border-slate-200 shadow-card"
          }`}
        >
          <div className="text-[11px] font-semibold text-slate-400 uppercase tracking-wider">Solve Time</div>
          <div className="text-sm font-bold font-mono mt-0.5">
            {solveResult.solve_time_ms.toFixed(2)} ms
          </div>
        </div>

        <div
          className={`p-3 rounded-xl border ${
            dark ? "bg-slate-900/70 border-slate-800" : "bg-white border-slate-200 shadow-card"
          }`}
        >
          <div className="text-[11px] font-semibold text-slate-400 uppercase tracking-wider">Engine / Iters</div>
          <div className="text-xs font-semibold mt-1 truncate" title={solveResult.solver_used}>
            {solveResult.solver_used} ({solveResult.iterations})
          </div>
        </div>
      </div>

      {solveResult.bridge_used && (
        <div className="px-3 py-2 rounded-lg bg-amber-500/15 border border-amber-500/40 text-amber-300 text-xs font-medium">
          ⚡ Bridge Active: {solveResult.bridge_used}
        </div>
      )}

      {/* Search & Export Toolbar */}
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex items-center gap-2">
          <div className="relative">
            <Search className="w-3.5 h-3.5 text-slate-400 absolute left-2.5 top-2" />
            <input
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder="Filter variables..."
              className={`pl-8 pr-3 py-1 text-xs rounded-lg border ${
                dark ? "bg-slate-950 border-slate-700" : "bg-white border-slate-300 shadow-sm"
              }`}
            />
          </div>
          <label className="flex items-center gap-1.5 text-xs cursor-pointer">
            <input
              type="checkbox"
              checked={nonZeroOnly}
              onChange={(e) => setNonZeroOnly(e.target.checked)}
              className="accent-brand-600"
            />
            Non-zero only ({filteredVars.length})
          </label>
        </div>

        <div className="flex items-center gap-2">
          <button
            onClick={() => handleExport("csv")}
            className={`px-2.5 py-1 text-xs rounded-md border flex items-center gap-1 ${
              dark ? "border-slate-700 bg-slate-900 hover:border-brand-500" : "border-slate-300 bg-white text-slate-700 hover:border-brand-400 hover:text-brand-700 shadow-sm"
            }`}
          >
            <Download className="w-3 h-3" /> Export CSV
          </button>
          <button
            onClick={() => handleExport("xlsx")}
            className="px-2.5 py-1 text-xs rounded-md bg-emerald-600 hover:bg-emerald-500 text-white font-semibold flex items-center gap-1"
          >
            <FileSpreadsheet className="w-3 h-3" /> Export Excel (.xlsx)
          </button>
        </div>
      </div>

      {/* Decision Variables Table */}
      <div
        className={`rounded-xl border overflow-auto max-h-64 ${
          dark ? "border-slate-800" : "border-slate-200 bg-white shadow-card"
        }`}
      >
        <table className="w-full text-xs text-left border-collapse">
          <thead
            className={`sticky top-0 ${
              dark ? "bg-slate-900 text-slate-300" : "bg-slate-50 text-slate-600"
            }`}
          >
            <tr>
              <th className="px-3 py-2 border-b border-slate-200 dark:border-slate-800/60">Variable</th>
              <th className="px-3 py-2 border-b border-slate-200 dark:border-slate-800/60">Type</th>
              <th className="px-3 py-2 border-b border-slate-200 dark:border-slate-800/60 text-right">Optimal Value</th>
              <th className="px-3 py-2 border-b border-slate-200 dark:border-slate-800/60 text-right">Bounds</th>
            </tr>
          </thead>
          <tbody className="font-mono">
            {filteredVars.slice(0, 300).map((v) => (
              <tr
                key={v.index}
                className={
                  dark
                    ? "border-b border-slate-800/40 hover:bg-slate-800/40"
                    : "border-b border-slate-100 hover:bg-brand-50/60"
                }
              >
                <td className="px-3 py-1.5 font-semibold">{v.name}</td>
                <td className="px-3 py-1.5 text-slate-400">{v.var_type}</td>
                <td className="px-3 py-1.5 text-right text-brand-400 font-bold">
                  {(Math.abs(v.value) < 5e-7 ? 0 : v.value).toFixed(6)}
                </td>
                <td className="px-3 py-1.5 text-right text-slate-400">
                  [{v.lower <= -1e15 ? "-∞" : v.lower}, {v.upper >= 1e15 ? "+∞" : v.upper}]
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>

      {/* Solver & FOSI Console Logs */}
      <div
        className={`rounded-xl border p-3 font-mono text-[11px] leading-relaxed overflow-auto max-h-48 ${
          dark ? "bg-slate-950 border-slate-800 text-slate-300" : "bg-slate-50 border-slate-200 text-slate-700 shadow-inner"
        }`}
      >
        <div className="text-[10px] uppercase tracking-wider text-brand-400 font-bold mb-1.5">
          FOSI Solver & Reformulator Console
        </div>
        {solveResult.logs.map((line, i) => (
          <div key={i} className="whitespace-pre-wrap">
            {line}
          </div>
        ))}
      </div>
    </div>
  );
};
