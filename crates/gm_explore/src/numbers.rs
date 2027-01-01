//! Path A, the lessons about numbers.

use gm_scene::{Ease, Prop, Role, Scene};

use crate::board::*;
use crate::number::{Fixed, ONE, around, gcd, over, primes, times, turn, written};
use crate::{Exploration, Parameter, Values, parameter};

/// The repository of path A's last lesson, and the commit that was read.
pub const GLN: (&str, &str) = (
    "https://github.com/constantterm/gln",
    "9924a353b78b2920c20fdf585ae0e302d6206451",
);

pub const ALL: &[Exploration] = &[
    Exploration {
        id: "euclid-squares",
        parameters: &[
            parameter("a", "Width", [2, 60], 48),
            parameter("b", "Height", [1, 30], 18),
        ],
        build: euclid,
    },
    Exploration {
        id: "clock-arithmetic",
        parameters: &[
            parameter("n", "Hours on the clock", [3, 24], 12),
            parameter("k", "Multiply by", [1, 23], 5),
        ],
        build: clock,
    },
    Exploration {
        id: "p-adic-tree",
        parameters: &[
            Parameter {
                text: |at| if at == 0 { "2".into() } else { "3".into() },
                ..parameter("p", "Prime", [0, 1], 0)
            },
            parameter("x", "First number", [0, 15], 3),
            parameter("y", "Second number", [0, 15], 11),
        ],
        build: tree,
    },
    Exploration {
        id: "l-function",
        parameters: &[parameter("terms", "Terms", [1, 60], 12)],
        build: l_function,
    },
    Exploration {
        id: "two-squares",
        parameters: &[parameter("n", "Number", [1, 50], 25)],
        build: two_squares,
    },
    Exploration {
        id: "reciprocity",
        parameters: &[Parameter {
            text: |at| odd_prime(at).to_string(),
            ..parameter("p", "Prime", [0, 19], 5)
        }],
        build: reciprocity,
    },
];

fn euclid(values: &Values) -> Scene {
    let (a, b) = (values.get("a"), values.get("b"));
    let (left, top, width, height) = (40_000, 50_000, 920_000, 380_000);
    let unit = (width / a).min(height / b);
    let mut board = Board::new(
        "euclid-squares",
        "Euclid's algorithm with your numbers",
        "Cut the largest squares from a rectangle, again and again. The last square is the greatest common divisor.",
    );
    board.step(2500, "Start with a rectangle", &format!("It is {a} wide and {b} high. We want the largest square tile that covers it exactly."))
        .ask = Some("How large will the last square be?".into());
    board.draw(
        0,
        900,
        frame("frame", [left, top], [a * unit, b * unit], Role::Ink, 3_000)
            .alt(&format!("A rectangle {a} wide and {b} high")),
    );
    board.step(5000, "Cut the largest squares", "Each time, as many squares as fit are cut off. What is left over is a smaller rectangle with the same common divisors.");
    let roles = [Role::Teal, Role::Accent, Role::Rust];
    let (mut x, mut y, mut w, mut h) = (0, 0, a, b);
    let (mut rest, mut round, mut made) = (vec![format!("({a},{b})")], 0, 0);
    while w > 0 && h > 0 {
        let side = w.min(h);
        let count = w.max(h) / side;
        for _ in 0..count {
            let after = (round * 800 + made * 20).min(4400);
            let square = tile(
                format!("square-{made}"),
                [left + x * unit, top + y * unit],
                [side * unit; 2],
                roles[round as usize % 3],
            );
            board.show(after, square.alt(&format!("A square with side {side}")));
            made += 1;
            if w >= h {
                x += side;
                w -= side
            } else {
                y += side;
                h -= side
            }
        }
        round += 1;
        if w > 0 && h > 0 {
            rest.push(format!("({},{})", w.max(h), w.min(h)));
        }
    }
    let divisor = gcd(a, b);
    board.step(
        3500,
        &format!("The last squares have side {divisor}"),
        "They cover every earlier square too, because each was cut with the same measure.",
    );
    board.show(
        0,
        formula(
            "pairs",
            [left, 455_000],
            if rest.len() > 5 { 18_000 } else { 24_000 },
            &format!("\\gcd{}={divisor}", rest.join("=\\gcd")),
        ),
    );
    board.step(
        3000,
        "Why it ends",
        "Every round makes the smaller number smaller, and a whole number cannot shrink forever.",
    );
    board.finish()
}

