//! Path C: from the primes to the zeros of the zeta function, and scenes C1 to C3.

use std::sync::LazyLock;

use gm_compute::{Job, UNIT, Wave};
use gm_scene::{Anchor, Role, Scene};

use crate::board::*;
use crate::number::{
    Fixed, LN_10, LN_TWO_PI, ONE, decimal, exp, gcd, ln, milli, over, primes, radians, times,
    to_i32, wheel, written,
};
use crate::zeros::HEIGHTS;
use crate::{Exploration, Parameter, Values, hundredths, parameter, tenths};

/// The repository of the proof, and the commit that was read.
pub const RH: (&str, &str) = (
    "https://github.com/leanprover-community/riemann-hypothesis",
    "cd181234705059a5719c24808d66945e79a23cab",
);

const BETA: Parameter = Parameter {
    text: hundredths,
    ..parameter("beta", "Distance from the left edge", [50, 95], 80)
};
const GAMMA: Parameter = Parameter {
    text: tenths,
    ..parameter("gamma", "Height", [140, 340], 280)
};

pub const ALL: &[Exploration] = &[
    Exploration {
        id: "prime-staircase",
        parameters: &[Parameter {
            step: 10,
            ..parameter("limit", "Count up to", [20, 1000], 100)
        }],
        build: staircase,
    },
    Exploration {
        id: "zeta-path",
        parameters: &[Parameter {
            text: tenths,
            ..parameter("t", "Height t", [0, 400], 150)
        }],
        build: path,
    },
    Exploration {
        id: "zeros-and-waves",
        parameters: &[parameter("zeros", "Zeros", [0, 100], 10)],
        build: waves,
    },
    Exploration {
        id: "primes-in-classes",
        parameters: &[
            parameter("q", "Hours on the clock", [3, 12], 10),
            Parameter {
                step: 100,
                ..parameter("limit", "Count up to", [100, 10_000], 1000)
            },
        ],
        build: classes,
    },
    Exploration {
        id: "mirrored-zeros",
        parameters: &[BETA, GAMMA],
        build: mirrored,
    },
    Exploration {
        id: "supposed-zero",
        parameters: &[BETA, GAMMA],
        build: supposed,
    },
    Exploration {
        id: "prime-error",
        parameters: &[Parameter {
            text: hundredths,
            ..parameter("epsilon", "ε", [-30, 30], 5)
        }],
        build: error,
    },
];

pub fn anchor(path: &str, line: u32, declaration: &str) -> Option<Anchor> {
    Some(Anchor {
        path: path.into(),
        line: Some(line),
        declaration: Some(declaration.into()),
    })
}

/// A drawing area for curves. A unit of `x` and of `y` has the given length.
struct Plot {
    /// Where (0, 0) is.
    zero: Point,
    unit: [i32; 2],
    top: i32,
    bottom: i32,
}

impl Plot {
    /// Values above and below the area stop at its edge.
    fn at(&self, x: Fixed, y: Fixed) -> Point {
        let height = i64::from(self.zero[1])
            - ((i128::from(y) * i128::from(self.unit[1])) >> 30).clamp(-2_000_000, 2_000_000)
                as i64;
        [
            self.zero[0] + milli(x, self.unit[0]),
            to_i32(i128::from(height)).clamp(self.top, self.bottom),
        ]
    }
}

fn whole(n: i32) -> Fixed {
    i64::from(n) * ONE
}

