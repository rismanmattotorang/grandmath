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
  <a href="#architecture"><b>Architecture</b></a> &nbsp;·&nbsp;
  <a href="#roadmap"><b>Roadmap</b></a> &nbsp;·&nbsp;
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

<sub>The code in these pictures is shortened. The full scene format is in [SPECS.md](SPECS.md#5-scene-format-version-1).</sub>

## What we are building

| | |
|---|---|
| **A focused editor** | Zed's editor, reduced to what mathematics needs, with Lean and Rust as the main languages. |
| **Animation beside the code** | Curves, graphs, matrices and charts that you can play, pause and scrub, without leaving the window. 3D scenes open in the web view. |
| **Libraries you can add** | Clone a repository from GitHub, fetch its updates, and add more of your own. |
| **AI that drafts Lean** | Connect Claude, OpenAI or OpenRouter with your own key. A draft counts as proved only after Lean has checked it. |
| **Lessons** | Learning paths that order topics by what they depend on, and bring them back for review. |
| **Use of your hardware** | The processor always works. The GPU is used only where it is measured to be faster. |

## Architecture

The scene file is the centre of the design. Everything below it reads code and makes scenes; everything above it draws them. Only the desktop app depends on Zed, so the rest also works without the editor.

<picture>
  <source media="(max-width: 640px) and (prefers-color-scheme: dark)" srcset="assets/readme/architecture-narrow-dark.svg">
  <source media="(max-width: 640px)" srcset="assets/readme/architecture-narrow-light.svg">
  <source media="(prefers-color-scheme: dark)" srcset="assets/readme/architecture-dark.svg">
  <img src="assets/readme/architecture-light.svg" width="100%" alt="Architecture in layers. Libraries are read by the index, the Lean extractor and the Rust to Lean translator. Authoring turns them into scenes. One scene file feeds the native view, the web view and Studio. The desktop app, built on Zed, holds the native and web views.">
</picture>

[SPECS.md](SPECS.md) gives every component, format and limit. Key decisions are backed by theorems checked in Lean, in [`proofs/`](proofs), or by measurements, in [`research/`](research).

## Roadmap

Each phase ends when its test passes, not on a date.

<picture>
  <source media="(max-width: 640px) and (prefers-color-scheme: dark)" srcset="assets/readme/roadmap-narrow-dark.svg">
  <source media="(max-width: 640px)" srcset="assets/readme/roadmap-narrow-light.svg">
  <source media="(prefers-color-scheme: dark)" srcset="assets/readme/roadmap-dark.svg">
  <img src="assets/readme/roadmap-light.svg" width="100%" alt="Roadmap. Design is under way. Then six phases: foundation, first stage, Lean route, React with AI and devices, Rust with learning, and release.">
</picture>

To help build it, start with [CLAUDE.md](CLAUDE.md) and the [first issues for phase 0](SPECS.md#131-first-issues-for-phase-0).

## First libraries

GrandMath starts with three public collections of Lean code. All are large, recent, and released under Apache 2.0.

| Library | What it holds |
|---|---|
| [openai/math](https://github.com/openai/math) | 821 manuscripts in 386 families, produced by an OpenAI model. Its authors say about 42% of the top-line results are formalized in Lean, and that some of the rest could have issues. |
| [constantterm/gln](https://github.com/constantterm/gln) | About 129,000 Lean files on the Langlands programme for GL<sub>n</sub> and related topics, published anonymously. |
| [leanprover-community/riemann-hypothesis](https://github.com/leanprover-community/riemann-hypothesis) | A Lean proof of the Riemann hypothesis by Levent Alpöge with Claude, released in November 2026 and kept by the Lean community. The Lean FRO and the Mathlib Initiative certified the first release as correct. We have not checked this shorter version ourselves, and found no completed journal review. |

Counts are from late December 2026. GrandMath has not checked any of these results itself.

## Credits and licence

GrandMath is made by the Gaussian R&D Team at [Gaussian.id](https://gaussian.id).

It builds on the work of the [Zed](https://github.com/zed-industries/zed), [Lean](https://github.com/leanprover/lean4), [Mathlib](https://github.com/leanprover-community/mathlib4), [Charon](https://github.com/AeneasVerif/charon) and [Aeneas](https://github.com/AeneasVerif/aeneas) projects. It is independent of them and not endorsed by any of them.

GrandMath's own source code is released under the [MIT License](LICENSE). The desktop app links Zed crates licensed under GPL-3.0-or-later, so the built app is distributed as a whole under GPL-3.0-or-later. The React package, the command-line tool and the library crates link none of those crates and are MIT. [LICENSING.md](LICENSING.md) sets this out part by part.
