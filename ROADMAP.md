# GrandMath roadmap

`SPECS.md` says what GrandMath must do. This file says in which order it is built and how far it is. A box is ticked when the work is on `main` and its check passes.

## The brief

Written from the request of 1 January 2027, and made exact.

1. **Foundations first.** Build in the order of the phases below. Inside a phase, build first what other tasks wait for.
2. **Finish a phase before the next one.** Every task is done, the gate passes, and the sweep is green.
3. **Sweep from the root.** Each sweep runs the whole stack in this order: proofs, scene format, core crates, command line, app, lessons in a real window, packed app. When something fails, find the cause before changing anything, fix the cause, then run the failed part again and the rest after it.
4. **Design as a main task.** Each phase has a design pass on real screenshots, in light and dark, by mouse and by keyboard. Every screen answers three questions without help: what is this, what can I do, what happens next.
5. **The best picture for each idea.** Scenes are our own. Charts use Nivo in the React stage. Another library is added only when it shows something the present ones cannot, and the reason goes into `SPECS.md` section 6.
6. **AI with proof.** The assistant's use cases are in `SPECS.md` section 8. Nothing counts as proved before Lean accepts it.
7. **One source.** A green phase is merged to `main` on GitHub, and the local folder then follows `main`. The two hold the same commit.
8. **Say what is true.** A number has a script, a check has an output, and what was not checked is named.

**What needs the owner:** API keys for the AI providers, and an Apple developer account to sign the Mac app. Work goes on without them; the tests use recorded answers and the app is signed ad hoc.

## Phase 0: foundation

- [x] `gm_scene`: types, checker, integer evaluator, and agreement with the reference on random scenes
- [x] `grandmath-cli scene check` and `scene eval`
- [x] The overlay: Zed linked at one commit, own folders, no requests to Zed
- [x] Licence rules in CI
- [x] **Gate G0** on macOS and Linux

## Phase 1: first stage

- [x] `gm_native`: shapes, arrows, text and formulas
- [x] The Stage: play, pause, scrub, steps, questions, source, by mouse and keyboard
- [x] Lessons: Euclid's algorithm, and the idea of the proof of the Riemann hypothesis
- [x] The Atlas lists the lessons
- [x] Name, colours, font and icon; light and dark themes with checked contrast
- [x] Drawing 2,000 moving nodes within 8.3 ms, measured to the hand-over to the graphics card
- [x] A Mac app to open with a double click, for both kinds of Mac
- [x] **Gate G1**: `desktop/check_lessons.py`, `GM-PERF-1` on a Mac, `GM-PERF-2`

## Phase 2: the Lean route

Root first: the repositories and the index feed everything else here.

- [x] `gm_repos`: registry, clone, attach a local folder read-only, update by verify and swap, prune
- [x] `gm_index`: scan modules and declarations, store them, search, incremental rescan
- [x] `lean/extractor` and `gm_extract`: one build for each toolchain, types, axioms and uses
- [x] `gm_layout`: layers, crossings, clusters that open within a node budget
- [x] `gm_author`: `T-statement`, `T-proof`, `T-recursion`, as functions of typed parameters, and the layout check
- [x] `gm_native` draws `code`, `graph`, `matrix` and `chart`
- [x] Lean in the editor: colours, language server, goals beside the code, abbreviations
- [x] Atlas: libraries, modules and declarations, search, and a map that zooms
- [x] `AnimateDeclaration` from the editor and the Atlas
- [x] The map of the Riemann hypothesis proof (scene C8)
- [x] A recursion with the learner's own inputs, run by Lean
- [x] **Gate G2** and the sweep: `research/index_pilots.py` on the three libraries, `desktop/check_atlas.py` in a real window, and the stopped update in the tests of `gm_repos`

## Phase 3: React, AI, devices

