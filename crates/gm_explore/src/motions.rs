//! Path A, the lessons about motions, and the first one of path C.

use gm_scene::{Ease, Prop, Role, Scene};

use crate::board::*;
use crate::number::{QUARTER, around, decimal, turn};
use crate::{Exploration, Parameter, Values, degrees, hundredths, parameter, tenths};

const fn entry(id: &'static str, label: &'static str, start: i32) -> Parameter {
    Parameter {
        text: tenths,
        ..parameter(id, label, [-20, 20], start)
    }
}

pub const ALL: &[Exploration] = &[
    Exploration {
        id: "matrix-motion",
        parameters: &[
            entry("a", "Right arrow, across", 10),
            entry("c", "Right arrow, up", 5),
            entry("b", "Up arrow, across", -5),
            entry("d", "Up arrow, up", 10),
        ],
        build: matrix,
    },
    Exploration {
        id: "symmetries",
        parameters: &[
            parameter("n", "Corners", [3, 8], 5),
            parameter("a", "First turn", [0, 7], 2),
            parameter("b", "Second turn", [0, 7], 4),
        ],
        build: symmetries,
    },
    Exploration {
        id: "gl2-count",
        parameters: &[Parameter {
            text: |at| PRIMES[at as usize % 3].to_string(),
            ..parameter("p", "Numbers on the clock", [0, 2], 1)
        }],
        build: gl2,
    },
    Exploration {
        id: "characters",
        parameters: &[
            parameter("n", "Hours on the clock", [3, 12], 7),
            parameter("k", "Speed", [0, 12], 2),
        ],
        build: characters,
    },
    Exploration {
        id: "complex-turn",
        parameters: &[
            Parameter {
                step: 5,
                text: degrees,
                ..parameter("angle", "Angle", [-180, 180], 60)
            },
            Parameter {
                step: 5,
                text: hundredths,
                ..parameter("length", "Length", [25, 160], 120)
            },
        ],
        build: complex,
    },
];

const PRIMES: [i32; 3] = [2, 3, 5];

