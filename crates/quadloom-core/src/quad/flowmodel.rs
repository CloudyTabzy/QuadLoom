//! A part's quad counts as a bidirected flow ([`crate::flow`]).
//!
//! The model is Heistermann, Warnett and Bommes's for polygonal T-meshes
//! (Bi-MDF, Sections 4.2 and 4.4), with costs chosen to be exactly what
//! the count solver has always minimized (`quantize::Problem::total`):
//!
//! - **A node per patch side.** Every segment is an edge with a head at
//!   the side node of each patch it borders (a segment on the border gets
//!   its second head at a shared border node, which drains even amounts by
//!   a tail-tail loop). Its flow is its count, its cost the deviation from
//!   its target, its bounds the count's floor and ceiling. A segment whose
//!   count is fixed is an edge with equal bounds.
//! - **A template inside every patch** takes in what its sides bring, so
//!   that a patch's total is always even, and charges for counts that
//!   leave no regular pattern:
//!   - *Four sides:* a tail-tail edge between each pair of opposite sides
//!     carries their common count (free). What one side has more than its
//!     opposite drains through a tail-tail edge to a neighbouring side (one
//!     unit off each of two sides: one unit of each pair's imbalance) or a
//!     tail-tail loop (two units off one side), each at twice the
//!     regularity weight: the cost is the weight times the imbalance. (A
//!     single drain hub would be fewer edges, and its loop is an odd cycle
//!     reachable from every side: the rounds then stall far higher.)
//!   - *Three, five or six sides* (the Center pattern): a tail-tail edge
//!     from each side to the side after next, at least one, carries a
//!     split of the pattern (Tarini's closed form is this flow's
//!     conservation). A head-head edge beside it gives a unit back at twice
//!     the weight, letting a split fall below one: the cost is the weight
//!     times the pattern's deficit, as before. A hexagon's two triangles of
//!     sides can trade a unit through a neighbour edge at the same price.
//!   - *Any other count of sides:* every side drains into a hub with a
//!     free tail-tail loop: an even total is all that is asked.

use super::segments::Segments;
use crate::flow::{Cost, End, Network};
use crate::unionfind::UnionFind;

/// One connected part of the count problem: its free segments (ascending)
/// and the patches they are sides of (ascending).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Part {
    pub free: Vec<usize>,
    pub patches: Vec<usize>,
}

impl Part {
    /// The part that decides `free` (in any order, repeats allowed).
    fn of(segments: &Segments, mut free: Vec<usize>) -> Self {
        free.sort_unstable();
        free.dedup();
        let mut patches: Vec<usize> =
            free.iter().flat_map(|&s| segments.segments[s].uses.iter().map(|u| u.patch as usize)).collect();
        patches.sort_unstable();
        patches.dedup();
        Self { free, patches }
    }
}

/// The connected parts of the count problem: free segments that are sides
/// of one patch belong together, and so on from patch to patch. A fixed
/// segment joins nothing: its count is a constant to both its patches.
/// In order of each part's first segment.
pub fn parts(segments: &Segments, fixed: &[Option<u32>]) -> Vec<Part> {
    let m = segments.segments.len();
    let is_free = |s: u32| fixed.get(s as usize).is_some_and(Option::is_none);
    let mut sets = UnionFind::new(m);
    for sides in segments.sides.iter().flatten() {
        let mut first = None;
        for &(s, _) in sides.iter().flatten().filter(|&&(s, _)| is_free(s)) {
            match first {
                None => first = Some(s),
                Some(f) => sets.union(f, s),
            }
        }
    }
    // Roots are each set's lowest segment, so a part's slot is found before
    // any of its other segments is.
    let mut slot = vec![usize::MAX; m];
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for s in (0..m as u32).filter(|&s| is_free(s)) {
        let root = sets.find(s) as usize;
        if slot[root] == usize::MAX {
            slot[root] = groups.len();
            groups.push(Vec::new());
        }
        groups[slot[root]].push(s as usize);
    }
    groups.into_iter().map(|free| Part::of(segments, free)).collect()
}

/// No upper bound, in effect.
const UNBOUNDED: i64 = i64::MAX / 8;

/// A part's network and where its counts are.
#[derive(Clone, Debug)]
pub struct Model {
    pub net: Network,
    /// Per network edge: the segment it is the count of, if it is one.
    pub segment_of: Vec<Option<u32>>,
}

