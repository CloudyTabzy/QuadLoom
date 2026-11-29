//! Minimum-cost flow by the primal network simplex method.
//!
//! The textbook method (Dantzig; Orlin 1997), kept to what [`super`] needs:
//! integer capacities and costs, supplies that sum to zero, a feasible
//! spanning tree rooted at an artificial node, block-search pricing, and the
//! strongly feasible leaving-arc rule (Cunningham 1976), which rules out
//! cycling. The tree is held as parent pointers with doubly linked child
//! lists, so a pivot costs the cycle it closes and the subtree it moves.

/// No node or arc.
const NONE: u32 = u32::MAX;
/// Arc states: in the tree, or out of it at its lower or upper bound. Out of
/// the tree an arc can improve the flow when its reduced cost times its
/// state is negative.
const TREE: i8 = 0;
const LOWER: i8 = 1;
const UPPER: i8 = -1;
/// The capacity of an artificial arc: none, in effect.
const UNBOUNDED: i64 = i64::MAX / 4;

/// A directed graph with arc capacities (lower bounds zero) and costs.
#[derive(Clone, Debug, Default)]
pub struct Graph {
    nodes: usize,
    from: Vec<u32>,
    to: Vec<u32>,
    cap: Vec<i64>,
    cost: Vec<i64>,
}

/// An optimal flow: per arc, in the order they were added.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Flow {
    pub flow: Vec<i64>,
    pub cost: i64,
}

/// Why a flow could not be found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    /// The supplies cannot be met within the capacities.
    Infeasible,
    /// The pivot limit was reached first.
    Limit,
}

impl Graph {
    pub fn new(nodes: usize) -> Self {
        Self { nodes, ..Self::default() }
    }

    pub fn nodes(&self) -> usize {
        self.nodes
    }

    pub fn arcs(&self) -> usize {
        self.from.len()
    }

    /// Arc `a`: its tail, head and cost.
    pub fn arc(&self, a: usize) -> (usize, usize, i64) {
        (self.from[a] as usize, self.to[a] as usize, self.cost[a])
    }

    /// Adds an arc and returns its index. A negative capacity counts as zero.
    pub fn add_arc(&mut self, from: usize, to: usize, cap: i64, cost: i64) -> usize {
        self.from.push(from as u32);
        self.to.push(to as u32);
        self.cap.push(cap.max(0));
        self.cost.push(cost);
        self.from.len() - 1
    }

    /// The cheapest flow that meets `supply` (positive: sent out, negative:
    /// taken in; one entry per node, summing to zero), within `pivots`
    /// simplex pivots.
    pub fn min_cost_flow(&self, supply: &[i64], pivots: u64) -> Result<Flow, Failure> {
        if supply.len() != self.nodes || supply.iter().sum::<i64>() != 0 {
            return Err(Failure::Infeasible);
        }
        let mut s = Simplex::new(self, supply);
        let block = ((s.real as f64).sqrt() as usize).max(10);
        let mut next = 0usize;
        let mut done = 0u64;
        while let Some(arc) = s.entering(block, &mut next) {
            if done >= pivots {
                return Err(Failure::Limit);
            }
            s.pivot(arc);
            done += 1;
        }
        if (s.real..s.from.len()).any(|a| s.flow[a] != 0) {
            return Err(Failure::Infeasible);
        }
        let flow = s.flow[..s.real].to_vec();
        let cost = flow.iter().zip(&self.cost).map(|(f, c)| f * c).sum();
        Ok(Flow { flow, cost })
    }
}

/// The working state of one solve: the graph's arcs, then one artificial
/// arc per node to the root.
struct Simplex {
    real: usize,
    root: u32,
    from: Vec<u32>,
    to: Vec<u32>,
    cap: Vec<i64>,
    cost: Vec<i64>,
    flow: Vec<i64>,
    state: Vec<i8>,
    pi: Vec<i64>,
    parent: Vec<u32>,
    /// The tree arc to the parent, and whether it points to the parent.
    pred: Vec<u32>,
    up: Vec<bool>,
    depth: Vec<u32>,
    first_child: Vec<u32>,
    next_sib: Vec<u32>,
    prev_sib: Vec<u32>,
    stack: Vec<u32>,
}

