import React, { useRef, useState } from "react";
import { AlertCircle, CheckCircle2, Minus, Plus, Sparkles, WrapText } from "lucide-react";
import { PreviewResult } from "../types";

interface Props {
  code: string;
  onChange: (next: string) => void;
  preview: PreviewResult | null;
  dark: boolean;
  onRunShortcut: () => void;
  /** Rewrites the editor text in the current syntax (shown when the file uses an older one). */
  onMigrate?: () => void;
}

const SYMBOLS = [
  { label: "Σ", insert: "sum[i in I] ", title: "Summation: sum[i in I] term   (filter: sum[i in I | i > 1])" },
  { label: "∀", insert: "[i in I]", title: "Constraint for every element: Label[i in I]: ...   (filter: Label[i in I | i > 1]: ...)" },
  { label: "≤", insert: " <= ", title: "Less than or equal" },
  { label: "≥", insert: " >= ", title: "Greater than or equal" },
  { label: "⪰ 0", insert: " >=_psd 0", title: "Positive Semidefinite Cone (PSD)" },
  { label: "norm2()", insert: "norm2(x, y) <= t", title: "Second-Order Cone (SOCP)" },
  { label: "trace()", insert: "trace(C * X)", title: "Matrix Trace (SDP)" },
  { label: "E[ ]", insert: "E[w in Omega] cost[w]", title: "Expected value over scenarios" },
  { label: "CVaR", insert: "CVaR(0.95)[w in Omega] loss[w]", title: "Conditional Value-at-Risk" },
  { label: "include", insert: 'include "other.frm" as Base\n', title: "Include another .frm model file (v0.2.2)" },
  { label: "follower", insert: "follower SubProblem sees x\n  vars\n    y >= 0\n  minimize\n    x * y\n  subject to\n    Cap: y <= 10 dual mu\nend", title: "Bi-Level Follower Block" },
  { label: "csv()", insert: 'csv("data/file.csv", "col")', title: "Read a CSV column (xlsx(\"file.xlsx\", \"Sheet1\", \"col\") for Excel)" },
];

function highlightFirmaLine(line: string, dark: boolean): React.ReactNode {
  const commentIdx = line.indexOf("//");
  const codePart = commentIdx >= 0 ? line.slice(0, commentIdx) : line;
  const commentPart = commentIdx >= 0 ? line.slice(commentIdx) : "";

  const tokens = codePart.split(
    /(\b(?:include|import|model|sets|params|vars|minimize|maximize|subject|to|end|problem|index|given|decide|min|max|such|that|for|in|sum|solve|with|plot|over|by|as|stage|follower|sees|dual|and|or|not|binary|integer|real|free|symmetric|start|csv|xlsx|CVaR|norm2|trace|E)\b|"(?:[^"\\]|\\.)*"|\b\d+(?:\.\d+)?(?:e[+-]?\d+)?\b|[∑∀∈≤≥⪰⪯])/g
  );

  const kwColor = dark ? "text-sky-300 font-semibold" : "text-[#1b5e7a] font-semibold";
  const typeColor = dark ? "text-violet-300 font-semibold" : "text-[#6b4596] font-semibold";
  const strColor = dark ? "text-amber-300" : "text-[#925400]";
  const numColor = dark ? "text-rose-300" : "text-[#b42334]";
  const symColor = dark ? "text-cyan-300 font-bold" : "text-[#0e6b8a] font-bold";
  const cmtColor = dark ? "text-slate-400 italic" : "text-[#78716c] italic";

  const typeWords = new Set(["binary", "integer", "real", "free", "symmetric", "start", "csv", "xlsx", "CVaR", "norm2", "trace", "E"]);
  const kwWords = new Set([
    "include", "import", "model", "sets", "params", "vars", "minimize", "maximize", "subject", "to", "end",
    "problem", "index", "given", "decide", "min", "max", "such", "that", "for", "in", "sum",
    "solve", "with", "stage", "follower", "sees", "dual", "and", "or", "not", "as", "plot", "over", "by",
  ]);
  const plotKinds = new Set(["bar", "stacked", "line", "area", "step", "scatter", "pie", "heatmap", "histogram"]);
  const afterPlot = /^\s*plot\s+(\w+)/.exec(codePart);

  return (
    <>
      {tokens.map((tok, idx) => {
        if (!tok) return null;
        if (kwWords.has(tok)) return <span key={idx} className={kwColor}>{tok}</span>;
        if (typeWords.has(tok)) return <span key={idx} className={typeColor}>{tok}</span>;
        if (afterPlot && plotKinds.has(afterPlot[1]) && tok.startsWith(` ${afterPlot[1]} `)) {
          return (
            <span key={idx}>
              {" "}
              <span className={typeColor}>{afterPlot[1]}</span>
              {tok.slice(afterPlot[1].length + 1)}
            </span>
          );
        }
        if (tok.startsWith('"')) return <span key={idx} className={strColor}>{tok}</span>;
        if (/^\d/.test(tok)) return <span key={idx} className={numColor}>{tok}</span>;
        if (/[∑∀∈≤≥⪰⪯]/.test(tok)) return <span key={idx} className={symColor}>{tok}</span>;
        return <span key={idx}>{tok}</span>;
      })}
      {commentPart && <span className={cmtColor}>{commentPart}</span>}
    </>
  );
}