/// The network for the patches `patches` (each once), with `counts` turned
/// into a feasible flow on it. `None` if the counts are not a valid start
/// (an odd patch total, a count out of its bounds) or the layout is one the
/// model cannot hold (a segment bordering more than two patch sides).
#[allow(clippy::too_many_arguments)]
pub fn build(
    segments: &Segments,
    targets: &[f64],
    fixed: &[Option<u32>],
    floor: &[u32],
    regularity: f64,
    least: f64,
    patches: &[usize],
    counts: &[u32],
) -> Option<(Model, Vec<i64>)> {
    let mut m = Builder::default();
    // Side nodes.
    let mut side_node: Vec<Vec<u32>> = vec![Vec::new(); segments.sides.len()];
    for &p in patches {
        let k = segments.sides.get(p)?.as_ref()?.len();
        side_node[p] = (0..k).map(|_| m.net.add_node()).collect();
    }
    // Segments, each once.
    let mut border: Option<u32> = None;
    let mut done = vec![false; segments.segments.len()];
    for &p in patches {
        let sides = segments.sides[p].as_ref()?;
        for &(s, _) in sides.iter().flatten() {
            let s = s as usize;
            if std::mem::replace(&mut done[s], true) {
                continue;
            }
            let ends: Vec<End> = segments.segments[s]
                .uses
                .iter()
                .filter_map(|u| side_node[u.patch as usize].get(u.side as usize).map(|&n| End::head(n)))
                .collect();
            let (a, b) = match ends.as_slice() {
                [a] => {
                    let d = *border.get_or_insert_with(|| m.net.add_node());
                    (*a, End::head(d))
                }
                [a, b] => (*a, *b),
                _ => return None,
            };
            let n = i64::from(counts[s]);
            match fixed[s] {
                Some(v) => {
                    let v = i64::from(v);
                    m.add(a, b, v, v, Cost::Zero, v, Some(s as u32));
                }
                None => {
                    let t = targets[s];
                    let upper = (4.0 * t.ceil() + 8.0).min(i32::MAX as f64) as i64;
                    let lower = i64::from(floor[s]).min(upper);
                    let cost = Cost::Deviation { target: t, weight: 1.0 / t.max(least) };
                    if n < lower || n > upper {
                        return None;
                    }
                    m.add(a, b, lower, upper, cost, n, Some(s as u32));
                }
            }
        }
    }
    if let Some(d) = border {
        // Drains what the border segments bring: an even amount, since
        // every patch total is even.
        let brought: i64 = m
            .net
            .edges
            .iter()
            .zip(&m.flow)
            .filter(|(e, _)| e.ends.iter().any(|end| end.node == d))
            .map(|(_, &x)| x)
            .sum();
        if brought % 2 != 0 {
            return None;
        }
        m.add(End::tail(d), End::tail(d), 0, UNBOUNDED, Cost::Zero, brought / 2, None);
    }
    // The templates, with the flows the counts imply.
    let price = Cost::Linear(2.0 * regularity);
    for &p in patches {
        let sides = segments.sides[p].as_ref()?;
        let s = &side_node[p];
        let k = s.len();
        let l: Vec<i64> = sides
            .iter()
            .map(|side| side.iter().map(|&(seg, _)| i64::from(counts[seg as usize])).sum())
            .collect();
        if l.iter().sum::<i64>() % 2 != 0 {
            return None;
        }
        match k {
            4 => {
                let common = [l[0].min(l[2]), l[1].min(l[3])];
                m.add(End::tail(s[0]), End::tail(s[2]), 0, UNBOUNDED, Cost::Zero, common[0], None);
                m.add(End::tail(s[1]), End::tail(s[3]), 0, UNBOUNDED, Cost::Zero, common[1], None);
                // What is left on each side drains in pairs: across a corner
                // (one from each pair of sides), then by loops.
                let mut rest: Vec<i64> = (0..4).map(|j| l[j] - common[j % 2]).collect();
                let mut corner = [0i64; 4];
                for j in 0..4 {
                    let next = (j + 1) % 4;
                    let take = rest[j].min(rest[next]);
                    corner[j] = take;
                    rest[j] -= take;
                    rest[next] -= take;
                }
                for j in 0..4 {
                    m.add(End::tail(s[j]), End::tail(s[(j + 1) % 4]), 0, UNBOUNDED, price, corner[j], None);
                }
                for j in 0..4 {
                    if rest[j] % 2 != 0 {
                        return None;
                    }
                    m.add(End::tail(s[j]), End::tail(s[j]), 0, UNBOUNDED, price, rest[j] / 2, None);
                }
            }
            3 | 5 | 6 => {
                let mut l = l.clone();
                if k == 6 {
                    // Each triangle of sides needs an even total; one unit
                    // across a neighbour edge evens both.
                    let odd = (l[0] + l[2] + l[4]) % 2 != 0;
                    m.add(End::tail(s[0]), End::tail(s[1]), 0, UNBOUNDED, price, i64::from(odd), None);
                    if odd {
                        l[0] -= 1;
                        l[1] -= 1;
                    }
                    for j in 1..6 {
                        m.add(End::tail(s[j]), End::tail(s[(j + 1) % 6]), 0, UNBOUNDED, price, 0, None);
                    }
                }
                // Splits x_j (the first part of side j); the edge from side
                // j to side j + 2 carries l_j − x_j = x_{j+2}.
                let x = splits(&l)?;
                for j in 0..k {
                    let carried = x[(j + 2) % k];
                    m.add(
                        End::tail(s[j]),
                        End::tail(s[(j + 2) % k]),
                        1,
                        UNBOUNDED,
                        Cost::Zero,
                        carried.max(1),
                        None,
                    );
                    m.add(
                        End::head(s[j]),
                        End::head(s[(j + 2) % k]),
                        0,
                        UNBOUNDED,
                        price,
                        (1 - carried).max(0),
                        None,
                    );
                }
            }
            _ => {
                let hub = m.net.add_node();
                for j in 0..k {
                    m.add(End::tail(s[j]), End::head(hub), 0, UNBOUNDED, Cost::Zero, l[j], None);
                }
                m.add(
                    End::tail(hub),
                    End::tail(hub),
                    0,
                    UNBOUNDED,
                    Cost::Zero,
                    l.iter().sum::<i64>() / 2,
                    None,
                );
            }
        }
    }
    let Builder { net, flow, segment_of } = m;
    let model = Model { net, segment_of };
    model.net.is_feasible(&flow).then_some((model, flow))
}

