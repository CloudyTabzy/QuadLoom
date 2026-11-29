//! Integer flows in bidirected networks at least cost: the Bi-MDF problem
//! of Heistermann, Warnett and Bommes (SIGGRAPH 2023), with a solver of our
//! own.
//!
//! **The problem.** A bidirected network has edges with an end at one or
//! two nodes (two at the same node: a loop), each end a *head* or a *tail*.
//! A unit of flow on an edge adds one at each head and takes one at each
//! tail, so a head-head edge feeds both its nodes and a tail-tail edge
//! drains both. A flow is integer per edge, within the edge's bounds, and
//! leaves every node balanced. Each edge has a convex cost of its flow, and
//! the flow of least total cost is wanted. Directed min-cost flow is the
//! case of one head and one tail per edge; the other kinds are what let a
//! quad layout's counts be written as a flow at all (`quad::flowmodel`).
//!
//! **The solver: improve within a window, by linear programming.** From a
//! feasible integer flow `f`, the cheapest change `Δ` with every edge moved
//! by at most [`WINDOW`] is looked for. That is again a bidirected problem,
//! and its linear relaxation is a directed min-cost flow on the *double
//! cover* (Hochbaum 2004): two copies of every node, every edge two arcs,
//! a flow on the cover worth half of it on the network. It is solved by our
//! network simplex ([`simplex`]).
//!
//! Far from the optimum that relaxation is half-integral nearly everywhere
//! (the odd cycles of the templates carry half units), so the solver first
//! takes *even rounds*: every edge's cost is read only at changes of two
//! ([`EVEN_WINDOW`] wide), in pieces of capacity two. With every capacity
//! even, every vertex of the cover's polytope is even and the relaxation's
//! answer is an integer change (the paper's approximation, Section 3.6,
//! used here for each round). An odd change costs at most what the round
//! assumed (convexity), so each round lowers the cost by at least what it
//! claims. When even rounds find nothing, a *unit round* reads the costs
//! exactly. Three outcomes:
//!
//! - The relaxation costs nothing: no change within the window, fractional
//!   or not, makes `f` cheaper. Then no integer flow is cheaper at all: the
//!   difference between two integer flows is a sum of *circuits* that each
//!   move no edge by more than two (Bi-MDF's Theorem 3.8; circuits of a
//!   bidirected network carry at most two units), and with convex costs one
//!   of them would be an improvement on its own. `f` is optimal.
//! - The relaxation's answer is integral: it is the best change in the
//!   window, and is made.
//! - It is half-integral (the cover's two copies of an edge disagree).
//!   Its flow on the cover is split into cycles; a cycle together with its
//!   mirror image (the same cycle through the other copies) is an integer
//!   change, worth twice the cycle when the costs are linear along it, and
//!   those that lower the true cost are made, best first. Near the
//!   optimum, where that finds nothing, a small branch and bound on the
//!   half-integral edges settles it.
//!
//! The paper finds each change exactly through weighted perfect matching;
//! the relaxation plus branching computes the same change, with nothing
//! but a min-cost flow solver.

pub mod integer;
pub mod simplex;

/// How far one improvement may move an edge's flow. Two is enough for the
/// optimality argument above, and keeps the cover small.
pub const WINDOW: i64 = 2;
/// How far an even round may move an edge's flow, in steps of two.
pub const EVEN_WINDOW: i64 = 4;

/// Costs are solved in integers: units of this much of the real cost.
const SCALE: f64 = 1.0e6;

/// One end of an edge: a node and whether the end is a head (+1) or a tail (−1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct End {
    pub node: u32,
    pub sign: i8,
}

impl End {
    pub fn head(node: u32) -> Self {
        Self { node, sign: 1 }
    }
    pub fn tail(node: u32) -> Self {
        Self { node, sign: -1 }
    }
}

/// The cost of an edge's flow `x`: convex in `x`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cost {
    Zero,
    /// `slope · x`.
    Linear(f64),
    /// `weight · (x − target)²`.
    Deviation {
        target: f64,
        weight: f64,
    },
}

impl Cost {
    pub fn at(&self, x: i64) -> f64 {
        match *self {
            Self::Zero => 0.0,
            Self::Linear(slope) => slope * x as f64,
            Self::Deviation { target, weight } => {
                let d = x as f64 - target;
                weight * d * d
            }
        }
    }
}

/// An edge: two ends (the same node twice for a loop), bounds and a cost.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Edge {
    pub ends: [End; 2],
    pub lower: i64,
    pub upper: i64,
    pub cost: Cost,
}

