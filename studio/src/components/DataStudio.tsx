import React, { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import {
  BarChart3,
  Database,
  FileSpreadsheet,
  Link2,
  Plus,
  Trash2,
  Upload,
} from "lucide-react";
import { DataBinding, TabularDataset } from "../types";

interface Props {
  dataset: TabularDataset | null;
  onDatasetLoaded: (ds: TabularDataset) => void;
  bindings: DataBinding[];
  onBindingsChange: (next: DataBinding[]) => void;
  onInsertFirmaSnippet: (snippet: string) => void;
  onJumpToCharts: () => void;
  dark: boolean;
}

export const DataStudio: React.FC<Props> = ({
  dataset,
  onDatasetLoaded,
  bindings,
  onBindingsChange,
  onInsertFirmaSnippet,
  onJumpToCharts,
  dark,
}) => {
  const [loading, setLoading] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  const [samples, setSamples] = useState<[string, string][]>([]);
  const [bindKind, setBindKind] = useState<"set" | "param">("param");
  const [bindName, setBindName] = useState("");
  const [bindCol, setBindCol] = useState("");

  useEffect(() => {
    invoke<[string, string][]>("get_sample_data_paths")
      .then(setSamples)
      .catch(() => {});
  }, []);

  useEffect(() => {
    if (dataset && dataset.headers.length > 0 && !bindCol) {
      setBindCol(dataset.headers[0]);
      setBindName(dataset.headers[0].replace(/[^a-zA-Z0-9_]/g, "_"));
    }
  }, [dataset]);

  const loadFile = async (path: string, sheet?: string) => {
    setLoading(true);
    setErr(null);
    try {
      const ds = await invoke<TabularDataset>("load_tabular_data", {
        path,
        sheet: sheet ?? null,
      });
      onDatasetLoaded(ds);
      if (ds.headers.length > 0) {
        setBindCol(ds.headers[0]);
        setBindName(ds.headers[0].replace(/[^a-zA-Z0-9_]/g, "_"));
      }
    } catch (e) {
      setErr(String(e));
    } finally {
      setLoading(false);
    }
  };

  const handleBrowse = async () => {
    const selected = await open({
      multiple: false,
      filters: [
        {
          name: "CSV & Excel Datasets",
          extensions: ["csv", "tsv", "xlsx", "xls", "xlsm", "xlsb", "ods"],
        },
      ],
    });
    if (typeof selected === "string") {
      await loadFile(selected);
    }
  };

  const addBinding = () => {
    if (!dataset || !bindName.trim() || !bindCol) return;
    const next: DataBinding = {
      target_kind: bindKind,
      target_name: bindName.trim(),
      file_path: dataset.file_path,
      sheet: dataset.format === "CSV" ? null : dataset.active_sheet,
      column: bindCol,
    };
    const filtered = bindings.filter(
      (b) => !(b.target_kind === next.target_kind && b.target_name === next.target_name)
    );
    onBindingsChange([...filtered, next]);
  };

  const insertDeclaration = () => {
    if (!dataset || !bindName.trim() || !bindCol) return;
    const escapedPath = dataset.file_path.replace(/\\/g, "/");
    const source =
      dataset.format !== "CSV"
        ? `xlsx("${escapedPath}", "${dataset.active_sheet || "Sheet1"}", "${bindCol}")`
        : `csv("${escapedPath}", "${bindCol}")`;
    const snippet =
      bindKind === "set"
        ? `  ${bindName.trim()} = ${source}   // under sets\n`
        : `  ${bindName.trim()}[I] = ${source}   // under params; I = the index this column follows\n`;
    onInsertFirmaSnippet(snippet);
  };

  return (
    <div className="h-full flex flex-col p-4 gap-4 overflow-y-auto">
      {/* Header & File Import Controls */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h3 className="text-sm font-semibold flex items-center gap-2">
            <FileSpreadsheet className="w-4 h-4 text-emerald-400" />
            CSV & Excel Data Connector (Native Rust calamine + csv)
          </h3>
          <p className="text-xs text-slate-400 mt-0.5">
            Import .csv, .xlsx, .xls workbooks, inspect statistics, plot columns, or bind them to FIRMA sets and params.
          </p>
        </div>
        <div className="flex items-center gap-2">
          <button
            onClick={handleBrowse}
            disabled={loading}
            className="px-3 py-1.5 text-xs font-semibold rounded-lg bg-emerald-600 hover:bg-emerald-500 text-white flex items-center gap-1.5 transition"
          >
            <Upload className="w-3.5 h-3.5" />
            {loading ? "Loading..." : "Import CSV / Excel"}
          </button>
          {dataset && (
            <button
              onClick={onJumpToCharts}
              className="px-3 py-1.5 text-xs font-semibold rounded-lg bg-brand-600 hover:bg-brand-500 text-white flex items-center gap-1.5 transition"
            >
              <BarChart3 className="w-3.5 h-3.5" />
              Plot Dataset
            </button>
          )}
        </div>
      </div>

      {/* Quick Sample Data Buttons */}
      {samples.length > 0 && (
        <div className="flex flex-wrap items-center gap-2">
          <span className="text-[11px] uppercase tracking-wider text-slate-400 font-semibold">
            Quick Load:
          </span>
          {samples.map(([label, path]) => (
            <button
              key={path}
              onClick={() => loadFile(path)}
              className={`px-2.5 py-1 text-xs rounded-md border transition ${
                dark
                  ? "bg-slate-900 border-slate-700 hover:border-emerald-500 text-slate-300"
                  : "bg-white border-slate-300 hover:border-emerald-600 text-slate-700"
              }`}
            >
              {label}
            </button>
          ))}
        </div>
      )}

      {err && (
        <div className="p-3 rounded-lg bg-rose-500/15 border border-rose-500/40 text-rose-300 text-xs">
          {err}
        </div>
      )}

      {dataset ? (
        <>
          {/* Workbook Info & Excel Sheet Selector */}
          <div
            className={`flex flex-wrap items-center justify-between gap-3 p-3 rounded-xl border ${
              dark ? "bg-slate-900/70 border-slate-800" : "bg-slate-50 border-slate-200"
            }`}
          >
            <div className="flex items-center gap-2.5 text-xs">
              <span className="px-2 py-0.5 rounded bg-emerald-500/20 text-emerald-400 font-bold">
                {dataset.format}
              </span>
              <span className="font-semibold">{dataset.file_name}</span>
              <span className="text-slate-400">
                {dataset.total_rows} rows × {dataset.headers.length} columns
              </span>
            </div>

            {dataset.sheets.length > 1 && (
              <div className="flex items-center gap-1.5">
                <span className="text-xs text-slate-400">Sheet:</span>
                {dataset.sheets.map((sh) => (
                  <button
                    key={sh}
                    onClick={() => loadFile(dataset.file_path, sh)}
                    className={`px-2.5 py-1 text-xs rounded-md font-medium transition ${
                      sh === dataset.active_sheet
                        ? "bg-brand-600 text-white"
                        : dark
                        ? "bg-slate-800 text-slate-300 hover:bg-slate-700"
                        : "bg-white border border-slate-300 text-slate-700"
                    }`}
                  >
                    {sh}
                  </button>
                ))}
              </div>
            )}
          </div>

          {/* Column-to-Model Binding Bar */}
          <div
            className={`p-3.5 rounded-xl border space-y-3 ${
              dark ? "bg-slate-900/60 border-slate-800" : "bg-white border-slate-200"
            }`}
          >
            <div className="text-xs font-semibold flex items-center gap-1.5 text-brand-400">
              <Link2 className="w-3.5 h-3.5" />
              Bind Column to FIRMA Model (set / param)
            </div>
            <div className="grid grid-cols-1 md:grid-cols-5 gap-2">
              <select
                value={bindKind}
                onChange={(e) => setBindKind(e.target.value as "set" | "param")}
                className={`px-2.5 py-1.5 text-xs rounded-lg border ${
                  dark
                    ? "bg-slate-950 border-slate-700 text-slate-100"
                    : "bg-slate-50 border-slate-300 text-slate-900"
                }`}
              >
                <option value="param">params (numbers)</option>
                <option value="set">sets (labels)</option>
              </select>
              <input
                value={bindName}
                onChange={(e) => setBindName(e.target.value)}
                placeholder="FIRMA name (e.g. cost)"
                className={`px-2.5 py-1.5 text-xs rounded-lg border ${
                  dark
                    ? "bg-slate-950 border-slate-700 text-slate-100"
                    : "bg-slate-50 border-slate-300 text-slate-900"
                }`}
              />
              <select
                value={bindCol}
                onChange={(e) => setBindCol(e.target.value)}
                className={`px-2.5 py-1.5 text-xs rounded-lg border ${
                  dark
                    ? "bg-slate-950 border-slate-700 text-slate-100"
                    : "bg-slate-50 border-slate-300 text-slate-900"
                }`}
              >
                {dataset.headers.map((h) => (
                  <option key={h} value={h}>
                    col: {h}
                  </option>
                ))}
              </select>
              <button
                onClick={addBinding}
                className="px-3 py-1.5 text-xs font-semibold rounded-lg bg-brand-600 hover:bg-brand-500 text-white flex items-center justify-center gap-1"
              >
                <Plus className="w-3.5 h-3.5" /> Live Bind
              </button>
              <button
                onClick={insertDeclaration}
                className={`px-3 py-1.5 text-xs font-medium rounded-lg border ${
                  dark
                    ? "border-slate-700 bg-slate-800 hover:border-brand-500 text-slate-200"
                    : "border-slate-300 bg-slate-100 hover:border-brand-600 text-slate-800"
                }`}
              >
                Insert Code
              </button>
            </div>

            {bindings.length > 0 && (
              <div className="flex flex-wrap gap-2 pt-1">
                {bindings.map((b, i) => (
                  <span
                    key={i}
                    className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-full text-xs bg-brand-500/15 border border-brand-500/30 text-brand-300"
                  >
                    <strong>
                      {b.target_kind} {b.target_name}
                    </strong>{" "}
                    ← {b.column}
                    <button
                      aria-label="Remove binding"
                    onClick={() => onBindingsChange(bindings.filter((_, idx) => idx !== i))}
                      className="hover:text-rose-400"
                    >
                      <Trash2 className="w-3 h-3" />
                    </button>
                  </span>
                ))}
              </div>
            )}
          </div>

          {/* Column Statistics Strip */}
          <div className="grid grid-cols-2 md:grid-cols-4 gap-2.5">
            {dataset.column_stats.map((st) => (
              <div
                key={st.name}
                className={`p-2.5 rounded-lg border text-xs ${
                  dark ? "bg-slate-900/50 border-slate-800" : "bg-white border-slate-200"
                }`}
              >
                <div className="flex items-center justify-between">
                  <span className="font-semibold truncate">{st.name}</span>
                  <span
                    className={`text-[10px] px-1.5 py-0.5 rounded ${
                      st.is_numeric
                        ? "bg-brand-500/15 text-brand-400"
                        : "bg-amber-500/15 text-amber-400"
                    }`}
                  >
                    {st.is_numeric ? "NUM" : "STR"}
                  </span>
                </div>
                {st.is_numeric && st.mean !== null ? (
                  <div className="mt-1.5 text-[11px] text-slate-400 space-y-0.5 font-mono">
                    <div>
                      min {st.min?.toFixed(2)} · max {st.max?.toFixed(2)}
                    </div>
                    <div>
                      μ {st.mean.toFixed(2)} · σ {st.std_dev?.toFixed(2)}
                    </div>
                  </div>
                ) : (
                  <div className="mt-1.5 text-[11px] text-slate-400">{st.count} entries</div>
                )}
              </div>
            ))}
          </div>

          {/* Spreadsheet Preview Table */}
          <div
            className={`rounded-xl border overflow-auto max-h-80 ${
              dark ? "border-slate-800" : "border-slate-200"
            }`}
          >
            <table className="w-full text-xs text-left border-collapse">
              <thead
                className={`sticky top-0 ${
                  dark ? "bg-slate-900 text-slate-300" : "bg-slate-100 text-slate-700"
                }`}
              >
                <tr>
                  <th className="px-3 py-2 border-b border-slate-800/60 text-slate-500 w-10">#</th>
                  {dataset.headers.map((h) => (
                    <th key={h} className="px-3 py-2 border-b border-slate-800/60 font-semibold">
                      {h}
                    </th>
                  ))}
                </tr>
              </thead>
              <tbody className="font-mono">
                {dataset.rows.slice(0, 150).map((row, rIdx) => (
                  <tr
                    key={rIdx}
                    className={
                      dark
                        ? "border-b border-slate-800/40 hover:bg-slate-800/40"
                        : "border-b border-slate-100 hover:bg-slate-50"
                    }
                  >
                    <td className="px-3 py-1.5 text-slate-500">{rIdx + 1}</td>
                    {dataset.headers.map((_, cIdx) => (
                      <td key={cIdx} className="px-3 py-1.5">
                        {row[cIdx] ?? ""}
                      </td>
                    ))}
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </>
      ) : (
        <div
          className={`flex-1 flex flex-col items-center justify-center rounded-2xl border-2 border-dashed p-10 text-center ${
            dark ? "border-slate-800 bg-slate-900/30" : "border-slate-300 bg-slate-50"
          }`}
        >
          <Database className="w-10 h-10 text-emerald-400/70 mb-3" />
          <h4 className="text-sm font-semibold">No CSV or Excel Dataset Loaded Yet</h4>
          <p className="text-xs text-slate-400 max-w-md mt-1">
            Click <strong>Import CSV / Excel</strong> above or choose one of the bundled power-system datasets to inspect tables, bind parameters, or visualize data with interactive 2D/3D charts.
          </p>
        </div>
      )}
    </div>
  );
};
