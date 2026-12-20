import React, { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import {
  CheckCircle2,
  Cpu,
  FolderOpen,
  GitBranch,
  Plug,
  RefreshCw,
  ShieldCheck,
  XCircle,
} from "lucide-react";
import {
  BridgeConfig,
  CommercialPluginConfig,
  CommercialVendor,
  PluginProbeReport,
  SolverInfo,
} from "../types";

interface Props {
  solvers: SolverInfo[];
  onRefreshSolvers: () => void;
  selectedSolver: string;
  onSelectSolver: (id: string) => void;
  bridgeConfig: BridgeConfig;
  onBridgeConfigChange: (cfg: BridgeConfig) => void;
  dark: boolean;
}

const VENDOR_META: { vendor: CommercialVendor; label: string; hint: string }[] = [
  { vendor: "Gurobi", label: "Gurobi Optimizer", hint: "gurobi120.dll / gurobi110.dll" },
  { vendor: "Cplex", label: "IBM ILOG CPLEX", hint: "cplex2211.dll / cplex2210.dll" },
  { vendor: "Xpress", label: "FICO Xpress", hint: "xprs.dll" },
  { vendor: "Copt", label: "Cardinal Optimizer (COPT)", hint: "copt.dll / libcopt.so" },
  { vendor: "Mosek", label: "MOSEK Conic", hint: "mosek64_10_2.dll" },
  { vendor: "Knitro", label: "Artelys KNITRO", hint: "knitro1400.dll" },
  { vendor: "Conopt", label: "ARKI CONOPT NLP", hint: "conopt4.dll / libconopt.so" },
];

export const SolverHub: React.FC<Props> = ({
  solvers,
  onRefreshSolvers,
  selectedSolver,
  onSelectSolver,
  bridgeConfig,
  onBridgeConfigChange,
  dark,
}) => {
  const [plugins, setPlugins] = useState<CommercialPluginConfig[]>([]);
  const [probeReports, setProbeReports] = useState<Record<string, PluginProbeReport>>({});
  const [probing, setProbing] = useState<string | null>(null);

  useEffect(() => {
    invoke<CommercialPluginConfig[]>("get_plugin_configs")
      .then(setPlugins)
      .catch(() => {});
  }, []);

  const updateLocalPlugin = (
    vendor: CommercialVendor,
    patch: Partial<CommercialPluginConfig>
  ) => {
    setPlugins((prev) =>
      prev.map((p) => (p.vendor === vendor ? { ...p, ...patch } : p))
    );
  };

  const browseDll = async (vendor: CommercialVendor) => {
    const selected = await open({
      multiple: false,
      filters: [
        { name: "Dynamic Shared Libraries", extensions: ["dll", "so", "dylib"] },
      ],
    });
    if (typeof selected === "string") {
      updateLocalPlugin(vendor, { dll_path: selected });
    }
  };

  const browseLicense = async (vendor: CommercialVendor) => {
    const selected = await open({
      multiple: false,
      filters: [{ name: "License Files", extensions: ["lic", "txt", "ilm", "*"] }],
    });
    if (typeof selected === "string") {
      updateLocalPlugin(vendor, { license_path: selected });
    }
  };

  const handleProbe = async (cfg: CommercialPluginConfig) => {
    setProbing(cfg.vendor);
    try {
      const [report, updatedReg] = await invoke<
        [PluginProbeReport, CommercialPluginConfig[]]
      >("probe_and_save_plugin", {
        vendor: cfg.vendor,
        dllPath: cfg.dll_path,
        licensePath: cfg.license_path,
      });
      setProbeReports((prev) => ({ ...prev, [cfg.vendor]: report }));
      setPlugins(updatedReg);
      onRefreshSolvers();
    } catch (e) {
      alert(`Probe error: ${e}`);
    } finally {
      setProbing(null);
    }
  };

  const openSourceSolvers = solvers.filter((s) => s.kind !== "CommercialPlugin");

  return (
    <div className="h-full flex flex-col p-4 gap-5 overflow-y-auto">
      {/* Section 1: Installed Native Rust & Open-Source Solvers */}
      <section className="space-y-2.5">
        <div className="flex items-center justify-between">
          <div>
            <h3 className="text-sm font-semibold flex items-center gap-2">
              <Cpu className="w-4 h-4 text-brand-400" />
              FOSI Open-Source & Native Rust Solver Suite
            </h3>
            <p className="text-xs text-slate-400">
              All open-source LP, MILP, QP, SOCP, SDP, NLP, and MINLP engines discovered on this Windows machine.
            </p>
          </div>
          <button
            onClick={onRefreshSolvers}
            className={`px-2.5 py-1 text-xs rounded-lg border flex items-center gap-1.5 ${
              dark
                ? "border-slate-700 bg-slate-900 hover:border-brand-500 text-slate-200"
                : "border-slate-300 bg-white text-slate-700"
            }`}
          >
            <RefreshCw className="w-3.5 h-3.5" /> Re-Scan Solvers
          </button>
        </div>

        <div className="grid grid-cols-1 md:grid-cols-2 gap-2.5">
          {openSourceSolvers.map((s) => {
            const active = selectedSolver.toLowerCase() === s.id.toLowerCase();
            return (
              <div
                key={s.id}
                onClick={() => s.available && onSelectSolver(s.id)}
                className={`p-3 rounded-xl border transition cursor-pointer ${
                  active
                    ? "border-brand-500 bg-brand-500/10"
                    : dark
                    ? "border-slate-800 bg-slate-900/60 hover:border-slate-700"
                    : "border-slate-200 bg-white hover:border-brand-400"
                }`}
              >
                <div className="flex items-center justify-between gap-2">
                  <div className="flex items-center gap-2">
                    <span
                      className={`w-2 h-2 rounded-full ${
                        s.available ? "bg-emerald-400" : "bg-rose-500"
                      }`}
                    />
                    <span className="text-xs font-bold">{s.id}</span>
                    {s.kind === "NativeRust" && (
                      <span className="text-[10px] px-1.5 py-0.5 rounded bg-amber-500/20 text-amber-300 font-semibold">
                        NATIVE RUST
                      </span>
                    )}
                  </div>
                  <span className="text-[11px] font-mono text-slate-400 truncate max-w-[180px]">
                    {s.version}
                  </span>
                </div>
                <p className="text-[11px] text-slate-400 mt-1 line-clamp-2">{s.description}</p>
                <div className="flex flex-wrap gap-1 mt-2">
                  {s.supported_classes.map((cls) => (
                    <span
                      key={cls}
                      className={`text-[10px] px-1.5 py-0.5 rounded font-mono font-semibold ${
                        dark
                          ? "bg-slate-800 text-brand-300"
                          : "bg-slate-100 text-brand-800"
                      }`}
                    >
                      {cls}
                    </span>
                  ))}
                </div>
              </div>
            );
          })}
        </div>
      </section>

      {/* Section 2: Commercial Solvers via Rust libloading Dynamic Plugins */}
      <section className="space-y-3">
        <div>
          <h3 className="text-sm font-semibold flex items-center gap-2">
            <Plug className="w-4 h-4 text-brand-400" />
            Commercial Solvers via Runtime Dynamic Plugin (Rust <code className="font-mono text-brand-300">libloading</code>)
          </h3>
          <p className="text-xs text-slate-400">
            Zero recompilation required! Point to your licensed <code>.dll</code> / <code>.so</code> / <code>.dylib</code> shared library and FOSI loads C-API symbols at runtime.
          </p>
        </div>

        <div className="space-y-2.5">
          {VENDOR_META.map(({ vendor, label, hint }) => {
            const cfg = plugins.find((p) => p.vendor === vendor) || {
              vendor,
              dll_path: "",
              license_path: null,
              enabled: false,
              detected_version: null,
              symbols_ok: false,
            };
            const report = probeReports[vendor];

            return (
              <div
                key={vendor}
                className={`p-3.5 rounded-xl border space-y-2.5 ${
                  dark ? "bg-slate-900/70 border-slate-800" : "bg-white border-slate-200"
                }`}
              >
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="flex items-center gap-2">
                    <ShieldCheck
                      className={`w-4 h-4 ${
                        cfg.symbols_ok ? "text-emerald-400" : "text-slate-500"
                      }`}
                    />
                    <span className="text-xs font-bold">{label}</span>
                    <span className="text-[11px] font-mono text-slate-400">({hint})</span>
                  </div>
                  {cfg.symbols_ok ? (
                    <span className="text-[11px] px-2 py-0.5 rounded-full bg-emerald-500/15 text-emerald-400 border border-emerald-500/30 font-semibold">
                      Linked · {cfg.detected_version || "C-API Active"}
                    </span>
                  ) : (
                    <span className="text-[11px] px-2 py-0.5 rounded-full bg-slate-800 text-slate-400">
                      Not Linked
                    </span>
                  )}
                </div>

                <div className="grid grid-cols-1 md:grid-cols-12 gap-2 text-xs">
                  <div className="md:col-span-6 flex gap-1.5">
                    <input
                      value={cfg.dll_path}
                      onChange={(e) => updateLocalPlugin(vendor, { dll_path: e.target.value })}
                      placeholder={`Path to ${hint}`}
                      className={`flex-1 px-2.5 py-1.5 rounded-lg border font-mono text-[11px] ${
                        dark
                          ? "bg-slate-950 border-slate-700 text-slate-100"
                          : "bg-slate-50 border-slate-300 text-slate-900"
                      }`}
                    />
                    <button
                      onClick={() => browseDll(vendor)}
                      aria-label="Browse shared library (.dll/.so/.dylib)" title="Browse shared library (.dll/.so/.dylib)"
                      className={`px-2.5 py-1.5 rounded-lg border flex items-center gap-1 ${
                        dark
                          ? "border-slate-700 bg-slate-800 hover:border-brand-400"
                          : "border-slate-300 bg-slate-100"
                      }`}
                    >
                      <FolderOpen className="w-3.5 h-3.5" /> DLL
                    </button>
                  </div>

                  <div className="md:col-span-4 flex gap-1.5">
                    <input
                      value={cfg.license_path || ""}
                      onChange={(e) =>
                        updateLocalPlugin(vendor, { license_path: e.target.value || null })
                      }
                      placeholder="Optional license file (.lic)"
                      className={`flex-1 px-2.5 py-1.5 rounded-lg border font-mono text-[11px] ${
                        dark
                          ? "bg-slate-950 border-slate-700 text-slate-100"
                          : "bg-slate-50 border-slate-300 text-slate-900"
                      }`}
                    />
                    <button
                      onClick={() => browseLicense(vendor)}
                      className={`px-2 py-1.5 rounded-lg border text-[11px] ${
                        dark
                          ? "border-slate-700 bg-slate-800 hover:border-brand-400"
                          : "border-slate-300 bg-slate-100"
                      }`}
                    >
                      Lic
                    </button>
                  </div>

                  <button
                    onClick={() => handleProbe(cfg)}
                    disabled={probing === vendor}
                    className="md:col-span-2 px-3 py-1.5 rounded-lg bg-brand-600 hover:bg-brand-500 text-white font-semibold transition"
                  >
                    {probing === vendor ? "Probing..." : "Probe C-API"}
                  </button>
                </div>

                {report && (
                  <div
                    className={`p-2.5 rounded-lg border text-[11px] space-y-2 ${
                      report.all_required_found
                        ? "bg-emerald-950/30 border-emerald-500/40 text-emerald-300"
                        : "bg-rose-950/30 border-rose-500/40 text-rose-300"
                    }`}
                  >
                    <div className="font-medium">{report.message}</div>
                    <div className="flex flex-wrap gap-1.5">
                      {report.symbols.map((sym) => (
                        <span
                          key={sym.symbol}
                          className={`inline-flex items-center gap-1 px-1.5 py-0.5 rounded font-mono text-[10px] ${
                            sym.found
                              ? "bg-emerald-500/20 text-emerald-300"
                              : "bg-rose-500/20 text-rose-300"
                          }`}
                        >
                          {sym.found ? (
                            <CheckCircle2 className="w-3 h-3" />
                          ) : (
                            <XCircle className="w-3 h-3" />
                          )}
                          {sym.symbol}
                        </span>
                      ))}
                    </div>
                  </div>
                )}
              </div>
            );
          })}
        </div>
      </section>

      {/* Section 3: Automatic Bridge System Default Settings */}
      <section
        className={`p-4 rounded-xl border space-y-3 ${
          dark ? "bg-amber-950/15 border-amber-500/30" : "bg-amber-50 border-amber-200"
        }`}
      >
        <div className="flex items-center justify-between">
          <div>
            <h3 className="text-sm font-semibold flex items-center gap-2 text-amber-400">
              <GitBranch className="w-4 h-4" />
              Automatic FOSI Bridge System Settings
            </h3>
            <p className="text-xs text-slate-400">
              When disabled (explicit mode), FOSI warns on SOCP vs LP mismatch and asks before running Outer-Approximation.
            </p>
          </div>
          <label className="flex items-center gap-2 text-xs font-semibold cursor-pointer">
            <input
              type="checkbox"
              checked={bridgeConfig.enable_outer_approximation}
              onChange={(e) =>
                onBridgeConfigChange({
                  ...bridgeConfig,
                  enable_outer_approximation: e.target.checked,
                })
              }
              className="rounded accent-amber-500"
            />
            Auto-Apply Outer Approximation
          </label>
        </div>

        <div className="grid grid-cols-3 gap-3 text-xs">
          <label className="space-y-1">
            <span className="text-slate-400">Initial Polyhedral Facets (K)</span>
            <input
              type="number"
              min={8}
              max={128}
              value={bridgeConfig.initial_facets}
              onChange={(e) =>
                onBridgeConfigChange({
                  ...bridgeConfig,
                  initial_facets: Number(e.target.value) || 16,
                })
              }
              className={`w-full px-2.5 py-1.5 rounded-lg border font-mono ${
                dark ? "bg-slate-950 border-slate-700" : "bg-white border-slate-300"
              }`}
            />
          </label>
          <label className="space-y-1">
            <span className="text-slate-400">Cone Violation Tolerance</span>
            <input
              type="number"
              step={0.00001}
              value={bridgeConfig.tolerance}
              onChange={(e) =>
                onBridgeConfigChange({
                  ...bridgeConfig,
                  tolerance: Number(e.target.value) || 1e-5,
                })
              }
              className={`w-full px-2.5 py-1.5 rounded-lg border font-mono ${
                dark ? "bg-slate-950 border-slate-700" : "bg-white border-slate-300"
              }`}
            />
          </label>
          <label className="space-y-1">
            <span className="text-slate-400">Max Cutting-Plane Iterations</span>
            <input
              type="number"
              min={5}
              max={200}
              value={bridgeConfig.max_iterations}
              onChange={(e) =>
                onBridgeConfigChange({
                  ...bridgeConfig,
                  max_iterations: Number(e.target.value) || 35,
                })
              }
              className={`w-full px-2.5 py-1.5 rounded-lg border font-mono ${
                dark ? "bg-slate-950 border-slate-700" : "bg-white border-slate-300"
              }`}
            />
          </label>
        </div>
      </section>
    </div>
  );
};