fn staircase(values: &Values) -> Scene {
    let limit = values.get("limit");
    let found: Vec<i32> = primes(limit.unsigned_abs() as usize)
        .into_iter()
        .map(|p| p as i32)
        .collect();
    let count = found.len() as i32;
    let plot = Plot {
        zero: [70_000, 480_000],
        unit: [860_000 / limit, 400_000 / (count + 2)],
        top: 40_000,
        bottom: 480_000,
    };
    let mut board = Board::new(
        "prime-staircase",
        "The staircase of the primes",
        "Go up one step at each prime. From close by it looks wild, from far away almost smooth.",
    );
    board
        .step(
            6000,
            "One step for each prime",
            "Walk along the numbers, and go up at 2, 3, 5, 7 and so on.",
        )
        .ask = Some("Will the staircase go on forever?".into());
    board.put(line(
        "floor",
        &[plot.zero, [930_000, 480_000]],
        Role::Muted,
        1_500,
    ));
    for part in 1..=4 {
        let n = limit * part / 4;
        let [x, y] = plot.at(whole(n), 0);
        board.put(label(
            format!("tick-{part}"),
            [x, y + 20_000],
            16_000,
            Role::Muted,
            &n.to_string(),
        ));
    }
    let mut way = vec![plot.zero];
    for (step, p) in (0..).zip(&found) {
        way.push(plot.at(whole(*p), whole(step)));
        way.push(plot.at(whole(*p), whole(step + 1)));
    }
    way.push(plot.at(whole(limit), whole(count)));
    board.draw(
        300,
        5_000,
        line("stairs", &way, Role::Teal, 3_000)
            .alt(&format!("A staircase that reaches {count} at {limit}")),
    );
    board.step(
        3500,
        &format!("{count} primes up to {limit}"),
        "Euclid showed that there is always another prime. So the staircase never stops.",
    );
    board.show(
        0,
        formula(
            "count",
            [90_000, 60_000],
            30_000,
            &format!("\\pi({limit})={count}"),
        ),
    );
    board.step(5000, "A smooth curve that comes close", "Near a large number x, about one number in ln x is prime. That gives the red curve x / ln x. The prime number theorem says that the ratio of the two goes to 1.");
    let smooth: Vec<Point> = (0..=100)
        .map(|part| whole(2) + (whole(limit) - whole(2)) * part / 100)
        // Before e the curve comes down from infinity, which says nothing about primes.
        .filter(|x| *x >= 3 * ONE)
        .map(|x| plot.at(x, over(x, ln(x))))
        .collect();
    board.draw(
        0,
        2_000,
        line("smooth", &smooth, Role::Rust, 3_000).alt("The curve x divided by its logarithm"),
    );
    board.show(
        500,
        formula(
            "guess",
            [90_000, 120_000],
            26_000,
            &format!(
                "\\frac{{{limit}}}{{\\ln {limit}}}\\approx {}",
                written(over(whole(limit), ln(whole(limit))), 1)
            ),
        ),
    );
    board.step(3500, "What is left", "How large can the gap between the staircase and the best smooth curve be? That is the question behind the Riemann hypothesis.");
    board.finish()
}

/// Weights of P. Borwein's sum for the zeta function, with 48 terms.
static WEIGHTS: LazyLock<Vec<Fixed>> = LazyLock::new(|| {
    const TERMS: u128 = 48;
    let mut term = 1_u128;
    let mut sums = vec![term];
    for i in 1..=TERMS {
        let (up, down) = (4 * (TERMS + i - 1) * (TERMS - i + 1), 2 * i * (2 * i - 1));
        term = if term > 1 << 100 {
            term / down * up
        } else {
            term * up / down
        };
        sums.push(sums[i as usize - 1] + term);
    }
    let all = sums[TERMS as usize];
    // The sums have at most 125 bits, so both are shortened before dividing.
    sums.iter()
        .take(TERMS as usize)
        .map(|sum| {
            over(
                (((all - sum) >> 70) & u128::from(u64::MAX >> 2)) as i64,
                (all >> 70) as i64,
            )
        })
        .collect()
});

/// The zeta function at `1/2 + it`, good to about a thousandth for `t` up to 40.
fn zeta(t: Fixed) -> [Fixed; 2] {
    let power = |n: i64| {
        let log = ln(n * ONE);
        let [cos, sin] = wheel(radians(times(t, log)));
        let size = exp(-log / 2);
        [times(size, cos), -times(size, sin)]
    };
    let sum = (1..)
        .zip(WEIGHTS.iter())
        .fold([0; 2], |sum: [Fixed; 2], (n, weight)| {
            let sign = if n % 2 == 1 { 1 } else { -1 };
            let [re, im] = power(n);
            [
                sum[0] + sign * times(re, *weight),
                sum[1] + sign * times(im, *weight),
            ]
        });
    // Divided by 1 - 2 * 2^-s.
    let [re, im] = power(2);
    let [c, d] = [ONE - 2 * re, -2 * im];
    let size = times(c, c) + times(d, d);
    [
        over(times(sum[0], c) + times(sum[1], d), size),
        over(times(sum[1], c) - times(sum[0], d), size),
    ]
}

