# Handoff

For whoever continues this work, with or without the earlier conversations. Everything needed is in this repository. Update this file with every push. It is public: no names, mail addresses, accounts, keys or paths of anyone's computer.

*Last update: 2 January 2027. Pull request 9 (phases 3 to 5) and then 10 (Hybrid AI, documents) are merged when their last packages are built; no check has failed on their newest commits. The branch `claude/project-thread-exqubv` adds open questions, and a graph that can be analysed, drawn and exported, with code from Nafs-Aql.*

**Unfinished at this push.** The graph (`GM-KG-8` to `GM-KG-11`: `gm_graph`, `desktop/gm_panel/src/graph.rs`, `index picture`, `docs/guide/graph.md`) is written, and its tests and window check (`check_atlas.py`) passed on Linux. Not tried: the save dialog, a library with more than 2,600 modules in the window, macOS and Windows by hand. Local AI on open questions, guesses and animations is only partly measured, and no number for it is published. Next: merge 9, 10 and 11 in this order when green, look at the website, update the owner's clone and clean it.

## Start here

1. Read `CLAUDE.md` (rules), `SPECS.md` sections 2, 3 and 13, and `ROADMAP.md`. Then this file.
2. See which pull requests are open. Number 9 comes before number 10, and number 10 before the branch `claude/project-thread-exqubv`, because each contains the one before. Work on the newest. A push starts the slow macOS checks again, so push to an open request only when it needs a change.
3. Look at the checks of the last commit. Fix what is red first.
4. Go on with "In progress", then "Left to do", in order.

## The task, in the owner's words

- "Assess the last state and progress of development and continue to complete all Phases and tasks till all pushed to Github."
- "Continue to complete the development till all pushed to Github. Align all threads to complete development."
- "Make sure Riemann-Hypothesis, GLN and OpenAI Lean codes are included."

## Decisions and standing rules

- Phases 0 to 2 are in `main` (pull requests 1 to 8). Phases 3 to 5 may be merged once they are complete and every check is green (the owner, 1 January 2027).
- Each phase is swept, then merged when every check is green.
- Push often, also unfinished work, and say in this file what is unfinished. Never force-push.
- The owner's local clone of `grandmath` should follow `main` at the end. The clones of the three Lean libraries next to it are never written to (rule 8).
- Nivo is the charting library. Palantir's website is the bar for the quality of ours.
- Messages to the owner are short, in full sentences, and lead with the result.
- Commit messages end with the lines for co-author and session that the tool gives.

## Done

- **Phase 2:** repositories, index, extractor, Atlas with a zooming map, Lean in the editor, scenes from declarations.
- **The three Lean libraries:** `crates/gm_repos/src/first.toml` lists riemann-hypothesis, gln and openai-math at fixed commits. The Atlas downloads them on demand. Each has a lesson that reads its main theorem. What was read of the first one is in `research/riemann-hypothesis.md`.
- **React stage** (`packages/stage`) with Nivo, react-three-fiber and KaTeX, and **Studio** in a browser (`apps/studio`).
- **`gm_compute`:** sums of waves on the processor or the graphics card with equal bits, through `wgpu`. This replaces CubeCL of the plan (D23).
- **`gm_explore`:** 32 lessons as functions of numbers. `grandmath-cli explore`.
- **`gm_learn`** and `lessons/*.toml`: three paths, 32 exercises whose solutions pass the real gate, reviews by SM-2. **`gm_wasm`** brings both to Studio, which shows paths, sliders, reviews, hints and solutions.
- **`gm_ai`, `gm_verify`:** every use case A1 to A14 and the gate, on the command line (`grandmath-cli ai`). Tested with a scripted model only.

- **Paths, sliders, exercises and reviews in the desktop app** (`gm_panel`: `learner.rs`, `study.rs`, `exercise.rs`, `stage.rs`, `atlas.rs`). `check_lessons.py` opens a path, a topic and moves a slider; `check_atlas.py` opens an exercise, sees `sorry` refused and a proof accepted by Lean.

- **The editor around code**, `desktop/grandmath/src/parts.rs`: files, find, go to file, line and name, command palette, terminal, problems and a settings file, all from Zed. `desktop/check_editor.py` uses them by keyboard.

- **The assistant in the app**, `desktop/gm_panel/src/assistant/`: ten jobs, the first of them an open question with follow-ups (`mod.rs`, `view.rs`), the work on a thread of its own (`ask.rs`), provider, model, key and notice (`setup.rs`), formulas between words (`prose.rs`), and in a lesson a hint for the learner's attempt and "explain it in your own words" (`study.rs`). `gm_desk` gives it an index and templates, also for `grandmath-cli ai draw`. `desktop/check_assistant.py` plays it in a real window with answers from a file (`GRANDMATH_AI_REPLIES`, debug builds only): notice, key, explanation, stop, a proof into the file and one undo, an animation and a change, hint, explaining back.

