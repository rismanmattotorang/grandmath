//! Path B: from graphs to the colours of the plane.

use gm_scene::{Anchor, Role, Scene};

use crate::board::*;
use crate::number::{QUARTER, around, decimal, turn};
use crate::{Exploration, Parameter, Values, hundredths, parameter, tenths};

pub const MATH: (&str, &str) = (
    "https://github.com/openai/math",
    "a2bbc6fd79ca59f967fa6599169d1e688ca75185",
);

pub const ALL: &[Exploration] = &[
    Exploration {
        id: "handshakes",
        parameters: &[parameter("n", "People", [2, 10], 6)],
        build: handshakes,
    },
    Exploration {
        id: "graph-colouring",
        parameters: &[
            parameter("n", "Places in the ring", [3, 12], 7),
            parameter("k", "Colours", [2, 3], 2),
        ],
        build: colouring,
    },
    Exploration {
        id: "unit-rhombus",
        parameters: &[Parameter {
            text: |angle| format!("{angle}°"),
            ..parameter("angle", "Turn", [0, 90], 25)
        }],
        build: rhombus,
    },
    Exploration {
        id: "moser-spindle",
        parameters: &[Parameter {
            text: |angle| format!("{}°", tenths(angle)),
            ..parameter("angle", "Angle between the two", [0, 600], 336)
        }],
        build: spindle,
    },
    Exploration {
        id: "seven-colours",
        parameters: &[Parameter {
            text: hundredths,
            ..parameter("width", "Width of a tile", [60, 110], 90)
        }],
        build: hexagons,
    },
];

const INKS: [Role; 3] = [Role::Teal, Role::Accent, Role::Rust];