fn path(values: &Values) -> Scene {
    let t = values.get("t");
    let plane = Plot {
        zero: [210_000, 290_000],
        unit: [95_000; 2],
        top: 60_000,
        bottom: 500_000,
    };
    let graph = Plot {
        zero: [560_000, 440_000],
        unit: [9_500, 95_000],
        top: 60_000,
        bottom: 440_000,
    };
    // A twentieth is a step, and the path has at least two places.
    let places: Vec<(Fixed, [Fixed; 2])> = (0..=(2 * t).max(1))
        .map(|step| over(i64::from(step), 20))
        .map(|t| (t, zeta(t)))
        .collect();
    let size = |[re, im]: [Fixed; 2]| {
        over(
            i64::try_from(
                (i128::from(re) * i128::from(re) + i128::from(im) * i128::from(im)).isqrt(),
            )
            .unwrap_or(0),
            ONE,
        )
    };
    let mut board = Board::new(
        "zeta-path",
        "A walk that keeps coming back",
        "Follow the zeta function up the critical line. Each time its path goes through the middle there is a zero.",
    );
    board.step(3500, "A function made from all numbers", "For s larger than 1 the sum is finite. Riemann continued it to all complex numbers except 1.");
    board.show(
        0,
        formula(
            "sum",
            [590_000, 60_000],
            26_000,
            "\\zeta(s)=1+\\frac{1}{2^s}+\\frac{1}{3^s}+\\cdots",
        ),
    );
    board.put(line(
        "real",
        &[[50_000, 290_000], [520_000, 290_000]],
        Role::Muted,
        1_500,
    ));
    board.put(line(
        "imaginary",
        &[[210_000, 60_000], [210_000, 500_000]],
        Role::Muted,
        1_500,
    ));
    board.put(ring("middle", plane.zero, 9_000, Role::Accent, 3_000).alt("The number 0"));
    board
        .step(
            6500,
            &format!("Walk up the line to t = {}", tenths(t)),
            "Put in ½ + it and let t grow. The value draws a path in the plane.",
        )
        .ask = Some("How often will the path go through 0?".into());
    let walk: Vec<Point> = places
        .iter()
        .map(|(_, [re, im])| plane.at(*re, *im))
        .collect();
    board.draw(
        0,
        6_000,
        line("walk", &walk, Role::Teal, 3_000)
            .alt("The values of the zeta function on the critical line"),
    );
    if let Some(last) = walk.last() {
        board.show(6_000, dot("now", *last, 7_000, Role::Ink));
    }
    board.step(
        4500,
        "The same walk as a height",
        "Now only the distance from 0 counts. The curve touches the floor at each zero.",
    );
    board.put(line(
        "floor",
        &[graph.zero, [945_000, 440_000]],
        Role::Muted,
        1_500,
    ));
    for part in 0..=4 {
        let [x, y] = graph.at(whole(part * 10), 0);
        board.put(label(
            format!("tick-{part}"),
            [x, y + 20_000],
            16_000,
            Role::Muted,
            &(part * 10).to_string(),
        ));
    }
    let heights: Vec<Point> = places
        .iter()
        .map(|(t, value)| graph.at(*t, size(*value)))
        .collect();
    board.draw(
        0,
        3_000,
        line("height", &heights, Role::Teal, 3_000).alt("The distance from 0 for each t"),
    );
    let passed: Vec<i64> = HEIGHTS
        .iter()
        .copied()
        .filter(|height| *height <= i64::from(t) * 100_000)
        .collect();
    let say = match passed.len() {
        0 => "None so far. The first one is at 14.13.".to_owned(),
        1 => "The first is at 14.13.".to_owned(),
        _ => format!(
            "The last one is at {}.",
            decimal(passed.last().copied().unwrap_or_default() / 10_000, 2)
        ),
    };
    let title = if passed.len() == 1 {
        "1 zero".to_owned()
    } else {
        format!("{} zeros", passed.len())
    };
    board.step(5000, &title, &format!("{say} The Riemann hypothesis says that all zeros in the critical strip lie on this line."));
    for (at, height) in passed.iter().enumerate() {
        let [x, y] = graph.at(over(*height, 1_000_000), 0);
        board.show(
            at as i32 * 150,
            dot(format!("zero-{at}"), [x, y], 7_000, Role::Accent)
                .alt(&format!("A zero at {}", decimal(height / 10_000, 2))),
        );
    }
    board.finish()
}

/// `ln 2` to `ln 60`, where the sum of waves is sampled.
const SAMPLES: u32 = 700;