impl Simplex {
    fn new(g: &Graph, supply: &[i64]) -> Self {
        let n = g.nodes;
        let real = g.from.len();
        let root = n as u32;
        let total = real + n;
        let (mut from, mut to) = (g.from.clone(), g.to.clone());
        let (mut cap, mut cost) = (g.cap.clone(), g.cost.clone());
        from.reserve(n);
        to.reserve(n);
        cap.reserve(n);
        cost.reserve(n);
        let mut flow = vec![0i64; total];
        let mut state = vec![LOWER; total];
        // Artificial arcs cost enough that no optimum keeps flow on them
        // while a real route exists.
        let largest = g.cost.iter().map(|c| c.unsigned_abs()).max().unwrap_or(0) as i64;
        let art = largest.saturating_mul(n as i64 + 1).saturating_add(1).min(i64::MAX / 8);
        let mut pi = vec![0i64; n + 1];
        let mut up = vec![true; n + 1];
        for u in 0..n {
            let a = real + u;
            if supply[u] >= 0 {
                from.push(u as u32);
                to.push(root);
                flow[a] = supply[u];
                cost.push(if supply[u] > 0 { art } else { 0 });
                pi[u] = -cost[a];
            } else {
                from.push(root);
                to.push(u as u32);
                flow[a] = -supply[u];
                cost.push(art);
                pi[u] = art;
                up[u] = false;
            }
            cap.push(UNBOUNDED);
            state[a] = TREE;
        }
        let mut parent = vec![root; n + 1];
        parent[n] = NONE;
        let mut pred: Vec<u32> = (0..=n).map(|u| (real + u) as u32).collect();
        pred[n] = NONE;
        let mut depth = vec![1u32; n + 1];
        depth[n] = 0;
        // The root's children, as one list.
        let mut first_child = vec![NONE; n + 1];
        let mut next_sib = vec![NONE; n + 1];
        let mut prev_sib = vec![NONE; n + 1];
        for u in 0..n {
            next_sib[u] = if u + 1 < n { (u + 1) as u32 } else { NONE };
            prev_sib[u] = if u > 0 { (u - 1) as u32 } else { NONE };
        }
        if n > 0 {
            first_child[n] = 0;
        }
        Self {
            real,
            root,
            from,
            to,
            cap,
            cost,
            flow,
            state,
            pi,
            parent,
            pred,
            up,
            depth,
            first_child,
            next_sib,
            prev_sib,
            stack: Vec::new(),
        }
    }

    fn reduced(&self, a: usize) -> i64 {
        self.cost[a] + self.pi[self.from[a] as usize] - self.pi[self.to[a] as usize]
    }

    /// The most violating real arc of the first block that has one,
    /// searching on from `next`; `None` when the flow is optimal.
    fn entering(&self, block: usize, next: &mut usize) -> Option<usize> {
        let m = self.real;
        if m == 0 {
            return None;
        }
        let (mut best, mut best_arc) = (0i64, usize::MAX);
        let mut seen = 0usize;
        let mut a = *next % m;
        for _ in 0..m {
            let violation = i64::from(self.state[a]) * self.reduced(a);
            if violation < best {
                best = violation;
                best_arc = a;
            }
            seen += 1;
            a += 1;
            if a == m {
                a = 0;
            }
            if seen == block {
                if best_arc != usize::MAX {
                    *next = a;
                    return Some(best_arc);
                }
                seen = 0;
            }
        }
        (best_arc != usize::MAX).then(|| {
            *next = a;
            best_arc
        })
    }

    fn join(&self, mut u: u32, mut v: u32) -> u32 {
        while u != v {
            let (du, dv) = (self.depth[u as usize], self.depth[v as usize]);
            if du >= dv {
                u = self.parent[u as usize];
            }
            if dv >= du {
                v = self.parent[v as usize];
            }
        }
        u
    }

