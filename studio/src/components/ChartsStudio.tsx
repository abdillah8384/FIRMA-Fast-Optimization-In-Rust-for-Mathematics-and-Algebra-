import React, { useEffect, useMemo, useRef, useState } from "react";
import Plotly from "plotly.js-dist-min";
import { invoke } from "@tauri-apps/api/core";
import { save } from "@tauri-apps/plugin-dialog";
import {
  Activity,
  BarChart3,
  Code2,
  Download,
  ExternalLink,
  FileSpreadsheet,
  Grid,
  Layers,
  Maximize2,
  Sliders,
  SlidersHorizontal,
} from "lucide-react";
import { PreviewResult, SolveResponse, TabularDataset } from "../types";
import { ModelPlots } from "./ModelPlots";
import { saveUndockedPayload, UndockedPlotPayload } from "./UndockedPlotViewer";
import {
  PYTHON_LIB_OPTIONS,
  PythonVizRenderResult,
  PythonVizStatus,
  PyVizCanvas,
} from "./PyVizCanvas";
import { ResizableChartFrame } from "./ResizableChartFrame";
import {
  CopyFigureButton,
  copyImageDataUrlToClipboard,
  DEFAULT_FIGURE_PROPS,
  FigureProperties,
  FigurePropertyEditor,
} from "./FigurePropertyEditor";

interface Props {
  solveResult: SolveResponse | null;
  preview: PreviewResult | null;
  dataset: TabularDataset | null;
  dark: boolean;
}

type ChartMode = "model" | "auto" | "custom" | "spy" | "telemetry";
type PlotType = "bar" | "line" | "area" | "scatter" | "histogram" | "pie" | "heatmap" | "surface3d";

const PALETTE = [
  "#005EB8", "#E31937", "#2f7d32", "#0f766e", "#7c3aed",
  "#c2410c", "#b45309", "#1d4ed8", "#be185d", "#475569",
];

