import React from "react";
import { Check, ClipboardCopy, SlidersHorizontal, RotateCcw } from "lucide-react";

export interface FigureProperties {
  titleOverride: string;
  xlabelOverride: string;
  ylabelOverride: string;
  fontFamily: string;
  titleSize: number;
  axisSize: number;
  tickSize: number;
  gridOn: boolean;
  boxOn: boolean;
  showLegend: boolean;
  legendPos: "top" | "bottom" | "right" | "inside";
  lineWidth: number;
}

export const DEFAULT_FIGURE_PROPS: FigureProperties = {
  titleOverride: "",
  xlabelOverride: "",
  ylabelOverride: "",
  fontFamily: "Times New Roman",
  titleSize: 15,
  axisSize: 12,
  tickSize: 11,
  gridOn: true,
  boxOn: true,
  showLegend: true,
  legendPos: "bottom",
  lineWidth: 2.2,
};

export const FONT_FAMILIES = [
  "Times New Roman",
  "Arial",
  "Calibri",
  "Segoe UI",
  "Georgia",
  "DejaVu Sans",
];

/** Copy a data-URL PNG (or SVG converted via offscreen canvas) directly to the Windows clipboard for Ctrl+V into MS Word. */
export async function copyImageDataUrlToClipboard(dataUrl: string): Promise<void> {
  const img = new Image();
  img.crossOrigin = "anonymous";
  await new Promise<void>((resolve, reject) => {
    img.onload = () => resolve();
    img.onerror = () => reject(new Error("Could not decode figure image for clipboard"));
    img.src = dataUrl;
  });
  const canvas = document.createElement("canvas");
  const w = img.naturalWidth || 1400;
  const h = img.naturalHeight || 820;
  canvas.width = w;
  canvas.height = h;
  const ctx = canvas.getContext("2d");
  if (!ctx) throw new Error("Canvas context unavailable");
  ctx.fillStyle = "#ffffff";
  ctx.fillRect(0, 0, w, h);
  ctx.drawImage(img, 0, 0, w, h);
  const blob: Blob = await new Promise((resolve, reject) =>
    canvas.toBlob((b) => (b ? resolve(b) : reject(new Error("PNG blob conversion failed"))), "image/png")
  );
  if (typeof ClipboardItem === "undefined" || !navigator.clipboard?.write) {
    throw new Error("Clipboard image API unavailable in this environment");
  }
  await navigator.clipboard.write([new ClipboardItem({ "image/png": blob })]);
}

interface EditorProps {
  props: FigureProperties;
  onChange: (next: FigureProperties) => void;
  dark: boolean;
  defaultTitle?: string;
  defaultXLabel?: string;
  defaultYLabel?: string;
}

