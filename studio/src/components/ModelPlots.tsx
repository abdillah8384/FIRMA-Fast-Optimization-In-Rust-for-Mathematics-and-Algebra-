import React, { useEffect, useRef, useState } from "react";
import Plotly from "plotly.js-dist-min";
import { invoke } from "@tauri-apps/api/core";
import { save } from "@tauri-apps/plugin-dialog";
import { Download, ExternalLink, LineChart, Maximize2 } from "lucide-react";
import { PlotData } from "../types";
import { plotToPlotly } from "../plotSpec";
import { saveUndockedPayload, UndockedPlotPayload } from "./UndockedPlotViewer";
import { PythonVizRenderResult, PyVizCanvas } from "./PyVizCanvas";
import { ResizableChartFrame } from "./ResizableChartFrame";
import { CopyFigureButton, copyImageDataUrlToClipboard } from "./FigurePropertyEditor";

interface PlotCardProps {
  plot: PlotData;
  dark: boolean;
  index: number;
  engine: "plotly" | "matplotlib";
  mplTheme: string;
  pyLib: string;
  pyAvailable: boolean;
}

const PlotCard: React.FC<PlotCardProps> = ({ plot, dark, index, engine, mplTheme, pyLib, pyAvailable }) => {
  const ref = useRef<HTMLDivElement>(null);
  const [error, setError] = useState<string | null>(null);
  const [pyResult, setPyResult] = useState<PythonVizRenderResult | null>(null);
  const [loadingMpl, setLoadingMpl] = useState(false);

  const mplPayload = {
    title: plot.title || `Model Plot #${index + 1}`,
    xlabel: plot.xlabel || "",
    ylabel: plot.ylabel || "",
    kind: plot.kind || "line",
    x: plot.x.map(String),
    series: plot.series.map((s) => ({ name: s.name, values: s.values.map((v) => v ?? 0) })),
    theme: mplTheme,
    dpi: 200,
    library: pyLib,
  };

  useEffect(() => {
    if (engine !== "plotly" || !ref.current) return;
    try {
      const { data, layout } = plotToPlotly(plot, dark);
      setError(null);
      Promise.resolve(Plotly.react(ref.current, data, layout, { responsive: true, displaylogo: false })).catch((e) =>
        setError(String(e?.message ?? e)),
      );
    } catch (e) {
      setError(String((e as Error)?.message ?? e));
    }
  }, [plot, dark, engine]);

  useEffect(() => {
    const el = ref.current;
    const copyFigureForWord = async () => {
    if (engine === "plotly" && ref.current) {
      const toImg = (Plotly as unknown as { toImage?: (el: HTMLElement, opts: Record<string, unknown>) => Promise<string> }).toImage;
      if (toImg) {
        const url = await toImg(ref.current, { format: "png", width: 1500, height: 900, scale: 2 });
        await copyImageDataUrlToClipboard(url);
        return;
      }
    }
    if (pyResult && (pyResult.content_type === "image/png" || pyResult.content_type === "image/svg+xml")) {
      await copyImageDataUrlToClipboard(pyResult.content);
      return;
    }
    const res = await invoke<PythonVizRenderResult>("render_matplotlib_image", {
      payload: { ...mplPayload, library: "matplotlib", dpi: 300 },
    });
    await copyImageDataUrlToClipboard(res.content);
  };

  return () => {
      if (el) Plotly.purge(el);
    };
  }, []);

  useEffect(() => {
    if (engine !== "matplotlib") return;
    setLoadingMpl(true);
    setError(null);
    invoke<PythonVizRenderResult>("render_matplotlib_image", { payload: mplPayload })
      .then(setPyResult)
      .catch((e) => setError(String(e)))
      .finally(() => setLoadingMpl(false));
  }, [plot, engine, mplTheme, pyLib]);

  const saveImg = async (format: "png" | "svg" | "pdf") => {
    const slug = (plot.title || `firma_plot_${index + 1}`).replace(/[^\w.-]+/g, "_");
    if (format === "pdf" || engine === "matplotlib") {
      const outPath = await save({
        defaultPath: `${slug}.${format}`,
        filters: [{ name: format.toUpperCase(), extensions: [format] }],
      });
      if (!outPath) return;
      try {
        await invoke("export_matplotlib_file", {
          payload: { ...mplPayload, dpi: 300 },
          outputPath: outPath,
        });
      } catch (e) {
        alert(`Export failed: ${e}`);
      }
      return;
    }
    if (ref.current) {
      Plotly.downloadImage(ref.current, {
        format,
        width: 1400,
        height: 800,
        filename: slug,
      });
    }
  };

  const saveCsv = () => {
    const esc = (v: unknown) => {
      const s = v === null || v === undefined ? "" : String(v);
      return /[",\r\n]/.test(s) ? `"${s.replace(/"/g, '""')}"` : s;
    };
    const xLabel = plot.xlabel?.trim() || "x";
    const header = [xLabel, ...plot.series.map((s) => s.name)].map(esc).join(",");
    const nRows = Math.max(plot.x.length, ...plot.series.map((s) => s.values.length), 0);
    const rows = [header];
    for (let i = 0; i < nRows; i++) {
      const xVal = plot.x[i] !== undefined && plot.x[i] !== "" ? plot.x[i] : String(i + 1);
      const cols = [xVal, ...plot.series.map((s) => s.values[i] ?? "")];
      rows.push(cols.map(esc).join(","));
    }
    const blob = new Blob([rows.join("\r\n") + "\r\n"], { type: "text/csv;charset=utf-8;" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    const slug = (plot.title || `firma_plot_${index + 1}`).replace(/[^\w.-]+/g, "_");
    a.href = url;
    a.download = `${String(index + 1).padStart(2, "0")}_${slug}.csv`;
    document.body.appendChild(a);
    a.click();
    document.body.removeChild(a);
    setTimeout(() => URL.revokeObjectURL(url), 1000);
  };

  const undockToWindow = async () => {
    const plotId = `mplot_${Date.now()}_${index}`;
    const { data, layout } = plotToPlotly(plot, dark);
    const undockPayload: UndockedPlotPayload = {
      ...mplPayload,
      plotlyTraces: data,
      plotlyLayout: layout,
      dark,
      preferredEngine: engine,
      theme: mplTheme,
      library: pyLib,
    };
    try {
      saveUndockedPayload(plotId, undockPayload);
      await invoke("open_undocked_plot_window", { plotId, title: mplPayload.title });
    } catch (e) {
      alert(`Could not open undocked window: ${e}`);
    }
  };

  const openNativeMatplotlib = async () => {
    try {
      await invoke("open_matplotlib_window", { payload: mplPayload });
    } catch (e) {
      alert(String(e));
    }
  };

  const copyFigureForWord = async () => {
    if (engine === "plotly" && ref.current) {
      const toImg = (Plotly as unknown as { toImage?: (el: HTMLElement, opts: Record<string, unknown>) => Promise<string> }).toImage;
      if (toImg) {
        const url = await toImg(ref.current, { format: "png", width: 1500, height: 900, scale: 2 });
        await copyImageDataUrlToClipboard(url);
        return;
      }
    }
    if (pyResult && (pyResult.content_type === "image/png" || pyResult.content_type === "image/svg+xml")) {
      await copyImageDataUrlToClipboard(pyResult.content);
      return;
    }
    const res = await invoke<PythonVizRenderResult>("render_matplotlib_image", {
      payload: { ...mplPayload, library: "matplotlib", dpi: 300 },
    });
    await copyImageDataUrlToClipboard(res.content);
  };

  return (
    <div className={`rounded-xl border overflow-hidden flex flex-col transition-shadow ${dark ? "border-slate-800 bg-slate-900/90" : "border-slate-200/90 bg-white shadow-sm hover:shadow-md"}`}>
      <div className={`flex flex-wrap items-center justify-between gap-1.5 px-3 py-2 text-[11px] border-b ${dark ? "border-slate-800 bg-slate-950/50 text-slate-300" : "border-slate-100 bg-slate-50/70 text-slate-600"}`}>
        <span className="font-mono font-semibold truncate">
          plot {plot.kind} #{index + 1}{plot.complete ? "" : " · waiting for solve"}
        </span>
        <span className="flex items-center gap-1 flex-wrap">
          <button
            onClick={undockToWindow}
            title="Undock this chart into a separate movable window"
            className="px-2 py-0.5 rounded-md bg-brand-600 hover:bg-brand-700 text-white font-medium flex items-center gap-1 transition"
          >
            <Maximize2 className="w-3 h-3" /> Undock
          </button>
          {pyAvailable && (
            <button
              onClick={openNativeMatplotlib}
              title="Open in native interactive Python Matplotlib window (plt.show)"
              className="px-2 py-0.5 rounded-md bg-emerald-600 hover:bg-emerald-700 text-white font-medium flex items-center gap-1 transition"
            >
              <ExternalLink className="w-3 h-3" /> Matplotlib
            </button>
          )}
          <CopyFigureButton onCopy={copyFigureForWord} dark={dark} />
          {(["png", "svg"] as const).map((f) => (
            <button
              key={f}
              onClick={() => saveImg(f)}
              className={`px-1.5 py-0.5 rounded-md border flex items-center gap-1 transition ${dark ? "border-slate-700 hover:border-brand-500" : "border-slate-200 bg-white hover:border-brand-500"}`}
            >
              <Download className="w-3 h-3" /> {f.toUpperCase()}
            </button>
          ))}
          {pyAvailable && (
            <button
              onClick={() => saveImg("pdf")}
              title="Export 300 DPI Vector PDF via Python Matplotlib"
              className={`px-1.5 py-0.5 rounded-md border flex items-center gap-1 transition ${dark ? "border-slate-700 hover:border-brand-500" : "border-slate-200 bg-white hover:border-brand-500"}`}
            >
              <Download className="w-3 h-3" /> PDF
            </button>
          )}
          <button
            onClick={saveCsv}
            title="Download chart data as CSV (Python, MATLAB, Excel)"
            className={`px-1.5 py-0.5 rounded-md border flex items-center gap-1 transition ${dark ? "border-slate-700 hover:border-brand-500" : "border-slate-200 bg-white hover:border-brand-500"}`}
          >
            <Download className="w-3 h-3" /> CSV
          </button>
        </span>
      </div>
      {error && (
        <div className={`px-3 py-2 text-xs ${dark ? "text-rose-300" : "text-rose-700"}`}>This chart could not be drawn: {error}</div>
      )}
      <ResizableChartFrame dark={dark} defaultHeight={350}>
        {engine === "plotly" ? (
          <div ref={ref} className="w-full h-full" />
        ) : (
          <PyVizCanvas result={pyResult} loading={loadingMpl} error={error} title={mplPayload.title} dark={dark} />
        )}
      </ResizableChartFrame>
    </div>
  );
};

/** Charts written in the model with `plot ...;` statements. */
export const ModelPlots: React.FC<{
  plots: PlotData[];
  dark: boolean;
  engine?: "plotly" | "matplotlib";
  mplTheme?: string;
  pyLib?: string;
  pyAvailable?: boolean;
}> = ({ plots, dark, engine = "plotly", mplTheme = "publication", pyLib = "auto", pyAvailable = false }) => {
  if (plots.length === 0) {
    return (
      <div className={`h-full flex flex-col items-center justify-center gap-3 text-sm px-6 text-center ${dark ? "text-slate-400" : "text-slate-500"}`}>
        <LineChart className="w-8 h-8 text-brand-500" />
        <p>No <code className="font-mono">plot</code> statements in this model yet. Add one after the <code className="font-mono">solve</code> line, for example:</p>
        <pre className={`text-xs font-mono px-4 py-3 rounded-xl text-left ${dark ? "bg-slate-900 text-slate-200 border border-slate-800" : "bg-slate-50 text-slate-800 border border-slate-200"}`}>
{`plot bar Pg[g] { title: "Generator output", ylabel: "MW" }
plot stacked p[g, t] over t by g
plot line demand[t], sum[g in G] p[g, t] as "supply"`}
        </pre>
        <p className="text-xs">Tip: Click <strong>Undock</strong> or <strong>Matplotlib</strong> on any chart to open it in its own separate window.</p>
      </div>
    );
  }
  return (
    <div className={`grid gap-3.5 ${plots.length > 1 ? "2xl:grid-cols-2" : ""}`}>
      {plots.map((p, i) => (
        <PlotCard
          key={`${i}-${p.kind}-${p.title}`}
          plot={p}
          dark={dark}
          index={i}
          engine={engine}
          mplTheme={mplTheme}
          pyLib={pyLib}
          pyAvailable={pyAvailable}
        />
      ))}
    </div>
  );
};