export const ChartsStudio: React.FC<Props> = ({ solveResult, preview, dataset, dark }) => {
  const plotDivRef = useRef<HTMLDivElement>(null);
  const [mode, setMode] = useState<ChartMode>("auto");
  const [engine, setEngine] = useState<"plotly" | "matplotlib">("plotly");
  const [pyLib, setPyLib] = useState<string>("auto");
  const [mplTheme, setMplTheme] = useState<string>("publication");
  const [pyStatus, setPyStatus] = useState<PythonVizStatus | null>(null);
  const [pyResult, setPyResult] = useState<PythonVizRenderResult | null>(null);
  const [loadingMpl, setLoadingMpl] = useState(false);
  const [mplError, setMplError] = useState<string | null>(null);
  const [showFigProps, setShowFigProps] = useState(false);
  const [figProps, setFigProps] = useState<FigureProperties>({ ...DEFAULT_FIGURE_PROPS });

  const modelPlots = solveResult?.plots ?? preview?.plots ?? [];
  const hasModelPlots = modelPlots.length > 0;
  useEffect(() => {
    if (hasModelPlots) setMode("model");
  }, [hasModelPlots]);

  useEffect(() => {
    invoke<PythonVizStatus>("check_python_matplotlib")
      .then(setPyStatus)
      .catch(() => {});
  }, []);

  // Custom chart builder state
  const [dataSource, setDataSource] = useState<"solution" | "dataset">("solution");
  const [plotType, setPlotType] = useState<PlotType>("bar");
  const [selectedBaseVar, setSelectedBaseVar] = useState<string>("");
  const [xCol, setXCol] = useState<string>("");
  const [yCol, setYCol] = useState<string>("");
  const [chartTitle, setChartTitle] = useState<string>("");

  const baseVarGroups = useMemo(() => {
    if (!solveResult) return [];
    const groups = new Map<string, typeof solveResult.var_solutions>();
    for (const v of solveResult.var_solutions) {
      if (v.base_name.startsWith("_")) continue;
      if (!groups.has(v.base_name)) groups.set(v.base_name, []);
      groups.get(v.base_name)!.push(v);
    }
    return Array.from(groups.entries());
  }, [solveResult]);

  useEffect(() => {
    if (baseVarGroups.length > 0 && !selectedBaseVar) {
      setSelectedBaseVar(baseVarGroups[0][0]);
    }
  }, [baseVarGroups]);

  useEffect(() => {
    if (dataset && dataset.headers.length > 0) {
      if (!xCol) setXCol(dataset.headers[0]);
      if (!yCol) {
        const firstNum = dataset.column_stats.find((s) => s.is_numeric)?.name;
        setYCol(firstNum || dataset.headers[Math.min(1, dataset.headers.length - 1)]);
      }
    }
  }, [dataset]);

  const { traces, layout, pySpec } = useMemo(() => {
    const bgPaper = dark ? "#1e2024" : "#ffffff";
    const bgPlot = dark ? "#1e2024" : "#ffffff";
    const textColor = dark ? "#e5e7eb" : "#1e293b";
    const gridColor = dark ? "rgba(229,231,235,0.10)" : "rgba(30,41,59,0.09)";

    const baseLayout: Partial<Plotly.Layout> = {
      paper_bgcolor: bgPaper,
      plot_bgcolor: bgPlot,
      font: { family: "Inter, Segoe UI, sans-serif", color: textColor, size: 12 },
      margin: { t: 54, r: 28, b: 56, l: 64 },
      xaxis: { gridcolor: gridColor, zerolinecolor: gridColor },
      yaxis: { gridcolor: gridColor, zerolinecolor: gridColor },
      legend: { orientation: "h", y: -0.2, x: 0 },
      autosize: true,
    };

    const emptySpec = { title: "FIRMA Chart", xlabel: "", ylabel: "", kind: "line", x: [] as string[], series: [] as { name: string; values: number[] }[] };

    // 1. Matrix Sparsity Spy(A)
    if (mode === "spy") {
      const sp = preview?.sparsity;
      if (!sp || sp.spy_points.length === 0) {
        return {
          traces: [],
          layout: { ...baseLayout, title: { text: "Matrix Sparsity Spy(A) — No linear constraints yet" } },
          pySpec: { ...emptySpec, title: "Matrix Sparsity Spy(A)" },
        };
      }
      const tr: Plotly.Data = {
        type: "scatter",
        mode: "markers",
        x: sp.spy_points.map((p) => p.col + 1),
        y: sp.spy_points.map((p) => p.row + 1),
        text: sp.spy_points.map((p) => `Row ${p.row + 1}, Col ${p.col + 1}<br>a = ${p.val.toFixed(4)}`),
        hoverinfo: "text",
        marker: {
          size: 7,
          color: sp.spy_points.map((p) => Math.log10(Math.abs(p.val) + 1e-12)),
          colorscale: "Viridis",
          showscale: true,
          colorbar: { title: "log₁₀|aᵢⱼ|" },
        },
      };
      const titleText = `Jacobian / Constraint Matrix Spy(A) — ${sp.n_rows}×${sp.n_cols} (NNZ: ${sp.nnz}, Density: ${(sp.density * 100).toFixed(2)}%)`;
      return {
        traces: [tr],
        layout: {
          ...baseLayout,
          title: { text: titleText },
          xaxis: { ...baseLayout.xaxis, title: "Decision Variable Column j" },
          yaxis: { ...baseLayout.yaxis, title: "Constraint Row i", autorange: "reversed" as const },
        },
        pySpec: {
          title: titleText,
          xlabel: "Decision Variable Column j",
          ylabel: "Constraint Row i",
          kind: "scatter",
          x: sp.spy_points.map((p) => String(p.col + 1)),
          series: [{ name: "Row", values: sp.spy_points.map((p) => p.row + 1) }],
        },
      };
    }

    // 2. Solver & Bridge Convergence Telemetry
    if (mode === "telemetry") {
      const tel = solveResult?.telemetry || [];
      if (tel.length === 0) {
        return {
          traces: [],
          layout: { ...baseLayout, title: { text: "Solver Telemetry — Run a solve to inspect convergence" } },
          pySpec: { ...emptySpec, title: "Solver Telemetry" },
        };
      }
      const hasConeViol = tel.some((t) => t.cone_violation > 0);
      const tList: Plotly.Data[] = [
        {
          type: "scatter",
          mode: "lines+markers",
          name: "Primal Objective Bound",
          x: tel.map((t) => t.iteration),
          y: tel.map((t) => t.primal_bound),
          line: { color: "#005EB8", width: 2.5 },
          marker: { size: 7 },
        },
      ];
      const pySeries = [{ name: "Primal Bound", values: tel.map((t) => t.primal_bound) }];
      if (!hasConeViol) {
        tList.push({
          type: "scatter",
          mode: "lines+markers",
          name: "Dual Bound",
          x: tel.map((t) => t.iteration),
          y: tel.map((t) => t.dual_bound),
          line: { color: "#2f7d32", width: 2, dash: "dash" },
        });
        pySeries.push({ name: "Dual Bound", values: tel.map((t) => t.dual_bound) });
      } else {
        tList.push({
          type: "scatter",
          mode: "lines+markers",
          name: "Max SOC Cone Violation",
          yaxis: "y2",
          x: tel.map((t) => t.iteration),
          y: tel.map((t) => Math.max(t.cone_violation, 1e-12)),
          line: { color: "#E31937", width: 2.5 },
          marker: { size: 7, symbol: "diamond" },
        });
      }
      const titleText = solveResult?.bridge_used
        ? `Outer-Approximation Convergence (${solveResult.bridge_used})`
        : `Solver Telemetry (${solveResult?.solver_used})`;
      return {
        traces: tList,
        layout: {
          ...baseLayout,
          title: { text: titleText },
          xaxis: { ...baseLayout.xaxis, title: "Iteration / Cut / B&B Node" },
          yaxis: { ...baseLayout.yaxis, title: "Objective Value" },
          ...(hasConeViol
            ? {
                yaxis2: {
                  title: "SOC Cone Violation (log)",
                  overlaying: "y",
                  side: "right",
                  type: "log",
                  gridcolor: "transparent",
                },
              }
            : {}),
        },
        pySpec: {
          title: titleText,
          xlabel: "Iteration / Node",
          ylabel: "Objective Value",
          kind: "line",
          x: tel.map((t) => String(t.iteration)),
          series: pySeries,
        },
      };
    }

    // 3. Auto Smart Solution Plot
    if (mode === "auto") {
      if (!solveResult || solveResult.var_solutions.length === 0) {
        if (dataset && dataset.headers.length >= 2) {
          const numCols = dataset.column_stats.filter((c) => c.is_numeric).slice(0, 3);
          const xVals = dataset.rows.map((r) => String(r[0]));
          const dsTraces: Plotly.Data[] = numCols.map((col, idx) => {
            const ci = dataset.headers.indexOf(col.name);
            return {
              type: "scatter",
              mode: "lines+markers",
              name: col.name,
              x: xVals,
              y: dataset.rows.map((r) => parseFloat((r[ci] || "0").replace(/,/g, "")) || 0),
              line: { color: PALETTE[idx % PALETTE.length], width: 2.5 },
            };
          });
          const titleText = `Dataset Preview — ${dataset.file_name} (${dataset.active_sheet})`;
          return {
            traces: dsTraces,
            layout: {
              ...baseLayout,
              title: { text: titleText },
              xaxis: { ...baseLayout.xaxis, title: dataset.headers[0] },
              yaxis: { ...baseLayout.yaxis, title: "Value" },
            },
            pySpec: {
              title: titleText,
              xlabel: dataset.headers[0],
              ylabel: "Value",
              kind: "line",
              x: xVals,
              series: numCols.map((col) => {
                const ci = dataset.headers.indexOf(col.name);
                return {
                  name: col.name,
                  values: dataset.rows.map((r) => parseFloat((r[ci] || "0").replace(/,/g, "")) || 0),
                };
              }),
            },
          };
        }
        return {
          traces: [],
          layout: {
            ...baseLayout,
            title: { text: "Click 'Run (F5)' or Import CSV/Excel to visualize interactive charts" },
          },
          pySpec: emptySpec,
        };
      }

      const activeGroup = baseVarGroups.find(([k]) => k === selectedBaseVar) || baseVarGroups[0];
      if (!activeGroup) return { traces: [], layout: baseLayout, pySpec: emptySpec };
      const [varName, items] = activeGroup;

      if (items[0].indices.length === 2) {
        const rSet = Array.from(new Set(items.map((v) => v.indices[0])));
        const cSet = Array.from(new Set(items.map((v) => v.indices[1])));
        const isSquareNumeric =
          rSet.length === cSet.length &&
          rSet.every((x) => !isNaN(Number(x))) &&
          cSet.every((x) => !isNaN(Number(x))) &&
          solveResult.model_class === "SDP";

        if (isSquareNumeric) {
          const z = rSet.map((r) =>
            cSet.map((c) => {
              const found =
                items.find((v) => v.indices[0] === r && v.indices[1] === c) ||
                items.find((v) => v.indices[0] === c && v.indices[1] === r);
              return found ? found.value : 0;
            })
          );
          const titleText = `Optimal Symmetric PSD Matrix ${varName} (Obj = ${solveResult.objective?.toFixed(4)})`;
          return {
            traces: [
              {
                type: "heatmap",
                z,
                x: cSet.map((c) => `Col ${c}`),
                y: rSet.map((r) => `Row ${r}`),
                colorscale: "Portland",
              } as Plotly.Data,
            ],
            layout: { ...baseLayout, title: { text: titleText } },
            pySpec: {
              title: titleText,
              xlabel: "Column",
              ylabel: "Row",
              kind: "heatmap",
              x: cSet.map((c) => `Col ${c}`),
              series: rSet.map((r, ri) => ({ name: `Row ${r}`, values: z[ri] })),
            },
          };
        }

        const stackedTraces: Plotly.Data[] = rSet.map((rowKey, idx) => ({
          type: "scatter",
          mode: "lines+markers",
          stackgroup: "dispatch",
          name: rowKey,
          x: cSet,
          y: cSet.map((colKey) => {
            const f = items.find((v) => v.indices[0] === rowKey && v.indices[1] === colKey);
            return f ? f.value : 0;
          }),
          line: { color: PALETTE[idx % PALETTE.length], width: 2 },
        }));
        const titleText = `Optimal Schedule: ${varName}[i, t] — Objective = ${solveResult.objective?.toFixed(3)}`;
        return {
          traces: stackedTraces,
          layout: {
            ...baseLayout,
            title: { text: titleText },
            xaxis: { ...baseLayout.xaxis, title: "Period / Index 2" },
            yaxis: { ...baseLayout.yaxis, title: `${varName} Value` },
          },
          pySpec: {
            title: titleText,
            xlabel: "Period / Index 2",
            ylabel: `${varName} Value`,
            kind: "stacked",
            x: cSet.map(String),
            series: rSet.map((rowKey) => ({
              name: rowKey,
              values: cSet.map((colKey) => {
                const f = items.find((v) => v.indices[0] === rowKey && v.indices[1] === colKey);
                return f ? f.value : 0;
              }),
            })),
          },
        };
      }

      const allDisplay =
        items.length === 1 && baseVarGroups.length > 1
          ? solveResult.var_solutions.filter((v) => !v.base_name.startsWith("_"))
          : items;
      const xLabs = allDisplay.map((v) => (v.indices.length > 0 ? v.indices.join(",") : v.name));
      const yVals = allDisplay.map((v) => v.value);
      const titleText = `Optimal Solution (${varName}) — Objective = ${solveResult.objective?.toFixed(4)}`;

      return {
        traces: [
          {
            type: "bar",
            x: xLabs,
            y: yVals,
            text: yVals.map((v) => v.toFixed(3)),
            textposition: "auto",
            marker: {
              color: allDisplay.map((_, idx) => PALETTE[idx % PALETTE.length]),
              line: { width: 1, color: dark ? "#1e2024" : "#ffffff" },
            },
          } as Plotly.Data,
        ],
        layout: {
          ...baseLayout,
          title: { text: titleText },
          xaxis: { ...baseLayout.xaxis, title: "Decision Variable" },
          yaxis: { ...baseLayout.yaxis, title: "Optimal Value" },
        },
        pySpec: {
          title: titleText,
          xlabel: "Decision Variable",
          ylabel: "Optimal Value",
          kind: "bar",
          x: xLabs,
          series: [{ name: varName, values: yVals }],
        },
      };
    }

    // 4. Custom 2D / 3D Chart Builder
    let xs: (string | number)[] = [];
    let ys: number[] = [];
    let defaultTitle = "Custom Plot";

    if (dataSource === "dataset" && dataset) {
      const xi = dataset.headers.indexOf(xCol);
      const yi = dataset.headers.indexOf(yCol);
      if (xi >= 0 && yi >= 0) {
        xs = dataset.rows.map((r) => r[xi] ?? "");
        ys = dataset.rows.map((r) => parseFloat((r[yi] || "0").replace(/,/g, "")) || 0);
        defaultTitle = `${yCol} vs ${xCol} (${dataset.file_name})`;
      }
    } else if (solveResult) {
      const grp = baseVarGroups.find(([k]) => k === selectedBaseVar)?.[1] || solveResult.var_solutions;
      xs = grp.map((v) => v.name);
      ys = grp.map((v) => v.value);
      defaultTitle = `Solution Plot: ${selectedBaseVar || "All Variables"}`;
    }

    let customTrace: Plotly.Data;
    if (plotType === "bar") {
      customTrace = { type: "bar", x: xs, y: ys, marker: { color: "#005EB8" } };
    } else if (plotType === "line") {
      customTrace = { type: "scatter", mode: "lines+markers", x: xs, y: ys, line: { color: "#005EB8", width: 2.5 } };
    } else if (plotType === "area") {
      customTrace = { type: "scatter", mode: "lines", fill: "tozeroy", x: xs, y: ys, line: { color: "#2f7d32", width: 2 } };
    } else if (plotType === "scatter") {
      customTrace = { type: "scatter", mode: "markers", x: xs, y: ys, marker: { size: 10, color: "#005EB8" } };
    } else if (plotType === "histogram") {
      customTrace = { type: "histogram", x: ys, marker: { color: "#c2410c" } };
    } else if (plotType === "pie") {
      customTrace = { type: "pie", labels: xs.map(String), values: ys.map((v) => Math.max(v, 0)), hole: 0.35 };
    } else if (plotType === "heatmap") {
      const side = Math.max(2, Math.ceil(Math.sqrt(ys.length)));
      const mat: number[][] = [];
      for (let r = 0; r < side; r++) mat.push(ys.slice(r * side, (r + 1) * side));
      customTrace = { type: "heatmap", z: mat, colorscale: "Viridis" };
    } else {
      const side = Math.max(3, Math.ceil(Math.sqrt(Math.max(ys.length, 9))));
      const mat: number[][] = [];
      for (let r = 0; r < side; r++) {
        const row: number[] = [];
        for (let c = 0; c < side; c++) row.push(ys[(r * side + c) % Math.max(ys.length, 1)] ?? 0);
        mat.push(row);
      }
      customTrace = { type: "surface", z: mat, colorscale: "Electric" } as unknown as Plotly.Data;
    }

    const finalTitle = chartTitle.trim() || defaultTitle;
    return {
      traces: [customTrace],
      layout: {
        ...baseLayout,
        title: { text: finalTitle },
        xaxis: { ...baseLayout.xaxis, title: dataSource === "dataset" ? xCol : "Variable" },
        yaxis: { ...baseLayout.yaxis, title: dataSource === "dataset" ? yCol : "Value" },
      },
      pySpec: {
        title: finalTitle,
        xlabel: dataSource === "dataset" ? xCol : "Variable",
        ylabel: dataSource === "dataset" ? yCol : "Value",
        kind: plotType === "surface3d" ? "heatmap" : plotType,
        x: xs.map(String),
        series: [{ name: selectedBaseVar || yCol || "Value", values: ys }],
      },
    };
  }, [mode, dataSource, plotType, selectedBaseVar, xCol, yCol, chartTitle, solveResult, preview, dataset, dark, baseVarGroups]);

  // Apply MATLAB-style Figure Properties (Font, Grid, Box, Title, Axis X/Y, Legend) to Plotly layout
  const styledLayout = useMemo<Partial<Plotly.Layout>>(() => {
    const lay = layout as Record<string, unknown>;
    const borderColor = dark ? "#64748b" : "#334155";
    const gridColor = dark ? "rgba(229,231,235,0.14)" : "rgba(30,41,59,0.14)";
    const baseTitle = typeof lay.title === "string" ? lay.title : (lay.title as { text?: string } | undefined)?.text || "";
    const finalTitle = figProps.titleOverride.trim() || baseTitle;
    const baseXAxis = (lay.xaxis as Record<string, unknown> | undefined) || {};
    const baseYAxis = (lay.yaxis as Record<string, unknown> | undefined) || {};
    const baseX = baseXAxis.title as string | { text?: string } | undefined;
    const baseXStr = typeof baseX === "string" ? baseX : baseX?.text || "";
    const baseY = baseYAxis.title as string | { text?: string } | undefined;
    const baseYStr = typeof baseY === "string" ? baseY : baseY?.text || "";

    const legendCfg: Record<string, unknown> =
      figProps.legendPos === "top"
        ? { orientation: "h", y: 1.08, x: 0 }
        : figProps.legendPos === "right"
        ? { orientation: "v", y: 1, x: 1.02 }
        : figProps.legendPos === "inside"
        ? { orientation: "v", y: 0.96, x: 0.98, xanchor: "right", bgcolor: dark ? "rgba(30,32,36,0.75)" : "rgba(255,255,255,0.85)", bordercolor: borderColor, borderwidth: 1 }
        : { orientation: "h", y: -0.22, x: 0 };

    return {
      ...lay,
      title: { text: finalTitle, font: { family: figProps.fontFamily, size: figProps.titleSize } },
      font: { family: figProps.fontFamily, color: dark ? "#e5e7eb" : "#111827", size: figProps.tickSize },
      showlegend: figProps.showLegend,
      legend: { ...legendCfg, font: { family: figProps.fontFamily, size: Math.max(9, figProps.tickSize - 1) } },
      xaxis: {
        ...baseXAxis,
        title: { text: figProps.xlabelOverride.trim() || baseXStr, font: { family: figProps.fontFamily, size: figProps.axisSize } },
        tickfont: { family: figProps.fontFamily, size: figProps.tickSize },
        showgrid: figProps.gridOn,
        gridcolor: gridColor,
        showline: true,
        linecolor: borderColor,
        linewidth: 1.2,
        mirror: figProps.boxOn ? "ticks" : false,
      },
      yaxis: {
        ...baseYAxis,
        title: { text: figProps.ylabelOverride.trim() || baseYStr, font: { family: figProps.fontFamily, size: figProps.axisSize } },
        tickfont: { family: figProps.fontFamily, size: figProps.tickSize },
        showgrid: figProps.gridOn,
        gridcolor: gridColor,
        showline: true,
        linecolor: borderColor,
        linewidth: 1.2,
        mirror: figProps.boxOn ? "ticks" : false,
      },
    } as Partial<Plotly.Layout>;
  }, [layout, figProps, dark]);

  const effectivePyPayload = useMemo(
    () => ({
      ...pySpec,
      title: figProps.titleOverride.trim() || pySpec.title,
      xlabel: figProps.xlabelOverride.trim() || pySpec.xlabel,
      ylabel: figProps.ylabelOverride.trim() || pySpec.ylabel,
      theme: mplTheme,
      dpi: 220,
      library: pyLib,
      font_family: figProps.fontFamily,
      title_size: figProps.titleSize,
      axis_size: figProps.axisSize,
      tick_size: figProps.tickSize,
      grid_on: figProps.gridOn,
      box_on: figProps.boxOn,
      show_legend: figProps.showLegend,
      legend_pos: figProps.legendPos,
      line_width: figProps.lineWidth,
    }),
    [pySpec, figProps, mplTheme, pyLib]
  );

  // Render Plotly
  useEffect(() => {
    if (engine !== "plotly" || mode === "model" || !plotDivRef.current) return;
    try {
      Promise.resolve(
        Plotly.react(plotDivRef.current, traces, styledLayout, {
          responsive: true,
          displaylogo: false,
        }),
      ).catch((e) => console.error("chart failed", e));
    } catch (e) {
      console.error("chart failed", e);
    }
  }, [traces, styledLayout, engine, mode]);

  // Resize Plotly when container resizes (split-pane drag!)
  useEffect(() => {
    if (!plotDivRef.current || engine !== "plotly" || mode === "model") return;
    const ro = new ResizeObserver(() => {
      if (plotDivRef.current) {
        (Plotly as unknown as { Plots?: { resize: (el: HTMLElement) => void } }).Plots?.resize(plotDivRef.current);
      }
    });
    ro.observe(plotDivRef.current);
    return () => ro.disconnect();
  }, [engine, mode]);

  // Render Python / Rust / R visualization preview
  useEffect(() => {
    if (engine !== "matplotlib" || mode === "model") return;
    if (pySpec.series.length === 0) {
      setPyResult(null);
      return;
    }
    setLoadingMpl(true);
    setMplError(null);
    invoke<PythonVizRenderResult>("render_matplotlib_image", {
      payload: effectivePyPayload,
    })
      .then(setPyResult)
      .catch((e) => setMplError(String(e)))
      .finally(() => setLoadingMpl(false));
  }, [effectivePyPayload, engine, mode]);

  const copyFigureForWord = async () => {
    if (engine === "plotly" && plotDivRef.current) {
      const toImg = (Plotly as unknown as { toImage?: (el: HTMLElement, opts: Record<string, unknown>) => Promise<string> }).toImage;
      if (toImg) {
        const url = await toImg(plotDivRef.current, { format: "png", width: 1500, height: 900, scale: 2 });
        await copyImageDataUrlToClipboard(url);
        return;
      }
    }
    if (pyResult && (pyResult.content_type === "image/png" || pyResult.content_type === "image/svg+xml")) {
      await copyImageDataUrlToClipboard(pyResult.content);
      return;
    }
    // Fallback: render 300 DPI PNG via Matplotlib/Rust SVG and copy to clipboard
    const res = await invoke<PythonVizRenderResult>("render_matplotlib_image", {
      payload: { ...effectivePyPayload, library: "matplotlib", dpi: 300 },
    });
    await copyImageDataUrlToClipboard(res.content);
  };

  const exportImage = async (fmt: "png" | "svg" | "pdf") => {
    const slug = `FIRMA_Chart_${mode}_${Date.now()}`;
    if (fmt === "pdf" || engine === "matplotlib") {
      const outPath = await save({
        defaultPath: `${slug}.${fmt}`,
        filters: [{ name: fmt.toUpperCase(), extensions: [fmt] }],
      });
      if (!outPath) return;
      try {
        await invoke("export_matplotlib_file", {
          payload: { ...pySpec, theme: mplTheme, dpi: 300 },
          outputPath: outPath,
        });
      } catch (e) {
        alert(`Export failed: ${e}`);
      }
      return;
    }
    if (!plotDivRef.current) return;
    Plotly.downloadImage(plotDivRef.current, {
      format: fmt,
      width: 1400,
      height: 820,
      filename: slug,
    });
  };

  const exportCsv = () => {
    if (pySpec.series.length === 0) return;
    const esc = (v: unknown) => {
      const s = v === null || v === undefined ? "" : String(v);
      return /[",\r\n]/.test(s) ? `"${s.replace(/"/g, '""')}"` : s;
    };
    const header = [pySpec.xlabel || "x", ...pySpec.series.map((s) => s.name)].map(esc).join(",");
    const nRows = Math.max(pySpec.x.length, ...pySpec.series.map((s) => s.values.length), 0);
    const rows = [header];
    for (let i = 0; i < nRows; i++) {
      rows.push([pySpec.x[i] ?? String(i + 1), ...pySpec.series.map((s) => s.values[i] ?? "")].map(esc).join(","));
    }
    const blob = new Blob([rows.join("\r\n") + "\r\n"], { type: "text/csv;charset=utf-8;" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = `${(pySpec.title || "firma_chart").replace(/[^\w.-]+/g, "_")}.csv`;
    document.body.appendChild(a);
    a.click();
    document.body.removeChild(a);
    setTimeout(() => URL.revokeObjectURL(url), 1000);
  };

  const undockCurrentChart = async () => {
    const plotId = `chart_${Date.now()}`;
    const undockPayload: UndockedPlotPayload = {
      ...pySpec,
      plotlyTraces: traces,
      plotlyLayout: layout,
      dark,
      preferredEngine: engine,
      theme: mplTheme,
      library: pyLib,
    };
    try {
      saveUndockedPayload(plotId, undockPayload);
      await invoke("open_undocked_plot_window", { plotId, title: pySpec.title });
    } catch (e) {
      alert(`Could not open undocked window: ${e}`);
    }
  };

  const openNativeMatplotlib = async () => {
    try {
      await invoke("open_matplotlib_window", {
        payload: { ...pySpec, theme: mplTheme, dpi: 150, library: pyLib },
      });
    } catch (e) {
      alert(String(e));
    }
  };

  return (
    <div className="h-full w-full min-w-0 flex flex-col p-3 gap-2.5 overflow-hidden">
      {/* Row 1: Sub-Mode Tabs + Engine Switcher */}
      <div className="flex flex-wrap items-center justify-between gap-2 shrink-0">
        <div className="flex items-center gap-1 flex-wrap">
          {[
            { id: "model", label: `Model Plots${hasModelPlots ? ` (${modelPlots.length})` : ""}`, icon: Code2 },
            { id: "auto", label: "Smart Chart", icon: BarChart3 },
            { id: "custom", label: "Custom 2D/3D", icon: Sliders },
            { id: "spy", label: "Spy(A)", icon: Grid },
            { id: "telemetry", label: "Convergence", icon: Activity },
          ].map((m) => {
            const Icon = m.icon;
            const active = mode === m.id;
            return (
              <button
                key={m.id}
                onClick={() => setMode(m.id as ChartMode)}
                className={`px-2.5 py-1.5 text-xs font-medium rounded-lg flex items-center gap-1.5 transition ${
                  active
                    ? "bg-brand-600 text-white shadow-sm"
                    : dark
                    ? "bg-slate-900 border border-slate-800 text-slate-300 hover:border-brand-500/60"
                    : "bg-white border border-slate-200 text-slate-700 hover:border-brand-400"
                }`}
              >
                <Icon className="w-3.5 h-3.5" />
                {m.label}
              </button>
            );
          })}
        </div>

        {/* Engine Switcher: Interactive Plotly vs Python Matplotlib */}
        <div className="flex items-center gap-1.5 flex-wrap">
          <div className={`flex rounded-lg border p-0.5 text-[11px] ${dark ? "bg-slate-900 border-slate-700" : "bg-slate-100 border-slate-200"}`}>
            <button
              onClick={() => setEngine("plotly")}
              className={`px-2 py-1 rounded-md font-semibold transition ${engine === "plotly" ? "bg-brand-600 text-white shadow-sm" : "text-slate-500 hover:text-slate-800 dark:hover:text-slate-200"}`}
            >
              Plotly
            </button>
            <button
              onClick={() => setEngine("matplotlib")}
              disabled={pyStatus !== null && !pyStatus.available}
              title={pyStatus?.message || "Embedded Python Viz Engine (Auto: Matplotlib, Seaborn, Plotly, Bokeh, Pygal)"}
              className={`px-2 py-1 rounded-md font-semibold transition disabled:opacity-40 ${engine === "matplotlib" ? "bg-emerald-600 text-white shadow-sm" : "text-slate-500 hover:text-slate-800 dark:hover:text-slate-200"}`}
            >
              Python / Rust / R
            </button>
          </div>

          {engine === "matplotlib" && (
            <>
              <select
                value={pyLib}
                onChange={(e) => setPyLib(e.target.value)}
                title="Auto picks the best Python library for each chart type (Seaborn, Bokeh, Pygal, Plotly, Matplotlib)"
                className={`px-2 py-1 text-[11px] rounded-lg border font-semibold ${dark ? "bg-slate-900 border-slate-700 text-emerald-300" : "bg-white border-slate-300 text-emerald-700"}`}
              >
                {PYTHON_LIB_OPTIONS.map((o) => {
                  const info = pyStatus?.libraries?.find((l) => l.id === o.id);
                  const suffix = o.id === "auto" ? "" : info?.installed ? ` (${info.version})` : " [not installed]";
                  return (
                    <option key={o.id} value={o.id} disabled={o.id !== "auto" && info ? !info.installed : false}>
                      {o.label}{suffix}
                    </option>
                  );
                })}
              </select>
              <select
                value={mplTheme}
                onChange={(e) => setMplTheme(e.target.value)}
                className={`px-2 py-1 text-[11px] rounded-lg border font-medium ${dark ? "bg-slate-900 border-slate-700 text-slate-200" : "bg-white border-slate-300 text-slate-700"}`}
              >
                <option value="publication">Style: IEEE / Springer</option>
                <option value="pertamina">Style: Pertamina</option>
                <option value="seaborn">Style: Seaborn</option>
                <option value="dark">Style: Dark Studio</option>
              </select>
            </>
          )}
        </div>
      </div>

      {/* Row 2: Undock / Native Matplotlib / Export Action Bar (for non-model modes) */}
      {mode !== "model" && (
        <div className={`flex flex-wrap items-center justify-between gap-2 px-3 py-1.5 rounded-xl border text-xs shrink-0 ${dark ? "bg-slate-900/70 border-slate-800" : "bg-white border-slate-200/90"}`}>
          <div className="flex items-center gap-1.5 flex-wrap">
            <button
              onClick={undockCurrentChart}
              title="Open chart in a separate movable window (undock)"
              className="px-2.5 py-1 rounded-lg bg-brand-600 hover:bg-brand-700 text-white font-semibold flex items-center gap-1.5 transition"
            >
              <Maximize2 className="w-3.5 h-3.5" /> Undock Window
            </button>
            {pyStatus?.available && (
              <button
                onClick={openNativeMatplotlib}
                title="Launch native interactive Python Matplotlib figure window (plt.show)"
                className="px-2.5 py-1 rounded-lg bg-emerald-600 hover:bg-emerald-700 text-white font-semibold flex items-center gap-1.5 transition"
              >
                <ExternalLink className="w-3.5 h-3.5" /> Open Matplotlib Window
              </button>
            )}
            {pyStatus && (
              <span
                title={pyStatus.message}
                className={`text-[10px] px-2 py-0.5 rounded-full font-mono ${pyStatus.available ? "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300" : "bg-amber-500/15 text-amber-700 dark:text-amber-300"}`}
              >
                {pyStatus.available
                  ? `Python ${pyStatus.python_version} · ${pyStatus.libraries.filter((l) => l.installed).length}/5 libs`
                  : "Python Viz not installed"}
              </span>
            )}
          </div>

          <div className="flex items-center gap-1 flex-wrap">
            <button
              onClick={() => setShowFigProps((s) => !s)}
              title="Edit Figure Properties: Grid, Box, Font Type, Font Size X/Y, Title, Legend (MATLAB-style)"
              className={`px-2 py-1 text-[11px] font-semibold rounded-md border flex items-center gap-1 transition ${
                showFigProps
                  ? "bg-brand-600 border-brand-600 text-white"
                  : dark
                  ? "border-slate-700 bg-slate-900 hover:border-brand-500 text-slate-200"
                  : "border-slate-200 bg-slate-50 hover:border-brand-500 text-slate-700"
              }`}
            >
              <SlidersHorizontal className="w-3 h-3" /> Properties
            </button>
            <CopyFigureButton onCopy={copyFigureForWord} dark={dark} />
            <button
              onClick={() => exportImage("png")}
              className={`px-2 py-1 text-[11px] rounded-md border flex items-center gap-1 transition ${dark ? "border-slate-700 bg-slate-900 hover:border-brand-500 text-slate-200" : "border-slate-200 bg-slate-50 hover:border-brand-500 text-slate-700"}`}
            >
              <Download className="w-3 h-3" /> PNG
            </button>
            <button
              onClick={() => exportImage("svg")}
              className={`px-2 py-1 text-[11px] rounded-md border flex items-center gap-1 transition ${dark ? "border-slate-700 bg-slate-900 hover:border-brand-500 text-slate-200" : "border-slate-200 bg-slate-50 hover:border-brand-500 text-slate-700"}`}
            >
              <Download className="w-3 h-3" /> SVG
            </button>
            {pyStatus?.available && (
              <button
                onClick={() => exportImage("pdf")}
                title="Export 300 DPI Vector PDF via Python Matplotlib"
                className={`px-2 py-1 text-[11px] rounded-md border flex items-center gap-1 transition ${dark ? "border-slate-700 bg-slate-900 hover:border-brand-500 text-slate-200" : "border-slate-200 bg-slate-50 hover:border-brand-500 text-slate-700"}`}
              >
                <Download className="w-3 h-3" /> PDF
              </button>
            )}
            <button
              onClick={exportCsv}
              className={`px-2 py-1 text-[11px] rounded-md border flex items-center gap-1 transition ${dark ? "border-slate-700 bg-slate-900 hover:border-brand-500 text-slate-200" : "border-slate-200 bg-slate-50 hover:border-brand-500 text-slate-700"}`}
            >
              <FileSpreadsheet className="w-3 h-3" /> CSV
            </button>
          </div>
        </div>
      )}

      {/* MATLAB-Style Figure Property Editor Drawer */}
      {mode !== "model" && showFigProps && (
        <FigurePropertyEditor
          props={figProps}
          onChange={setFigProps}
          dark={dark}
          defaultTitle={pySpec.title}
          defaultXLabel={pySpec.xlabel}
          defaultYLabel={pySpec.ylabel}
        />
      )}

      {/* Variable Group Picker (Auto Mode) */}
      {mode === "auto" && baseVarGroups.length > 1 && (
        <div className="flex items-center gap-1.5 text-xs flex-wrap shrink-0">
          <Layers className="w-3.5 h-3.5 text-brand-500" />
          <span className="text-slate-400">Variable:</span>
          {baseVarGroups.map(([name]) => (
            <button
              key={name}
              onClick={() => setSelectedBaseVar(name)}
              className={`px-2.5 py-0.5 rounded-full font-mono text-[11px] transition ${
                selectedBaseVar === name
                  ? "bg-brand-600 text-white"
                  : dark
                  ? "bg-slate-900 text-slate-400 border border-slate-800 hover:border-brand-500"
                  : "bg-white text-slate-600 border border-slate-200 hover:border-brand-400"
              }`}
            >
              {name}
            </button>
          ))}
        </div>
      )}

      {/* Custom Builder Controls */}
      {mode === "custom" && (
        <div
          className={`grid grid-cols-2 md:grid-cols-5 gap-2 p-2.5 rounded-xl border text-xs shrink-0 ${
            dark ? "bg-slate-900/70 border-slate-800" : "bg-white border-slate-200"
          }`}
        >
          <select
            value={dataSource}
            onChange={(e) => setDataSource(e.target.value as "solution" | "dataset")}
            className={`px-2 py-1.5 rounded-lg border ${dark ? "bg-slate-950 border-slate-700" : "bg-white border-slate-300"}`}
          >
            <option value="solution">Source: Solution</option>
            <option value="dataset" disabled={!dataset}>
              Source: CSV/Excel ({dataset?.file_name || "none"})
            </option>
          </select>

          <select
            value={plotType}
            onChange={(e) => setPlotType(e.target.value as PlotType)}
            className={`px-2 py-1.5 rounded-lg border ${dark ? "bg-slate-950 border-slate-700" : "bg-white border-slate-300"}`}
          >
            <option value="bar">Bar Chart</option>
            <option value="line">Line Curve</option>
            <option value="area">Filled Area</option>
            <option value="scatter">Scatter Plot</option>
            <option value="histogram">Histogram</option>
            <option value="pie">Donut / Pie</option>
            <option value="heatmap">2D Heatmap</option>
            <option value="surface3d">3D Surface</option>
          </select>

          {dataSource === "dataset" && dataset ? (
            <>
              <select value={xCol} onChange={(e) => setXCol(e.target.value)} className={`px-2 py-1.5 rounded-lg border ${dark ? "bg-slate-950 border-slate-700" : "bg-white border-slate-300"}`}>
                {dataset.headers.map((h) => (<option key={h} value={h}>X: {h}</option>))}
              </select>
              <select value={yCol} onChange={(e) => setYCol(e.target.value)} className={`px-2 py-1.5 rounded-lg border ${dark ? "bg-slate-950 border-slate-700" : "bg-white border-slate-300"}`}>
                {dataset.headers.map((h) => (<option key={h} value={h}>Y: {h}</option>))}
              </select>
            </>
          ) : (
            <select value={selectedBaseVar} onChange={(e) => setSelectedBaseVar(e.target.value)} className={`px-2 py-1.5 rounded-lg border col-span-2 ${dark ? "bg-slate-950 border-slate-700" : "bg-white border-slate-300"}`}>
              {baseVarGroups.map(([name, arr]) => (
                <option key={name} value={name}>Variable: {name} ({arr.length} entries)</option>
              ))}
            </select>
          )}

          <input
            value={chartTitle}
            onChange={(e) => setChartTitle(e.target.value)}
            placeholder="Custom chart title..."
            className={`px-2.5 py-1.5 rounded-lg border ${dark ? "bg-slate-950 border-slate-700" : "bg-white border-slate-300"}`}
          />
        </div>
      )}

      {/* Sparsity Conditioning Warning Banner */}
      {mode === "spy" && preview?.sparsity?.warning && (
        <div className="px-3 py-2 rounded-lg bg-amber-500/15 border border-amber-500/40 text-amber-700 dark:text-amber-300 text-xs shrink-0">
          ⚠ {preview.sparsity.warning}
        </div>
      )}

      {mode === "model" && (
        <div className="flex-1 overflow-y-auto pr-1 min-h-0">
          <ModelPlots
            plots={modelPlots}
            dark={dark}
            engine={engine}
            mplTheme={mplTheme}
            pyLib={pyLib}
            pyAvailable={!!pyStatus?.available}
          />
        </div>
      )}

      {/* Main Mouse-Resizable Proportional Plot Canvas (Plotly OR Rust/Python/R) */}
      {mode !== "model" && (
        <div className="flex-1 min-h-0 overflow-hidden">
          <ResizableChartFrame dark={dark} defaultHeight={420}>
            {engine === "plotly" ? (
              <div ref={plotDivRef} className="w-full h-full" />
            ) : (
              <PyVizCanvas result={pyResult} loading={loadingMpl} error={mplError} title={pySpec.title} dark={dark} />
            )}
          </ResizableChartFrame>
        </div>
      )}
    </div>
  );
};
