import React, { useEffect, useRef, useState } from "react";
import { Lock, Maximize, Unlock } from "lucide-react";

type AspectMode = "free" | "16:9" | "4:3";

interface Props {
  dark: boolean;
  defaultHeight?: number;
  minWidth?: number;
  minHeight?: number;
  children: React.ReactNode;
}

/**
 * Proportional, mouse-draggable chart frame:
 * Users can drag the right edge, bottom edge, or bottom-right corner handle
 * to resize the chart flexibly while keeping proportions crisp.
 */
export const ResizableChartFrame: React.FC<Props> = ({
  dark,
  defaultHeight = 380,
  minWidth = 320,
  minHeight = 240,
  children,
}) => {
  const outerRef = useRef<HTMLDivElement>(null);
  const frameRef = useRef<HTMLDivElement>(null);
  const [customW, setCustomW] = useState<number | null>(null);
  const [customH, setCustomH] = useState<number>(defaultHeight);
  const [aspect, setAspect] = useState<AspectMode>("16:9");
  const [dragMode, setDragMode] = useState<"none" | "right" | "bottom" | "corner">("none");
  const startRef = useRef({ x: 0, y: 0, w: 680, h: defaultHeight });

  useEffect(() => {
    if (dragMode === "none") return;
    const onMove = (e: MouseEvent) => {
      const dx = e.clientX - startRef.current.x;
      const dy = e.clientY - startRef.current.y;
      const maxW = outerRef.current ? Math.max(minWidth, outerRef.current.clientWidth - 8) : 1600;
      let nextW = startRef.current.w;
      let nextH = startRef.current.h;

      if (dragMode === "right" || dragMode === "corner") {
        nextW = Math.min(maxW, Math.max(minWidth, Math.round(startRef.current.w + dx)));
      }
      if (dragMode === "bottom" || dragMode === "corner") {
        nextH = Math.min(1100, Math.max(minHeight, Math.round(startRef.current.h + dy)));
      }

      // Proportional aspect-ratio lock
      if (aspect !== "free") {
        const ratio = aspect === "16:9" ? 16 / 9 : 4 / 3;
        if (dragMode === "right" || dragMode === "corner") {
          nextH = Math.min(1100, Math.max(minHeight, Math.round(nextW / ratio)));
        } else if (dragMode === "bottom") {
          nextW = Math.min(maxW, Math.max(minWidth, Math.round(nextH * ratio)));
        }
      }

      if (dragMode !== "bottom" || aspect !== "free") setCustomW(nextW);
      setCustomH(nextH);
    };

    const onUp = () => setDragMode("none");
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
    return () => {
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
    };
  }, [dragMode, aspect, minWidth, minHeight]);

  const startDrag = (mode: "right" | "bottom" | "corner") => (e: React.MouseEvent) => {
    e.preventDefault();
    const rect = frameRef.current?.getBoundingClientRect();
    startRef.current = {
      x: e.clientX,
      y: e.clientY,
      w: rect ? Math.round(rect.width) : 680,
      h: rect ? Math.round(rect.height) : customH,
    };
    setDragMode(mode);
  };

  const resetFit = () => {
    setCustomW(null);
    setCustomH(defaultHeight);
  };

  const cycleAspect = () => {
    setAspect((a) => (a === "16:9" ? "4:3" : a === "4:3" ? "free" : "16:9"));
  };

  return (
    <div ref={outerRef} className="w-full h-full overflow-auto flex flex-col items-center p-1">
      <div
        ref={frameRef}
        style={{
          width: customW ? `${customW}px` : "100%",
          height: `${customH}px`,
        }}
        className={`relative rounded-xl border overflow-hidden shrink-0 transition-shadow ${
          dragMode !== "none"
            ? "ring-2 ring-brand-500/60 select-none"
            : ""
        } ${dark ? "border-slate-800 bg-[#1e2024]" : "border-slate-200 bg-white shadow-sm"}`}
      >
        {/* Inner Chart Content */}
        <div className="w-full h-full overflow-hidden">{children}</div>

        {/* Subtle Floating Frame Controls (top-right corner on hover/drag) */}
        <div
          className={`absolute bottom-2 left-2 z-20 flex items-center gap-1 px-1.5 py-0.5 rounded-md border text-[10px] backdrop-blur-sm opacity-75 hover:opacity-100 transition ${
            dark
              ? "bg-slate-900/85 border-slate-700 text-slate-300"
              : "bg-white/90 border-slate-200 text-slate-600 shadow-sm"
          }`}
        >
          <button
            onClick={cycleAspect}
            title="Click to cycle aspect ratio lock (16:9 / 4:3 / Free)"
            className="flex items-center gap-1 px-1 hover:text-brand-600 transition"
          >
            {aspect === "free" ? <Unlock className="w-2.5 h-2.5" /> : <Lock className="w-2.5 h-2.5 text-brand-500" />}
            <span className="font-mono font-semibold">{aspect}</span>
          </button>
          <span className="opacity-40">|</span>
          <span className="font-mono opacity-80">
            {customW ? `${customW}×${customH}` : `Auto×${customH}`}
          </span>
          <button
            onClick={resetFit}
            title="Reset frame to fit container"
            className="ml-0.5 px-1 hover:text-brand-600 transition flex items-center gap-0.5"
          >
            <Maximize className="w-2.5 h-2.5" /> Fit
          </button>
        </div>

        {/* Right Edge Resize Handle */}
        <div
          onMouseDown={startDrag("right")}
          title="Drag right edge to resize width"
          className="absolute top-2 bottom-4 right-0 w-1.5 cursor-ew-resize hover:bg-brand-500/40 transition-colors z-10"
        />

        {/* Bottom Edge Resize Handle */}
        <div
          onMouseDown={startDrag("bottom")}
          title="Drag bottom edge to resize height"
          className="absolute left-2 right-4 bottom-0 h-1.5 cursor-ns-resize hover:bg-brand-500/40 transition-colors z-10"
        />

        {/* Bottom-Right Corner Proportional Resize Grip */}
        <div
          onMouseDown={startDrag("corner")}
          onDoubleClick={resetFit}
          title="Drag corner to resize chart proportionally · Double-click to fit"
          className={`absolute bottom-0 right-0 w-5 h-5 cursor-nwse-resize z-20 flex items-end justify-end p-1 rounded-tl-md transition ${
            dark ? "hover:bg-brand-500/30" : "hover:bg-brand-500/20"
          }`}
        >
          <svg width="10" height="10" viewBox="0 0 10 10" className="opacity-65">
            <path d="M2 9 L9 2 M5 9 L9 5 M8 9 L9 8" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" />
          </svg>
        </div>
      </div>
    </div>
  );
};