export const FigurePropertyEditor: React.FC<EditorProps> = ({
  props,
  onChange,
  dark,
  defaultTitle = "",
  defaultXLabel = "",
  defaultYLabel = "",
}) => {
  const set = <K extends keyof FigureProperties>(key: K, val: FigureProperties[K]) => {
    onChange({ ...props, [key]: val });
  };

  const inputCls = `px-2 py-1 text-[11px] rounded-md border w-full ${
    dark ? "bg-slate-950 border-slate-700 text-slate-100" : "bg-white border-slate-300 text-slate-800"
  }`;

  return (
    <div
      className={`p-3 rounded-xl border text-xs space-y-2.5 shrink-0 ${
        dark ? "bg-slate-900/90 border-slate-700/90" : "bg-slate-50/95 border-slate-200 shadow-sm"
      }`}
    >
      <div className="flex items-center justify-between gap-2">
        <span className="font-bold text-[11px] uppercase tracking-wider flex items-center gap-1.5 text-brand-600 dark:text-brand-300">
          <SlidersHorizontal className="w-3.5 h-3.5" /> Figure Properties (MATLAB-Style)
        </span>
        <button
          onClick={() => onChange({ ...DEFAULT_FIGURE_PROPS })}
          title="Reset all figure properties to publication defaults"
          className={`px-2 py-0.5 text-[10px] rounded-md border flex items-center gap-1 transition ${
            dark ? "border-slate-700 hover:border-brand-500 text-slate-300" : "border-slate-300 bg-white hover:border-brand-500 text-slate-600"
          }`}
        >
          <RotateCcw className="w-2.5 h-2.5" /> Reset
        </button>
      </div>

      {/* Row 1: Title, X-Label, Y-Label */}
      <div className="grid grid-cols-1 md:grid-cols-3 gap-2">
        <label className="space-y-0.5">
          <span className="text-[10px] text-slate-400 font-medium">Title</span>
          <input
            value={props.titleOverride}
            onChange={(e) => set("titleOverride", e.target.value)}
            placeholder={defaultTitle || "Chart Title..."}
            className={inputCls}
          />
        </label>
        <label className="space-y-0.5">
          <span className="text-[10px] text-slate-400 font-medium">X-Axis Label (Absis X)</span>
          <input
            value={props.xlabelOverride}
            onChange={(e) => set("xlabelOverride", e.target.value)}
            placeholder={defaultXLabel || "X Label..."}
            className={inputCls}
          />
        </label>
        <label className="space-y-0.5">
          <span className="text-[10px] text-slate-400 font-medium">Y-Axis Label (Ordinat Y)</span>
          <input
            value={props.ylabelOverride}
            onChange={(e) => set("ylabelOverride", e.target.value)}
            placeholder={defaultYLabel || "Y Label..."}
            className={inputCls}
          />
        </label>
      </div>

      {/* Row 2: Font Family, Title Size, Axis Size, Tick Size, Line Width */}
      <div className="grid grid-cols-2 md:grid-cols-5 gap-2">
        <label className="space-y-0.5">
          <span className="text-[10px] text-slate-400 font-medium">Font Type</span>
          <select
            value={props.fontFamily}
            onChange={(e) => set("fontFamily", e.target.value)}
            className={inputCls}
          >
            {FONT_FAMILIES.map((f) => (
              <option key={f} value={f}>{f}</option>
            ))}
          </select>
        </label>
        <label className="space-y-0.5">
          <span className="text-[10px] text-slate-400 font-medium">Title Size ({props.titleSize} pt)</span>
          <input
            type="number"
            min={10}
            max={26}
            value={props.titleSize}
            onChange={(e) => set("titleSize", Number(e.target.value) || 14)}
            className={inputCls}
          />
        </label>
        <label className="space-y-0.5">
          <span className="text-[10px] text-slate-400 font-medium">Axis X/Y Size ({props.axisSize} pt)</span>
          <input
            type="number"
            min={8}
            max={22}
            value={props.axisSize}
            onChange={(e) => set("axisSize", Number(e.target.value) || 12)}
            className={inputCls}
          />
        </label>
        <label className="space-y-0.5">
          <span className="text-[10px] text-slate-400 font-medium">Tick Size ({props.tickSize} pt)</span>
          <input
            type="number"
            min={8}
            max={18}
            value={props.tickSize}
            onChange={(e) => set("tickSize", Number(e.target.value) || 10)}
            className={inputCls}
          />
        </label>
        <label className="space-y-0.5">
          <span className="text-[10px] text-slate-400 font-medium">Line Width ({props.lineWidth})</span>
          <input
            type="number"
            step={0.3}
            min={1}
            max={5}
            value={props.lineWidth}
            onChange={(e) => set("lineWidth", Number(e.target.value) || 2.2)}
            className={inputCls}
          />
        </label>
      </div>

      {/* Row 3: Grid, Box, Legend & Legend Position */}
      <div className="flex flex-wrap items-center gap-3 pt-0.5 text-[11px]">
        <label className="flex items-center gap-1.5 cursor-pointer select-none">
          <input
            type="checkbox"
            checked={props.gridOn}
            onChange={(e) => set("gridOn", e.target.checked)}
            className="accent-brand-600"
          />
          <span className="font-medium">Grid On</span>
        </label>
        <label className="flex items-center gap-1.5 cursor-pointer select-none">
          <input
            type="checkbox"
            checked={props.boxOn}
            onChange={(e) => set("boxOn", e.target.checked)}
            className="accent-brand-600"
          />
          <span className="font-medium">Box Border On</span>
        </label>
        <label className="flex items-center gap-1.5 cursor-pointer select-none">
          <input
            type="checkbox"
            checked={props.showLegend}
            onChange={(e) => set("showLegend", e.target.checked)}
            className="accent-brand-600"
          />
          <span className="font-medium">Show Legend</span>
        </label>
        {props.showLegend && (
          <div className="flex items-center gap-1.5">
            <span className="text-[10px] text-slate-400">Legend Pos:</span>
            <select
              value={props.legendPos}
              onChange={(e) => set("legendPos", e.target.value as FigureProperties["legendPos"])}
              className={`px-2 py-0.5 text-[11px] rounded-md border ${
                dark ? "bg-slate-950 border-slate-700 text-slate-200" : "bg-white border-slate-300 text-slate-700"
              }`}
            >
              <option value="bottom">Bottom</option>
              <option value="top">Top</option>
              <option value="right">Right</option>
              <option value="inside">Inside (Best)</option>
            </select>
          </div>
        )}
      </div>
    </div>
  );
};

export const CopyFigureButton: React.FC<{
  onCopy: () => Promise<void>;
  dark: boolean;
}> = ({ onCopy, dark }) => {
  const [copied, setCopied] = React.useState(false);
  const handle = async () => {
    try {
      await onCopy();
      setCopied(true);
      setTimeout(() => setCopied(false), 2000);
    } catch (e) {
      alert(`Copy Figure gagal: ${e}`);
    }
  };
  return (
    <button
      onClick={handle}
      title="Copy high-DPI figure image to clipboard (Ctrl+V directly into MS Word / PowerPoint)"
      className={`px-2.5 py-1 text-[11px] font-semibold rounded-md border flex items-center gap-1 transition ${
        copied
          ? "bg-emerald-600 border-emerald-600 text-white"
          : dark
          ? "border-brand-500/60 bg-brand-950/50 text-brand-200 hover:bg-brand-600 hover:text-white"
          : "border-brand-300 bg-brand-50 text-brand-700 hover:bg-brand-600 hover:text-white"
      }`}
    >
      {copied ? <Check className="w-3 h-3" /> : <ClipboardCopy className="w-3 h-3" />}
      {copied ? "Copied! (Ctrl+V Word)" : "Copy Figure"}
    </button>
  );
};
