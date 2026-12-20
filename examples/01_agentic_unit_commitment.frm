// FIRMA v0.4.0 — Commercial Agentic Unit Commitment Showcase
// Demonstrates: @hard/@soft constraint tags, telemetry denoising, robust DRO,
// embedded AI `agent` block (meta-solver router, IIS repair, KKT guardrail, executive report),
// and native Plotly visualization.

model AgenticUnitCommitment_v040

sets
  G = {Coal_1, Gas_CCGT, Peaker_GT, Battery_BESS}
  T = 1..6

params
  c_var[G]  = [22, 38, 65, 10]
  c_fix[G]  = [500, 200, 50, 15]
  p_min[G]  = [80, 30, 10, 0]
  p_max[G]  = [300, 180, 100, 120]
  ramp[G]   = [70, 90, 100, 120]
  demand[T] = [210, 260, 340, 410, 380, 290]

telemetry
  demand[T] <- stream("scada://grid-west/load-mw")
               denoise(HampelKalman { window: 5, sigma: 3.0 })
               clamp(min: 100, max: 650)

vars
  p[G, T] >= 0
  u[G, T] binary

minimize TotalOperatingCost:
  sum[g in G, t in T] (c_var[g] * p[g, t] + c_fix[g] * u[g, t])

subject to
  @hard PowerBalance[t in T]:             sum[g in G] p[g, t] == demand[t]
  @hard GenLimits[g in G, t in T]:        p_min[g] * u[g, t] <= p[g, t] <= p_max[g] * u[g, t]
  @soft(250) RampUp[g in G, t in T | t > 1]: p[g, t] - p[g, t - 1] <= ramp[g]
  @soft(500) ReserveMargin[t in T]:       sum[g in G] p_max[g] * u[g, t] >= 1.15 * demand[t]

agent GridDispatchCopilot {
  mode:        "autonomous_verified"
  router:      "meta_fosi_v4"
  uncertainty: robust(set: "budgeted", delta: 0.05, gamma: 2.0)
  on_infeas:   repair(priority: [RampUp, ReserveMargin], max_relax: 0.05)
  guardrail:   verify(primal_tol: 1e-7, dual_tol: 1e-7, mip_gap: 1e-4, forbid_relax: [PowerBalance, GenLimits])
  explain:     report(audience: "grid_operator", format: "markdown_latex", include: [shadow_prices, binding_constraints])
  memory:      "project_ledger"
}

end

solve AgenticUnitCommitment_v040 with auto

plot stacked p[g, t] over t by g { title: "FIRMA v0.4.0 Verified Dispatch Schedule", ylabel: "MW" }
plot line demand[t] as "Demand", sum[g in G] p[g, t] as "Supply" { title: "Demand vs Supply", ylabel: "MW" }