fn matrix(values: &Values) -> Scene {
    let [a, b, c, d] = ["a", "b", "c", "d"].map(|name| values.get(name));
    let (centre, unit) = ([270_000, 290_000], 50_000);
    let moved = |x: i32, y: i32| {
        [
            centre[0] + (a * x + b * y) * unit / 10,
            centre[1] - (c * x + d * y) * unit / 10,
        ]
    };
    let still = |x: i32, y: i32| [centre[0] + x * unit, centre[1] - y * unit];
    let mut board = Board::new(
        "matrix-motion",
        "A matrix is a motion",
        "Two arrows say where everything goes. The determinant says how much areas grow.",
    );
    board.step(
        3000,
        "A grid and two arrows",
        "The first arrow goes one to the right, the second one up.",
    );
    for x in -2..=2 {
        for y in -2..=2 {
            board.put(
                dot(
                    format!("old{}-{}", x + 2, y + 2),
                    still(x, y),
                    2_500,
                    Role::Muted,
                )
                .pale(500),
            );
        }
    }
    let unit_square = [still(0, 0), still(1, 0), still(1, 1), still(0, 1)];
    board.show(
        0,
        polygon("square", &unit_square, Role::Accent, Role::Ink, 1_500)
            .pale(600)
            .alt("A square with area 1"),
    );
    board.step(4500, "Send the arrows somewhere else", "Every dot keeps its directions: two to the right and one up stays two first arrows and one second arrow.")
        .ask = Some("Where will the dot in the top right corner go?".into());
    for x in -2..=2 {
        for y in -2..=2 {
            let (from, to) = (still(x, y), moved(x, y));
            let id = format!("dot{}-{}", x + 2, y + 2);
            let role = if [x, y] == [2, 2] {
                Role::Rust
            } else {
                Role::Teal
            };
            board.put(dot(id.clone(), from, 5_500, role));
            board.change(&id, Prop::X, 500, 2500, [from[0], to[0]], Ease::Smooth);
            board.change(&id, Prop::Y, 500, 2500, [from[1], to[1]], Ease::Smooth);
        }
    }
    board.put(arrow("first", "dot2-2", "dot3-2", Role::Ink, 4_000).alt("The first arrow"));
    board.put(arrow("second", "dot2-2", "dot2-3", Role::Ink, 4_000).alt("The second arrow"));
    board.step(3500, "Write down where the arrows went", "The first column is the first arrow, the second column the second arrow. That is the matrix.");
    let text = |value: i32| decimal(i64::from(value), 1).replace('−', "-");
    let rows = vec![vec![text(a), text(b)], vec![text(c), text(d)]];
    let tex = gm_scene::Matrix { rows }.tex();
    board.show(
        0,
        formula("matrix", [620_000, 130_000], 40_000, &tex).alt("The matrix of the motion"),
    );
    let determinant = a * d - b * c;
    let say = match determinant {
        0 => "The square was pressed flat. Nobody can undo this: the matrix has no inverse.",
        1.. => "The yellow square became a parallelogram, and its area is the determinant.",
        _ => {
            "The determinant is negative: the plane was turned over like a page. Without the sign it is the area."
        }
    };
    board.step(4500, "The determinant", say);
    let after = [moved(0, 0), moved(1, 0), moved(1, 1), moved(0, 1)];
    board.hide(0, "square");
    board.show(
        0,
        polygon("image", &after, Role::Accent, Role::Ink, 1_500)
            .pale(600)
            .alt("Where the square went"),
    );
    let sum = format!(
        "\\det={}",
        decimal(i64::from(determinant), 2).replace('−', "-")
    );
    board.show(
        300,
        formula("determinant", [620_000, 290_000], 32_000, &sum),
    );
    board.finish()
}

fn corners(n: i32, centre: Point, radius: i32) -> Vec<Point> {
    (0..n)
        .map(|i| {
            around(
                centre,
                radius,
                QUARTER.wrapping_sub(turn(i64::from(i), i64::from(n))),
            )
        })
        .collect()
}

