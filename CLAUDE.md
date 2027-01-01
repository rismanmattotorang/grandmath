# Working on GrandMath

GrandMath is a desktop IDE, built from Zed, that turns Lean and Rust code into animations for relearning mathematics. `SPECS.md` is the contract and `ROADMAP.md` is the order of work. `HANDOFF.md` says what is done and what comes next; update it with every push. Read sections 2, 3 and 13 of the specification before writing code, and the section of the component you touch.

## Commands

```sh
# Proofs behind the design (needs elan)
cd proofs && lake build && lake env lean Axioms.lean

# Scenes
python3 spec/check_scene.py spec/examples/euclid-gcd.scene.json 0 600 2300 7450 11000
python3 spec/make_riemann_scene.py spec/examples/riemann-squeeze.scene.json   # needs mpmath

# Paper
cd paper && latexmk -pdf grandmath.tex

# Rust core
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo deny check
cargo test -p gm_compute --features gpu                            # GRANDMATH_REQUIRE_GPU=1 fails without a graphics card
cargo build -p gm_cli && python3 spec/differential.py target/debug/grandmath-cli

# Desktop app. The first build took 5 minutes on 4 cores and needs about 13 GB; Linux packages are in
# .github/workflows/desktop.yml
cd desktop && cargo run
cd desktop && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
cd desktop && python3 check_window.py target/debug/grandmath
cd desktop && python3 check_lessons.py target/debug/grandmath      # Linux: Xvfb, xdotool, ImageMagick
cd desktop && python3 check_editor.py target/debug/grandmath       # the same
cd desktop && python3 check_atlas.py target/debug/grandmath        # the same, and Lean 4.34.1 on the search path for the Lens
cd desktop && python3 check_assistant.py target/debug/grandmath    # the same, answers from a file
cd desktop && dbus-run-session -- /usr/bin/python3 check_screen_reader.py target/debug/grandmath  # needs at-spi2-core, python3-gi, gir1.2-atspi-2.0
cd desktop && GRANDMATH_MODELS=<folder> python3 check_local.py target/debug/grandmath  # a real local model in the window
cd desktop && python3 check_rust.py target/debug/grandmath         # Rust to Lean, in the window
cd desktop && python3 package.py target/release/grandmath packed GrandMath-linux-x86_64 && python3 check_update.py packed/GrandMath-linux-x86_64.tar.gz
cd desktop && cargo deny --all-features --config deny.toml check advisories
cd desktop && python3 zed_bump.py                                  # shows a move of the Zed version; --write makes it
python3 spec/rust_to_lean.py target/debug/grandmath-cli <tools folder> [--lean]  # downloads Charon and Aeneas
cd apps/studio && npx tauri build                                  # Studio as an app; check_app.py looks at it
python3 research/index_pilots.py target/release/grandmath-cli <name>=<lean folder>...
cd desktop && cargo bench -p gm_native --bench frame                # opens a window

# Website, from docs/guide and site/src, after `npm run build`
node site/build.mjs && node site/check.mjs site/dist         # needs Playwright

# React
npm ci && npm run typecheck && npm test && npm run build
node apps/studio/test/editor.e2e.mjs apps/studio/dist      # needs Playwright, as do hosted.e2e.mjs and a11y.e2e.mjs
```

Lean toolchain: `proofs/lean-toolchain`. Rust toolchain: the one Zed pins, 1.100.0.

## Map

| Path | Content |
|---|---|
| `desktop/grandmath`, `desktop/gm_panel` | The app, a Cargo workspace of its own. The only crates that may link Zed's GPL crates |
| `desktop/gm_native` | Paints scenes with GPUI. No Zed crate |
| `desktop/gm_web_host` | The React stage in a webview, or Studio for the browser. The only crate with `unsafe`. Carries `apps/studio/dist`, so run `npm run build` first |
| `desktop/grandmath/src/parts.rs` | Which parts of Zed a window has |
| `crates/gm_explore`, `crates/gm_learn`, `lessons/` | Lessons as functions of numbers; paths, exercises and reviews |
| `crates/gm_compute` | Sums of waves on the processor or the graphics card, with equal bits |
| `crates/gm_rust2lean`, `crates/gm_update` | Charon and Aeneas; our own updater |
| `crates/gm_wasm` | Sliders, paths and reviews for the browser |
| `crates/gm_desk` | The assistant's index and templates, without a window |
| `desktop/patches/zed` | Changed copies of Zed crates, GPL. Keep this list short |
| `crates/smiley_core` | The engine for local models, from Nafs-Aql, Apache-2.0. Keep its notice |
| `crates/gm_local` | Local AI: model list, downloads, the engine's process. `HANDOFF-HYBRID.md` says what is done |
| `crates/gm_graph` | Graph of a library and mathematical ideas |
| `crates/gm_*` | MIT core, no Zed code, no display needed for tests |
| `packages/stage`, `apps/studio` | React stage and its Tauri shell |
| `lean/gate` | The part of the proof gate that runs in Lean |
| `lean/extractor` | Lean declarations to JSON lines |
| `docs/guide/` | The user guide. The website shows the same text |
| `site/` | The website; `site/DESIGN.md` has the reasons. Published by `.github/workflows/site.yml` |
| `film/`, `assets/film/` | The film and the script that renders it from real lessons and pictures |
| `evals/` | Task set for live runs of the assistant |
| `spec/` | Scene schema, reference evaluator, golden files |
| `proofs/` | Lean proofs of the design theorems |
| `research/` | Scripts and data behind every number in the specification and paper |
| `paper/` | IEEE technical report |
| `brand/` | Logo, icons, palette |

Folders appear as their phase starts.

## Rules

1. **Do not edit Zed.** Link it at the pinned commit. If a patch is unavoidable, follow `GM-SHELL-5`.
2. **Keep licences apart.** Never copy code from a Zed GPL crate into an MIT crate, and never add a Zed dependency to one. See `LICENSING.md`.
3. **A frame is a function of `(scene, tick)`.** No animation state in a renderer, no wall-clock time in an evaluator.
4. **Integers in scenes.** Round down with `div_euclid` or `Math.floor`. Any change to evaluation changes `spec/check_scene.py`, both renderers, the golden files and the Lean model together.
5. **Never overstate a proof.** Use the four statuses in section 8.3. An animation is an illustration. Results in the pilot repositories are claims of those repositories until checked locally.
6. **Repository code, AI output and webview content are untrusted.** Ask before building a repository. Pass arguments as arrays, never through a shell string.
7. **Secrets** live in the system keychain. Never log them or send them to the webview.
8. **The pilots stay untouched.** Do not write into a learner's own clones.
9. **Say what was measured.** A number in a document needs a script in `research/` and its output in `research/data/`.

## Style

- Rust: handle errors with `?` and a typed error per crate; no `unwrap` outside tests; no `unsafe` outside `gm_web_host`, and there with a comment that gives the reason.
- Names are full words. Comments say why, not what.
- TypeScript is strict, without `any`. Validate messages from the host with `zod`.
- User-facing text is plain and short, in sentence case. Diagrams in documents are SVG in the brand style or TikZ. No Mermaid.

## Definition of done

A change is done when it cites the requirement it meets (`GM-…`), has a test that fails without it, passes the commands above, and updates `SPECS.md` if behaviour changed. If a design theorem no longer matches the code, fix the theorem or the code in the same pull request.

## Pull requests

Branch from `main`, one topic per request. State what changed, why, and how it was checked. Say plainly what was not checked.

## When the specification is wrong

It was written before the application existed, so some of it will be. Gather evidence, change `SPECS.md` in the same pull request and add a row to the decision table.