export const CodeEditor: React.FC<Props> = ({ code, onChange, preview, dark, onRunShortcut, onMigrate }) => {
  const isFirma1 = !preview?.ok && !!preview?.error && preview.error.includes("firmac migrate");
  const isLegacy = isFirma1 || !!preview?.legacy_syntax;
  const taRef = useRef<HTMLTextAreaElement>(null);
  const preRef = useRef<HTMLPreElement>(null);
  const gutterRef = useRef<HTMLDivElement>(null);

  const [wordWrap, setWordWrap] = useState<boolean>(() => localStorage.getItem("firma-editor-wrap") !== "false");
  const [fontSize, setFontSize] = useState<number>(() => {
    const saved = Number(localStorage.getItem("firma-editor-fontsize"));
    return saved >= 11 && saved <= 18 ? saved : 13;
  });
  const [cursorPos, setCursorPos] = useState<{ line: number; col: number }>({ line: 1, col: 1 });

  const lines = code.split("\n");
  const lineHeightPx = Math.round(fontSize * 1.75);

  const toggleWrap = () => {
    setWordWrap((prev) => {
      const next = !prev;
      localStorage.setItem("firma-editor-wrap", String(next));
      return next;
    });
  };

  const adjustFont = (delta: number) => {
    setFontSize((prev) => {
      const next = Math.min(18, Math.max(11, prev + delta));
      localStorage.setItem("firma-editor-fontsize", String(next));
      return next;
    });
  };

  const updateCursor = (el: HTMLTextAreaElement) => {
    const pos = el.selectionStart || 0;
    const before = el.value.slice(0, pos);
    const lns = before.split("\n");
    setCursorPos({ line: lns.length, col: lns[lns.length - 1].length + 1 });
  };

  const handleScroll = () => {
    if (!taRef.current) return;
    if (preRef.current) {
      preRef.current.scrollTop = taRef.current.scrollTop;
      preRef.current.scrollLeft = taRef.current.scrollLeft;
    }
    if (gutterRef.current) {
      gutterRef.current.scrollTop = taRef.current.scrollTop;
    }
  };

  const insertAtCursor = (snippet: string) => {
    const el = taRef.current;
    if (!el) {
      onChange(code + snippet);
      return;
    }
    const start = el.selectionStart;
    const end = el.selectionEnd;
    const next = code.slice(0, start) + snippet + code.slice(end);
    onChange(next);
    requestAnimationFrame(() => {
      el.focus();
      el.selectionStart = el.selectionEnd = start + snippet.length;
      updateCursor(el);
    });
  };

  const handleKeyDown = (e: React.KeyboardEvent<HTMLTextAreaElement>) => {
    if ((e.ctrlKey || e.metaKey) && e.key === "Enter") {
      e.preventDefault();
      onRunShortcut();
      return;
    }
    if (e.key === "Tab") {
      e.preventDefault();
      insertAtCursor("  ");
    }
  };

  const wrapClass = wordWrap ? "whitespace-pre-wrap break-words" : "whitespace-pre";

  return (
    <div className="flex flex-col h-full w-full min-w-0 overflow-hidden">
      {/* Quick-Insert Mathematical Symbol Ribbon + Editor Controls */}
      <div
        className={`flex items-center justify-between gap-2 px-3 py-1.5 border-b shrink-0 min-w-0 ${
          dark ? "bg-slate-900/95 border-slate-800" : "bg-slate-50/90 border-slate-200"
        }`}
      >
        <div className="flex items-center gap-1 overflow-x-auto min-w-0 py-0.5">
          <span className="text-[10px] font-bold uppercase tracking-wider text-slate-400 mr-1 flex items-center gap-1 shrink-0">
            <Sparkles className="w-3 h-3 text-brand-500" /> Math
          </span>
          {SYMBOLS.map((s) => (
            <button
              key={s.label}
              aria-label={s.title}
              title={s.title}
              onClick={() => insertAtCursor(s.insert)}
              className={`px-2 py-0.5 text-[11px] font-mono rounded-md border transition shrink-0 ${
                dark
                  ? "bg-slate-800/80 border-slate-700 text-slate-200 hover:border-brand-500 hover:text-brand-300"
                  : "bg-white border-slate-200/90 text-slate-700 hover:bg-brand-50 hover:border-brand-400 hover:text-brand-700 shadow-[0_1px_1px_rgba(15,23,42,0.03)]"
              }`}
            >
              {s.label}
            </button>
          ))}
        </div>

        {/* Editor View Controls: Word Wrap & Font Size */}
        <div className="flex items-center gap-1 shrink-0 pl-2 border-l border-slate-200 dark:border-slate-800">
          <button
            onClick={toggleWrap}
            title={wordWrap ? "Word Wrap: ON (click to disable)" : "Word Wrap: OFF (click to enable)"}
            className={`px-2 py-0.5 text-[11px] rounded-md border flex items-center gap-1 transition ${
              wordWrap
                ? "bg-brand-600 text-white border-brand-600"
                : dark
                ? "bg-slate-800 border-slate-700 text-slate-300 hover:border-brand-500"
                : "bg-white border-slate-200 text-slate-600 hover:border-brand-400"
            }`}
          >
            <WrapText className="w-3 h-3" />
            <span className="hidden sm:inline">Wrap</span>
          </button>
          <div className={`flex items-center rounded-md border overflow-hidden ${dark ? "border-slate-700 bg-slate-800" : "border-slate-200 bg-white"}`}>
            <button
              onClick={() => adjustFont(-1)}
              title="Decrease editor font size"
              className="px-1.5 py-0.5 text-slate-500 hover:text-brand-600 transition"
            >
              <Minus className="w-3 h-3" />
            </button>
            <span className="text-[10px] font-mono px-1 text-slate-500 select-none">{fontSize}</span>
            <button
              onClick={() => adjustFont(1)}
              title="Increase editor font size"
              className="px-1.5 py-0.5 text-slate-500 hover:text-brand-600 transition"
            >
              <Plus className="w-3 h-3" />
            </button>
          </div>
        </div>
      </div>

      {/* Editor Body with Line Gutter & Strictly Contained Syntax Overlay */}
      <div
        className={`relative flex-1 flex min-w-0 min-h-0 overflow-hidden font-mono ${
          dark ? "bg-[#1e2024]" : "bg-white"
        }`}
        style={{ fontSize: `${fontSize}px`, lineHeight: `${lineHeightPx}px` }}
      >
        {/* Line Numbers Gutter */}
        <div
          ref={gutterRef}
          className={`w-12 py-3 pr-2.5 text-right select-none overflow-hidden shrink-0 border-r ${
            dark
              ? "bg-[#17191d] text-slate-500 border-slate-800/90"
              : "bg-slate-50/90 text-slate-400 border-slate-200/90"
          }`}
        >
          {lines.map((_, i) => (
            <div
              key={i}
              className={cursorPos.line === i + 1 ? (dark ? "text-brand-300 font-semibold" : "text-brand-700 font-semibold") : ""}
              style={{ height: `${lineHeightPx}px` }}
            >
              {i + 1}
            </div>
          ))}
        </div>

        {/* Strictly Contained Overlayed Syntax Pre + Transparent Textarea */}
        <div className="relative flex-1 min-w-0 min-h-0 overflow-hidden">
          <pre
            ref={preRef}
            aria-hidden="true"
            className={`pointer-events-none absolute inset-0 w-full h-full m-0 p-3 overflow-hidden font-mono ${wrapClass} ${
              dark ? "text-slate-200" : "text-slate-800"
            }`}
            style={{ fontSize: `${fontSize}px`, lineHeight: `${lineHeightPx}px`, boxSizing: "border-box" }}
          >
            {lines.map((line, i) => (
              <div key={i} style={{ minHeight: `${lineHeightPx}px` }}>
                {highlightFirmaLine(line, dark)}
              </div>
            ))}
          </pre>

          <textarea
            ref={taRef}
            id="firma-editor"
            value={code}
            onChange={(e) => {
              onChange(e.target.value);
              updateCursor(e.target);
            }}
            onClick={(e) => updateCursor(e.currentTarget)}
            onKeyUp={(e) => updateCursor(e.currentTarget)}
            onScroll={handleScroll}
            onKeyDown={handleKeyDown}
            spellCheck={false}
            autoCapitalize="off"
            autoComplete="off"
            autoCorrect="off"
            wrap={wordWrap ? "soft" : "off"}
            className={`firma-editor-textarea absolute inset-0 w-full h-full resize-none bg-transparent text-transparent p-3 font-mono focus:outline-none overflow-auto ${wrapClass}`}
            style={{ fontSize: `${fontSize}px`, lineHeight: `${lineHeightPx}px`, boxSizing: "border-box" }}
          />
        </div>
      </div>

      {/* Live Diagnostics Status Strip */}
      <div
        className={`flex items-center justify-between gap-2 px-3 py-1.5 text-xs border-t shrink-0 min-w-0 ${
          preview?.ok
            ? dark
              ? "bg-emerald-950/30 border-slate-800 text-emerald-300"
              : "bg-emerald-50/80 border-emerald-100 text-emerald-700"
            : dark
            ? "bg-rose-950/40 border-slate-800 text-rose-300"
            : "bg-rose-50/80 border-rose-100 text-rose-700"
        }`}
      >
        <div className="flex items-center gap-2 min-w-0 truncate">
          {preview?.ok ? (
            <>
              <CheckCircle2 className="w-3.5 h-3.5 shrink-0" />
              {isLegacy && onMigrate && (
                <button
                  onClick={onMigrate}
                  title="This file uses the older FIRMA 2 layout (problem P { ... }); rewrite it as model ... end"
                  className="shrink-0 px-2 py-0.5 rounded-md bg-brand-600 hover:bg-brand-700 text-white font-semibold transition-colors duration-150"
                >
                  Convert syntax
                </button>
              )}
              <span className="truncate">
                Compiled <strong>{preview.model_name}</strong> ({preview.problem_class}) —{" "}
                {preview.n_vars} vars, {preview.n_constraints} cons
                {preview.n_soc_cones > 0 ? `, ${preview.n_soc_cones} SOC` : ""}
                {preview.n_psd_cones > 0 ? `, ${preview.n_psd_cones} PSD` : ""} ({preview.compile_time_ms.toFixed(1)} ms)
              </span>
            </>
          ) : (
            <>
              <AlertCircle className="w-3.5 h-3.5 shrink-0" />
              <span className="truncate">
                {isFirma1 ? "This file uses FIRMA 1 syntax (model { set …; param …; })." : preview?.error || "Parsing FIRMA model..."}
              </span>
              {isFirma1 && onMigrate && (
                <button
                  onClick={onMigrate}
                  className="ml-1 shrink-0 px-2 py-0.5 rounded-md bg-brand-600 hover:bg-brand-700 text-white font-semibold transition-colors duration-150"
                >
                  Convert syntax
                </button>
              )}
            </>
          )}
        </div>
        <span className="text-[11px] font-mono opacity-80 shrink-0">
          Ln {cursorPos.line}, Col {cursorPos.col} · {lines.length}L
        </span>
      </div>
    </div>
  );
};