fn symmetries(values: &Values) -> Scene {
    let n = values.get("n");
    let (a, b) = (values.get("a") % n, values.get("b") % n);
    let (centre, radius) = ([240_000, 290_000], 170_000);
    let turned = |steps: i32| steps * 360_000 / n;
    let mut board = Board::new(
        "symmetries",
        "Motions that leave a shape in place",
        "Turning a polygon by one corner, and again, gives a small world with its own arithmetic: a group.",
    );
    board.step(
        3000,
        &format!("A polygon with {n} corners"),
        "The letters are only there so that we can see what moves.",
    );
    board.put(
        polygon(
            "outline",
            &corners(n, centre, radius),
            Role::None,
            Role::Muted,
            2_000,
        )
        .alt("Where the polygon was at the start"),
    );
    board.put(group("shape", centre));
    board.put(
        polygon(
            "polygon",
            &corners(n, [0, 0], radius),
            Role::Teal,
            Role::Ink,
            3_000,
        )
        .pale(300)
        .inside("shape")
        .alt("The polygon that turns"),
    );
    for (i, place) in (0..).zip(corners(n, [0, 0], radius)) {
        let role = if i == 0 { Role::Rust } else { Role::Ink };
        board.put(
            dot(
                format!("corner-{i}"),
                place,
                if i == 0 { 11_000 } else { 7_000 },
                role,
            )
            .inside("shape"),
        );
    }
    for (i, place) in (0..).zip(corners(n, centre, radius + 34_000)) {
        board.put(label(
            format!("name-{i}"),
            place,
            18_000,
            Role::Muted,
            &i.to_string(),
        ));
    }
    let say = |steps: i32| {
        format!("Turn by {steps} of {n} corners. The polygon covers its old place again.")
    };
    board.step(3000, &format!("First turn: {a}"), &say(a));
    board.change(
        "shape",
        Prop::Rotate,
        300,
        1800,
        [0, turned(a)],
        Ease::Smooth,
    );
    board.step(3000, &format!("Second turn: {b}"), &say(b)).ask =
        Some("At which number does the red corner end?".into());
    board.change(
        "shape",
        Prop::Rotate,
        300,
        1800,
        [turned(a), turned(a + b)],
        Ease::Smooth,
    );
    let sum = (a + b) % n;
    board.step(4000, &format!("Together: {sum}"), &format!("Two turns make one turn: {a} + {b} is {sum} on a clock with {n} hours. Turning back is always possible, and doing nothing counts too. That is what makes a group."));
    let (left, top, cell) = (560_000, 130_000, 330_000 / n);
    board.show(
        0,
        words(
            "table-name",
            [left, top - 62_000],
            20_000,
            Role::Ink,
            "All results",
        ),
    );
    for row in 0..n {
        for column in 0..n {
            let value = (row + column) % n;
            let here = (row, column) == (a, b);
            let place = [left + column * cell, top + row * cell];
            let role = if here {
                Role::Accent
            } else if value == 0 {
                Role::Teal
            } else {
                Role::Paper
            };
            board.show(
                (row + column) * 60,
                tile(format!("cell{row}-{column}"), place, [cell; 2], role),
            );
            let ink = if !here && value == 0 {
                Role::Paper
            } else {
                Role::Ink
            };
            board.show(
                (row + column) * 60,
                label(
                    format!("sum{row}-{column}"),
                    [place[0] + cell / 2, place[1] + cell / 2],
                    18_000,
                    ink,
                    &value.to_string(),
                ),
            );
        }
    }
    board.step(
        3500,
        "Each row has every motion once",
        "Green marks the pairs that undo each other.",
    );
    board.finish()
}

fn gl2(values: &Values) -> Scene {
    let p = PRIMES[values.get("p") as usize % 3];
    let side = p * p;
    let (left, top, cell) = (60_000, 60_000, 440_000 / side);
    let count = (side - 1) * (side - p);
    let mut board = Board::new(
        "gl2-count",
        "All matrices over a small clock",
        "With numbers from a small clock there are only finitely many matrices. We can look at all of them.",
    );
    board.step(4000, &format!("{} matrices", side * side), &format!("Each small square is one matrix with entries from 0 to {}. The row says which top row it has, the column which bottom row.", p - 1))
        .ask = Some("How many of them can be undone?".into());
    board.put(frame("all", [left, top], [side * cell; 2], Role::Muted, 2_000).alt("All matrices"));
    for top_row in 0..side {
        for bottom in 0..side {
            let (a, b, c, d) = (top_row / p, top_row % p, bottom / p, bottom % p);
            let id = format!("m{a}{b}{c}{d}");
            let place = [left + bottom * cell, top + top_row * cell];
            board.put(tile(id, place, [cell; 2], Role::Muted).pale(250));
            if (a * d - b * c).rem_euclid(p) != 0 {
                board.put(tile(format!("ok{a}{b}{c}{d}"), place, [cell; 2], Role::Teal).pale(0));
            }
        }
    }
    board.step(
        4500,
        "Colour those with an inverse",
        "A matrix can be undone when its determinant is not 0 on the clock.",
    );
    for top_row in 0..side {
        for bottom in 0..side {
            let (a, b, c, d) = (top_row / p, top_row % p, bottom / p, bottom % p);
            if (a * d - b * c).rem_euclid(p) != 0 {
                board.change(
                    &format!("ok{a}{b}{c}{d}"),
                    Prop::Opacity,
                    top_row * 100,
                    FADE,
                    [0, 1000],
                    Ease::Smooth,
                );
            }
        }
    }
    board.show(
        0,
        formula(
            "question",
            [560_000, 110_000],
            26_000,
            &format!("ad-bc\\not\\equiv 0\\pmod{{{p}}}"),
        ),
    );
    board.step(5500, &format!("There are {count}"), &format!("The top row can be anything except (0, 0): {} choices. The bottom row can be anything except the {p} multiples of the top row: {} choices. Together they are the group GL₂.", side - 1, side - p));
    board.show(
        0,
        formula(
            "count",
            [560_000, 200_000],
            28_000,
            &format!("({p}^2-1)({p}^2-{p})={count}"),
        ),
    );
    board.finish()
}

