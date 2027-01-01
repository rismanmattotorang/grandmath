//! Layered drawing: every edge points down, long edges bend between the boxes, and boxes
//! never overlap. The steps are those of Sugiyama, Tagawa and Toda (1981).

use crate::order;

/// The box that a vertex needs, in milli-units.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size {
    pub w: i32,
    pub h: i32,
}

/// The least free space between two boxes in a layer, and between two layers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spacing {
    pub beside: i32,
    pub below: i32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Layout {
    /// The top left corner of each box. The drawing starts at 0, 0.
    pub places: Vec<[i32; 2]>,
    pub layers: Vec<usize>,
    /// For each edge, its bends from the first box to the second. Starts at the middle of a
    /// box's lower edge and ends at the middle of an upper edge, unless the edge closes a
    /// cycle: then it runs upwards. An edge from a vertex to itself has no points.
    pub routes: Vec<Vec<[i32; 2]>>,
    pub size: [i32; 2],
    pub crossings: u64,
}

/// A vertex, or a bend of an edge that passes through a layer.
pub(crate) struct Item {
    pub w: i64,
    pub layer: usize,
    pub above: Vec<usize>,
    pub below: Vec<usize>,
}

/// Places the graph. An edge `(a, b)` puts `a` above `b` where no cycle forbids it. Edges
/// that name a vertex out of range are left out and get no route.
pub fn layered(sizes: &[Size], edges: &[(usize, usize)], spacing: Spacing) -> Layout {
    let count = sizes.len();
    if count == 0 {
        return Layout {
            routes: vec![Vec::new(); edges.len()],
            ..Layout::default()
        };
    }
    let known = |(from, to): (usize, usize)| from != to && from < count && to < count;
    let down = without_cycles(count, edges, known);
    let layers = layers(count, edges, &down);

    let mut items: Vec<Item> = sizes
        .iter()
        .zip(&layers)
        .map(|(size, layer)| Item {
            w: i64::from(size.w.max(0)),
            layer: *layer,
            above: Vec::new(),
            below: Vec::new(),
        })
        .collect();
    // For each edge its items from top to bottom.
    let mut chains = Vec::with_capacity(edges.len());
    for (edge, down) in edges.iter().zip(&down) {
        if !known(*edge) {
            chains.push(Vec::new());
            continue;
        }
        let (top, bottom) = if *down { *edge } else { (edge.1, edge.0) };
        let mut chain = vec![top];
        for layer in layers[top] + 1..layers[bottom] {
            chain.push(items.len());
            items.push(Item {
                w: 0,
                layer,
                above: Vec::new(),
                below: Vec::new(),
            });
        }
        chain.push(bottom);
        for pair in chain.windows(2) {
            items[pair[0]].below.push(pair[1]);
            items[pair[1]].above.push(pair[0]);
        }
        chains.push(chain);
    }

    let (rows, crossings) = order::rows(&items);
    let centres = across(&items, &rows, count, i64::from(spacing.beside.max(0)));
    let mut tops = Vec::with_capacity(rows.len());
    let mut heights = Vec::with_capacity(rows.len());
    let mut y = 0_i64;
    for row in &rows {
        let tallest = row
            .iter()
            .filter_map(|item| sizes.get(*item))
            .map(|size| i64::from(size.h.max(0)))
            .max()
            .unwrap_or(0);
        tops.push(y);
        heights.push(tallest);
        y += tallest + i64::from(spacing.below.max(0));
    }
    let left = (0..items.len())
        .map(|item| centres[item] - items[item].w / 2)
        .min()
        .unwrap_or(0);
    let right = (0..items.len())
        .map(|item| centres[item] - items[item].w / 2 + items[item].w)
        .max()
        .unwrap_or(0);
    let bottom = y - i64::from(spacing.below.max(0));

    let height = |item: usize| i64::from(sizes[item].h.max(0));
    let top = |item: usize| {
        let layer = items[item].layer;
        tops[layer] + (heights[layer] - height(item)) / 2
    };
    let places = (0..count)
        .map(|item| narrow([centres[item] - items[item].w / 2 - left, top(item)]))
        .collect();
    let routes = chains
        .iter()
        .zip(&down)
        .map(|(chain, down)| {
            let mut route = Vec::new();
            for (at, item) in chain.iter().enumerate() {
                let x = centres[*item] - left;
                let layer = items[*item].layer;
                if at == 0 {
                    route.push(narrow([x, top(*item) + height(*item)]));
                } else if at == chain.len() - 1 {
                    route.push(narrow([x, top(*item)]));
                } else {
                    // Straight through the layer, so that it stays clear of the boxes.
                    route.push(narrow([x, tops[layer]]));
                    if heights[layer] > 0 {
                        route.push(narrow([x, tops[layer] + heights[layer]]));
                    }
                }
            }
            if !down {
                route.reverse();
            }
            route
        })
        .collect();
    Layout {
        places,
        layers,
        routes,
        size: narrow([right - left, bottom]),
        crossings,
    }
}

fn narrow(at: [i64; 2]) -> [i32; 2] {
    at.map(|value| i32::try_from(value).unwrap_or(i32::MAX))
}

