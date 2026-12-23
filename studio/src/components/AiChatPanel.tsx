import React, { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  Bot,
  Check,
  Code2,
  Copy,
  KeyRound,
  Loader2,
  PlugZap,
  Send,
  Settings2,
  Sparkles,
  Square,
  Trash2,
  User,
} from "lucide-react";
import { TabularDataset } from "../types";

export type AiProviderId = "local" | "gemini" | "gpt" | "claude" | "grok";

interface GptConfig {
  provider: string;
  api_key: string;
  base_url: string;
  model: string;
  temperature: number;
  provider_keys: Record<string, string>;
  provider_urls: Record<string, string>;
  provider_models: Record<string, string>;
}

interface ChatMessage {
  id: string;
  role: "user" | "assistant";
  content: string;
  provider?: string;
  model?: string;
}

interface ProviderPreset {
  id: AiProviderId;
  label: string;
  badge: string;
  defaultUrl: string;
  defaultModel: string;
  requiresKey: boolean;
  keyPlaceholder: string;
  models: { id: string; label: string }[];
}

const PROVIDER_PRESETS: ProviderPreset[] = [
  {
    id: "local",
    label: "Local AI",
    badge: "Offline / Ollama / LM Studio",
    defaultUrl: "http://localhost:11434/v1",
    defaultModel: "qwen3:8b",
    requiresKey: false,
    keyPlaceholder: "Optional (leave blank for Ollama / LM Studio)",
    models: [
      { id: "qwen3:8b", label: "Qwen 3 8B (Ollama)" },
      { id: "qwen2.5-coder:14b", label: "Qwen 2.5 Coder 14B" },
      { id: "deepseek-r1:8b", label: "DeepSeek-R1 8B" },
      { id: "llama3.3:latest", label: "Llama 3.3" },
      { id: "gemma3:12b", label: "Gemma 3 12B" },
      { id: "mistral:latest", label: "Mistral" },
    ],
  },
  {
    id: "gemini",
    label: "Gemini",
    badge: "Google AI",
    defaultUrl: "https://generativelanguage.googleapis.com/v1beta/openai",
    defaultModel: "gemini-4-neon",
    requiresKey: true,
    keyPlaceholder: "AIza... (Google AI Studio API Key)",
    models: [
      { id: "gemini-4-carbon", label: "Gemini 4 Carbon (Flagship Reasoning)" },
      { id: "gemini-4-neon", label: "Gemini 4 Neon (Coding & Analysis)" },
      { id: "gemini-4-hydrogen", label: "Gemini 4 Hydrogen (General)" },
      { id: "gemini-3.8-flash", label: "Gemini 3.8 Flash (Fast)" },
      { id: "gemini-3.5-flash-lite", label: "Gemini 3.5 Flash-Lite" },
      { id: "gemini-2.5-pro", label: "Gemini 2.5 Pro" },
      { id: "gemini-2.5-flash", label: "Gemini 2.5 Flash" },
    ],
  },
  {
    id: "gpt",
    label: "GPT",
    badge: "OpenAI",
    defaultUrl: "https://api.openai.com/v1",
    defaultModel: "gpt-6.3-astra",
    requiresKey: true,
    keyPlaceholder: "sk-... (OpenAI API Key)",
    models: [
      { id: "gpt-6.3-astra", label: "GPT-6.3 Astra (Flagship Reasoning)" },
      { id: "gpt-6.2-sol", label: "GPT-6.2 Sol (Balanced)" },
      { id: "gpt-6.1-terra", label: "GPT-6.1 Terra (Efficient)" },
      { id: "gpt-6-luna", label: "GPT-6 Luna (Fast / Low-Cost)" },
      { id: "gpt-5.4", label: "GPT-5.4" },
      { id: "o4-mini", label: "o4-mini (Reasoning)" },
      { id: "gpt-4o", label: "GPT-4o" },
    ],
  },
  {
    id: "claude",
    label: "Claude",
    badge: "Anthropic",
    defaultUrl: "https://api.anthropic.com/v1",
    defaultModel: "claude-opus-5-6",
    requiresKey: true,
    keyPlaceholder: "sk-ant-... (Anthropic API Key)",
    models: [
      { id: "claude-opus-5-6", label: "Claude Opus 5.6 (Flagship)" },
      { id: "claude-fable-5-2", label: "Claude Fable 5.2 (Deep Reasoning)" },
      { id: "claude-sonnet-5-6", label: "Claude Sonnet 5.6 (Balanced)" },
      { id: "claude-haiku-5-5", label: "Claude Haiku 5.5 (Fast)" },
      { id: "claude-sonnet-4-5", label: "Claude Sonnet 4.5" },
    ],
  },
  {
    id: "grok",
    label: "Grok",
    badge: "xAI",
    defaultUrl: "https://api.x.ai/v1",
    defaultModel: "grok-4.7",
    requiresKey: true,
    keyPlaceholder: "xai-... (xAI API Key)",
    models: [
      { id: "grok-4.7", label: "Grok 4.7 (Flagship Coding & Reasoning)" },
      { id: "grok-4.6", label: "Grok 4.6 (Standard)" },
      { id: "grok-4.3", label: "Grok 4.3 (1M Context)" },
      { id: "grok-4.20-0309-reasoning", label: "Grok 4.20 Reasoning" },
      { id: "grok-4.20-0309-non-reasoning", label: "Grok 4.20 Fast" },
      { id: "grok-3", label: "Grok 3" },
    ],
  },
];

