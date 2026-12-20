* 2/7: GAMS (.gms)
* Two-pass Equations, =e=/=l=/=g= operators, $(ord(t)>1) dollar conditional, mandatory semicolons.

Sets
  g / Coal, Gas, Peaker /
  t / t1*t6 /;

Parameters
  c_var(g)  / Coal 22,  Gas 38,  Peaker 65 /
  c_fix(g)  / Coal 500, Gas 200, Peaker 50 /
  p_min(g)  / Coal 80,  Gas 30,  Peaker 10 /
  p_max(g)  / Coal 300, Gas 180, Peaker 100 /
  ramp(g)   / Coal 70,  Gas 90,  Peaker 100 /
  demand(t) / t1 210, t2 260, t3 340, t4 410, t5 380, t6 290 /;

Variables z, p(g,t), u(g,t);
Positive Variable p;
Binary Variable   u;

Equations ObjDef, Balance(t), GenMin(g,t), GenMax(g,t), RampUp(g,t);

ObjDef..                   z =e= sum((g,t), c_var(g)*p(g,t) + c_fix(g)*u(g,t));
Balance(t)..               sum(g, p(g,t)) =e= demand(t);
GenMin(g,t)..              p(g,t) =g= p_min(g)*u(g,t);
GenMax(g,t)..              p(g,t) =l= p_max(g)*u(g,t);
RampUp(g,t)$(ord(t) > 1).. p(g,t) - p(g,t-1) =l= ramp(g);

Model UnitCommitment / all /;
Option optcr = 0.0001;
Solve UnitCommitment using MIP minimizing z;