    fn pivot(&mut self, a: usize) {
        let (first, second) =
            if self.state[a] == LOWER { (self.from[a], self.to[a]) } else { (self.to[a], self.from[a]) };
        let join = self.join(first, second);
        let mut delta = self.cap[a];
        let (mut side, mut u_out) = (0u8, NONE);
        // The cycle runs from `first` along `a` to `second`, up to `join`
        // and down to `first`. Ties go to the last blocking arc met in that
        // order (the strongly feasible rule).
        let mut u = first;
        while u != join {
            let e = self.pred[u as usize] as usize;
            let room = if self.up[u as usize] { self.flow[e] } else { self.cap[e] - self.flow[e] };
            if room < delta {
                (delta, u_out, side) = (room, u, 1);
            }
            u = self.parent[u as usize];
        }
        let mut u = second;
        while u != join {
            let e = self.pred[u as usize] as usize;
            let room = if self.up[u as usize] { self.cap[e] - self.flow[e] } else { self.flow[e] };
            if room <= delta {
                (delta, u_out, side) = (room, u, 2);
            }
            u = self.parent[u as usize];
        }
        if delta > 0 {
            let push = i64::from(self.state[a]) * delta;
            self.flow[a] += push;
            let mut u = self.from[a];
            while u != join {
                let e = self.pred[u as usize] as usize;
                self.flow[e] -= if self.up[u as usize] { push } else { -push };
                u = self.parent[u as usize];
            }
            let mut u = self.to[a];
            while u != join {
                let e = self.pred[u as usize] as usize;
                self.flow[e] += if self.up[u as usize] { push } else { -push };
                u = self.parent[u as usize];
            }
        }
        if side == 0 {
            // The entering arc itself blocks: it goes to its other bound.
            self.state[a] = -self.state[a];
            return;
        }
        let leaving = self.pred[u_out as usize] as usize;
        self.state[leaving] = if self.flow[leaving] == 0 { LOWER } else { UPPER };
        self.state[a] = TREE;
        let u_in = if side == 1 { first } else { second };
        let v_in = if u_in == self.from[a] { self.to[a] } else { self.from[a] };
        // Potentials of the moved subtree shift so that `a` has no reduced cost.
        let rc = self.reduced(a);
        let sigma = if u_in == self.from[a] { -rc } else { rc };
        // Detach the subtree at `u_out`, turn the path from `u_in` up to it
        // around, and hang it from `v_in` by `a`.
        let old_parent = self.parent[u_out as usize];
        self.unlink(old_parent, u_out);
        let (mut cur, mut new_parent, mut new_pred, mut new_up) =
            (u_in, v_in, a as u32, self.from[a] == u_in);
        loop {
            let (next, next_pred, next_up) =
                (self.parent[cur as usize], self.pred[cur as usize], self.up[cur as usize]);
            if cur != u_out {
                self.unlink(next, cur);
            }
            self.parent[cur as usize] = new_parent;
            self.pred[cur as usize] = new_pred;
            self.up[cur as usize] = new_up;
            self.link(new_parent, cur);
            if cur == u_out {
                break;
            }
            (new_parent, new_pred, new_up) = (cur, next_pred, !next_up);
            cur = next;
        }
        // Depths and potentials below `u_in`.
        self.stack.clear();
        self.stack.push(u_in);
        while let Some(x) = self.stack.pop() {
            let xi = x as usize;
            self.depth[xi] = self.depth[self.parent[xi] as usize] + 1;
            self.pi[xi] += sigma;
            let mut c = self.first_child[xi];
            while c != NONE {
                self.stack.push(c);
                c = self.next_sib[c as usize];
            }
        }
        debug_assert!(self.parent[self.root as usize] == NONE);
    }

    fn link(&mut self, parent: u32, child: u32) {
        let (p, c) = (parent as usize, child as usize);
        let head = self.first_child[p];
        self.next_sib[c] = head;
        self.prev_sib[c] = NONE;
        if head != NONE {
            self.prev_sib[head as usize] = child;
        }
        self.first_child[p] = child;
    }