/// A bidirected network.
#[derive(Clone, Debug, Default)]
pub struct Network {
    pub nodes: usize,
    pub edges: Vec<Edge>,
}

/// Limits on one [`refine`].
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// Improvements made before giving up on proving optimality.
    pub rounds: usize,
    /// Branch-and-bound nodes per round, when the relaxation is fractional.
    pub branches: usize,
    /// Simplex pivots per min-cost flow solve.
    pub pivots: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Self { rounds: 64, branches: 32, pivots: 50_000_000 }
    }
}

/// What a [`refine`] did.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Outcome {
    /// Rounds that changed the flow.
    pub rounds: usize,
    /// Whether the final flow is proven optimal.
    pub optimal: bool,
    /// Of the rounds, those in steps of two.
    pub even_rounds: usize,
    /// Rounds whose relaxation was fractional.
    pub fractional: usize,
    /// Branch-and-bound nodes solved in all.
    pub branches: usize,
    /// Cost before and after.
    pub before: f64,
    pub after: f64,
}

impl Network {
    pub fn add_node(&mut self) -> u32 {
        self.nodes += 1;
        (self.nodes - 1) as u32
    }

    pub fn add_edge(&mut self, a: End, b: End, lower: i64, upper: i64, cost: Cost) -> usize {
        self.edges.push(Edge { ends: [a, b], lower, upper, cost });
        self.edges.len() - 1
    }

    /// Net inflow per node under `f`.
    pub fn excess(&self, f: &[i64]) -> Vec<i64> {
        let mut excess = vec![0i64; self.nodes];
        for (e, &x) in self.edges.iter().zip(f) {
            for end in e.ends {
                excess[end.node as usize] += i64::from(end.sign) * x;
            }
        }
        excess
    }

    /// Whether `f` is within every edge's bounds and balances every node.
    pub fn is_feasible(&self, f: &[i64]) -> bool {
        f.len() == self.edges.len()
            && self.edges.iter().zip(f).all(|(e, &x)| x >= e.lower && x <= e.upper)
            && self.excess(f).iter().all(|&x| x == 0)
    }

    pub fn cost(&self, f: &[i64]) -> f64 {
        self.edges.iter().zip(f).map(|(e, &x)| e.cost.at(x)).sum()
    }
}

/// Lowers the cost of the feasible integer flow `f` until it is proven
/// optimal or a limit is reached. `f` stays feasible throughout; an
/// infeasible `f` is left as it is.
pub fn refine(net: &Network, f: &mut [i64], limits: Limits) -> Outcome {
    let mut outcome = Outcome { before: net.cost(f), ..Outcome::default() };
    outcome.after = outcome.before;
    if !net.is_feasible(f) {
        return outcome;
    }
    // Applies a change if it lowers the true cost.
    let apply = |f: &mut [i64], delta: &[i64], outcome: &mut Outcome| -> bool {
        let next: Vec<i64> = f.iter().zip(delta).map(|(x, d)| x + d).collect();
        let cost = net.cost(&next);
        if !net.is_feasible(&next) || cost >= outcome.after - 1e-12 {
            return false;
        }
        f.copy_from_slice(&next);
        outcome.after = cost;
        outcome.rounds += 1;
        true
    };
    while outcome.rounds < limits.rounds {
        // Steps of two while they help, then one exact round.
        {
            let window: Vec<(i64, i64)> = net
                .edges
                .iter()
                .zip(f.iter())
                .map(|(e, &x)| {
                    let down = (x - e.lower).min(EVEN_WINDOW);
                    let up = (e.upper - x).min(EVEN_WINDOW);
                    (-(down - down % 2), up - up % 2)
                })
                .collect();
            let Some(r) = relax(net, f, &window, 2, limits.pivots) else { break };
            if r.value < 0 && r.fractional.is_empty() && apply(f, &r.delta, &mut outcome) {
                outcome.even_rounds += 1;
                continue;
            }
        }
        let window: Vec<(i64, i64)> = net
            .edges
            .iter()
            .zip(f.iter())
            .map(|(e, &x)| ((e.lower - x).max(-WINDOW), (e.upper - x).min(WINDOW)))
            .collect();
        match improve(net, f, &window, limits, &mut outcome) {
            Some(Step::Change(delta)) if apply(f, &delta, &mut outcome) => {}
            // A change that does not lower the true cost (the scaled costs
            // round): as good as optimal.
            Some(Step::Change(_)) | Some(Step::Optimal) => {
                outcome.optimal = true;
                break;
            }
            None => break,
        }
    }
    outcome
}

/// The result of one round.
enum Step {
    Optimal,
    Change(Vec<i64>),
}