fn clock(values: &Values) -> Scene {
    let (n, k) = (values.get("n"), values.get("k"));
    let (centre, radius) = ([270_000, 285_000], 190_000);
    let place = |i: i32| {
        around(
            centre,
            radius,
            turn(i64::from(n) - 4 * i64::from(i), 4 * i64::from(n)),
        )
    };
    let outside = |i: i32| {
        around(
            centre,
            radius + 32_000,
            turn(i64::from(n) - 4 * i64::from(i), 4 * i64::from(n)),
        )
    };
    let common = gcd(n, k);
    let hit = |i: i32| i % common == 0;
    let mut board = Board::new(
        "clock-arithmetic",
        "Arithmetic on a clock",
        "On a clock with n hours, numbers that differ by n are the same. Multiplying moves every hour to another one, and sometimes two to the same.",
    );
    board.step(
        3000,
        &format!("A clock with {n} hours"),
        &format!(
            "After {} comes 0 again. This is counting modulo {n}.",
            n - 1
        ),
    );
    board.draw(
        0,
        900,
        ring("clock", centre, radius, Role::Muted, 2_500).alt(&format!("A circle with {n} marks")),
    );
    for i in 0..n {
        board.show(
            i * 40,
            label(
                format!("hour-{i}"),
                outside(i),
                18_000,
                Role::Ink,
                &i.to_string(),
            ),
        );
        board.show(i * 40, dot(format!("dot-{i}"), place(i), 5_000, Role::Ink));
    }
    board
        .step(
            4500,
            &format!("Multiply by {k}"),
            &format!("An arrow goes from each hour to {k} times that hour."),
        )
        .ask = Some("Which hours will no arrow reach?".into());
    for i in 0..n {
        let to = (k * i) % n;
        if to == i {
            board.show(
                i * 100,
                ring(format!("stay-{i}"), place(i), 11_000, Role::Teal, 2_500),
            );
        } else {
            board.draw(
                i * 100,
                500,
                arrow(
                    format!("arrow-{i}"),
                    &format!("dot-{i}"),
                    &format!("dot-{to}"),
                    Role::Teal,
                    2_000,
                ),
            );
        }
    }
    let (title, say) = if common == 1 {
        (
            "Every hour is reached once".to_owned(),
            format!("{k} and {n} share no divisor except 1. So multiplying by {k} can be undone."),
        )
    } else {
        (
            format!("Only every {common}{} hour is reached", ordinal(common)),
            format!(
                "{k} and {n} are both multiples of {common}, so every product is one too. Multiplying by {k} cannot be undone."
            ),
        )
    };
    board.step(4000, &title, &say);
    for i in (0..n).filter(|i| !hit(*i)) {
        board.show(
            0,
            ring(format!("missed-{i}"), place(i), 13_000, Role::Rust, 3_500)
                .alt(&format!("Hour {i} is not reached")),
        );
    }
    board.show(
        0,
        formula(
            "gcd",
            [560_000, 150_000],
            34_000,
            &format!("\\gcd({k},{n})={common}"),
        ),
    );
    let second = match (0..n).find(|i| (k * i) % n == 1 % n) {
        Some(inverse) => format!("{k}\\cdot {inverse}\\equiv 1\\pmod{{{n}}}"),
        None => format!("{k}\\cdot x\\not\\equiv 1\\pmod{{{n}}}"),
    };
    board.show(400, formula("inverse", [560_000, 230_000], 30_000, &second));
    board.finish()
}

