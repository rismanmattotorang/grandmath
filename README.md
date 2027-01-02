<h1 align="center">
  <picture>
    <source media="(max-width: 640px)" srcset="assets/readme/hero-narrow.svg">
    <img src="assets/readme/hero.svg" width="100%" alt="GrandMath. Relearn mathematics by watching it move.">
  </picture>
</h1>

**GrandMath is an open-source editor for relearning mathematics.** An idea is first a picture that moves, then a number you can change, then a statement in [Lean](https://lean-lang.org) that a computer can check. An AI tutor helps, and it runs on your own computer.

<p align="center">
  <a href="https://rismanmattotorang.github.io/grandmath/studio/"><b>Try it in the browser</b></a> &nbsp;·&nbsp;
  <a href="docs/guide/install.md"><b>Install</b></a> &nbsp;·&nbsp;
  <a href="docs/guide/README.md"><b>User guide</b></a> &nbsp;·&nbsp;
  <a href="paper/grandmath.pdf"><b>Paper</b></a> &nbsp;·&nbsp;
  <a href="https://rismanmattotorang.github.io/grandmath/"><b>Website</b></a>
</p>

## Learn by changing something

Every topic has a picture, a number to change, a question to answer before you see the answer, and a proof to try. What you learned comes back for review at the right time.

<img src="docs/guide/images/lesson.webp" width="100%" alt="A lesson about arithmetic on a clock, with sliders for the hours and the factor, a question, and the statement in Lean.">

| Path | From | To |
|---|---|---|
| **From common divisors to reciprocity** | Euclid's algorithm | a theorem of the Langlands programme, as written in Lean |
| **The colours of the plane** | a puzzle about a party | how many colours the plane needs |
| **The Riemann hypothesis** | a number that turns the plane | the statement in Lean, and the plan of a proof |

## The code is right beside it

Put the cursor on a Lean definition and choose **Animate**. Give a function your own input and watch its calls. Add a library from GitHub, walk through its map, and read the goal inside any proof.

<img src="docs/guide/images/calls.webp" width="100%" alt="A recursive Lean function in the editor, beside a tree of its calls for the input 3.">

**See what a theorem rests on.** The [graph](docs/guide/graph.md) of a library shows what belongs to a theorem and the shortest way from it down to a definition.

<img src="docs/guide/images/graph.webp" width="100%" alt="What Lean's own library rests on: circles in six groups of colour, joined by arrows, with names such as Nat, List and Ordering.">

Starting from Rust? [Charon](https://github.com/AeneasVerif/charon) and [Aeneas](https://github.com/AeneasVerif/aeneas) translate a function into Lean, so that you can prove something about it.

<picture>
  <source media="(max-width: 640px) and (prefers-color-scheme: dark)" srcset="assets/readme/routes-narrow-dark.svg">
  <source media="(max-width: 640px)" srcset="assets/readme/routes-narrow-light.svg">
  <source media="(prefers-color-scheme: dark)" srcset="assets/readme/routes-dark.svg">
  <img src="assets/readme/routes-light.svg" width="100%" alt="Two routes to an animation. Lean definitions become a JSON scene, which Rust draws natively and React draws for the web. Rust code reaches Lean first, through Charon and Aeneas.">
</picture>

## An assistant that has to prove it

Ask it anything, and go on from its answer. It also explains, finds, animates, tests a guess and finishes proofs. A model can be wrong and sound sure, so here a proof counts only after a fresh Lean process has accepted it.

<picture>
  <source media="(max-width: 640px) and (prefers-color-scheme: dark)" srcset="assets/readme/assistant-narrow-dark.svg">
  <source media="(max-width: 640px)" srcset="assets/readme/assistant-narrow-light.svg">
  <source media="(prefers-color-scheme: dark)" srcset="assets/readme/assistant-dark.svg">
  <img src="assets/readme/assistant-light.svg" width="100%" alt="What happens to a question: you ask, code looks it up in a graph of the library, Lean's tactics try, a model answers on your computer or in the cloud, and Lean checks.">
</picture>

### Your computer first. The cloud if you choose.

| | Local AI, the default | Cloud AI |
|---|---|---|
| **Runs** | on your processor, or on a card from NVIDIA, AMD, Intel or Apple | at Claude, OpenAI, DeepSeek or OpenRouter |
| **Needs** | a model of 2.5 GB, downloaded once | your own key, kept in the system's keychain |
| **Costs** | nothing | each request, shown with the answer |
| **Your questions** | stay on your computer | go to the provider you chose |

GrandMath lists only models that fit your computer, and recommends one. It never changes from local to cloud by itself.

<img src="docs/guide/images/local.webp" width="100%" alt="The list of local models that suit this computer, with Qwen3 4B in use.">

### Measured

With Qwen3 4B on four cores of a cloud processor, on tasks kept apart while GrandMath was built:

| Task | Result | Half took at most |
|---|---|---|
| Prove a theorem | 18 of 20, all by Lean's tactics before a model was asked | 4 seconds |
| Find a declaration from a question in words | 15 of 20 | 31 seconds |
| The model alone, without tactics, on the first six theorems | 0 of 6 | 4 minutes |

[Data](research/data), [notes](research/hybrid-ai.md) and [paper](paper/grandmath.pdf) are public. Cloud models and graphics cards have not been measured yet, and no study with learners has been made.

## Start

Packages for macOS, Windows and Linux are on the [releases page](https://github.com/rismanmattotorang/grandmath/releases). They are not signed yet, so macOS and Windows ask before they open GrandMath for the first time. To build it yourself:

```sh
git clone https://github.com/rismanmattotorang/grandmath.git && cd grandmath
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.132 --locked
npm ci && npm run build
cd desktop && cargo run --release
```

[Install](docs/guide/install.md) lists what each system needs. Then read [Learn](docs/guide/learn.md).

## For teachers and researchers

- **In class:** every lesson opens in a browser. [Studio](docs/guide/studio.md) also draws new scenes, by hand or from Lean, and saves each as one file.
- **In a seminar:** open [openai/math](https://github.com/openai/math), [gln](https://github.com/constantterm/gln) or [riemann-hypothesis](https://github.com/leanprover-community/riemann-hypothesis). Together they hold more than 480,000 Lean files. Their results are claims of their authors, and GrandMath says so until you check one.
- **In a program:** [`grandmath-cli`](docs/guide/command-line.md) does the same without a window, and serves a library and Lean to other agents through the Model Context Protocol.

## How it is built

One scene file is the centre. Everything below it reads code and makes scenes; everything above it draws them. Only the desktop app depends on [Zed](https://zed.dev), so the rest also works without the editor.

<picture>
  <source media="(max-width: 640px) and (prefers-color-scheme: dark)" srcset="assets/readme/architecture-narrow-dark.svg">
  <source media="(max-width: 640px)" srcset="assets/readme/architecture-narrow-light.svg">
  <source media="(prefers-color-scheme: dark)" srcset="assets/readme/architecture-dark.svg">
  <img src="assets/readme/architecture-light.svg" width="100%" alt="Architecture in layers. Libraries are read by the index, the Lean extractor and the Rust to Lean translator. Lessons, templates and the assistant turn them into scenes, with local models and a proof gate. One scene file feeds the native view, the web view and Studio.">
</picture>

[SPECS.md](SPECS.md) gives every component, format and limit. Key decisions are backed by theorems checked in Lean, in [`proofs/`](proofs), or by measurements, in [`research/`](research). To contribute, start with [CLAUDE.md](CLAUDE.md).

## Credits and licence

GrandMath is made by the Gaussian AI R&D Team at [Gaussian.id](https://gaussian.id).

Its local engine, Smiley Core, the idea of an ontology beside a graph, and the code that groups, walks, draws and exports the graph come from [Nafs-Aql](https://github.com/rismanmattotorang/nafsaql). It builds on [Zed](https://github.com/zed-industries/zed), [Lean](https://github.com/leanprover/lean4), [Mathlib](https://github.com/leanprover-community/mathlib4), [Charon](https://github.com/AeneasVerif/charon), [Aeneas](https://github.com/AeneasVerif/aeneas) and [llama.cpp](https://github.com/ggml-org/llama.cpp), and on models by the Qwen team and others. It is independent of them and not endorsed by any of them.

GrandMath's own source code is released under the [MIT License](LICENSE), and Smiley Core under Apache-2.0. The desktop app links Zed crates licensed under GPL-3.0-or-later, so the built app is distributed as a whole under GPL-3.0-or-later. The React package, the command-line tool and the library crates link none of those crates. [LICENSING.md](LICENSING.md) sets this out part by part.