/// The best integer change within `window` (per edge, the range of `Δ`),
/// by the cover's relaxation and, where that is fractional, branching.
/// `None` when a limit stopped it without an answer either way.
fn improve(
    net: &Network,
    f: &[i64],
    window: &[(i64, i64)],
    limits: Limits,
    outcome: &mut Outcome,
) -> Option<Step> {
    improve_in(net, f, window, limits, outcome, true)
}

/// [`improve`]; `split` lets it break a fractional relaxation into its
/// independent pieces first ([`by_pieces`]).
fn improve_in(
    net: &Network,
    f: &[i64],
    window: &[(i64, i64)],
    limits: Limits,
    outcome: &mut Outcome,
    split: bool,
) -> Option<Step> {
    let root = relax(net, f, window, 1, limits.pivots)?;
    if root.value >= 0 {
        return Some(Step::Optimal);
    }
    if root.fractional.is_empty() {
        return Some(Step::Change(root.delta));
    }
    outcome.fractional += 1;
    if let Some(delta) = integer_moves(net, f, &root) {
        return Some(Step::Change(delta));
    }
    if split && let Some(delta) = by_pieces(net, f, window, &root, limits, outcome) {
        return Some(Step::Change(delta));
    }
    // Depth-first branch and bound on the fractional edges.
    let (mut best_value, mut best): (i64, Option<Vec<i64>>) = (0, None);
    let mut stack: Vec<(Vec<(i64, i64)>, Relaxed)> = vec![(window.to_vec(), root)];
    let mut nodes = 0usize;
    let mut exhausted = true;
    while let Some((bounds, node)) = stack.pop() {
        if node.value >= best_value {
            continue;
        }
        let Some(&e) = node.fractional.first() else {
            best_value = node.value;
            best = Some(node.delta);
            continue;
        };
        if nodes >= limits.branches {
            exhausted = false;
            break;
        }
        // Δ_e = k + 1/2: either at most k, or at least k + 1.
        let k = (node.halves[e] - 1).div_euclid(2);
        for (lo, hi) in [(bounds[e].0, k), (k + 1, bounds[e].1)] {
            if lo > hi {
                continue;
            }
            let mut child = bounds.clone();
            child[e] = (lo, hi);
            nodes += 1;
            outcome.branches += 1;
            if let Some(r) = relax(net, f, &child, 1, limits.pivots)
                && r.value < best_value
            {
                stack.push((child, r));
            }
        }
    }
    match best {
        Some(delta) => Some(Step::Change(delta)),
        None if exhausted => Some(Step::Optimal),
        None => None,
    }
}

/// The best integer change of each independent piece of a fractional
/// relaxation, all made together.
///
/// The cover flow's cycles that share an edge make one piece. A piece is
/// small (the half units sit on a few odd cycles of the templates and the
/// paths between them), so its own window problem, on its edges alone, is
/// solved by branch and bound in a few nodes where the whole network's
/// would need a product of them. Pieces share no edge, so their changes add
/// up to a circulation whose cost is the sum of theirs.
fn by_pieces(
    net: &Network,
    f: &[i64],
    window: &[(i64, i64)],
    root: &Relaxed,
    limits: Limits,
    outcome: &mut Outcome,
) -> Option<Vec<i64>> {
    let cycles = decompose(&root.cover, &root.cover_flow);
    // Union the cycles that share an edge.
    let mut owner: Vec<usize> = vec![usize::MAX; net.edges.len()];
    let mut sets = crate::unionfind::UnionFind::new(cycles.len());
    for (c, (_, arcs)) in cycles.iter().enumerate() {
        for &a in arcs {
            let e = root.arc_of[a].0 as usize;
            if owner[e] == usize::MAX {
                owner[e] = c;
            } else {
                sets.union(owner[e] as u32, c as u32);
            }
        }
    }
    let mut piece_edges: Vec<Vec<usize>> = vec![Vec::new(); cycles.len()];
    for (e, &c) in owner.iter().enumerate() {
        if c != usize::MAX {
            piece_edges[sets.find(c as u32) as usize].push(e);
        }
    }
    let mut total = vec![0i64; net.edges.len()];
    let mut changed = false;
    for edges in piece_edges.iter().filter(|p| !p.is_empty()) {
        // The piece as a network of its own: its edges, their nodes.
        let mut local = Network::default();
        let mut node_of: hashbrown::HashMap<u32, u32> = hashbrown::HashMap::new();
        let mut local_f = Vec::with_capacity(edges.len());
        let mut local_window = Vec::with_capacity(edges.len());
        for &e in edges {
            let edge = net.edges[e];
            let ends = edge.ends.map(|end| {
                let next = node_of.len() as u32;
                let node = *node_of.entry(end.node).or_insert(next);
                End { node, sign: end.sign }
            });
            local.edges.push(Edge { ends, ..edge });
            local_f.push(f[e]);
            local_window.push(window[e]);
        }
        local.nodes = node_of.len();
        if let Some(Step::Change(delta)) = improve_in(&local, &local_f, &local_window, limits, outcome, false)
        {
            for (&e, d) in edges.iter().zip(delta) {
                total[e] += d;
            }
            changed = true;
        }
    }
    changed.then_some(total)
}

