import React, { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
const firmaLogo = new URL("./assets/firma_logo.png", import.meta.url).href;
import {
  Activity,
  BarChart3,
  BookOpen,
  Clipboard,
  Copy,
  Cpu,
  Download,
  DownloadCloud,
  FileSpreadsheet,
  FolderOpen,
  Info,
  LogOut,
  Moon,
  PanelLeft,
  PanelRight,
  Columns2,
  Play,
  Plus,
  RotateCcw,
  Save,
  Scissors,
  Sigma,
  Sparkles,
  Sun,
  Terminal,
  X,
} from "lucide-react";
import { FIRMA_SAMPLES } from "./samples";
import {
  BridgeConfig,
  DataBinding,
  PreviewResult,
  SolveResponse,
  SolverInfo,
  TabularDataset,
} from "./types";
import { CodeEditor } from "./components/CodeEditor";
import { LatexPreview } from "./components/LatexPreview";
import { DataStudio } from "./components/DataStudio";
import { ChartsStudio } from "./components/ChartsStudio";
import { SolverHub } from "./components/SolverHub";
import { SolutionPanel } from "./components/SolutionPanel";
import { BridgeModal } from "./components/BridgeModal";
import { AboutModal } from "./components/AboutModal";
import { UpdateModal, UpdateInfo } from "./components/UpdateModal";
import { AgentPipelinePanel } from "./components/AgentPipelinePanel";
import { AiChatPanel } from "./components/AiChatPanel";
import { UndockedPlotViewer } from "./components/UndockedPlotViewer";

type RightTab = "charts" | "latex" | "data" | "solution" | "agent" | "solvers" | "ai";

/** One open file (editor tab). */
interface EditorDoc {
  id: string;
  /** tab label */
  name: string;
  /** file on disk; null for an untitled file or a built-in sample */
  path: string | null;
  code: string;
  /** text as last opened or saved: the tab shows unsaved changes when `code` differs */
  savedCode: string;
  /** set for a tab opened from the example picker (built-in sample, tutorial or MATPOWER case) */
  sampleKey?: string;
  /** last solve of this tab */
  result?: SolveResponse | null;
}

let docCounter = 0;
const newDocId = () => `doc-${Date.now().toString(36)}-${++docCounter}`;
const baseName = (p: string) => p.split(/[\\/]/).pop() || p;
const isDirty = (d: EditorDoc) => d.code !== d.savedCode;
/** examples shipped with FIRMA are opened read-only: Save writes a copy (Save As) */
const isBundledExample = (d: EditorDoc) => !!d.sampleKey;
const SESSION_KEY = "firma-open-tabs";
const MAX_STORED_CODE = 400_000;

interface StoredSession {
  active: number;
  docs: { name: string; path: string | null; code?: string; savedCode?: string; sampleKey?: string }[];
}

function sampleDoc(index = 0): EditorDoc {
  const s = FIRMA_SAMPLES[index];
  return { id: newDocId(), name: `${s.id}.frm`, path: null, code: s.code, savedCode: s.code, sampleKey: s.id, result: null };
}

/** Tabs of the previous session (code of large files is re-read from disk). */
function restoreSession(): { docs: EditorDoc[]; active: string } {
  try {
    const raw = localStorage.getItem(SESSION_KEY);
    if (raw) {
      const st = JSON.parse(raw) as StoredSession;
      const docs: EditorDoc[] = st.docs
        .filter((d) => d.code !== undefined || d.path)
        .map((d) => ({
          id: newDocId(),
          name: d.name,
          path: d.path,
          code: d.code ?? "",
          savedCode: d.savedCode ?? d.code ?? "",
          sampleKey: d.sampleKey,
          result: null,
        }));
      if (docs.length > 0) return { docs, active: docs[Math.min(Math.max(st.active, 0), docs.length - 1)].id };
    }
  } catch {
    /* ignore a damaged session */
  }
  const d = sampleDoc(0);
  return { docs: [d], active: d.id };
}

// ---------- Menu Bar Components ----------
const MenuDivider = () => (
  <div className="h-px bg-slate-600/50 my-1 w-full" />
);

interface MenuItemProps {
  label: string;
  shortcut?: string;
  icon?: React.ReactNode;
  onClick: () => void;
  onClose?: () => void;
  disabled?: boolean;
}

const MenuItem: React.FC<MenuItemProps> = ({
  label,
  shortcut,
  icon,
  onClick,
  onClose,
  disabled,
}) => (
  <button
    onClick={(e) => {
      e.stopPropagation();
      onClose?.();
      if (!disabled) onClick();
    }}
    disabled={disabled}
    className={`flex w-full items-center gap-2 px-4 py-2 text-sm rounded-lg transition ${
      disabled
        ? "text-slate-500"
        : "bg-white hover:bg-brand-50 hover:text-brand-700 text-slate-800 dark:bg-slate-850 dark:hover:bg-slate-800 dark:text-slate-200 dark:hover:text-white"
    }`}
  >
    {icon && <span className="shrink-0 opacity-70">{icon}</span>}
    <span className="flex-1 truncate">{label}</span>
    {shortcut && (
      <span className="text-[10px] text-slate-500 font-mono shrink-0">{shortcut}</span>
    )}
  </button>
);

interface MenuBarButtonProps {
  label: string;
  open: boolean;
  onClick: () => void;
  onClose: () => void;
  children: React.ReactNode;
}

const MenuBarButton: React.FC<MenuBarButtonProps> = ({ label, open, onClick, onClose, children }) => {
  return (
    <div className="relative">
      <button
        onClick={(e) => {
          e.stopPropagation();
          onClick();
        }}
        onMouseDown={(e) => e.preventDefault()}
        className={`px-3 py-1.5 text-xs font-medium rounded-md transition-all ${
          open
            ? "bg-brand-50 text-brand-700 dark:bg-brand-900/30 dark:text-brand-300"
            : "bg-transparent text-slate-600 hover:bg-slate-100 hover:text-slate-900 dark:text-slate-300 dark:hover:bg-slate-800/50 dark:hover:text-white"
        }`}
      >
        {label}
      </button>
      {open && (
        <div
          className="absolute left-0 top-full mt-1 w-52 p-1 rounded-xl border shadow-xl shadow-slate-900/10 z-50 bg-white border-slate-200 text-slate-900 dark:bg-slate-850 dark:border-slate-600 dark:text-slate-100"
          onMouseLeave={onClose}
        >
          {children}
        </div>
      )}
    </div>
  );
};

export default function App() {
  const undockedPlotId = new URLSearchParams(window.location.search).get("undockedPlot");
  if (undockedPlotId) {
    return <UndockedPlotViewer plotId={undockedPlotId} />;
  }

  const [dark, setDark] = useState(() => localStorage.getItem("firma-theme") === "dark");
  const [leftPct, setLeftPct] = useState<number>(() => {
    const saved = Number(localStorage.getItem("firma-split-pct"));
    return saved >= 22 && saved <= 78 ? saved : 46;
  });
  const [draggingSplit, setDraggingSplit] = useState(false);
  const mainRef = useRef<HTMLElement>(null);

  useEffect(() => {
    if (!draggingSplit) return;
    const onMove = (e: MouseEvent) => {
      if (!mainRef.current) return;
      const rect = mainRef.current.getBoundingClientRect();
      const pct = ((e.clientX - rect.left) / Math.max(rect.width, 1)) * 100;
      const clamped = Math.min(78, Math.max(22, Math.round(pct * 10) / 10));
      setLeftPct(clamped);
    };
    const onUp = () => {
      setDraggingSplit(false);
      localStorage.setItem("firma-split-pct", String(leftPct));
    };
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
    return () => {
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
    };
  }, [draggingSplit, leftPct]);

  const applySplitPreset = (pct: number) => {
    setLeftPct(pct);
    localStorage.setItem("firma-split-pct", String(pct));
  };
  const [session0] = useState(restoreSession);
  const [docs, setDocs] = useState<EditorDoc[]>(session0.docs);
  const [activeId, setActiveId] = useState<string>(session0.active);
  const activeIdRef = useRef(activeId);
  activeIdRef.current = activeId;
  const active = docs.find((d) => d.id === activeId) ?? docs[0];
  const code = active.code;
  const currentFile = active.path;
  const selectedSampleId = active.sampleKey ?? "";
  const solveResult = active.result ?? null;
  const updateDoc = useCallback((id: string, patch: Partial<EditorDoc>) => {
    setDocs((ds) => ds.map((d) => (d.id === id ? { ...d, ...patch } : d)));
  }, []);
  const setCode = useCallback((next: string) => updateDoc(activeIdRef.current, { code: next }), [updateDoc]);

  const [solvers, setSolvers] = useState<SolverInfo[]>([]);
  const [selectedSolver, setSelectedSolver] = useState<string>("auto");
  const [bridgeConfig, setBridgeConfig] = useState<BridgeConfig>({
    enable_outer_approximation: false,
    initial_facets: 16,
    tolerance: 1e-5,
    max_iterations: 35,
  });

  const [preview, setPreview] = useState<PreviewResult | null>(null);
  const [solving, setSolving] = useState(false);

  const [dataset, setDataset] = useState<TabularDataset | null>(null);
  const [bindings, setBindings] = useState<DataBinding[]>([]);
  const [matpowerCases, setMatpowerCases] = useState<[string, string][]>([]);
  const [acMatpowerCases, setAcMatpowerCases] = useState<[string, string][]>([]);
  const [tutorialExamples, setTutorialExamples] = useState<[string, string][]>([]);
  const [acMode, setAcMode] = useState(false);

  const [rightTab, setRightTab] = useState<RightTab>("charts");
  const [showAbout, setShowAbout] = useState(false);
  const [showUpdate, setShowUpdate] = useState(false);
  const [updateInfo, setUpdateInfo] = useState<UpdateInfo | null>(null);
  const [checkingUpdate, setCheckingUpdate] = useState(false);
  const [updateError, setUpdateError] = useState<string | null>(null);

  const checkForUpdates = useCallback(async (openModal = false) => {
    if (openModal) setShowUpdate(true);
    setCheckingUpdate(true);
    setUpdateError(null);
    try {
      const res = await invoke<UpdateInfo>("check_for_update");
      setUpdateInfo(res);
    } catch (e) {
      if (openModal) setUpdateError(String(e));
    } finally {
      setCheckingUpdate(false);
    }
  }, []);

  useEffect(() => {
    void checkForUpdates(false);
  }, [checkForUpdates]);
  const [activeBridgeModal, setActiveBridgeModal] = useState<SolveResponse["bridge_warning"]>(null);
  const [fileMenuOpen, setFileMenuOpen] = useState(false);
  const [editMenuOpen, setEditMenuOpen] = useState(false);
  const [helpMenuOpen, setHelpMenuOpen] = useState(false);
  const openHelp = (what: string) => {
    invoke<string>("open_help_resource", { what }).catch((e) => alert(String(e)));
  };

  const NEW_MODEL_TEMPLATE = `// New FIRMA model (.frm)
// Save with Ctrl+S, run with F5 or Ctrl+Enter. Help > FIRMA Tutorial explains every part.

model NewModel

sets
  I = {a, b, c}

params
  cost[I] = [4, 6, 9]

vars
  x[I] >= 0

minimize TotalCost:
  sum[i in I] cost[i] * x[i]

subject to
  Demand:        sum[i in I] x[i] == 100
  Cap[i in I]:   x[i] <= 60

end

// FIRMA picks the solver from the problem class (LP, MILP, QP, SOCP, NLP, ...);
// write \`solve NewModel with HiGHS\` to choose one yourself.
solve NewModel

plot bar x[i] { title: "Solution" }
`;

  /** Opens a tab, or shows it if it is already open. An untouched example tab is reused. */
  const openDoc = useCallback(
    (d: { name: string; path: string | null; code: string; sampleKey?: string }) => {
      const existing = docs.find(
        (x) => (d.path && x.path === d.path) || (!d.path && d.sampleKey && x.sampleKey === d.sampleKey && !x.path)
      );
      if (existing) {
        setActiveId(existing.id);
        return;
      }
      const nd: EditorDoc = { id: newDocId(), ...d, savedCode: d.code, result: null };
      const cur = docs.find((x) => x.id === activeIdRef.current);
      if (cur && cur.sampleKey && !isDirty(cur) && d.sampleKey) {
        setDocs(docs.map((x) => (x.id === cur.id ? nd : x))); // browsing examples: replace, like a preview tab
      } else {
        setDocs([...docs, nd]);
      }
      setActiveId(nd.id);
    },
    [docs]
  );

  const handleNewFile = useCallback(() => {
    let n = 1;
    while (docs.some((d) => d.name === `Untitled-${n}.frm`)) n++;
    const nd: EditorDoc = {
      id: newDocId(),
      name: `Untitled-${n}.frm`,
      path: null,
      code: NEW_MODEL_TEMPLATE,
      savedCode: NEW_MODEL_TEMPLATE,
      result: null,
    };
    setDocs([...docs, nd]);
    setActiveId(nd.id);
    setSelectedSolver("auto");
    setFileMenuOpen(false);
    requestAnimationFrame(() => document.getElementById("firma-editor")?.focus());
  }, [docs, NEW_MODEL_TEMPLATE]);

  /** Saves a tab; asks for a file name when it has none (or `saveAs`). Returns false if cancelled. */
  const saveDoc = useCallback(
    async (doc: EditorDoc, saveAs = false): Promise<boolean> => {
      let target: string | null = saveAs || isBundledExample(doc) ? null : doc.path;
      if (!target) {
        const suggested = doc.path ? baseName(doc.path) : doc.name.endsWith(".frm") ? doc.name : `${doc.name}.frm`;
        const picked = await save({ defaultPath: suggested, filters: [{ name: "FIRMA Model", extensions: ["frm"] }] });
        if (typeof picked !== "string") return false;
        target = picked;
      }
      try {
        await invoke("write_text_file", { path: target, content: doc.code });
      } catch (e) {
        alert(`Could not save ${target}: ${e}`);
        return false;
      }
      updateDoc(doc.id, { path: target, name: baseName(target), savedCode: doc.code, sampleKey: undefined });
      return true;
    },
    [updateDoc]
  );

  const handleSaveFile = useCallback(() => {
    saveDoc(active);
  }, [saveDoc, active]);

  const handleSaveAsFile = useCallback(() => {
    saveDoc(active, true);
    setFileMenuOpen(false);
  }, [saveDoc, active]);

  /** Closes a tab, offering to save unsaved changes first. */
  const closeDoc = useCallback(
    async (id: string) => {
      const doc = docs.find((d) => d.id === id);
      if (!doc) return;
      if (isDirty(doc)) {
        if (window.confirm(`Save the changes to ${doc.name} before closing?\n\nOK = Save    Cancel = more choices`)) {
          if (!(await saveDoc(doc))) return;
        } else if (!window.confirm(`Close ${doc.name} and discard the changes?`)) {
          return;
        }
      }
      setDocs((ds) => ds.filter((d) => d.id !== id));
      const i = docs.findIndex((d) => d.id === id);
      const rest = docs.filter((d) => d.id !== id);
      if (rest.length === 0) {
        const fresh = sampleDoc(0);
        setDocs([fresh]);
        setActiveId(fresh.id);
      } else if (activeIdRef.current === id) {
        setActiveId(rest[Math.min(i, rest.length - 1)].id);
      }
    },
    [docs, saveDoc]
  );

  const handleCloseFile = useCallback(() => {
    closeDoc(activeIdRef.current);
    setFileMenuOpen(false);
  }, [closeDoc]);

  const cycleTab = useCallback(
    (step: number) => {
      const i = docs.findIndex((d) => d.id === activeIdRef.current);
      setActiveId(docs[(i + step + docs.length) % docs.length].id);
    },
    [docs]
  );

  /** Edit menu: acts on the editor (the browser's own undo stack of the text area). */
  const editCommand = async (cmd: "undo" | "redo" | "cut" | "copy" | "paste" | "selectAll") => {
    const el = document.getElementById("firma-editor") as HTMLTextAreaElement | null;
    if (!el) return;
    el.focus();
    if (cmd === "paste") {
      try {
        const text = await navigator.clipboard.readText();
        const { selectionStart: a0, selectionEnd: b0 } = el;
        setCode(el.value.slice(0, a0) + text + el.value.slice(b0));
        requestAnimationFrame(() => {
          el.selectionStart = el.selectionEnd = a0 + text.length;
        });
      } catch {
        alert("Paste with Ctrl+V (the clipboard is not readable from the menu here).");
      }
      return;
    }
    document.execCommand(cmd);
  };

  // remember the open tabs (unsaved text included) for the next start
  useEffect(() => {
    const t = setTimeout(() => {
      const st: StoredSession = {
        active: Math.max(0, docs.findIndex((d) => d.id === activeId)),
        docs: docs.map((d) => {
          const small = d.code.length <= MAX_STORED_CODE;
          const keep = small && (!d.path || isDirty(d) || d.sampleKey);
          return {
            name: d.name,
            path: d.path,
            sampleKey: d.sampleKey,
            code: keep ? d.code : undefined,
            savedCode: keep ? d.savedCode : undefined,
          };
        }),
      };
      try {
        localStorage.setItem(SESSION_KEY, JSON.stringify(st));
      } catch {
        /* storage full: the tabs are not restored */
      }
    }, 400);
    return () => clearTimeout(t);
  }, [docs, activeId]);

  // tabs restored without their text (large files) are read from disk again
  useEffect(() => {
    for (const d of session0.docs) {
      if (d.code === "" && d.path) {
        invoke<string>("read_text_file", { path: d.path })
          .then((text) => updateDoc(d.id, { code: text, savedCode: text }))
          .catch(() => updateDoc(d.id, { code: `// Could not reopen ${d.path}\n`, savedCode: "" }));
      }
    }
  }, [session0, updateDoc]);

  useEffect(() => {
    document.documentElement.classList.toggle("dark", dark);
    localStorage.setItem("firma-theme", dark ? "dark" : "light");
  }, [dark]);

  const refreshSolvers = useCallback(() => {
    invoke<SolverInfo[]>("list_solvers")
      .then((list) => setSolvers(list))
      .catch(() => {});
  }, []);

  useEffect(() => {
    refreshSolvers();
    invoke<[string, string][]>("list_matpower_cases")
      .then(setMatpowerCases)
      .catch(() => {});
    invoke<[string, string][]>("list_ac_matpower_cases")
      .then(setAcMatpowerCases)
      .catch(() => {});
    invoke<[string, string][]>("list_tutorial_examples")
      .then(setTutorialExamples)
      .catch(() => {});
  }, [refreshSolvers]);

  const handleLoadSample = (id: string) => {
    const idx = FIRMA_SAMPLES.findIndex((s) => s.id === id);
    if (idx < 0) return;
    const sample = FIRMA_SAMPLES[idx];
    openDoc({ name: `${sample.id}.frm`, path: null, code: sample.code, sampleKey: sample.id });
    setSelectedSolver(sample.defaultSolver);
  };

  const handleOpenFile = useCallback(async () => {
    const selected = await open({
      multiple: false,
      filters: [{ name: "FIRMA Model", extensions: ["frm", "firma", "txt"] }],
    });
    if (typeof selected === "string") {
      try {
        const text = await invoke<string>("read_text_file", { path: selected });
        openDoc({ name: baseName(selected), path: selected, code: text });
      } catch (e) {
        alert(`Could not open ${selected}: ${e}`);
      }
    }
  }, [openDoc]);

  // Keyboard shortcuts (as in VS Code)
  const runSolveRef = useRef<() => void>(() => {});
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "F1") {
        e.preventDefault();
        invoke<string>("open_help_resource", { what: "tutorial-pdf" }).catch((err) => alert(String(err)));
        return;
      }
      if (e.key === "F5") {
        e.preventDefault();
        runSolveRef.current();
        return;
      }
      if (!(e.ctrlKey || e.metaKey)) return;
      const k = e.key.toLowerCase();
      if (k === "n") {
        e.preventDefault();
        handleNewFile();
      } else if (k === "o") {
        e.preventDefault();
        handleOpenFile();
      } else if (k === "s") {
        e.preventDefault();
        if (e.shiftKey || e.altKey) handleSaveAsFile();
        else handleSaveFile();
      } else if (k === "w" || k === "f4") {
        e.preventDefault();
        handleCloseFile();
      } else if (e.key === "Tab" || e.key === "PageDown" || e.key === "PageUp") {
        e.preventDefault();
        cycleTab(e.shiftKey || e.key === "PageUp" ? -1 : 1);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [handleNewFile, handleOpenFile, handleSaveFile, handleSaveAsFile, handleCloseFile, cycleTab]);

  // Debounced live parse & LaTeX / Sparsity preview
  useEffect(() => {
    const timer = setTimeout(() => {
      const baseDir = currentFile
        ? currentFile.replace(/[\\/][^\\/]+$/, "")
        : null;
      invoke<PreviewResult>("parse_and_preview", {
        source: code,
        baseDir,
        bindings,
      })
        .then((result) => {
          setPreview(result);
          // Auto-select the solver requested in the .frm code (e.g. "solve Model with Ipopt")
          if (result.ok && result.requested_solver) {
            const requested = result.requested_solver;
            const solverExists = requested === "auto" || solvers.some((s) => s.id === requested);
            if (solverExists && selectedSolver !== requested) {
              setSelectedSolver(requested);
            }
          }
        })
        .catch(() => {});
    }, 180);
    return () => clearTimeout(timer);
  }, [code, currentFile, bindings, solvers, selectedSolver]);

  const runSolve = useCallback(
    async (solverOverride?: string, bridgeOverride?: BridgeConfig) => {
      const solverId = solverOverride || selectedSolver;
      const cfg = bridgeOverride || bridgeConfig;
      const docId = activeIdRef.current;
      setSolving(true);
      setActiveBridgeModal(null);
      try {
        const baseDir = currentFile
          ? currentFile.replace(/[\\/][^\\/]+$/, "")
          : null;
        const resp = await invoke<SolveResponse>("solve_model", {
          source: code,
          solverId,
          baseDir,
          bindings,
          bridgeConfig: cfg,
        });
        updateDoc(docId, { result: resp });
        if (resp.status === "BridgeRequired" && resp.bridge_warning) {
          setActiveBridgeModal(resp.bridge_warning);
        } else if (resp.status === "Optimal" || resp.status === "Suboptimal") {
          if (rightTab === "solvers" || rightTab === "data") {
            setRightTab("charts");
          }
        } else {
          setRightTab("solution");
        }
      } catch (e) {
        alert(`Solve error: ${e}`);
      } finally {
        setSolving(false);
      }
    },
    [code, selectedSolver, bridgeConfig, currentFile, bindings, rightTab, updateDoc]
  );
  runSolveRef.current = () => {
    if (!solving) runSolve();
  };

  const handleExportModel = async (format: "lp" | "mps") => {
    const outPath = await save({
      defaultPath: `${preview?.model_name || "model"}.${format}`,
      filters: [{ name: format.toUpperCase() + " Model", extensions: [format] }],
    });
    if (!outPath) return;
    try {
      const baseDir = currentFile
        ? currentFile.replace(/[\\/][^\\/]+$/, "")
        : null;
      await invoke("export_model_file", {
        source: code,
        format,
        outputPath: outPath,
        baseDir,
        bindings,
      });
      alert(`Exported ${format.toUpperCase()} model to ${outPath}`);
    } catch (e) {
      alert(`Export failed: ${e}`);
    }
  };

  /** Inserts a data declaration under the model's `sets` or `params` section (created if missing). */
  const insertSnippet = (snippet: string) => {
    const section = /\/\/ under sets/.test(snippet) ? "sets" : "params";
    const lines = code.split("\n");
    let at = lines.findIndex((l) => l.trim() === section);
    if (at < 0) {
      const head = lines.findIndex((l) => /^model\s+\w+/.test(l));
      if (head < 0) {
        setCode(code + "\n" + snippet);
        return;
      }
      lines.splice(head + 1, 0, "", section);
      at = head + 2;
    }
    lines.splice(at + 1, 0, snippet.replace(/\n$/, ""));
    setCode(lines.join("\n"));
  };

  return (
    <div
      className={`h-dvh w-screen flex flex-col overflow-hidden ${
        dark ? "bg-slate-950 text-slate-100" : "bg-slate-100 text-slate-900"
      }`}
    >
      {/* Classic Menu Bar (File / Edit / ...) */}
      <nav
        className={`flex items-center gap-1 px-3 py-1.5 border-b shrink-0 ${
          dark ? "bg-slate-900/90 border-slate-800" : "bg-white border-slate-100"
        }`}
      >
        <MenuBarButton
          label="File"
          onClick={() => setFileMenuOpen(true)}
          open={fileMenuOpen}
          onClose={() => setFileMenuOpen(false)}
        >
          <MenuItem
            label="New File"
            shortcut="Ctrl+N"
            icon={<Plus className="w-3 h-3" />}
            onClick={handleNewFile}
            onClose={() => setFileMenuOpen(false)}
          />
          <MenuItem
            label="Open..."
            shortcut="Ctrl+O"
            icon={<FolderOpen className="w-3 h-3" />}
            onClick={handleOpenFile}
            onClose={() => setFileMenuOpen(false)}
          />
          <MenuDivider />
          <MenuItem
            label="Save"
            shortcut="Ctrl+S"
            icon={<Save className="w-3 h-3" />}
            onClick={handleSaveFile}
            onClose={() => setFileMenuOpen(false)}
          />
          <MenuItem
            label="Save As..."
            shortcut="Ctrl+Shift+S"
            icon={<Save className="w-3 h-3" />}
            onClick={handleSaveAsFile}
            onClose={() => setFileMenuOpen(false)}
          />
          <MenuDivider />
          <MenuItem
            label="Close Tab"
            shortcut="Ctrl+W"
            icon={<X className="w-3 h-3" />}
            onClick={handleCloseFile}
            onClose={() => setFileMenuOpen(false)}
          />
          <MenuItem
            label="Convert to current syntax"
            icon={<RotateCcw className="w-3 h-3" />}
            onClick={() =>
              invoke<string>("migrate_firma_source", { code })
                .then(setCode)
                .catch((e) => alert(String(e)))
            }
            onClose={() => setFileMenuOpen(false)}
          />
          <MenuDivider />
          <MenuItem
            label="Exit"
            shortcut="Ctrl+Q"
            icon={<LogOut className="w-3 h-3" />}
            onClick={() => {
              const unsaved = docs.filter(isDirty).map((d) => d.name);
              if (unsaved.length === 0 || window.confirm(`Unsaved changes in ${unsaved.join(", ")}. Exit anyway?\n(The text is kept and reopened at the next start.)`)) {
                window.close();
              }
            }}
            onClose={() => setFileMenuOpen(false)}
          />
        </MenuBarButton>
        <MenuBarButton
          label="Edit"
          onClick={() => setEditMenuOpen(true)}
          open={editMenuOpen}
          onClose={() => setEditMenuOpen(false)}
        >
          <MenuItem
            label="Undo"
            shortcut="Ctrl+Z"
            icon={<RotateCcw className="w-3 h-3" />}
            onClick={() => editCommand("undo")}
            onClose={() => setEditMenuOpen(false)}
          />
          <MenuItem
            label="Redo"
            shortcut="Ctrl+Y"
            icon={<RotateCcw className="w-3 h-3" />}
            onClick={() => editCommand("redo")}
            onClose={() => setEditMenuOpen(false)}
          />
          <MenuDivider />
          <MenuItem
            label="Cut"
            shortcut="Ctrl+X"
            icon={<Scissors className="w-3 h-3" />}
            onClick={() => editCommand("cut")}
            onClose={() => setEditMenuOpen(false)}
          />
          <MenuItem
            label="Copy"
            shortcut="Ctrl+C"
            icon={<Copy className="w-3 h-3" />}
            onClick={() => editCommand("copy")}
            onClose={() => setEditMenuOpen(false)}
          />
          <MenuItem
            label="Paste"
            shortcut="Ctrl+V"
            icon={<Clipboard className="w-3 h-3" />}
            onClick={() => editCommand("paste")}
            onClose={() => setEditMenuOpen(false)}
          />
          <MenuItem
            label="Select All"
            shortcut="Ctrl+A"
            icon={<Clipboard className="w-3 h-3" />}
            onClick={() => editCommand("selectAll")}
            onClose={() => setEditMenuOpen(false)}
          />
        </MenuBarButton>
        <MenuBarButton
          label="Help"
          onClick={() => setHelpMenuOpen(true)}
          open={helpMenuOpen}
          onClose={() => setHelpMenuOpen(false)}
        >
          <MenuItem
            label="FIRMA Tutorial (PDF)"
            shortcut="F1"
            icon={<BookOpen className="w-3 h-3" />}
            onClick={() => openHelp("tutorial-pdf")}
            onClose={() => setHelpMenuOpen(false)}
          />
          <MenuItem
            label="FIRMA Tutorial (HTML)"
            icon={<BookOpen className="w-3 h-3" />}
            onClick={() => openHelp("tutorial-html")}
            onClose={() => setHelpMenuOpen(false)}
          />
          <MenuItem
            label="Tutorial Examples Folder"
            icon={<FolderOpen className="w-3 h-3" />}
            onClick={() => openHelp("tutorial-examples")}
            onClose={() => setHelpMenuOpen(false)}
          />
          <MenuDivider />
          <MenuItem
            label="Check for Updates…"
            icon={<DownloadCloud className="w-3 h-3" />}
            onClick={() => void checkForUpdates(true)}
            onClose={() => setHelpMenuOpen(false)}
          />
          <MenuItem
            label="About FIRMA Studio"
            icon={<Info className="w-3 h-3" />}
            onClick={() => setShowAbout(true)}
            onClose={() => setHelpMenuOpen(false)}
          />
        </MenuBarButton>
      </nav>

      {/* Top IDE Header / Command Ribbon */}
      <header
        className={`flex items-center justify-between gap-3 px-4 py-2 border-b shrink-0 ${
          dark ? "bg-slate-900/95 border-slate-800" : "bg-white border-slate-200 shadow-[0_1px_0_rgba(15,23,42,0.03),0_4px_14px_-8px_rgba(15,23,42,0.12)] relative z-10"
        }`}
      >
        {/* Brand + File Controls */}
        <div className="flex items-center gap-3 min-w-0">
          <div className="flex items-center gap-2 shrink-0">
            <img
              src={firmaLogo}
              alt="FIRMA Studio Logo"
              className="w-10 h-10 rounded-lg object-contain drop-shadow-brand-500/20"
            />
            <div className="leading-tight">
              <div className="text-sm font-extrabold tracking-tight flex items-center gap-1.5">
                <span className={dark ? "text-slate-50" : "text-slate-900"}>
                  FIRMA Studio
                </span>
                {preview?.problem_class && (
                  <span className="text-[10px] px-1.5 py-0.5 rounded-md font-mono font-bold bg-brand-50 text-brand-700 ring-1 ring-brand-200 dark:bg-brand-500/20 dark:text-brand-300 dark:ring-brand-500/30">
                    {preview.problem_class}
                  </span>
                )}
              </div>
              <div className="text-[10px] text-slate-500 dark:text-slate-400">
                Fast Optimization in Rust for Mathematics and Algebra
              </div>
            </div>
          </div>

          <div className="h-6 w-px bg-slate-200 dark:bg-slate-800/70 mx-1" />

          {/* DC / AC formulation toggle */}
          <button
            onClick={() => setAcMode((p) => !p)}
            aria-label="Toggle DC / AC power flow formulation" title="Toggle DC / AC power flow formulation"
            className={`px-2.5 py-1.5 text-xs rounded-lg border font-semibold transition ${
              acMode
                ? "bg-brand-600 text-white border-brand-600 dark:bg-brand-900/30 dark:text-brand-300 dark:border-brand-500"
                : "bg-white text-slate-700 border-slate-300 hover:border-brand-400 hover:text-brand-700 dark:bg-slate-800 dark:text-slate-300 dark:border-slate-600"
            }`}
          >
            {acMode ? "AC OPF" : "DC OPF"}
          </button>

          {/* Sample Picker (MATPOWER .frm Cases) */}
          <select
            value={selectedSampleId}
            onChange={async (e) => {
              const val = e.target.value;
              const prefix = ["mp::", "ac::", "tut::"].find((p) => val.startsWith(p));
              if (prefix) {
                // MATPOWER cases and tutorial examples: opened from their file, saved as a copy
                const path = val.slice(prefix.length);
                try {
                  const text = await invoke<string>("read_text_file", { path });
                  openDoc({ name: baseName(path), path, code: text, sampleKey: val });
                  setSelectedSolver(prefix === "ac::" ? "Ipopt" : "auto");
                } catch (err) {
                  alert(`Failed to load ${path}: ${err}`);
                }
              } else {
                handleLoadSample(val);
              }
            }}
            className={`px-2.5 py-1.5 text-xs rounded-lg border font-medium min-w-0 max-w-[205px] ${
              dark
                ? "bg-slate-950 border-slate-700 text-slate-200"
                : "bg-white border-slate-300 text-slate-800 hover:border-brand-400 shadow-sm"
            }`}
          >
            <option value="" disabled>
              Open an example…
            </option>
            <optgroup label="FIRMA Core Examples (.frm)">
              {FIRMA_SAMPLES.map((s) => (
                <option key={s.id} value={s.id}>
                  {s.title}
                </option>
              ))}
            </optgroup>
            {tutorialExamples.length > 0 && (
              <optgroup label="FIRMA Tutorial (ebook examples)">
                {tutorialExamples.map(([name, path]) => (
                  <option key={path} value={`tut::${path}`}>
                    Tutorial: {name}.frm
                  </option>
                ))}
              </optgroup>
            )}
            {acMode ? (
              acMatpowerCases.length > 0 && (
                <optgroup label={`MATPOWER 8.1 AC-OPF (${acMatpowerCases.length} cases)`}>
                  {acMatpowerCases.map(([name, path]) => (
                    <option key={path} value={`ac::${path}`}>
                      MATPOWER: {name}.frm
                    </option>
                  ))}
                </optgroup>
              )
            ) : (
              matpowerCases.length > 0 && (
                <optgroup label={`MATPOWER 8.1 DC-OPF (${matpowerCases.length} cases)`}>
                  {matpowerCases.map(([name, path]) => (
                    <option key={path} value={`mp::${path}`}>
                      MATPOWER: {name}.frm
                    </option>
                  ))}
                </optgroup>
              )
            )}
          </select>

          <button
            onClick={handleOpenFile}
            aria-label="Open .frm file" title="Open .frm file"
            className={`p-1.5 rounded-lg border transition shrink-0 ${
              dark
                ? "border-slate-700 bg-slate-800/70 hover:border-brand-500"
                : "border-slate-300 bg-white text-slate-600 hover:border-brand-400 hover:text-brand-700 hover:bg-brand-50"
            }`}
          >
            <FolderOpen className="w-4 h-4" />
          </button>
          <button
            onClick={handleSaveFile}
            aria-label="Save .frm file" title="Save .frm file"
            className={`p-1.5 rounded-lg border transition shrink-0 ${
              dark
                ? "border-slate-700 bg-slate-800/70 hover:border-brand-500"
                : "border-slate-300 bg-white text-slate-600 hover:border-brand-400 hover:text-brand-700 hover:bg-brand-50"
            }`}
          >
            <Save className="w-4 h-4" />
          </button>
        </div>

        {/* Solver Selector + Layout Presets + Run Button + Utilities */}
        <div className="flex items-center gap-1.5 shrink-0">
          {/* Quick Layout Presets */}
          <div className={`hidden lg:flex items-center rounded-lg border p-0.5 ${dark ? "bg-slate-950 border-slate-700" : "bg-slate-100 border-slate-200"}`} title="Workspace layout presets">
            <button
              onClick={() => applySplitPreset(72)}
              title="Focus Editor (72% / 28%)"
              className={`p-1 rounded-md transition ${leftPct >= 62 ? "bg-brand-600 text-white" : "text-slate-500 hover:text-slate-800 dark:hover:text-slate-200"}`}
            >
              <PanelLeft className="w-3.5 h-3.5" />
            </button>
            <button
              onClick={() => applySplitPreset(46)}
              title="Balanced Split (46% / 54%)"
              className={`p-1 rounded-md transition ${leftPct > 34 && leftPct < 62 ? "bg-brand-600 text-white" : "text-slate-500 hover:text-slate-800 dark:hover:text-slate-200"}`}
            >
              <Columns2 className="w-3.5 h-3.5" />
            </button>
            <button
              onClick={() => applySplitPreset(28)}
              title="Focus Results & Charts (28% / 72%)"
              className={`p-1 rounded-md transition ${leftPct <= 34 ? "bg-brand-600 text-white" : "text-slate-500 hover:text-slate-800 dark:hover:text-slate-200"}`}
            >
              <PanelRight className="w-3.5 h-3.5" />
            </button>
          </div>

          <div className="flex items-center gap-1.5">
            <span className="text-[11px] text-slate-500 dark:text-slate-400 font-semibold uppercase tracking-wide hidden xl:inline">Solver</span>
            <select
              value={selectedSolver}
              onChange={(e) => setSelectedSolver(e.target.value)}
              className={`px-2.5 py-1.5 text-xs rounded-lg border font-semibold ${
                dark
                  ? "bg-slate-950 border-slate-700 text-brand-300"
                  : "bg-white border-slate-300 text-brand-700 hover:border-brand-400 shadow-sm"
              }`}
            >
              <option value="auto">✦ Auto (best solver for the model)</option>
              {(() => {
                const isGpu = (s: SolverInfo) =>
                  s.kind === "GpuCloud" || ["cuopt", "cupdlp", "madnlp"].includes(s.id.toLowerCase());
                const renderOpt = (s: SolverInfo) => (
                  <option key={s.id} value={s.id}>
                    {s.available ? "● " : "○ "}
                    {s.id} [{s.supported_classes.slice(0, 3).join("/")}]
                    {isGpu(s) ? " (GPU)" : s.kind === "CommercialPlugin" ? " (DLL)" : ""}
                  </option>
                );
                const gpuSolvers = solvers.filter(isGpu);
                const coreSolvers = solvers.filter(
                  (s) => !isGpu(s) && (s.kind === "NativeRust" || s.kind === "OpenSource")
                );
                const mpSolvers = solvers.filter(
                  (s) => !isGpu(s) && s.kind === "ExternalDriver"
                );
                const commercialSolvers = solvers.filter(
                  (s) => !isGpu(s) && s.kind === "CommercialPlugin"
                );
                return (
                  <>
                    {gpuSolvers.length > 0 && (
                      <optgroup label="GPU-Accelerated Solvers">
                        {gpuSolvers.map(renderOpt)}
                      </optgroup>
                    )}
                    {coreSolvers.length > 0 && (
                      <optgroup label="Built-In & In-Process Open-Source">
                        {coreSolvers.map(renderOpt)}
                      </optgroup>
                    )}
                    {mpSolvers.length > 0 && (
                      <optgroup label="Free / Open-Source & MP Drivers">
                        {mpSolvers.map(renderOpt)}
                      </optgroup>
                    )}
                    {commercialSolvers.length > 0 && (
                      <optgroup label="Commercial Plugins (DLL)">
                        {commercialSolvers.map(renderOpt)}
                      </optgroup>
                    )}
                  </>
                );
              })()}
            </select>
          </div>

          <button
            onClick={() => runSolve()}
            disabled={solving}
            className="px-4 py-1.5 rounded-lg bg-brand-600 hover:bg-brand-700 active:bg-brand-800 text-white font-semibold text-xs flex items-center gap-1.5 shadow-glow transition-colors duration-150 disabled:opacity-60"
          >
            <Play className="w-3.5 h-3.5 fill-current" />
            {solving ? "Solving..." : "Run (F5)"}
          </button>

          <button
            onClick={() => handleExportModel("lp")}
            aria-label="Export CPLEX .LP" title="Export CPLEX .LP"
            className={`px-2 py-1.5 text-[11px] font-mono rounded-lg border flex items-center gap-1 ${
              dark
                ? "border-slate-700 bg-slate-800/70 hover:border-brand-500"
                : "border-slate-300 bg-white text-slate-600 hover:border-brand-400 hover:text-brand-700 hover:bg-brand-50"
            }`}
          >
            <Download className="w-3.5 h-3.5" /> .LP
          </button>

          <button
            onClick={() => setDark((d) => !d)}
            aria-label="Toggle Dark / Light Theme" title="Toggle Dark / Light Theme"
            className={`p-1.5 rounded-lg border ${
              dark ? "border-slate-700 bg-slate-800/70" : "border-slate-300 bg-white text-slate-600 hover:border-brand-400 hover:text-brand-700 hover:bg-brand-50"
            }`}
          >
            {dark ? <Sun className="w-4 h-4 text-amber-400" /> : <Moon className="w-4 h-4" />}
          </button>

          <button
            onClick={() => void checkForUpdates(true)}
            aria-label="Check for Updates"
            title={
              updateInfo?.update_available
                ? `Update available: ${updateInfo.latest_version}`
                : "Check for Updates (abdillah8384.github.io)"
            }
            className={`relative px-2 py-1.5 text-[11px] font-semibold rounded-lg border flex items-center gap-1 ${
              updateInfo?.update_available
                ? "border-emerald-500/60 bg-emerald-500/15 text-emerald-400 hover:bg-emerald-500/25"
                : dark
                ? "border-slate-700 bg-slate-800/70 hover:border-brand-500"
                : "border-slate-300 bg-white text-slate-600 hover:border-brand-400 hover:text-brand-700 hover:bg-brand-50"
            }`}
          >
            <DownloadCloud className="w-3.5 h-3.5" /> Update
            {updateInfo?.update_available && (
              <span className="absolute -top-1 -right-1 w-2.5 h-2.5 rounded-full bg-emerald-400 ring-2 ring-slate-900" />
            )}
          </button>

          <button
            onClick={() => setShowAbout(true)}
            aria-label="About FIRMA Studio" title="About FIRMA Studio"
            className={`p-1.5 rounded-lg border ${
              dark ? "border-slate-700 bg-slate-800/70" : "border-slate-300 bg-white text-slate-600 hover:border-brand-400 hover:text-brand-700 hover:bg-brand-50"
            }`}
          >
            <Info className="w-4 h-4" />
          </button>
        </div>
      </header>

      {/* Main Resizable 2-Column Workspace */}
      <main ref={mainRef} className={`flex-1 flex overflow-hidden min-h-0 min-w-0 ${draggingSplit ? "select-none cursor-col-resize" : ""}`}>
        {/* Left Pane: FIRMA Code Editor (strictly contained, resizable) */}
        <section
          style={{ width: `${leftPct}%` }}
          className={`shrink-0 min-w-0 overflow-hidden flex flex-col ${
            dark ? "bg-[#1e2024]" : "bg-white"
          }`}
        >
          {/* Open files, one tab each (as in VS Code) */}
          <div
            role="tablist"
            aria-label="Open files"
            className={`flex items-stretch shrink-0 overflow-x-auto border-b ${
              dark ? "bg-slate-950 border-slate-800" : "bg-slate-100 border-slate-200"
            }`}
          >
            {docs.map((d) => {
              const on = d.id === active.id;
              const dirty = isDirty(d);
              return (
                <div
                  key={d.id}
                  role="tab"
                  aria-selected={on}
                  title={d.path || (d.sampleKey ? "Built-in example (Save writes a copy)" : "Not saved yet")}
                  onClick={() => setActiveId(d.id)}
                  onMouseDown={(e) => {
                    if (e.button === 1) {
                      e.preventDefault();
                      closeDoc(d.id);
                    }
                  }}
                  className={`group flex items-center gap-1.5 pl-3 pr-1.5 py-1.5 text-xs cursor-pointer border-r select-none max-w-[220px] ${
                    dark ? "border-slate-800" : "border-slate-200"
                  } ${
                    on
                      ? dark
                        ? "bg-[#262521] text-slate-100 shadow-[inset_0_2px_0_#80b5c8]"
                        : "bg-white text-slate-900 shadow-[inset_0_2px_0_#2b6c8a]"
                      : dark
                        ? "text-slate-400 hover:text-slate-200 hover:bg-slate-900"
                        : "text-slate-500 hover:text-slate-800 hover:bg-slate-50"
                  }`}
                >
                  <span className={`truncate ${d.path || d.sampleKey ? "" : "italic"}`}>{d.name}</span>
                  <button
                    aria-label={`Close ${d.name}`}
                    title={dirty ? "Unsaved changes — close (Ctrl+W)" : "Close (Ctrl+W)"}
                    onClick={(e) => {
                      e.stopPropagation();
                      closeDoc(d.id);
                    }}
                    className={`w-5 h-5 shrink-0 rounded flex items-center justify-center ${
                      dark ? "hover:bg-slate-800" : "hover:bg-slate-200"
                    }`}
                  >
                    {dirty ? (
                      <span className="w-2 h-2 rounded-full bg-current group-hover:hidden" />
                    ) : null}
                    <X className={`w-3 h-3 ${dirty ? "hidden group-hover:block" : on ? "" : "opacity-0 group-hover:opacity-100"}`} />
                  </button>
                </div>
              );
            })}
            <button
              onClick={handleNewFile}
              aria-label="New file" title="New file (Ctrl+N)"
              className={`px-2.5 shrink-0 flex items-center ${
                dark ? "text-slate-400 hover:text-slate-100" : "text-slate-500 hover:text-slate-900"
              }`}
            >
              <Plus className="w-3.5 h-3.5" />
            </button>
          </div>
          <CodeEditor
            key={active.id}
            code={code}
            onChange={setCode}
            preview={preview}
            dark={dark}
            onRunShortcut={() => runSolveRef.current()}
            onMigrate={() =>
              invoke<string>("migrate_firma_source", { code })
                .then(setCode)
                .catch((e) => alert(String(e)))
            }
          />
        </section>

        {/* Smooth Draggable Split-Pane Divider (double-click to reset) */}
        <div
          role="separator"
          aria-orientation="vertical"
          title="Drag to resize editor / results · Double-click to reset 46/54"
          onMouseDown={(e) => {
            e.preventDefault();
            setDraggingSplit(true);
          }}
          onDoubleClick={() => applySplitPreset(46)}
          className={`w-1.5 shrink-0 cursor-col-resize relative group transition-colors ${
            draggingSplit
              ? "bg-brand-500"
              : dark
              ? "bg-slate-800 hover:bg-brand-500/80"
              : "bg-slate-200 hover:bg-brand-500/75"
          }`}
        >
          <div className="absolute inset-y-0 -left-1 -right-1" />
        </div>

        {/* Right Pane: Interactive Visualization, Live LaTeX, CSV/Excel, Solution, Solvers/Plugins */}
        <section className="flex-1 flex flex-col min-w-0 overflow-hidden">
          {/* Right Workspace Tabs */}
          <nav
            className={`flex items-center gap-1 px-3 pt-2 border-b shrink-0 overflow-x-auto ${
              dark ? "bg-slate-900/70 border-slate-800" : "bg-white border-slate-200"
            }`}
          >
            {[
              { id: "charts", label: "Charts & Graphs", icon: BarChart3 },
              { id: "latex", label: "Live Math (LaTeX)", icon: Sigma },
              { id: "data", label: "CSV / Excel Data", icon: FileSpreadsheet },
              { id: "solution", label: "Solution & Console", icon: Terminal },
              { id: "agent", label: "Solver Pipeline", icon: Activity },
              { id: "solvers", label: "Solvers & 234+ Packages", icon: Cpu },
              { id: "ai", label: "AI Tools", icon: Sparkles },
            ].map((t) => {
              const Icon = t.icon;
              const active = rightTab === t.id;
              return (
                <button
                  key={t.id}
                  onClick={() => setRightTab(t.id as RightTab)}
                  className={`px-3 py-2 text-xs font-semibold rounded-t-lg border-b-2 flex items-center gap-1.5 transition ${
                    active
                      ? dark
                        ? "border-brand-400 text-brand-300 bg-slate-950/70"
                        : "border-brand-600 text-brand-700 bg-brand-50/70"
                      : dark
                        ? "border-transparent text-slate-400 hover:text-slate-200"
                        : "border-transparent text-slate-500 hover:text-slate-900 hover:bg-slate-50"
                  }`}
                >
                  <Icon className="w-3.5 h-3.5" />
                  {t.label}
                  {t.id === "data" && dataset && (
                    <span className="w-2 h-2 rounded-full bg-emerald-400" />
                  )}
                  {t.id === "solution" && solveResult?.status === "Optimal" && (
                    <span className="w-2 h-2 rounded-full bg-brand-500" />
                  )}
                  {t.id === "agent" && solveResult?.agent_report && (
                    <span className="w-2 h-2 rounded-full bg-emerald-400" />
                  )}
                </button>
              );
            })}
          </nav>

          <div className="flex-1 overflow-hidden">
            {rightTab === "charts" && (
              <ChartsStudio
                solveResult={solveResult}
                preview={preview}
                dataset={dataset}
                dark={dark}
              />
            )}
            {rightTab === "latex" && <LatexPreview preview={preview} dark={dark} />}
            {rightTab === "data" && (
              <DataStudio
                dataset={dataset}
                onDatasetLoaded={setDataset}
                bindings={bindings}
                onBindingsChange={setBindings}
                onInsertFirmaSnippet={insertSnippet}
                onJumpToCharts={() => setRightTab("charts")}
                dark={dark}
              />
            )}
            {rightTab === "solution" && (
              <SolutionPanel
                solveResult={solveResult}
                modelName={preview?.model_name || "FIRMA_Model"}
                dark={dark}
              />
            )}
            {rightTab === "agent" && (
              <AgentPipelinePanel
                solveResult={solveResult}
                preview={preview}
                solving={solving}
                onRunSolve={() => runSolve()}
                currentCode={code}
                onApplyCode={(nextCode) => setDocs((ds) => ds.map((d) => (d.id === activeIdRef.current ? { ...d, code: nextCode } : d)))}
                dark={dark}
              />
            )}
            {rightTab === "solvers" && (
              <SolverHub
                solvers={solvers}
                onRefreshSolvers={refreshSolvers}
                selectedSolver={selectedSolver}
                onSelectSolver={setSelectedSolver}
                bridgeConfig={bridgeConfig}
                onBridgeConfigChange={setBridgeConfig}
                dark={dark}
              />
            )}
            {rightTab === "ai" && (
              <AiChatPanel
                currentCode={code}
                onApplyCode={(nextCode) =>
                  setDocs((ds) =>
                    ds.map((d) =>
                      d.id === activeIdRef.current ? { ...d, code: nextCode } : d
                    )
                  )
                }
                dataset={dataset}
                dark={dark}
              />
            )}
          </div>
        </section>
      </main>

      {/* Persistent Footer with Developer Attribution */}
      <footer
        className={`flex items-center justify-between px-4 py-1 text-[11px] border-t shrink-0 ${
          dark ? "bg-slate-900 border-slate-800 text-slate-400" : "bg-white border-slate-200 text-slate-500"
        }`}
      >
        <div className="flex items-center gap-2">
          <BookOpen className="w-3 h-3 text-brand-500" />
          <span>
            <strong>Developer:</strong> Muhammad Abdillah — Electrical Engineering Study Program, Universitas Pertamina
          </span>
        </div>
        <div className="flex items-center gap-3 font-mono">
          <span>FOSI Solvers Ready: {solvers.filter((s) => s.available).length}/{solvers.length}</span>
          <span>FIRMA v0.4.2</span>
        </div>
      </footer>

      {/* Automatic FOSI Bridge System Modal */}
      {activeBridgeModal && (
        <BridgeModal
          warning={activeBridgeModal}
          config={bridgeConfig}
          dark={dark}
          onClose={() => setActiveBridgeModal(null)}
          onSwitchSolver={(sid) => {
            setSelectedSolver(sid);
            runSolve(sid, bridgeConfig);
          }}
          onRunWithOuterApprox={(cfg) => {
            setBridgeConfig(cfg);
            runSolve(activeBridgeModal.solver_id, cfg);
          }}
        />
      )}

      {showAbout && <AboutModal dark={dark} onClose={() => setShowAbout(false)} />}
      {showUpdate && (
        <UpdateModal
          dark={dark}
          info={updateInfo}
          checking={checkingUpdate}
          error={updateError}
          onCheckAgain={() => void checkForUpdates(true)}
          onClose={() => setShowUpdate(false)}
        />
      )}
    </div>
  );
}
