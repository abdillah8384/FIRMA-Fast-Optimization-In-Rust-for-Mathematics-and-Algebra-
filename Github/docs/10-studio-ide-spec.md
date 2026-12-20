# 10 — FIRMA Studio Desktop IDE Specification (v0.4.0)

FIRMA Studio upgrades FIRMA Studio (`studio/`, Tauri 2 + React 18 + TypeScript + KaTeX + Plotly.js) into an **Agentic Optimization Workbench**:

## 1. Workspace Panels
1. **Algebraic Editor (`.frm` / `.frm`):** Syntax highlighting for v0.4.0 keywords (`agent`, `guardrail`, `@hard`, `@soft`), Unicode math autocomplete (`\sum` → `∑`, `\in` → `∈`, `\le` → `≤`), and real-time compiler diagnostics.
2. **Live LaTeX Mathematical Renderer:** Instant KaTeX typesetting of the algebraic formulation directly from `firma-syntax::render_latex`.
3. **Embedded Agent Cockpit (New v0.4.0):**
   - Visualizes the live 11-agent pipeline state (`Planner → Architect → Compiler → Router → FOSI → QA → Reporter`).
   - Displays the **Verification Certificate** (primal residual, dual residual, MIP gap, solver selected).
   - Interactive **IIS Conflict Explorer** highlighting conflicting constraints in red and allowing one-click `@soft` elastic repair preview.
4. **Interactive Visual Analytics:** Native Plotly.js charts rendered from `plot` statements + Sensitivity/Shadow-Price tornado charts + CSV/HTML/PDF executive export.
5. **7-Way Syntax Translator Panel:** One-click side-by-side preview comparing the active `.frm` model against GAMS, AMPL, AIMMS, Julia/JuMP, Pyomo, and MATLAB equivalents.
