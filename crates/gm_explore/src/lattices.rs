//! Path C: lattices, theta functions and scenes C4 to C7.

use gm_scene::{Ease, Prop, Role, Scene};

use crate::board::*;
use crate::number::{Fixed, ONE, TWO_PI, decimal, exp, gcd, milli, over, primes, times, written};
use crate::zeta::{RH, anchor};
use crate::{Exploration, Parameter, Values, hundredths, parameter};

pub const ALL: &[Exploration] = &[
    Exploration {
        id: "lattice-area",
        parameters: &[parameter("k", "Add the first arrow", [-2, 2], 1)],
        build: area,
    },
    Exploration {
        id: "squeeze",
        parameters: &[parameter("m", "Copies m", [1, 30], 6)],
        build: squeeze,
    },
    Exploration {
        id: "theta",
        parameters: &[Parameter {
            step: 5,
            text: hundredths,
            ..parameter("t", "Width t", [25, 400], 50)
        }],
        build: theta,
    },
    Exploration {
        id: "short-forms",
        parameters: &[
            Parameter {
                text: |at| prime(at).to_string(),
                ..parameter("p", "Prime p", [0, 12], 6)
            },
            parameter("a", "Number a", [1, 42], 7),
        ],
        build: short,
    },
    Exploration {
        id: "enough-forms",
        parameters: &[
            parameter("width", "Hours in the pattern", [1, 11], 5),
            parameter("copies", "Translates", [1, 12], 4),
        ],
        build: enough,
    },
    Exploration {
        id: "long-forms",
        parameters: &[
            parameter("a", "First arrow, right", [-3, 3], 2),
            parameter("b", "First arrow, up", [-3, 3], 1),
            parameter("c", "Second arrow, right", [-3, 3], 1),
            parameter("d", "Second arrow, up", [-3, 3], 2),
        ],
        build: long,
    },
];

/// The lattice of the two lessons about area: two arrows that span it.
const FIRST: Point = [90_000, 20_000];
const SECOND: Point = [30_000, 80_000];
const CELL: i64 = 90 * 80 - 20 * 30;
const ORIGIN: Point = [250_000, 300_000];

fn spot(a: i32, b: i32) -> Point {
    [
        ORIGIN[0] + a * FIRST[0] + b * SECOND[0],
        ORIGIN[1] - a * FIRST[1] - b * SECOND[1],
    ]
}

/// The points of the lattice on the left part of the canvas.
fn lattice(board: &mut Board) {
    for a in -9..=9_i32 {
        for b in -9..=9_i32 {
            let [x, y] = spot(a, b);
            if (30_000..=590_000).contains(&x) && (40_000..=520_000).contains(&y) {
                board.put(dot(
                    format!("p{}-{}", a + 9, b + 9),
                    [x, y],
                    4_500,
                    Role::Ink,
                ));
            }
        }
    }
}

fn sides(board: &mut Board, first: [i32; 2], second: [i32; 2]) {
    board.put(dot("origin", ORIGIN, 6_500, Role::Ink));
    for (name, [a, b], role) in [("first", first, Role::Teal), ("second", second, Role::Rust)] {
        if [a, b] != [0, 0] {
            board.put(dot(format!("{name}-tip"), spot(a, b), 7_000, role));
            board.draw(
                0,
                700,
                arrow(name, "origin", &format!("{name}-tip"), role, 4_000)
                    .alt(&format!("The {name} arrow")),
            );
        }
    }
}

fn area(values: &Values) -> Scene {
    let k = values.get("k");
    let mut board = Board::new(
        "lattice-area",
        "One lattice, many cells",
        "A lattice is a regular pattern of points. Different cells can make the same pattern, but their area is always the same.",
    );
    board.step(
        3500,
        "A pattern of points",
        "Two arrows make it: go along them as often as you like, also backwards.",
    );
    lattice(&mut board);
    sides(&mut board, [1, 0], [0, 1]);
    let cell = |k: i32| [spot(0, 0), spot(1, 0), spot(1 + k, 1), spot(k, 1)];
    board.show(
        500,
        polygon("cell", &cell(0), Role::Accent, Role::Ink, 1_500)
            .pale(450)
            .alt("The cell between the two arrows"),
    );
    board
        .step(
            4500,
            &format!("Add the first arrow {k} times to the second"),
            "The cell leans to the side. The points do not move.",
        )
        .ask = Some("What happens to the area of the cell?".into());
    board.show(
        0,
        polygon("leaning", &cell(k), Role::Teal, Role::Ink, 1_500)
            .pale(350)
            .alt("The leaning cell"),
    );
    board.step(5000, "The area stays", "A cell that leans keeps its floor and its height. This area belongs to the lattice and is called its covolume. It says how many points there are in a large region.");
    board.show(
        0,
        formula(
            "sum",
            [640_000, 130_000],
            28_000,
            &format!("\\det(u,\\,v{})=\\det(u,v)", signed(k)),
        ),
    );
    board.show(
        500,
        words(
            "meaning",
            [640_000, 200_000],
            19_000,
            Role::Muted,
            "Yellow and green have equal areas",
        ),
    );
    board.finish()
}