const QUICK_PROMPTS = [
  "Build a 24-hour Unit Commitment MILP model in FIRMA syntax with ramp limits and plot.",
  "Check my current editor code for syntax or mathematical modeling errors and fix it.",
  "Explain the mathematical formulation of my current model in simple terms.",
  "Create a Portfolio Optimization QP/SOCP model with risk-return tradeoff in FIRMA.",
];

interface Props {
  currentCode: string;
  onApplyCode: (code: string) => void;
  dataset: TabularDataset | null;
  dark: boolean;
}

function extractFirmaBlocks(text: string): { type: "text" | "code"; lang?: string; content: string }[] {
  const parts: { type: "text" | "code"; lang?: string; content: string }[] = [];
  const regex = /```(\w*)\n([\s\S]*?)```/g;
  let lastIndex = 0;
  let match: RegExpExecArray | null;
  while ((match = regex.exec(text)) !== null) {
    if (match.index > lastIndex) {
      parts.push({ type: "text", content: text.slice(lastIndex, match.index) });
    }
    parts.push({ type: "code", lang: match[1] || "firma", content: match[2].trimEnd() });
    lastIndex = regex.lastIndex;
  }
  if (lastIndex < text.length) {
    parts.push({ type: "text", content: text.slice(lastIndex) });
  }
  return parts;
}

