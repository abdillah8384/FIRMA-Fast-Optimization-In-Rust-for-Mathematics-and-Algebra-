% 7/7: MATLAB Optimization Toolbox (.m)
% Matrix/array-oriented problem-based API; lacks native symbolic sets, conic/bilevel/agent syntax.

c_var  = [22; 38; 65];
c_fix  = [500; 200; 50];
p_min  = [80; 30; 10];
p_max  = [300; 180; 100];
ramp   = [70; 90; 100];
demand = [210, 260, 340, 410, 380, 290];

prob = optimproblem('ObjectiveSense', 'minimize');
p = optimvar('p', 3, 6, 'LowerBound', 0);
u = optimvar('u', 3, 6, 'Type', 'integer', 'LowerBound', 0, 'UpperBound', 1);

prob.Objective = sum(sum(c_var .* p + c_fix .* u));
prob.Constraints.Balance = sum(p, 1) == demand;
prob.Constraints.GenMin  = p >= p_min .* u;
prob.Constraints.GenMax  = p <= p_max .* u;
prob.Constraints.RampUp  = p(:, 2:6) - p(:, 1:5) <= ramp;

opts = optimoptions('intlinprog', 'RelativeGapTolerance', 1e-4);
[sol, fval] = solve(prob, 'Options', opts);