fn ordinal(n: i32) -> &'static str {
    match n {
        2 => "nd",
        3 => "rd",
        _ => "th",
    }
}

fn tree(values: &Values) -> Scene {
    let (p, depth) = if values.get("p") == 0 { (2, 4) } else { (3, 3) };
    let (x, y) = (values.get("x"), values.get("y"));
    let (left, width, top, level) = (60_000, 880_000, 60_000, 400_000 / depth);
    // A number goes to the branch of its last digit, then of the digit before, and so on.
    let slot = |n: i32, deep: i32| {
        (0..deep)
            .fold((0, n), |(slot, rest), _| (slot * p + rest % p, rest / p))
            .0
    };
    let place = |slot: i32, deep: i32| {
        let count = p.pow(deep.unsigned_abs());
        [
            left + width * (2 * slot + 1) / (2 * count),
            top + level * deep,
        ]
    };
    let mut board = Board::new(
        "p-adic-tree",
        "Near means: the same last digits",
        "In the p-adic world two numbers are close when their difference is divisible by a high power of p.",
    );
    board.step(3500, &format!("Sort numbers by their last digit in base {p}"), &format!("The first branches are the remainders after division by {p}. The next ones look at the digit before."));
    for deep in 1..=depth {
        for at in 0..p.pow(deep.unsigned_abs()) {
            let id = format!("branch-{deep}-{at}");
            board.draw(
                (deep - 1) * 500,
                500,
                line(
                    id,
                    &[place(at / p, deep - 1), place(at, deep)],
                    Role::Muted,
                    1_500,
                ),
            );
        }
    }
    for n in 0..p.pow(depth.unsigned_abs()) {
        let [cx, cy] = place(slot(n, depth), depth);
        board.show(
            depth * 500,
            label(
                format!("leaf-{n}"),
                [cx, cy + 22_000],
                18_000,
                Role::Ink,
                &n.to_string(),
            ),
        );
    }
    board
        .step(
            3500,
            &format!("Follow {x} and {y}"),
            "Each number has one way down the tree.",
        )
        .ask = Some("How far do the two ways run together?".into());
    for (name, n, role, shift) in [
        ("first", x, Role::Teal, -2_500),
        ("second", y, Role::Rust, 2_500),
    ] {
        let way: Vec<Point> = (0..=depth)
            .map(|deep| place(slot(n, deep), deep))
            .map(|[x, y]| [x + shift, y])
            .collect();
        board.draw(
            0,
            2_000,
            line(name, &way, role, 5_000).alt(&format!("The way to {n}")),
        );
    }
    let together = (0..=depth)
        .rev()
        .find(|deep| slot(x, *deep) == slot(y, *deep))
        .unwrap_or(0);
    let difference = (x - y).abs();
    let say = if difference == 0 {
        "A number has distance 0 from itself.".to_owned()
    } else {
        format!(
            "The difference {difference} is divisible by {p} exactly {} times. Every step together makes the distance {p} times smaller.",
            valuation(difference, p)
        )
    };
    board.step(4000, "The distance", &say);
    let size = if difference == 0 {
        "0".into()
    } else {
        format!(
            "{p}^{{-{}}}=\\frac{{1}}{{{}}}",
            valuation(difference, p),
            p.pow(valuation(difference, p))
        )
    };
    board.show(
        0,
        ring(
            "parting",
            place(slot(x, together), together),
            14_000,
            Role::Accent,
            4_000,
        )
        .alt("The place where the two ways part"),
    );
    board.show(
        0,
        formula(
            "distance",
            [60_000, 506_000],
            22_000,
            &format!("|{x}-{y}|_{p}={size}"),
        ),
    );
    board.finish()
}