- [x] `packages/stage`: the React renderer, equal to the reference on all golden files
- [x] Charts with Nivo, surfaces with react-three-fiber, formulas with KaTeX
- [x] `gm_web_host`: the React stage inside the app, closed to the network
- [x] `apps/studio`: the same lessons in a small app and in a browser
- [x] `gm_ai` and `gm_verify`: explain, find, draw, finish a proof, behind the proof gate
- [x] The assistant's panels in the app
- [x] `gm_compute`: processor and graphics card, calibrated, with equal results
- [x] Riemann hypothesis scenes C2 and C3 with a slider for the supposed zero
- [x] The rest of the editor around code: files, find, go to, command palette, terminal, problems, settings file
- [x] **Gate G3** and the sweep, with recorded answers. No live model has answered yet; that needs a key

## Phase 4: the Rust route and learning

- [x] `gm_rust2lean`: Rust through Charon and Aeneas to Lean, then to a scene
- [x] Learning paths A, B and C, exercises, and reviews on a schedule
- [x] Tutor, explain back, plan a path, write it in Lean, test a guess, read a claim, prove Rust
- [x] Scene editor
- [x] Riemann hypothesis scenes C1 to C7
- [x] **Gate G4**, the part a program can check: a Rust function becomes a Lean proof and a scene, and the sweep
- [ ] **Gate G4**, the part people must do: five learners finish one path, and what they say is recorded

## Phase 5: release

- [x] Windows and Linux packages, and our own updater
- [ ] Signing for macOS and Windows. It needs accounts with Apple and Microsoft
- [x] `desktop/zed_bump.py`, which moves the Zed version
- [x] Accessibility audit with the interface that screen readers use, on Linux
- [ ] A person who uses a screen reader tries the app
- [x] Long proofs, what changed, and the PJRT experiment
- [x] The final sweep
- [ ] **Gate G5**: signed builds install on three systems. Unsigned ones do, in CI

## Hybrid AI

Phases 6 to 10 follow `research/hybrid-ai-brief.md` and section 15 of the specification. They build on the assistant of phase 3.

## Phase 6: the local engine

- [x] Smiley Core from Nafs-Aql in the workspace, with its licence and notice
- [x] Answers that must fit a schema, tool calls, a limit on thinking
- [x] A process of its own, without a port
- [x] The model list, pinned and hashed, and which of them fit this computer
- [x] Downloads that resume and are checked
- [ ] **Gate G6**: a question is answered with the network switched off

## Phase 7: hybrid providers and settings

- [x] Local AI is the default; DeepSeek beside Claude, OpenAI and OpenRouter
- [x] Short lists of models that are strong at mathematics
- [x] `grandmath-cli ai` and `local` cover every setting
- [x] One settings area in the app, with download, test and removal
- [x] **Gate G7**: a window check goes from a fresh start to an answer, for Local (`check_local.py`, with a real model) and for Cloud with a recorded model (`check_assistant.py`)

## Phase 8: knowledge

- [x] The graph of a library and the list of ideas
- [x] Search for questions and for goals, measured on held-out questions
- [x] Memory of accepted proofs
- [x] Topics, export, analysis and pictures of the graph, with code from Nafs-Aql
- [x] Search by meaning with a small embedding model: tried, and left out (`research/search_by_meaning.py`)
- [x] **Gate G8**: `research/data/graph-search.json` shows the gain, and the assistant uses it

## Phase 9: the local agent

- [x] Looking up before asking, tactics before models, hints for unknown names
- [x] A fresh exchange after a mistake
- [x] Theorems and questions of both task sets with the default model (`research/data/local-evals.txt`)
- [ ] Guesses, storyboards, statements and hints with the default model; the last two need a person who reads them
- [ ] Local against Cloud on the same tasks. Needs the owner's keys
- [ ] **Gate G9** and the sweep

## Phase 10: graphics cards

- [x] `llama-server` as a second engine, with the card's memory and the program's version checked
- [x] Fall back to the processor, and say so
- [ ] **Gate G10**: the same tasks with and without a card. Needs a computer with a graphics card

## After the last phase

Phase 11. New screenshots, the film, the README, the website and the paper are made from the finished app.
