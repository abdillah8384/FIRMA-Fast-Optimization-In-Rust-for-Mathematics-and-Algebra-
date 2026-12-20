# 6/7: Pyomo (.py)
# Python OOP modeling (ConcreteModel, rule lambdas, Constraint.Skip); interpreter overhead on large models.

import pyomo.environ as pyo

m = pyo.ConcreteModel("UnitCommitment")
m.G = pyo.Set(initialize=["Coal", "Gas", "Peaker"])
m.T = pyo.RangeSet(1, 6)

c_var  = {"Coal": 22,  "Gas": 38,  "Peaker": 65}
c_fix  = {"Coal": 500, "Gas": 200, "Peaker": 50}
p_min  = {"Coal": 80,  "Gas": 30,  "Peaker": 10}
p_max  = {"Coal": 300, "Gas": 180, "Peaker": 100}
ramp   = {"Coal": 70,  "Gas": 90,  "Peaker": 100}
demand = {1: 210, 2: 260, 3: 340, 4: 410, 5: 380, 6: 290}

m.p = pyo.Var(m.G, m.T, domain=pyo.NonNegativeReals)
m.u = pyo.Var(m.G, m.T, domain=pyo.Binary)

m.TotalCost = pyo.Objective(
    expr=sum(c_var[g] * m.p[g, t] + c_fix[g] * m.u[g, t] for g in m.G for t in m.T),
    sense=pyo.minimize,
)

m.Balance = pyo.Constraint(m.T, rule=lambda m, t: sum(m.p[g, t] for g in m.G) == demand[t])
m.GenMin  = pyo.Constraint(m.G, m.T, rule=lambda m, g, t: m.p[g, t] >= p_min[g] * m.u[g, t])
m.GenMax  = pyo.Constraint(m.G, m.T, rule=lambda m, g, t: m.p[g, t] <= p_max[g] * m.u[g, t])
m.RampUp  = pyo.Constraint(
    m.G, m.T,
    rule=lambda m, g, t: pyo.Constraint.Skip if t == 1 else m.p[g, t] - m.p[g, t - 1] <= ramp[g],
)

solver = pyo.SolverFactory("appsi_highs")
res = solver.solve(m)