fn characters(values: &Values) -> Scene {
    let (n, k) = (values.get("n"), values.get("k"));
    let (centre, radius) = ([230_000, 270_000], 160_000);
    let angle = |i: i32| turn(i64::from(k) * i64::from(i), i64::from(n));
    let mut board = Board::new(
        "characters",
        "A group seen as turning",
        "A character lets every hour of a clock turn a circle. Different characters do not see each other: their sums vanish.",
    );
    board.step(4500, "Each hour turns the circle", &format!("Hour 1 turns it by {k} of {n} parts, hour 2 twice as far, and so on. Adding hours means adding turns."))
        .ask = Some("If you walk in all these directions, where do you end?".into());
    board.put(ring("circle", centre, radius, Role::Muted, 2_000).alt("The circle of all turns"));
    board.put(dot("middle", centre, 4_000, Role::Ink));
    let mut shown: std::collections::BTreeMap<u32, Vec<String>> = std::collections::BTreeMap::new();
    for i in 0..n {
        // Hours with the same turn share a place, and then a label.
        shown
            .entry(turn(i64::from(k * i % n), i64::from(n)))
            .or_default()
            .push(i.to_string());
    }
    for (at, (turned, hours)) in (0..).zip(&shown) {
        let tip = format!("tip-{at}");
        board.show(
            at * 250,
            dot(
                tip.clone(),
                around(centre, radius, *turned),
                7_000,
                Role::Teal,
            ),
        );
        board.draw(
            at * 250,
            500,
            arrow(format!("hand-{at}"), "middle", &tip, Role::Teal, 2_500),
        );
        let name = if hours.len() > 4 {
            "all".to_owned()
        } else {
            hours.join(",")
        };
        board.show(
            at * 250,
            label(
                format!("hours-{at}"),
                around(centre, radius + 34_000, *turned),
                15_000,
                Role::Ink,
                &name,
            ),
        );
    }
    let zero = k % n == 0;
    board.step(
        5000,
        "Walk in every direction once",
        if zero {
            "With speed 0 every step goes the same way. The walk gets as far as it can."
        } else {
            "The steps turn a little each time, and the walk comes back to its start."
        },
    );
    // Walked with long steps, and then made to fit.
    let mut way = vec![[0, 0]];
    for hour in 0..n {
        way.push(around(way[hour as usize], 100_000, angle(hour)));
    }
    let edges = [0, 1].map(|axis| {
        let along = way.iter().map(|place| place[axis]);
        [along.clone().min().unwrap_or(0), along.max().unwrap_or(0)]
    });
    let size = edges
        .iter()
        .map(|[low, high]| high - low)
        .max()
        .unwrap_or(1)
        .max(1);
    let fit = |place: Point| {
        [0, 1].map(|axis| {
            let middle = i64::from((edges[axis][0] + edges[axis][1]) / 2);
            [730_000, 240_000][axis]
                + ((i64::from(place[axis]) - middle) * 320_000 / i64::from(size)) as i32
        })
    };
    let way: Vec<Point> = way.into_iter().map(fit).collect();
    board.draw(
        0,
        3_500,
        line("walk", &way, Role::Rust, 4_000).alt("The walk"),
    );
    board.put(dot("begin", way[0], 8_000, Role::Ink));
    board.step(4500, if zero { "The sum is n" } else { "The sum is 0" }, "This is how characters are told apart: only the one that does nothing has a sum that is not 0. Representations and L-functions are built on this.");
    board.show(
        0,
        formula(
            "sum",
            [560_000, 470_000],
            26_000,
            &format!(
                "\\sum_{{h=0}}^{{{}}} e^{{2\\pi i\\,{k}h/{n}}}={}",
                n - 1,
                if zero { n } else { 0 }
            ),
        ),
    );
    board.finish()
}

