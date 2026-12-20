// 1/7: FIRMA v0.4.0 (.frm)
// Single-pass, zero semicolons, chained bounds, [i in I | cond], native `agent` & `plot`.

model UnitCommitment

sets
  G = {Coal, Gas, Peaker}
  T = 1..6

params
  c_var[G]  = [22, 38, 65]
  c_fix[G]  = [500, 200, 50]
  p_min[G]  = [80, 30, 10]
  p_max[G]  = [300, 180, 100]
  ramp[G]   = [70, 90, 100]
  demand[T] = [210, 260, 340, 410, 380, 290]

vars
  p[G, T] >= 0
  u[G, T] binary

minimize TotalCost:
  sum[g in G, t in T] (c_var[g] * p[g, t] + c_fix[g] * u[g, t])

subject to
  @hard Balance[t in T]:             sum[g in G] p[g, t] == demand[t]
  @hard GenLimits[g in G, t in T]:   p_min[g] * u[g, t] <= p[g, t] <= p_max[g] * u[g, t]
  @soft(200) RampUp[g in G, t in T | t > 1]: p[g, t] - p[g, t - 1] <= ramp[g]

agent DispatchAgent {
  router:    "meta_fosi_v4"
  on_infeas: repair(priority: [RampUp], max_relax: 0.05)
  guardrail: verify(primal_tol: 1e-7, mip_gap: 1e-4, forbid_relax: [Balance, GenLimits])
  explain:   report(audience: "operator", include: [shadow_prices])
}

end

solve UnitCommitment with auto
plot stacked p[g, t] over t by g { title: "Dispatch Schedule", ylabel: "MW" }
