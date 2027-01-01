# Riemann hypothesis repository: findings from 1 January 2027

Source was read and searched, not compiled. Corrected line totals are at the end.

I found the Riemann hypothesis code. It is a full Lean project whose final theorem is stated as mathlib's own `RiemannHypothesis`, with no extra hypotheses. None of the files that theorem imports from this repository contains `sorry` or a declared axiom.

**This is not a check that the proof is valid.** I read and searched the source only. I did not compile it or run `#print axioms`, and its two main dependencies, mathlib and Tau Ceti, were not on the computer. I changed nothing in the folder.

## 1. What it is
- **Git:** remote `https://github.com/leanprover-community/riemann-hypothesis.git`, branch `main`, clean, level with the local `origin/main` (I did not fetch)
- **HEAD:** `cd181234705059a5719c24808d66945e79a23cab`, 21 Dec 2026, "Merge pull request #20960 …"
- **History:** 26,354 commits, full clone
- **Size:** 1.3 GB, nearly all git history; `src` is 30 MB
- **Licence:** Apache 2.0. `NOTICE` says "Copyright 2026 Anthropic, PBC".
- **Files:** 1,085 tracked: 826 Lean (479,645 lines), 98 JSON, 94 JSONL, 26 Python, 14 YAML, 11 Markdown, the rest small

**README claims**
- It calls itself "A community-led effort to clean up and maintain a Lean formalization of the 2026 proofs of the Riemann Hypothesis and of GRH for Dirichlet L-functions."
- It credits the proof to "its author Levent Alpöge with Claude".
- `main` is based on the readable edition at `github.com/lsernau/grh-lean`, commit `72fead1`. The branches `alpoge` and `original` keep earlier versions.
- Strategy, from `GUIDE.md` and the file headers: bound a weighted prime sum from one side, by comparing upper and lower bounds for a determinant built from theta lifts of automorphic forms. A Landau-type criterion turns that bound into a zero-free half-plane.

**Layout (Lean files / lines; totals are mine, added from per-folder counts)**
- `src/Statements.lean` and `src/Main.lean`: 2 / 46
- `src/Lib`: background results the repo classes as known but missing from mathlib. Areas: Adelic, Analytic, CM, ClassField, Cohomology, Cyclotomic, DiscreteSeries, GLn, GaloisRep, General, LocalGL, PadicComparison, PadicHodge, Shimura, SiegelWeil, Weil
- `src/New/Main.lean`: 1 / 48
- `src/New/Reduction`: 17 / 5,248
- `src/New/Derivatives`: 23 / 12,238
- `src/New/UpperBound`: 58 / 34,488
- `src/New/Spanning`: 92 / 59,831
- `src/New/Determinant`: 34 / 22,229
- `src/New/OneLift`: 29 / 18,887
- `src/New/Congruences`: 57 / 35,699
- `src/New/Appendix`: 8 / 3,391
- `comparator`: 4 / 408; `scripts`: 3 / 115; `Challenge.lean`: 1 / 20

## 2. Toolchain and pins
- **lean-toolchain:** `leanprover/lean4:v4.38.0-rc2`
- **mathlib:** `3b556f815b813d7d43e156c4ffc2c07abb413ce0`
- **TauCeti:** `234714a1a489a8e5fb9e014c0882eb7973da31ee` (tag `v4.38.0-rc2`)
- **literature-links:** `330833d6e53fcc9a67e69549fce9b9db908deaf6`
- **plausible:** `727982a6e4429c9700b7922891dc1cc912858e55`
- **LeanSearchClient:** `a80446b3b976e4057d01185d727bfe095cdd2ee5`
- **importGraph:** `f056aa77bfb9d33973444dc50bde42e58afbdc39`
- **proofwidgets:** `1e899575261fdacba2dfae571817964af264aee9`
- **aesop:** `f87ccd51e281863b9c2122609584fed4e6146ead`
- **Qq:** `8fd9207ab2d145907fc9e34d772fe56a188c195f`
- **batteries:** `208461cbfb241b1a1c2bcb0b3f8e5d8f26a0d5a4`
- **Cli:** `176e4337311004b244d9b1ff6574406153a40960`
- **lakefile.toml:** package `GRH`, `srcDir = "src"`, default targets `Lib`, `New`, `Main`; `--tstack=400000`, `maxHeartbeats = 200000`, `autoImplicit = false`