/// The share of the zeros `heights` on the critical line in `(psi(x) - x) / sqrt(x)`, at
/// places that are evenly spaced in `ln x`.
fn wave_sum(values: &Values, heights: &[i64], from: Fixed, step: Fixed) -> Vec<Fixed> {
    // Two waves for each zero: -2 (cos / 2 + gamma sin) / (1/4 + gamma^2).
    const FINE: i64 = 1 << 17;
    let waves = heights.iter().flat_map(|height| {
        let gamma = over(*height, 1_000_000);
        let size = ONE / 4 + times(gamma, gamma);
        let share = |value: Fixed| -to_i32(i128::from(times(over(value, size), FINE)));
        let wave = |amplitude: i32, ahead: u32| Wave {
            amplitude: amplitude.clamp(-UNIT, UNIT),
            phase: radians(times(gamma, from)).wrapping_sub(ahead),
            across: radians(times(gamma, step)),
            down: 0,
        };
        [
            wave(share(ONE), 0),
            wave(share(2 * gamma), crate::number::QUARTER),
        ]
    });
    let job = Job {
        waves: waves.collect(),
        columns: SAMPLES + 1,
        rows: 1,
    };
    // A job of this size is always accepted, and the processor is there if a device fails.
    let sum = values
        .device
        .run(&job)
        .unwrap_or_else(|_| vec![0; job.samples()]);
    sum.into_iter()
        .map(|value| over(i64::from(value), FINE))
        .collect()
}

/// The logarithm of `p` for each power of a prime `p`, by place.
fn weights(limit: usize) -> Vec<Fixed> {
    let mut weights = vec![0; limit + 1];
    for p in primes(limit) {
        let log = ln(p as i64 * ONE);
        let mut power = p;
        while power <= limit {
            weights[power] = log;
            power *= p;
        }
    }
    weights
}

fn waves(values: &Values) -> Scene {
    let zeros = values.get("zeros");
    let (low, high) = (2, 50);
    let plot = Plot {
        zero: [70_000, 480_000],
        unit: [17_400, 8_200],
        top: 30_000,
        bottom: 490_000,
    };
    let mut board = Board::new(
        "zeros-and-waves",
        "The zeros sing the primes",
        "Each zero adds a wave. With more and more waves the smooth line turns into the staircase of the primes.",
    );
    board.step(4500, "A staircase with fair steps", "At each prime p go up by ln p. At a power of p do it again. This staircase follows the straight line x.");
    board.put(line(
        "floor",
        &[plot.zero, [950_000, 480_000]],
        Role::Muted,
        1_500,
    ));
    for n in [10, 20, 30, 40, 50] {
        let [x, y] = plot.at(whole(n), 0);
        board.put(label(
            format!("tick-{n}"),
            [x, y + 24_000],
            16_000,
            Role::Muted,
            &n.to_string(),
        ));
    }
    let (mut way, mut sum) = (vec![plot.at(whole(low), 0)], 0);
    for (n, weight) in (0..)
        .zip(weights(high as usize))
        .filter(|(_, weight)| *weight > 0)
    {
        way.push(plot.at(whole(n), sum));
        sum += weight;
        way.push(plot.at(whole(n), sum));
    }
    way.push(plot.at(whole(high), sum));
    board.draw(
        0,
        3_000,
        line("stairs", &way, Role::Teal, 3_000).alt("The staircase psi, up to 50"),
    );
    let (title, say) = match zeros {
        0 => ("No waves yet".to_owned(), "Without zeros there is only the smooth part, close to x.".to_owned()),
        1 => ("The wave of the first zero".to_owned(), "The first zero, at height 14.13, bends the line a little.".to_owned()),
        _ => (format!("The waves of {zeros} zeros"), "A zero with height γ gives a wave that turns γ times as fast as ln x grows. All of them are added.".to_owned()),
    };
    board.step(6000, &title, &say).ask = Some("What will happen with more zeros?".into());
    let from = ln(whole(low));
    let step = (ln(whole(high)) - from) / i64::from(SAMPLES);
    let heights = &HEIGHTS[..zeros.unsigned_abs() as usize];
    let curve: Vec<Point> = (0..)
        .zip(wave_sum(values, heights, from, step))
        .map(|(at, wave)| {
            let log = from + step * at;
            let x = exp(log);
            let end = ln(ONE - exp(-2 * log)) / 2;
            plot.at(x, x + times(exp(log / 2), wave) - LN_TWO_PI - end)
        })
        .collect();
    board.draw(
        0,
        4_000,
        line("waves", &curve, Role::Rust, 2_500)
            .alt(&format!("The sum of the smooth part and {zeros} waves")),
    );
    board.show(
        500,
        formula(
            "explicit",
            [90_000, 50_000],
            26_000,
            "\\psi(x)=x-\\sum_{\\rho}\\frac{x^{\\rho}}{\\rho}-\\ln 2\\pi-\\tfrac12\\ln(1-x^{-2})",
        ),
    );
    board.step(4500, "Primes and zeros know the same", "Riemann found this formula in 1859. The zeros determine the primes exactly, and the primes determine the zeros.");
    board.step(4500, "Why their place matters", "A zero with real part β gives a wave as high as x to the power β. If all zeros lie on the line ½, all waves are as small as they can be.");
    board.show(
        0,
        formula(
            "size",
            [90_000, 130_000],
            26_000,
            "\\left|x^{\\rho}\\right|=x^{\\operatorname{Re}\\rho}",
        ),
    );
    board.finish()
}

