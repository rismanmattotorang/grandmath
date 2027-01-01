<h1 align="center">
  <picture>
    <source media="(max-width: 640px)" srcset="assets/readme/hero-narrow.svg">
    <img src="assets/readme/hero.svg" width="100%" alt="GrandMath. Relearn mathematics by watching it move.">
  </picture>
</h1>

**GrandMath is a code editor for relearning mathematics.** You open a formal definition, written in [Lean](https://lean-lang.org), and see it drawn and animated beside the code. It is being built on [Zed](https://zed.dev), in Rust.

> [!NOTE]
> GrandMath is in its design phase. There is nothing to install yet, and everything below describes what is being built.

<p align="center">
  <a href="#the-idea"><b>The idea</b></a> &nbsp;·&nbsp;
  <a href="#how-a-definition-becomes-an-animation"><b>How it works</b></a> &nbsp;·&nbsp;
  <a href="#what-we-are-building"><b>What we are building</b></a> &nbsp;·&nbsp;
  <a href="#first-libraries"><b>First libraries</b></a> &nbsp;·&nbsp;
  <a href="brand/README.md"><b>Brand</b></a>
</p>

## The idea

Much of mathematics is easier to grasp as a picture that moves than as a page of symbols. Lean adds something a textbook can't: its definitions are exact enough for a program to read, and its proofs are checked by the computer.

GrandMath puts the two side by side. Here the definition squares a complex number, and the panel shows what that does to a whole grid of them.

<picture>
  <source media="(max-width: 640px)" srcset="assets/readme/concept-narrow.svg">
  <img src="assets/readme/concept.svg" width="100%" alt="Design concept of the GrandMath window: a Lean definition of squaring in the editor, beside a picture of the plane being squared.">
</picture>

## How a definition becomes an animation

Every animation starts from Lean and passes through one scene file. Two views draw that file: a native one in Rust, inside the editor, and a web one in React.

If you have Rust code but no Lean yet, [Charon](https://github.com/AeneasVerif/charon) and [Aeneas](https://github.com/AeneasVerif/aeneas) translate it into Lean functions. You add the specifications and proofs, and it joins the same route.

<picture>
  <source media="(max-width: 640px) and (prefers-color-scheme: dark)" srcset="assets/readme/routes-narrow-dark.svg">
  <source media="(max-width: 640px)" srcset="assets/readme/routes-narrow-light.svg">
  <source media="(prefers-color-scheme: dark)" srcset="assets/readme/routes-dark.svg">
  <img src="assets/readme/routes-light.svg" width="100%" alt="Two routes to an animation. Lean definitions become a JSON scene, which Rust draws natively and React draws for the web. Rust code reaches Lean first, through Charon and Aeneas.">
</picture>

<sub>The code in these pictures is illustrative. The scene format is still being specified.</sub>

## What we are building

| | |
|---|---|
| **A focused editor** | Zed's editor, reduced to what mathematics needs, with Lean and Rust as the main languages. |
| **Animation beside the code** | Curves, grids, graphs and charts that you can play, pause and scrub, without leaving the window. |
| **Libraries you can add** | Clone a Lean repository from GitHub, fetch its updates, and add more of your own. |
| **AI that writes Lean** | Connect Claude, OpenAI or OpenRouter with your own key. Ask for a definition, then see it drawn. |
| **Use of your hardware** | CPU and GPU first, with a path to other accelerators. |

## First libraries

GrandMath starts with two public collections of Lean code. Both are large, recent, and released under Apache 2.0.

| Library | What it holds |
|---|---|
| [openai/math](https://github.com/openai/math) | 821 manuscripts in 386 families, produced by an OpenAI model. Its authors say about 42% of the top-line results are formalized in Lean, and that some of the rest could have issues. |
| [constantterm/gln](https://github.com/constantterm/gln) | About 129,000 Lean files on the Langlands programme for GL<sub>n</sub> and related topics, published anonymously. |

Counts are from late December 2026. The results are their authors' claims, and GrandMath has not checked them independently.

## Credits and licence

GrandMath is made by the Gaussian R&D Team at [Gaussian.id](https://gaussian.id).

It builds on the work of the [Zed](https://github.com/zed-industries/zed), [Lean](https://github.com/leanprover/lean4), [Mathlib](https://github.com/leanprover-community/mathlib4), [Charon](https://github.com/AeneasVerif/charon) and [Aeneas](https://github.com/AeneasVerif/aeneas) projects. It is independent of them and not endorsed by any of them.

GrandMath's own source code is released under the [MIT License](LICENSE). The desktop app links Zed crates licensed under GPL-3.0-or-later, so the built app is distributed as a whole under GPL-3.0-or-later. The React package, the command-line tool and the library crates link none of those crates and are MIT. [LICENSING.md](LICENSING.md) sets this out part by part.
