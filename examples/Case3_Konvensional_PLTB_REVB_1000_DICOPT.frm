// ============================================================================
// Power-Gas Nexus SCUC — Case 3: Conventional + Wind 1000 MW + ESS (EXACT MINLP)
// IEEE 24-Bus + Belgian 20-Node Gas Network
// 100% GAMS-faithful conversion of Case3_Konvensional_PLTB_REVB_1000.gms
// Solved directly with FIRMA's native Rust Outer-Approximation MINLP solver (`Rust_MINLP_OA`).
//
// GAMS fidelity fixes included:
//   1. SOC[b, 24] == SOC0[b] (= 0.16 * SOCMax[b] / Sbase) overrides the 0.2*SOCMax
//      lower bound at t = 24 (matching GAMS `SOC.fx(bus,'t24') = SOC0(bus)`).
//   2. End-of-horizon minimum up/down-time constraints (Uptime2, Dntime2) included.
//   3. Exact GAMS pipe flow bounds `sqrt(C2mn * (pup^2 - plo^2))`.
// ============================================================================

model PowerGasNexus_Case3_PLTB_REVB_1000_DICOPT

sets
  B   = 1..24
  G   = {g1, g2, g3, g4, g5, g6, g7, g8, g9, g10, g11, g12}
  T   = 1..24
  GN  = {Anderlues, Antwerpen, Arlon, Berneau, Blaregnies, Brugge, Dudzele,
         Gent, Liege, Loenhout, Mons, Namur, Petange, Peronnes, Sinsin,
         Voeren, Wanze, Warnand, Zeebrugge, Zomergem}
  A   = {L1, L2, L3, L4, L5, L6, L7, L8, L9, L10, L11, L12,
         L13, L14, L15, L16, L17, L18, L19, L20, L21, L22, L23, L24}

