import React, { useEffect, useRef, useState } from "react";
import Plotly from "plotly.js-dist-min";
import { invoke } from "@tauri-apps/api/core";
import { save } from "@tauri-apps/plugin-dialog";
import {
  Download,
  ExternalLink,
  FileSpreadsheet,
  Image as ImageIcon,
  Layers,
  Moon,
  SlidersHorizontal,
  Sun,
} from "lucide-react";
import {
  PYTHON_LIB_OPTIONS,
  PythonVizRenderResult,
  PythonVizStatus,
  PyVizCanvas,
} from "./PyVizCanvas";
import { ResizableChartFrame } from "./ResizableChartFrame";
import {
  CopyFigureButton,
  copyImageDataUrlToClipboard,
  DEFAULT_FIGURE_PROPS,
  FigureProperties,
  FigurePropertyEditor,
} from "./FigurePropertyEditor";

/** Clean old undocked plot payloads so localStorage never overflows on large MATPOWER models. */
export function saveUndockedPayload(plotId: string, payload: UndockedPlotPayload) {
  try {
    const keys: string[] = [];
    for (let i = 0; i < localStorage.length; i++) {
      const k = localStorage.key(i);
      if (k && k.startsWith("firma-undocked-plot-")) keys.push(k);
    }
    // Keep at most 4 recent undocked payloads
    keys.sort();
    while (keys.length >= 4) {
      const oldest = keys.shift();
      if (oldest) localStorage.removeItem(oldest);
    }
    // Avoid storing huge duplicate plotlyTraces if x/series already represent the data
    const compact: UndockedPlotPayload =
      payload.x.length > 400
        ? { ...payload, plotlyTraces: undefined, plotlyLayout: undefined }
        : payload;
    localStorage.setItem(`firma-undocked-plot-${plotId}`, JSON.stringify(compact));
  } catch {
    // Last-resort minimal payload
    localStorage.setItem(
      `firma-undocked-plot-${plotId}`,
      JSON.stringify({
        ...payload,
        x: payload.x.slice(0, 2000),
        series: payload.series.map((s) => ({ name: s.name, values: s.values.slice(0, 2000) })),
        plotlyTraces: undefined,
        plotlyLayout: undefined,
      })
    );
  }
}

export interface UndockedPlotPayload {
  title: string;
  xlabel: string;
  ylabel: string;
  kind: string;
  x: string[];
  series: { name: string; values: number[] }[];
  plotlyTraces?: Plotly.Data[];
  plotlyLayout?: Partial<Plotly.Layout>;
  dark?: boolean;
  preferredEngine?: "plotly" | "matplotlib";
  theme?: string;
  library?: string;
}

