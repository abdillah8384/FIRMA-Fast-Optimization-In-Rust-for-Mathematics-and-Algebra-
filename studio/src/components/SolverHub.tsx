import React, { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import {
  CheckCircle2,
  Cpu,
  Download,
  ExternalLink,
  FolderOpen,
  GitBranch,
  Loader2,
  Play,
  Plug,
  RefreshCw,
  ShieldCheck,
  Trash2,
  XCircle,
} from "lucide-react";
import {
  BridgeConfig,
  CommercialPluginConfig,
  CommercialVendor,
  PluginProbeReport,
  SolverActionResult,
  SolverCatalogEntry,
  SolverInfo,
} from "../types";
import type { PythonVizStatus } from "./PyVizCanvas";
import { EcosystemSolversSection } from "./EcosystemSolversSection";

const PY_VIZ_META: {
  id: string;
  name: string;
  license: string;
  note: string;
  website: string;
}[] = [
  {
    id: "matplotlib",
    name: "Matplotlib",
    license: "PSF / Matplotlib",
    note: "300 DPI publication PNG/PDF/EPS & native plot window (installed separately via pip).",
    website: "https://matplotlib.org/",
  },
  {
    id: "seaborn",
    name: "Seaborn",
    license: "BSD-3-Clause",
    note: "Statistical plots, heatmaps, histograms & regression charts.",
    website: "https://seaborn.pydata.org/",
  },
  {
    id: "plotly",
    name: "Plotly (Python)",
    license: "MIT",
    note: "Interactive 2D/3D charts, hover tooltips & HTML export.",
    website: "https://plotly.com/python/",
  },
  {
    id: "bokeh",
    name: "Bokeh",
    license: "BSD-3-Clause",
    note: "High-performance interactive time-series zoom/pan charts.",
    website: "https://bokeh.org/",
  },
  {
    id: "pygal",
    name: "Pygal",
    license: "LGPL-3.0",
    note: "LGPL-3.0: not bundled in the FIRMA installer — installed separately via pip.",
    website: "https://www.pygal.org/",
  },
];

interface Props {
  solvers: SolverInfo[];
  onRefreshSolvers: () => void;
  selectedSolver: string;
  onSelectSolver: (id: string) => void;
  bridgeConfig: BridgeConfig;
  onBridgeConfigChange: (cfg: BridgeConfig) => void;
  dark: boolean;
}

const VENDOR_META: {
  vendor: CommercialVendor;
  catalogId: string;
  label: string;
  hint: string;
  website: string;
  downloadUrl: string;
}[] = [
  {
    vendor: "Gurobi",
    catalogId: "Gurobi",
    label: "Gurobi Optimizer",
    hint: "gurobi120.dll / gurobi110.dll",
    website: "https://www.gurobi.com/",
    downloadUrl: "https://www.gurobi.com/downloads/gurobi-software/",
  },
  {
    vendor: "Cplex",
    catalogId: "CPLEX",
    label: "IBM ILOG CPLEX",
    hint: "cplex2211.dll / cplex2210.dll",
    website: "https://www.ibm.com/products/ilog-cplex-optimization-studio",
    downloadUrl: "https://www.ibm.com/products/ilog-cplex-optimization-studio",
  },
  {
    vendor: "Xpress",
    catalogId: "Xpress",
    label: "FICO Xpress",
    hint: "xprs.dll",
    website: "https://www.fico.com/en/products/fico-xpress-optimization",
    downloadUrl: "https://www.fico.com/en/products/fico-xpress-optimization",
  },
  {
    vendor: "Copt",
    catalogId: "COPT",
    label: "Cardinal Optimizer (COPT)",
    hint: "copt.dll / libcopt.so",
    website: "https://www.shanshu.ai/copt",
    downloadUrl: "https://www.shanshu.ai/copt",
  },
  {
    vendor: "Mosek",
    catalogId: "MOSEK",
    label: "MOSEK Conic",
    hint: "mosek64_10_2.dll",
    website: "https://www.mosek.com/",
    downloadUrl: "https://www.mosek.com/downloads/",
  },
  {
    vendor: "Knitro",
    catalogId: "KNITRO",
    label: "Artelys KNITRO",
    hint: "knitro1400.dll",
    website: "https://www.artelys.com/solvers/knitro/",
    downloadUrl: "https://www.artelys.com/solvers/knitro/",
  },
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
  const [catalog, setCatalog] = useState<SolverCatalogEntry[]>([]);
  const [plugins, setPlugins] = useState<CommercialPluginConfig[]>([]);
  const [probeReports, setProbeReports] = useState<Record<string, PluginProbeReport>>({});
  const [probing, setProbing] = useState<string | null>(null);
  const [busySolver, setBusySolver] = useState<Record<string, string>>({});
  const [actionStatus, setActionStatus] = useState<Record<string, SolverActionResult>>({});
  const [pyStatus, setPyStatus] = useState<PythonVizStatus | null>(null);
  const [busyPy, setBusyPy] = useState<Record<string, string>>({});
  const [pyMsg, setPyMsg] = useState<Record<string, { ok: boolean; text: string }>>({});

  const refreshCatalog = useCallback(() => {
    invoke<SolverCatalogEntry[]>("get_solver_catalog")
      .then(setCatalog)
      .catch(() => {});
  }, []);

  const refreshPyViz = useCallback((force = false) => {
    invoke<PythonVizStatus>(force ? "refresh_python_viz_status" : "check_python_matplotlib")
      .then(setPyStatus)
      .catch(() => {});
  }, []);

  useEffect(() => {
    refreshCatalog();
    refreshPyViz(false);
    invoke<CommercialPluginConfig[]>("get_plugin_configs")
      .then(setPlugins)
      .catch(() => {});
  }, [refreshCatalog, refreshPyViz, solvers]);

  const handleRefreshAll = () => {
    onRefreshSolvers();
    refreshCatalog();
    refreshPyViz(true);
  };

  const handleInstallPyLib = async (libId: string) => {
    setBusyPy((prev) => ({ ...prev, [libId]: "installing" }));
    try {
      const res = await invoke<{ ok: boolean; lib_id: string; message: string }>(
        "install_python_viz_library",
        { libId }
      );
      setPyMsg((prev) => ({ ...prev, [libId]: { ok: res.ok, text: res.message } }));
      refreshPyViz(true);
    } catch (e) {
      setPyMsg((prev) => ({ ...prev, [libId]: { ok: false, text: String(e) } }));
    } finally {
      setBusyPy((prev) => {
        const next = { ...prev };
        delete next[libId];
        return next;
      });
    }
  };

  const handleUninstallPyLib = async (libId: string) => {
    setBusyPy((prev) => ({ ...prev, [libId]: "removing" }));
    try {
      const res = await invoke<{ ok: boolean; lib_id: string; message: string }>(
        "uninstall_python_viz_library",
        { libId }
      );
      setPyMsg((prev) => ({ ...prev, [libId]: { ok: res.ok, text: res.message } }));
      refreshPyViz(true);
    } catch (e) {
      setPyMsg((prev) => ({ ...prev, [libId]: { ok: false, text: String(e) } }));
    } finally {
      setBusyPy((prev) => {
        const next = { ...prev };
        delete next[libId];
        return next;
      });
    }
  };

  const openExternalUrl = async (url: string) => {
    try {
      await invoke("open_update_url", { url });
    } catch {
      window.open(url, "_blank", "noopener,noreferrer");
    }
  };

  const handleDownloadSolver = async (entry: SolverCatalogEntry) => {
    if (!entry.can_auto_download) {
      await openExternalUrl(entry.download_url);
      return;
    }
    setBusySolver((prev) => ({ ...prev, [entry.id]: "downloading" }));
    try {
      const res = await invoke<SolverActionResult>("download_and_install_solver", {
        solverId: entry.id,
      });
      setActionStatus((prev) => ({ ...prev, [entry.id]: res }));
      handleRefreshAll();
    } catch (e) {
      setActionStatus((prev) => ({
        ...prev,
        [entry.id]: {
          ok: false,
          solver_id: entry.id,
          message: String(e),
          installed_path: null,
          elapsed_ms: null,
        },
      }));
    } finally {
      setBusySolver((prev) => {
        const next = { ...prev };
        delete next[entry.id];
        return next;
      });
    }
  };

  const handleLocateSolver = async (entry: SolverCatalogEntry) => {
    const selected = await open({
      multiple: false,
      title: `Locate ${entry.name} (${entry.binary_hint})`,
      filters: [
        {
          name: "Solver Executable or Shared Library",
          extensions: ["exe", "dll", "so", "dylib", "*"],
        },
      ],
    });
    if (typeof selected !== "string") return;
    setBusySolver((prev) => ({ ...prev, [entry.id]: "locating" }));
    try {
      const res = await invoke<SolverActionResult>("locate_solver_binary", {
        solverId: entry.id,
        path: selected,
      });
      setActionStatus((prev) => ({ ...prev, [entry.id]: res }));
      handleRefreshAll();
    } catch (e) {
      setActionStatus((prev) => ({
        ...prev,
        [entry.id]: {
          ok: false,
          solver_id: entry.id,
          message: String(e),
          installed_path: null,
          elapsed_ms: null,
        },
      }));
    } finally {
      setBusySolver((prev) => {
        const next = { ...prev };
        delete next[entry.id];
        return next;
      });
    }
  };

  const handleRemoveSolver = async (entry: SolverCatalogEntry) => {
    setBusySolver((prev) => ({ ...prev, [entry.id]: "removing" }));
    try {
      const res = await invoke<SolverActionResult>("remove_installed_solver", {
        solverId: entry.id,
      });
      setActionStatus((prev) => ({ ...prev, [entry.id]: res }));
      handleRefreshAll();
    } catch (e) {
      setActionStatus((prev) => ({
        ...prev,
        [entry.id]: {
          ok: false,
          solver_id: entry.id,
          message: String(e),
          installed_path: null,
          elapsed_ms: null,
        },
      }));
    } finally {
      setBusySolver((prev) => {
        const next = { ...prev };
        delete next[entry.id];
        return next;
      });
    }
  };

  const handleTestSolver = async (entry: SolverCatalogEntry) => {
    setBusySolver((prev) => ({ ...prev, [entry.id]: "testing" }));
    try {
      const res = await invoke<SolverActionResult>("test_installed_solver", {
        solverId: entry.id,
      });
      setActionStatus((prev) => ({ ...prev, [entry.id]: res }));
    } catch (e) {
      setActionStatus((prev) => ({
        ...prev,
        [entry.id]: {
          ok: false,
          solver_id: entry.id,
          message: String(e),
          installed_path: null,
          elapsed_ms: null,
        },
      }));
    } finally {
      setBusySolver((prev) => {
        const next = { ...prev };
        delete next[entry.id];
        return next;
      });
    }
  };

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
      handleRefreshAll();
    } catch (e) {
      alert(`Probe error: ${e}`);
    } finally {
      setProbing(null);
    }
  };

  const openSourceCatalog = catalog.filter((c) => c.category === "open_source");
  const nativeRustSolvers = solvers.filter((s) => s.kind === "NativeRust");

  const btnBase = dark
    ? "px-2.5 py-1 text-[11px] font-medium rounded-md border border-slate-700 bg-slate-800/90 hover:border-slate-500 hover:bg-slate-700/80 text-slate-100 transition inline-flex items-center gap-1 disabled:opacity-50"
    : "px-2.5 py-1 text-[11px] font-medium rounded-md border border-slate-300 bg-slate-100 hover:border-slate-400 hover:bg-slate-200 text-slate-800 transition inline-flex items-center gap-1 disabled:opacity-50";

  return (
    <div className="h-full flex flex-col p-4 gap-6 overflow-y-auto">
      {/* Section 1: Open-Source External Solvers — One-Click Download / Locate */}
      <section className="space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <h3 className="text-sm font-bold flex items-center gap-2">
              <Download className="w-4 h-4 text-emerald-400" />
              Open-source: one click to install
            </h3>
            <p className="text-xs text-slate-400">
              External solvers are downloaded on-demand to your user folder (not bundled in the FIRMA installer) to keep licensing clean (MIT, Apache-2.0, EPL-2.0, GPL-3.0, LGPL-2.1).
            </p>
          </div>
          <button
            onClick={handleRefreshAll}
            className={`px-2.5 py-1 text-xs rounded-lg border flex items-center gap-1.5 ${
              dark
                ? "border-slate-700 bg-slate-900 hover:border-brand-500 text-slate-200"
                : "border-slate-300 bg-white text-slate-700"
            }`}
          >
            <RefreshCw className="w-3.5 h-3.5" /> Re-Scan Solvers
          </button>
        </div>

        <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-3">
          {openSourceCatalog.map((entry) => {
            const busy = busySolver[entry.id];
            const status = actionStatus[entry.id];
            const isSelected =
              selectedSolver.toLowerCase() === entry.id.toLowerCase();

            return (
              <div
                key={entry.id}
                onClick={() => entry.installed && onSelectSolver(entry.id)}
                className={`p-3.5 rounded-xl border flex flex-col justify-between gap-2.5 transition ${
                  entry.installed ? "cursor-pointer" : ""
                } ${
                  isSelected
                    ? "border-brand-400 ring-1 ring-brand-500/40 bg-brand-950/20"
                    : entry.installed
                    ? dark
                      ? "border-emerald-500/45 bg-slate-900/80 hover:border-emerald-400/70"
                      : "border-emerald-500/60 bg-emerald-50/30 hover:border-emerald-500"
                    : dark
                    ? "border-slate-800 bg-slate-900/60 hover:border-slate-700"
                    : "border-slate-200 bg-white hover:border-slate-300"
                }`}
              >
                <div className="space-y-1.5">
                  <div className="flex items-center justify-between gap-2">
                    <span className="text-sm font-bold tracking-tight">
                      {entry.name}
                    </span>
                    {entry.installed ? (
                      <span className="text-[10px] px-2 py-0.5 rounded-full border border-emerald-500/60 bg-emerald-500/10 text-emerald-400 font-semibold whitespace-nowrap">
                        Installed
                      </span>
                    ) : (
                      <span className="text-[10px] px-2 py-0.5 rounded-full border border-slate-700 bg-slate-800/70 text-slate-400 font-medium whitespace-nowrap">
                        Not installed
                      </span>
                    )}
                  </div>

                  <div className="text-[11px] text-slate-400 leading-snug">
                    {entry.license} | {entry.capabilities}
                  </div>

                  <div className="text-[11px] font-mono text-cyan-400">
                    {entry.usage_example}
                  </div>

                  {entry.note && (
                    <p className="text-[11px] text-slate-400/90 leading-snug">
                      {entry.note}
                    </p>
                  )}

                  {status && (
                    <div
                      className={`text-[10px] px-2 py-1 rounded border leading-snug break-words ${
                        status.ok
                          ? "bg-emerald-950/40 border-emerald-500/40 text-emerald-300"
                          : "bg-rose-950/40 border-rose-500/40 text-rose-300"
                      }`}
                    >
                      {status.message}
                    </div>
                  )}
                </div>

                <div
                  className="flex flex-wrap gap-1.5 pt-1"
                  onClick={(e) => e.stopPropagation()}
                >
                  {!entry.installed && (
                    <button
                      onClick={() => handleDownloadSolver(entry)}
                      disabled={!!busy}
                      className="px-2.5 py-1 text-[11px] font-semibold rounded-md bg-emerald-600 hover:bg-emerald-500 text-white transition inline-flex items-center gap-1 disabled:opacity-50"
                      title={
                        entry.can_auto_download
                          ? `Download and install ${entry.name}`
                          : `Open official download page for ${entry.name}`
                      }
                    >
                      {busy === "downloading" ? (
                        <Loader2 className="w-3 h-3 animate-spin" />
                      ) : (
                        <Download className="w-3 h-3" />
                      )}
                      {busy === "downloading" ? "Downloading..." : "Download"}
                    </button>
                  )}

                  {entry.installed && (
                    <button
                      onClick={() => handleTestSolver(entry)}
                      disabled={!!busy}
                      className={btnBase}
                    >
                      {busy === "testing" ? (
                        <Loader2 className="w-3 h-3 animate-spin" />
                      ) : (
                        <Play className="w-3 h-3" />
                      )}
                      Test
                    </button>
                  )}

                  {entry.installed && entry.can_remove && (
                    <button
                      onClick={() => handleRemoveSolver(entry)}
                      disabled={!!busy}
                      className={btnBase}
                    >
                      <Trash2 className="w-3 h-3" />
                      Remove
                    </button>
                  )}

                  <button
                    onClick={() => openExternalUrl(entry.website_url)}
                    className={btnBase}
                    title={entry.website_url}
                  >
                    Website
                    <ExternalLink className="w-2.5 h-2.5 opacity-70" />
                  </button>

                  <button
                    onClick={() => handleLocateSolver(entry)}
                    disabled={!!busy}
                    className={btnBase}
                    title={`Select existing ${entry.binary_hint} on disk`}
                  >
                    Locate...
                  </button>
                </div>
              </div>
            );
          })}
        </div>
      </section>

      {/* Section 2: Python Visualization Libraries — On-Demand pip Install (Not Bundled) */}
      <section className="space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <h3 className="text-sm font-bold flex items-center gap-2">
              <Download className="w-4 h-4 text-cyan-400" />
              Python Visualization Libraries: one click to install
            </h3>
            <p className="text-xs text-slate-400">
              Python visualization packages are excluded from the FIRMA installer for clean licensing (including LGPL Pygal). Built-in Rust Native SVG works without Python; install Python libraries on-demand via pip.
            </p>
          </div>
          <div className="flex items-center gap-2">
            {pyStatus?.python_version ? (
              <>
                <span className="text-[11px] px-2 py-0.5 rounded-full border border-emerald-500/40 bg-emerald-500/10 text-emerald-400 font-mono">
                  Python {pyStatus.python_version}
                </span>
                <button
                  onClick={() => handleInstallPyLib("all")}
                  disabled={!!busyPy["all"]}
                  className="px-2.5 py-1 text-[11px] font-semibold rounded-md bg-cyan-600 hover:bg-cyan-500 text-white transition inline-flex items-center gap-1 disabled:opacity-50"
                >
                  {busyPy["all"] ? (
                    <Loader2 className="w-3 h-3 animate-spin" />
                  ) : (
                    <Download className="w-3 h-3" />
                  )}
                  {busyPy["all"] ? "Installing All..." : "Install All"}
                </button>
              </>
            ) : (
              <button
                onClick={() => openExternalUrl("https://www.python.org/downloads/")}
                className="px-2.5 py-1 text-[11px] font-semibold rounded-md bg-amber-600 hover:bg-amber-500 text-white transition inline-flex items-center gap-1"
              >
                <Download className="w-3 h-3" />
                Download Python
                <ExternalLink className="w-2.5 h-2.5 opacity-80" />
              </button>
            )}
          </div>
        </div>

        {pyMsg["all"] && (
          <div
            className={`text-[11px] px-3 py-1.5 rounded-lg border ${
              pyMsg["all"].ok
                ? "bg-emerald-950/40 border-emerald-500/40 text-emerald-300"
                : "bg-rose-950/40 border-rose-500/40 text-rose-300"
            }`}
          >
            {pyMsg["all"].text}
          </div>
        )}

        <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-5 gap-3">
          {PY_VIZ_META.map((meta) => {
            const info = pyStatus?.libraries.find((l) => l.id === meta.id);
            const installed = !!info?.installed;
            const busy = busyPy[meta.id];
            const msg = pyMsg[meta.id];

            return (
              <div
                key={meta.id}
                className={`p-3.5 rounded-xl border flex flex-col justify-between gap-2.5 transition ${
                  installed
                    ? dark
                      ? "border-emerald-500/45 bg-slate-900/80"
                      : "border-emerald-500/60 bg-emerald-50/30"
                    : dark
                    ? "border-slate-800 bg-slate-900/60"
                    : "border-slate-200 bg-white"
                }`}
              >
                <div className="space-y-1.5">
                  <div className="flex items-center justify-between gap-1.5">
                    <span className="text-xs font-bold">{meta.name}</span>
                    {installed ? (
                      <span className="text-[10px] px-2 py-0.5 rounded-full border border-emerald-500/60 bg-emerald-500/10 text-emerald-400 font-semibold whitespace-nowrap">
                        {info?.version ? `v${info.version}` : "Installed"}
                      </span>
                    ) : (
                      <span className="text-[10px] px-2 py-0.5 rounded-full border border-slate-700 bg-slate-800/70 text-slate-400 whitespace-nowrap">
                        Not installed
                      </span>
                    )}
                  </div>
                  <div className="text-[11px] text-slate-400">{meta.license}</div>
                  <div className="text-[11px] font-mono text-cyan-400">
                    pip install {meta.id}
                  </div>
                  <p className="text-[11px] text-slate-400/90 leading-snug">{meta.note}</p>
                  {msg && (
                    <div
                      className={`text-[10px] px-2 py-1 rounded border break-words ${
                        msg.ok
                          ? "bg-emerald-950/40 border-emerald-500/40 text-emerald-300"
                          : "bg-rose-950/40 border-rose-500/40 text-rose-300"
                      }`}
                    >
                      {msg.text}
                    </div>
                  )}
                </div>

                <div className="flex flex-wrap gap-1.5 pt-1">
                  {!installed ? (
                    <button
                      onClick={() => handleInstallPyLib(meta.id)}
                      disabled={!!busy}
                      className="px-2.5 py-1 text-[11px] font-semibold rounded-md bg-emerald-600 hover:bg-emerald-500 text-white transition inline-flex items-center gap-1 disabled:opacity-50"
                    >
                      {busy === "installing" ? (
                        <Loader2 className="w-3 h-3 animate-spin" />
                      ) : (
                        <Download className="w-3 h-3" />
                      )}
                      {busy === "installing" ? "Installing..." : "Install"}
                    </button>
                  ) : (
                    <button
                      onClick={() => handleUninstallPyLib(meta.id)}
                      disabled={!!busy}
                      className={btnBase}
                    >
                      {busy === "removing" ? (
                        <Loader2 className="w-3 h-3 animate-spin" />
                      ) : (
                        <Trash2 className="w-3 h-3" />
                      )}
                      Remove
                    </button>
                  )}
                  <button
                    onClick={() => openExternalUrl(meta.website)}
                    className={btnBase}
                    title={meta.website}
                  >
                    Website
                    <ExternalLink className="w-2.5 h-2.5 opacity-70" />
                  </button>
                </div>
              </div>
            );
          })}
        </div>
      </section>

      {/* Section 3: Commercial Solvers — Official Download Links & Runtime Dynamic Plugin */}
      <section className="space-y-3">
        <div>
          <h3 className="text-sm font-bold flex items-center gap-2">
            <Plug className="w-4 h-4 text-brand-400" />
            Commercial Solvers — Official Download & Runtime Plugin (Rust{" "}
            <code className="font-mono text-brand-300">libloading</code>)
          </h3>
          <p className="text-xs text-slate-400">
            Commercial solvers require your own vendor or academic license. Click{" "}
            <strong>Download</strong> to visit the official vendor site, then point FIRMA to your licensed{" "}
            <code>.dll</code> / <code>.so</code> / <code>.dylib</code>.
          </p>
        </div>

        <div className="space-y-2.5">
          {VENDOR_META.map(({ vendor, label, hint, website, downloadUrl }) => {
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
                  <div className="flex items-center gap-2">
                    <button
                      onClick={() => openExternalUrl(downloadUrl)}
                      className="px-2.5 py-1 text-[11px] font-semibold rounded-md bg-brand-600/90 hover:bg-brand-500 text-white transition inline-flex items-center gap-1"
                      title={downloadUrl}
                    >
                      <Download className="w-3 h-3" />
                      Download
                      <ExternalLink className="w-2.5 h-2.5 opacity-80" />
                    </button>
                    <button
                      onClick={() => openExternalUrl(website)}
                      className={btnBase}
                      title={website}
                    >
                      Website
                    </button>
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
                      aria-label="Browse shared library (.dll/.so/.dylib)"
                      title="Browse shared library (.dll/.so/.dylib)"
                      className={`px-2.5 py-1.5 rounded-lg border flex items-center gap-1 ${
                        dark
                          ? "border-slate-700 bg-slate-800 hover:border-brand-400"
                          : "border-slate-300 bg-slate-100"
                      }`}
                    >
                      <FolderOpen className="w-3.5 h-3.5" /> Locate...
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

      {/* Section 3: Built-in Native Rust Solvers (Compiled into FIRMA) */}
      <section className="space-y-2.5">
        <div>
          <h3 className="text-sm font-bold flex items-center gap-2">
            <Cpu className="w-4 h-4 text-amber-400" />
            Built-in Native Rust Solvers (Compiled into FIRMA)
          </h3>
          <p className="text-xs text-slate-400">
            Zero external dependencies — always ready out of the box.
          </p>
        </div>

        <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-2.5">
          {nativeRustSolvers.map((s) => {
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
                    <span className="text-[10px] px-1.5 py-0.5 rounded bg-amber-500/20 text-amber-300 font-semibold">
                      NATIVE RUST
                    </span>
                  </div>
                  <span className="text-[10px] font-mono text-slate-400 truncate max-w-[140px]">
                    {s.available ? "Ready" : "Needs HiGHS/Ipopt"}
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

      {/* Section 4: Complete FelooPy Optimization Ecosystem (234 Packages — On-Demand User Install) */}
      <EcosystemSolversSection
        solvers={solvers}
        onSelectSolver={onSelectSolver}
        onRefreshSolvers={onRefreshSolvers}
        dark={dark}
      />

      {/* Section 5: Automatic Bridge System Default Settings */}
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
