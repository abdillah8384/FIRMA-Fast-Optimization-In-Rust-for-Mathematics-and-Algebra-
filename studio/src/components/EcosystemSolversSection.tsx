import React, { useCallback, useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import {
  CheckCircle2,
  Download,
  ExternalLink,
  FolderOpen,
  Loader2,
  Package,
  RefreshCw,
  Search,
  ShieldCheck,
  Trash2,
} from "lucide-react";
import feloopyEnginesRaw from "../data/feloopy_engines.json";
import { SolverActionResult, SolverInfo } from "../types";

export interface EcosystemEngine {
  slug: string;
  name: string;
  kind: "solver" | "interface";
  lang: "python" | "julia" | "cpp" | "c" | "rust" | string;
  free: boolean;
  license: string;
  caps: string[];
  desc: string;
  repo: string | null;
  pypi: string | null;
  home: string | null;
  install: string | null;
  flp: boolean;
}

interface EcosystemStatus {
  python_available: boolean;
  python_version: string | null;
  julia_available: boolean;
  julia_version: string | null;
  installed_pypi: Record<string, string>;
  installed_julia: string[];
  linked_paths: Record<string, string>;
}

const ALL_ENGINES = feloopyEnginesRaw as EcosystemEngine[];

const ALL_CAPS = Array.from(
  new Set(ALL_ENGINES.flatMap((e) => e.caps))
).sort();

const PAGE_SIZE = 24;

interface Props {
  solvers: SolverInfo[];
  onSelectSolver: (id: string) => void;
  onRefreshSolvers: () => void;
  dark: boolean;
}

export const EcosystemSolversSection: React.FC<Props> = ({
  solvers,
  onSelectSolver,
  onRefreshSolvers,
  dark,
}) => {
  const [status, setStatus] = useState<EcosystemStatus | null>(null);
  const [scanning, setScanning] = useState(false);
  const [query, setQuery] = useState("");
  const [langFilter, setLangFilter] = useState<string>("all");
  const [kindFilter, setKindFilter] = useState<string>("all");
  const [licenseFilter, setLicenseFilter] = useState<string>("all");
  const [capFilter, setCapFilter] = useState<string>("all");
  const [installedOnly, setInstalledOnly] = useState(false);
  const [visibleCount, setVisibleCount] = useState(PAGE_SIZE);
  const [busyMap, setBusyMap] = useState<Record<string, string>>({});
  const [msgMap, setMsgMap] = useState<Record<string, SolverActionResult>>({});

  const refreshEcosystem = useCallback(async () => {
    setScanning(true);
    try {
      const res = await invoke<EcosystemStatus>("check_ecosystem_packages");
      setStatus(res);
    } catch {
      // ignore
    } finally {
      setScanning(false);
    }
  }, []);

  useEffect(() => {
    void refreshEcosystem();
  }, [refreshEcosystem]);

  const openExternal = async (url: string) => {
    try {
      await invoke("open_update_url", { url });
    } catch {
      window.open(url, "_blank", "noopener,noreferrer");
    }
  };

  const getInstallInfo = useCallback(
    (eng: EcosystemEngine): { installed: boolean; detail: string | null } => {
      if (!status) return { installed: false, detail: null };
      if (eng.pypi) {
        const key1 = eng.pypi.toLowerCase();
        const key2 = key1.replace(/_/g, "-");
        const ver = status.installed_pypi[key1] || status.installed_pypi[key2];
        if (ver) return { installed: true, detail: `pip v${ver}` };
      }
      if (eng.lang === "julia") {
        const jName = eng.name.replace(/\.jl$/i, "").toLowerCase();
        if (status.installed_julia.includes(jName)) {
          return { installed: true, detail: "Julia Pkg" };
        }
      }
      const linked =
        status.linked_paths[eng.slug.toLowerCase()] ||
        status.linked_paths[eng.name.toLowerCase()];
      if (linked) {
        return { installed: true, detail: "Linked binary" };
      }
      // Check if directly available in FOSI
      const fosiMatch = solvers.find(
        (s) =>
          s.available &&
          (s.id.toLowerCase() === eng.slug.toLowerCase() ||
            s.id.toLowerCase() === eng.name.toLowerCase())
      );
      if (fosiMatch) {
        return { installed: true, detail: `FOSI (${fosiMatch.id})` };
      }
      return { installed: false, detail: null };
    },
    [status, solvers]
  );

  const installedCount = useMemo(() => {
    if (!status) return 0;
    return ALL_ENGINES.filter((e) => getInstallInfo(e).installed).length;
  }, [status, getInstallInfo]);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    return ALL_ENGINES.filter((e) => {
      if (langFilter !== "all" && e.lang !== langFilter) return false;
      if (kindFilter !== "all" && e.kind !== kindFilter) return false;
      if (licenseFilter === "free" && !e.free) return false;
      if (licenseFilter === "commercial" && e.free) return false;
      if (capFilter !== "all" && !e.caps.includes(capFilter)) return false;
      if (installedOnly && !getInstallInfo(e).installed) return false;
      if (q) {
        const hay = `${e.name} ${e.slug} ${e.desc} ${e.license} ${e.caps.join(" ")} ${e.pypi || ""}`.toLowerCase();
        if (!hay.includes(q)) return false;
      }
      return true;
    });
  }, [query, langFilter, kindFilter, licenseFilter, capFilter, installedOnly, getInstallInfo]);

  // Reset pagination when filters change
  useEffect(() => {
    setVisibleCount(PAGE_SIZE);
  }, [query, langFilter, kindFilter, licenseFilter, capFilter, installedOnly]);

  const handleInstall = async (eng: EcosystemEngine) => {
    const canPip = eng.lang === "python" && (!!eng.pypi || !!eng.repo);
    const canJulia = eng.lang === "julia";
    if (!canPip && !canJulia) {
      const targetUrl =
        eng.home ||
        (eng.repo ? `https://github.com/${eng.repo}` : `https://feloopy.github.io/engines/#${eng.slug}`);
      await openExternal(targetUrl);
      return;
    }

    setBusyMap((prev) => ({ ...prev, [eng.slug]: "installing" }));
    try {
      const res = await invoke<SolverActionResult>("install_ecosystem_package", {
        slug: eng.slug,
        name: eng.name,
        lang: eng.lang,
        pypi: eng.pypi,
        repo: eng.repo,
      });
      setMsgMap((prev) => ({ ...prev, [eng.slug]: res }));
      await refreshEcosystem();
      onRefreshSolvers();
    } catch (err) {
      setMsgMap((prev) => ({
        ...prev,
        [eng.slug]: {
          ok: false,
          solver_id: eng.slug,
          message: String(err),
          installed_path: null,
          elapsed_ms: null,
        },
      }));
    } finally {
      setBusyMap((prev) => {
        const next = { ...prev };
        delete next[eng.slug];
        return next;
      });
    }
  };

  const handleUninstall = async (eng: EcosystemEngine) => {
    setBusyMap((prev) => ({ ...prev, [eng.slug]: "removing" }));
    try {
      const res = await invoke<SolverActionResult>("uninstall_ecosystem_package", {
        slug: eng.slug,
        name: eng.name,
        lang: eng.lang,
        pypi: eng.pypi,
      });
      setMsgMap((prev) => ({ ...prev, [eng.slug]: res }));
      await refreshEcosystem();
      onRefreshSolvers();
    } catch (err) {
      setMsgMap((prev) => ({
        ...prev,
        [eng.slug]: {
          ok: false,
          solver_id: eng.slug,
          message: String(err),
          installed_path: null,
          elapsed_ms: null,
        },
      }));
    } finally {
      setBusyMap((prev) => {
        const next = { ...prev };
        delete next[eng.slug];
        return next;
      });
    }
  };

  const handleLocateBinary = async (eng: EcosystemEngine) => {
    const selected = await open({
      multiple: false,
      title: `Locate ${eng.name} executable or shared library`,
      filters: [
        { name: "Solver Binary / Library", extensions: ["exe", "dll", "so", "dylib", "*"] },
      ],
    });
    if (typeof selected !== "string") return;
    setBusyMap((prev) => ({ ...prev, [eng.slug]: "locating" }));
    try {
      const res = await invoke<SolverActionResult>("locate_solver_binary", {
        solverId: eng.slug,
        path: selected,
      });
      setMsgMap((prev) => ({ ...prev, [eng.slug]: res }));
      await refreshEcosystem();
      onRefreshSolvers();
    } catch (err) {
      setMsgMap((prev) => ({
        ...prev,
        [eng.slug]: {
          ok: false,
          solver_id: eng.slug,
          message: String(err),
          installed_path: null,
          elapsed_ms: null,
        },
      }));
    } finally {
      setBusyMap((prev) => {
        const next = { ...prev };
        delete next[eng.slug];
        return next;
      });
    }
  };

  const btnBase = dark
    ? "px-2 py-1 text-[11px] font-medium rounded-md border border-slate-700 bg-slate-800/90 hover:border-slate-500 hover:bg-slate-700/80 text-slate-100 transition inline-flex items-center gap-1 disabled:opacity-50"
    : "px-2 py-1 text-[11px] font-medium rounded-md border border-slate-300 bg-slate-100 hover:border-slate-400 hover:bg-slate-200 text-slate-800 transition inline-flex items-center gap-1 disabled:opacity-50";

  const pillCls = (active: boolean) =>
    active
      ? "px-2.5 py-1 text-[11px] font-semibold rounded-full bg-brand-600 text-white transition"
      : dark
      ? "px-2.5 py-1 text-[11px] font-medium rounded-full border border-slate-700 bg-slate-900 text-slate-300 hover:border-slate-500 transition"
      : "px-2.5 py-1 text-[11px] font-medium rounded-full border border-slate-300 bg-white text-slate-700 hover:border-brand-400 transition";

  return (
    <section className="space-y-3">
      {/* Header & Legal Compliance Notice */}
      <div className="flex flex-wrap items-start justify-between gap-2">
        <div>
          <h3 className="text-sm font-bold flex items-center gap-2">
            <Package className="w-4 h-4 text-violet-400" />
            Complete Optimization Ecosystem ({ALL_ENGINES.length} Solver &amp; Modeling Packages)
          </h3>
          <p className="text-xs text-slate-400 mt-0.5">
            Full catalog synced with{" "}
            <button
              onClick={() => openExternal("https://feloopy.github.io/engines/")}
              className="text-brand-400 hover:underline font-medium"
            >
              FelooPy Engines Registry
            </button>
            . <strong>Zero third-party packages are bundled in FIRMA</strong> — users download &amp; install directly from official PyPI, Julia Pkg, or vendor sources into their own environment to stay 100% legally &amp; license compliant.
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          {status?.python_available ? (
            <span className="text-[11px] px-2 py-0.5 rounded-full border border-emerald-500/40 bg-emerald-500/10 text-emerald-400 font-mono">
              Python {status.python_version}
            </span>
          ) : (
            <button
              onClick={() => openExternal("https://www.python.org/downloads/")}
              className="text-[11px] px-2 py-0.5 rounded-full border border-amber-500/40 bg-amber-500/10 text-amber-400 hover:bg-amber-500/20"
            >
              Python not found (Download)
            </button>
          )}
          {status?.julia_available && (
            <span className="text-[11px] px-2 py-0.5 rounded-full border border-purple-500/40 bg-purple-500/10 text-purple-300 font-mono">
              Julia {status.julia_version}
            </span>
          )}
          <span className="text-[11px] px-2 py-0.5 rounded-full border border-brand-500/40 bg-brand-500/10 text-brand-300 font-semibold">
            {installedCount}/{ALL_ENGINES.length} Installed
          </span>
          <button
            onClick={refreshEcosystem}
            disabled={scanning}
            className={`px-2.5 py-1 text-xs rounded-lg border flex items-center gap-1.5 ${
              dark
                ? "border-slate-700 bg-slate-900 hover:border-brand-500 text-slate-200"
                : "border-slate-300 bg-white text-slate-700"
            }`}
          >
            <RefreshCw className={`w-3.5 h-3.5 ${scanning ? "animate-spin" : ""}`} />
            {scanning ? "Scanning..." : "Scan Installed"}
          </button>
        </div>
      </div>

      {/* Search & Filters Bar */}
      <div
        className={`p-3 rounded-xl border space-y-2.5 ${
          dark ? "bg-slate-900/70 border-slate-800" : "bg-slate-50 border-slate-200"
        }`}
      >
        <div className="flex flex-wrap items-center gap-2">
          <div className="relative flex-1 min-w-[220px]">
            <Search className="w-3.5 h-3.5 text-slate-400 absolute left-2.5 top-1/2 -translate-y-1/2" />
            <input
              type="text"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder="Search 234 solvers & packages (e.g. pyomo, pulp, gurobi, optuna, scipy, highs, cvxpy, pymoo)..."
              className={`w-full pl-8 pr-3 py-1.5 text-xs rounded-lg border ${
                dark
                  ? "bg-slate-950 border-slate-700 text-slate-100 placeholder:text-slate-500"
                  : "bg-white border-slate-300 text-slate-900 placeholder:text-slate-400"
              }`}
            />
          </div>

          <select
            value={capFilter}
            onChange={(e) => setCapFilter(e.target.value)}
            aria-label="Filter by optimization category"
            className={`px-2.5 py-1.5 text-xs rounded-lg border ${
              dark
                ? "bg-slate-950 border-slate-700 text-slate-200"
                : "bg-white border-slate-300 text-slate-800"
            }`}
          >
            <option value="all">All Categories ({ALL_CAPS.length})</option>
            {ALL_CAPS.map((cap) => (
              <option key={cap} value={cap}>
                {cap}
              </option>
            ))}
          </select>

          <label className="inline-flex items-center gap-1.5 text-xs font-medium cursor-pointer select-none px-2">
            <input
              type="checkbox"
              checked={installedOnly}
              onChange={(e) => setInstalledOnly(e.target.checked)}
              className="rounded accent-emerald-500"
            />
            Installed only
          </label>
        </div>

        <div className="flex flex-wrap items-center gap-3 text-[11px]">
          <div className="flex flex-wrap items-center gap-1">
            <span className="text-slate-400 mr-1">Language:</span>
            {["all", "python", "julia", "cpp", "c", "rust"].map((l) => (
              <button key={l} onClick={() => setLangFilter(l)} className={pillCls(langFilter === l)}>
                {l === "all" ? "All" : l === "cpp" ? "C++" : l.charAt(0).toUpperCase() + l.slice(1)}
              </button>
            ))}
          </div>

          <div className="flex flex-wrap items-center gap-1">
            <span className="text-slate-400 mr-1">Type:</span>
            {["all", "solver", "interface"].map((k) => (
              <button key={k} onClick={() => setKindFilter(k)} className={pillCls(kindFilter === k)}>
                {k === "all" ? "All" : k.charAt(0).toUpperCase() + k.slice(1)}
              </button>
            ))}
          </div>

          <div className="flex flex-wrap items-center gap-1">
            <span className="text-slate-400 mr-1">License:</span>
            {[
              { id: "all", label: "All" },
              { id: "free", label: "Free / OSS" },
              { id: "commercial", label: "Commercial" },
            ].map((lic) => (
              <button
                key={lic.id}
                onClick={() => setLicenseFilter(lic.id)}
                className={pillCls(licenseFilter === lic.id)}
              >
                {lic.label}
              </button>
            ))}
          </div>
        </div>

        <div className="text-[11px] text-slate-400 flex items-center justify-between">
          <span>
            Showing <strong>{Math.min(visibleCount, filtered.length)}</strong> of{" "}
            <strong>{filtered.length}</strong> matching packages (total {ALL_ENGINES.length})
          </span>
          <span className="inline-flex items-center gap-1 text-emerald-400/90">
            <ShieldCheck className="w-3.5 h-3.5" />
            User-Initiated Download · Clean Licensing
          </span>
        </div>
      </div>

      {/* Cards Grid */}
      <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4 gap-3">
        {filtered.slice(0, visibleCount).map((eng) => {
          const info = getInstallInfo(eng);
          const busy = busyMap[eng.slug];
          const msg = msgMap[eng.slug];
          const canOneClick =
            (eng.lang === "python" && (!!eng.pypi || !!eng.repo)) || eng.lang === "julia";
          const fosiMatch = solvers.find(
            (s) =>
              s.available &&
              (s.id.toLowerCase() === eng.slug.toLowerCase() ||
                s.id.toLowerCase() === eng.name.toLowerCase())
          );

          const installHint = eng.pypi
            ? `pip install ${eng.pypi}`
            : eng.lang === "julia"
            ? `Pkg.add("${eng.name.replace(/\.jl$/i, "")}")`
            : eng.install
            ? eng.install
            : eng.repo
            ? `github.com/${eng.repo}`
            : "Official vendor download";

          const externalUrl =
            eng.home ||
            (eng.repo ? `https://github.com/${eng.repo}` : null) ||
            (eng.pypi ? `https://pypi.org/project/${eng.pypi}/` : `https://feloopy.github.io/engines/#${eng.slug}`);

          return (
            <div
              key={eng.slug}
              className={`p-3 rounded-xl border flex flex-col justify-between gap-2 transition ${
                info.installed
                  ? dark
                    ? "border-emerald-500/45 bg-slate-900/85"
                    : "border-emerald-500/60 bg-emerald-50/30"
                  : dark
                  ? "border-slate-800 bg-slate-900/60 hover:border-slate-700"
                  : "border-slate-200 bg-white hover:border-slate-300"
              }`}
            >
              <div className="space-y-1.5">
                <div className="flex items-start justify-between gap-1.5">
                  <span className="text-xs font-bold tracking-tight break-all">
                    {eng.name}
                  </span>
                  {info.installed ? (
                    <span className="text-[10px] px-1.5 py-0.5 rounded-full border border-emerald-500/50 bg-emerald-500/15 text-emerald-400 font-semibold whitespace-nowrap inline-flex items-center gap-0.5">
                      <CheckCircle2 className="w-2.5 h-2.5" />
                      {info.detail || "Installed"}
                    </span>
                  ) : (
                    <span className="text-[10px] px-1.5 py-0.5 rounded-full border border-slate-700 bg-slate-800/70 text-slate-400 whitespace-nowrap">
                      Not installed
                    </span>
                  )}
                </div>

                {/* Badges */}
                <div className="flex flex-wrap gap-1">
                  <span className="text-[10px] px-1.5 py-0.5 rounded bg-indigo-500/15 text-indigo-300 font-mono">
                    {eng.lang === "cpp" ? "C++" : eng.lang}
                  </span>
                  <span className="text-[10px] px-1.5 py-0.5 rounded bg-slate-700/60 text-slate-300">
                    {eng.kind}
                  </span>
                  <span
                    className={`text-[10px] px-1.5 py-0.5 rounded font-medium ${
                      eng.free
                        ? "bg-emerald-500/15 text-emerald-400"
                        : "bg-amber-500/15 text-amber-400"
                    }`}
                  >
                    {eng.free ? eng.license : `Commercial (${eng.license})`}
                  </span>
                </div>

                {/* Capabilities */}
                {eng.caps.length > 0 && (
                  <div className="flex flex-wrap gap-1">
                    {eng.caps.slice(0, 6).map((c) => (
                      <span
                        key={c}
                        className={`text-[9px] px-1.5 py-0.5 rounded font-mono font-semibold ${
                          dark
                            ? "bg-slate-800 text-cyan-300"
                            : "bg-slate-100 text-cyan-800"
                        }`}
                      >
                        {c}
                      </span>
                    ))}
                  </div>
                )}

                <p className="text-[11px] text-slate-400 leading-snug line-clamp-2">
                  {eng.desc}
                </p>

                <div className="text-[10px] font-mono text-cyan-400/90 truncate" title={installHint}>
                  {installHint}
                </div>

                {msg && (
                  <div
                    className={`text-[10px] px-2 py-1 rounded border leading-snug break-words ${
                      msg.ok
                        ? "bg-emerald-950/40 border-emerald-500/40 text-emerald-300"
                        : "bg-rose-950/40 border-rose-500/40 text-rose-300"
                    }`}
                  >
                    {msg.message}
                  </div>
                )}
              </div>

              {/* Action Buttons */}
              <div className="flex flex-wrap gap-1.5 pt-1">
                {!info.installed ? (
                  <button
                    onClick={() => handleInstall(eng)}
                    disabled={!!busy}
                    className={`px-2 py-1 text-[11px] font-semibold rounded-md text-white transition inline-flex items-center gap-1 disabled:opacity-50 ${
                      eng.free
                        ? "bg-emerald-600 hover:bg-emerald-500"
                        : "bg-amber-600 hover:bg-amber-500"
                    }`}
                    title={
                      canOneClick
                        ? `Download & install ${eng.name} into user environment`
                        : `Open official download page for ${eng.name}`
                    }
                  >
                    {busy === "installing" ? (
                      <Loader2 className="w-3 h-3 animate-spin" />
                    ) : (
                      <Download className="w-3 h-3" />
                    )}
                    {busy === "installing"
                      ? "Installing..."
                      : canOneClick
                      ? "Install"
                      : "Download"}
                  </button>
                ) : (
                  <>
                    {fosiMatch && (
                      <button
                        onClick={() => onSelectSolver(fosiMatch.id)}
                        className="px-2 py-1 text-[11px] font-semibold rounded-md bg-brand-600 hover:bg-brand-500 text-white transition"
                      >
                        Use in FIRMA
                      </button>
                    )}
                    <button
                      onClick={() => handleUninstall(eng)}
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
                  </>
                )}

                <button
                  onClick={() => handleLocateBinary(eng)}
                  disabled={!!busy}
                  className={btnBase}
                  title="Link an existing local binary or DLL for this solver"
                >
                  <FolderOpen className="w-3 h-3" />
                  Locate
                </button>

                <button
                  onClick={() => openExternal(externalUrl)}
                  className={btnBase}
                  title={externalUrl}
                >
                  Docs
                  <ExternalLink className="w-2.5 h-2.5 opacity-70" />
                </button>
              </div>
            </div>
          );
        })}
      </div>

      {/* Load More / Show All */}
      {visibleCount < filtered.length && (
        <div className="flex items-center justify-center gap-2 pt-2">
          <button
            onClick={() => setVisibleCount((c) => c + PAGE_SIZE)}
            className="px-4 py-1.5 text-xs font-semibold rounded-lg bg-brand-600 hover:bg-brand-500 text-white transition"
          >
            Load More ({filtered.length - visibleCount} remaining)
          </button>
          <button
            onClick={() => setVisibleCount(filtered.length)}
            className={btnBase}
          >
            Show All {filtered.length}
          </button>
        </div>
      )}
    </section>
  );
};