fn complex(values: &Values) -> Scene {
    let (angle, length) = (values.get("angle"), values.get("length"));
    let (centre, unit) = ([290_000, 290_000], 110_000);
    let mut board = Board::new(
        "complex-turn",
        "Multiplying is turning",
        "A complex number is an arrow. Multiplying by it turns the plane and stretches it.",
    );
    board.step(
        3000,
        "Numbers in a plane",
        "The real numbers lie on the line across. The number i is one step up.",
    );
    board.put(line(
        "real",
        &[[30_000, centre[1]], [550_000, centre[1]]],
        Role::Muted,
        1_500,
    ));
    board.put(line(
        "imaginary",
        &[[centre[0], 40_000], [centre[0], 540_000]],
        Role::Muted,
        1_500,
    ));
    board.put(ring("unit", centre, unit, Role::Muted, 1_500).alt("The circle with radius 1"));
    board.put(words(
        "one",
        [centre[0] + unit + 8_000, centre[1] + 6_000],
        18_000,
        Role::Muted,
        "1",
    ));
    board.put(words(
        "i",
        [centre[0] + 8_000, centre[1] - unit - 28_000],
        18_000,
        Role::Muted,
        "i",
    ));
    let shape = [
        [0, 0],
        [110_000, 0],
        [110_000, -40_000],
        [40_000, -40_000],
        [40_000, -110_000],
        [0, -110_000],
    ];
    board.put(
        polygon(
            "old",
            &shape.map(|[x, y]| [centre[0] + x, centre[1] + y]),
            Role::None,
            Role::Muted,
            2_000,
        )
        .alt("The shape before"),
    );
    board
        .step(
            3000,
            "One number, two facts",
            &format!(
                "This one has length {} and angle {angle}°.",
                hundredths(length)
            ),
        )
        .ask = Some("What will happen to the shape when it is multiplied by this number?".into());
    let tip = around(centre, unit * length / 100, turn(i64::from(angle), 360));
    board.put(dot("origin", centre, 4_000, Role::Ink));
    board.show(0, dot("z", tip, 9_000, Role::Rust).alt("The number z"));
    board.draw(0, 700, arrow("to-z", "origin", "z", Role::Rust, 4_000));
    board.step(
        4000,
        "Multiply everything by it",
        "Lengths are multiplied and angles are added. So 1 goes to z, and the whole shape follows.",
    );
    board.put(group("moving", centre));
    board.show(
        0,
        polygon("new", &shape, Role::Teal, Role::Ink, 2_000)
            .pale(500)
            .inside("moving")
            .alt("The shape, turned and stretched"),
    );
    board.change(
        "moving",
        Prop::Rotate,
        500,
        2200,
        [0, -angle * 1000],
        Ease::Smooth,
    );
    board.change(
        "moving",
        Prop::Scale,
        500,
        2200,
        [1000, length * 10],
        Ease::Smooth,
    );
    board.show(
        0,
        formula("polar", [610_000, 130_000], 30_000, "z=r\\,e^{i\\varphi}"),
    );
    board.show(
        600,
        formula("rule", [610_000, 200_000], 26_000, "|zw|=|z|\\,|w|"),
    );
    board.step(
        4500,
        "Why i · i = −1",
        "i is a quarter turn. Two quarter turns are a half turn, and a half turn takes 1 to −1.",
    );
    board.show(0, formula("square", [610_000, 280_000], 30_000, "i^2=-1"));
    board.finish()
}
