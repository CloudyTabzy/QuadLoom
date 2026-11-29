use super::*;

/// A small deterministic pseudo-random sequence.
struct Lcg(u64);
impl Lcg {
    fn next(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 33) % n
    }
}

/// Every feasible integer flow of a tiny network, by enumeration: the
/// cheapest, and the dearest (a start far from it).
fn extremes(net: &Network) -> Option<(f64, Vec<i64>, Vec<i64>)> {
    let m = net.edges.len();
    let mut f: Vec<i64> = net.edges.iter().map(|e| e.lower).collect();
    let mut best: Option<(f64, Vec<i64>)> = None;
    let mut worst: Option<(f64, Vec<i64>)> = None;
    loop {
        if net.is_feasible(&f) {
            let c = net.cost(&f);
            if best.as_ref().is_none_or(|b| c < b.0 - 1e-12) {
                best = Some((c, f.clone()));
            }
            if worst.as_ref().is_none_or(|w| c > w.0 + 1e-12) {
                worst = Some((c, f.clone()));
            }
        }
        let mut i = 0;
        loop {
            if i == m {
                let (b, w) = (best?, worst?);
                return Some((b.0, b.1, w.1));
            }
            if f[i] < net.edges[i].upper {
                f[i] += 1;
                break;
            }
            f[i] = net.edges[i].lower;
            i += 1;
        }
    }
}

fn random_network(rng: &mut Lcg) -> Network {
    let mut net = Network::default();
    let n = 2 + rng.next(3) as usize;
    for _ in 0..n {
        net.add_node();
    }
    let m = 3 + rng.next(4) as usize;
    for _ in 0..m {
        let a = rng.next(n as u64) as u32;
        let b = rng.next(n as u64) as u32;
        let sign = |r: &mut Lcg| if r.next(2) == 0 { 1 } else { -1 };
        let (sa, sb) = (sign(rng), sign(rng));
        let lower = rng.next(2) as i64;
        let upper = lower + 1 + rng.next(4) as i64;
        let cost = match rng.next(3) {
            0 => Cost::Zero,
            1 => Cost::Linear(rng.next(7) as f64 - 3.0),
            _ => Cost::Deviation { target: rng.next(50) as f64 / 10.0, weight: 0.5 + rng.next(3) as f64 },
        };
        net.add_edge(End { node: a, sign: sa }, End { node: b, sign: sb }, lower, upper, cost);
    }
    net
}

#[test]
fn refining_from_the_dearest_flow_reaches_the_cheapest() {
    let mut rng = Lcg(11);
    let (mut tried, mut fractional) = (0, 0);
    for case in 0..1500 {
        let net = random_network(&mut rng);
        let Some((best, _, worst)) = extremes(&net) else { continue };
        tried += 1;
        let mut f = worst.clone();
        let out = refine(&net, &mut f, Limits::default());
        assert!(net.is_feasible(&f), "case {case}");
        assert!(out.optimal, "case {case}: {out:?}");
        assert!((net.cost(&f) - best).abs() < 1e-6, "case {case}: {} vs {best} ({out:?})", net.cost(&f));
        assert!((out.after - net.cost(&f)).abs() < 1e-9 && out.before >= out.after);
        fractional += usize::from(out.fractional > 0);
    }
    assert!(tried > 300, "{tried}");
    // Odd cycles (loops, unbalanced cycles) make some relaxations fractional:
    // the branching is exercised.
    assert!(fractional > 10, "{fractional}");
}

#[test]
fn an_infeasible_start_is_left_alone_and_limits_stop_early() {
    let mut net = Network::default();
    let (a, b) = (net.add_node(), net.add_node());
    // A tail-tail edge and a head-head edge between a and b: equal flows.
    net.add_edge(End::tail(a), End::tail(b), 0, 30, Cost::Deviation { target: 16.0, weight: 1.0 });
    net.add_edge(End::head(a), End::head(b), 0, 30, Cost::Deviation { target: 2.0, weight: 1.0 });
    let mut f = vec![1, 2];
    let out = refine(&net, &mut f, Limits::default());
    assert_eq!((f, out.optimal, out.rounds), (vec![1, 2], false, 0));
    // From 0 the best is 9 on both: even rounds of four to 8 (10 costs the
    // same as 8), then a unit round, then the proof.
    let mut f = vec![0, 0];
    let out = refine(&net, &mut f, Limits::default());
    assert_eq!(f, [9, 9]);
    assert!(out.optimal && out.rounds == 3 && out.even_rounds == 2, "{out:?}");
    assert_eq!((out.before, out.after), (256.0 + 4.0, 98.0));
    let mut f = vec![0, 0];
    let out = refine(&net, &mut f, Limits { rounds: 1, ..Limits::default() });
    assert_eq!(f, [4, 4]);
    assert!(!out.optimal);
}
