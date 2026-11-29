//! The last step for a network whose flow [`super::refine`] could not
//! prove optimal: branch and bound on its integer program, in the flow
//! formulation, by `microlp`.
//!
//! [`super::refine`]'s rounds stop short of the optimum where the cheaper
//! flows differ from the current one in *parity*: which odd cycles of the
//! templates take a unit, paired across the network. Settling that exactly
//! is a weighted matching problem (Bi-MDF's exact solver); here it is left
//! to a branch and bound. The program is the network itself: an integer
//! per edge within [`WINDOW`] of the current flow, a balance per node, and
//! each edge's convex cost in unit pieces. Its relaxation is the same
//! half-integral one [`super::refine`] reads, so it is tight, and it starts
//! from a flow that is already close: the search closes most of the gap in
//! few nodes, where the same solver on the old formulation needed its
//! whole budget from a heuristic start.

use microlp::{ComparisonOp, OptimizationDirection, Problem, SolveOptions, Variable};

use super::{Cost, Network};

/// How far the program may move an edge's flow from the start.
pub const WINDOW: i64 = 4;
/// The search stops when its answer is within this share of the bound.
const GAP: f64 = 1e-4;

/// Lowers the cost of the feasible flow `f` by a branch and bound of at
/// most `nodes` nodes. Returns whether `f` changed.
pub fn polish(net: &Network, f: &mut [i64], nodes: u64) -> bool {
    if !net.is_feasible(f) {
        return false;
    }
    let mut p = Problem::new(OptimizationDirection::Minimize);
    let mut warm: Vec<(Variable, f64)> = Vec::new();
    let mut x_of: Vec<Variable> = Vec::with_capacity(f.len());
    for (e, &x) in net.edges.iter().zip(f.iter()) {
        let lo = e.lower.max(x - WINDOW).clamp(i32::MIN as i64, i32::MAX as i64);
        let hi = e.upper.min(x + WINDOW).clamp(i32::MIN as i64, i32::MAX as i64);
        let slope = if let Cost::Linear(slope) = e.cost { slope } else { 0.0 };
        let v = p.add_integer_var(slope, (lo as i32, hi as i32));
        warm.push((v, x as f64));
        x_of.push(v);
        match e.cost {
            Cost::Zero | Cost::Linear(_) => {}
            Cost::Deviation { .. } => {
                // x = lo + Σ z_k, one piece per unit step with that step's
                // slope; convex, so a minimum fills them in order.
                let mut row = vec![(v, 1.0)];
                for k in lo..hi {
                    let z = p.add_var(e.cost.at(k + 1) - e.cost.at(k), (0.0, 1.0));
                    row.push((z, -1.0));
                    warm.push((z, if x > k { 1.0 } else { 0.0 }));
                }
                p.add_constraint(row, ComparisonOp::Eq, lo as f64);
            }
        }
    }
    let mut rows: Vec<Vec<(Variable, f64)>> = vec![Vec::new(); net.nodes];
    for (e, &v) in net.edges.iter().zip(&x_of) {
        for end in e.ends {
            let row = &mut rows[end.node as usize];
            match row.iter_mut().find(|(w, _)| *w == v) {
                Some((_, c)) => *c += f64::from(end.sign),
                None => row.push((v, f64::from(end.sign))),
            }
        }
    }
    for row in rows.into_iter().filter(|r| !r.is_empty()) {
        p.add_constraint(row, ComparisonOp::Eq, 0.0);
    }
    let mut options = SolveOptions::default();
    options.node_limit = Some(nodes.max(1));
    options.mip_gap = GAP;
    options.warm_start = Some(warm);
    let Some(next) = p.solve_with(options).ok().and_then(|outcome| {
        let solution = outcome.solution()?;
        Some(x_of.iter().map(|&v| solution.var_value_raw(v).round() as i64).collect::<Vec<i64>>())
    }) else {
        return false;
    };
    if net.is_feasible(&next) && net.cost(&next) < net.cost(f) - 1e-9 {
        f.copy_from_slice(&next);
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flow::End;

    #[test]
    fn polishing_settles_parity_the_rounds_cannot() {
        // A triangle of tail-tail edges (an odd cycle) fed by three head
        // edges from a border node with a draining loop: the cheapest flow
        // puts 2 on each feeder, while the start has 3, 1 and 2.
        let mut net = Network::default();
        let (a, b, c, d) = (net.add_node(), net.add_node(), net.add_node(), net.add_node());
        let deviation = Cost::Deviation { target: 2.0, weight: 1.0 };
        for (u, v) in [(a, b), (b, c), (c, a)] {
            net.add_edge(End::tail(u), End::tail(v), 0, 20, Cost::Zero);
        }
        for u in [a, b, c] {
            net.add_edge(End::head(u), End::head(d), 0, 20, deviation);
        }
        net.add_edge(End::tail(d), End::tail(d), 0, 20, Cost::Zero);
        let mut f = vec![1, 0, 2, 3, 1, 2, 3];
        assert!(net.is_feasible(&f));
        assert!(polish(&net, &mut f, 100));
        assert!(net.is_feasible(&f));
        assert!((net.cost(&f) - 0.0).abs() < 1e-12, "{f:?}");
        // From the optimum there is nothing to do; an infeasible start is left alone.
        assert!(!polish(&net, &mut f, 100));
        let mut bad = vec![0; 7];
        bad[3] = 1;
        assert!(!polish(&net, &mut bad, 100));
    }
}