## In progress

Phase 5. Packages for three systems (`packages.yml`, `desktop/package.py`), our own updater (`gm_update`) and the accessibility audit are pushed; their first runs on GitHub have to be read. 

Of the window, a screen reader still finds six buttons without a name in the tab bar. They are Zed's. No person who uses a screen reader has tried the app.

## Left to do

1. **The assistant.** Every kind of answer was looked at in a window, in light or dark, with scripted answers. "What changed" (`gm_panel/src/changes.rs`, a button on a library that was updated) works without a key; the step "Say what it means" was not played in a window.
2. **`desktop/gm_web_host`** is built and used (`gm_panel/src/web_stage.rs`). On Linux it was played in a window and in Chromium. On macOS a job plays a lesson in a webview; nobody has looked at that tab yet. On Windows it only passes the type check.
3. **`apps/studio/src-tauri`** is built: Studio in a window of its own, with a scene named at the start and a command to save a scene. `check_app.py` looks at it on Linux.
4. **`crates/gm_rust2lean`** is built, with `desktop/gm_panel/src/rust.rs`, `grandmath-cli rust` and `spec/rust_to_lean.py`. The real Charon and Aeneas were run here on Linux. That Lean accepts the translation is checked only in the job `rust-to-lean`, because Mathlib's files cannot be downloaded in every sandbox. Open: running a translated function on sample numbers (`T-recursion`).
5. **The scene editor** is built (`apps/studio/src/Editor.tsx`, `edit.ts`), with unit tests and `test/editor.e2e.mjs` in a real browser.
6. **Phase 5:** done. The PJRT experiment gave equal bits and no gain on a processor (`research/pjrt_experiment.py`), so no such backend ships. `desktop/zed_bump.py` moves the Zed commit. Nobody has tried a TPU, or a real graphics card on Linux.
7. **Documents:** `SPECS.md`, `ROADMAP.md`, `CLAUDE.md` and `LICENSING.md` match the app as built (1 January 2027). README, website, film and paper belong to the Hybrid AI work.
8. **Gates G3 to G5**, a true title and description for pull request 9, all checks green, then merge; the owner agreed to this on 1 January 2027.

### After the last phase

From number 2 on this belongs to the work on Hybrid AI (models on the learner's own computer), which has a branch of its own built on this one.

1. A final sweep from end to end: root causes first, then symptoms.
2. New screenshots for the README, the website and the paper. All documents revised to match the app as built.
3. A short film that introduces GrandMath for teaching and research.
4. The README as a landing page with pictures, diagrams and links to the documents. The film is on the website only (the owner, 2 January 2027).
5. A website on GitHub Pages. There is no Pages workflow on `main` yet.
6. The paper: no development roadmap, the design and features as they are, ready to publish, with further research and development.

### What needs the owner or other people

Keys for the AI providers, so no real model has answered yet. Signing for Apple and Windows. Five learners for the test of gate G4. Runs on Windows and on a real graphics card under Linux. Building one of the three libraries with Lean, which takes hours and many gigabytes. The status `comparator-checked` is not built.

## Running the checks

The commands are in `CLAUDE.md`. Besides:

```sh
rustup target add wasm32-unknown-unknown       # gm_wasm
cargo install wasm-bindgen-cli --version 0.2.132 --locked
npm ci && npm run build                        # Studio, in apps/studio/dist
node apps/studio/pictures.mjs <dist> '<jobs>'  # pictures of Studio, usage in the file
GRANDMATH_REQUIRE_LEAN=1 cargo test -p gm_verify --test exercises   # needs Lean 4.34.1 and bubblewrap
```

- Where `release.lean-lang.org` is blocked: download `lean-4.34.1-linux.tar.zst` from the releases of `leanprover/lean4` on GitHub, unpack it, and run `elan toolchain link leanprover/lean4:v4.34.1 <folder>`. Put the folder's `bin` before `~/.elan/bin` on the search path.
- `GRANDMATH_REQUIRE_LEAN=1` also needs `lake build` in `proofs/` first.
- Look at every picture that a change touches, in light and dark. Most faults of the lessons were only visible there.
- Full test runs are slow. While fixing, run only what failed. Run everything once before a merge.
- The first desktop build needs about 13 GB and, on 4 cores, 5 minutes or more.