fn classes(values: &Values) -> Scene {
    let (q, limit) = (values.get("q"), values.get("limit"));
    let mut counts = vec![0_i32; q.unsigned_abs() as usize];
    for p in primes(limit.unsigned_abs() as usize) {
        counts[p % q.unsigned_abs() as usize] += 1;
    }
    let open: Vec<i32> = (0..q).filter(|rest| gcd(*rest, q) == 1).collect();
    let most = counts.iter().copied().max().unwrap_or(1).max(1);
    let (left, floor, height, cell) = (80_000, 470_000, 330_000, 860_000 / q);
    let mut board = Board::new(
        "primes-in-classes",
        "Primes share the clock fairly",
        "Put every prime on a clock with q hours. All hours that can have many primes get almost the same number.",
    );
    board
        .step(
            5500,
            &format!("The primes up to {limit} on a clock with {q} hours"),
            "Each bar counts the primes with one remainder.",
        )
        .ask = Some("Which bars will stay short, and how will the others compare?".into());
    for (rest, count) in (0..).zip(&counts) {
        let tall = (height * count / most).max(1_500);
        let role = if open.contains(&rest) {
            Role::Teal
        } else {
            Role::Muted
        };
        let x = left + cell * rest;
        // The line of the fair share would cross a number above its bar.
        let high = tall > 60_000;
        board.show(
            300 + rest * 250,
            tile(
                format!("bar-{rest}"),
                [x + cell / 8, floor - tall],
                [cell * 3 / 4, tall],
                role,
            )
            .alt(&format!("{count} primes with remainder {rest}")),
        );
        board.show(
            300 + rest * 250,
            label(
                format!("count-{rest}"),
                [
                    x + cell / 2,
                    if high {
                        floor - 22_000
                    } else {
                        floor - tall - 16_000
                    },
                ],
                17_000,
                if high { Role::Paper } else { Role::Ink },
                &count.to_string(),
            ),
        );
        board.put(label(
            format!("rest-{rest}"),
            [x + cell / 2, floor + 20_000],
            17_000,
            Role::Muted,
            &rest.to_string(),
        ));
    }
    board.put(line(
        "floor",
        &[[left, floor], [left + cell * q, floor]],
        Role::Muted,
        1_500,
    ));
    board.step(4500, "Why some stay short", &format!("A prime whose remainder shares a divisor with {q} must itself divide {q}. So only {} remainders can have many primes.", open.len()));
    let fair = counts.iter().sum::<i32>() / open.len().max(1) as i32;
    let level = floor - height * fair / most;
    board.draw(
        0,
        1_000,
        line(
            "fair",
            &[[left, level], [left + cell * q, level]],
            Role::Rust,
            2_500,
        )
        .alt(&format!("The fair share, {fair}")),
    );
    board.step(5500, "Dirichlet's theorem", "Each of these hours has infinitely many primes, and in the long run an equal share. Dirichlet proved the first part in 1837 by showing that no L(1, χ) is 0. So zeros decide about primes here too.");
    board.show(
        0,
        formula("dirichlet", [90_000, 40_000], 26_000, "L(1,\\chi)\\ne 0"),
    );
    board.step(4000, "The generalised hypothesis", "Every character has its own L-function, with its own zeros. The claim is that all of them lie on the line ½ as well.");
    board.finish()
}

const STRIP: [i32; 4] = [70_000, 370_000, 40_000, 500_000];
const TALL: i32 = 36;

