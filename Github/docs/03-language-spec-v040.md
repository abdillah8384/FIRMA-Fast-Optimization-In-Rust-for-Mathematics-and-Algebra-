# 03 — FIRMA v0.4.0 Language Specification (`.frm` / `.frm`)

## 1. Backward Compatibility Guarantee
Every valid FIRMA v0.3.1 (`.frm`) model compiles without modification in FIRMA v0.4.0. The `.frm` extension enables v0.4.0 commercial agentic, guardrail, and enterprise telemetry blocks.

---

## 2. Lexical & Grammar Extensions in v0.4.0

### 2.1 New Reserved Keywords
In addition to the 35 v0.3.1 keywords (`model`, `sets`, `params`, `vars`, `minimize`, `maximize`, `subject`, `to`, `end`, `stage`, `follower`, `sees`, `dual`, `solve`, `with`, `plot`, `sum`, `E`, `CVaR`, etc.), v0.4.0 introduces **8 agentic & governance keywords**:

| Keyword | Role |
|---|---|
| `agent` | Declares an embedded AI optimization agent policy inside a `model ... end` block |
| `guardrail` | Declares hard numerical tolerances, forbidden relaxations, and zero-hallucination gates |
| `verify` | Specifies primal/dual/KKT/cross-solver verification rules |
| `repair` | Configures automated IIS diagnosis and prioritized elastic constraint relaxation |
| `explain` | Configures executive/operator natural-language + LaTeX sensitivity reporting |
| `router` | Configures the AI meta-solver selection policy across the 20 FOSI backends |
| `telemetry` | Binds live streaming parameters (`firma-data` / Digital Twin) with denoising filters |
| `@hard` / `@soft(weight)` | Constraint annotations distinguishing non-relaxable physical/safety laws from relaxable business targets |

### 2.2 EBNF Grammar for `agent` Block
```ebnf
agent_block    := "agent" IDENT "{" { agent_field } "}" ;
agent_field    := mode_field
                | router_field
                | uncertainty_field
                | infeas_field
                | guardrail_field
                | explain_field
                | memory_field ;

mode_field     := "mode" ":" STRING ;                 (* "advisory" | "autonomous_verified" | "hitl_strict" *)
router_field   := "router" ":" STRING ;               (* "meta_fosi_v4" | "cost_optimal" | "latency_first" *)
infeas_field   := "on_infeas" ":" "repair" "("
                  "priority" ":" "[" IDENT { "," IDENT } "]" ","
                  "max_relax" ":" NUMBER
                  ")" ;
guardrail_field:= "guardrail" ":" "verify" "(" key_val_list ")" ;
explain_field  := "explain" ":" "report" "(" key_val_list ")" ;
memory_field   := "memory" ":" STRING ;               (* "project_ledger" | "ephemeral" *)
```

### 2.3 Constraint Hard/Soft Annotations
```text
subject to
  @hard PowerBalance[t in T]:        sum[g in G] p[g, t] == demand[t]
  @hard ThermalSafety[g in G, t in T]: p[g, t] <= p_max[g] * u[g, t]
  @soft(1000) ReserveMargin[t in T]: sum[g in G] p_max[g] * u[g, t] >= 1.15 * demand[t]
```
- `@hard` constraints are cryptographically locked in the IR: the Debug Agent **cannot** relax them under any circumstances.
- `@soft(weight)` constraints may be elastically relaxed by the Debug Agent up to `max_relax` if an IIS is detected, with exact slack cost reported in the executive summary.

### 2.4 Inline Telemetry Binding (Digital Twin v0.4.0)
```text
telemetry
  demand[T] <- stream("scada://substation-a/load")
               denoise(HampelKalman { window: 7, sigma: 3.0 })
               clamp(min: 50, max: 600)
```
Compiles directly into `firma-uncertainty` denoising filters and `firma-engine` Digital Twin registration hooks.
