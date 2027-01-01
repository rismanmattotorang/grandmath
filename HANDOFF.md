# Handoff

For whoever continues this work, with or without the earlier conversations. Everything needed is in this repository. Update this file with every push. It is public: no names, mail addresses, accounts, keys or paths of anyone's computer.

*Last update: 1 January 2027, 15:25 UTC. The app compiles again; paths and sliders work in a real window.*

## Start here

1. Read `CLAUDE.md` (rules), `SPECS.md` sections 2, 3 and 13, and `ROADMAP.md`. Then this file.
2. Work on branch `claude/project-thread-qxmuaa`. It is [pull request 9](https://github.com/rismanmattotorang/grandmath/pull/9) into `main`. If a new account may only push to another branch, start that branch from this one and open a new pull request that replaces number 9.
3. Look at the checks of the last commit. Fix what is red first.
4. Go on with "In progress", then "Left to do", in order.

## The task, in the owner's words

- "Assess the last state and progress of development and continue to complete all Phases and tasks till all pushed to Github."
- "Continue to complete the development till all pushed to Github. Align all threads to complete development."
- "Make sure Riemann-Hypothesis, GLN and OpenAI Lean codes are included."

## Decisions and standing rules

- Phases 0 to 2 are in `main` (pull requests 1 to 8). **Ask the owner before merging phases 3 to 5**, each time. Merging is theirs to approve.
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
- **`gm_compute`:** sums of waves on the processor or the graphics card with equal bits, through `wgpu`. This replaces CubeCL of the specification; the decision is not written in `SPECS.md` yet.
- **`gm_explore`:** 32 lessons as functions of numbers. `grandmath-cli explore`.
- **`gm_learn`** and `lessons/*.toml`: three paths, 32 exercises whose solutions pass the real gate, reviews by SM-2. **`gm_wasm`** brings both to Studio, which shows paths, sliders, reviews, hints and solutions.
- **`gm_ai`, `gm_verify`:** every use case A1 to A13 and the gate, on the command line (`grandmath-cli ai`). Tested with a scripted model only.

## In progress

Sliders, paths and reviews in the desktop app, in `desktop/gm_panel` (`learner.rs`, `study.rs`, `exercise.rs`, `stage.rs`, `atlas.rs`):

- Done: it compiles. In a real window a path opens from the Atlas, its topic opens with a picture and a column of study, and the slider changes the picture. The core tests pass, with Lean.
- Not tried yet: "Open", "Check", "Hint" and "Show a solution" of an exercise, the answer and its grades, and the "Review" button. Desktop clippy and the desktop tests have not run since the repair.
- Next: put path, slider and exercise into `desktop/check_lessons.py` or `check_atlas.py` (the exercise needs Lean and bubblewrap), then the assistant's panel.

## Left to do

1. **The assistant in the app.** A panel: provider, model, key in the keychain, the notice before the first request, jobs with their steps, usage and a stop button. A crate that fills `gm_ai::Desk` from `gm_index` and `gm_author` (the library and the author; neither is implemented, so `ai draw` has no command), used by the command line too. Exercises get live hints through `gm_ai::cases::Tutor`.
2. **`desktop/gm_web_host`:** the React stage inside the app with `wry`, closed to the network. Linux may open Studio in the browser instead.
3. **`apps/studio/src-tauri`:** Studio as a small app (Tauri 2).
4. **`gm_rust2lean`:** Rust through Charon and Aeneas at fixed commits (`GM-R2L-1` to `4`). Report unsupported Rust first.
5. **Scene editor** in Studio (`@xyflow/react`).
6. **Phase 5:** Linux and Windows packages, our own updater, an accessibility audit with tests, long proofs and "what changed" in the app, the PJRT experiment, `xtask zed-bump`.
7. **Documents:** `SPECS.md` (surfaces, `wgpu` instead of CubeCL as a decision row, `gm_explore`, `gm_learn`, `gm_wasm`, and path B, whose proof has no finite checks), the boxes of `ROADMAP.md`, the map in `CLAUDE.md`, `LICENSING.md`, `deny.toml` for the new dependencies, and a CI job that runs the graphics tests with lavapipe.
8. **Gates G3 to G5**, a true title and description for pull request 9, all checks green, then ask the owner to merge.

### After the last phase

1. A final sweep from end to end: root causes first, then symptoms.
2. New screenshots for the README, the website and the paper. All documents revised to match the app as built.
3. A short film that introduces GrandMath for teaching and research.
4. The README as a landing page with pictures, diagrams, the film and links to the documents.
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
