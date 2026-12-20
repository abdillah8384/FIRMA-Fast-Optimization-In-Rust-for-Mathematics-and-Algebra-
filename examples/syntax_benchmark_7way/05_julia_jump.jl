# 5/7: Julia / JuMP (.jl)
# Embedded macro DSL (@variable, @objective, @constraint); requires LLVM JIT warm-up (TTFS).

using JuMP, HiGHS

G = [:Coal, :Gas, :Peaker]
T = 1:6
c_var  = Dict(:Coal => 22,  :Gas => 38,  :Peaker => 65)
c_fix  = Dict(:Coal => 500, :Gas => 200, :Peaker => 50)
p_min  = Dict(:Coal => 80,  :Gas => 30,  :Peaker => 10)
p_max  = Dict(:Coal => 300, :Gas => 180, :Peaker => 100)
ramp   = Dict(:Coal => 70,  :Gas => 90,  :Peaker => 100)
demand = [210, 260, 340, 410, 380, 290]

model = Model(HiGHS.Optimizer)
set_attribute(model, "mip_rel_gap", 1e-4)

@variable(model, p[g in G, t in T] >= 0)
@variable(model, u[g in G, t in T], Bin)

@objective(model, Min, sum(c_var[g] * p[g, t] + c_fix[g] * u[g, t] for g in G, t in T))

@constraint(model, Balance[t in T], sum(p[g, t] for g in G) == demand[t])
@constraint(model, GenMin[g in G, t in T], p[g, t] >= p_min[g] * u[g, t])
@constraint(model, GenMax[g in G, t in T], p[g, t] <= p_max[g] * u[g, t])
@constraint(model, RampUp[g in G, t in T; t > 1], p[g, t] - p[g, t - 1] <= ramp[g])

optimize!(model)
