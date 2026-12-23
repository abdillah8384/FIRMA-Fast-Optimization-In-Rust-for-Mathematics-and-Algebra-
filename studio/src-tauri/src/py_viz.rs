use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use tauri::{AppHandle, WebviewUrl, WebviewWindowBuilder};

static CACHED_PY: OnceLock<Mutex<Option<Option<(String, String, Vec<PythonVizLibInfo>)>>>> = OnceLock::new();
static CACHED_R: OnceLock<Option<(String, String, bool)>> = OnceLock::new();
static UNDOCK_COUNTER: AtomicU64 = AtomicU64::new(1);

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PyVizSeries {
    pub name: String,
    pub values: Vec<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatplotlibPlotPayload {
    pub title: String,
    pub xlabel: String,
    pub ylabel: String,
    pub kind: String, // line, bar, stacked, area, step, scatter, pie, heatmap, histogram, surface3d
    pub x: Vec<String>,
    pub series: Vec<PyVizSeries>,
    #[serde(default = "default_theme")]
    pub theme: String, // publication, pertamina, seaborn, dark
    #[serde(default = "default_dpi")]
    pub dpi: u32,
    #[serde(default = "default_library")]
    pub library: String, // auto, matplotlib, seaborn, plotly, bokeh, pygal, rust_svg, r_ggplot2
    #[serde(default = "default_font_family")]
    pub font_family: String,
    #[serde(default = "default_title_size")]
    pub title_size: f64,
    #[serde(default = "default_axis_size")]
    pub axis_size: f64,
    #[serde(default = "default_tick_size")]
    pub tick_size: f64,
    #[serde(default = "default_true")]
    pub grid_on: bool,
    #[serde(default = "default_true")]
    pub box_on: bool,
    #[serde(default = "default_true")]
    pub show_legend: bool,
    #[serde(default = "default_legend_pos")]
    pub legend_pos: String,
    #[serde(default = "default_line_width")]
    pub line_width: f64,
}

fn default_font_family() -> String { "Times New Roman".to_string() }
fn default_title_size() -> f64 { 14.0 }
fn default_axis_size() -> f64 { 12.0 }
fn default_tick_size() -> f64 { 10.5 }
fn default_true() -> bool { true }
fn default_legend_pos() -> String { "bottom".to_string() }
fn default_line_width() -> f64 { 2.2 }

fn default_theme() -> String {
    "publication".to_string()
}

fn default_dpi() -> u32 {
    200
}

fn default_library() -> String {
    "auto".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PythonVizLibInfo {
    pub id: String,
    pub name: String,
    pub installed: bool,
    pub version: String,
    pub best_for: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct PythonVizStatus {
    pub available: bool,
    pub python_cmd: String,
    pub python_version: String,
    pub matplotlib_version: String,
    pub libraries: Vec<PythonVizLibInfo>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PythonVizRenderResult {
    pub library_used: String,
    pub reason: String,
    pub content_type: String, // "image/png" | "image/svg+xml" | "text/html"
    pub content: String,      // data:image/png;base64,... | data:image/svg+xml;base64,... | raw HTML
}

fn make_cmd(program: &str) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(target_os = "windows")]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

/// Probe Python and all 5 supported visualization libraries in one fast call.
fn probe_python_env() -> Option<(String, String, Vec<PythonVizLibInfo>)> {
    let candidates = if cfg!(target_os = "windows") {
        vec!["python", "py", "python3"]
    } else {
        vec!["python3", "python"]
    };
    let probe = r#"
import sys, json
libs = [
    ("matplotlib", "Matplotlib", "Publication 300 DPI PNG/PDF/EPS & native window"),
    ("seaborn",    "Seaborn",    "Statistical plots, heatmaps, histograms & regressions"),
    ("plotly",     "Plotly (Py)","Interactive 2D/3D charts, hover tooltips & dashboards"),
    ("bokeh",      "Bokeh",      "High-performance interactive time-series zoom/pan"),
    ("pygal",      "Pygal",      "Crisp interactive vector SVG bar & pie charts"),
]
out = []
for mod, name, best in libs:
    try:
        m = __import__(mod)
        out.append({"id": mod, "name": name, "installed": True, "version": str(getattr(m, "__version__", "ok")), "best_for": best})
    except Exception:
        out.append({"id": mod, "name": name, "installed": False, "version": "", "best_for": best})
print(json.dumps({"py": sys.version.split()[0], "libs": out}))
"#;
    for exe in candidates {
        let mut cmd = make_cmd(exe);
        cmd.args(["-c", probe])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        if let Ok(out) = cmd.output() {
            if out.status.success() {
                let txt = String::from_utf8_lossy(&out.stdout);
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(txt.trim()) {
                    let py_ver = v["py"].as_str().unwrap_or("3.x").to_string();
                    let libs: Vec<PythonVizLibInfo> =
                        serde_json::from_value(v["libs"].clone()).unwrap_or_default();
                    return Some((exe.to_string(), py_ver, libs));
                }
            }
        }
    }
    None
}

fn find_rscript() -> Option<(String, String, bool)> {
    let mut candidates: Vec<String> = vec!["Rscript".to_string()];
    #[cfg(target_os = "windows")]
    {
        if let Ok(entries) = std::fs::read_dir(r"C:\Program Files\R") {
            for e in entries.flatten() {
                let p = e.path().join("bin").join("Rscript.exe");
                if p.exists() {
                    candidates.push(p.to_string_lossy().to_string());
                }
            }
        }
    }
    for exe in candidates {
        let mut cmd = make_cmd(&exe);
        cmd.args(["-e", "cat(R.version.string, '|', requireNamespace('ggplot2', quietly=TRUE), sep='')"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        if let Ok(out) = cmd.output() {
            if out.status.success() {
                let txt = String::from_utf8_lossy(&out.stdout);
                let mut parts = txt.split('|');
                let r_ver = parts
                    .next()
                    .unwrap_or("R")
                    .replace("R version ", "")
                    .split_whitespace()
                    .next()
                    .unwrap_or("4.x")
                    .to_string();
                let has_gg = parts.next().unwrap_or("FALSE").trim().eq_ignore_ascii_case("TRUE");
                return Some((exe, r_ver, has_gg));
            }
        }
    }
    None
}

fn xml_esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Pure-Rust zero-dependency high-precision vector SVG renderer (< 1 ms, proportional viewBox).
fn render_rust_native_svg(payload: &MatplotlibPlotPayload) -> PythonVizRenderResult {
    let w = 920.0_f64;
    let h = 540.0_f64;
    let ml = 74.0_f64;
    let mr = 32.0_f64;
    let mt = 56.0_f64;
    let mb = 78.0_f64;
    let pw = w - ml - mr;
    let ph = h - mt - mb;

    let (bg, plot_bg, grid_c, txt_c, palette): (&str, &str, &str, &str, [&str; 6]) = match payload.theme.as_str() {
        "dark" => ("#1e2024", "#24272c", "#3a3f47", "#e5e7eb", ["#38bdf8", "#fb923c", "#4ade80", "#f87171", "#c084fc", "#2dd4bf"]),
        "pertamina" => ("#ffffff", "#fafbfc", "#dce3ea", "#1e293b", ["#005EB8", "#E31937", "#78BE20", "#00857D", "#F59E0B", "#6366F1"]),
        "seaborn" => ("#ffffff", "#eaeaf2", "#ffffff", "#262626", ["#2b6c8a", "#dd8452", "#55a868", "#c44e52", "#8172b3", "#937860"]),
        _ => ("#ffffff", "#ffffff", "#dde3ea", "#111827", ["#1f5f7a", "#c2410c", "#2f7d32", "#b91c1c", "#6d28d9", "#0f766e"]),
    };

    let n_pts = payload
        .x
        .len()
        .max(payload.series.iter().map(|s| s.values.len()).max().unwrap_or(0))
        .max(1);
    let x_labels: Vec<String> = if payload.x.is_empty() {
        (1..=n_pts).map(|i| i.to_string()).collect()
    } else {
        payload.x.clone()
    };

    let mut y_min = f64::INFINITY;
    let mut y_max = f64::NEG_INFINITY;
    if payload.kind == "stacked" {
        for i in 0..n_pts {
            let sum_v: f64 = payload
                .series
                .iter()
                .map(|s| s.values.get(i).copied().unwrap_or(0.0).max(0.0))
                .sum();
            y_min = y_min.min(0.0);
            y_max = y_max.max(sum_v);
        }
    } else {
        for s in &payload.series {
            for &v in &s.values {
                if v.is_finite() {
                    y_min = y_min.min(v);
                    y_max = y_max.max(v);
                }
            }
        }
    }
    if !y_min.is_finite() || !y_max.is_finite() {
        y_min = 0.0;
        y_max = 1.0;
    }
    if payload.kind == "bar" || payload.kind == "stacked" {
        y_min = y_min.min(0.0);
    }
    if (y_max - y_min).abs() < 1e-12 {
        y_max = y_min + 1.0;
    }
    let pad = (y_max - y_min) * 0.08;
    if y_min > 0.0 {
        y_min = (y_min - pad).max(0.0);
    } else if y_min < 0.0 {
        y_min -= pad;
    }
    y_max += pad;

    let map_y = |v: f64| -> f64 { mt + ph - ((v - y_min) / (y_max - y_min)) * ph };

    let mut svg = String::with_capacity(8192);
    svg.push_str(&format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="100%" height="100%" preserveAspectRatio="xMidYMid meet" style="font-family:Segoe UI,Inter,sans-serif;background:{bg}">"#,
    ));
    svg.push_str(&format!(
        r#"<rect x="0" y="0" width="{w}" height="{h}" fill="{bg}"/>"#
    ));
    svg.push_str(&format!(
        r#"<rect x="{ml}" y="{mt}" width="{pw}" height="{ph}" fill="{plot_bg}" rx="4"/>"#
    ));

    // Horizontal grid & Y-ticks
    for t in 0..=5 {
        let frac = t as f64 / 5.0;
        let val = y_min + frac * (y_max - y_min);
        let yy = map_y(val);
        svg.push_str(&format!(
            r#"<line x1="{ml}" y1="{yy:.1}" x2="{:.1}" y2="{yy:.1}" stroke="{grid_c}" stroke-dasharray="4,3" stroke-width="1"/>"#,
            ml + pw
        ));
        svg.push_str(&format!(
            r#"<text x="{:.1}" y="{:.1}" text-anchor="end" font-size="11" fill="{txt_c}">{val:.2}</text>"#,
            ml - 8.0,
            yy + 4.0
        ));
    }

    // Axes
    svg.push_str(&format!(
        r#"<line x1="{ml}" y1="{mt}" x2="{ml}" y2="{:.1}" stroke="{txt_c}" stroke-opacity="0.45" stroke-width="1.2"/>"#,
        mt + ph
    ));
    svg.push_str(&format!(
        r#"<line x1="{ml}" y1="{:.1}" x2="{:.1}" y2="{:.1}" stroke="{txt_c}" stroke-opacity="0.45" stroke-width="1.2"/>"#,
        mt + ph,
        ml + pw,
        mt + ph
    ));

    // X-ticks
    let step = (n_pts / 12).max(1);
    for i in (0..n_pts).step_by(step) {
        let cx = if n_pts == 1 {
            ml + pw * 0.5
        } else {
            ml + (i as f64 + 0.5) * (pw / n_pts as f64)
        };
        let lbl = x_labels.get(i).map(|s| s.as_str()).unwrap_or("");
        svg.push_str(&format!(
            r#"<text x="{cx:.1}" y="{:.1}" text-anchor="middle" font-size="10.5" fill="{txt_c}">{}</text>"#,
            mt + ph + 18.0,
            xml_esc(lbl)
        ));
    }

    // Series geometry
    if payload.kind == "bar" {
        let k = payload.series.len().max(1) as f64;
        let slot = pw / n_pts as f64;
        let bw = (slot * 0.76) / k;
        let y0 = map_y(0.0_f64.clamp(y_min, y_max));
        for (si, s) in payload.series.iter().enumerate() {
            let color = palette[si % palette.len()];
            for (i, &v) in s.values.iter().take(n_pts).enumerate() {
                let x = ml + i as f64 * slot + slot * 0.12 + si as f64 * bw;
                let yv = map_y(v);
                let top = yv.min(y0);
                let bh = (yv - y0).abs().max(1.0);
                svg.push_str(&format!(
                    r#"<rect x="{x:.1}" y="{top:.1}" width="{:.1}" height="{bh:.1}" fill="{color}" rx="2" opacity="0.92"/>"#,
                    (bw - 1.5).max(2.0)
                ));
            }
        }
    } else if payload.kind == "stacked" {
        let slot = pw / n_pts as f64;
        let bw = (slot * 0.70).max(4.0);
        let mut bottoms = vec![0.0_f64; n_pts];
        for (si, s) in payload.series.iter().enumerate() {
            let color = palette[si % palette.len()];
            for i in 0..n_pts {
                let v = s.values.get(i).copied().unwrap_or(0.0).max(0.0);
                let y_bot = map_y(bottoms[i]);
                let y_top = map_y(bottoms[i] + v);
                bottoms[i] += v;
                let x = ml + i as f64 * slot + (slot - bw) * 0.5;
                svg.push_str(&format!(
                    r#"<rect x="{x:.1}" y="{y_top:.1}" width="{bw:.1}" height="{:.1}" fill="{color}" opacity="0.92"/>"#,
                    (y_bot - y_top).max(0.5)
                ));
            }
        }
    } else {
        // line / area / scatter / step
        for (si, s) in payload.series.iter().enumerate() {
            let color = palette[si % palette.len()];
            let pts: Vec<(f64, f64)> = s
                .values
                .iter()
                .take(n_pts)
                .enumerate()
                .map(|(i, &v)| {
                    let x = if n_pts == 1 {
                        ml + pw * 0.5
                    } else {
                        ml + (i as f64 + 0.5) * (pw / n_pts as f64)
                    };
                    (x, map_y(v))
                })
                .collect();
            if pts.is_empty() {
                continue;
            }
            if payload.kind != "scatter" {
                let mut d = String::new();
                for (j, (x, y)) in pts.iter().enumerate() {
                    if j == 0 {
                        d.push_str(&format!("M {x:.1} {y:.1}"));
                    } else if payload.kind == "step" {
                        let px = pts[j - 1].0;
                        let mx = (px + *x) * 0.5;
                        d.push_str(&format!(" L {mx:.1} {:.1} L {mx:.1} {y:.1} L {x:.1} {y:.1}", pts[j - 1].1));
                    } else {
                        d.push_str(&format!(" L {x:.1} {y:.1}"));
                    }
                }
                if payload.kind == "area" {
                    let y0 = map_y(y_min);
                    let area_d = format!("{d} L {:.1} {y0:.1} L {:.1} {y0:.1} Z", pts.last().unwrap().0, pts[0].0);
                    svg.push_str(&format!(r#"<path d="{area_d}" fill="{color}" opacity="0.20"/>"#));
                }
                svg.push_str(&format!(
                    r#"<path d="{d}" fill="none" stroke="{color}" stroke-width="2.4" stroke-linejoin="round" stroke-linecap="round"/>"#
                ));
            }
            if pts.len() <= 40 || payload.kind == "scatter" {
                for (x, y) in &pts {
                    svg.push_str(&format!(
                        r#"<circle cx="{x:.1}" cy="{y:.1}" r="4.0" fill="{color}" stroke="{bg}" stroke-width="1.2"/>"#
                    ));
                }
            }
        }
    }

    // Title & axis labels
    svg.push_str(&format!(
        r#"<text x="{:.1}" y="30" text-anchor="middle" font-size="15" font-weight="700" fill="{txt_c}">{}</text>"#,
        w * 0.5,
        xml_esc(&payload.title)
    ));
    if !payload.xlabel.is_empty() {
        svg.push_str(&format!(
            r#"<text x="{:.1}" y="{:.1}" text-anchor="middle" font-size="12" fill="{txt_c}">{}</text>"#,
            ml + pw * 0.5,
            h - 14.0,
            xml_esc(&payload.xlabel)
        ));
    }
    if !payload.ylabel.is_empty() {
        svg.push_str(&format!(
            r#"<text x="18" y="{:.1}" text-anchor="middle" font-size="12" fill="{txt_c}" transform="rotate(-90 18 {:.1})">{}</text>"#,
            mt + ph * 0.5,
            mt + ph * 0.5,
            xml_esc(&payload.ylabel)
        ));
    }

    // Legend (if > 1 series)
    if payload.series.len() > 1 {
        let mut lx = ml + 8.0;
        let ly = mt + ph + 44.0;
        for (si, s) in payload.series.iter().take(6).enumerate() {
            let color = palette[si % palette.len()];
            svg.push_str(&format!(r#"<rect x="{lx:.1}" y="{:.1}" width="11" height="11" rx="2" fill="{color}"/>"#, ly - 9.0));
            svg.push_str(&format!(r#"<text x="{:.1}" y="{ly:.1}" font-size="11" fill="{txt_c}">{}</text>"#, lx + 15.0, xml_esc(&s.name)));
            lx += (s.name.len() as f64 * 6.8 + 34.0).min(170.0);
        }
    }

    svg.push_str("</svg>");
    let encoded = url_encode_svg(&svg);
    PythonVizRenderResult {
        library_used: "rust_svg".to_string(),
        reason: "Native Rust Vector SVG Engine (<1 ms, zero external dependencies)".to_string(),
        content_type: "image/svg+xml".to_string(),
        content: format!("data:image/svg+xml;utf8,{encoded}"),
    }
}

fn url_encode_svg(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 256);
    for c in s.chars() {
        match c {
            '#' => out.push_str("%23"),
            '%' => out.push_str("%25"),
            '?' => out.push_str("%3F"),
            '\n' | '\r' => out.push(' '),
            _ => out.push(c),
        }
    }
    out
}

const R_VIZ_DRIVER: &str = r##"
args <- commandArgs(trailingOnly = TRUE)
json_path <- args[1]
out_path  <- args[2]
lines <- readLines(json_path, warn = FALSE)
raw <- paste(lines, collapse = "\n")
if (!requireNamespace("jsonlite", quietly = TRUE)) {
  stop("Please install jsonlite & ggplot2 in R: install.packages(c('jsonlite','ggplot2'))")
}
spec <- jsonlite::fromJSON(raw, simplifyVector = FALSE)
title <- ifelse(is.null(spec$title), "FIRMA Plot (R)", spec$title)
xlab  <- ifelse(is.null(spec$xlabel), "", spec$xlabel)
ylab  <- ifelse(is.null(spec$ylabel), "", spec$ylabel)
kind  <- tolower(ifelse(is.null(spec$kind), "line", spec$kind))
xs    <- unlist(spec$x)
df_list <- list()
for (i in seq_along(spec$series)) {
  s <- spec$series[[i]]
  vals <- as.numeric(unlist(s$values))
  lx <- if (length(xs) >= length(vals)) xs[seq_along(vals)] else as.character(seq_along(vals))
  df_list[[i]] <- data.frame(x = factor(lx, levels = unique(lx)), y = vals, series = s$name, stringsAsFactors = FALSE)
}
df <- do.call(rbind, df_list)
if (requireNamespace("ggplot2", quietly = TRUE)) {
  library(ggplot2)
  p <- ggplot(df, aes(x = x, y = y, color = series, fill = series, group = series))
  if (kind == "bar") {
    p <- p + geom_col(position = "dodge", width = 0.72)
  } else if (kind == "stacked") {
    p <- p + geom_col(position = "stack", width = 0.72)
  } else if (kind == "scatter") {
    p <- p + geom_point(size = 3)
  } else {
    p <- p + geom_line(linewidth = 1.1) + geom_point(size = 2.4)
  }
  p <- p + labs(title = title, x = xlab, y = ylab) + theme_minimal(base_size = 13) +
       theme(plot.title = element_text(face = "bold", hjust = 0.5), axis.text.x = element_text(angle = 25, hjust = 1))
  ggsave(out_path, plot = p, width = 9.2, height = 5.4, dpi = 220, bg = "white")
} else {
  png(out_path, width = 1400, height = 840, res = 160)
  plot(df$y, type = "b", col = "#005EB8", lwd = 2, main = title, xlab = xlab, ylab = ylab)
  grid()
  dev.off()
}
"##;

fn probe_python_env_cached() -> Option<(String, String, Vec<PythonVizLibInfo>)> {
    let lock = CACHED_PY.get_or_init(|| Mutex::new(None));
    let mut guard = lock.lock().unwrap();
    if let Some(ref cached) = *guard {
        return cached.clone();
    }
    let fresh = probe_python_env();
    *guard = Some(fresh.clone());
    fresh
}

fn clear_python_env_cache() {
    if let Some(lock) = CACHED_PY.get() {
        if let Ok(mut guard) = lock.lock() {
            *guard = None;
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PythonInstallResult {
    pub ok: bool,
    pub lib_id: String,
    pub message: String,
}

const ALLOWED_PY_VIZ_PACKAGES: &[&str] = &["matplotlib", "seaborn", "plotly", "bokeh", "pygal"];

#[tauri::command]
pub async fn refresh_python_viz_status() -> PythonVizStatus {
    tauri::async_runtime::spawn_blocking(|| {
        clear_python_env_cache();
        check_python_matplotlib_sync()
    })
    .await
    .unwrap_or_else(|_| PythonVizStatus {
        available: true,
        python_cmd: String::new(),
        python_version: String::new(),
        matplotlib_version: String::new(),
        libraries: vec![],
        message: "Rust Native SVG ready".to_string(),
    })
}

#[tauri::command]
pub async fn install_python_viz_library(lib_id: String) -> Result<PythonInstallResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let lower = lib_id.trim().to_ascii_lowercase();
        let packages: Vec<&str> = if lower == "all" {
            ALLOWED_PY_VIZ_PACKAGES.to_vec()
        } else if let Some(&pkg) = ALLOWED_PY_VIZ_PACKAGES.iter().find(|&&p| p == lower) {
            vec![pkg]
        } else {
            return Err(format!("Unsupported Python visualization library '{lib_id}'"));
        };

        let Some((py_exe, _, _)) = probe_python_env_cached() else {
            return Err(
                "Python was not found on this system. Download Python from https://www.python.org/downloads/ (check 'Add python.exe to PATH'), then click Re-Scan."
                    .to_string(),
            );
        };

        let mut args = vec!["-m", "pip", "install", "--user"];
        args.extend(packages.iter().copied());
        let output = make_cmd(&py_exe)
            .args(&args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .map_err(|e| format!("Failed to run pip install: {e}"))?;

        clear_python_env_cache();
        if output.status.success() {
            Ok(PythonInstallResult {
                ok: true,
                lib_id,
                message: format!("Installed {} via pip.", packages.join(", ")),
            })
        } else {
            let err_txt = String::from_utf8_lossy(&output.stderr);
            let tail = err_txt.lines().rev().take(3).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join(" | ");
            Err(format!("pip install failed: {tail}"))
        }
    })
    .await
    .map_err(|e| format!("Python install task error: {e}"))?
}

#[tauri::command]
pub async fn uninstall_python_viz_library(lib_id: String) -> Result<PythonInstallResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let lower = lib_id.trim().to_ascii_lowercase();
        let Some(&pkg) = ALLOWED_PY_VIZ_PACKAGES.iter().find(|&&p| p == lower) else {
            return Err(format!("Unsupported Python visualization library '{lib_id}'"));
        };
        let Some((py_exe, _, _)) = probe_python_env_cached() else {
            return Err("Python not found on system.".to_string());
        };
        let output = make_cmd(&py_exe)
            .args(["-m", "pip", "uninstall", "-y", pkg])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .map_err(|e| format!("Failed to run pip uninstall: {e}"))?;

        clear_python_env_cache();
        if output.status.success() {
            Ok(PythonInstallResult {
                ok: true,
                lib_id,
                message: format!("Removed {pkg} via pip."),
            })
        } else {
            let err_txt = String::from_utf8_lossy(&output.stderr);
            Err(format!("pip uninstall failed: {}", err_txt.trim()))
        }
    })
    .await
    .map_err(|e| format!("Python uninstall task error: {e}"))?
}

fn find_rscript_cached() -> Option<(String, String, bool)> {
    CACHED_R.get_or_init(find_rscript).clone()
}

#[tauri::command]
pub async fn check_python_matplotlib() -> PythonVizStatus {
    tauri::async_runtime::spawn_blocking(check_python_matplotlib_sync)
        .await
        .unwrap_or_else(|_| PythonVizStatus {
            available: true,
            python_cmd: String::new(),
            python_version: String::new(),
            matplotlib_version: String::new(),
            libraries: vec![],
            message: "Rust Native SVG ready".to_string(),
        })
}

fn check_python_matplotlib_sync() -> PythonVizStatus {
    let r_info = find_rscript_cached();
    let rust_lib = PythonVizLibInfo {
        id: "rust_svg".to_string(),
        name: "Rust Native SVG".to_string(),
        installed: true,
        version: "built-in".to_string(),
        best_for: "Zero-dependency <1 ms proportional vector SVG".to_string(),
    };
    let r_lib = match &r_info {
        Some((_, rver, has_gg)) => PythonVizLibInfo {
            id: "r_ggplot2".to_string(),
            name: if *has_gg { "R (ggplot2)".to_string() } else { "R (Base)".to_string() },
            installed: true,
            version: rver.clone(),
            best_for: "Grammar of Graphics statistical publication charts".to_string(),
        },
        None => PythonVizLibInfo {
            id: "r_ggplot2".to_string(),
            name: "R (ggplot2)".to_string(),
            installed: false,
            version: String::new(),
            best_for: "Grammar of Graphics statistical charts (install R + ggplot2)".to_string(),
        },
    };

    match probe_python_env_cached() {
        Some((exe, py_ver, mut libs)) => {
            libs.insert(0, rust_lib);
            libs.push(r_lib);
            let installed_names: Vec<String> = libs
                .iter()
                .filter(|l| l.installed)
                .map(|l| format!("{} {}", l.name, l.version))
                .collect();
            let mpl_ver = libs
                .iter()
                .find(|l| l.id == "matplotlib" && l.installed)
                .map(|l| l.version.clone())
                .unwrap_or_default();
            PythonVizStatus {
                available: true,
                python_cmd: exe,
                python_version: py_ver.clone(),
                matplotlib_version: mpl_ver,
                libraries: libs,
                message: format!("Ready: {}", installed_names.join(", ")),
            }
        }
        None => PythonVizStatus {
            available: true,
            python_cmd: String::new(),
            python_version: String::new(),
            matplotlib_version: String::new(),
            libraries: vec![rust_lib, r_lib],
            message: "Rust Native SVG ready (Python/R optional)".to_string(),
        },
    }
}

const PYTHON_VIZ_DRIVER: &str = r##"
import sys, json, io, base64, math, os, tempfile, webbrowser

mode = sys.argv[1]      # "window" | "render" | "save"
json_path = sys.argv[2]
out_path = sys.argv[3] if len(sys.argv) > 3 else ""

with open(json_path, "r", encoding="utf-8") as f:
    spec = json.load(f)

req_lib = (spec.get("library") or "auto").lower()
theme = (spec.get("theme") or "publication").lower()
dpi = int(spec.get("dpi") or 200)
kind = (spec.get("kind") or "line").lower()
title = spec.get("title") or "FIRMA Studio Plot"
xlabel = spec.get("xlabel") or ""
ylabel = spec.get("ylabel") or ""
x_labels = [str(v) for v in (spec.get("x") or [])]
series = spec.get("series") or []

def has_mod(name):
    try:
        __import__(name)
        return True
    except Exception:
        return False

avail = {m: has_mod(m) for m in ("matplotlib", "seaborn", "plotly", "bokeh", "pygal")}

def safe_vals(vals):
    out = []
    for v in vals:
        try:
            fv = float(v)
            out.append(fv if math.isfinite(fv) else 0.0)
        except Exception:
            out.append(0.0)
    return out

n_pts = max([len(x_labels)] + [len(s.get("values") or []) for s in series] + [0])
if not x_labels:
    x_labels = [str(i + 1) for i in range(n_pts)]

# Smart Auto-Selection based on chart semantics, data size, and export/window mode
def pick_library():
    if mode == "save":
        # Vector PDF/EPS/300 DPI PNG export always uses Seaborn or Matplotlib
        if req_lib == "seaborn" and avail["seaborn"]:
            return "seaborn", "Seaborn selected for high-DPI publication export"
        if avail["matplotlib"]:
            return "matplotlib", "Matplotlib selected for 300 DPI publication export"
    if req_lib != "auto" and avail.get(req_lib):
        return req_lib, f"User selected {req_lib.capitalize()}"
    # Auto-routing rules
    if kind in ("heatmap", "histogram", "scatter") and avail["seaborn"]:
        return "seaborn", f"Auto-selected Seaborn (best for statistical {kind} visualization)"
    if kind == "surface3d" and avail["plotly"]:
        return "plotly", "Auto-selected Plotly (best for interactive 3D surface)"
    if kind == "pie" and avail["pygal"] and mode != "window":
        return "pygal", "Auto-selected Pygal (best for crisp interactive vector SVG pie chart)"
    if kind in ("line", "area", "step") and len(series) >= 3 and n_pts >= 12 and avail["bokeh"] and mode != "window":
        return "bokeh", "Auto-selected Bokeh (best for interactive multi-series time-series zoom/pan)"
    if len(series) >= 4 and avail["plotly"] and mode != "window":
        return "plotly", "Auto-selected Plotly (best for rich multi-series interactive inspection)"
    if kind == "bar" and len(series) <= 2 and n_pts <= 15 and avail["pygal"] and mode != "window":
        return "pygal", "Auto-selected Pygal (best for crisp vector SVG bar presentation)"
    if avail["seaborn"] and theme == "seaborn":
        return "seaborn", "Auto-selected Seaborn (matches Seaborn theme)"
    if avail["matplotlib"]:
        return "matplotlib", f"Auto-selected Matplotlib (reliable publication-grade {kind} engine)"
    for fb in ("seaborn", "plotly", "bokeh", "pygal"):
        if avail[fb]:
            return fb, f"Fallback to available library: {fb.capitalize()}"
    raise RuntimeError("No Python visualization library installed. Run: pip install matplotlib seaborn plotly bokeh pygal")

lib, reason = pick_library()

# Theme palettes
if theme == "dark":
    palette = ["#38bdf8", "#fb923c", "#4ade80", "#f87171", "#c084fc", "#2dd4bf", "#facc15", "#f472b6"]
    fig_bg, ax_bg, grid_c, txt_c = "#1e2024", "#24272c", "#3a3f47", "#e5e7eb"
elif theme == "pertamina":
    palette = ["#005EB8", "#E31937", "#78BE20", "#00857D", "#F59E0B", "#6366F1", "#EC4899", "#475569"]
    fig_bg, ax_bg, grid_c, txt_c = "#ffffff", "#fafbfc", "#dce3ea", "#1e293b"
elif theme == "seaborn":
    palette = ["#2b6c8a", "#dd8452", "#55a868", "#c44e52", "#8172b3", "#937860", "#da8bc3", "#8c8c8c"]
    fig_bg, ax_bg, grid_c, txt_c = "#ffffff", "#eaeaf2", "#ffffff", "#262626"
else:
    palette = ["#1f5f7a", "#c2410c", "#2f7d32", "#b91c1c", "#6d28d9", "#0f766e", "#b45309", "#334155"]
    fig_bg, ax_bg, grid_c, txt_c = "#ffffff", "#ffffff", "#d8dee4", "#111827"

def render_plotly():
    import plotly.graph_objects as go
    import plotly.io as pio
    fig = go.Figure()
    if kind == "pie" and series:
        fig.add_trace(go.Pie(labels=x_labels, values=[max(0.0, v) for v in safe_vals(series[0].get("values") or [])], hole=0.32, marker=dict(colors=palette)))
    elif kind == "heatmap" and series:
        z = [safe_vals(s.get("values") or []) for s in series]
        fig.add_trace(go.Heatmap(z=z, x=x_labels, y=[s.get("name", f"R{i+1}") for i, s in enumerate(series)], colorscale="Viridis"))
    elif kind == "histogram" and series:
        all_v = []
        for s in series:
            all_v.extend(safe_vals(s.get("values") or []))
        fig.add_trace(go.Histogram(x=all_v, marker_color=palette[0]))
    else:
        for idx, s in enumerate(series):
            vals = safe_vals(s.get("values") or [])
            c = palette[idx % len(palette)]
            name = s.get("name", f"Series {idx+1}")
            if kind in ("bar", "stacked"):
                fig.add_trace(go.Bar(x=x_labels[:len(vals)], y=vals, name=name, marker_color=c))
            elif kind == "scatter":
                fig.add_trace(go.Scatter(x=x_labels[:len(vals)], y=vals, mode="markers", name=name, marker=dict(size=9, color=c)))
            elif kind == "area":
                fig.add_trace(go.Scatter(x=x_labels[:len(vals)], y=vals, mode="lines", fill="tozeroy", name=name, line=dict(color=c, width=2.2)))
            elif kind == "step":
                fig.add_trace(go.Scatter(x=x_labels[:len(vals)], y=vals, mode="lines", line_shape="hv", name=name, line=dict(color=c, width=2.2)))
            else:
                fig.add_trace(go.Scatter(x=x_labels[:len(vals)], y=vals, mode="lines+markers", name=name, line=dict(color=c, width=2.3)))
    fig.update_layout(
        title=title,
        xaxis_title=xlabel,
        yaxis_title=ylabel,
        barmode="stack" if kind == "stacked" else "group",
        template="plotly_dark" if theme == "dark" else "plotly_white",
        paper_bgcolor=fig_bg,
        plot_bgcolor=ax_bg,
        font=dict(family="Segoe UI, sans-serif", color=txt_c),
        margin=dict(t=56, r=28, b=52, l=60),
    )
    html = pio.to_html(fig, full_html=True, include_plotlyjs=True)
    if mode == "window":
        p = os.path.join(tempfile.gettempdir(), f"firma_plotly_{os.getpid()}.html")
        with open(p, "w", encoding="utf-8") as fh:
            fh.write(html)
        webbrowser.open(f"file:///{p.replace(os.sep, '/')}")
        return
    return {"library_used": "plotly", "reason": reason, "content_type": "text/html", "content": html}

def render_bokeh():
    from bokeh.plotting import figure
    from bokeh.embed import file_html
    from bokeh.resources import INLINE
    from bokeh.models import HoverTool
    use_cats = 0 < len(x_labels) <= 45 and len(set(x_labels)) == len(x_labels)
    fig_kw = dict(
        title=title,
        x_axis_label=xlabel,
        y_axis_label=ylabel,
        sizing_mode="stretch_both",
        height=460,
        tools="pan,wheel_zoom,box_zoom,reset,save",
        background_fill_color=ax_bg,
        border_fill_color=fig_bg,
    )
    if use_cats:
        fig_kw["x_range"] = list(x_labels)
    p = figure(**fig_kw)
    p.title.text_color = txt_c
    p.xaxis.axis_label_text_color = txt_c
    p.yaxis.axis_label_text_color = txt_c
    p.xaxis.major_label_text_color = txt_c
    p.yaxis.major_label_text_color = txt_c
    if use_cats and any(len(s) > 6 for s in x_labels):
        p.xaxis.major_label_orientation = 0.55

    for idx, s in enumerate(series):
        vals = safe_vals(s.get("values") or [])
        xs = x_labels[:len(vals)] if use_cats else list(range(len(vals)))
        c = palette[idx % len(palette)]
        name = s.get("name", f"Series {idx+1}")
        if kind in ("bar", "stacked"):
            p.vbar(x=xs, top=vals, width=0.65 / max(1, len(series)), color=c, legend_label=name, alpha=0.9)
        elif kind == "scatter":
            p.scatter(xs, vals, size=9, color=c, legend_label=name, alpha=0.88)
        elif kind == "step":
            p.step(xs, vals, line_width=2.4, color=c, legend_label=name, mode="center")
        else:
            p.line(xs, vals, line_width=2.4, color=c, legend_label=name)
            if len(vals) <= 40:
                p.scatter(xs, vals, size=6, color=c)
    y_field = "@top{0.000}" if kind in ("bar", "stacked") else "@y{0.000}"
    p.add_tools(HoverTool(tooltips=[("X", "@x"), ("Y", y_field)]))
    if len(series) > 1:
        p.legend.click_policy = "hide"
        p.legend.background_fill_color = fig_bg
        p.legend.label_text_color = txt_c
    html = file_html(p, INLINE, title=f"FIRMA Bokeh - {title}")
    if mode == "window":
        path = os.path.join(tempfile.gettempdir(), f"firma_bokeh_{os.getpid()}.html")
        with open(path, "w", encoding="utf-8") as fh:
            fh.write(html)
        webbrowser.open(f"file:///{path.replace(os.sep, '/')}")
        return
    return {"library_used": "bokeh", "reason": reason, "content_type": "text/html", "content": html}

def render_pygal():
    import pygal
    from pygal.style import Style
    st = Style(
        background=fig_bg,
        plot_background=ax_bg,
        foreground=txt_c,
        foreground_strong=txt_c,
        foreground_subtle=grid_c,
        colors=tuple(palette),
        font_family="Segoe UI, sans-serif",
        title_font_size=18,
        label_font_size=12,
        legend_font_size=12,
    )
    if kind == "pie":
        chart = pygal.Pie(style=st, inner_radius=0.35, title=title, print_values=True)
        if series:
            vals = safe_vals(series[0].get("values") or [])
            for lbl, v in zip(x_labels, vals):
                chart.add(lbl, max(0.0, v))
    elif kind == "stacked":
        chart = pygal.StackedBar(style=st, title=title, x_title=xlabel, y_title=ylabel, x_label_rotation=25)
        chart.x_labels = x_labels
        for s in series:
            chart.add(s.get("name", "Series"), safe_vals(s.get("values") or []))
    elif kind == "bar":
        chart = pygal.Bar(style=st, title=title, x_title=xlabel, y_title=ylabel, x_label_rotation=25)
        chart.x_labels = x_labels
        for s in series:
            chart.add(s.get("name", "Series"), safe_vals(s.get("values") or []))
    elif kind == "area":
        chart = pygal.Line(style=st, fill=True, title=title, x_title=xlabel, y_title=ylabel, x_label_rotation=20)
        chart.x_labels = x_labels
        for s in series:
            chart.add(s.get("name", "Series"), safe_vals(s.get("values") or []))
    else:
        chart = pygal.Line(style=st, title=title, x_title=xlabel, y_title=ylabel, x_label_rotation=20)
        chart.x_labels = x_labels
        for s in series:
            chart.add(s.get("name", "Series"), safe_vals(s.get("values") or []))
    svg_bytes = chart.render()
    if mode == "window":
        path = os.path.join(tempfile.gettempdir(), f"firma_pygal_{os.getpid()}.svg")
        with open(path, "wb") as fh:
            fh.write(svg_bytes)
        webbrowser.open(f"file:///{path.replace(os.sep, '/')}")
        return
    b64 = base64.b64encode(svg_bytes).decode("ascii")
    return {"library_used": "pygal", "reason": reason, "content_type": "image/svg+xml", "content": f"data:image/svg+xml;base64,{b64}"}

def render_matplotlib_or_seaborn(use_sns):
    import matplotlib
    if mode in ("render", "save"):
        matplotlib.use("Agg")
    import matplotlib.pyplot as plt
    if use_sns:
        import seaborn as sns
        sns.set_theme(style="darkgrid" if theme == "seaborn" else ("dark" if theme == "dark" else "whitegrid"), palette=palette)
    elif theme == "dark":
        plt.style.use("dark_background")
    else:
        plt.style.use("default")

    plt.rcParams["font.family"] = "sans-serif"
    req_font = spec.get("font_family") or "Times New Roman"
    if "times" in req_font.lower() or "georgia" in req_font.lower():
        plt.rcParams["font.family"] = "serif"
        plt.rcParams["font.serif"] = [req_font, "Times New Roman", "DejaVu Serif"]
    else:
        plt.rcParams["font.sans-serif"] = [req_font, "Segoe UI", "Arial", "DejaVu Sans"]
    title_sz = float(spec.get("title_size") or 14)
    axis_sz = float(spec.get("axis_size") or 12)
    tick_sz = float(spec.get("tick_size") or 10.5)
    grid_on = bool(spec.get("grid_on", True))
    box_on = bool(spec.get("box_on", True))
    show_leg = bool(spec.get("show_legend", True))
    lw = float(spec.get("line_width") or 2.2)

    fig, ax = plt.subplots(figsize=(9.2, 5.4), dpi=dpi if mode != "window" else 115)
    fig.patch.set_facecolor(fig_bg)
    ax.set_facecolor(ax_bg)

    if mode == "window":
        try:
            tag = "Seaborn" if use_sns else "Matplotlib"
            fig.canvas.manager.set_window_title(f"FIRMA Studio ({tag}) — {title}")
        except Exception:
            pass

    x_idx = list(range(len(x_labels)))
    if not series:
        ax.text(0.5, 0.5, "No plottable data yet — run Solve (F5) first",
                ha="center", va="center", transform=ax.transAxes, color=txt_c, fontsize=11)
    elif kind == "pie":
        vals = [max(0.0, v) for v in safe_vals(series[0].get("values") or [])]
        ax.pie(vals, labels=x_labels[:len(vals)], autopct="%1.1f%%", startangle=140,
               colors=[palette[i % len(palette)] for i in range(len(vals))],
               wedgeprops={"linewidth": 1, "edgecolor": fig_bg})
        ax.axis("equal")
    elif kind == "histogram":
        all_v = []
        for s in series:
            all_v.extend(safe_vals(s.get("values") or []))
        if use_sns:
            import seaborn as sns
            sns.histplot(all_v, kde=True, color=palette[0], ax=ax)
        else:
            ax.hist(all_v, bins=min(24, max(6, int(math.sqrt(max(len(all_v), 1))))), color=palette[0], alpha=0.85, edgecolor=fig_bg)
    elif kind == "heatmap":
        mat = [safe_vals(s.get("values") or []) for s in series]
        if use_sns:
            import seaborn as sns
            sns.heatmap(mat, ax=ax, cmap="viridis", annot=(len(mat) <= 10 and len(mat[0]) <= 10),
                        fmt=".2f", xticklabels=x_labels[:len(mat[0])],
                        yticklabels=[s.get("name", f"R{i+1}") for i, s in enumerate(series)])
        else:
            im = ax.imshow(mat, aspect="auto", cmap="viridis")
            fig.colorbar(im, ax=ax)
            ax.set_yticks(range(len(series)))
            ax.set_yticklabels([s.get("name", f"R{i+1}") for i, s in enumerate(series)])
    elif kind == "stacked":
        bottoms = [0.0] * len(x_idx)
        for idx, s in enumerate(series):
            vals = safe_vals(s.get("values") or [])[:len(x_idx)]
            if len(vals) < len(x_idx):
                vals += [0.0] * (len(x_idx) - len(vals))
            ax.bar(x_idx, vals, bottom=bottoms, label=s.get("name", f"Series {idx+1}"),
                   color=palette[idx % len(palette)], width=0.72, edgecolor=fig_bg, linewidth=0.4)
            bottoms = [b + v for b, v in zip(bottoms, vals)]
    elif kind == "bar":
        k = max(1, len(series))
        w = 0.78 / k
        for idx, s in enumerate(series):
            vals = safe_vals(s.get("values") or [])[:len(x_idx)]
            offs = [xi - 0.39 + (idx + 0.5) * w for xi in range(len(vals))]
            bars = ax.bar(offs, vals, width=w * 0.94, label=s.get("name", f"Series {idx+1}"),
                          color=palette[idx % len(palette)], edgecolor=fig_bg, linewidth=0.4)
            if k == 1 and len(vals) <= 14:
                for b in bars:
                    h = b.get_height()
                    ax.annotate(f"{h:.2f}", xy=(b.get_x() + b.get_width()/2, h),
                                xytext=(0, 3), textcoords="offset points",
                                ha="center", va="bottom", fontsize=8, color=txt_c)
    elif kind == "area":
        for idx, s in enumerate(series):
            vals = safe_vals(s.get("values") or [])[:len(x_idx)]
            c = palette[idx % len(palette)]
            ax.plot(x_idx[:len(vals)], vals, label=s.get("name", f"Series {idx+1}"), color=c, linewidth=2.0)
            ax.fill_between(x_idx[:len(vals)], vals, alpha=0.22, color=c)
    elif kind == "step":
        for idx, s in enumerate(series):
            vals = safe_vals(s.get("values") or [])[:len(x_idx)]
            ax.step(x_idx[:len(vals)], vals, where="mid", label=s.get("name", f"Series {idx+1}"),
                    color=palette[idx % len(palette)], linewidth=2.1)
    elif kind == "scatter":
        for idx, s in enumerate(series):
            vals = safe_vals(s.get("values") or [])[:len(x_idx)]
            ax.scatter(x_idx[:len(vals)], vals, label=s.get("name", f"Series {idx+1}"),
                       color=palette[idx % len(palette)], s=48, alpha=0.9, edgecolors=fig_bg, linewidths=0.5)
    else:
        markers = ["o", "s", "^", "D", "v", "P", "X", "*"]
        for idx, s in enumerate(series):
            vals = safe_vals(s.get("values") or [])[:len(x_idx)]
            ax.plot(x_idx[:len(vals)], vals, label=s.get("name", f"Series {idx+1}"),
                    color=palette[idx % len(palette)], linewidth=2.2,
                    marker=markers[idx % len(markers)] if len(vals) <= 32 else None,
                    markersize=5.2, markeredgecolor=fig_bg, markeredgewidth=0.6)

    if kind not in ("pie", "histogram", "heatmap"):
        if len(x_labels) > 0:
            step = max(1, len(x_labels) // 14)
            ticks = x_idx[::step]
            ax.set_xticks(ticks)
            rot = 28 if any(len(str(x_labels[i])) > 7 for i in ticks) else 0
            ax.set_xticklabels([str(x_labels[i]) for i in ticks], rotation=rot,
                               ha="right" if rot else "center", fontsize=tick_sz, color=txt_c)
        ax.tick_params(axis="both", labelsize=tick_sz, colors=txt_c)
        if grid_on:
            ax.grid(True, linestyle="--" if theme != "seaborn" else "-", alpha=0.55 if theme != "seaborn" else 0.9, color=grid_c)
            ax.set_axisbelow(True)
        else:
            ax.grid(False)
        ax.spines["top"].set_visible(box_on)
        ax.spines["right"].set_visible(box_on)
        ax.spines["left"].set_visible(True)
        ax.spines["bottom"].set_visible(True)

    ax.set_title(title, fontsize=title_sz, fontweight="bold", pad=12, color=txt_c)
    if xlabel and kind != "pie":
        ax.set_xlabel(xlabel, fontsize=axis_sz, color=txt_c, labelpad=6)
    if ylabel and kind != "pie":
        ax.set_ylabel(ylabel, fontsize=axis_sz, color=txt_c, labelpad=6)
    if show_leg and len(series) > 1 and kind not in ("pie", "heatmap", "histogram"):
        ax.legend(frameon=box_on, facecolor=fig_bg, edgecolor=grid_c, fontsize=max(8, tick_sz - 0.5), loc="best")
    fig.tight_layout()

    if mode == "window":
        plt.show()
        return None
    if mode == "save":
        fig.savefig(out_path, dpi=dpi, facecolor=fig_bg)
        plt.close(fig)
        return {"library_used": "seaborn" if use_sns else "matplotlib", "reason": reason, "content_type": "text/plain", "content": "OK"}
    buf = io.BytesIO()
    fig.savefig(buf, format="png", dpi=dpi, facecolor=fig_bg)
    plt.close(fig)
    b64 = base64.b64encode(buf.getvalue()).decode("ascii")
    return {"library_used": "seaborn" if use_sns else "matplotlib", "reason": reason, "content_type": "image/png", "content": f"data:image/png;base64,{b64}"}

if lib == "plotly":
    res = render_plotly()
elif lib == "bokeh":
    res = render_bokeh()
elif lib == "pygal":
    res = render_pygal()
elif lib == "seaborn":
    res = render_matplotlib_or_seaborn(True)
else:
    res = render_matplotlib_or_seaborn(False)

if res is not None:
    sys.stdout.write(json.dumps(res))
"##;

fn write_temp_driver_and_spec(payload: &MatplotlibPlotPayload) -> Result<(PathBuf, PathBuf), String> {
    let dir = std::env::temp_dir().join("firma_studio_plots");
    std::fs::create_dir_all(&dir).map_err(|e| format!("Could not create temp plot dir: {e}"))?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let script_path = dir.join("firma_pyviz_driver.py");
    std::fs::write(&script_path, PYTHON_VIZ_DRIVER)
        .map_err(|e| format!("Could not write Python viz driver: {e}"))?;
    let json_path = dir.join(format!("plot_{stamp}.json"));
    let json = serde_json::to_string(payload).map_err(|e| e.to_string())?;
    std::fs::write(&json_path, json)
        .map_err(|e| format!("Could not write plot payload: {e}"))?;
    Ok((script_path, json_path))
}

#[tauri::command]
pub async fn open_matplotlib_window(payload: MatplotlibPlotPayload) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let (exe, _, _) = probe_python_env_cached()
            .ok_or_else(|| "Python not found. Install Python + matplotlib/seaborn/plotly/bokeh/pygal".to_string())?;
        let (script_path, json_path) = write_temp_driver_and_spec(&payload)?;
        let mut cmd = make_cmd(&exe);
        cmd.arg(&script_path)
            .arg("window")
            .arg(&json_path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        cmd.spawn()
            .map_err(|e| format!("Failed to launch Python figure window: {e}"))?;
        Ok("Python visualization window opened".to_string())
    })
    .await
    .map_err(|e| format!("Task join error: {e}"))?
}

#[tauri::command]
pub async fn render_matplotlib_image(payload: MatplotlibPlotPayload) -> Result<PythonVizRenderResult, String> {
    tauri::async_runtime::spawn_blocking(move || render_matplotlib_image_sync(payload))
        .await
        .map_err(|e| format!("Task join error: {e}"))?
}

fn render_matplotlib_image_sync(payload: MatplotlibPlotPayload) -> Result<PythonVizRenderResult, String> {
    if payload.library.eq_ignore_ascii_case("rust_svg") {
        return Ok(render_rust_native_svg(&payload));
    }
    if payload.library.eq_ignore_ascii_case("r_ggplot2") {
        let (r_exe, r_ver, has_gg) = find_rscript_cached()
            .ok_or_else(|| "R (Rscript) not found. Install R + ggplot2 & jsonlite, or choose Rust Native SVG / Python.".to_string())?;
        let dir = std::env::temp_dir().join("firma_studio_plots");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let r_script = dir.join("firma_r_driver.R");
        let json_path = dir.join(format!("rplot_{stamp}.json"));
        let png_path = dir.join(format!("rplot_{stamp}.png"));
        std::fs::write(&r_script, R_VIZ_DRIVER).map_err(|e| e.to_string())?;
        std::fs::write(&json_path, serde_json::to_string(&payload).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        let out = make_cmd(&r_exe)
            .arg(&r_script)
            .arg(&json_path)
            .arg(&png_path)
            .output()
            .map_err(|e| format!("Failed to execute Rscript: {e}"))?;
        let _ = std::fs::remove_file(&json_path);
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr);
            return Err(format!("R ggplot2 error: {}", err.trim()));
        }
        let bytes = std::fs::read(&png_path).map_err(|e| e.to_string())?;
        let _ = std::fs::remove_file(&png_path);
        let b64 = simple_b64(&bytes);
        return Ok(PythonVizRenderResult {
            library_used: if has_gg { format!("R ggplot2 ({r_ver})") } else { format!("R base ({r_ver})") },
            reason: "Rendered with embedded R language graphics engine".to_string(),
            content_type: "image/png".to_string(),
            content: format!("data:image/png;base64,{b64}"),
        });
    }
    let Some((exe, _, _)) = probe_python_env_cached() else {
        return Ok(render_rust_native_svg(&payload));
    };
    let (script_path, json_path) = write_temp_driver_and_spec(&payload)?;
    let out = make_cmd(&exe)
        .arg(&script_path)
        .arg("render")
        .arg(&json_path)
        .output()
        .map_err(|e| format!("Failed to run Python visualization engine: {e}"))?;
    let _ = std::fs::remove_file(&json_path);
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(format!("Python viz render error: {}", err.trim()));
    }
    let raw = String::from_utf8_lossy(&out.stdout);
    serde_json::from_str::<PythonVizRenderResult>(raw.trim())
        .map_err(|e| format!("Invalid Python viz output: {e}"))
}

fn simple_b64(data: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((data.len() + 2) / 3 * 4);
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 { TABLE[((n >> 6) & 63) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[(n & 63) as usize] as char } else { '=' });
    }
    out
}

#[tauri::command]
pub async fn export_matplotlib_file(
    payload: MatplotlibPlotPayload,
    output_path: String,
) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let (exe, _, _) = probe_python_env_cached()
            .ok_or_else(|| "Python not found. Install Python + matplotlib".to_string())?;
        let (script_path, json_path) = write_temp_driver_and_spec(&payload)?;
        let out = make_cmd(&exe)
            .arg(&script_path)
            .arg("save")
            .arg(&json_path)
            .arg(&output_path)
            .output()
            .map_err(|e| format!("Failed to run Python export: {e}"))?;
        let _ = std::fs::remove_file(&json_path);
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr);
            return Err(format!("Python export error: {}", err.trim()));
        }
        Ok(output_path)
    })
    .await
    .map_err(|e| format!("Task join error: {e}"))?
}

#[tauri::command]
pub async fn open_undocked_plot_window(
    app: AppHandle,
    plot_id: String,
    title: String,
) -> Result<String, String> {
    let safe_id: String = plot_id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    let seq = UNDOCK_COUNTER.fetch_add(1, Ordering::Relaxed);
    let label = format!("plot-{}-{seq}", if safe_id.is_empty() { "view" } else { &safe_id });
    let url = WebviewUrl::App(PathBuf::from(format!("index.html?undockedPlot={safe_id}")));
    let win_title = if title.trim().is_empty() {
        "FIRMA Studio - Undocked Plot Viewer".to_string()
    } else {
        format!("FIRMA Plot - {}", title.trim())
    };
    WebviewWindowBuilder::new(&app, &label, url)
        .title(&win_title)
        .inner_size(1060.0, 700.0)
        .min_inner_size(640.0, 440.0)
        .resizable(true)
        .center()
        .build()
        .map_err(|e| format!("Failed to open undocked plot window: {e}"))?;
    Ok(label)
}