fn signed(k: i32) -> String {
    match k {
        0 => String::new(),
        1 | -1 => format!("{}u", if k < 0 { '-' } else { '+' }),
        _ => format!("{k:+}u"),
    }
}

fn squeeze(values: &Values) -> Scene {
    let m = values.get("m");
    let (left, main, room) = (70_000, 430_000, 300_000);
    let mut board = Board::new(
        "squeeze",
        "One volume with two bounds",
        "The same volume is bounded from above and from below. The large main part is equal in both, so it cancels.",
    );
    board.claimed(RH, "star_inequality");
    board.step(5500, "A volume, measured twice", "This picture is a schematic, without a scale. Above is a bound from above, below is a bound from below.")
        .ask = Some("What is left when you take away what both have?".into());
    board.put(words(
        "upper-name",
        [left, 70_000],
        19_000,
        Role::Muted,
        "At most: main part + errors",
    ));
    board.put(words(
        "lower-name",
        [left, 230_000],
        19_000,
        Role::Muted,
        "At least: main part + m copies of R",
    ));
    board.show(
        0,
        tile("upper-main", [left, 105_000], [main, 70_000], Role::Muted)
            .pale(600)
            .alt("The main part of the upper bound"),
    );
    board.show(
        500,
        tile(
            "errors",
            [left + main, 105_000],
            [room, 70_000],
            Role::Accent,
        )
        .alt("The errors"),
    );
    board.show(
        1000,
        tile("lower-main", [left, 265_000], [main, 70_000], Role::Muted)
            .pale(600)
            .alt("The main part of the lower bound"),
    );
    let wide = room / m;
    for copy in 0..m {
        board.show(
            1500 + copy * 2000 / m,
            tile(
                format!("copy-{copy}"),
                [left + main + copy * wide, 265_000],
                [wide, 70_000],
                Role::Rust,
            )
            .alt("One copy of the prime sum R"),
        );
    }
    board
        .step(
            5000,
            "The main part cancels",
            "It is the same in both. What remains is that m copies of R fit into the errors.",
        )
        .anchor = anchor(
        "src/New/Reduction/MainInequality.lean",
        136,
        "star_inequality",
    );
    for id in ["upper-main", "lower-main"] {
        board.change(id, Prop::Opacity, 0, 1000, [600, 100], Ease::Smooth);
    }
    board.show(
        600,
        formula(
            "star",
            [left, 385_000],
            32_000,
            "m\\cdot R\\;\\le\\;\\text{errors}",
        ),
    );
    board.step(6000, "More copies, a smaller R", &format!("With {m} {} in the same room, each one is at most 1/{m} of it. In the proof m is about √x, and that gives the bound x to the power −½.", if m == 1 { "copy" } else { "copies" }))
        .anchor = anchor("src/New/Reduction/OneSidedBound.lean", 137, "eventually_primeRemainder_le_mul_rpow");
    board.show(
        0,
        tile("one", [left + main, 385_000], [wide, 45_000], Role::Rust)
            .alt("The largest that one copy can be"),
    );
    board.show(
        500,
        formula(
            "bound",
            [left, 455_000],
            30_000,
            "R\\;\\le\\;\\frac{\\text{errors}}{m},\\qquad m\\approx\\sqrt{x}",
        ),
    );
    board.step(5500, "What the picture leaves out", "The volume belongs to a determinant made from automorphic forms, and x is far beyond any computer. Three theorems give the two bounds: short forms, enough forms, and long forms. The next lessons show each one on a small example.");
    board.finish()
}

