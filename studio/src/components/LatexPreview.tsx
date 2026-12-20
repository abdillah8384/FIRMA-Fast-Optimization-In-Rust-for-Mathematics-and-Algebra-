import React, { useMemo, useState } from "react";
import katex from "katex";
import { Check, Copy, FileCode2, Layers, Sparkles } from "lucide-react";
import { PreviewResult } from "../types";

interface Props {
  preview: PreviewResult | null;
  dark: boolean;
}

export const LatexPreview: React.FC<Props> = ({ preview, dark }) => {
  const [copied, setCopied] = useState(false);
  const [showRaw, setShowRaw] = useState(false);

  const renderedHtml = useMemo(() => {
    if (!preview?.latex) return "";
    try {
      return katex.renderToString(preview.latex, {
        displayMode: true,
        throwOnError: false,
        strict: false,
      });
    } catch {
      return "";
    }
  }, [preview?.latex]);

  const handleCopy = () => {
    if (!preview?.latex) return;
    navigator.clipboard.writeText(preview.latex);
    setCopied(true);
    setTimeout(() => setCopied(false), 1800);
  };

  return (
    <div className="h-full flex flex-col p-4 gap-4 overflow-y-auto">
      <div className="flex items-center justify-between">
        <div>
          <h3 className="text-sm font-semibold flex items-center gap-2">
            <Sparkles className="w-4 h-4 text-brand-400" />
            Live Mathematical Formulation (KaTeX)
          </h3>
          <p className="text-xs text-slate-400 mt-0.5">
            Publication-grade LaTeX synchronized in real time from your FIRMA AST.
          </p>
        </div>
        <div className="flex items-center gap-2">
          <button
            onClick={() => setShowRaw((v) => !v)}
            className={`px-2.5 py-1 text-xs rounded-md border flex items-center gap-1.5 transition ${
              dark
                ? "border-slate-700 bg-slate-800/80 hover:border-brand-500 text-slate-200"
                : "border-slate-300 bg-white hover:border-brand-600 text-slate-700"
            }`}
          >
            <FileCode2 className="w-3.5 h-3.5" />
            {showRaw ? "Rendered Math" : "Raw LaTeX"}
          </button>
          <button
            onClick={handleCopy}
            className="px-2.5 py-1 text-xs rounded-md bg-brand-600 hover:bg-brand-500 text-white font-medium flex items-center gap-1.5 transition"
          >
            {copied ? <Check className="w-3.5 h-3.5" /> : <Copy className="w-3.5 h-3.5" />}
            {copied ? "Copied!" : "Copy LaTeX"}
          </button>
        </div>
      </div>

      {/* Model Classification Tags & Reformulation Audit */}
      {preview && (
        <div className="flex flex-wrap items-center gap-2">
          {preview.problem_class && (
            <span className="px-2.5 py-0.5 text-xs font-semibold rounded-full bg-brand-500/15 text-brand-400 border border-brand-500/30">
              Class: {preview.problem_class}
            </span>
          )}
          {preview.model_tags.map((tag) => (
            <span
              key={tag}
              className="px-2.5 py-0.5 text-xs font-medium rounded-full bg-brand-500/15 text-brand-300 border border-brand-500/30"
            >
              {tag}
            </span>
          ))}
          <span className="px-2.5 py-0.5 text-xs rounded-full bg-slate-800 text-slate-300 border border-slate-700">
            {preview.n_vars} Vars · {preview.n_constraints} Constraints
          </span>
        </div>
      )}

      {/* Rendered Equation Card */}
      <div
        className={`rounded-xl border p-6 overflow-x-auto ${
          dark
            ? "bg-slate-900/70 border-slate-800 text-slate-100"
            : "bg-white border-slate-200 text-slate-900 shadow-sm"
        }`}
      >
        {showRaw ? (
          <pre className="font-mono text-xs whitespace-pre-wrap leading-relaxed text-brand-300">
            {preview?.latex || "% No valid FIRMA model yet"}
          </pre>
        ) : renderedHtml ? (
          <div className="text-base" dangerouslySetInnerHTML={{ __html: renderedHtml }} />
        ) : (
          <div className="text-sm text-slate-400 italic">
            Fix syntax errors in the editor to render the live LaTeX formulation.
          </div>
        )}
      </div>

      {/* Automatic Reformulator Audit Log */}
      {preview && preview.reformulation_notes.length > 0 && (
        <div
          className={`rounded-xl border p-4 ${
            dark
              ? "bg-brand-950/20 border-brand-500/30"
              : "bg-brand-50 border-brand-200"
          }`}
        >
          <div className="text-xs font-semibold uppercase tracking-wider text-brand-400 flex items-center gap-1.5 mb-2">
            <Layers className="w-3.5 h-3.5" />
            FIRMA-IR Automatic Symbolic Reformulations
          </div>
          <ul className="space-y-1.5 text-xs">
            {preview.reformulation_notes.map((note, idx) => (
              <li key={idx} className="flex items-start gap-2">
                <span className="text-brand-400 mt-0.5">▸</span>
                <span>{note}</span>
              </li>
            ))}
          </ul>
        </div>
      )}
    </div>
  );
};