## 3. Main theorems
`src/Main.lean`, lines 9–26, docstrings omitted:
```lean
theorem riemannHypothesis : RiemannHypothesis := New.zeta_zeros_on_line New.grh                          -- line 9
theorem riemannZeta_eq_zero_re : RiemannZetaZerosOnLine := riemannHypothesis                             -- line 12
theorem LFunction_ne_zero_of_half_lt_re : DirichletLNonvanishingRightOfHalf := New.grh                   -- line 17
theorem LFunction_eq_zero_re : DirichletLZerosOnLine := New.zeros_on_line New.grh                        -- line 21
theorem LFunction_eq_zero_re_of_isPrimitive : PrimitiveDirichletLZerosOnLine :=                          -- line 25
  fun N _ χ _ ↦ LFunction_eq_zero_re N χ
```
None of the five takes an explicit hypothesis, typeclass or structure argument.

`src/Statements.lean`, lines 7–20 (this file imports only mathlib):
```lean
def RiemannZetaZerosOnLine : Prop :=
  ∀ s : ℂ, riemannZeta s = 0 → (¬∃ n : ℕ, s = -2 * ((n : ℂ) + 1)) → s ≠ 1 → s.re = 1 / 2

def DirichletLNonvanishingRightOfHalf : Prop :=
  ∀ (N : ℕ) [NeZero N] (χ : DirichletCharacter ℂ N) (s : ℂ),
    1 / 2 < s.re → (χ ≠ 1 ∨ s ≠ 1) → DirichletCharacter.LFunction χ s ≠ 0

def DirichletLZerosOnLine : Prop :=
  ∀ (N : ℕ) [NeZero N] (χ : DirichletCharacter ℂ N) (s : ℂ),
    0 < s.re → s.re < 1 → DirichletCharacter.LFunction χ s = 0 → s.re = 1 / 2

def PrimitiveDirichletLZerosOnLine : Prop :=
  ∀ (N : ℕ) [NeZero N] (χ : DirichletCharacter ℂ N), χ.IsPrimitive →
    ∀ s : ℂ, 0 < s.re → s.re < 1 → DirichletCharacter.LFunction χ s = 0 → s.re = 1 / 2
```
- **Mathlib's `RiemannHypothesis` is used directly** by `riemannHypothesis`. I found no local definition of `RiemannHypothesis`, `riemannZeta` or `LFunction`.
- `RiemannZetaZerosOnLine` has the same content as mathlib's text, and `riemannZeta_eq_zero_re` is proved by `riemannHypothesis` itself.
- I could not check it against mathlib's source. I found no mathlib copy in this repo or at the usual places in `gln` and `math`. A docstring in `comparator/FormalConjecturesChallenge.lean` quotes an equivalent form.

## 4. Search for gaps and shortcuts
I searched all 826 Lean files. `src/Main.lean` reaches 806 of them (477,230 lines) through its imports.