/// The network being built, with the start flow and the segment of each edge.
#[derive(Default)]
struct Builder {
    net: Network,
    flow: Vec<i64>,
    segment_of: Vec<Option<u32>>,
}

impl Builder {
    #[allow(clippy::too_many_arguments)]
    fn add(&mut self, a: End, b: End, lower: i64, upper: i64, cost: Cost, x: i64, seg: Option<u32>) {
        self.net.add_edge(a, b, lower, upper, cost);
        self.flow.push(x);
        self.segment_of.push(seg);
    }
}

/// The Center pattern's first split of each side for side counts `l`
/// (3, 5 or 6 sides; a hexagon's two triangles each with an even total),
/// by Tarini's closed form: `x_{j+2} = l_j − x_j` round each cycle of step
/// two, `x` at a cycle's start half its alternating sum.
fn splits(l: &[i64]) -> Option<Vec<i64>> {
    let k = l.len();
    let mut x = vec![0i64; k];
    for start in 0..(if k % 2 == 1 { 1 } else { 2 }) {
        let (mut alternating, mut sign, mut j) = (0i64, 1i64, start);
        loop {
            alternating += sign * l[j];
            sign = -sign;
            j = (j + 2) % k;
            if j == start {
                break;
            }
        }
        if alternating % 2 != 0 {
            return None;
        }
        x[start] = alternating / 2;
        let mut j = start;
        loop {
            let next = (j + 2) % k;
            if next == start {
                break;
            }
            x[next] = l[j] - x[j];
            j = next;
        }
    }
    Some(x)
}

/// The counts in `flow`, written into `counts` for the segments the model holds.
pub fn read(model: &Model, flow: &[i64], counts: &mut [u32]) {
    for (seg, &x) in model.segment_of.iter().zip(flow) {
        if let Some(s) = seg {
            counts[*s as usize] = x.clamp(0, i64::from(u32::MAX)) as u32;
        }
    }
}

#[cfg(test)]
mod tests;