export const UndockedPlotViewer: React.FC<{ plotId: string }> = ({ plotId }) => {
  const [payload, setPayload] = useState<UndockedPlotPayload | null>(null);
  const [dark, setDark] = useState(() => localStorage.getItem("firma-theme") === "dark");
  const [engine, setEngine] = useState<"plotly" | "matplotlib">("plotly");
  const [pyLib, setPyLib] = useState<string>("auto");
  const [mplTheme, setMplTheme] = useState<string>("publication");
  const [pyStatus, setPyStatus] = useState<PythonVizStatus | null>(null);
  const [pyResult, setPyResult] = useState<PythonVizRenderResult | null>(null);
  const [loadingMpl, setLoadingMpl] = useState(false);
  const [mplError, setMplError] = useState<string | null>(null);
  const [showFigProps, setShowFigProps] = useState(false);
  const [figProps, setFigProps] = useState<FigureProperties>({ ...DEFAULT_FIGURE_PROPS });
  const plotDivRef = useRef<HTMLDivElement>(null);
  const renderReqRef = useRef(0);

  useEffect(() => {
    document.documentElement.classList.toggle("dark", dark);
  }, [dark]);

  useEffect(() => {
    try {
      const raw = localStorage.getItem(`firma-undocked-plot-${plotId}`);
      if (raw) {
        const parsed = JSON.parse(raw) as UndockedPlotPayload;
        setPayload(parsed);
        if (parsed.dark !== undefined) setDark(parsed.dark);
        if (parsed.preferredEngine) setEngine(parsed.preferredEngine);
        if (parsed.theme) setMplTheme(parsed.theme);
        if (parsed.library) setPyLib(parsed.library);
      }
    } catch {
      /* ignore */
    }
    invoke<PythonVizStatus>("check_python_matplotlib")
      .then(setPyStatus)
      .catch(() => {});
  }, [plotId]);

  // Render Plotly when in plotly mode
  useEffect(() => {
    if (engine !== "plotly" || !payload || !plotDivRef.current) return;
    const bg = dark ? "#1e2024" : "#ffffff";
    const textColor = dark ? "#e5e7eb" : "#1e293b";
    const gridColor = dark ? "rgba(229,231,235,0.12)" : "rgba(30,41,59,0.10)";
    const palette = ["#005EB8", "#E31937", "#78BE20", "#0f766e", "#f59e0b", "#7c3aed"];

    const traces: Plotly.Data[] =
      payload.plotlyTraces && payload.plotlyTraces.length > 0
        ? payload.plotlyTraces
        : payload.series.map((s, idx) => ({
            type: payload.kind === "bar" || payload.kind === "stacked" ? "bar" : "scatter",
            mode: "lines+markers",
            name: s.name,
            x: payload.x,
            y: s.values,
            marker: { color: palette[idx % palette.length] },
            line: { color: palette[idx % palette.length], width: 2.3 },
          }));

    const borderColor = dark ? "#64748b" : "#334155";
    const layout: Partial<Plotly.Layout> = {
      ...(payload.plotlyLayout || {}),
      title: {
        text: figProps.titleOverride.trim() || payload.title || "FIRMA Plot",
        font: { family: figProps.fontFamily, size: figProps.titleSize },
      },
      paper_bgcolor: bg,
      plot_bgcolor: bg,
      font: { family: figProps.fontFamily, color: textColor, size: figProps.tickSize },
      showlegend: figProps.showLegend,
      xaxis: {
        ...(payload.plotlyLayout?.xaxis || {}),
        title: { text: figProps.xlabelOverride.trim() || payload.xlabel, font: { family: figProps.fontFamily, size: figProps.axisSize } },
        tickfont: { family: figProps.fontFamily, size: figProps.tickSize },
        showgrid: figProps.gridOn,
        gridcolor: gridColor,
        showline: true,
        linecolor: borderColor,
        mirror: figProps.boxOn ? "ticks" : false,
      },
      yaxis: {
        ...(payload.plotlyLayout?.yaxis || {}),
        title: { text: figProps.ylabelOverride.trim() || payload.ylabel, font: { family: figProps.fontFamily, size: figProps.axisSize } },
        tickfont: { family: figProps.fontFamily, size: figProps.tickSize },
        showgrid: figProps.gridOn,
        gridcolor: gridColor,
        showline: true,
        linecolor: borderColor,
        mirror: figProps.boxOn ? "ticks" : false,
      },
      barmode: payload.kind === "stacked" ? "stack" : payload.plotlyLayout?.barmode,
      autosize: true,
      margin: { t: 54, r: 30, b: 56, l: 64 },
    };

    Promise.resolve(
      Plotly.react(plotDivRef.current, traces, layout, { responsive: true, displaylogo: false })
    ).catch(() => {});

    const onResize = () => {
      if (plotDivRef.current) {
        (Plotly as unknown as { Plots?: { resize: (el: HTMLElement) => void } }).Plots?.resize(plotDivRef.current);
      }
    };
    window.addEventListener("resize", onResize);
    return () => window.removeEventListener("resize", onResize);
  }, [engine, payload, dark, figProps]);

  // Render Python / Rust / R visualization asynchronously with stale-request guard
  const renderMpl = async () => {
    if (!payload) return;
    const reqId = ++renderReqRef.current;
    setLoadingMpl(true);
    setMplError(null);
    try {
      const res = await invoke<PythonVizRenderResult>("render_matplotlib_image", {
        payload: {
          title: figProps.titleOverride.trim() || payload.title,
          xlabel: figProps.xlabelOverride.trim() || payload.xlabel,
          ylabel: figProps.ylabelOverride.trim() || payload.ylabel,
          kind: payload.kind,
          x: payload.x,
          series: payload.series,
          theme: mplTheme,
          dpi: 200,
          library: pyLib,
          font_family: figProps.fontFamily,
          title_size: figProps.titleSize,
          axis_size: figProps.axisSize,
          tick_size: figProps.tickSize,
          grid_on: figProps.gridOn,
          box_on: figProps.boxOn,
          show_legend: figProps.showLegend,
          legend_pos: figProps.legendPos,
          line_width: figProps.lineWidth,
        },
      });
      if (reqId === renderReqRef.current) {
        setPyResult(res);
      }
    } catch (e) {
      if (reqId === renderReqRef.current) {
        setMplError(String(e));
      }
    } finally {
      if (reqId === renderReqRef.current) {
        setLoadingMpl(false);
      }
    }
  };

  useEffect(() => {
    if (engine === "matplotlib" && payload) {
      renderMpl();
    }
  }, [engine, mplTheme, pyLib, payload, figProps]);

  const copyFigureForWord = async () => {
    if (!payload) return;
    if (engine === "plotly" && plotDivRef.current) {
      const toImg = (Plotly as unknown as { toImage?: (el: HTMLElement, opts: Record<string, unknown>) => Promise<string> }).toImage;
      if (toImg) {
        const url = await toImg(plotDivRef.current, { format: "png", width: 1500, height: 900, scale: 2 });
        await copyImageDataUrlToClipboard(url);
        return;
      }
    }
    if (pyResult && (pyResult.content_type === "image/png" || pyResult.content_type === "image/svg+xml")) {
      await copyImageDataUrlToClipboard(pyResult.content);
      return;
    }
    const res = await invoke<PythonVizRenderResult>("render_matplotlib_image", {
      payload: {
        title: figProps.titleOverride.trim() || payload.title,
        xlabel: figProps.xlabelOverride.trim() || payload.xlabel,
        ylabel: figProps.ylabelOverride.trim() || payload.ylabel,
        kind: payload.kind,
        x: payload.x,
        series: payload.series,
        theme: mplTheme,
        dpi: 300,
        library: "matplotlib",
        font_family: figProps.fontFamily,
        title_size: figProps.titleSize,
        axis_size: figProps.axisSize,
        tick_size: figProps.tickSize,
        grid_on: figProps.gridOn,
        box_on: figProps.boxOn,
        show_legend: figProps.showLegend,
        legend_pos: figProps.legendPos,
        line_width: figProps.lineWidth,
      },
    });
    await copyImageDataUrlToClipboard(res.content);
  };

  const openNativeMatplotlib = async () => {
    if (!payload) return;
    try {
      await invoke("open_matplotlib_window", {
        payload: {
          title: payload.title,
          xlabel: payload.xlabel,
          ylabel: payload.ylabel,
          kind: payload.kind,
          x: payload.x,
          series: payload.series,
          theme: mplTheme,
          dpi: 150,
          library: pyLib,
        },
      });
    } catch (e) {
      alert(String(e));
    }
  };

  const exportMatplotlib = async (ext: "png" | "pdf" | "svg") => {
    if (!payload) return;
    const slug = (payload.title || "firma_plot").replace(/[^\w.-]+/g, "_");
    const outPath = await save({
      defaultPath: `${slug}.${ext}`,
      filters: [{ name: ext.toUpperCase(), extensions: [ext] }],
    });
    if (!outPath) return;
    try {
      await invoke("export_matplotlib_file", {
        payload: {
          title: payload.title,
          xlabel: payload.xlabel,
          ylabel: payload.ylabel,
          kind: payload.kind,
          x: payload.x,
          series: payload.series,
          theme: mplTheme,
          dpi: 300,
        },
        outputPath: outPath,
      });
    } catch (e) {
      alert(`Export failed: ${e}`);
    }
  };

  const exportCsv = () => {
    if (!payload) return;
    const esc = (v: unknown) => {
      const s = v === null || v === undefined ? "" : String(v);
      return /[",\r\n]/.test(s) ? `"${s.replace(/"/g, '""')}"` : s;
    };
    const header = [payload.xlabel || "x", ...payload.series.map((s) => s.name)].map(esc).join(",");
    const nRows = Math.max(payload.x.length, ...payload.series.map((s) => s.values.length), 0);
    const rows = [header];
    for (let i = 0; i < nRows; i++) {
      rows.push([payload.x[i] ?? String(i + 1), ...payload.series.map((s) => s.values[i] ?? "")].map(esc).join(","));
    }
    const blob = new Blob([rows.join("\r\n") + "\r\n"], { type: "text/csv;charset=utf-8;" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = `${(payload.title || "firma_plot").replace(/[^\w.-]+/g, "_")}.csv`;
    document.body.appendChild(a);
    a.click();
    document.body.removeChild(a);
    setTimeout(() => URL.revokeObjectURL(url), 1000);
  };

  if (!payload) {
    return (
      <div className="h-dvh w-screen flex items-center justify-center bg-slate-100 dark:bg-slate-950 text-slate-600 dark:text-slate-300 text-sm">
        Plot data not found for window `{plotId}`.
      </div>
    );
  }

  return (
    <div className={`h-dvh w-screen flex flex-col overflow-hidden ${dark ? "bg-slate-950 text-slate-100" : "bg-slate-50 text-slate-900"}`}>
      {/* Sleek Undocked Window Header */}
      <header className={`flex flex-wrap items-center justify-between gap-2 px-4 py-2.5 border-b shrink-0 ${dark ? "bg-slate-900 border-slate-800" : "bg-white border-slate-200 shadow-sm"}`}>
        <div className="flex items-center gap-2 min-w-0">
          <span className="px-2 py-0.5 text-[10px] font-bold uppercase tracking-wider rounded bg-brand-600 text-white shrink-0">
            Undocked Plot
          </span>
          <h1 className="text-xs font-bold truncate">{payload.title || "FIRMA Visualization"}</h1>
        </div>

        <div className="flex items-center gap-1.5 flex-wrap">
          {/* Engine Toggle */}
          <div className={`flex rounded-lg border p-0.5 text-xs ${dark ? "bg-slate-950 border-slate-700" : "bg-slate-100 border-slate-200"}`}>
            <button
              onClick={() => setEngine("plotly")}
              className={`px-2.5 py-1 rounded-md font-medium transition ${engine === "plotly" ? "bg-brand-600 text-white shadow-sm" : "text-slate-500 hover:text-slate-800 dark:hover:text-slate-200"}`}
            >
              Interactive
            </button>
            <button
              onClick={() => setEngine("matplotlib")}
              disabled={pyStatus !== null && !pyStatus.available}
              title={pyStatus?.message || "Python Matplotlib 300 DPI Engine"}
              className={`px-2.5 py-1 rounded-md font-medium transition flex items-center gap-1 disabled:opacity-40 ${engine === "matplotlib" ? "bg-brand-600 text-white shadow-sm" : "text-slate-500 hover:text-slate-800 dark:hover:text-slate-200"}`}
            >
              <Layers className="w-3 h-3" /> Matplotlib
            </button>
          </div>

          {engine === "matplotlib" && (
            <>
              <select
                value={pyLib}
                onChange={(e) => setPyLib(e.target.value)}
                className={`px-2 py-1 text-xs rounded-lg border font-medium ${dark ? "bg-slate-950 border-slate-700" : "bg-white border-slate-300"}`}
              >
                {PYTHON_LIB_OPTIONS.map((o) => (
                  <option key={o.id} value={o.id}>{o.label}</option>
                ))}
              </select>
              <select
                value={mplTheme}
                onChange={(e) => setMplTheme(e.target.value)}
                className={`px-2 py-1 text-xs rounded-lg border ${dark ? "bg-slate-950 border-slate-700" : "bg-white border-slate-300"}`}
              >
                <option value="publication">IEEE / Springer</option>
                <option value="pertamina">Pertamina Corporate</option>
                <option value="seaborn">Seaborn Classic</option>
                <option value="dark">Dark Studio</option>
              </select>
            </>
          )}

          {pyStatus?.available && (
            <button
              onClick={openNativeMatplotlib}
              title="Open native interactive Python Matplotlib figure window (plt.show)"
              className="px-2.5 py-1 text-xs font-semibold rounded-lg bg-emerald-600 hover:bg-emerald-700 text-white flex items-center gap-1 transition"
            >
              <ExternalLink className="w-3 h-3" /> Native Matplotlib
            </button>
          )}

          <button
            onClick={() => setShowFigProps((s) => !s)}
            title="Edit Figure Properties (Grid, Box, Font, Size X/Y, Title, Legend)"
            className={`px-2 py-1 text-xs font-semibold rounded-lg border flex items-center gap-1 transition ${
              showFigProps
                ? "bg-brand-600 border-brand-600 text-white"
                : dark
                ? "border-slate-700 bg-slate-800 hover:border-brand-500"
                : "border-slate-300 bg-white hover:border-brand-500"
            }`}
          >
            <SlidersHorizontal className="w-3 h-3" /> Properties
          </button>

          <CopyFigureButton onCopy={copyFigureForWord} dark={dark} />

          <button
            onClick={() => (engine === "matplotlib" ? exportMatplotlib("png") : plotDivRef.current && Plotly.downloadImage(plotDivRef.current, { format: "png", width: 1600, height: 950, filename: payload.title || "firma_plot" }))}
            className={`px-2 py-1 text-xs rounded-lg border flex items-center gap-1 ${dark ? "border-slate-700 bg-slate-800 hover:border-brand-500" : "border-slate-300 bg-white hover:border-brand-500"}`}
          >
            <ImageIcon className="w-3 h-3" /> PNG
          </button>

          {pyStatus?.available && (
            <button
              onClick={() => exportMatplotlib("pdf")}
              title="Export 300 DPI Vector PDF via Python Matplotlib"
              className={`px-2 py-1 text-xs rounded-lg border flex items-center gap-1 ${dark ? "border-slate-700 bg-slate-800 hover:border-brand-500" : "border-slate-300 bg-white hover:border-brand-500"}`}
            >
              <Download className="w-3 h-3" /> PDF
            </button>
          )}

          <button
            onClick={exportCsv}
            className={`px-2 py-1 text-xs rounded-lg border flex items-center gap-1 ${dark ? "border-slate-700 bg-slate-800 hover:border-brand-500" : "border-slate-300 bg-white hover:border-brand-500"}`}
          >
            <FileSpreadsheet className="w-3 h-3" /> CSV
          </button>

          <button
            onClick={() => setDark((d) => !d)}
            className={`p-1.5 rounded-lg border ${dark ? "border-slate-700 bg-slate-800" : "border-slate-300 bg-white"}`}
          >
            {dark ? <Sun className="w-3.5 h-3.5 text-amber-400" /> : <Moon className="w-3.5 h-3.5" />}
          </button>
        </div>
      </header>

      {/* MATLAB-Style Figure Property Editor Drawer */}
      {showFigProps && (
        <div className="px-3 pt-2 shrink-0">
          <FigurePropertyEditor
            props={figProps}
            onChange={setFigProps}
            dark={dark}
            defaultTitle={payload.title}
            defaultXLabel={payload.xlabel}
            defaultYLabel={payload.ylabel}
          />
        </div>
      )}

      {/* Main Mouse-Resizable Proportional Plot Canvas */}
      <main className="flex-1 p-2 overflow-hidden flex flex-col min-h-0">
        <ResizableChartFrame dark={dark} defaultHeight={560}>
          {engine === "plotly" ? (
            <div ref={plotDivRef} className="w-full h-full" />
          ) : (
            <PyVizCanvas result={pyResult} loading={loadingMpl} error={mplError} title={payload.title} dark={dark} />
          )}
        </ResizableChartFrame>
      </main>
    </div>
  );
};