/// For each edge, whether it points down. The edges that a walk finds to close a cycle are
/// turned round.
fn without_cycles(
    count: usize,
    edges: &[(usize, usize)],
    known: impl Fn((usize, usize)) -> bool,
) -> Vec<bool> {
    #[derive(Clone, Copy, PartialEq)]
    enum Seen {
        No,
        Open,
        Done,
    }
    let mut leaving = vec![Vec::new(); count];
    for (index, edge) in edges.iter().enumerate() {
        if known(*edge) {
            leaving[edge.0].push(index);
        }
    }
    let mut down = vec![true; edges.len()];
    let mut seen = vec![Seen::No; count];
    for start in 0..count {
        if seen[start] != Seen::No {
            continue;
        }
        seen[start] = Seen::Open;
        // The walk keeps its own stack: an import chain can be longer than the thread's.
        let mut walk = vec![(start, 0)];
        while let Some((vertex, next)) = walk.last_mut() {
            let Some(edge) = leaving[*vertex].get(*next).copied() else {
                seen[*vertex] = Seen::Done;
                walk.pop();
                continue;
            };
            *next += 1;
            let target = edges[edge].1;
            match seen[target] {
                Seen::No => {
                    seen[target] = Seen::Open;
                    walk.push((target, 0));
                }
                Seen::Open => down[edge] = false,
                Seen::Done => {}
            }
        }
    }
    down
}

/// The longest path from the top, then every vertex without anything above it moves down
/// next to what it points to.
fn layers(count: usize, edges: &[(usize, usize)], down: &[bool]) -> Vec<usize> {
    let mut below = vec![Vec::new(); count];
    let mut waiting = vec![0_usize; count];
    for ((from, to), down) in edges.iter().zip(down) {
        if from == to || *from >= count || *to >= count {
            continue;
        }
        let (top, bottom) = if *down { (*from, *to) } else { (*to, *from) };
        below[top].push(bottom);
        waiting[bottom] += 1;
    }
    let top: Vec<usize> = (0..count).filter(|vertex| waiting[*vertex] == 0).collect();
    let mut layers = vec![0; count];
    let mut ready = top.clone();
    while let Some(vertex) = ready.pop() {
        for next in &below[vertex] {
            layers[*next] = layers[*next].max(layers[vertex] + 1);
            waiting[*next] -= 1;
            if waiting[*next] == 0 {
                ready.push(*next);
            }
        }
    }
    for vertex in top {
        if let Some(nearest) = below[vertex].iter().map(|next| layers[*next]).min() {
            layers[vertex] = nearest - 1;
        }
    }
    layers
}

/// The middle of each item from left to right. Each pass moves a row as close to its
/// neighbours as its order and the free space allow.
fn across(items: &[Item], rows: &[Vec<usize>], boxes: usize, beside: i64) -> Vec<i64> {
    // Even, so that the last pass centres boxes above what hangs from them.
    const PASSES: usize = 12;
    let mut centres = vec![0_i64; items.len()];
    for row in rows {
        let mut x = 0;
        for (at, item) in row.iter().enumerate() {
            if at > 0 {
                x += apart(items, row[at - 1], *item, beside);
            }
            centres[*item] = x;
        }
        for item in row {
            centres[*item] -= x / 2;
        }
    }
    for pass in 0..PASSES {
        let downwards = pass % 2 == 0;
        for at in 0..rows.len() {
            let row = &rows[if downwards { at } else { rows.len() - 1 - at }];
            let wishes: Vec<(i64, i64)> = row
                .iter()
                .map(|item| {
                    let found = &items[*item];
                    let near = if downwards {
                        &found.above
                    } else {
                        &found.below
                    };
                    let bend = *item >= boxes;
                    match i64::try_from(near.len()) {
                        Ok(length) if length > 0 => (
                            near.iter()
                                .map(|other| centres[*other])
                                .sum::<i64>()
                                .div_euclid(length),
                            // Long edges should be straight.
                            if bend { 8 } else { length.min(4) },
                        ),
                        _ => (centres[*item], 1),
                    }
                })
                .collect();
            settle(items, row, &wishes, beside, &mut centres);
        }
    }
    centres
}

fn apart(items: &[Item], left: usize, right: usize, beside: i64) -> i64 {
    // Two lines may run closer to each other than two boxes.
    let space = if items[left].w == 0 && items[right].w == 0 {
        beside / 2
    } else {
        beside
    };
    (items[left].w + 1) / 2 + space + (items[right].w + 1) / 2
}

/// Gives each item of a row the place nearest to its wish, in the sense of least squares,
/// that keeps the order and the space. With the needed space taken off, the places only
/// have to increase, and joining neighbours that are out of order solves that exactly.
fn settle(items: &[Item], row: &[usize], wishes: &[(i64, i64)], beside: i64, centres: &mut [i64]) {
    struct Block {
        sum: i64,
        weight: i64,
        members: usize,
    }
    let mut offsets = Vec::with_capacity(row.len());
    let mut offset = 0;
    for (at, item) in row.iter().enumerate() {
        if at > 0 {
            offset += apart(items, row[at - 1], *item, beside);
        }
        offsets.push(offset);
    }
    let mut blocks: Vec<Block> = Vec::new();
    for ((wish, weight), offset) in wishes.iter().zip(&offsets) {
        let mut block = Block {
            sum: (wish - offset) * weight,
            weight: *weight,
            members: 1,
        };
        while let Some(before) = blocks.pop_if(|before| {
            before.sum.div_euclid(before.weight) > block.sum.div_euclid(block.weight)
        }) {
            block.sum += before.sum;
            block.weight += before.weight;
            block.members += before.members;
        }
        blocks.push(block);
    }
    let mut at = 0;
    for block in blocks {
        let place = block.sum.div_euclid(block.weight);
        for _ in 0..block.members {
            centres[row[at]] = place + offsets[at];
            at += 1;
        }
    }
}