fn theta(values: &Values) -> Scene {
    let t = over(i64::from(values.get("t")), 100);
    let other = over(ONE, t);
    let bell = |n: i32, t: Fixed| exp(-times(times(TWO_PI / 2, i64::from(n * n) * ONE), t));
    let total = |t: Fixed| (-9..=9).map(|n| bell(n, t)).sum::<Fixed>();
    let floor = 400_000;
    let mut board = Board::new(
        "theta",
        "Narrow becomes wide",
        "Add the heights of a bell curve at all whole numbers. The sum for t and the sum for 1/t know each other.",
    );
    let panel = |board: &mut Board, name: &str, left: i32, t: Fixed, role: Role| {
        let place = |n: i32| left + (n + 6) * 33_000;
        for n in -6..=6 {
            let tall = milli(bell(n, t), 260_000);
            if n % 2 == 0 {
                board.put(label(
                    format!("{name}-n{}", n + 6),
                    [place(n), floor + 20_000],
                    15_000,
                    Role::Muted,
                    &n.to_string(),
                ));
            }
            if tall > 300 {
                board.show(
                    200 + n.abs() * 300,
                    tile(
                        format!("{name}-{}", n + 6),
                        [place(n) - 12_000, floor - tall],
                        [24_000, tall],
                        role,
                    )
                    .alt(&format!("Height {} at {n}", written(bell(n, t), 3))),
                );
            }
        }
        board.put(line(
            format!("{name}-floor"),
            &[[left - 15_000, floor], [place(6) + 15_000, floor]],
            Role::Muted,
            1_500,
        ));
    };
    board.step(
        4500,
        &format!("Bells for t = {}", written(t, 2)),
        "At each whole number n stands a bar. Its height falls very fast with n².",
    );
    panel(&mut board, "left", 60_000, t, Role::Teal);
    board.show(
        0,
        formula(
            "sum",
            [60_000, 40_000],
            26_000,
            "\\theta(t)=\\sum_{n\\in\\mathbb{Z}}e^{-\\pi n^2 t}",
        ),
    );
    board
        .step(
            4500,
            &format!("Bells for 1/t = {}", written(other, 2)),
            "Where the first ones are wide, these are narrow.",
        )
        .ask = Some("How are the two sums related?".into());
    panel(&mut board, "right", 540_000, other, Role::Rust);
    board.step(6000, "The same number, up to a factor", "Poisson's formula gives this rule. A function with such a rule is a modular form. The same rule is behind the mirror symmetry of the zeta function.");
    let root = i64::try_from((i128::from(t) << 30).isqrt()).unwrap_or(ONE);
    board.show(
        0,
        formula(
            "left-sum",
            [60_000, 450_000],
            24_000,
            &format!(
                "\\sqrt{{t}}\\;\\theta(t)={}",
                written(times(root, total(t)), 4)
            ),
        ),
    );
    board.show(
        500,
        formula(
            "right-sum",
            [540_000, 450_000],
            24_000,
            &format!("\\theta(1/t)={}", written(total(other), 4)),
        ),
    );
    board.step(6500, "From here to the proof", "Theta functions of several variables carry automorphic forms from one group to another. The proof in the repository lifts a form again and again in this way. That part is only told here, not computed.");
    board.finish()
}

/// The primes from 2 to 41, by their place.
fn prime(at: i32) -> i32 {
    primes(41)
        .get(usize::try_from(at).unwrap_or(0))
        .map_or(2, |p| *p as i32)
}

