# 3/7: AMPL (.mod)
# Requires separate .dat & .run files, curly-brace indexing {g in G, t in T: cond}, semicolons.

set G;
set T ordered;

param c_var{G};  param c_fix{G};
param p_min{G};  param p_max{G};  param ramp{G};
param demand{T};

var p{G, T} >= 0;
var u{G, T} binary;

minimize TotalCost:
    sum {g in G, t in T} (c_var[g] * p[g, t] + c_fix[g] * u[g, t]);

subject to Balance {t in T}:
    sum {g in G} p[g, t] = demand[t];

subject to GenLimits {g in G, t in T}:
    p_min[g] * u[g, t] <= p[g, t] <= p_max[g] * u[g, t];

subject to RampUp {g in G, t in T: ord(t) > 1}:
    p[g, t] - p[g, prev(t)] <= ramp[g];
