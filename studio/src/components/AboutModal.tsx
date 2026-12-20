import React from "react";
import { GraduationCap, X } from "lucide-react";

interface Props {
  onClose: () => void;
  dark: boolean;
}

export const AboutModal: React.FC<Props> = ({ onClose, dark }) => (
  <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 backdrop-blur-sm p-4">
    <div
      className={`w-full max-w-lg rounded-2xl border shadow-2xl overflow-hidden ${
        dark ? "bg-slate-900 border-slate-700 text-slate-100" : "bg-white border-slate-200 text-slate-900"
      }`}
    >
      <div className="flex items-center justify-between px-5 py-4 border-b border-slate-800 bg-slate-900">
        <div className="flex items-center gap-2.5">
          <div className="w-8 h-8 rounded-lg bg-brand-500/20 border border-brand-400/40 flex items-center justify-center font-bold text-brand-300 text-lg">
            ∑
          </div>
          <div>
            <h3 className="text-sm font-bold">FIRMA Studio v0.4.1</h3>
            <p className="text-[11px] text-brand-300">
              Fast Optimization in Rust for Mathematics and Algebra
            </p>
          </div>
        </div>
        <button onClick={onClose} aria-label="Close" className="p-1 rounded-lg hover:bg-slate-800/60">
          <X className="w-4 h-4" />
        </button>
      </div>

      <div className="p-5 space-y-4 text-xs leading-relaxed">
        <div
          className={`p-3.5 rounded-xl border flex items-start gap-3 ${
            dark ? "bg-slate-950/70 border-slate-800" : "bg-slate-50 border-slate-200"
          }`}
        >
          <GraduationCap className="w-5 h-5 text-amber-400 shrink-0 mt-0.5" />
          <div>
            <div className="font-bold text-sm">Developer</div>
            <div className="text-brand-400 font-semibold mt-0.5">Muhammad Abdillah</div>
            <div className="text-slate-400">
              Electrical Engineering Study Program — Universitas Pertamina
            </div>
          </div>
        </div>

        <ul className="space-y-1.5 text-slate-300">
          <li>• <strong>Core Engine:</strong> Pure Rust Compiler (`firma-syntax`, `firma-ir`, `firma-fosi`) with Parallel Matrix Builder (`rayon`) & Zero-Copy Native `Clarabel.rs`.</li>
          <li>• <strong>Optimization Paradigms:</strong> LP, MILP, QP, SOCP, SDP (`X ⪰ 0`), NLP/MINLP, Two-Stage Stochastic (`CVaR`), and Native Bi-Level (`follower` → KKT/MPEC).</li>
          <li>• <strong>Open-Source Solver Ecosystem:</strong> HiGHS and Ipopt through their C APIs (Ipopt with exact derivatives from FIRMA automatic differentiation), Clarabel and FIRMA-Native compiled in. No Python.</li>
          <li>• <strong>Commercial Dynamic Plugins (`libloading`):</strong> Runtime `.dll`/`.so`/`.dylib` loader for Gurobi, IBM CPLEX, FICO Xpress, MOSEK, and Artelys KNITRO without recompilation.</li>
          <li>• <strong>Automatic FOSI Bridge System:</strong> Compatibility alerts + explicit SOCP → LP/MILP Outer-Approximation Cutting-Plane Bridge.</li>
          <li>• <strong>Security &amp; Integrity:</strong> Strict WebView CSP, SHA-256 artifact/plugin verification, path sanitization, and OS-native secret protection (DPAPI).</li>
          <li>• <strong>Data &amp; Visualization:</strong> Native CSV/Excel (`.xlsx`/`.xls`) multi-sheet I/O + Interactive 2D/3D Plotly Studio + Live KaTeX Math Renderer.</li>
        </ul>
      </div>
    </div>
  </div>
);