fn short(values: &Values) -> Scene {
    let p = prime(values.get("p"));
    let a = values.get("a") % p;
    let (centre, unit, reach) = ([290_000, 285_000], 30_000, 7);
    let inside = |x: i32, y: i32| (x - a * y).rem_euclid(p) == 0;
    let place = |x: i32, y: i32| [centre[0] + x * unit, centre[1] - y * unit];
    let mut board = Board::new(
        "short-forms",
        "A condition that leaves something short",
        "Keep only points that satisfy a condition modulo p. The more you throw away, the further out the next point can be, but never by much.",
    );
    board.claimed(RH, "span_short_integralRamified_eq_top");
    board.step(5000, &format!("Keep one point in {p}"), &format!("Keep the points (x, y) where {p} divides x − {a}y. They form a lattice, and its cell has the area {p}."));
    let mut nearest: Option<(i32, Point)> = None;
    for x in -reach..=reach {
        for y in -reach..=reach {
            let kept = inside(x, y);
            let id = format!("p{}-{}", x + reach, y + reach);
            board.put(
                dot(
                    id.clone(),
                    place(x, y),
                    if kept { 6_000 } else { 3_000 },
                    if kept { Role::Teal } else { Role::Muted },
                )
                .pale(if kept { 1000 } else { 450 }),
            );
            let size = x * x + y * y;
            if kept && size > 0 && nearest.is_none_or(|(least, _)| size < least) {
                nearest = Some((size, [x, y]));
            }
        }
    }
    board.put(ring("origin", centre, 10_000, Role::Ink, 2_500).alt("The middle"));
    // The square of 2p / sqrt 3 in thousandths.
    let limit = i64::from(p) * 1_154_701 / 1000;
    let radius = to_radius(limit, unit);
    board.step(5000, "There is always a close one", "Every lattice in the plane with this area has a point inside the circle, other than the middle.")
        .ask = Some("Can you find numbers for which the circle is empty?".into());
    board.draw(
        0,
        1500,
        ring("circle", centre, radius, Role::Accent, 3_000)
            .alt("The circle that must contain a point"),
    );
    board.show(
        500,
        formula(
            "bound",
            [590_000, 110_000],
            26_000,
            &format!(
                "|v|^2\\le\\frac{{2}}{{\\sqrt 3}}\\cdot {p}\\approx {}",
                decimal(limit / 100, 1)
            ),
        ),
    );
    let (size, [x, y]) = nearest.unwrap_or((0, [0, 0]));
    board.step(
        4500,
        "The shortest one",
        &format!(
            "Here it is ({}, {}), and its length squared is {size}.",
            decimal(x.into(), 0),
            decimal(y.into(), 0)
        ),
    );
    board.put(dot("tip", place(x, y), 9_000, Role::Rust).pale(0));
    board.change("tip", Prop::Opacity, 0, FADE, [0, 1000], Ease::Smooth);
    board.draw(
        0,
        700,
        arrow("shortest", "origin", "tip", Role::Rust, 4_000)
            .alt("The shortest arrow of the lattice"),
    );
    board.show(
        300,
        formula(
            "found",
            [590_000, 190_000],
            26_000,
            &format!("|v|^2={size}\\le {}", decimal(limit / 100, 1)),
        ),
    );
    board.step(6500, "What it stands for", "The first theorem behind the squeeze says that certain spaces are spanned by short integral forms. There, many primes divide the values of a form, and each gives such a condition. This toy lattice shows only the idea.")
        .anchor = anchor("src/New/Reduction/ShortAndEnough.lean", 192, "span_short_integralRamified_eq_top");
    board.finish()
}

/// The root of `square` thousandths, in lengths of `unit`.
fn to_radius(square: i64, unit: i32) -> i32 {
    (square * i64::from(unit) * i64::from(unit) / 1000).isqrt() as i32
}

/// The rank of the first `copies` translates of a pattern with `width` hours on a clock
/// with 12. Counted modulo a large prime, by elimination.
fn rank(width: i32, copies: i32) -> usize {
    const P: i64 = 1_000_003;
    let inverse = |value: i64| {
        let (mut base, mut power, mut result) = (value.rem_euclid(P), P - 2, 1);
        while power > 0 {
            if power % 2 == 1 {
                result = result * base % P;
            }
            base = base * base % P;
            power /= 2;
        }
        result
    };
    let mut rows: Vec<Vec<i64>> = (0..copies)
        .map(|shift| {
            (0..HOURS)
                .map(|hour| i64::from(covers(width, shift, hour)))
                .collect()
        })
        .collect();
    let mut rank = 0;
    for column in 0..HOURS as usize {
        let Some(pivot) = (rank..rows.len()).find(|row| rows[*row][column] != 0) else {
            continue;
        };
        rows.swap(rank, pivot);
        let scale = inverse(rows[rank][column]);
        let first: Vec<i64> = rows[rank].iter().map(|entry| entry * scale % P).collect();
        for row in rows.iter_mut().skip(rank + 1) {
            let factor = row[column];
            for (entry, other) in row.iter_mut().zip(&first) {
                *entry = (*entry - factor * other).rem_euclid(P);
            }
        }
        rank += 1;
    }
    rank
}

const HOURS: i32 = 12;

fn covers(width: i32, shift: i32, hour: i32) -> bool {
    (hour - shift).rem_euclid(HOURS) < width
}