- **`sorry`:** 7 in code, none imported by Main. They are at `Challenge.lean` lines 8, 11, 14, 17, 20 and `comparator/FormalConjecturesChallenge.lean` lines 84, 108. Both files deliberately state theorems without proof. One more mention is in a comment.
- **`axiom`:** 0 declarations; 5 mentions in comments or strings
- **`admit`:** 0 in code; 17 in comments or strings
- **`opaque`:** 0 in code; 2 in comments or strings
- **No occurrences at all:** `native_decide`, `ofReduceBool`, `unsafe`, `implemented_by`, `extern`, `debug.skipKernelTC`, `sorryAx`, `run_cmd`, `elab`, `csimp`
- **`#print axioms`:** 5, all in `scripts/PrintAxioms.lean`, not imported by Main
- **Custom syntax:** 3 `syntax` and 3 `macro_rules`, for the tactics `scale_arith`, `scale_split` and `scale_grind` (`src/New/Reduction/Data/Magnitudes.lean`, lines 191–237). They expand to ordinary tactics such as `linarith` and `grind`.
- **Notation:** 1, a local `facIdele` (`src/Lib/Weil/MixedModel/SchwartzBruhat.lean:240`). None of these redefines a standard name.
- **Assuming the result:** in `src`, one hypothesis has the form of a target statement: `variable (h : DirichletLNonvanishingRightOfHalf)` at `src/New/Main.lean:28`. `src/Main.lean` supplies it with the theorem `New.grh`, so it is not left open. I found no instance mentioning `riemannZeta` or `LFunction`.
- **Structures on the main path:** `New.Parameters` and `New.Data` hold numerical, prime, field and sparsity conditions. None of their fields mentions zeros of L-functions. `New.eventually_exists_data` states that such data exist for all large x.

**The main gap in this check is Tau Ceti.** 563 of the 806 files import it directly, through 1,059 different modules, including the last step from GRH to RH. Its code was not on the computer, so a `sorry` or axiom there would not show up in my search.

## 5. Proof chain, from the top down
**Level 0–1**
- `riemannHypothesis` ← `New.zeta_zeros_on_line` (`src/New/Main.lean:44`). It applies the character modulo 1, and uses `TauCeti.riemannHypothesis_iff_mem_Ioo`.
- ← `New.zeros_on_line` (`src/New/Main.lean:35`). The functional equation reflects zeros, so a zero-free right half gives the critical line.
- ← `New.grh` (`src/New/Reduction/OneSidedBound.lean:174`): `theorem grh : DirichletLNonvanishingRightOfHalf`

**Level 2: what `grh` uses**

One-sided criterion, `src/New/Reduction/Zeros/Criterion.lean:114`. An upper bound on the prime remainder excludes zeros:
```lean
theorem New.LFunction_ne_zero_of_primeRemainder_le {q₀ : ℕ} [NeZero q₀] (hq₀ : 8 ∣ q₀) {d₀ : ℕ}
    (hd₀_mod : d₀ % 8 = 7) (hd₀_cop : d₀.Coprime q₀) {β : ℝ} (hβ : 1 / 2 < β)
    (h_bound : ∀ d : Primes, (d : ℕ) ≡ d₀ [MOD q₀] →
      ∃ A : ℝ, ∀ᶠ x : ℝ in atTop, primeRemainder d q₀ x ≤ A * x ^ (β - 1))
    (ψ : DirichletCharacter ℂ q₀) {ρ : ℂ} (hρ_ne : ρ ≠ 1) (hρ_re : β < ρ.re) :
    ψ.LFunction ρ ≠ 0
```
One-sided bound, `src/New/Reduction/OneSidedBound.lean:137`:
```lean
theorem eventually_primeRemainder_le_mul_rpow {q₀ : ℕ} [NeZero q₀] (hq₀ : 18480 ∣ q₀) {d : ℕ}
    [hd_prime : Fact d.Prime] (hd : d ≡ q₀ / 2 - 1 [MOD q₀]) {ε : ℝ} (hε : 0 < ε) :
    ∀ᶠ y : ℝ in atTop, primeRemainder d q₀ y ≤ (128 * q₀.totient + 32) * y ^ (-1 / 2 + ε)
```
Prime remainder, `src/New/Reduction/Zeros/PrimeError.lean:77`:
```lean
def primeRemainder [NeZero q] (x : ℝ) : ℝ :=
  lambdaKSum d q 0 x - lambdaKSum d q 1 x - x.log / φ q - re (logDerivMean d q 1)
```

**Level 3: what the bound uses**

