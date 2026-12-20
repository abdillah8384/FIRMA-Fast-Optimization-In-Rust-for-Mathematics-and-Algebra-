import React from "react";
import { RefreshCw, Sparkles } from "lucide-react";

export interface PythonVizLibInfo {
  id: string;
  name: string;
  installed: boolean;
  version: string;
  best_for: string;
}

export interface PythonVizStatus {
  available: boolean;
  python_cmd: string;
  python_version: string;
  matplotlib_version: string;
  libraries: PythonVizLibInfo[];
  message: string;
}

export interface PythonVizRenderResult {
  library_used: string;
  reason: string;
  content_type: "image/png" | "image/svg+xml" | "text/html" | string;
  content: string;
}

export const PYTHON_LIB_OPTIONS = [
  { id: "auto", label: "✦ Auto (Smart Engine)" },
  { id: "rust_svg", label: "Rust Native SVG (<1 ms)" },
  { id: "matplotlib", label: "Python · Matplotlib (300 DPI)" },
  { id: "seaborn", label: "Python · Seaborn (Statistical)" },
  { id: "plotly", label: "Python · Plotly (Interactive)" },
  { id: "bokeh", label: "Python · Bokeh (Time-Series)" },
  { id: "pygal", label: "Python · Pygal (Vector SVG)" },
  { id: "r_ggplot2", label: "R Language · ggplot2" },
];

export const PyVizCanvas: React.FC<{
  result: PythonVizRenderResult | null;
  loading: boolean;
  error: string | null;
  title: string;
  dark: boolean;
}> = ({ result, loading, error, title, dark }) => {
  if (loading) {
    return (
      <div className="w-full h-full flex items-center justify-center gap-2 text-xs text-slate-400">
        <RefreshCw className="w-4 h-4 animate-spin text-brand-500" />
        Rendering with Python visualization engine...
      </div>
    );
  }
  if (error) {
    return <div className="w-full h-full flex items-center justify-center text-xs text-rose-500 p-4 text-center">{error}</div>;
  }
  if (!result) {
    return <div className="w-full h-full flex items-center justify-center text-xs text-slate-400">Run Solve (F5) to render Python chart</div>;
  }

  return (
    <div className="w-full h-full flex flex-col overflow-hidden">
      <div
        className={`flex items-center justify-between px-3 py-1 text-[11px] border-b shrink-0 ${
          dark ? "bg-slate-900/80 border-slate-800 text-slate-300" : "bg-slate-50 border-slate-200/80 text-slate-600"
        }`}
      >
        <span className="flex items-center gap-1.5 font-medium truncate">
          <Sparkles className="w-3 h-3 text-emerald-500 shrink-0" />
          <span className="uppercase font-bold text-emerald-600 dark:text-emerald-400">{result.library_used}</span>
          <span className="opacity-75 truncate">— {result.reason}</span>
        </span>
        <span className="font-mono text-[10px] opacity-60 shrink-0">{result.content_type}</span>
      </div>
      <div className="flex-1 min-h-0 w-full flex items-center justify-center overflow-hidden">
        {result.content_type === "text/html" ? (
          <iframe
            title={title}
            srcDoc={result.content}
            className="w-full h-full border-0 bg-white"
            sandbox="allow-scripts allow-same-origin"
          />
        ) : (
          <img
            src={result.content}
            alt={title}
            className="max-w-full max-h-full object-contain p-2"
          />
        )}
      </div>
    </div>
  );
};
