import React, { useState } from "react";
import { AlertTriangle, ArrowRight, GitBranch, Sparkles, X } from "lucide-react";
import { BridgeConfig, BridgeWarning } from "../types";

interface Props {
  warning: BridgeWarning;
  config: BridgeConfig;
  onClose: () => void;
  onSwitchSolver: (solverId: string) => void;
  onRunWithOuterApprox: (cfg: BridgeConfig) => void;
  dark: boolean;
}

export const BridgeModal: React.FC<Props> = ({
  warning,
  config,
  onClose,
  onSwitchSolver,
  onRunWithOuterApprox,
  dark,
}) => {
  const [facets, setFacets] = useState(config.initial_facets);
  const [tol, setTol] = useState(config.tolerance);
  const [maxIters, setMaxIters] = useState(config.max_iterations);

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 backdrop-blur-sm p-4">
      <div
        className={`w-full max-w-xl rounded-2xl border shadow-2xl overflow-hidden ${
          dark ? "bg-slate-900 border-amber-500/40 text-slate-100" : "bg-white border-amber-400 text-slate-900"
        }`}
      >
        {/* Header */}
        <div className="flex items-center justify-between px-5 py-4 bg-amber-500/15 border-b border-amber-500/30">
          <div className="flex items-center gap-2.5">
            <AlertTriangle className="w-5 h-5 text-amber-400" />
            <div>
              <h3 className="text-sm font-bold">FOSI Automatic Bridge System — Compatibility Alert</h3>
              <p className="text-xs text-amber-300/90">
                Model Class: <strong>{warning.model_class}</strong> vs Selected Solver:{" "}
                <strong>{warning.solver_name}</strong>
              </p>
            </div>
          </div>
          <button onClick={onClose} aria-label="Close" className="p-1 rounded-lg hover:bg-slate-800/60">
            <X className="w-4 h-4" />
          </button>
        </div>

        {/* Body */}
        <div className="p-5 space-y-4 text-xs">
          <p className="leading-relaxed">{warning.reason}</p>

          {/* Option 1: Switch to Native Compatible Solver */}
          {warning.recommended_solvers.length > 0 && (
            <div
              className={`p-3.5 rounded-xl border space-y-2 ${
                dark ? "bg-slate-950/70 border-slate-800" : "bg-slate-50 border-slate-200"
              }`}
            >
              <div className="font-semibold flex items-center gap-1.5 text-brand-400">
                <Sparkles className="w-4 h-4" />
                Option 1 (Recommended): Switch to Native {warning.model_class} Solver
              </div>
              <div className="flex flex-wrap gap-2">
                {warning.recommended_solvers.map((sid) => (
                  <button
                    key={sid}
                    onClick={() => onSwitchSolver(sid)}
                    className="px-3 py-1.5 rounded-lg bg-brand-600 hover:bg-brand-500 text-white font-semibold flex items-center gap-1.5 transition"
                  >
                    Solve with {sid} <ArrowRight className="w-3.5 h-3.5" />
                  </button>
                ))}
              </div>
            </div>
          )}

          {/* Option 2: Explicit Outer-Approximation Bridge */}
          {warning.can_bridge_outer_approx && (
            <div
              className={`p-3.5 rounded-xl border space-y-3 ${
                dark
                  ? "bg-amber-950/20 border-amber-500/40"
                  : "bg-amber-50 border-amber-300"
              }`}
            >
              <div className="font-semibold flex items-center gap-1.5 text-amber-400">
                <GitBranch className="w-4 h-4" />
                Option 2: Activate Explicit Outer-Approximation Bridge (SOCP → LP/MILP)
              </div>
              <p className="text-slate-300 leading-relaxed">{warning.bridge_description}</p>

              <div className="grid grid-cols-3 gap-2.5">
                <label className="space-y-1">
                  <span className="text-[11px] text-slate-400">Initial Facets (K)</span>
                  <input
                    type="number"
                    min={8}
                    max={128}
                    value={facets}
                    onChange={(e) => setFacets(Number(e.target.value) || 16)}
                    className={`w-full px-2.5 py-1.5 rounded-lg border font-mono ${
                      dark
                        ? "bg-slate-950 border-slate-700 text-slate-100"
                        : "bg-white border-slate-300 text-slate-900"
                    }`}
                  />
                </label>
                <label className="space-y-1">
                  <span className="text-[11px] text-slate-400">Cone Tolerance</span>
                  <input
                    type="number"
                    step={0.00001}
                    value={tol}
                    onChange={(e) => setTol(Number(e.target.value) || 1e-5)}
                    className={`w-full px-2.5 py-1.5 rounded-lg border font-mono ${
                      dark
                        ? "bg-slate-950 border-slate-700 text-slate-100"
                        : "bg-white border-slate-300 text-slate-900"
                    }`}
                  />
                </label>
                <label className="space-y-1">
                  <span className="text-[11px] text-slate-400">Max Cut Iters</span>
                  <input
                    type="number"
                    min={5}
                    max={200}
                    value={maxIters}
                    onChange={(e) => setMaxIters(Number(e.target.value) || 35)}
                    className={`w-full px-2.5 py-1.5 rounded-lg border font-mono ${
                      dark
                        ? "bg-slate-950 border-slate-700 text-slate-100"
                        : "bg-white border-slate-300 text-slate-900"
                    }`}
                  />
                </label>
              </div>

              <button
                onClick={() =>
                  onRunWithOuterApprox({
                    enable_outer_approximation: true,
                    initial_facets: facets,
                    tolerance: tol,
                    max_iterations: maxIters,
                  })
                }
                className="w-full py-2 rounded-lg bg-amber-500 hover:bg-amber-400 text-slate-950 font-bold flex items-center justify-center gap-2 transition"
              >
                <GitBranch className="w-4 h-4" />
                Run Outer-Approximation Bridge with {warning.solver_id}
              </button>
            </div>
          )}
        </div>
      </div>
    </div>
  );
};