params
  Sbase  = 100.0
  VOLL   = 10000.0
  VOLW   = 50.0
  eta_c1 = 0.95
  eta_d1 = 0.95
  pi     = 3.141592653589793
  line_derate = 1.0

  // --- Generator Technical & Economic Parameters (12 Units) ---
  Pmax[G]   = [400, 400, 152, 152, 155, 155, 310, 350, 350, 591, 60, 300]
  Pmin[G]   = [100, 100, 30.4, 30.4, 54.25, 54.25, 108.5, 140, 75, 206.85, 12, 0]
  b_cost[G] = [5.47, 5.47, 13.32, 13.32, 16.0, 10.52, 10.52, 10.89, 20.7, 20.93, 26.11, 0.0]
  CostSD[G] = [0, 0, 1430.4, 1430.4, 0, 312, 624, 2298, 1725, 3056.7, 437, 0]
  CostST[G] = [0, 0, 1430.4, 1430.4, 0, 312, 624, 2298, 1725, 3056.7, 437, 0]
  RU[G]     = [47, 47, 14, 14, 21, 21, 21, 28, 49, 21, 7, 35]
  RD[G]     = [47, 47, 14, 14, 21, 21, 21, 28, 49, 21, 7, 35]
  SU[G]     = [105, 106, 43, 44, 65, 66, 112, 154, 77, 213, 19, 315]
  SD_r[G]   = [108, 112, 45, 57, 77, 73, 125, 162, 80, 228, 31, 326]
  UT[G]     = [1, 1, 8, 8, 8, 8, 8, 8, 8, 12, 4, 0]
  DT[G]     = [1, 1, 4, 4, 8, 8, 8, 8, 8, 10, 2, 0]
  uini[G]   = [1, 1, 1, 1, 0, 1, 1, 1, 0, 0, 0, 1]
  U0[G]     = [5, 6, 2, 2, 0, 10, 10, 5, 0, 0, 0, 2]
  S0[G]     = [0, 0, 0, 0, 2, 0, 0, 0, 2, 8, 1, 0]
  Lj[g in G] = min(24, max(0, (UT[g] - U0[g]) * uini[g]))
  Fj[g in G] = min(24, max(0, (DT[g] - S0[g]) * (1 - uini[g])))

  // --- Wind (PLTB) Installed Capacity (Total = 1000 MW) ---
  Wcap[B] = {
    3: 150, 4: 50, 10: 100, 14: 150, 17: 250, 20: 100, 24: 200
  }

  // --- Battery Energy Storage System (REVB / ESS) ---
  SOCMax[B] = {
    14: 5.0, 17: 5.0, 24: 5.0
  }
  SOC0[b in B] = 0.2 * SOCMax[b] * 0.8 / Sbase

  GB[B, G] = {
    (18, g1): 1, (21, g2): 1, (1, g3): 1, (2, g4): 1,
    (15, g5): 1, (16, g6): 1, (23, g7): 1, (23, g8): 1,
    (7, g9): 1, (13, g10): 1, (15, g11): 1, (22, g12): 1
  }
  GElink[GN, G] = {
    (Loenhout, g12): 1, (Voeren, g6): 1, (Sinsin, g3): 1, (Petange, g4): 1
  }

  Pd[B] = {
    1: 108, 2: 97, 3: 180, 4: 74, 5: 71, 6: 136, 7: 125, 8: 171,
    9: 175, 10: 195, 13: 265, 14: 194, 15: 317, 16: 100,
    18: 333, 19: 181, 20: 128
  }

  bx_raw[B, B] = {
    (1, 2): 0.0139, (1, 3): 0.2112, (1, 5): 0.0845, (2, 4): 0.1267, (2, 6): 0.1920,
    (3, 9): 0.1190, (3, 24): 0.0839, (4, 9): 0.1037, (5, 10): 0.0883, (6, 10): 0.0605,
    (7, 8): 0.0614, (8, 9): 0.1651, (8, 10): 0.1651, (9, 11): 0.0839, (9, 12): 0.0839,
    (10, 11): 0.0839, (10, 12): 0.0839, (11, 13): 0.0476, (11, 14): 0.0418,
    (12, 13): 0.0476, (12, 23): 0.0966, (13, 23): 0.0865, (14, 16): 0.0389,
    (15, 16): 0.0173, (15, 21): 0.0245, (15, 24): 0.0519, (16, 17): 0.0259,
    (16, 19): 0.0231, (17, 18): 0.0144, (17, 22): 0.1053, (18, 21): 0.01295,
    (19, 20): 0.0198, (20, 23): 0.0108, (21, 22): 0.0678
  }
  blim_raw[B, B] = {
    (1, 2): 175, (1, 3): 175, (1, 5): 175, (2, 4): 175, (2, 6): 175,
    (3, 9): 175, (3, 24): 400, (4, 9): 175, (5, 10): 175, (6, 10): 175,
    (7, 8): 175, (8, 9): 175, (8, 10): 175, (9, 11): 400, (9, 12): 400,
    (10, 11): 400, (10, 12): 400, (11, 13): 500, (11, 14): 500,
    (12, 13): 500, (12, 23): 500, (13, 23): 500, (14, 16): 500,
    (15, 16): 500, (15, 21): 1000, (15, 24): 500, (16, 17): 500,
    (16, 19): 500, (17, 18): 500, (17, 22): 500, (18, 21): 1000,
    (19, 20): 1000, (20, 23): 1000, (21, 22): 500
  }
  bx[i in B, j in B]   = bx_raw[i, j] + bx_raw[j, i]
  blim[i in B, j in B] = (blim_raw[i, j] + blim_raw[j, i]) * line_derate
  bij[i in B, j in B]  = 1.0 / max(bx[i, j], 1e-9)

  WD_w[T] = [0.0786666666666667, 0.0866666666666667, 0.117333333333333, 0.258666666666667,
             0.361333333333333,  0.566666666666667,  0.650666666666667, 0.566666666666667,
             0.484,              0.548,              0.757333333333333, 0.710666666666667,
             0.870666666666667,  0.932,              0.966666666666667, 1.0,
             0.869333333333333,  0.665333333333333,  0.656,             0.561333333333333,
             0.565333333333333,  0.556,              0.724,             0.84]
  WD_d[T] = [0.684511335492475, 0.644122690036197, 0.61306915602972, 0.599733282530006,
             0.588874071251667, 0.5980186702229,   0.626786054486569, 0.651743189178891,
             0.706039245570585, 0.787007048961707, 0.839016955610593, 0.852733854067441,
             0.870642027052772, 0.834254143646409, 0.816536483139646, 0.819394170318156,
             0.874071251666984, 1.0,               0.983615926843208, 0.936368832158506,
             0.887597637645266, 0.809297008954087, 0.74585635359116,  0.733473042484283]
  WD_g[T] = [0.86, 0.88, 0.87, 0.82, 0.79, 0.77, 0.74, 0.71, 0.70, 0.69, 0.67, 0.67,
             0.68, 0.69, 0.70, 0.70, 0.73, 0.76, 0.80, 0.84, 0.90, 0.93, 0.97, 1.00]

  gas_sup[GN] = {
    Anderlues: 1.2, Dudzele: 8.4, Loenhout: 4.8, Peronnes: 0.96, Voeren: 22.01, Zeebrugge: 11.59
  }
  gas_Sd[GN] = {
    Antwerpen: 4.03, Arlon: 0.22, Blaregnies: 15.62, Brugge: 3.92, Gent: 5.26,
    Liege: 6.39, Mons: 6.85, Namur: 2.12, Petange: 1.92, Peronnes: 1.92
  }
  gas_plo[GN] = {
    Antwerpen: 1.25, Blaregnies: 2.08, Brugge: 1.25, Gent: 1.25, Liege: 1.25,
    Petange: 1.04, Peronnes: 1.04, Voeren: 2.08
  }
  gas_pup[GN] = {
    Anderlues: 66.2, Antwerpen: 80, Arlon: 66.2, Berneau: 66.2, Blaregnies: 66.2,
    Brugge: 80, Dudzele: 77, Gent: 80, Liege: 66.2, Loenhout: 77, Mons: 66.2,
    Namur: 66.2, Petange: 66.2, Peronnes: 66.2, Sinsin: 63, Voeren: 66.2,
    Wanze: 66.2, Warnand: 66.2, Zeebrugge: 77, Zomergem: 80
  }
  gas_c[GN] = {
    Dudzele: 2.28, Loenhout: 2.28, Peronnes: 1.68, Voeren: 1.68, Zeebrugge: 2.28
  }

  arc_from[A, GN] = {
    (L1, Zeebrugge): 1, (L2, Zeebrugge): 1, (L3, Dudzele): 1, (L4, Dudzele): 1,
    (L5, Brugge): 1, (L6, Loenhout): 1, (L7, Antwerpen): 1, (L8, Gent): 1,
    (L9, Zomergem): 1, (L10, Voeren): 1, (L11, Voeren): 1, (L12, Berneau): 1,
    (L13, Berneau): 1, (L14, Liege): 1, (L15, Liege): 1, (L16, Warnand): 1,
    (L17, Namur): 1, (L18, Anderlues): 1, (L19, Peronnes): 1, (L20, Mons): 1,
    (L21, Warnand): 1, (L22, Wanze): 1, (L23, Sinsin): 1, (L24, Arlon): 1
  }
  arc_to[A, GN] = {
    (L1, Dudzele): 1, (L2, Dudzele): 1, (L3, Brugge): 1, (L4, Brugge): 1,
    (L5, Zomergem): 1, (L6, Antwerpen): 1, (L7, Gent): 1, (L8, Zomergem): 1,
    (L9, Peronnes): 1, (L10, Berneau): 1, (L11, Berneau): 1, (L12, Liege): 1,
    (L13, Liege): 1, (L14, Warnand): 1, (L15, Warnand): 1, (L16, Namur): 1,
    (L17, Anderlues): 1, (L18, Peronnes): 1, (L19, Mons): 1, (L20, Blaregnies): 1,
    (L21, Wanze): 1, (L22, Sinsin): 1, (L23, Arlon): 1, (L24, Petange): 1
  }
  C2mn[A] = [9.07027, 9.07027, 6.04685, 6.04685, 1.39543, 0.10025, 0.14865, 0.22689,
             0.65965, 7.25622, 0.10803, 1.81405, 0.02701, 1.45124, 0.02161, 0.86384,
             0.90703, 7.25622, 3.62811, 1.45124, 0.05144, 0.00642, 0.00170, 0.02782]
  act[A]  = [0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0]
  // Exact GAMS delta_p_max = pressure.up(gn) - pressure.lo(gn) = pup(gn)^2 - plo(gn)^2
  P_from_span_sq[A] = [5929.0, 5929.0, 5929.0, 5929.0, 6398.4375, 5929.0, 6398.4375, 6398.4375,
                       6400.0, 4378.1136, 4378.1136, 4382.44, 4382.44, 4380.8775, 4380.8775, 4382.44,
                       4382.44, 4382.44, 4381.3584, 4382.44, 4382.44, 4382.44, 3969.0, 4382.44]
  Fmax[a in A] = sqrt(C2mn[a] * P_from_span_sq[a])
  Fmin[a in A] = (1 - act[a]) * (-Fmax[a])