/// A place in the critical strip, from hundredths and millionths.
fn in_strip(part: i32, height: i64) -> Point {
    let [left, right, top, bottom] = STRIP;
    let middle = (top + bottom) / 2;
    [
        left + (right - left) * part / 100,
        middle
            - to_i32(
                i128::from(height) * i128::from(middle - top) / (i128::from(TALL) * 1_000_000),
            ),
    ]
}

fn strip(board: &mut Board) {
    let [left, right, top, bottom] = STRIP;
    board.put(
        frame(
            "strip",
            [left, top],
            [right - left, bottom - top],
            Role::Muted,
            2_000,
        )
        .alt("The critical strip, where the real part is between 0 and 1"),
    );
    board.put(line(
        "centre",
        &[[left, (top + bottom) / 2], [right, (top + bottom) / 2]],
        Role::Muted,
        1_000,
    ));
    board.put(
        line(
            "line",
            &[[(left + right) / 2, top], [(left + right) / 2, bottom]],
            Role::Teal,
            3_000,
        )
        .alt("The critical line, where the real part is one half"),
    );
    for (name, part, text) in [("zero", 0, "0"), ("half", 50, "½"), ("one", 100, "1")] {
        board.put(label(
            format!("mark-{name}"),
            [in_strip(part, 0)[0], bottom + 20_000],
            18_000,
            Role::Muted,
            text,
        ));
    }
    for (at, height) in HEIGHTS
        .iter()
        .take_while(|height| **height < i64::from(TALL) * 1_000_000)
        .enumerate()
    {
        for (side, height) in [("up", *height), ("down", -height)] {
            board.show(
                at as i32 * 150,
                dot(
                    format!("{side}-{at}"),
                    in_strip(50, height),
                    5_000,
                    Role::Accent,
                )
                .alt(&format!("A zero at height {}", decimal(height / 10_000, 2))),
            );
        }
    }
}

fn mirrored(values: &Values) -> Scene {
    let (beta, gamma) = (values.get("beta"), values.get("gamma"));
    let height = i64::from(gamma) * 100_000;
    let mut board = Board::new(
        "mirrored-zeros",
        "Zeros come in mirrored pairs",
        "The zeta function has a symmetry. Because of it, looking at one half of the strip is enough.",
    );
    board.claimed(RH, "New.zeros_on_line");
    board.step(
        3500,
        "The strip and its first zeros",
        "The yellow zeros were computed. They lie on the line in the middle.",
    );
    strip(&mut board);
    board
        .step(
            4000,
            "Suppose there were one elsewhere",
            "Nobody has found such a zero. This one is made up, and you can move it.",
        )
        .ask = Some("Where would its mirror images be?".into());
    board.show(
        0,
        dot("supposed", in_strip(beta, height), 9_000, Role::Rust).alt("A supposed zero"),
    );
    board.step(5500, "The functional equation mirrors it", if beta == 50 {
        "It lies on the line, so its mirror image is the zero itself. Only the copy below is another zero."
    } else {
        "A zero on the right always has a partner on the left at the same height, and both have a copy below."
    })
    .anchor = anchor("src/New/Main.lean", 35, "New.zeros_on_line");
    let images = [
        ("left", 100 - beta, height),
        ("below", beta, -height),
        ("left-below", 100 - beta, -height),
    ];
    for (at, (name, part, height)) in images.into_iter().enumerate() {
        let place = in_strip(part, height);
        board.show(
            at as i32 * 500,
            ring(name, place, 9_000, Role::Rust, 3_500).alt("A mirror image of the supposed zero"),
        );
    }
    board.draw(
        300,
        800,
        line(
            "pair",
            &[in_strip(beta, height), in_strip(100 - beta, height)],
            Role::Rust,
            2_000,
        ),
    );
    board.show(
        300,
        formula(
            "equation",
            [430_000, 90_000],
            28_000,
            "\\zeta(\\rho)=0\\;\\Rightarrow\\;\\zeta(1-\\bar\\rho)=0",
        ),
    );
    board.step(5500, "So one half is enough", "If there is no zero to the right of the line, there is none to the left either. Then all of them are on it. The repository uses this step for all Dirichlet L-functions.")
        .anchor = anchor("src/New/Main.lean", 35, "New.zeros_on_line");
    let [_, right, top, bottom] = STRIP;
    let middle = in_strip(50, 0)[0];
    board.show(
        0,
        tile(
            "free",
            [middle, top],
            [right - middle, bottom - top],
            Role::Teal,
        )
        .pale(200)
        .alt("The right half of the strip"),
    );
    board.show(
        300,
        words(
            "goal",
            [430_000, 180_000],
            20_000,
            Role::Ink,
            "To show: no zero in the green half",
        ),
    );
    board.finish()
}

