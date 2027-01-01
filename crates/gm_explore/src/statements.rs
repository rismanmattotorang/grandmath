//! The theorems that the three learning paths lead to, as they stand in Lean. The code is
//! quoted from the repositories, which are under the Apache licence 2.0; line breaks are ours.

use gm_scene::{Code, Kind, Node, Scene};

use crate::board::*;
use crate::numbers::GLN;
use crate::plane::MATH;
use crate::zeta::{RH, anchor};
use crate::{Exploration, Values};

pub const ALL: &[Exploration] = &[
    Exploration {
        id: "riemann-statement",
        parameters: &[],
        build: riemann,
    },
    Exploration {
        id: "reciprocity-statement",
        parameters: &[],
        build: reciprocity,
    },
    Exploration {
        id: "colours-statement",
        parameters: &[],
        build: colours,
    },
];

/// One part of a statement: its title, what it says, and its first and last line.
type Part = (&'static str, &'static str, [u32; 2]);

/// Reads `text` part by part. Each step leads to the line of the source.
fn read(
    board: &mut Board,
    text: &str,
    size: i32,
    (path, line, name): (&str, u32, &str),
    parts: &[Part],
) {
    let rows = text.lines().count() as i32;
    for (at, (title, say, lines)) in parts.iter().enumerate() {
        board.step(6000, title, say).anchor = anchor(path, line, name);
        let code = Node {
            x: Some(50_000),
            y: Some(60_000),
            w: Some(900_000),
            h: Some(rows * size * 3 / 2 + 20_000),
            size: Some(size),
            text: Some(text.into()),
            data: serde_json::to_value(Code {
                highlight: vec![*lines],
            })
            .ok(),
            ..Node::new(format!("code-{at}"), Kind::Code)
        };
        if at == 0 {
            board.put(code);
        } else {
            board.hide(0, &format!("code-{}", at - 1));
            board.show(0, code);
        }
    }
}

const TRUST: &str = "GrandMath has not checked this proof. If you let it, the kernel of Lean checks every step. Then you only need to trust the kernel, three axioms and your own reading of the statement.";

const RIEMANN: &str = "def RiemannHypothesis : Prop :=
  ∀ (s : ℂ) (_ : riemannZeta s = 0)
    (_ : ¬∃ n : ℕ, s = -2 * (n + 1))
    (_ : s ≠ 1),
    s.re = 1 / 2

theorem riemannHypothesis : RiemannHypothesis :=
  New.zeta_zeros_on_line New.grh";

fn riemann(_: &Values) -> Scene {
    let mut board = Board::new(
        "riemann-statement",
        "The Riemann hypothesis in Lean",
        "Eight lines say what is claimed. Reading them is the part that no computer can do for you.",
    );
    board.claimed(RH, "riemannHypothesis");
    read(
        &mut board,
        RIEMANN,
        22_000,
        ("src/Main.lean", 9, "riemannHypothesis"),
        &[
            (
                "It is a statement, not yet a proof",
                "The word Prop says that the next lines are something that can be true or false. This definition is from mathlib.",
                [1, 1],
            ),
            (
                "Take any zero",
                "For every complex number s where the zeta function is 0.",
                [2, 2],
            ),
            (
                "Leave out the known ones",
                "The zeta function is 0 at −2, −4, −6 and so on. These are called trivial. And s = 1 is left out, because the sum has no value there.",
                [3, 4],
            ),
            (
                "Then its real part is one half",
                "This is the critical line.",
                [5, 5],
            ),
            (
                "The theorem",
                "The repository claims a proof without extra assumptions. Its last step goes from all Dirichlet L-functions to the zeta function.",
                [7, 8],
            ),
            ("What is left to trust", TRUST, [7, 8]),
        ],
    );
    board.finish()
}