vars
  // --- Electrical, Wind, ESS & SCUC Decision Variables ---
  Pg[g in G, t in T]          in [0, Pmax[g] / Sbase]
  pu[g in G, t in T]          in [0, Pmax[g] / Sbase]
  StC[G, T]                   >= 0
  SDC[G, T]                   >= 0
  u[G, T]                     binary
  y[G, T]                     binary
  za[G, T]                    binary
  delta[B, T]                 in [-pi / 2, pi / 2]
  Pij[i in B, j in B, t in T] in [-blim[i, j] / Sbase, blim[i, j] / Sbase]
  lsh[b in B, t in T]         in [0, WD_d[t] * Pd[b] / Sbase]
  Pw[b in B, t in T]          in [0, WD_w[t] * Wcap[b] / Sbase]
  Pwc[b in B, t in T]         in [0, WD_w[t] * Wcap[b] / Sbase]
  Pc[b in B, t in T]          in [0, 0.8 * SOCMax[b] / Sbase]
  Pd_ess[b in B, t in T]      in [0, 0.8 * SOCMax[b] / Sbase]
  // Lower bound allows SOC0[b] at t = 24 (GAMS SOC.fx overrides SOC.lo at t24);
  // t < 24 lower bound of 0.2 * SOCMax[b] / Sbase is enforced in EssSocMin below.
  SOC[b in B, t in T]         in [SOC0[b], 0.8 * SOCMax[b] / Sbase]
  EC_t[T]                     >= 0
  Gc_t[T]                     >= 0

  // --- Natural Gas Network Decision Variables (Exact Nonlinear Weymouth MINLP) ---
  sg[n in GN, t in T]         in [0, gas_sup[n]]
  pressure[n in GN, t in T]   in [gas_plo[n]^2, gas_pup[n]^2]
  f[a in A, t in T]           in [Fmin[a], Fmax[a]]