fn valuation(mut n: i32, p: i32) -> u32 {
    let mut times = 0;
    while n != 0 && n % p == 0 {
        n /= p;
        times += 1;
    }
    times
}

/// The character modulo 4: 1, 0, -1, 0 and again.
fn chi(n: i64) -> i64 {
    [0, 1, 0, -1][n.rem_euclid(4) as usize]
}

fn l_function(values: &Values) -> Scene {
    let terms = i64::from(values.get("terms"));
    const QUARTER_PI: Fixed = 843_314_857;
    let (left, width, zero, unit) = (80_000, 860_000, 400_000, 290_000);
    let x = |n: i64| left + (i64::from(width) * n / (terms + 1)) as i32;
    let y = |value: Fixed| zero - crate::number::milli(value, unit);
    let mut sum = 0;
    let sums: Vec<Fixed> = (1..=terms)
        .map(|n| {
            sum += over(chi(n), n);
            sum
        })
        .collect();
    let mut board = Board::new(
        "l-function",
        "An endless sum that knows the primes",
        "Add the odd fractions with alternating signs. The result is a quarter of pi, and a product over primes gives it too.",
    );
    board.step(4000, "Signs that repeat", "A character modulo 4 gives 1 to the numbers 1, 5, 9 and −1 to 3, 7, 11. Even numbers get 0.")
        .ask = Some("Will the sum grow forever, or settle down?".into());
    board.show(
        0,
        formula(
            "sum",
            [80_000, 24_000],
            24_000,
            "L(1,\\chi)=1-\\frac{1}{3}+\\frac{1}{5}-\\frac{1}{7}+\\cdots",
        ),
    );
    board.put(line(
        "axis",
        &[[left, zero], [left + width, zero]],
        Role::Muted,
        1_500,
    ));
    board.put(words(
        "axis-name",
        [left + width - 90_000, zero + 14_000],
        16_000,
        Role::Muted,
        "terms",
    ));
    board.step(
        4500,
        &format!("The first {terms} terms"),
        &format!(
            "The sum jumps up and down by less each time. Now it is {}.",
            written(sum, 4)
        ),
    );
    for (n, value) in (1..).zip(&sums) {
        let after = (n * 4000 / terms.max(1)) as i32 * 9 / 10;
        board.show(
            after,
            dot(
                format!("sum-{n}"),
                [x(n), y(*value)],
                4_500,
                if chi(n) == 0 { Role::Muted } else { Role::Teal },
            ),
        );
    }
    board.step(
        3500,
        "It settles at a quarter of pi",
        "Leibniz knew this sum in 1674.",
    );
    board.draw(
        0,
        900,
        line(
            "limit",
            &[[left, y(QUARTER_PI)], [left + width, y(QUARTER_PI)]],
            Role::Accent,
            3_000,
        )
        .alt("The height of a quarter of pi, 0.7854"),
    );
    board.show(
        300,
        formula(
            "limit-name",
            [left + width - 60_000, y(QUARTER_PI) - 62_000],
            22_000,
            "\\frac{\\pi}{4}",
        ),
    );
    let used: Vec<i64> = primes(terms.unsigned_abs() as usize)
        .into_iter()
        .map(|p| p as i64)
        .collect();
    let product = used
        .iter()
        .fold(ONE, |product, p| times(product, over(*p, p - chi(*p))));
    board.step(
        4500,
        "The same number from primes alone",
        &format!(
            "Each prime gives one factor. The {} primes up to {terms} give {}.",
            used.len(),
            written(product, 4)
        ),
    );
    board.show(
        0,
        formula(
            "product",
            [80_000, 440_000],
            24_000,
            "L(1,\\chi)=\\prod_{p}\\frac{1}{1-\\chi(p)/p}",
        ),
    );
    board.show(
        300,
        line(
            "product-line",
            &[[left, y(product)], [left + width, y(product)]],
            Role::Rust,
            2_000,
        )
        .alt("The height of the product so far"),
    );
    board.finish()
}