const RECIPROCITY: &str = "theorem galois_to_automorphic : ∀ a ε rec,
    LocalCorrespondence.IsLocalLanglandsData a ε rec →
    ∀ (F : Type) [Field F] [NumberField F],
    (MainClauses.ArithmeticGeometry.Field.GeometricRepresentations rec F ∧
     MainClauses.ArithmeticGeometry.Place.Compatibility rec F ∧
     SectionsAndComplements.Close.Gs.Automorphy rec F) ∧
    MainClauses.ArithmeticGeometry.Field.PureRepresentations ε rec F ∧
    MainClauses.ArithmeticGeometry.Field.TateTwistSubquotients F";

fn reciprocity(_: &Values) -> Scene {
    let mut board = Board::new(
        "reciprocity-statement",
        "From Galois to automorphic, in Lean",
        "One of the main theorems of gln. Its statement is short because it is made of names, and each name opens to more.",
    );
    board.claimed(GLN, "Results.galois_to_automorphic");
    read(
        &mut board,
        RECIPROCITY,
        18_000,
        ("Results/Main.lean", 174, "Results.galois_to_automorphic"),
        &[
            (
                "It begins with a dictionary",
                "Here a, ε and rec are the data of the local correspondence. The arrow means: if they really are such data, then the rest holds.",
                [1, 2],
            ),
            (
                "For every number field",
                "F is a field such as the rational numbers, or the rational numbers with √2 added.",
                [3, 3],
            ),
            (
                "Three joint claims",
                "By their names, the parts say that geometric Galois representations match automorphic ones, and that the match fits at every place. To be sure, open each name.",
                [4, 6],
            ),
            (
                "Two more about the match",
                "The names speak of pure representations, and of parts of Tate twists.",
                [7, 8],
            ),
            (
                "Names are not enough",
                "A statement is only as good as its definitions. Each of these five names stands for a definition in gln, and nobody knows what is claimed before reading them. The Atlas opens them one by one.",
                [4, 8],
            ),
            ("What is left to trust", TRUST, [1, 1]),
        ],
    );
    board.finish()
}

const COLOURS: &str = "def UnitDistancePlaneGraph (V : Set (EuclideanSpace ℝ (Fin 2))) :
    SimpleGraph V where
  Adj x y := Dist.dist x y = 1

noncomputable def planeChromaticNumber : ℕ∞ :=
  SimpleGraph.chromaticNumber (UnitDistancePlaneGraph Set.univ)

scoped notation \"χ(ℝ²)\" => planeChromaticNumber

def HadwigerNelsonProblem.answer : ℕ∞ := 7

theorem HadwigerNelsonProblem :
    χ(ℝ²) = HadwigerNelsonProblem.answer";

fn colours(_: &Values) -> Scene {
    let mut board = Board::new(
        "colours-statement",
        "Seven colours, in Lean",
        "The claim of openai/math about the colours of the plane, with the definitions that it stands on.",
    );
    board.claimed(MATH, "Erdos508.HadwigerNelsonProblem");
    let source = (
        "lean/OAI/Geometry/PlaneColoring/Erdos508.lean",
        52,
        "Erdos508.HadwigerNelsonProblem",
    );
    read(
        &mut board,
        COLOURS,
        19_000,
        source,
        &[
            (
                "The graph",
                "Its dots are points of the plane. Two are joined when their distance is 1. A short proof that this works in both directions is left out here.",
                [1, 3],
            ),
            (
                "The smallest number of colours",
                "The chromatic number, for the whole plane. It could be infinite, and the type ℕ∞ allows that.",
                [5, 6],
            ),
            (
                "A short name",
                "From here on, χ(ℝ²) is that number.",
                [8, 8],
            ),
            ("The answer", "The repository writes down 7.", [10, 10]),
            (
                "The theorem",
                "So at least seven colours are needed, and seven are enough. You have seen why seven are enough. That six never are is the new claim: its proof turns a colouring with six into a random pattern, and shows that such a pattern cannot exist.",
                [12, 13],
            ),
            ("What is left to trust", TRUST, [12, 13]),
        ],
    );
    board.finish()
}