minimize TotalSystemCost:
  sum[t in T] (EC_t[t] + Gc_t[t])

subject to
  // --- 1. DC Optimal Power Flow, Wind & Battery ESS ---
  SlackAngle[t in T]:
    delta[13, t] == 0

  LineFlow[i in B, j in B, t in T | blim[i, j] > 0]:
    Pij[i, j, t] == bij[i, j] * (delta[i, t] - delta[j, t])

  PowerBalance[b in B, t in T]:
    lsh[b, t] + Pw[b, t] + sum[g in G | GB[b, g] > 0] Pg[g, t]
      + (-Pc[b, t] + Pd_ess[b, t]) - WD_d[t] * Pd[b] / Sbase
      == sum[j in B | blim[b, j] > 0] Pij[b, j, t]

  WindCurtail[b in B, t in T | Wcap[b] > 0]:
    Pwc[b, t] == WD_w[t] * Wcap[b] / Sbase - Pw[b, t]

  EssComplementarity[b in B, t in T | SOCMax[b] > 0]:
    Pc[b, t] * eta_c1 * Pd_ess[b, t] / eta_d1 == 0

  EssSocMin[b in B, t in T | SOCMax[b] > 0 and t < 24]:
    SOC[b, t] >= 0.2 * SOCMax[b] / Sbase

  EssSocInit[b in B | SOCMax[b] > 0]:
    SOC[b, 1] == SOC0[b] + Pc[b, 1] * eta_c1 - Pd_ess[b, 1] / eta_d1

  EssSocDyn[b in B, t in T | SOCMax[b] > 0 and t > 1]:
    SOC[b, t] == SOC[b, t - 1] + Pc[b, t] * eta_c1 - Pd_ess[b, t] / eta_d1

  EssSocFinal[b in B | SOCMax[b] > 0]:
    SOC[b, 24] == SOC0[b]

  // --- 2. Security-Constrained Unit Commitment (SCUC) ---
  CommitmentInit[g in G]:
    u[g, 1] == uini[g] + y[g, 1] - za[g, 1]

  CommitmentLogic[g in G, t in T | t > 1]:
    u[g, t] == u[g, t - 1] + y[g, t] - za[g, t]

  StartupCost[g in G, t in T]:
    StC[g, t] >= CostST[g] * y[g, t]

  ShutdownCost[g in G, t in T]:
    SDC[g, t] >= CostSD[g] * za[g, t]

  GenMin[g in G, t in T]:
    Pg[g, t] >= Pmin[g] * u[g, t] / Sbase

  GenUpper[g in G, t in T]:
    Pg[g, t] <= pu[g, t]

  RampUpLimit[g in G, t in T | t > 1]:
    pu[g, t] <= Pg[g, t - 1] + u[g, t - 1] * RU[g] / Sbase + y[g, t] * SU[g] / Sbase

  RampDownLimit[g in G, t in T | t > 1]:
    Pg[g, t - 1] - Pg[g, t] <= u[g, t] * RD[g] / Sbase + za[g, t] * SD_r[g] / Sbase

  ShutdownRamp[g in G, t in T | t < 24]:
    pu[g, t] <= (u[g, t] - za[g, t + 1]) * Pmax[g] / Sbase + za[g, t + 1] * SD_r[g] / Sbase

  MinUpInit[g in G | Lj[g] > 0]:
    sum[t in T | t <= Lj[g]] (1 - u[g, t]) == 0

  MinUpEnd[g in G | UT[g] > 1]:
    sum[t in T | t > 24 - UT[g] + 1] (u[g, t] - y[g, t]) >= 0

  MinUpWindow[g in G, t in T | UT[g] > 1 and t > Lj[g] and t <= 24 - UT[g] + 1]:
    sum[h in T | h >= t and h < t + UT[g]] u[g, h] >= UT[g] * y[g, t]

  MinDownInit[g in G | Fj[g] > 0]:
    sum[t in T | t <= Fj[g]] u[g, t] == 0

  MinDownEnd[g in G | DT[g] > 1]:
    sum[t in T | t > 24 - DT[g] + 1] (1 - u[g, t] - za[g, t]) >= 0

  MinDownWindow[g in G, t in T | DT[g] > 1 and t > Fj[g] and t <= 24 - DT[g] + 1]:
    sum[h in T | h >= t and h < t + DT[g]] (1 - u[g, h]) >= DT[g] * za[g, t]

  // --- 3. Natural Gas Network & Exact Nonlinear Weymouth Equations (MINLP) ---
  GasNodeBalance[n in GN, t in T]:
    sum[a in A | arc_from[a, n] > 0] f[a, t]
      == sum[a in A | arc_to[a, n] > 0] f[a, t]
       + sg[n, t]
       - WD_g[t] * gas_Sd[n]
       - sum[g in G | GElink[n, g] > 0] (Pg[g, t] * b_cost[g] * Sbase / 35315.0)

  WeymouthPassive[a in A, t in T | act[a] == 0]:
    f[a, t] * abs(f[a, t])
      == C2mn[a] * (
        sum[n in GN | arc_from[a, n] > 0] pressure[n, t]
        - sum[m in GN | arc_to[a, m] > 0] pressure[m, t]
      )

  WeymouthCompressor[a in A, t in T | act[a] == 1]:
    f[a, t]^2
      >= C2mn[a] * (
        sum[n in GN | arc_from[a, n] > 0] pressure[n, t]
        - sum[m in GN | arc_to[a, m] > 0] pressure[m, t]
      )

  // --- 4. Hourly Cost Accounting ---
  HourlyElectricCost[t in T]:
    EC_t[t] == sum[g in G] (Pg[g, t] * b_cost[g] * Sbase)
             + sum[b in B | Pd[b] > 0] (VOLL * lsh[b, t] * Sbase)
             + sum[b in B | Wcap[b] > 0] (VOLW * Pwc[b, t] * Sbase)

  HourlyGasCost[t in T]:
    Gc_t[t] == sum[n in GN | gas_sup[n] > 0] (35315.0 * gas_c[n] * sg[n, t])

