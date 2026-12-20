// Turns a FIRMA `plot` statement (PlotData from the compiler) into a Plotly figure.
// Keep in step with PLOT_JS in crates/firma-ir/src/export.rs (used by `firmac run --plots`).
import type Plotly from "plotly.js-dist-min";
import { PlotData } from "./types";

export const PLOT_PALETTE = [
  "#2b6c8a", "#c2410c", "#4d7c0f", "#b91c1c", "#7c3aed",
  "#0f766e", "#b45309", "#69645b", "#1d4ed8", "#be185d",
];

export function plotToPlotly(p: PlotData, dark: boolean): { data: Plotly.Data[]; layout: Partial<Plotly.Layout> } {
  const opt = Object.fromEntries(p.options);
  const text = dark ? "#e4e1da" : "#2a2925";
  const grid = dark ? "rgba(228,225,218,0.12)" : "rgba(43,42,39,0.10)";
  const numericX = p.x.length > 0 && p.x.every((l) => l !== "" && !isNaN(Number(l)));
  const scalar = p.x.length === 1 && p.x[0] === "";
  // A plot without an index (e.g. `plot bar TotalCost, Budget;`) puts each series on the x axis.
  const series = scalar ? [{ name: p.title, values: p.series.map((s) => s.values[0]) }] : p.series;
  const x = scalar ? p.series.map((s) => s.name) : p.x;
  const color = (i: number) => PLOT_PALETTE[i % PLOT_PALETTE.length];

  const layout: Partial<Plotly.Layout> = {
    title: { text: p.title, font: { size: 15 } },
    paper_bgcolor: dark ? "#2a2925" : "#f5f3ee",
    plot_bgcolor: dark ? "#2a2925" : "#f5f3ee",
    font: { family: "Inter, Segoe UI, sans-serif", color: text, size: 12 },
    margin: { t: 56, r: 24, b: p.xlabel ? 84 : 64, l: 68 },
    xaxis: {
      automargin: true,
      title: { text: p.xlabel },
      gridcolor: grid,
      zerolinecolor: grid,
      type: numericX && ["line", "area", "step", "scatter"].includes(p.kind) ? "linear" : "category",
    },
    yaxis: { title: { text: p.ylabel }, gridcolor: grid, automargin: true, zerolinecolor: grid, type: opt.logy === "true" ? "log" : "linear" },
    // Below the x-axis title when there is one, so the two never overlap.
    legend: { orientation: "h", y: p.xlabel ? -0.32 : -0.22, x: 0, yanchor: "top" },
    showlegend: series.length > 1 || p.kind === "pie",
    autosize: true,
  };

  let data: Plotly.Data[];
  switch (p.kind) {
    case "bar":
    case "stacked":
      data = series.map((s, i) => ({ type: "bar", name: s.name, x, y: s.values, marker: { color: color(i) } }) as Plotly.Data);
      layout.barmode = p.kind === "stacked" ? "stack" : "group";
      break;
    case "line":
    case "step":
      data = series.map((s, i) => ({
        type: "scatter",
        mode: x.length > 60 ? "lines" : "lines+markers",
        name: s.name,
        x,
        y: s.values,
        line: { color: color(i), width: 2.2, shape: p.kind === "step" ? "hv" : "linear" },
      }) as Plotly.Data);
      break;
    case "area":
      data = series.map((s, i) => ({
        type: "scatter",
        mode: "lines",
        stackgroup: "one",
        name: s.name,
        x,
        y: s.values,
        line: { color: color(i), width: 1 },
      }) as Plotly.Data);
      break;
    case "scatter":
      data = series.map((s, i) => ({ type: "scatter", mode: "markers", name: s.name, x, y: s.values, marker: { color: color(i), size: 8 } }) as Plotly.Data);
      break;
    case "pie":
      data = [{ type: "pie", labels: x, values: series[0]?.values ?? [], hole: 0.35, marker: { colors: PLOT_PALETTE } } as Plotly.Data];
      // Plotly crashes on `xaxis: undefined`; the keys must be absent for a pie.
      delete layout.xaxis;
      delete layout.yaxis;
      break;
    case "heatmap":
      data = [{
        type: "heatmap",
        x,
        y: series.map((s) => s.name),
        z: series.map((s) => s.values),
        colorscale: opt.colorscale || "Viridis",
      } as Plotly.Data];
      layout.yaxis = { ...layout.yaxis, type: "category" };
      layout.showlegend = false;
      break;
    case "histogram":
      data = series.map((s, i) => ({ type: "histogram", name: s.name, x: s.values, marker: { color: color(i) }, opacity: 0.8 }) as Plotly.Data);
      layout.xaxis = { ...layout.xaxis, type: "linear", title: { text: p.ylabel || p.title } };
      layout.yaxis = { ...layout.yaxis, title: { text: "count" } };
      layout.barmode = "overlay";
      break;
    default:
      data = [];
  }
  return { data, layout };
}