    fn unlink(&mut self, parent: u32, child: u32) {
        let (p, c) = (parent as usize, child as usize);
        let (prev, next) = (self.prev_sib[c], self.next_sib[c]);
        if prev != NONE {
            self.next_sib[prev as usize] = next;
        } else {
            self.first_child[p] = next;
        }
        if next != NONE {
            self.prev_sib[next as usize] = prev;
        }
        self.next_sib[c] = NONE;
        self.prev_sib[c] = NONE;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A small deterministic pseudo-random sequence.
    struct Lcg(u64);
    impl Lcg {
        fn next(&mut self, n: u64) -> u64 {
            self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (self.0 >> 33) % n
        }
    }

    /// The cheapest flow by trying every assignment of arc flows (tiny graphs only).
    fn brute_force(g: &Graph, supply: &[i64]) -> Option<i64> {
        let m = g.arcs();
        let mut best: Option<i64> = None;
        let mut f = vec![0i64; m];
        loop {
            let mut excess = supply.to_vec();
            for a in 0..m {
                excess[g.from[a] as usize] -= f[a];
                excess[g.to[a] as usize] += f[a];
            }
            if excess.iter().all(|&e| e == 0) {
                let cost: i64 = (0..m).map(|a| f[a] * g.cost[a]).sum();
                best = Some(best.map_or(cost, |b| b.min(cost)));
            }
            let mut a = 0;
            loop {
                if a == m {
                    return best;
                }
                if f[a] < g.cap[a] {
                    f[a] += 1;
                    break;
                }
                f[a] = 0;
                a += 1;
            }
        }
    }

    #[test]
    fn a_negative_cycle_is_used_to_its_capacity() {
        // 0 -> 1 -> 2 -> 0 costs -3 in all; the long way round is dearer.
        let mut g = Graph::new(3);
        g.add_arc(0, 1, 2, -2);
        g.add_arc(1, 2, 3, 1);
        g.add_arc(2, 0, 2, -2);
        g.add_arc(0, 2, 5, 4);
        let f = g.min_cost_flow(&[0, 0, 0], 1000).unwrap();
        assert_eq!(f.flow, [2, 2, 2, 0]);
        assert_eq!(f.cost, -6);
    }

    #[test]
    fn supplies_take_the_cheapest_routes_and_infeasible_ones_are_reported() {
        let mut g = Graph::new(4);
        g.add_arc(0, 1, 4, 1);
        g.add_arc(0, 2, 2, 2);
        g.add_arc(1, 3, 3, 3);
        g.add_arc(2, 3, 5, 1);
        g.add_arc(1, 2, 2, 0);
        let f = g.min_cost_flow(&[5, 0, 0, -5], 1000).unwrap();
        assert_eq!(f.cost, brute_force(&g, &[5, 0, 0, -5]).unwrap());
        assert_eq!(g.min_cost_flow(&[9, 0, 0, -9], 1000), Err(Failure::Infeasible));
        assert_eq!(g.min_cost_flow(&[1, 0, 0, 0], 1000), Err(Failure::Infeasible));
        assert_eq!(Graph::new(0).min_cost_flow(&[], 10).map(|f| f.cost), Ok(0));
    }

    #[test]
    fn random_small_graphs_match_brute_force() {
        let mut rng = Lcg(7);
        for case in 0..400 {
            let n = 2 + rng.next(4) as usize;
            let m = 1 + rng.next(6) as usize;
            let mut g = Graph::new(n);
            for _ in 0..m {
                let (a, b) = (rng.next(n as u64) as usize, rng.next(n as u64) as usize);
                if a == b {
                    continue;
                }
                g.add_arc(a, b, rng.next(3) as i64, rng.next(11) as i64 - 5);
            }
            let mut supply = vec![0i64; n];
            if case % 2 == 1 {
                let (s, t) = (rng.next(n as u64) as usize, rng.next(n as u64) as usize);
                let amount = rng.next(3) as i64;
                supply[s] += amount;
                supply[t] -= amount;
            }
            let expect = brute_force(&g, &supply);
            let got = g.min_cost_flow(&supply, 10_000);
            match expect {
                Some(cost) => {
                    let f = got.unwrap_or_else(|e| panic!("case {case}: {e:?}"));
                    assert_eq!(f.cost, cost, "case {case}");
                    // The flow itself meets the supplies and capacities.
                    let mut excess = supply.clone();
                    for a in 0..g.arcs() {
                        assert!(f.flow[a] >= 0 && f.flow[a] <= g.cap[a], "case {case}");
                        excess[g.from[a] as usize] -= f.flow[a];
                        excess[g.to[a] as usize] += f.flow[a];
                    }
                    assert!(excess.iter().all(|&e| e == 0), "case {case}");
                }
                None => assert_eq!(got, Err(Failure::Infeasible), "case {case}"),
            }
        }
    }

    #[test]
    fn a_pivot_limit_stops_the_solve() {
        let mut g = Graph::new(3);
        g.add_arc(0, 1, 2, -2);
        g.add_arc(1, 2, 3, 1);
        g.add_arc(2, 0, 2, -2);
        assert_eq!(g.min_cost_flow(&[0, 0, 0], 0), Err(Failure::Limit));
    }
}