Main inequality, `src/New/Reduction/MainInequality.lean:136`:
```lean
theorem star_inequality {P : Parameters} (D : Data P) :
    D.m * D.totalRemainder ≤ D.f * D.a * D.logB ^ 5
```
- `totalRemainder_eq` (`src/New/Reduction/PrimeSums.lean:183`) rewrites the total remainder in terms of `primeRemainder`.
- `eventually_abs_primeRemainder_exp_le_inv_pow` (`src/New/Reduction/Zeros/PrimeNumberTheorem.lean:74`) is a prime number theorem bound, deduced from Tau Ceti.

**Level 4: the three theorems behind the main inequality**
- **A, short forms:** `span_short_integralRamified_eq_top` and `indexLe_normalizedPoincare` (`src/New/Reduction/ShortAndEnough.lean:192` and `:318`). Integral forms with small size and index exist.
- **B, enough forms:** `enough_forms` (same file, `:366`). A few translates span almost the whole target space.
- **C, integral forms are long** (`src/New/Determinant/Twist/LongForms.lean:324`), where `y` is an independent family of n target forms:
```lean
theorem integral_forms_long (hn : (1 - 4 / D.b ^ 2) * D.targetDim ≤ n)
    (hδ : D.targetLattice.IndexLe y δ) (hc : D.targetLattice.CovolumeLe y c) :
    D.targetDim * (D.mainAmount - 3 * (D.f * D.a * D.logB ^ 4)) ≤ c + 2 * δ
```
A and B bound the determinant from above and C bounds it from below. The large main term cancels, which leaves the bound on the remainder.

**Useful for visualization**
- `GUIDE.md` (reading order, glossary, size table), `INDEX.md` (theorem tables with sources), `CONTENTS.md` (every file with its title), `docs/references.bib`
- Two Comparator setups: `comparator.json` and `comparator/formal-conjectures.json`. Each permits only `propext`, `Quot.sound` and `Classical.choice`.
- There is no PDF, blueprint or ready-made dependency graph on `main`. The module graph can be built from the import lines; my scan already did this.
- `INDEX.md` says the prime number theorem proof is in two `Lib/Analytic/PrimeNumberTheorem` files that Main no longer imports, so use the imports for any graph, not that table.

## 6. What can be drawn or animated
**Concrete enough to compute**
- Zeros in the critical strip, and the reflection s → 1 − s̄ behind `zeros_on_line`
- The prime weight Λ(n)(1 − (n/d)) for n ≡ 1 mod q, and the remainder `primeRemainder` plotted against its bound. The theorem only covers sufficiently large x, so a plot illustrates it and does not test it.
- The criterion: a zero to the right of β forces the remainder above the allowed curve
- The two-cutoff step, and the places that are ≡ ±1 mod q₀ with their two weights
- The logic and module graphs, zoomable from the final theorem down

**Suitable as schematics only**
- Gram determinant as a volume, squeezed between Theorems A/B and C (small toy lattices could be computed)
- The chain of m theta lifts from Y₀ to Y_m, and the grid paths that change one square at a time
- The admissible scales are far too large to compute: for example, (log b)^100 ≤ x and x^1000 ≤ x₁

## What I did and did not check
- **Read:** the README, statements, main files, `OneSidedBound`, most of `MainInequality`, and key statements and definitions in `Criterion`, `PrimeError`, `PrimeSums`, `ShortAndEnough`, `LongForms`, `TwistedLattice` and `AdmissibleData`; most of `GUIDE.md`, and the start of `INDEX.md`
- **Only searched:** all other Lean files, including nearly all of `Lib`. My script separates comments from code approximately. I listed the typeclasses but did not audit each one.
- **Not checked:** compilation, axioms used, Tau Ceti and mathlib source, the CI or Comparator results, the other branches, and the mathematics itself
## Corrections
A recount by script found three wrong line totals in the layout table. File counts and everything else match.

- `src/New/Congruences`: **36,259** lines (I wrote 35,699)
- `src/New/Determinant`: **22,629** lines (I wrote 22,229)
- `src/New/Spanning`: **59,791** lines (I wrote 59,831)

I also left out the total for `src/Lib`: 497 files, 286,077 lines. None of the findings change.