/// The relaxation of the window problem.
struct Relaxed {
    /// Its optimum, in scaled cost units of the network (half the cover's).
    /// Rounded down, so a negative value always means some change helps.
    value: i64,
    /// Per edge: the change, rounded toward zero, and twice the change.
    delta: Vec<i64>,
    halves: Vec<i64>,
    /// The edges whose change is half-integral.
    fractional: Vec<usize>,
    /// The cover, its flow, and per cover arc the edge and direction.
    cover: simplex::Graph,
    cover_flow: Vec<i64>,
    arc_of: Vec<(u32, i8)>,
}

/// A circulation on `graph` split into cycles: each with its cost per unit
/// and its arcs.
fn decompose(graph: &simplex::Graph, flow: &[i64]) -> Vec<(i64, Vec<usize>)> {
    let nodes = graph.nodes();
    let mut out: Vec<Vec<usize>> = vec![Vec::new(); nodes];
    for (a, &x) in flow.iter().enumerate() {
        if x > 0 {
            out[graph.arc(a).0].push(a);
        }
    }
    let mut left = flow.to_vec();
    let mut next = vec![0usize; nodes];
    let mut position = vec![usize::MAX; nodes];
    let mut cycles = Vec::new();
    // An arc out of `node` with flow left, if any.
    let take = |node: usize, left: &[i64], next: &mut [usize]| -> Option<usize> {
        while let Some(&a) = out[node].get(next[node]) {
            if left[a] > 0 {
                return Some(a);
            }
            next[node] += 1;
        }
        None
    };
    for start in 0..nodes {
        // What is left is a circulation, so a walk into a node can always
        // leave it, until the walk meets itself and closes a cycle.
        let (mut walk_nodes, mut walk_arcs) = (vec![start], Vec::<usize>::new());
        position[start] = 0;
        loop {
            let node = *walk_nodes.last().unwrap_or(&start);
            let Some(a) = take(node, &left, &mut next) else { break };
            let head = graph.arc(a).1;
            walk_arcs.push(a);
            if position[head] == usize::MAX {
                position[head] = walk_nodes.len();
                walk_nodes.push(head);
                continue;
            }
            let from = position[head];
            let cycle: Vec<usize> = walk_arcs.split_off(from);
            let amount = cycle.iter().map(|&c| left[c]).min().unwrap_or(0);
            for &c in &cycle {
                left[c] -= amount;
            }
            for &n in &walk_nodes[from + 1..] {
                position[n] = usize::MAX;
            }
            walk_nodes.truncate(from + 1);
            let cost = cycle.iter().map(|&c| graph.arc(c).2).sum();
            cycles.push((cost, cycle));
        }
        for &n in &walk_nodes {
            position[n] = usize::MAX;
        }
    }
    cycles
}

/// Integer changes read off a fractional relaxation: its cover flow split
/// into cycles, each cycle doubled (taken with its mirror image) into an
/// integer circulation of the network, and those that lower the true cost
/// made, the cheapest cycles first. The sum of the changes made, if any.
fn integer_moves(net: &Network, f: &[i64], r: &Relaxed) -> Option<Vec<i64>> {
    let mut cycles = decompose(&r.cover, &r.cover_flow);
    cycles.sort_by_key(|c| c.0);
    let mut work = f.to_vec();
    let mut changed = false;
    let mut g: Vec<(usize, i64)> = Vec::new();
    for (cost, cycle) in &cycles {
        if *cost >= 0 {
            break;
        }
        g.clear();
        for &c in cycle {
            let (edge, dir) = r.arc_of[c];
            match g.iter_mut().find(|(e, _)| *e == edge as usize) {
                Some((_, d)) => *d += i64::from(dir),
                None => g.push((edge as usize, i64::from(dir))),
            }
        }
        let fits = g.iter().all(|&(e, d)| {
            let x = work[e] + d;
            x >= net.edges[e].lower && x <= net.edges[e].upper
        });
        if !fits {
            continue;
        }
        let gain: f64 =
            g.iter().map(|&(e, d)| net.edges[e].cost.at(work[e] + d) - net.edges[e].cost.at(work[e])).sum();
        if gain < -1e-12 {
            for &(e, d) in &g {
                work[e] += d;
            }
            changed = true;
        }
    }
    changed.then(|| work.iter().zip(f).map(|(w, x)| w - x).collect())
}