export const AiChatPanel: React.FC<Props> = ({
  currentCode,
  onApplyCode,
  dataset,
  dark,
}) => {
  const [config, setConfig] = useState<GptConfig>({
    provider: "gemini",
    api_key: "",
    base_url: "https://generativelanguage.googleapis.com/v1beta/openai",
    model: "gemini-4-neon",
    temperature: 0.2,
    provider_keys: {},
    provider_urls: {},
    provider_models: {},
  });
  const [showSettings, setShowSettings] = useState(false);
  const [customModel, setCustomModel] = useState("");
  const [messages, setMessages] = useState<ChatMessage[]>([]);
  const [input, setInput] = useState("");
  const [streaming, setStreaming] = useState(false);
  const [streamBuf, setStreamBuf] = useState("");
  const [testing, setTesting] = useState(false);
  const [testResult, setTestResult] = useState<{ ok: boolean; text: string } | null>(null);
  const [copiedId, setCopiedId] = useState<string | null>(null);
  const chatEndRef = useRef<HTMLDivElement>(null);
  const inputRef = useRef<HTMLTextAreaElement>(null);

  const activePreset =
    PROVIDER_PRESETS.find((p) => p.id === config.provider) ?? PROVIDER_PRESETS[1];

  // Load persisted config on mount
  useEffect(() => {
    invoke<GptConfig>("get_gpt_config")
      .then((loaded) => {
        const preset =
          PROVIDER_PRESETS.find((p) => p.id === loaded.provider) ?? PROVIDER_PRESETS[1];
        const merged: GptConfig = {
          provider: preset.id,
          api_key: loaded.provider_keys?.[preset.id] ?? loaded.api_key ?? "",
          base_url: loaded.provider_urls?.[preset.id] || loaded.base_url || preset.defaultUrl,
          model: loaded.provider_models?.[preset.id] || loaded.model || preset.defaultModel,
          temperature: loaded.temperature ?? 0.2,
          provider_keys: loaded.provider_keys ?? {},
          provider_urls: loaded.provider_urls ?? {},
          provider_models: loaded.provider_models ?? {},
        };
        setConfig(merged);
      })
      .catch(() => {});
  }, []);

  // Listen to backend streaming chunks
  useEffect(() => {
    let unlisten: (() => void) | null = null;
    listen<string>("ai-stream-chunk", (event) => {
      setStreamBuf((prev) => prev + event.payload);
    })
      .then((fn) => {
        unlisten = fn;
      })
      .catch(() => {});
    return () => {
      unlisten?.();
    };
  }, []);

  // Auto-scroll to latest message
  useEffect(() => {
    chatEndRef.current?.scrollIntoView({ behavior: "smooth" });
  }, [messages, streamBuf]);

  const persistConfig = useCallback((next: GptConfig) => {
    setConfig(next);
    invoke("save_gpt_config", { config: next }).catch(() => {});
  }, []);

  const handleSelectProvider = (pid: AiProviderId) => {
    const preset = PROVIDER_PRESETS.find((p) => p.id === pid) ?? PROVIDER_PRESETS[0];
    const next: GptConfig = {
      ...config,
      provider: pid,
      api_key: config.provider_keys[pid] ?? "",
      base_url: config.provider_urls[pid] || preset.defaultUrl,
      model: config.provider_models[pid] || preset.defaultModel,
    };
    setCustomModel("");
    setTestResult(null);
    persistConfig(next);
  };

  const updateCurrentField = (patch: Partial<Pick<GptConfig, "api_key" | "base_url" | "model" | "temperature">>) => {
    const pid = config.provider;
    const next: GptConfig = {
      ...config,
      ...patch,
      provider_keys:
        patch.api_key !== undefined
          ? { ...config.provider_keys, [pid]: patch.api_key }
          : config.provider_keys,
      provider_urls:
        patch.base_url !== undefined
          ? { ...config.provider_urls, [pid]: patch.base_url }
          : config.provider_urls,
      provider_models:
        patch.model !== undefined
          ? { ...config.provider_models, [pid]: patch.model }
          : config.provider_models,
    };
    persistConfig(next);
  };

  const handleTestConnection = async () => {
    setTesting(true);
    setTestResult(null);
    try {
      const msg = await invoke<string>("test_ai_connection", { config });
      setTestResult({ ok: true, text: msg });
    } catch (e) {
      setTestResult({ ok: false, text: String(e) });
    } finally {
      setTesting(false);
    }
  };

  const handleSend = async (promptOverride?: string) => {
    const text = (promptOverride ?? input).trim();
    if (!text || streaming) return;

    if (activePreset.requiresKey && !config.api_key.trim()) {
      setShowSettings(true);
      setTestResult({
        ok: false,
        text: `Please enter your ${activePreset.label} API key first (or switch to Local AI).`,
      });
      return;
    }

    const userMsg: ChatMessage = {
      id: `u-${Date.now()}`,
      role: "user",
      content: text,
    };
    const nextHistory = [...messages, userMsg];
    setMessages(nextHistory);
    setInput("");
    setStreaming(true);
    setStreamBuf("");

    const datasetSummary = dataset
      ? `File: ${dataset.file_name} (${dataset.total_rows} rows), Columns: ${dataset.headers.join(", ")}`
      : null;

    try {
      const reply = await invoke<string>("ask_gpt_assistant", {
        config,
        messages: nextHistory.map((m) => ({ role: m.role, content: m.content })),
        currentCode,
        datasetSummary,
      });
      setMessages((prev) => [
        ...prev,
        {
          id: `a-${Date.now()}`,
          role: "assistant",
          content: reply,
          provider: activePreset.label,
          model: config.model,
        },
      ]);
    } catch (e) {
      setMessages((prev) => [
        ...prev,
        {
          id: `e-${Date.now()}`,
          role: "assistant",
          content: `⚠️ **Error (${activePreset.label} / ${config.model}):** ${String(e)}`,
          provider: activePreset.label,
          model: config.model,
        },
      ]);
    } finally {
      setStreaming(false);
      setStreamBuf("");
      requestAnimationFrame(() => inputRef.current?.focus());
    }
  };

  const handleStop = () => {
    invoke("cancel_ai_stream").catch(() => {});
  };

  const handleKeyDown = (e: React.KeyboardEvent<HTMLTextAreaElement>) => {
    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault();
      void handleSend();
    }
  };

  const handleCopyCode = (id: string, code: string) => {
    navigator.clipboard.writeText(code).catch(() => {});
    setCopiedId(id);
    setTimeout(() => setCopiedId(null), 1500);
  };

  const isPresetModel = activePreset.models.some((m) => m.id === config.model);

  return (
    <div
      className={`h-full flex flex-col overflow-hidden ${
        dark ? "bg-slate-950 text-slate-100" : "bg-slate-50 text-slate-900"
      }`}
    >
      {/* Top Bar: Provider Switcher + Model + Settings */}
      <div
        className={`px-3 py-2.5 border-b space-y-2 shrink-0 ${
          dark ? "bg-slate-900/90 border-slate-800" : "bg-white border-slate-200"
        }`}
      >
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-1.5 flex-wrap">
            <Sparkles className="w-4 h-4 text-brand-400 shrink-0" />
            <span className="text-xs font-bold mr-1">AI Tools</span>
            {PROVIDER_PRESETS.map((p) => {
              const active = config.provider === p.id;
              const hasKey = !p.requiresKey || !!(config.provider_keys[p.id] || "").trim();
              return (
                <button
                  key={p.id}
                  onClick={() => handleSelectProvider(p.id)}
                  className={`px-2.5 py-1 text-[11px] font-semibold rounded-lg border transition inline-flex items-center gap-1.5 ${
                    active
                      ? "bg-brand-600 text-white border-brand-500 shadow-sm"
                      : dark
                      ? "bg-slate-950 border-slate-700 text-slate-300 hover:border-slate-500"
                      : "bg-slate-50 border-slate-300 text-slate-700 hover:border-brand-400"
                  }`}
                >
                  <span
                    className={`w-1.5 h-1.5 rounded-full ${
                      hasKey ? "bg-emerald-400" : "bg-amber-400"
                    }`}
                  />
                  {p.label}
                </button>
              );
            })}
          </div>

          <div className="flex items-center gap-1.5">
            <button
              onClick={() => setShowSettings((s) => !s)}
              className={`px-2.5 py-1 text-[11px] font-semibold rounded-lg border inline-flex items-center gap-1 transition ${
                showSettings
                  ? "bg-brand-600/20 border-brand-500 text-brand-300"
                  : dark
                  ? "bg-slate-950 border-slate-700 text-slate-300 hover:border-brand-400"
                  : "bg-white border-slate-300 text-slate-700 hover:border-brand-400"
              }`}
            >
              <Settings2 className="w-3.5 h-3.5" />
              API Key &amp; Model
            </button>
            {messages.length > 0 && (
              <button
                onClick={() => setMessages([])}
                title="Clear conversation"
                className={`p-1.5 rounded-lg border transition ${
                  dark
                    ? "bg-slate-950 border-slate-700 text-slate-400 hover:text-rose-400 hover:border-rose-500/50"
                    : "bg-white border-slate-300 text-slate-500 hover:text-rose-600"
                }`}
              >
                <Trash2 className="w-3.5 h-3.5" />
              </button>
            )}
          </div>
        </div>

        {/* Compact Model Selector Row */}
        <div className="flex flex-wrap items-center gap-2 text-xs">
          <select
            value={isPresetModel ? config.model : "__custom__"}
            onChange={(e) => {
              if (e.target.value !== "__custom__") {
                setCustomModel("");
                updateCurrentField({ model: e.target.value });
              }
            }}
            aria-label="Select AI Model"
            className={`px-2.5 py-1 text-xs rounded-lg border font-medium flex-1 min-w-[200px] ${
              dark
                ? "bg-slate-950 border-slate-700 text-slate-100"
                : "bg-slate-50 border-slate-300 text-slate-900"
            }`}
          >
            {activePreset.models.map((m) => (
              <option key={m.id} value={m.id}>
                {m.label} ({m.id})
              </option>
            ))}
            {!isPresetModel && (
              <option value="__custom__">Custom: {config.model}</option>
            )}
          </select>

          <span className="text-[11px] text-slate-400">
            {activePreset.badge}
            {activePreset.requiresKey && !config.api_key.trim() && (
              <button
                onClick={() => setShowSettings(true)}
                className="ml-2 text-amber-400 hover:underline font-semibold"
              >
                • Set API Key
              </button>
            )}
          </span>
        </div>

        {/* Collapsible API Key / Endpoint / Custom Model Settings */}
        {showSettings && (
          <div
            className={`p-3 rounded-xl border space-y-2.5 text-xs ${
              dark ? "bg-slate-950/90 border-slate-800" : "bg-slate-50 border-slate-200"
            }`}
          >
            <div className="grid grid-cols-1 md:grid-cols-2 gap-2.5">
              <label className="space-y-1">
                <span className="text-[11px] font-semibold text-slate-400 flex items-center gap-1">
                  <KeyRound className="w-3 h-3" />
                  {activePreset.label} API Key
                </span>
                <input
                  type="password"
                  value={config.api_key}
                  onChange={(e) => updateCurrentField({ api_key: e.target.value })}
                  placeholder={activePreset.keyPlaceholder}
                  className={`w-full px-2.5 py-1.5 rounded-lg border font-mono text-[11px] ${
                    dark
                      ? "bg-slate-900 border-slate-700 text-slate-100"
                      : "bg-white border-slate-300 text-slate-900"
                  }`}
                />
              </label>

              <label className="space-y-1">
                <span className="text-[11px] font-semibold text-slate-400">
                  API Base URL
                </span>
                <input
                  type="text"
                  value={config.base_url}
                  onChange={(e) => updateCurrentField({ base_url: e.target.value })}
                  placeholder={activePreset.defaultUrl}
                  className={`w-full px-2.5 py-1.5 rounded-lg border font-mono text-[11px] ${
                    dark
                      ? "bg-slate-900 border-slate-700 text-slate-100"
                      : "bg-white border-slate-300 text-slate-900"
                  }`}
                />
              </label>

              <label className="space-y-1">
                <span className="text-[11px] font-semibold text-slate-400">
                  Custom Model ID (optional override)
                </span>
                <div className="flex gap-1.5">
                  <input
                    type="text"
                    value={customModel}
                    onChange={(e) => setCustomModel(e.target.value)}
                    placeholder={`e.g. ${activePreset.defaultModel}`}
                    className={`flex-1 px-2.5 py-1.5 rounded-lg border font-mono text-[11px] ${
                      dark
                        ? "bg-slate-900 border-slate-700 text-slate-100"
                        : "bg-white border-slate-300 text-slate-900"
                    }`}
                  />
                  <button
                    onClick={() => {
                      if (customModel.trim()) {
                        updateCurrentField({ model: customModel.trim() });
                      }
                    }}
                    className="px-2.5 py-1 rounded-lg bg-brand-600 hover:bg-brand-500 text-white text-[11px] font-semibold"
                  >
                    Use
                  </button>
                </div>
              </label>

              <div className="flex items-end justify-between gap-2">
                <label className="space-y-1 flex-1">
                  <span className="text-[11px] font-semibold text-slate-400">
                    Temperature: {config.temperature.toFixed(1)}
                  </span>
                  <input
                    type="range"
                    min={0}
                    max={1}
                    step={0.1}
                    value={config.temperature}
                    onChange={(e) => updateCurrentField({ temperature: Number(e.target.value) })}
                    className="w-full accent-brand-500"
                  />
                </label>

                <button
                  onClick={handleTestConnection}
                  disabled={testing}
                  className="px-3 py-1.5 rounded-lg bg-emerald-600 hover:bg-emerald-500 text-white font-semibold text-[11px] inline-flex items-center gap-1 disabled:opacity-50"
                >
                  {testing ? (
                    <Loader2 className="w-3.5 h-3.5 animate-spin" />
                  ) : (
                    <PlugZap className="w-3.5 h-3.5" />
                  )}
                  {testing ? "Testing..." : "Test Connection"}
                </button>
              </div>
            </div>

            {testResult && (
              <div
                className={`text-[11px] px-2.5 py-1.5 rounded-lg border ${
                  testResult.ok
                    ? "bg-emerald-950/40 border-emerald-500/40 text-emerald-300"
                    : "bg-rose-950/40 border-rose-500/40 text-rose-300"
                }`}
              >
                {testResult.text}
              </div>
            )}
          </div>
        )}
      </div>

      {/* Chat Messages Area */}
      <div className="flex-1 overflow-y-auto p-3 space-y-3">
        {messages.length === 0 && !streaming && (
          <div className="h-full flex flex-col items-center justify-center text-center max-w-lg mx-auto space-y-4 py-6">
            <div className="w-12 h-12 rounded-2xl bg-brand-500/15 border border-brand-500/30 flex items-center justify-center text-brand-400">
              <Bot className="w-6 h-6" />
            </div>
            <div>
              <h3 className="text-sm font-bold">FIRMA AI Optimization Assistant</h3>
              <p className="text-xs text-slate-400 mt-1">
                Ask anything about mathematical optimization, debug your <code>.frm</code> code, or generate complete models. Works with{" "}
                <strong>Local AI (Ollama / LM Studio)</strong>, <strong>Gemini</strong>,{" "}
                <strong>GPT</strong>, <strong>Claude</strong>, and <strong>Grok</strong>.
              </p>
              <p className="text-[11px] text-slate-500 mt-1">
                Press <kbd className="px-1.5 py-0.5 rounded bg-slate-800 text-slate-200 font-mono text-[10px]">Enter</kbd> to send ·{" "}
                <kbd className="px-1.5 py-0.5 rounded bg-slate-800 text-slate-200 font-mono text-[10px]">Shift+Enter</kbd> for new line
              </p>
            </div>
            <div className="grid grid-cols-1 sm:grid-cols-2 gap-2 w-full">
              {QUICK_PROMPTS.map((qp, idx) => (
                <button
                  key={idx}
                  onClick={() => void handleSend(qp)}
                  className={`p-2.5 rounded-xl border text-left text-[11px] leading-snug transition ${
                    dark
                      ? "bg-slate-900/70 border-slate-800 hover:border-brand-500/60 text-slate-300"
                      : "bg-white border-slate-200 hover:border-brand-400 text-slate-700"
                  }`}
                >
                  {qp}
                </button>
              ))}
            </div>
          </div>
        )}

        {messages.map((m) => {
          const isUser = m.role === "user";
          const blocks = isUser ? null : extractFirmaBlocks(m.content);
          return (
            <div
              key={m.id}
              className={`flex gap-2.5 ${isUser ? "justify-end" : "justify-start"}`}
            >
              {!isUser && (
                <div className="w-7 h-7 rounded-lg bg-brand-500/20 border border-brand-500/30 flex items-center justify-center text-brand-400 shrink-0 mt-0.5">
                  <Bot className="w-4 h-4" />
                </div>
              )}

              <div
                className={`max-w-[85%] rounded-2xl px-3.5 py-2.5 text-xs leading-relaxed space-y-2 ${
                  isUser
                    ? "bg-brand-600 text-white rounded-br-sm"
                    : dark
                    ? "bg-slate-900 border border-slate-800 text-slate-100 rounded-bl-sm"
                    : "bg-white border border-slate-200 text-slate-900 rounded-bl-sm shadow-sm"
                }`}
              >
                {!isUser && m.model && (
                  <div className="text-[10px] font-mono text-slate-400 flex items-center gap-1.5">
                    <span className="font-semibold text-brand-400">{m.provider}</span>
                    <span>·</span>
                    <span>{m.model}</span>
                  </div>
                )}

                {isUser ? (
                  <div className="whitespace-pre-wrap">{m.content}</div>
                ) : (
                  blocks?.map((b, i) =>
                    b.type === "text" ? (
                      <div key={i} className="whitespace-pre-wrap">
                        {b.content}
                      </div>
                    ) : (
                      <div
                        key={i}
                        className={`rounded-xl border overflow-hidden ${
                          dark
                            ? "bg-slate-950 border-slate-700"
                            : "bg-slate-900 border-slate-700 text-slate-100"
                        }`}
                      >
                        <div className="flex items-center justify-between px-2.5 py-1.5 bg-slate-800/80 border-b border-slate-700 text-[10px]">
                          <span className="font-mono text-cyan-300 font-semibold">
                            {b.lang || "firma"}
                          </span>
                          <div className="flex items-center gap-1.5">
                            <button
                              onClick={() => handleCopyCode(`${m.id}-${i}`, b.content)}
                              className="px-2 py-0.5 rounded bg-slate-700 hover:bg-slate-600 text-slate-200 inline-flex items-center gap-1"
                            >
                              {copiedId === `${m.id}-${i}` ? (
                                <Check className="w-3 h-3 text-emerald-400" />
                              ) : (
                                <Copy className="w-3 h-3" />
                              )}
                              {copiedId === `${m.id}-${i}` ? "Copied" : "Copy"}
                            </button>
                            <button
                              onClick={() => onApplyCode(b.content)}
                              className="px-2 py-0.5 rounded bg-emerald-600 hover:bg-emerald-500 text-white font-semibold inline-flex items-center gap-1"
                            >
                              <Code2 className="w-3 h-3" />
                              Apply to Editor
                            </button>
                          </div>
                        </div>
                        <pre className="p-2.5 text-[11px] font-mono overflow-x-auto text-slate-100">
                          <code>{b.content}</code>
                        </pre>
                      </div>
                    )
                  )
                )}
              </div>

              {isUser && (
                <div className="w-7 h-7 rounded-lg bg-slate-700/60 flex items-center justify-center text-slate-200 shrink-0 mt-0.5">
                  <User className="w-4 h-4" />
                </div>
              )}
            </div>
          );
        })}

        {streaming && (
          <div className="flex gap-2.5 justify-start">
            <div className="w-7 h-7 rounded-lg bg-brand-500/20 border border-brand-500/30 flex items-center justify-center text-brand-400 shrink-0 mt-0.5">
              <Loader2 className="w-4 h-4 animate-spin" />
            </div>
            <div
              className={`max-w-[85%] rounded-2xl rounded-bl-sm px-3.5 py-2.5 text-xs leading-relaxed ${
                dark
                  ? "bg-slate-900 border border-slate-800 text-slate-100"
                  : "bg-white border border-slate-200 text-slate-900"
              }`}
            >
              <div className="text-[10px] font-mono text-brand-400 mb-1">
                {activePreset.label} · {config.model} (streaming...)
              </div>
              <div className="whitespace-pre-wrap">
                {streamBuf || "Thinking..."}
              </div>
            </div>
          </div>
        )}

        <div ref={chatEndRef} />
      </div>

      {/* Bottom Chatbox Input (Enter to Send, Shift+Enter for Newline) */}
      <div
        className={`p-3 border-t shrink-0 ${
          dark ? "bg-slate-900/90 border-slate-800" : "bg-white border-slate-200"
        }`}
      >
        <div className="flex items-end gap-2">
          <textarea
            ref={inputRef}
            rows={2}
            value={input}
            onChange={(e) => setInput(e.target.value)}
            onKeyDown={handleKeyDown}
            placeholder={`Ask ${activePreset.label} (${config.model})... Press Enter to send, Shift+Enter for new line`}
            className={`flex-1 resize-none px-3 py-2 text-xs rounded-xl border focus:outline-none focus:ring-2 focus:ring-brand-500/50 ${
              dark
                ? "bg-slate-950 border-slate-700 text-slate-100 placeholder:text-slate-500"
                : "bg-slate-50 border-slate-300 text-slate-900 placeholder:text-slate-400"
            }`}
          />
          {streaming ? (
            <button
              onClick={handleStop}
              className="px-3.5 py-2.5 rounded-xl bg-rose-600 hover:bg-rose-500 text-white text-xs font-bold inline-flex items-center gap-1.5 shrink-0"
            >
              <Square className="w-3.5 h-3.5 fill-current" />
              Stop
            </button>
          ) : (
            <button
              onClick={() => void handleSend()}
              disabled={!input.trim()}
              className="px-4 py-2.5 rounded-xl bg-brand-600 hover:bg-brand-500 text-white text-xs font-bold inline-flex items-center gap-1.5 shrink-0 disabled:opacity-40 transition"
            >
              <Send className="w-3.5 h-3.5" />
              Send
            </button>
          )}
        </div>
      </div>
    </div>
  );
};
