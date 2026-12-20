import React, { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { CheckCircle2, DownloadCloud, ExternalLink, RefreshCw, X, AlertCircle } from "lucide-react";

export interface UpdateInfo {
  current_version: string;
  latest_version: string;
  update_available: boolean;
  source: string;
  release_title: string;
  release_notes: string;
  release_page_url: string;
  download_url?: string | null;
  asset_name?: string | null;
  checked_at_epoch: number;
}

interface DownloadResult {
  saved_path: string;
  launched: boolean;
  message: string;
}

interface Props {
  dark: boolean;
  info: UpdateInfo | null;
  checking: boolean;
  error: string | null;
  onCheckAgain: () => void;
  onClose: () => void;
}

export const UpdateModal: React.FC<Props> = ({
  dark,
  info,
  checking,
  error,
  onCheckAgain,
  onClose,
}) => {
  const [downloading, setDownloading] = useState(false);
  const [downloadMsg, setDownloadMsg] = useState<string | null>(null);
  const [downloadErr, setDownloadErr] = useState<string | null>(null);

  const handleDownloadInstall = async () => {
    if (!info?.download_url) return;
    setDownloading(true);
    setDownloadErr(null);
    setDownloadMsg(null);
    try {
      const res = await invoke<DownloadResult>("download_and_launch_update", {
        downloadUrl: info.download_url,
        assetName: info.asset_name ?? null,
      });
      setDownloadMsg(res.message);
    } catch (e) {
      setDownloadErr(String(e));
    } finally {
      setDownloading(false);
    }
  };

  const handleOpenSite = async (url?: string) => {
    try {
      await invoke("open_update_url", { url: url ?? "https://abdillah8384.github.io/" });
    } catch {
      window.open(url ?? "https://abdillah8384.github.io/", "_blank");
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 backdrop-blur-sm p-4">
      <div
        className={`w-full max-w-md rounded-2xl border shadow-2xl overflow-hidden ${
          dark ? "bg-slate-900 border-slate-700 text-slate-100" : "bg-white border-slate-200 text-slate-900"
        }`}
      >
        <div className="flex items-center justify-between px-5 py-4 border-b border-slate-800 bg-slate-900 text-white">
          <div className="flex items-center gap-2.5">
            <DownloadCloud className="w-5 h-5 text-brand-400" />
            <div>
              <h3 className="text-sm font-bold">FIRMA Studio Update</h3>
              <p className="text-[11px] text-slate-400">Source: abdillah8384.github.io</p>
            </div>
          </div>
          <button onClick={onClose} aria-label="Close" className="p-1 rounded-lg hover:bg-slate-800">
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="p-5 space-y-4 text-xs">
          {checking && (
            <div className="flex items-center gap-2.5 text-slate-400 py-3">
              <RefreshCw className="w-4 h-4 animate-spin text-brand-400" />
              Checking for updates from abdillah8384.github.io…
            </div>
          )}

          {!checking && error && (
            <div className="p-3 rounded-xl border border-rose-500/40 bg-rose-500/10 text-rose-300 flex items-start gap-2">
              <AlertCircle className="w-4 h-4 shrink-0 mt-0.5" />
              <div>
                <div className="font-semibold">Unable to check updates</div>
                <div className="mt-0.5 opacity-90">{error}</div>
              </div>
            </div>
          )}

          {!checking && info && (
            <>
              <div
                className={`p-3.5 rounded-xl border flex items-center justify-between ${
                  info.update_available
                    ? "border-emerald-500/40 bg-emerald-500/10"
                    : dark
                    ? "border-slate-700 bg-slate-950/60"
                    : "border-slate-200 bg-slate-50"
                }`}
              >
                <div>
                  <div className="text-[11px] text-slate-400">Installed</div>
                  <div className="font-mono font-bold text-sm">v{info.current_version}</div>
                </div>
                <div className="text-right">
                  <div className="text-[11px] text-slate-400">Latest Release</div>
                  <div className="font-mono font-bold text-sm">
                    {info.latest_version.startsWith("v") ? info.latest_version : `v${info.latest_version}`}
                  </div>
                </div>
              </div>

              {info.update_available ? (
                <div className="flex items-center gap-2 text-emerald-400 font-semibold">
                  <DownloadCloud className="w-4 h-4" />
                  New update available: {info.release_title}
                </div>
              ) : (
                <div className="flex items-center gap-2 text-sky-400 font-semibold">
                  <CheckCircle2 className="w-4 h-4" />
                  FIRMA Studio is up to date.
                </div>
              )}

              {info.release_notes && (
                <div
                  className={`p-3 rounded-lg border max-h-36 overflow-y-auto whitespace-pre-wrap text-[11px] leading-relaxed ${
                    dark ? "bg-slate-950 border-slate-800 text-slate-300" : "bg-slate-50 border-slate-200 text-slate-700"
                  }`}
                >
                  {info.release_notes}
                </div>
              )}

              {downloadMsg && (
                <div className="p-2.5 rounded-lg border border-emerald-500/40 bg-emerald-500/10 text-emerald-300">
                  {downloadMsg}
                </div>
              )}
              {downloadErr && (
                <div className="p-2.5 rounded-lg border border-rose-500/40 bg-rose-500/10 text-rose-300">
                  {downloadErr}
                </div>
              )}
            </>
          )}

          <div className="flex flex-wrap items-center justify-end gap-2 pt-2 border-t border-slate-800/50">
            <button
              onClick={() => handleOpenSite(info?.release_page_url)}
              className={`px-3 py-1.5 rounded-lg border flex items-center gap-1.5 ${
                dark ? "border-slate-700 hover:bg-slate-800" : "border-slate-300 hover:bg-slate-100"
              }`}
            >
              <ExternalLink className="w-3.5 h-3.5" /> Release Site
            </button>
            <button
              onClick={onCheckAgain}
              disabled={checking || downloading}
              className={`px-3 py-1.5 rounded-lg border flex items-center gap-1.5 ${
                dark ? "border-slate-700 hover:bg-slate-800" : "border-slate-300 hover:bg-slate-100"
              } disabled:opacity-50`}
            >
              <RefreshCw className={`w-3.5 h-3.5 ${checking ? "animate-spin" : ""}`} /> Check Again
            </button>
            {info?.update_available && info.download_url && (
              <button
                onClick={handleDownloadInstall}
                disabled={downloading}
                className="px-3.5 py-1.5 rounded-lg bg-emerald-600 hover:bg-emerald-500 text-white font-semibold flex items-center gap-1.5 disabled:opacity-60"
              >
                <DownloadCloud className={`w-3.5 h-3.5 ${downloading ? "animate-pulse" : ""}`} />
                {downloading ? "Downloading…" : "Download & Install"}
              </button>
            )}
          </div>
        </div>
      </div>
    </div>
  );
};