/// The relaxation of the best change within `bounds` (per edge, `Δ`'s
/// range), on the double cover, with costs read every `step` units (1, or
/// 2 for an even round: `bounds` even, no change forced). `None` if the
/// solve failed.
fn relax(net: &Network, f: &[i64], bounds: &[(i64, i64)], step: i64, pivots: u64) -> Option<Relaxed> {
    let copy = |node: u32, sign: i8| 2 * node as usize + usize::from(sign < 0);
    let mut graph = simplex::Graph::new(2 * net.nodes);
    let mut supply = vec![0i64; 2 * net.nodes];
    // Per cover arc: the edge and the direction (+1 raises its flow).
    let mut arc_of: Vec<(u32, i8)> = Vec::new();
    let mut forced = 0i64;
    let mut forced_halves = vec![0i64; net.edges.len()];
    for (i, (e, &x)) in net.edges.iter().zip(f).enumerate() {
        let (lo, hi) = bounds[i];
        if lo > hi {
            return None;
        }
        let [a, b] = e.ends;
        let piece = |k: i64| -> i64 {
            // Per unit, from x + k − step to x + k (k > 0) or from x + k + step to x + k (k < 0).
            let from = if k > 0 { x + k - step } else { x + k + step };
            ((e.cost.at(x + k) - e.cost.at(from)) / step as f64 * SCALE).round() as i64
        };
        // The two cover arcs of one unit of change in direction `dir`.
        let arcs = |dir: i8| {
            let (sa, sb) = (a.sign * dir, b.sign * dir);
            [(copy(a.node, -sa), copy(b.node, sb)), (copy(b.node, -sb), copy(a.node, sa))]
        };
        // A window that excludes no change keeps both directions free; one
        // that forces a change (branching) sends it as supplies.
        let (start, dir_forced) = if step > 1 {
            (0, 1i8)
        } else if lo > 0 {
            (lo, 1i8)
        } else if hi < 0 {
            (hi, -1i8)
        } else {
            (0, 1i8)
        };
        if start != 0 {
            for k in 1..=start.abs() {
                forced += 2 * piece(k * i64::from(dir_forced));
            }
            // Flow forced onto an arc: its tail has that much less to send, its head more.
            for (from, to) in arcs(dir_forced) {
                supply[from] -= start.abs();
                supply[to] += start.abs();
            }
            forced_halves[i] = 2 * start;
        }
        // Pieces above and below the start, merged where their costs are equal.
        let mut add_run = |dir: i8, ks: &mut dyn Iterator<Item = i64>| {
            let mut run: Option<(i64, i64)> = None; // (cost per unit, units)
            let flush = |graph: &mut simplex::Graph, arc_of: &mut Vec<(u32, i8)>, run: (i64, i64)| {
                for (from, to) in arcs(dir) {
                    graph.add_arc(from, to, run.1, run.0);
                    arc_of.push((i as u32, dir));
                }
            };
            for k in ks {
                let c = piece(k);
                run = match run {
                    Some((rc, n)) if rc == c => Some((rc, n + step)),
                    Some(r) => {
                        flush(&mut graph, &mut arc_of, r);
                        Some((c, step))
                    }
                    None => Some((c, step)),
                };
            }
            if let Some(r) = run {
                flush(&mut graph, &mut arc_of, r);
            }
        };
        if step > 1 {
            add_run(1, &mut (1..=hi / step).map(|k| k * step));
            add_run(-1, &mut (1..=-lo / step).map(|k| -k * step));
        } else {
            add_run(1, &mut ((start + 1)..=hi));
            add_run(-1, &mut ((lo..start).rev()));
        }
    }
    let solved = graph.min_cost_flow(&supply, pivots).ok()?;
    let mut halves = forced_halves;
    for (a, &(edge, dir)) in arc_of.iter().enumerate() {
        halves[edge as usize] += i64::from(dir) * solved.flow[a];
    }
    let fractional: Vec<usize> = (0..halves.len()).filter(|&e| halves[e] % 2 != 0).collect();
    let delta = halves.iter().map(|h| h / 2).collect();
    let total = solved.cost + forced;
    Some(Relaxed {
        value: total.div_euclid(2),
        delta,
        halves,
        fractional,
        cover: graph,
        cover_flow: solved.flow,
        arc_of,
    })
}

#[cfg(test)]
mod tests;