const POINTS: i64 = 600;

/// `ln x` and `psi(x) - x`, for `x` from ten to a million, evenly spaced in `ln x`.
static ERROR: LazyLock<Vec<[Fixed; 2]>> = LazyLock::new(|| {
    let weights = weights(1_000_000);
    let (mut next, mut sum) = (0, 0);
    (0..=POINTS)
        .map(|at| {
            let log = LN_10 + 5 * LN_10 * at / POINTS;
            let x = exp(log);
            let end = ((x >> 30) as usize + 1).min(weights.len());
            sum += weights[next..end].iter().sum::<Fixed>();
            next = end;
            [log, sum - x]
        })
        .collect()
});

/// Powers of ten below a plot whose `x` counts powers of ten.
fn powers(board: &mut Board, plot: &Plot, y: i32) {
    for (power, text) in (1..).zip(["10", "100", "1000", "10⁴", "10⁵", "10⁶"]) {
        board.put(label(
            format!("power-{power}"),
            [plot.at(whole(power), 0)[0], y],
            16_000,
            Role::Muted,
            text,
        ));
    }
}

fn supposed(values: &Values) -> Scene {
    let (beta, gamma) = (values.get("beta"), values.get("gamma"));
    let plot = Plot {
        zero: [340_000, 270_000],
        unit: [100_000, 60_000],
        top: 50_000,
        bottom: 490_000,
    };
    let mut board = Board::new(
        "supposed-zero",
        "What a zero off the line would do",
        "A zero off the line adds a wave to the primes that grows without end. A bound on the primes rules it out.",
    );
    board.claimed(RH, "New.LFunction_ne_zero_of_primeRemainder_le");
    board.step(
        3500,
        "A supposed zero",
        "It is made up. Move it with the two sliders.",
    );
    strip(&mut board);
    for (name, part, height) in [("supposed", beta, gamma), ("below", beta, -gamma)] {
        board.show(
            0,
            dot(
                name,
                in_strip(part, i64::from(height) * 100_000),
                9_000,
                Role::Rust,
            )
            .alt("A supposed zero"),
        );
    }
    board.step(
        5500,
        "The real error of the primes",
        "Green is the error ψ(x) − x, divided by √x, for x from 10 to a million. It was computed.",
    );
    let places = |value: &dyn Fn(Fixed, Fixed) -> Fixed| -> Vec<Point> {
        ERROR
            .iter()
            .map(|[log, error]| plot.at(over(*log, LN_10), value(*log, *error)))
            .collect()
    };
    board.put(line(
        "axis",
        &[plot.at(ONE, 0), plot.at(6 * ONE, 0)],
        Role::Muted,
        1_500,
    ));
    powers(&mut board, &plot, 510_000);
    board.draw(
        0,
        3_500,
        line(
            "primes",
            &places(&|log, error| times(error, exp(-log / 2))),
            Role::Teal,
            2_000,
        )
        .alt("The error in counting primes, divided by the square root"),
    );
    board.step(6000, "The wave of the supposed zero", if beta == 50 {
        "On the line ½ the wave keeps its height. It hides among the waves of the real zeros."
    } else {
        "Off the line the wave grows, and grows again. Where it leaves the picture it is cut."
    })
    .ask = Some("How far can you move the zero until the wave is higher than the real error?".into());
    let (b, g) = (over(i64::from(beta), 100), over(i64::from(gamma), 10));
    let size = times(b, b) + times(g, g);
    let wave = |log: Fixed, _: Fixed| {
        let [cos, sin] = wheel(radians(times(g, log)));
        let height = exp(times(b - ONE / 2, log));
        -2 * times(height, over(times(b, cos) + times(g, sin), size))
    };
    board.draw(
        0,
        4_000,
        line("wave", &places(&wave), Role::Rust, 2_500)
            .alt("The wave that the supposed zero would add"),
    );
    board.show(
        500,
        formula(
            "height",
            [450_000, 48_000],
            24_000,
            &format!(
                "\\frac{{2\\,x^{{\\beta-1/2}}}}{{|\\rho|}}\\approx {}\\ \\text{{at a million}}",
                written(
                    times(
                        2 * exp(times(b - ONE / 2, 6 * LN_10)),
                        over(
                            ONE,
                            i64::try_from((i128::from(size) << 30).isqrt()).unwrap_or(ONE)
                        )
                    ),
                    2
                )
            ),
        ),
    );
    board.step(7000, "So a bound would exclude it", "The repository claims a bound from above for such a prime sum, with weights from an arithmetic progression. A zero right of the line would break that bound again and again. This picture shows the plain sum, and a picture up to a million proves nothing.")
        .anchor = anchor("src/New/Reduction/Zeros/Criterion.lean", 114, "New.LFunction_ne_zero_of_primeRemainder_le");
    board.finish()
}

