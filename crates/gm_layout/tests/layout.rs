//! Properties of the drawings on many small random graphs, and of the clusters.

#![allow(clippy::unwrap_used, reason = "a failed unwrap fails the test")]

use gm_layout::{ClusterId, Clusters, Layout, Size, Spacing, layered};

const SPACING: Spacing = Spacing {
    beside: 10,
    below: 30,
};

/// A small generator, so that a failure can be repeated.
struct Random(u64);

impl Random {
    fn below(&mut self, limit: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from((self.0 >> 33) % limit as u64).unwrap()
    }
}

fn boxes(count: usize, random: &mut Random) -> Vec<Size> {
    (0..count)
        .map(|_| Size {
            w: i32::try_from(20 + random.below(100)).unwrap(),
            h: i32::try_from(10 + random.below(20)).unwrap(),
        })
        .collect()
}

fn overlap(layout: &Layout, sizes: &[Size]) -> bool {
    (0..sizes.len()).any(|a| {
        (0..a).any(|b| {
            let ([ax, ay], [bx, by]) = (layout.places[a], layout.places[b]);
            ax < bx + sizes[b].w
                && bx < ax + sizes[a].w
                && ay < by + sizes[b].h
                && by < ay + sizes[a].h
        })
    })
}

#[test]
fn boxes_never_overlap_and_edges_start_and_end_at_their_boxes() {
    for seed in 0..200 {
        let mut random = Random(seed);
        let count = 2 + random.below(25);
        let sizes = boxes(count, &mut random);
        // Includes cycles, doubles and edges from a vertex to itself.
        let edges: Vec<(usize, usize)> = (0..random.below(50))
            .map(|_| (random.below(count), random.below(count)))
            .collect();
        let layout = layered(&sizes, &edges, SPACING);
        assert!(!overlap(&layout, &sizes), "seed {seed}");
        for (place, size) in layout.places.iter().zip(&sizes) {
            assert!(place[0] >= 0 && place[1] >= 0, "seed {seed}");
            assert!(place[0] + size.w <= layout.size[0] + 1, "seed {seed}");
            assert!(place[1] + size.h <= layout.size[1], "seed {seed}");
        }
        for ((from, to), route) in edges.iter().zip(&layout.routes) {
            if from == to {
                assert!(route.is_empty());
                continue;
            }
            for (end, vertex) in [(route.first(), *from), (route.last(), *to)] {
                let ([x, y], [left, top], size) =
                    (*end.unwrap(), layout.places[vertex], sizes[vertex]);
                assert!((x - left - size.w / 2).abs() <= 1, "seed {seed}");
                assert!(y == top || y == top + size.h, "seed {seed}");
            }
        }
        assert_eq!(layout, layered(&sizes, &edges, SPACING), "seed {seed}");
    }
}

#[test]
fn every_edge_points_down_without_cycles() {
    for seed in 0..100 {
        let mut random = Random(seed);
        let sizes = boxes(20, &mut random);
        let edges: Vec<(usize, usize)> = (0..40)
            .map(|_| {
                let low = random.below(19);
                (low, low + 1 + random.below(19 - low))
            })
            .collect();
        let layout = layered(&sizes, &edges, SPACING);
        for (from, to) in &edges {
            assert!(layout.layers[*from] < layout.layers[*to], "seed {seed}");
        }
    }
}

#[test]
fn a_tree_has_no_crossings_and_parents_sit_above_the_middle() {
    let sizes = vec![Size { w: 20, h: 10 }; 7];
    let edges = [(0, 1), (0, 2), (1, 3), (2, 5), (1, 4), (2, 6)];
    let layout = layered(&sizes, &edges, SPACING);
    assert_eq!(layout.crossings, 0);
    let x = |vertex: usize| layout.places[vertex][0];
    assert!(((x(1) + x(2)) / 2 - x(0)).abs() <= 2, "{:?}", layout.places);
    assert!(((x(3) + x(4)) / 2 - x(1)).abs() <= 2, "{:?}", layout.places);
}

#[test]
fn untangles_a_graph_that_can_be_drawn_without_crossings() {
    // Two ladders whose ends are given in opposite order.
    let edges: Vec<(usize, usize)> = (0..8).map(|at| (at, 15 - at)).collect();
    let layout = layered(&[Size { w: 20, h: 10 }; 16], &edges, SPACING);
    assert_eq!(layout.crossings, 0);
}

#[test]
fn an_empty_graph_and_unknown_vertices_do_no_harm() {
    assert_eq!(
        layered(&[], &[(0, 1)], SPACING).routes,
        [Vec::<[i32; 2]>::new()]
    );
    let layout = layered(&[Size { w: 5, h: 5 }], &[(0, 9)], SPACING);
    assert_eq!(layout.places, [[0, 0]]);
}

const NAMES: [&str; 7] = [
    "A",
    "A.B.One",
    "A.B.Two",
    "A.C",
    "D.Deep.Inside",
    "A.B",
    "E",
];

#[test]
fn a_front_keeps_its_budget_and_shows_every_name_once() {
    let clusters = Clusters::new(NAMES);
    for budget in 1..12 {
        let front = clusters.front(ClusterId(0), budget);
        assert!(front.len() <= budget);
        let shown: usize = front
            .iter()
            .map(|cluster| clusters.get(*cluster).count)
            .sum();
        assert_eq!(shown, NAMES.len(), "budget {budget}");
    }
    let all = clusters.front(ClusterId(0), 100);
    let leaves: Vec<&str> = all
        .iter()
        .map(|id| clusters.get(*id).name.as_str())
        .collect();
    assert_eq!(
        leaves,
        [
            "A.B",
            "A.B.One",
            "A.B.Two",
            "A",
            "A.C",
            "D.Deep.Inside",
            "E"
        ]
    );
}

#[test]
fn links_join_edges_between_clusters() {
    let clusters = Clusters::new(NAMES);
    let front = clusters.front(ClusterId(0), 3);
    let edges = [(1, 6), (2, 6), (1, 2), (6, 4)];
    let found: Vec<(&str, &str, usize)> = clusters
        .links(&front, edges)
        .iter()
        .map(|link| {
            (
                clusters.get(link.from).name.as_str(),
                clusters.get(link.to).name.as_str(),
                link.count,
            )
        })
        .collect();
    assert_eq!(found, [("A", "E", 2), ("E", "D.Deep.Inside", 1)]);
}
