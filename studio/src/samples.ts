export interface FirmaSample {
  id: string;
  title: string;
  badge: string;
  defaultSolver: string;
  description: string;
  code: string;
}

export const FIRMA_SAMPLES: FirmaSample[] = [
  {
    id: "unit_commitment",
    title: "01. Unit Commitment (MILP)",
    badge: "MILP",
    defaultSolver: "HiGHS",
    description: "Multi-period power system generator commitment with ramping & binary startups.",
    code: `// FIRMA Example 01 — Multi-Period Unit Commitment (MILP)
// Developer: Muhammad Abdillah - Electrical Engineering Study Program - Universitas Pertamina
model UnitCommitment

sets
  G = {Coal_1, Gas_CCGT, Peaker_GT}
  T = 1..6

params
  var_cost[G] = [22, 38, 65]
  fixed_cost[G] = [180, 95, 40]
  p_min[G] = [30, 20, 10]
  p_max[G] = [120, 90, 60]
  ramp[G] = [45, 60, 60]
  demand[T] = [110, 165, 210, 235, 190, 140]

vars
  p[G, T] >= 0
  u[G, T] binary

minimize TotalOperatingCost:
  sum[g in G, t in T] (var_cost[g] * p[g, t] + fixed_cost[g] * u[g, t])

subject to
  PowerBalance[t in T]:      sum[g in G] p[g, t] == demand[t]
  GenLimits[g in G, t in T]: p_min[g] * u[g, t] <= p[g, t] <= p_max[g] * u[g, t]
  RampUp[g in G, t in T | t > 1]: p[g, t] - p[g, t - 1] <= ramp[g]
  RampDown[g in G, t in T | t > 1]: p[g, t - 1] - p[g, t] <= ramp[g]

end

solve UnitCommitment with HiGHS { mip_gap: 0.0001 }

// Charts (Charts & Graphs tab in FIRMA Studio, or firmac run --plots charts.html)
plot stacked p[g, t] over t by g { title: "Generation schedule", ylabel: "MW" }
plot line demand[t] as "demand", sum[g in G] p[g, t] as "supply" { title: "Demand and supply", ylabel: "MW" }
plot heatmap u[g, t] over t by g { title: "Commitment (1 = on)" }
`,
  },
  {
    id: "economic_dispatch_qp",
    title: "02. Economic Dispatch (QP)",
    badge: "QP",
    defaultSolver: "Clarabel",
    description: "Convex quadratic fuel cost dispatch across 4 generating units.",
    code: `// FIRMA Example 02 — Economic Dispatch with Quadratic Generation Cost (QP)
// Solved by Clarabel (compiled into FIRMA) or HiGHS (C API)
model EconomicDispatchQP

sets
  G = {Thermal_A, CCGT_B, Hydro_C, Solar_D}

params
  a[G] = [0.04, 0.06, 0.01, 0.005]
  b[G] = [18, 24, 10, 4]
  p_min[G] = [20, 15, 10, 0]
  p_max[G] = [150, 120, 80, 60]
  total_load = 260

vars
  p[G] >= 0

minimize FuelCost:
  sum[g in G] (a[g] * p[g]^2 + b[g] * p[g])

subject to
  LoadBalance:    sum[g in G] p[g] == total_load
  Limits[g in G]: p_min[g] <= p[g] <= p_max[g]

end

solve EconomicDispatchQP with Clarabel

// Charts (Charts & Graphs tab in FIRMA Studio, or firmac run --plots charts.html)
plot bar p[g] { title: "Optimal dispatch", ylabel: "MW" }
plot pie p[g] { title: "Share of the load" }
plot bar 2 * a[g] * p[g] + b[g] { title: "Marginal cost at the optimum", ylabel: "$/MWh" }
`,
  },
  {
    id: "socp_portfolio",
    title: "03. Robust Portfolio (SOCP + Bridge Demo)",
    badge: "SOCP",
    defaultSolver: "Clarabel",
    description: "Second-Order Cone risk budget. Solved natively with Clarabel; pick HiGHS to try the outer-approximation bridge.",
    code: `// FIRMA Example 03 — Second-Order Cone Programming (SOCP)
// Solved natively by Clarabel (an SOCP solver). TRY THIS: pick HiGHS in the Solver list to see
// the FOSI bridge warn about the SOCP/LP mismatch and offer outer-approximation cutting planes.
model RobustSOCP

sets
  A = {Solar_ETF, Grid_Bond, Battery_Tech, Wind_Trust}

params
  ret[A] = [0.12, 0.05, 0.16, 0.1]
  sigma[A] = [0.18, 0.04, 0.28, 0.14]
  risk_cap = 0.11

vars
  w[A] in [0, 0.65]

maximize ExpectedReturn:
  sum[a in A] ret[a] * w[a]

subject to
  Budget:   sum[a in A] w[a] == 1
  // Second-Order Cone Risk Constraint: || diag(sigma) * w ||_2 <= risk_cap
  RiskCone: norm2(sigma["Solar_ETF"] * w["Solar_ETF"], sigma["Grid_Bond"] * w["Grid_Bond"], sigma["Battery_Tech"] * w["Battery_Tech"], sigma["Wind_Trust"] * w["Wind_Trust"]) <= risk_cap

end

solve RobustSOCP with Clarabel

// Charts (Charts & Graphs tab in FIRMA Studio, or firmac run --plots charts.html)
plot pie w[a] { title: "Portfolio weights" }
plot bar 100 * ret[a] * w[a] as "return", 100 * sigma[a] * w[a] as "risk" { title: "Return and risk contribution", ylabel: "%" }
`,
  },
  {
    id: "sdp_maxcut",
    title: "04. Semidefinite Max-Cut (SDP)",
    badge: "SDP",
    defaultSolver: "Clarabel",
    description: "Positive Semidefinite symmetric matrix cone (X ⪰ 0) solved natively in Rust via Clarabel.rs.",
    code: `// FIRMA Example 04 — Semidefinite Programming (SDP) with Symmetric PSD Cone (X ⪰ 0)
// Solved natively in compiled Rust by Clarabel.rs (Zero FFI Overhead) or SCS!
model MaxCutSDP

params
  n = 3
  C[1..3, 1..3] = [[0, -1, -1],
                   [-1, 0, -1],
                   [-1, -1, 0]]

vars
  X[1..3, 1..3] symmetric

minimize TraceObj:
  trace(C * X)

subject to
  PSD_Cone: X >=_psd 0
  Diag1:    X[1, 1] == 1
  Diag2:    X[2, 2] == 1
  Diag3:    X[3, 3] == 1

end

solve MaxCutSDP with Clarabel

// Charts (Charts & Graphs tab in FIRMA Studio, or firmac run --plots charts.html)
plot heatmap X[i, j] over j by i { title: "Optimal matrix X" }
`,
  },
  {
    id: "stochastic_cvar",
    title: "05. Stochastic Dispatch + CVaR(90%)",
    badge: "STOCHASTIC",
    defaultSolver: "HiGHS",
    description: "Two-stage stochastic capacity investment with Rockafellar-Uryasev CVaR risk linearization.",
    code: `// FIRMA Example 05 — Two-Stage Stochastic Programming with CVaR Risk Measure
// Compiler automatically linearizes CVaR via Rockafellar-Uryasev Deterministic Equivalent!
model StochasticCVaRDispatch

sets
  Omega = {LowWind, Nominal, HighWind, Storm}

params
  prob[Omega] = [0.25, 0.4, 0.25, 0.1]
  load[Omega] = [180, 145, 110, 230]

stage 1
  vars
    cap_invest in [0, 300]
end

stage 2 for w in Omega
  vars
    shortfall[w] >= 0
  subject to
    MeetLoad: cap_invest + shortfall[w] >= load[w]
end

minimize RiskAverseCost:
  100 * cap_invest + 0.7 * E[w in Omega] 320 * shortfall[w]
  + 0.3 * CVaR(0.9)[w in Omega] 320 * shortfall[w]

end

solve StochasticCVaRDispatch with HiGHS

// Charts (Charts & Graphs tab in FIRMA Studio, or firmac run --plots charts.html)
plot bar load[w] as "load", shortfall[w] as "shortfall" { title: "Load and shortfall per scenario", ylabel: "MW" }
plot pie prob[w] { title: "Scenario probabilities" }
`,
  },
  {
    id: "bilevel_bidding",
    title: "06. Bi-Level Strategic Bidding (KKT)",
    badge: "BI-LEVEL",
    defaultSolver: "HiGHS",
    description: "Native follower block automatically reformulated into KKT + Fortuny-Amat Big-M MPEC MILP.",
    code: `// FIRMA Example 06 — Bi-Level Optimization (Leader-Follower Electricity Market Bidding)
// Compiler automatically derives KKT + Fortuny-Amat Big-M Complementarity MILP!
model StrategicBiddingBiLevel

params
  marginal_cost = 18
  price_cap = 85

// Upper-Level Leader Variable
vars
  bid_price in [18, 85]

// Lower-Level Convex Follower (ISO Market Clearing)
follower MarketClearing sees bid_price
  vars
    dispatch >= 0
  minimize
    bid_price * dispatch
  subject to
    Cap: dispatch <= 100 dual mu_max
    Req: dispatch >= 40 dual mu_min
end

maximize LeaderRevenue:
  (price_cap - marginal_cost) * MarketClearing.dispatch - 0.5 * bid_price

end

solve StrategicBiddingBiLevel with HiGHS

// Charts (Charts & Graphs tab in FIRMA Studio, or firmac run --plots charts.html)
plot bar bid_price as "bid price", MarketClearing.dispatch as "dispatch" { title: "Leader bid and market dispatch" }
`,
  },
  {
    id: "robust_capacity_expansion",
    title: "02b. Robust Capacity Expansion (MILP)",
    badge: "MILP",
    defaultSolver: "HiGHS",
    description: "Demand uncertainty across 1000 scenarios, 12 periods, 10 components (GAMS ROTDK SEQ=185 inspired).",
    code: `// FIRMA Example 02b — Robust Capacity Expansion under Demand Uncertainty (MILP)
// Based on GAMS Model Library ROTDK (SEQ=185):
//   Laguna, M., Applying Robust Optimization to Capacity Expansion of One Location
//   in Telecommunications with Demand Uncertainty, Management Science 44, 11 (1998), 101-110.
// Developer: Muhammad Abdillah - Electrical Engineering Study Program - Universitas Pertamina
//
// The first 20 of the 1000 GAMS demand scenarios; the full instance is
// examples/08_robust_capacity_expansion_milp.frm (GAMS optimum 1956.1296).
model RobustCapacityExpansion

sets
  S = 1..20   // demand scenarios
  T = 1..12   // time periods
  J = {C001, C002, C003, C004, C005, C006, C007, C008, C009, C010}   // components

params
  w = 5                                                       // shortage penalty
  c[J] = [18, 84, 55, 31, 30, 23, 36, 86, 8, 51]              // capacity size
  p[J] = [128, 186, 165, 136, 123, 126, 129, 181, 111, 150]   // capacity cost
  dis[t in T] = 0.86^(t - 1)                                  // discount factor
  // Cumulative demand D[t, s]: 12 periods x 20 scenarios
  D[T, S] = [
    [
      37, 57, 60, 38, 47, 44, 41, 65, 44, 41, 47, 54, 53, 64, 43, 46, 63, 45, 65, 61
    ],
    [
      73, 123, 102, 72, 94, 95, 85, 132, 85, 107, 97, 94, 91, 122, 87, 88, 126, 98, 133, 121
    ],
    [
      126, 195, 160, 114, 133, 120, 128, 165, 122, 168, 147, 135, 154, 182, 147, 151, 173, 146,
      188, 176
    ],
    [
      188, 239, 222, 156, 171, 175, 176, 227, 179, 221, 201, 162, 190, 235, 205, 198, 216, 178,
      229, 218
    ],
    [
      226, 287, 280, 201, 220, 231, 218, 297, 231, 272, 247, 226, 257, 296, 259, 237, 268, 229,
      268, 279
    ],
    [
      283, 327, 316, 264, 271, 268, 266, 348, 277, 311, 293, 278, 317, 357, 313, 286, 317, 282,
      306, 345
    ],
    [
      343, 376, 387, 310, 315, 311, 310, 388, 316, 364, 354, 307, 375, 420, 367, 333, 375, 342,
      359, 383
    ],
    [
      386, 423, 444, 353, 378, 346, 350, 442, 364, 409, 407, 368, 425, 475, 413, 389, 424, 389,
      387, 428
    ],
    [
      426, 468, 496, 404, 426, 394, 391, 493, 405, 458, 461, 424, 456, 518, 462, 432, 467, 439,
      428, 486
    ],
    [
      476, 508, 562, 453, 484, 433, 443, 532, 461, 522, 510, 472, 506, 568, 507, 481, 515, 502,
      483, 550
    ],
    [
      516, 578, 625, 485, 528, 469, 493, 589, 516, 564, 566, 530, 558, 615, 538, 510, 550, 554,
      535, 597
    ],
    [
      557, 636, 693, 535, 582, 504, 537, 650, 560, 646, 601, 562, 625, 666, 582, 556, 583, 596,
      612, 636
    ]
  ]

vars
  x[J, T] integer >= 0   // expansion units
  z[S] >= 0              // largest capacity shortage per scenario
  cap[T] free            // installed capacity

minimize TotalCost:
  sum[j in J, t in T] dis[t] * p[j] * x[j, t] + w / 20 * sum[s in S] z[s]

subject to
  CapStart[t in T | t == 1]:  cap[t] == sum[j in J] c[j] * x[j, t]
  CapBalance[t in T | t > 1]: cap[t] == cap[t - 1] + sum[j in J] c[j] * x[j, t]
  Shortage[t in T, s in S]:   cap[t] + z[s] >= D[t, s]

end

solve RobustCapacityExpansion with HiGHS { mip_gap: 0.0001 }

// Charts (Charts & Graphs tab in FIRMA Studio, or firmac run --plots charts.html)
plot stacked x[j, t] over t by j { title: "Expansion units per period" }
plot line cap[t] { title: "Installed capacity", ylabel: "MW" }
plot histogram z[s] { title: "Capacity shortage over the scenarios" }
`,
  },
  {
    id: "csv_excel_power",
    title: "07. 24-Hour Power Dispatch (CSV & Excel)",
    badge: "CSV/EXCEL",
    defaultSolver: "HiGHS",
    description: "Reads 6 generators and 24-hour demand profile directly from bundled CSV/Excel datasets!",
    code: `// FIRMA Example 07 — External CSV / Excel Driven 24-Hour Power System Dispatch
// Reads generator specs & 24h load profile directly via Rust calamine + csv!
model PowerSystemFromExcelCSV

sets
  G = csv("data/generators.csv", "generator")
  T = csv("data/load_profile_24h.csv", "hour")

params
  cost[G] = csv("data/generators.csv", "var_cost")
  p_min[G] = csv("data/generators.csv", "p_min")
  p_max[G] = csv("data/generators.csv", "p_max")
  demand[T] = csv("data/load_profile_24h.csv", "demand_mw")

vars
  p[G, T] >= 0
  u[G, T] binary

minimize TotalSystemCost:
  sum[g in G, t in T] cost[g] * p[g, t]

subject to
  Balance[t in T]:        sum[g in G] p[g, t] == demand[t]
  Bounds[g in G, t in T]: p_min[g] * u[g, t] <= p[g, t] <= p_max[g] * u[g, t]

end

solve PowerSystemFromExcelCSV with HiGHS

// Charts (Charts & Graphs tab in FIRMA Studio, or firmac run --plots charts.html)
plot stacked p[g, t] over t by g { title: "24-hour dispatch", ylabel: "MW" }
plot line demand[t] { title: "Load profile", ylabel: "MW" }
plot heatmap u[g, t] over t by g { title: "Commitment (1 = on)" }
`,
  },
];