fn two_squares(values: &Values) -> Scene {
    let n = values.get("n");
    let (centre, unit) = ([280_000, 280_000], 33_000);
    let mut board = Board::new(
        "two-squares",
        "Counting points on a circle",
        "How often is n a sum of two squares? A theta function keeps the answers in its coefficients, and it is a modular form.",
    );
    board.step(
        3000,
        "Whole points of the plane",
        "Each dot has two whole coordinates.",
    );
    for x in -7..=7_i32 {
        for y in -7..=7_i32 {
            let place = [centre[0] + x * unit, centre[1] + y * unit];
            if x * x + y * y <= 52 {
                board.show(
                    (x.abs() + y.abs()) * 50,
                    dot(format!("p{}-{}", x + 7, y + 7), place, 3_000, Role::Muted),
                );
            }
        }
    }
    let radius = ((i64::from(n) * i64::from(unit) * i64::from(unit)).isqrt()) as i32;
    board
        .step(
            3500,
            &format!("The circle with radius √{n}"),
            &format!("A dot lies on it when the squares of its coordinates add up to {n}."),
        )
        .ask = Some("How many dots lie on the circle?".into());
    board.draw(
        0,
        1500,
        ring("circle", centre, radius, Role::Teal, 2_500)
            .alt(&format!("A circle with radius the square root of {n}")),
    );
    let found: Vec<[i32; 2]> = (-7..=7)
        .flat_map(|x| (-7..=7).map(move |y| [x, y]))
        .filter(|[x, y]| x * x + y * y == n)
        .collect();
    let count = found.len();
    board.step(
        3500,
        &format!("{count} ways"),
        &match found.last() {
            Some([x, y]) => format!(
                "For example {n} = {}² + {}². Signs and order count as different ways.",
                x.abs(),
                y.abs()
            ),
            None => format!("{n} is not a sum of two squares."),
        },
    );
    for [x, y] in &found {
        board.show(
            0,
            dot(
                format!("on{}-{}", x + 7, y + 7),
                [centre[0] + x * unit, centre[1] + y * unit],
                9_000,
                Role::Rust,
            ),
        );
    }
    let divisors: Vec<i32> = (1..=n).filter(|d| n % d == 0).collect();
    let (one, three) = (
        divisors.iter().filter(|d| *d % 4 == 1).count(),
        divisors.iter().filter(|d| *d % 4 == 3).count(),
    );
    board.step(5000, "The divisors already know", &format!("{n} has {one} divisors of the form 4k+1 and {three} of the form 4k+3. Four times the difference is {count}. Such rules come from modular forms."));
    board.show(
        0,
        formula(
            "rule",
            [580_000, 130_000],
            26_000,
            &format!("r_2({n})=4\\,({one}-{three})={count}"),
        ),
    );
    board.show(
        500,
        formula(
            "theta",
            [580_000, 220_000],
            24_000,
            "\\theta(q)^2=\\sum_{n\\ge 0} r_2(n)\\,q^n",
        ),
    );
    board.show(
        900,
        words(
            "first",
            [580_000, 330_000],
            18_000,
            Role::Muted,
            "1 + 4q + 4q² + 4q⁴ + 8q⁵ + …",
        ),
    );
    board.finish()
}

/// The odd primes from 3 to 73, by their place.
fn odd_prime(at: i32) -> i32 {
    primes(73)
        .get(usize::try_from(at + 1).unwrap_or(1))
        .map_or(3, |p| *p as i32)
}

