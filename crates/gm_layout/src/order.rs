//! The order inside each layer. Fewest crossings is a hard problem, so this moves items to
//! the average place of their neighbours, swaps neighbours while that helps, and keeps the
//! best order it has seen.

use crate::layered::Item;

const SWEEPS: usize = 16;

/// The layers from top to bottom, each from left to right, and how often edges cross.
pub(crate) fn rows(items: &[Item]) -> (Vec<Vec<usize>>, u64) {
    let count = items.iter().map(|item| item.layer + 1).max().unwrap_or(0);
    let mut rows = vec![Vec::new(); count];
    // Walking along the edges puts what belongs together side by side from the start.
    let mut seen = vec![false; items.len()];
    for start in 0..items.len() {
        if !items[start].above.is_empty() {
            continue;
        }
        let mut walk = vec![start];
        while let Some(item) = walk.pop() {
            if std::mem::replace(&mut seen[item], true) {
                continue;
            }
            rows[items[item].layer].push(item);
            walk.extend(items[item].below.iter().rev());
        }
    }
    let mut places = vec![0; items.len()];
    for row in &rows {
        number(row, &mut places);
    }
    let mut best = rows.clone();
    let mut fewest = crossings(items, &rows, &places);
    for sweep in 0..SWEEPS {
        if fewest == 0 {
            break;
        }
        let downwards = sweep % 2 == 0;
        for at in 0..count {
            let row = &mut rows[if downwards { at } else { count - 1 - at }];
            let near = |item: usize| {
                if downwards {
                    &items[item].above
                } else {
                    &items[item].below
                }
            };
            sort(row, &near, &places);
            number(row, &mut places);
        }
        swap(items, &mut rows, &mut places);
        let found = crossings(items, &rows, &places);
        if found < fewest {
            fewest = found;
            best.clone_from(&rows);
        }
    }
    (best, fewest)
}

fn number(row: &[usize], places: &mut [usize]) {
    for (place, item) in row.iter().enumerate() {
        places[*item] = place;
    }
}

/// Sorts by the average place of the neighbours. Items without neighbours stay where they
/// are, and equal ones keep their order.
fn sort<'items>(row: &mut [usize], near: &impl Fn(usize) -> &'items Vec<usize>, places: &[usize]) {
    let free: Vec<usize> = (0..row.len())
        .filter(|at| !near(row[*at]).is_empty())
        .collect();
    let mut moving: Vec<usize> = free.iter().map(|at| row[*at]).collect();
    let average = |item: usize| {
        let sum: usize = near(item).iter().map(|other| places[*other]).sum();
        (sum as u128, near(item).len() as u128)
    };
    moving.sort_by(|a, b| {
        let ((sum_a, count_a), (sum_b, count_b)) = (average(*a), average(*b));
        (sum_a * count_b).cmp(&(sum_b * count_a))
    });
    for (at, item) in free.into_iter().zip(moving) {
        row[at] = item;
    }
}

/// Swaps neighbours while that removes crossings.
fn swap(items: &[Item], rows: &mut [Vec<usize>], places: &mut [usize]) {
    for row in rows {
        for _ in 0..4 {
            let mut better = false;
            for at in 1..row.len() {
                let (left, right) = (row[at - 1], row[at]);
                let cost = |first: usize, second: usize| {
                    between(&items[first].above, &items[second].above, places)
                        + between(&items[first].below, &items[second].below, places)
                };
                if cost(right, left) < cost(left, right) {
                    row.swap(at - 1, at);
                    places.swap(left, right);
                    better = true;
                }
            }
            if !better {
                break;
            }
        }
    }
}

/// Crossings among the edges of two neighbours, the first one to the left.
fn between(left: &[usize], right: &[usize], places: &[usize]) -> u64 {
    // A hub can have thousands of edges; trying every pair would take too long there.
    const MOST: usize = 64;
    if left.len() > MOST || right.len() > MOST {
        return 0;
    }
    left.iter()
        .map(|a| {
            right
                .iter()
                .filter(|b| places[**b] < places[*a])
                .map(|_| 1)
                .sum::<u64>()
        })
        .sum()
}

/// Counts pairs of edges between two layers that are in opposite order, with a tree of
/// partial sums.
pub(crate) fn crossings(items: &[Item], rows: &[Vec<usize>], places: &[usize]) -> u64 {
    let mut total = 0;
    for pair in rows.windows(2) {
        let mut sums = vec![0_u64; pair[1].len() + 1];
        let mut added = 0;
        for item in &pair[0] {
            let mut ends: Vec<usize> = items[*item].below.iter().map(|end| places[*end]).collect();
            ends.sort_unstable();
            for end in &ends {
                let mut not_right = 0;
                let mut at = end + 1;
                while at > 0 {
                    not_right += sums[at];
                    at &= at - 1;
                }
                total += added - not_right;
            }
            // Edges that leave one item together do not cross.
            for end in ends {
                let mut at = end + 1;
                while at < sums.len() {
                    sums[at] += 1;
                    at += at.isolate_lowest_one();
                }
                added += 1;
            }
        }
    }
    total
}