fn error(values: &Values) -> Scene {
    let epsilon = values.get("epsilon");
    // One power of ten is as wide as high.
    let plot = Plot {
        zero: [20_000, 60_000],
        unit: [130_000, 78_000],
        top: 50_000,
        bottom: 480_000,
    };
    let share = |log: Fixed| over(log, LN_10);
    let mut board = Board::new(
        "prime-error",
        "How fast the error shrinks",
        "Compared with x, the error in counting primes gets smaller and smaller. The Riemann hypothesis says how fast.",
    );
    board.claimed(RH, "eventually_primeRemainder_le_mul_rpow");
    board.step(5500, "The error as a share of x", "Each dot is the size of ψ(x) − x divided by x. Both axes count powers of ten, so a power of x is a straight line.");
    board.put(line(
        "left",
        &[[150_000, 50_000], [150_000, 480_000]],
        Role::Muted,
        1_500,
    ));
    board.put(line(
        "floor",
        &[[150_000, 480_000], [800_000, 480_000]],
        Role::Muted,
        1_500,
    ));
    powers(&mut board, &plot, 502_000);
    for (power, text) in (0..).zip(["1", "0.1", "0.01", "0.001", "10⁻⁴", "10⁻⁵"]) {
        board.put(label(
            format!("share-{power}"),
            [110_000, plot.at(0, whole(-power))[1]],
            16_000,
            Role::Muted,
            text,
        ));
    }
    let mut above = 0;
    for (at, [log, error]) in ERROR.iter().enumerate().filter(|(at, _)| at % 3 == 0) {
        let height = share(ln(error.abs().max(1)) - log);
        let bound = times(over(i64::from(epsilon - 50), 100), share(*log));
        above += i32::from(height > bound);
        if height > -5 * ONE {
            let after = (at as i64 * 4_000 / POINTS) as i32;
            board.show(
                after,
                dot(
                    format!("error-{at}"),
                    plot.at(share(*log), height),
                    3_500,
                    if height > bound {
                        Role::Rust
                    } else {
                        Role::Teal
                    },
                ),
            );
        }
    }
    board
        .step(
            5500,
            &format!("The line x to the power −½ + {}", hundredths(epsilon)),
            &match above {
                0 => "All dots are below the line.".to_owned(),
                1 => "One dot is above the line.".to_owned(),
                _ => format!("{above} dots are above the line."),
            },
        )
        .ask = Some("How low can the line go before dots come through?".into());
    let end = |power: i32| {
        plot.at(
            whole(power),
            times(over(i64::from(epsilon - 50), 100), whole(power)),
        )
    };
    board.draw(
        0,
        1_500,
        line("bound", &[end(1), end(6)], Role::Ink, 3_000).alt("The bound"),
    );
    board.show(
        500,
        formula(
            "power",
            [600_000, 60_000],
            30_000,
            "x^{-\\frac12+\\varepsilon}",
        ),
    );
    board.step(7000, "What is claimed", "For every ε above 0, a prime sum of this kind stays below a multiple of this line from some x on. The repository claims this. Nobody can see “from some x on” in a picture, so the dots only illustrate it.")
        .anchor = anchor("src/New/Reduction/OneSidedBound.lean", 137, "eventually_primeRemainder_le_mul_rpow");
    board.show(
        0,
        formula(
            "claim",
            [600_000, 130_000],
            22_000,
            "R(x)\\le C\\,x^{-\\frac12+\\varepsilon}",
        ),
    );
    board.step(5000, "It cannot be better", "With ε below 0 the claim would be false: the zeros on the line make waves of this height that never die out.");
    board.finish()
}
