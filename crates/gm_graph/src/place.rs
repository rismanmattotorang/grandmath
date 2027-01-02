// Copyright 2026 Dirac R&D Team (https://dirac.id)
// SPDX-License-Identifier: Apache-2.0
// From Nafs-Aql, the layout in `drawGraph` of `rust/crates/nafs-web/assets/app.js`, commit 30b3d65974439eda49e88f3911f84728dac3c8a5.
// grandmath: in Rust; distant nodes push as the cell they are in, so that thousands can be placed; whole numbers come out.
//! Finds a place for each node of a picture: links pull like springs, nodes push each other
//! away, and a group gathers around its middle.
//!
//! Only `+ - * /` and the square root are used, which give the same bits on every computer. The
//! same nodes and links always have the same places.

use rayon::prelude::*;

/// A node to be placed, in thousandths like everything in a scene.
#[derive(Clone, Copy, Debug)]
pub struct Body {
    pub radius: i32,
    pub group: u32,
    /// Where a reader saw it last. It begins there, so that the new picture is turned the
    /// same way as the old one.
    pub start: Option<[i32; 2]>,
}

/// Two nodes with a link, and how strongly it pulls.
#[derive(Clone, Copy, Debug)]
pub struct Spring {
    pub from: usize,
    pub to: usize,
    pub weight: f64,
}

const ROUNDS: u32 = 420;
const SPRING: f64 = 0.02;
const TO_THE_MIDDLE: f64 = 0.0035;
const TO_ITS_GROUP: f64 = 0.012;
const SLOWS_DOWN: f64 = 0.6;
const FASTEST: f64 = 12.0;
/// Free space between two circles.
const GAP: f64 = 16.0;
/// From here on a round is shared among the processor's cores.
const MANY: usize = 300;

#[derive(Clone, Copy, Default)]
struct Spot {
    x: f64,
    y: f64,
}

/// The sum of the places in a cell, and how many.
#[derive(Clone, Copy, Default)]
struct Sum {
    x: f64,
    y: f64,
    count: f64,
}

/// The nodes of each cell of a grid over the picture.
struct Cells {
    wide: usize,
    size: Spot,
    sums: Vec<Sum>,
    inside: Vec<Vec<usize>>,
}

impl Cells {
    fn of(&self, at: Spot) -> (usize, usize) {
        let cell = |value: f64, size: f64| whole(value / size).min(self.wide - 1);
        (cell(at.x, self.size.x), cell(at.y, self.size.y))
    }

    fn fill(&mut self, spots: &[Spot]) {
        self.sums.fill(Sum::default());
        self.inside.iter_mut().for_each(Vec::clear);
        for (at, spot) in spots.iter().enumerate() {
            let (column, row) = self.of(*spot);
            let cell = row * self.wide + column;
            self.inside[cell].push(at);
            add(&mut self.sums[cell], *spot);
        }
    }
}