end

solve PowerGasNexus_Case3_PLTB_REVB_1000_DICOPT with Rust_MINLP_OA { stop: 1, maxcycles: 20, mip_gap: 0.0001, time_limit: 120 }

plot stacked Pg[g, t] * Sbase over t in T by g in G { title: "Case 3 (Rust_MINLP_OA): Generator Dispatch", xlabel: "Hour (t)", ylabel: "Active Power (MW)" }
plot line sum[b in B] (Pw[b, t] * Sbase) as "Wind Dispatch (MW)", sum[b in B] (Pwc[b, t] * Sbase) as "Wind Curtailment (MW)" over t in T { title: "Case 3 (Rust_MINLP_OA): Wind Dispatch & Curtailment", xlabel: "Hour (t)", ylabel: "Power (MW)" }
plot line sum[b in B | SOCMax[b] > 0] (SOC[b, t] * Sbase) as "Total ESS SOC (MWh)" over t in T { title: "Case 3 (Rust_MINLP_OA): Battery ESS State of Charge", xlabel: "Hour (t)", ylabel: "Energy (MWh)" }
plot area EC_t[t] as "Electric Cost ($)", Gc_t[t] as "Gas Cost ($)" over t in T { title: "Case 3 (Rust_MINLP_OA): Hourly Operating Cost", xlabel: "Hour (t)", ylabel: "Cost ($)" }