fn on_circle(n: i32, centre: Point, radius: i32) -> Vec<Point> {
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

fn handshakes(values: &Values) -> Scene {
    let n = values.get("n");
    let places = on_circle(n, [270_000, 280_000], 200_000);
    let count = n * (n - 1) / 2;
    let mut board = Board::new(
        "handshakes",
        "Dots and lines: a graph",
        "Everybody at a party shakes hands with everybody else. The picture of this is a graph.",
    );
    board
        .step(
            3000,
            &format!("{n} people"),
            "Each person is a dot. We do not care where they stand.",
        )
        .ask = Some("How many handshakes will there be?".into());
    for (i, place) in (0..).zip(&places) {
        board.show(i * 80, dot(format!("v{i}"), *place, 14_000, Role::Teal));
    }
    board.step(
        5000,
        "A line for each handshake",
        "The first shakes every other hand. The second has one hand fewer to shake, and so on.",
    );
    let mut at = 0;
    for i in 0..n {
        for j in i + 1..n {
            board.draw(
                at * 4000 / count,
                400,
                arrowless(
                    format!("e{i}-{j}"),
                    places[i as usize],
                    places[j as usize],
                    INKS[i as usize % 3],
                ),
            );
            at += 1;
        }
    }
    board.step(4500, &format!("{count} handshakes"), &format!("Every one of the {n} shakes {} hands. That counts each handshake twice, once from each side.", n - 1));
    board.show(
        0,
        formula(
            "count",
            [580_000, 200_000],
            32_000,
            &format!("\\frac{{{n}\\cdot {}}}{{2}}={count}", n - 1),
        ),
    );
    board.finish()
}

fn arrowless(id: String, from: Point, to: Point, role: Role) -> gm_scene::Node {
    line(id, &[from, to], role, 2_500)
}

fn colouring(values: &Values) -> Scene {
    let (n, k) = (values.get("n"), values.get("k"));
    let places = on_circle(n, [270_000, 280_000], 190_000);
    let clash = k == 2 && n % 2 == 1;
    let mut board = Board::new(
        "graph-colouring",
        "Neighbours need different colours",
        "Colour the dots of a ring so that no line joins two dots of one colour.",
    );
    board
        .step(
            3000,
            &format!("A ring with {n} places"),
            &format!("You have {k} colours."),
        )
        .ask = Some("Will it work?".into());
    for i in 0..n {
        let next = ((i + 1) % n) as usize;
        board.draw(
            i * 60,
            400,
            line(
                format!("edge-{i}"),
                &[places[i as usize], places[next]],
                Role::Muted,
                3_000,
            ),
        );
    }
    for (i, place) in (0..).zip(&places) {
        board.put(empty(format!("empty-{i}"), *place));
    }
    board.step(
        4500,
        "Go around the ring",
        "Take the first colour that the neighbour before does not have.",
    );
    for (i, place) in (0..n).zip(&places) {
        let last = i == n - 1;
        let colour = if last && n % 2 == 1 && k == 3 {
            2
        } else {
            i % 2
        };
        board.show(
            i * 4000 / n,
            dot(format!("dot-{i}"), *place, 20_000, INKS[colour as usize])
                .alt(&format!("Dot {i} in colour {}", colour + 1)),
        );
    }
    let (title, say) = if clash {
        (
            "The last one clashes",
            "With two colours they must alternate. In a ring with an odd number of places the last dot meets the first in the same colour. A third colour helps.",
        )
    } else if n % 2 == 1 {
        (
            "Three colours are enough",
            "The last dot takes the third colour. With two colours an odd ring is impossible, because they must alternate.",
        )
    } else {
        (
            "It works",
            "An even ring needs only two colours, because they alternate.",
        )
    };
    board.step(5000, title, say);
    if clash {
        let last = places[n as usize - 1];
        board.draw(
            0,
            500,
            line("clash", &[last, places[0]], Role::Rust, 9_000)
                .alt("A line between two dots of one colour"),
        );
    }
    board.show(
        0,
        formula(
            "number",
            [580_000, 220_000],
            32_000,
            &format!("\\chi(C_{{{n}}})={}", 2 + n % 2),
        ),
    );
    board.show(
        300,
        words(
            "meaning",
            [580_000, 290_000],
            18_000,
            Role::Muted,
            "The smallest number of colours",
        ),
    );
    board.finish()
}

/// A place that has no colour yet.
fn empty(id: String, place: Point) -> gm_scene::Node {
    gm_scene::Node {
        stroke: Some(Role::Muted),
        stroke_width: Some(3_000),
        ..dot(id, place, 20_000, Role::Paper)
    }
}

const UNIT: i32 = 190_000;

/// Two triangles side by side: the corner, the two in the middle and the tip, at `angle`.
fn two_triangles(corner: Point, angle: u32) -> [Point; 4] {
    let twelfth = turn(1, 12);
    let left = around(corner, UNIT, angle.wrapping_add(twelfth));
    let right = around(corner, UNIT, angle.wrapping_sub(twelfth));
    let tip = [
        left[0] + right[0] - corner[0],
        left[1] + right[1] - corner[1],
    ];
    [corner, left, right, tip]
}

const SIDES: [[usize; 2]; 5] = [[0, 1], [0, 2], [1, 2], [1, 3], [2, 3]];

fn rhombus(values: &Values) -> Scene {
    let angle = values.get("angle");
    let places = two_triangles([150_000, 400_000], turn(i64::from(angle), 360));
    let mut board = Board::new(
        "unit-rhombus",
        "Lines of length one",
        "Draw a line only between points at distance exactly 1. Two triangles then force their tips to share a colour.",
    );
    board.step(
        3000,
        "A triangle with sides 1",
        "All three corners touch each other, so they need three different colours.",
    );
    for (at, [from, to]) in SIDES.iter().enumerate() {
        let after = if at < 3 { 0 } else { 3000 };
        board.draw(
            after,
            700,
            line(
                format!("side-{at}"),
                &[places[*from], places[*to]],
                Role::Ink,
                3_500,
            ),
        );
    }
    for (name, at, role) in [
        ("a", 0, Role::Teal),
        ("b", 1, Role::Accent),
        ("c", 2, Role::Rust),
    ] {
        board.show(600, dot(name, places[at], 18_000, role));
    }
    board
        .step(
            3500,
            "A second triangle on its side",
            "It shares two corners with the first.",
        )
        .ask = Some("With three colours, which colour must the new tip have?".into());
    board.show(700, empty("tip-empty".into(), places[3]));
    board.step(4500, "The tips match", "The tip touches yellow and red, so only green is left. Turn the picture as you like: both tips always have the same colour.");
    board.show(
        0,
        dot("tip", places[3], 18_000, Role::Teal).alt("The tip has the colour of the first corner"),
    );
    board.draw(
        300,
        900,
        line("distance", &[places[0], places[3]], Role::Teal, 2_000),
    );
    board.show(
        600,
        formula("length", [640_000, 250_000], 30_000, "|AD|=\\sqrt{3}"),
    );
    board.finish()
}

fn spindle(values: &Values) -> Scene {
    let angle = values.get("angle");
    // At 2 asin(1 / (2 sqrt 3)) = 33.557 degrees the tips are one apart.
    let fits = (angle - 336).abs() <= 1;
    let between = if fits { 33_557 } else { angle * 100 };
    let corner = [330_000, 60_000];
    let down = turn(3, 4);
    let half = turn(i64::from(between) / 2, 360_000);
    let first = two_triangles(corner, down.wrapping_sub(half));
    let second = two_triangles(corner, down.wrapping_add(half));
    let apart = {
        let [dx, dy] = [0, 1].map(|axis| i64::from(second[3][axis] - first[3][axis]));
        if fits {
            1000
        } else {
            (dx * dx + dy * dy).isqrt() * 1000 / i64::from(UNIT)
        }
    };
    let mut board = Board::new(
        "moser-spindle",
        "Seven points that need four colours",
        "Leo and William Moser found seven points in 1961 that three colours cannot manage.",
    );
    board
        .step(
            3500,
            "Two pairs of triangles",
            "They hang from one point. All lines have length 1.",
        )
        .ask = Some("Can you turn them so that the two lower tips are 1 apart?".into());
    for (name, places) in [("l", &first), ("r", &second)] {
        for (at, [from, to]) in SIDES.iter().enumerate() {
            board.draw(
                0,
                900,
                line(
                    format!("{name}-side-{at}"),
                    &[places[*from], places[*to]],
                    Role::Muted,
                    3_000,
                ),
            );
        }
    }
    for (name, at, place) in [
        ("l", 1, first[1]),
        ("l", 2, first[2]),
        ("r", 1, second[1]),
        ("r", 2, second[2]),
    ] {
        board.put(dot(format!("{name}{at}"), place, 15_000, Role::Ink));
    }
    board.step(4000, "With three colours the tips must match", "Each tip has the colour of the top, as in the last lesson. So both tips have the same colour.");
    for (name, place) in [("top", corner), ("tip-l", first[3]), ("tip-r", second[3])] {
        board.show(
            0,
            dot(name, place, 17_000, Role::Teal).alt("A point in the first colour"),
        );
    }
    let (title, say) = if fits {
        ("Now the tips are 1 apart", "So they need different colours, and they must have the same one. Three colours fail. The plane needs at least four.".to_owned())
    } else {
        (
            "The distance between the tips",
            format!(
                "It is {} now. Move the slider until it is exactly 1.",
                decimal(apart, 3)
            ),
        )
    };
    board.step(5000, title, &say);
    board.draw(
        0,
        700,
        line(
            "between",
            &[first[3], second[3]],
            if fits { Role::Rust } else { Role::Accent },
            6_000,
        )
        .alt("The line between the two tips"),
    );
    board.show(
        300,
        formula(
            "apart",
            [640_000, 200_000],
            34_000,
            &format!(
                "|TT'|={}",
                if fits { "1".into() } else { decimal(apart, 3) }
            ),
        ),
    );
    if fits {
        board.show(
            700,
            formula(
                "bound",
                [640_000, 280_000],
                34_000,
                "\\chi(\\mathbb{R}^2)\\ge 4",
            ),
        );
    }
    board.finish()
}

/// Seven looks made from three colours: full, pale, and one of them empty.
fn look(colour: i32) -> (Role, i32) {
    match colour {
        0 => (Role::Teal, 1000),
        1 => (Role::Accent, 1000),
        2 => (Role::Rust, 1000),
        3 => (Role::Teal, 400),
        4 => (Role::Accent, 400),
        5 => (Role::Rust, 400),
        _ => (Role::Muted, 450),
    }
}

fn hexagons(values: &Values) -> Scene {
    let width = values.get("width");
    let one = 120_000;
    // `width` is from corner to corner, in hundredths.
    let radius = one * width / 200;
    let centre = [290_000, 280_000];
    let mut board = Board::new(
        "seven-colours",
        "Seven colours are enough",
        "Cover the plane with six-sided tiles in seven colours, so that no two points at distance 1 share a colour.",
    );
    board.claimed(MATH, "Erdos508.HadwigerNelsonProblem");
    board.step(4500, "Tiles in seven colours", "Around every tile are six tiles in the six other colours. The same pattern goes on forever.")
        .ask = Some("How wide may a tile be, if two points of one tile must not be 1 apart?".into());
    for q in -6..=6_i32 {
        for r in -6..=6_i32 {
            // Pointed tiles: columns are sqrt 3 apart, rows one and a half.
            let x = (i64::from(radius) * 1732 * i64::from(2 * q + r) / 2000) as i32;
            let y = radius * 3 * r / 2;
            if x.abs() > 250_000 || y.abs() > 235_000 {
                continue;
            }
            let colour = (q + 3 * r).rem_euclid(7);
            let place = [centre[0] + x, centre[1] + y];
            let corners: Vec<Point> = (0..6)
                .map(|side| around(place, radius, turn(2 * side + 1, 12)))
                .collect();
            let (role, opacity) = look(colour);
            let after = (x.abs() + y.abs()) / 250;
            board.show(
                after,
                polygon(
                    format!("tile{}-{}", q + 6, r + 6),
                    &corners,
                    role,
                    Role::Paper,
                    2_000,
                )
                .pale(opacity),
            );
        }
    }
    // Same colours are sqrt 7 / 2 widths apart.
    let gap = width * 1_322_876 / 1_000_000;
    let (small, apart) = (width < 100, gap > 100);
    let say = match (small, apart) {
        (true, true) => {
            "The circle shows all points at distance 1 from the middle. It leaves the middle tile and does not reach the next one of its colour."
        }
        (false, _) => "The tile is too wide: two of its own points are 1 apart.",
        (_, false) => {
            "The tiles are too small: the next tile of the same colour is 1 away or nearer."
        }
    };
    board.step(
        5000,
        if small && apart {
            "No clash"
        } else {
            "A clash"
        },
        say,
    );
    board.draw(
        0,
        1500,
        ring("one", centre, one, Role::Ink, 4_000).alt("The circle with radius 1"),
    );
    board.show(0, dot("middle", centre, 6_000, Role::Ink));
    board.show(
        300,
        words(
            "inside",
            [590_000, 120_000],
            19_000,
            if small { Role::Teal } else { Role::Rust },
            &format!("Widest distance in a tile: {}", hundredths(width)),
        ),
    );
    board.show(
        600,
        words(
            "outside",
            [590_000, 165_000],
            19_000,
            if apart { Role::Teal } else { Role::Rust },
            &format!("Next tile of the same colour: {}", hundredths(gap)),
        ),
    );
    board.step(4000, "Between four and seven", "So the plane needs at least four colours and at most seven. In 2018 Aubrey de Grey showed that four are not enough.");
    board.show(
        0,
        formula(
            "bounds",
            [590_000, 230_000],
            30_000,
            "5\\le\\chi(\\mathbb{R}^2)\\le 7",
        ),
    );
    board.step(6000, "What the repository claims", "openai/math claims that the answer is exactly seven. GrandMath has not checked this. Open the source to see the exact statement in Lean.")
        .anchor = Some(Anchor { path: "lean/OAI/Geometry/PlaneColoring/Erdos508.lean".into(), line: None, declaration: Some("Erdos508.HadwigerNelsonProblem".into()) });
    board.show(
        0,
        formula(
            "claim",
            [590_000, 320_000],
            30_000,
            "\\chi(\\mathbb{R}^2)=7",
        ),
    );
    board.show(
        300,
        words(
            "whose",
            [590_000, 372_000],
            18_000,
            Role::Muted,
            "Claimed by the repository",
        ),
    );
    board.finish()
}