/// The places of the middles of `bodies` in a picture of `size`.
pub fn place(bodies: &[Body], springs: &[Spring], size: [i32; 2]) -> Vec<[i32; 2]> {
    let count = bodies.len();
    if count == 0 {
        return Vec::new();
    }
    let (width, height) = (units(size[0]).max(1.0), units(size[1]).max(1.0));
    let middle = Spot {
        x: width / 2.0,
        y: height / 2.0,
    };
    let groups = bodies.iter().map(|body| body.group as usize + 1).max();
    let groups = groups.unwrap_or(1).min(count + 1);
    let group = |body: &Body| (body.group as usize).min(groups - 1);
    // Each group begins together, which saves the springs most of the way.
    let mut dice = Dice(7);
    let mut around = |spot: Spot, part: f64| Spot {
        x: spot.x + (dice.roll() - 0.5) * width * part,
        y: spot.y + (dice.roll() - 0.5) * height * part,
    };
    let homes: Vec<Spot> = (0..groups).map(|_| around(middle, 0.7)).collect();
    let mut spots: Vec<Spot> = bodies
        .iter()
        .map(|body| match body.start {
            Some([x, y]) => Spot {
                x: units(x).clamp(0.0, width),
                y: units(y).clamp(0.0, height),
            },
            None => around(homes[group(body)], 0.3),
        })
        .collect();
    let radii: Vec<f64> = bodies.iter().map(|body| units(body.radius)).collect();
    let mut pulls: Vec<Vec<(usize, f64)>> = vec![Vec::new(); count];
    for spring in springs {
        if spring.from != spring.to && spring.from < count && spring.to < count {
            let length = 95.0 - (spring.weight * 6.0).clamp(0.0, 30.0);
            pulls[spring.from].push((spring.to, length));
            pulls[spring.to].push((spring.from, length));
        }
    }
    let push = width * height / real(count.max(8)) / 5.0;
    // With as many cells as this, near ones and distant ones cost the same.
    let wide = whole((3.0 * real(count).sqrt()).sqrt()).max(1);
    let mut cells = Cells {
        wide,
        size: Spot {
            x: width / real(wide),
            y: height / real(wide),
        },
        sums: vec![Sum::default(); wide * wide],
        inside: vec![Vec::new(); wide * wide],
    };
    let flat = (height / width).min(1.0).powi(2);
    let mut speeds = vec![Spot::default(); count];
    let mut middles = vec![Sum::default(); groups];
    for round in 0..ROUNDS {
        cells.fill(&spots);
        middles.fill(Sum::default());
        for (body, spot) in bodies.iter().zip(&spots) {
            add(&mut middles[group(body)], *spot);
        }
        let fastest = FASTEST * (1.0 - f64::from(round) / 480.0).max(0.2);
        let step = |(at, speed): (usize, &mut Spot)| {
            let here = spots[at];
            let mut force = pushed(at, &spots, &radii, &cells, push);
            for (other, length) in &pulls[at] {
                let (x, y) = (spots[*other].x - here.x, spots[*other].y - here.y);
                let distance = (x * x + y * y).sqrt().max(0.1);
                let pull = (distance - length) * SPRING / distance;
                force.x += x * pull;
                force.y += y * pull;
            }
            // A picture is wider than high, and the whole width should be used.
            force.x += (middle.x - here.x) * TO_THE_MIDDLE * flat;
            force.y += (middle.y - here.y) * TO_THE_MIDDLE;
            let home = middles[group(&bodies[at])];
            if home.count > 1.0 {
                force.x += (home.x / home.count - here.x) * TO_ITS_GROUP;
                force.y += (home.y / home.count - here.y) * TO_ITS_GROUP;
            }
            speed.x += force.x;
            speed.y += force.y;
            let to = Spot {
                x: (here.x + speed.x.clamp(-fastest, fastest)).clamp(0.0, width),
                y: (here.y + speed.y.clamp(-fastest, fastest)).clamp(0.0, height),
            };
            speed.x *= SLOWS_DOWN;
            speed.y *= SLOWS_DOWN;
            to
        };
        spots = if count < MANY {
            speeds.iter_mut().enumerate().map(step).collect()
        } else {
            speeds.par_iter_mut().enumerate().map(step).collect()
        };
    }
    spots
        .into_iter()
        .map(|spot| [thousandths(spot.x), thousandths(spot.y)])
        .collect()
}

/// How the others push a node: those in the cells around it one by one, and what is further
/// away as one in the middle of its cell.
fn pushed(at: usize, spots: &[Spot], radii: &[f64], cells: &Cells, push: f64) -> Spot {
    let here = spots[at];
    let (column, row) = cells.of(here);
    let mut force = Spot::default();
    for (cell, sum) in cells.sums.iter().enumerate() {
        if sum.count == 0.0 {
            continue;
        }
        if (cell % cells.wide).abs_diff(column) > 1 || (cell / cells.wide).abs_diff(row) > 1 {
            let (x, y) = (here.x - sum.x / sum.count, here.y - sum.y / sum.count);
            let squared = x * x + y * y + 0.01;
            let away = push * sum.count / (squared * squared.sqrt());
            force.x += x * away;
            force.y += y * away;
            continue;
        }
        for other in &cells.inside[cell] {
            if *other == at {
                continue;
            }
            let (mut x, y) = (here.x - spots[*other].x, here.y - spots[*other].y);
            if x == 0.0 && y == 0.0 {
                // Two in one place would push each other nowhere.
                x = if at < *other { -0.1 } else { 0.1 };
            }
            let squared = x * x + y * y + 0.01;
            let distance = squared.sqrt();
            let close = radii[at] + radii[*other] + GAP - distance;
            let away = push / squared + close.max(0.0) * 0.5;
            force.x += x / distance * away;
            force.y += y / distance * away;
        }
    }
    force
}

fn add(sum: &mut Sum, spot: Spot) {
    sum.x += spot.x;
    sum.y += spot.y;
    sum.count += 1.0;
}

/// Numbers that look random and are the same every time (Lehmer's generator).
struct Dice(u64);

impl Dice {
    fn roll(&mut self) -> f64 {
        self.0 = self.0 * 16_807 % 2_147_483_647;
        f64::from(u32::try_from(self.0).unwrap_or(0)) / 2_147_483_647.0
    }
}

