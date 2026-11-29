use super::*;
use crate::flow::{Limits, refine};
use crate::quad::segments::{Segment, SegmentUse};

/// A layout from each patch's sides, each a list of segment ids.
fn layout(patches: &[&[&[u32]]]) -> Segments {
    let count = patches.iter().flat_map(|p| p.iter().flat_map(|s| s.iter())).max().map_or(0, |&s| s + 1);
    let mut segments =
        vec![Segment { vertices: Vec::new(), uses: Vec::new(), polyline: false }; count as usize];
    for (p, sides) in patches.iter().enumerate() {
        for (k, side) in sides.iter().enumerate() {
            for &s in side.iter() {
                segments[s as usize].uses.push(SegmentUse {
                    patch: p as u32,
                    side: k as u8,
                    reversed: false,
                });
            }
        }
    }
    let sides = patches
        .iter()
        .map(|p| Some(p.iter().map(|side| side.iter().map(|&s| (s, false)).collect()).collect()))
        .collect();
    Segments { segments, sides, twins: Vec::new() }
}

/// Two quads that share segment 2, and a third quad apart from them.
fn three_quads() -> Segments {
    layout(&[&[&[0], &[1], &[2], &[3]], &[&[2], &[4], &[5], &[6]], &[&[7], &[8], &[9], &[10]]])
}

/// The flow of each part solved, and the counts read back.
fn solve(segments: &Segments, targets: &[f64], fixed: &[Option<u32>], start: &[u32]) -> (Vec<u32>, bool) {
    let floor: Vec<u32> = targets.iter().map(|&t| ((t * 0.5).floor() as u32).max(1)).collect();
    let mut n = start.to_vec();
    let mut all_optimal = true;
    for part in parts(segments, fixed) {
        let (model, mut f) =
            build(segments, targets, fixed, &floor, 50.0, 1.0, &part.patches, start).unwrap();
        assert!(model.net.is_feasible(&f));
        let out = refine(&model.net, &mut f, Limits::default());
        all_optimal &= out.optimal;
        read(&model, &f, &mut n);
    }
    (n, all_optimal)
}

/// [`solve`] with the deviation weighed by `1 / max(t, least)`.
fn solve_balanced(segments: &Segments, targets: &[f64], least: f64, start: &[u32]) -> Vec<u32> {
    let floor: Vec<u32> = targets.iter().map(|&t| ((t * 0.5).floor() as u32).max(1)).collect();
    let fixed = vec![None; targets.len()];
    let mut n = start.to_vec();
    for part in parts(segments, &fixed) {
        let (model, mut f) =
            build(segments, targets, &fixed, &floor, 50.0, least, &part.patches, start).unwrap();
        assert!(refine(&model.net, &mut f, Limits::default()).optimal);
        read(&model, &f, &mut n);
    }
    n
}

#[test]
fn a_lighter_balance_keeps_coarse_counts_near_their_targets() {
    // A triangle whose sides should get a twentieth of a quad each, as at a
    // very coarse target count. At the usual balance a smaller count costs
    // its pattern's deficit (50) and saves almost nothing in deviation, so
    // the valid (2, 2, 2) stays: six quads round a patch meant for a few.
    // Weighing the short segments' deviation by their own target, it goes.
    let segments = layout(&[&[&[0], &[1], &[2]]]);
    let targets = [0.05; 3];
    let usual = solve_balanced(&segments, &targets, 1.0, &[2, 2, 2]);
    assert_eq!(usual, [2, 2, 2]);
    let light = solve_balanced(&segments, &targets, 0.05, &[2, 2, 2]);
    assert!(light.iter().sum::<u32>() < 6, "{light:?}");
    // On segments of a quad or more, the balance changes nothing.
    let long = [6.0, 6.0, 2.0];
    assert_eq!(
        solve_balanced(&segments, &long, 0.05, &[6, 6, 2]),
        solve_balanced(&segments, &long, 1.0, &[6, 6, 2])
    );
}

#[test]
fn free_segments_fall_into_parts_by_the_patches_they_share() {
    let segments = three_quads();
    let free = vec![None; 11];
    assert_eq!(
        parts(&segments, &free),
        [
            Part { free: (0..7).collect(), patches: vec![0, 1] },
            Part { free: (7..11).collect(), patches: vec![2] }
        ]
    );
    // With the shared segment fixed the two quads no longer bear on each
    // other: its count is a constant to both.
    let mut fixed = free;
    fixed[2] = Some(4);
    assert_eq!(
        parts(&segments, &fixed),
        [
            Part { free: vec![0, 1, 3], patches: vec![0] },
            Part { free: vec![4, 5, 6], patches: vec![1] },
            Part { free: (7..11).collect(), patches: vec![2] }
        ]
    );
    assert!(parts(&segments, &[Some(2); 11]).is_empty());
    assert!(parts(&Segments::default(), &[]).is_empty());
}

#[test]
fn quads_get_the_counts_nearest_their_targets_with_opposite_sides_equal() {
    let segments = three_quads();
    let targets = [3.2, 5.7, 4.1, 5.2, 6.6, 2.9, 6.3, 2.2, 8.4, 2.4, 7.7];
    let (n, optimal) = solve(&segments, &targets, &[None; 11], &[4; 11]);
    assert!(optimal);
    // Opposite sides agree, at the count nearest their targets together
    // (the integer program the flow replaced gave the same).
    assert_eq!(n, [3, 5, 3, 5, 6, 3, 6, 2, 8, 2, 8]);
    // A fixed segment holds its opposite side: segment 2 at 4 makes 0 four too.
    let mut fixed = [None; 11];
    fixed[2] = Some(4);
    let (n, optimal) = solve(&segments, &targets, &fixed, &[4; 11]);
    assert!(optimal);
    assert_eq!((n[0], n[2], n[4], n[6]), (4, 4, 6, 6), "{n:?}");
}

#[test]
fn a_triangle_gets_a_center_pattern_and_its_cost_is_the_deficit() {
    // One triangle with sides 0, 1, 2 on the border. Targets 6, 6, 2 meet
    // a Center as they are: an even total, and the first splits (5, 1, 1)
    // leave every split at least one. Nothing to change.
    let segments = layout(&[&[&[0], &[1], &[2]]]);
    let (n, optimal) = solve(&segments, &[6.0, 6.0, 2.0], &[None; 3], &[6, 6, 2]);
    assert!(optimal);
    assert_eq!(n, [6, 6, 2]);
    assert_eq!(super::splits(&[6, 6, 2]), Some(vec![5, 1, 1]));
    // Targets 10, 2, 2 cannot be met: 10 > 2 + 2 leaves splits of -3 (a
    // deficit of 8, at 50 each). Side 0 may not go under 5 (half its
    // target), so the cheapest is 5, 3, 4 or 5, 4, 3: splits all at least
    // one, deviation 2.5 + 0.5 + 2.
    let (n, optimal) = solve(&segments, &[10.0, 2.0, 2.0], &[None; 3], &[10, 2, 2]);
    assert!(optimal);
    assert!(n == [5, 3, 4] || n == [5, 4, 3], "{n:?}");
}

#[test]
fn an_odd_start_is_not_a_model() {
    let segments = layout(&[&[&[0], &[1], &[2]]]);
    let floor = vec![1u32; 3];
    assert!(build(&segments, &[3.0; 3], &[None; 3], &floor, 50.0, 1.0, &[0], &[3, 3, 3]).is_none());
    assert!(build(&segments, &[3.0; 3], &[None; 3], &floor, 50.0, 1.0, &[0], &[3, 3, 2]).is_some());
}