fn reciprocity(values: &Values) -> Scene {
    let chosen = values.get("p");
    let p = odd_prime(chosen);
    let roots: Vec<i32> = (0..p).filter(|x| (x * x + 1) % p == 0).collect();
    let mut board = Board::new(
        "reciprocity",
        "Two lists that agree",
        "One list counts solutions of an equation. The other only looks at remainders. Reciprocity says that they are the same list.",
    );
    board.claimed(GLN, "Results.galois_to_automorphic");
    board
        .step(
            5000,
            "An equation, prime by prime",
            &format!(
                "Where can x² + 1 be 0 on a clock with {p} hours? {}",
                match roots[..] {
                    [a, b] => format!("At {a} and at {b}."),
                    _ => "Nowhere.".into(),
                }
            ),
        )
        .ask = Some("Do you see which primes have solutions?".into());
    let (left, top, cell) = (90_000, 150_000, 43_000);
    board.put(words(
        "equation",
        [left, 60_000],
        24_000,
        Role::Ink,
        "Above: solutions of x² + 1 = 0",
    ));
    let solutions = |p: i32| 1 + [0, 1, 0, -1][(p % 4) as usize];
    for at in 0..20 {
        let q = odd_prime(at);
        // Counted one by one, not taken from the rule.
        let counted = (0..q).filter(|x| (x * x + 1) % q == 0).count();
        let x = left + at * cell;
        let middle = x + cell / 2 - 1_500;
        board.put(label(
            format!("prime-{at}"),
            [middle, top - 22_000],
            16_000,
            Role::Muted,
            &q.to_string(),
        ));
        board.show(
            at * 100,
            tile(
                format!("count-{at}"),
                [x, top],
                [cell - 3_000; 2],
                if counted == 2 {
                    Role::Teal
                } else {
                    Role::Paper
                },
            ),
        );
        board.show(
            at * 100,
            label(
                format!("number-{at}"),
                [middle, top + cell / 2],
                17_000,
                if counted == 2 { Role::Paper } else { Role::Ink },
                &counted.to_string(),
            )
            .alt(&format!("{counted} solutions modulo {q}")),
        );
    }
    board.step(5000, "A list that only looks at remainders", &format!("{p} leaves the remainder {} after division by 4. Write 1 + χ(p): 2 for the remainder 1, and 0 for the remainder 3.", p % 4));
    board.put(words(
        "character",
        [left, 290_000],
        24_000,
        Role::Ink,
        "Below: 1 + χ(p), from p modulo 4",
    ));
    for at in 0..20 {
        let value = solutions(odd_prime(at));
        let x = left + at * cell;
        let place = [x, top + 70_000];
        board.show(
            at * 100,
            tile(
                format!("rest-{at}"),
                place,
                [cell - 3_000; 2],
                if value == 2 { Role::Rust } else { Role::Paper },
            ),
        );
        board.show(
            at * 100,
            label(
                format!("value-{at}"),
                [x + cell / 2 - 1_500, place[1] + cell / 2],
                17_000,
                if value == 2 { Role::Paper } else { Role::Ink },
                &value.to_string(),
            ),
        );
    }
    board.put(
        frame(
            "chosen",
            [left + chosen * cell - 2_500, top - 40_000],
            [cell + 2_000, 155_000],
            Role::Accent,
            3_500,
        )
        .alt(&format!("The chosen prime {p}")),
    );
    board.step(4500, "The lists agree", "For this equation it was known to Fermat and proved by Euler. The left list comes from symmetries of numbers, the right one from a modular object on GL(1).");
    board.show(
        0,
        formula(
            "agree",
            [left, 400_000],
            26_000,
            "\\#\\{x : x^2+1\\equiv 0 \\bmod p\\}=1+\\chi(p)",
        ),
    );
    board.step(6000, "What the repository claims", "gln claims such an agreement for GL(n): representations of Galois groups match automorphic forms. GrandMath has not checked that claim. This picture shows only the smallest case.")
        .anchor = Some(gm_scene::Anchor { path: "Results/Main.lean".into(), line: Some(174), declaration: Some("Results.galois_to_automorphic".into()) });
    board.change(
        "chosen",
        Prop::StrokeWidth,
        0,
        600,
        [3_500, 6_000],
        Ease::Smooth,
    );
    board.finish()
}