fn units(thousandths: i32) -> f64 {
    f64::from(thousandths) / 1000.0
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "places stay inside the picture, whose size is an i32"
)]
fn thousandths(units: f64) -> i32 {
    (units * 1000.0).round() as i32
}

#[expect(
    clippy::cast_precision_loss,
    reason = "a picture has thousands of nodes"
)]
fn real(count: usize) -> f64 {
    count as f64
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "only used on numbers from zero to the size of a grid"
)]
fn whole(value: f64) -> usize {
    value.max(0.0) as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: [i32; 2] = [1_600_000, 1_000_000];

    fn body(group: u32) -> Body {
        Body {
            radius: 10_000,
            group,
            start: None,
        }
    }

    /// `groups` rings of `each` nodes, each ring joined to the next by one link.
    fn rings(groups: u32, each: usize) -> (Vec<Body>, Vec<Spring>) {
        let bodies: Vec<Body> = (0..groups)
            .flat_map(|group| vec![body(group); each])
            .collect();
        let springs = (0..bodies.len())
            .map(|from| {
                let first = from / each * each;
                let to = if from == first {
                    (first + each) % bodies.len()
                } else {
                    first + (from - first + 1) % each
                };
                Spring {
                    from,
                    to,
                    weight: 1.0,
                }
            })
            .collect();
        (bodies, springs)
    }

    fn distance(a: [i32; 2], b: [i32; 2]) -> f64 {
        let (x, y) = (units(a[0] - b[0]), units(a[1] - b[1]));
        (x * x + y * y).sqrt()
    }

    #[test]
    fn circles_stay_apart_inside_the_picture_and_the_same_every_time() {
        // With and without sharing the work.
        for (groups, each) in [(6, 15), (20, 20)] {
            let (bodies, springs) = rings(groups, each);
            let places = place(&bodies, &springs, SIZE);
            assert_eq!(places, place(&bodies, &springs, SIZE));
            for (at, a) in places.iter().enumerate() {
                assert!(a[0] >= 0 && a[0] <= SIZE[0] && a[1] >= 0 && a[1] <= SIZE[1]);
                for b in &places[at + 1..] {
                    assert!(distance(*a, *b) > 20.0, "{a:?} touches {b:?}");
                }
            }
        }
    }

    #[test]
    fn a_group_is_nearer_to_itself_than_to_others() {
        let (bodies, springs) = rings(5, 12);
        let places = place(&bodies, &springs, SIZE);
        let (mut inside, mut outside) = ((0.0, 0.0), (0.0, 0.0));
        for (a, one) in places.iter().zip(&bodies) {
            for (b, other) in places.iter().zip(&bodies) {
                let sum = if one.group == other.group {
                    &mut inside
                } else {
                    &mut outside
                };
                sum.0 += distance(*a, *b);
                sum.1 += 1.0;
            }
        }
        assert!(inside.0 / inside.1 * 1.8 < outside.0 / outside.1);
    }

    #[test]
    fn what_was_seen_before_is_found_near_its_old_place() {
        let (mut bodies, springs) = rings(3, 8);
        let before = place(&bodies, &springs, SIZE);
        // In the other order, a picture from nothing would look different.
        bodies.reverse();
        let turned = |spring: &Spring| Spring {
            from: 23 - spring.from,
            to: 23 - spring.to,
            weight: spring.weight,
        };
        let springs: Vec<Spring> = springs.iter().map(turned).collect();
        let moved = |bodies: &[Body]| {
            let after = place(bodies, &springs, SIZE);
            let pairs = before.iter().rev().zip(after);
            pairs.map(|(a, b)| distance(*a, b)).sum::<f64>() / 24.0
        };
        let from_nothing = moved(&bodies);
        for (body, place) in bodies.iter_mut().rev().zip(&before) {
            body.start = Some(*place);
        }
        let from_there = moved(&bodies);
        assert!(
            from_there < 40.0 && from_there * 3.0 < from_nothing,
            "{from_there} {from_nothing}"
        );
    }

    #[test]
    fn nothing_and_nodes_in_one_place_are_no_trouble() {
        assert!(place(&[], &[], SIZE).is_empty());
        let same = Body {
            start: Some([500_000, 500_000]),
            ..body(0)
        };
        let far = Body {
            group: u32::MAX,
            ..body(0)
        };
        let lost = Spring {
            from: 0,
            to: 9,
            weight: 1.0,
        };
        let places = place(&[same, same, far], &[lost], SIZE);
        assert!(distance(places[0], places[2]) > 20.0);
    }
}