fn enough(values: &Values) -> Scene {
    let (width, copies) = (values.get("width"), values.get("copies"));
    let (left, top, cell) = (110_000, 60_000, 35_000);
    let rank = rank(width, copies);
    let common = gcd(width, HOURS);
    let most = HOURS - common + 1;
    let mut board = Board::new(
        "enough-forms",
        "A few copies span almost everything",
        "Move one pattern around a clock. How many different patterns can you build by adding and subtracting its copies?",
    );
    board.claimed(RH, "enough_forms");
    board.step(4000, "One pattern on a clock", &format!("It covers {width} of 12 hours. Each row below will be the same pattern, moved by one more hour."));
    for hour in 0..HOURS {
        board.put(label(
            format!("hour-{hour}"),
            [left + hour * cell + cell / 2, top - 20_000],
            16_000,
            Role::Muted,
            &hour.to_string(),
        ));
    }
    for shift in 0..HOURS {
        for hour in 0..HOURS {
            let full = covers(width, shift, hour);
            let node = tile(
                format!("c{shift}-{hour}"),
                [left + hour * cell, top + shift * cell],
                [cell; 2],
                if full { Role::Teal } else { Role::Paper },
            );
            if shift == 0 {
                board.put(node);
            } else if shift < copies {
                let id = node.id.clone();
                board.put(node.pale(0));
                board.change(
                    &id,
                    Prop::Opacity,
                    4000 + shift * 200,
                    FADE,
                    [0, 1000],
                    Ease::Smooth,
                );
            }
        }
    }
    board.put(
        frame("clock", [left, top], [cell * HOURS; 2], Role::Muted, 2_000)
            .alt("Room for twelve copies"),
    );
    board
        .step(
            4500,
            &format!("{copies} {}", if copies == 1 { "copy" } else { "copies" }),
            "Copies can be added, subtracted and multiplied by numbers.",
        )
        .ask = Some("How many of them are really new?".into());
    board.step(
        5000,
        &format!("They span {rank} of 12 dimensions"),
        &if rank == copies.unsigned_abs() as usize {
            "Every copy was new: none of them is a mixture of the others.".to_owned()
        } else {
            "Some copies are mixtures of the others, so they add nothing.".to_owned()
        },
    );
    board.show(
        0,
        formula(
            "rank",
            [590_000, 120_000],
            30_000,
            &format!("\\operatorname{{rank}}={rank}"),
        ),
    );
    board.show(
        500,
        formula(
            "most",
            [590_000, 190_000],
            24_000,
            &format!("\\text{{all copies: }}12-\\gcd({width},12)+1={most}"),
        ),
    );
    board.step(6500, "What it stands for", "The second theorem behind the squeeze says that a few translates of one form span almost the whole space. Almost is enough, because the loss goes into the errors.")
        .anchor = anchor("src/New/Reduction/ShortAndEnough.lean", 366, "enough_forms");
    board.finish()
}

fn long(values: &Values) -> Scene {
    let [a, b, c, d] = ["a", "b", "c", "d"].map(|name| values.get(name));
    let cells = (a * d - b * c).abs();
    let mut board = Board::new(
        "long-forms",
        "Independent arrows cannot all be short",
        "Two arrows of a lattice that point in different directions span at least one cell. So their lengths have a product that is not small.",
    );
    board.claimed(RH, "integral_forms_long");
    board.step(
        4000,
        "Choose two arrows of the lattice",
        "Each arrow must end at a point of the pattern.",
    );
    lattice(&mut board);
    sides(&mut board, [a, b], [c, d]);
    board.step(5000, if cells == 0 { "They are not independent" } else { "The area between them" }, &match cells {
        0 => "They lie on one line, so there is no area between them. Move one of them away.".to_owned(),
        1 => "It is exactly one cell, the smallest area that is possible.".to_owned(),
        _ => format!("It is {cells} cells. It is always a whole number of cells, because the corners are points of the lattice."),
    })
    .ask = Some("Can you find two independent arrows with less than one cell between them?".into());
    board.show(
        0,
        polygon(
            "area",
            &[spot(0, 0), spot(a, b), spot(a + c, b + d), spot(c, d)],
            Role::Accent,
            Role::Ink,
            1_500,
        )
        .pale(400)
        .alt(&format!("An area of {cells} cells")),
    );
    let length = |a: i32, b: i32| {
        let [x, y] = [0, 1].map(|axis| i64::from(a * FIRST[axis] + b * SECOND[axis]) / 1000);
        x * x + y * y
    };
    // In hundredths of a cell.
    let product = (length(a, b) * length(c, d) * 10_000).isqrt() / CELL;
    board.step(
        5000,
        "So they cannot both be short",
        "The product of the two lengths is never smaller than the area.",
    );
    let sign = if cells == 0 {
        "\\text{area }0"
    } else {
        "\\text{area}\\ge 1"
    };
    board.show(
        0,
        formula(
            "product",
            [620_000, 120_000],
            26_000,
            &format!("|u|\\cdot|v|={}", decimal(product, 2)),
        ),
    );
    board.show(400, formula("bound", [620_000, 185_000], 26_000, sign));
    board.show(
        800,
        words(
            "unit",
            [620_000, 240_000],
            17_000,
            Role::Muted,
            "Measured in cells",
        ),
    );
    board.step(6500, "What it stands for", "The third theorem behind the squeeze says that independent integral forms cannot all be short. It bounds the volume from below. Short and enough forms bound it from above, and the two must meet.")
        .anchor = anchor("src/New/Determinant/Twist/LongForms.lean", 324, "integral_forms_long");
    board.finish()
}
