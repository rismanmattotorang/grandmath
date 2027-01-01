# GrandMath technical specification

Version 1.0, 1 January 2027. This file is the contract for development. The reasoning and proofs behind it are in `paper/` and `proofs/`. Rules for working in the repository are in `CLAUDE.md`.

**Must**, **should** and **may** have their usual meanings. Every requirement has an identifier so that an issue, a test or a commit can name it.

## 1. Product

GrandMath is a desktop IDE, built from Zed, for relearning mathematics. A learner opens a topic or a Lean declaration, watches an animated explanation, scrubs it, changes its parameters, then reads and edits the Lean or Rust behind it.

| Id | Capability |
|---|---|
| F1 | Edit Lean and Rust with full language support; edit JavaScript, TypeScript and React scenes |
| F2 | Turn a Lean declaration into a scene and play it inside the IDE |
| F3 | Turn Rust into Lean through Charon and Aeneas, then into a scene |
| F4 | Clone, pin, update and remove Lean and Rust repositories, starting with `gln`, `openai/math` and `riemann-hypothesis` |
| F5 | Explore a library as a zoomable map of modules and declarations |
| F6 | Ask Claude, OpenAI, OpenRouter or a local agent to draft Lean code and scenes, with a proof gate |
| F7 | Follow learning paths that order topics by prerequisite and schedule reviews |
| F8 | Play the same scenes outside the IDE, in GrandMath Studio (Tauri) and in a browser |

Not in version 1: collaboration, calls, cloud accounts, a mobile app, rendering video files, checking whole libraries of this size on a laptop.

## 2. Decisions

"Support" says how far each decision is settled. *Proved* names a Lean theorem in `proofs/`. *Measured* names data in `research/data/`. *Assumed* names the gate in section 12 that settles it.

| Id | Decision | Support |
|---|---|---|
| D1 | Build an **overlay**: our own binary crate links Zed's crates at a pinned commit. Do not edit Zed's tree. | Proved: `overlay_conflict_free`. Measured: 142 of 1,179 upstream commits in three months touched a file an in-tree fork would edit. Measured: the overlay links and opens a window on Linux; macOS and Linux both open the window in CI (gate G0) |
| D2 | A plain Zed extension is not enough for the stage. Offer one only as a launcher for Studio. | Proved: `effect_confined`, applied to extension API 0.8.0, which imports no drawing function |
| D3 | Keep only the dependency closure of the components we need. | Proved: `closure_least`. Measured: 222 to 164 workspace crates |
| D4 | One scene document, two renderers. Numbers are integers, evaluation is integer arithmetic. | Proved: `round_trip`, `enc_injective`, `lerp_bounds` |
| D5 | Scene state is a pure function of the tick. Renderers may not keep animation state. | Proved: `play_eq_seek`, `seq_assoc` |
| D6 | Two extraction tiers: a source scan for the whole library, the Lean environment for what the learner opens. | Measured: the two pilots hold 479,583 modules and 84 million lines |
| D7 | One extractor process per Lean toolchain; JSON is the only boundary. | Measured: `gln` and `openai/math` use Lean 4.34.1, `riemann-hypothesis` and Aeneas use 4.38.0-rc2. Compiled files load only in the version that wrote them |
| D8 | The index computes its own topological order. | Proved: `ranked_acyclic`. Measured: compiled order had 42,026 forward references in `Init`, which refuted our first design |
| D9 | Graphs are drawn through clusters that open within a node budget. | Proved: `lod_invariant`. Measured: the widest layer has 13,672 modules |
| D10 | Rebuild only the reverse closure of what changed, keyed by content hash. | Proved: `incremental_sound` |
| D11 | Repository updates stage, verify, then swap. | Proved: `sync_atomic`, `sync_idempotent`, `sync_rejects` |
| D12 | AI output counts as proved only after the gate in section 8. | Proved: `gate_sound`, given a sound kernel |
| D13 | The processor is always available; a device is used only above a measured size. | Proved: `pick_optimal`, `offload_iff`, `chunked_reduce`. Measured: threads pay above 16,000 to 64,000 nodes |
| D14 | GrandMath code is MIT. The built desktop app is GPL-3.0-or-later. | Licence texts; see `LICENSING.md` |
| D15 | The desktop app is a second Cargo workspace, `desktop/`. | Cargo shares one patch table, one lockfile and one set of features in a workspace. Apart, the MIT crates build in seconds and cannot pick up a Zed crate |
| D16 | Formulas in the native stage are laid out by RaTeX and painted as outlines. | It is written in Rust under MIT and uses KaTeX's metrics and fonts, so the React stage shows the same formula. Checked on fractions, sums, roots, matrices and the symbols that the lessons use |
| D17 | Code owns an agent's workflow: one loop, and tools without a shell or network. | Assumed, G3. See section 8.4 and after |
| D18 | A model writes a storyboard; `gm_author` computes the scene. | Assumed, G3 |
| D19 | In exercises the assistant gives hints before answers. | Assumed, G4 |

## 3. Architecture

```text
 learner
    |
 grandmath (binary, overlay on Zed) ------ gm_panel (stage, atlas, lessons, AI gate)
    |                                          |                 |
 Zed crates, pinned                        gm_native         gm_web_host
 workspace editor project lsp              GPUI painter      webview + React stage
 terminal git agent                            |                 |
                                               +---- scene v1 ---+---- Studio (Tauri), browser
                                                       |
                         gm_author <--- gm_index ---> gm_layout ---> gm_compute
                             |              |
                          gm_ai        gm_extract (one Lean process per toolchain)
                             |              |
                         gm_verify      gm_repos ---- gln, openai/math, any repository
                                            |
                                       gm_rust2lean (Charon, Aeneas)
```

Only the top two boxes may depend on Zed's GPL crates. Everything below them is MIT and works without the IDE.

### 3.1 Crates

| Crate | Responsibility | May depend on | Licence of linked result |
|---|---|---|---|
| `grandmath` | Start-up, menus, settings defaults, brand, panel registration | Zed crates, all `gm_*` | GPL |
| `gm_panel` | Zed `Item` and `Panel` implementations | Zed crates, `gm_native`, `gm_web_host`, core | GPL |
| `gm_scene` | Scene types, validation, integer evaluator, codec | `serde`, `serde_json`, `serde_path_to_error` | MIT |
| `gm_layout` | Layering, ordering, clusters, tree and matrix layout | `gm_scene`, `petgraph` | MIT |
| `gm_index` | Source scanner, import graph, declaration store, search | `gm_scene`, `redb`, `blake3`, `tree-sitter`, `rayon` | MIT |
| `gm_extract` | Runs the Lean extractor, parses its JSON lines | `gm_index`, `tokio` | MIT |
| `gm_rust2lean` | Runs Charon and Aeneas, reports unsupported Rust | `gm_extract` | MIT |
| `gm_repos` | Registry, clone, update, publish, prune | `tokio`, system `git` | MIT |
| `gm_author` | Turns declarations into scenes with templates | `gm_scene`, `gm_layout`, `gm_index` | MIT |
| `gm_ai` | Provider clients, prompts, budgets | `reqwest`, `keyring`, `gm_scene` | MIT |
| `gm_verify` | Proof gate and axiom report | `gm_extract` | MIT |
| `gm_compute` | Backend probe, calibration, dispatch | `rayon`; `cubecl` behind a feature | MIT |
| `gm_native` | Paints a scene with GPUI | `gpui`, `gm_scene`, RaTeX (D16) | MIT |
| `gm_web_host` | Serves and controls the React stage in a webview | `gpui`, `wry`, `gm_scene` | MIT |
| `gm_cli` | `grandmath-cli`: the same functions without a window | core crates | MIT |
| `lean/extractor` | Lean program that prints declarations as JSON lines | Lean core only | MIT |
| `packages/stage` | React renderer `@grandmath/stage` | see section 6.2 | MIT |
| `apps/studio` | Tauri shell around the stage | `packages/stage`, core crates | MIT |

`grandmath`, `gm_panel`, `gm_native` and `gm_web_host` are in `desktop/`, because they link GPUI at Zed's commit. The other crates are in `crates/`.

`GM-ARCH-1` Core crates must not depend on any crate of Zed's repository. `cargo deny` must enforce it.
`GM-ARCH-2` Every core crate must compile and pass its tests without a display.
`GM-ARCH-3` GrandMath must not copy code from Zed's `anthropic`, `open_ai` or `open_router` crates into `gm_ai`. They are GPL.

### 3.2 Versions

| Component | Version on 1 January 2027 |
|---|---|
| Zed | 1.36.0, commit `a83ce67129ca2ba66addf5f5707cd2aa775f9f5b` |
| GPUI | 0.3.0, commit `ae352876787d0f3ec39592b7ba8fc6186eb4700e`, the one Zed pins |
| Rust | 1.100.0, as in Zed's `rust-toolchain.toml` |
| Lean for the pilots | `leanprover/lean4:v4.34.1`; `riemann-hypothesis` uses `v4.38.0-rc2` |
| Lean for Aeneas | `leanprover/lean4:v4.38.0-rc2`, Aeneas `f06cd91e`, Charon at the commit in Aeneas's `charon-pin` |
| wry 0.58, tauri 2.13, wgpu 31.0, cubecl 0.11, petgraph 0.8, redb 5.0, rayon 1.12, blake3 1.8, tree-sitter 0.27 | crates.io |
| react 19.3, motion 15.1, @nivo 0.99, @react-three/fiber 9.8, three 0.188, @xyflow/react 13.1, d3 7.9, katex 0.19, vite 8.4, typescript 7.1, zod 4.6 | npm |

## 4. The shell

### 4.1 Overlay on Zed

`GM-SHELL-1` `desktop/grandmath` must depend on Zed crates by Git URL and the pinned commit. GPUI must resolve to exactly the commit that Zed pins, or GPUI types will not match.
`GM-SHELL-2` `desktop/Cargo.toml` must repeat the entries of Zed's `[patch.crates-io]` table that the app uses, because Cargo ignores patches declared by dependencies. `desktop/Cargo.lock` starts from Zed's own, so that shared dependencies keep the versions Zed tests. Zed's `util` needs the feature `debug-embed`, or a debug build looks for Zed's assets in the folder it runs from.
`GM-SHELL-3` GrandMath must share no folder with an installed Zed. Zed's `APP_NAME` names the data, settings, log and cache folders, so `desktop/patches/zed/paths` changes that constant. `paths::set_custom_data_dir` alone is not enough: on macOS it leaves logs and caches in Zed's folders. It serves the `--data-dir` option, and must then be called before anything else.
`GM-SHELL-4` Start-up follows the order in Zed's `crates/zed/src/main.rs`, leaving out removed components. Logic in `crates/zed/src/zed.rs` is in a binary crate and cannot be imported; GrandMath writes its own `initialize_workspace`. It is written against public interfaces, not copied.
`GM-SHELL-5` If a Zed crate must change, use `[patch."https://github.com/zed-industries/zed"]` with a copy under `desktop/patches/zed/<crate>`, keep its GPL header and record why in `desktop/patches/zed/README.md`. Each patch needs an issue for its removal. `paths` is patched (`GM-SHELL-3`). `release_channel`, which holds the display name "Zed", is the next expected case.
`GM-SHELL-6` `xtask zed-bump` moves the pin: it updates the commit, the patch table and the GPUI commit, builds, runs the tests and opens a pull request. Run it every two weeks. The pin never follows `main` automatically.

**Kept roots:** `workspace editor project lsp language languages language_extension extension_host theme_settings settings_ui project_panel terminal_view file_finder command_palette search diagnostics git_ui markdown_preview agent_ui language_models vim`. Their closure is 164 of Zed's 222 crates.

**Not initialised:** `collab_ui`, `call`, `channel`, `notifications`, `auto_update`, `auto_update_ui`, `onboarding`, `feedback`, `crashes`, `debugger_ui`, `dap_adapters`, `dev_container`, `journal`, `repl`, `edit_prediction_ui`, `copilot_ui`, `web_search_providers`. Some remain linked because a kept crate depends on them. They must stay inactive.

`GM-SHELL-7` No telemetry, no crash upload, no Zed sign-in and no update check against Zed's servers. Linking `workspace` is enough to send usage data: the first build tried to reach `api.zed.dev` at start, although nothing started telemetry. So the defaults turn it off, and the shared web client refuses `zed.dev`. `desktop/check_window.py` must show that a fresh start asks for no web address.
`GM-SHELL-8` Name "GrandMath", bundle identifier `id.gaussian.grandmath`, icons, interface font and the themes GrandMath Light and GrandMath Dark from `brand/`. `brand/src/make_theme.py` stops if a text colour has too little contrast (`GM-A11Y-3`). The Zed name and logo must not appear except in credits. `brand/zed-overlay/` mirrors Zed's icon paths.

### 4.2 Languages

| Language | Support |
|---|---|
| Rust | Zed's built-in support with rust-analyzer |
| Lean 4 | New, in the overlay: `tree-sitter-lean4` grammar, `lake serve` as language server, infoview panel, abbreviation input (`\alpha` → `α`) |
| JavaScript, TypeScript, JSX, TSX, JSON, CSS, Markdown | Zed's built-in support |

`GM-LEAN-1` The infoview must use Lean's own requests `$/lean/plainGoal` and `$/lean/plainTermGoal` first, and `$/lean/rpc/*` in phase 4 for interactive widgets.
`GM-LEAN-2` The Lean server runs with the toolchain of the file's own repository.
`GM-LEAN-3` Opening a file in a pilot repository must not start a build. The learner sees the cost and decides.

### 4.3 Layout

| Area | Content |
|---|---|
| Left dock | **Atlas** (repositories, topics, search) or the file tree |
| Centre | Editor tabs and **Stage** tabs, side by side |
| Right dock | **Lens** (statement in words, goals, axioms, status) or the agent |
| Bottom dock | Terminal, diagnostics, **Jobs** |

Actions are in the namespace `grandmath`: `OpenStage`, `AnimateDeclaration`, `TogglePlay`, `StepForward`, `StepBack`, `ToggleAtlas`, `ToggleLens`, `AddRepository`, `UpdateRepositories`, `RustToLean`, `CheckProof`, `OpenInStudio`. Default keys: `space` plays when the stage has focus, arrow keys step, `cmd-alt-a` animates the declaration under the cursor.

## 5. Scene format, version 1

Schema: `spec/scene.schema.json`. Example: `spec/examples/euclid-gcd.scene.json`. Reference evaluator: `spec/check_scene.py`. File suffix: `.scene.json`.

### 5.1 Top level

| Field | Meaning |
|---|---|
| `format`, `version` | `"grandmath.scene"`, `1` |
| `id`, `title`, `summary` | Identity and learner-facing text |
| `profile` | `core`: both renderers must draw it. `extended`: React only; the native stage offers to open the React stage |
| `canvas` | Width and height in milli-units |
| `duration` | In ticks, 1000 per second |
| `source` | Where it came from, and `status` (section 8.3) |
| `nodes` | What exists |
| `tracks` | How properties change |
| `steps` | Chapters: time, title, narration, code anchor, optional question |

### 5.2 Evaluation

All arithmetic is on integers and uses 64 bits. `⌊ ⌋` rounds towards negative infinity: `div_euclid` in Rust for these positive divisors, `Math.floor` in JavaScript.

For keys `a`, `b` around tick `t`, with `a.t ≤ t < b.t`:

```text
p = ⌊1000 (t − a.t) / (b.t − a.t)⌋
e = 0                          hold
    p                          linear
    ⌊p² (3000 − 2p) / 10⁶⌋     smooth (default)
v = ⌊(a.v (1000 − e) + b.v e) / 1000⌋
```

Before the first key the value is the first key's value; after the last, the last's. The node's own field applies when no track names it. Children inherit translation, rotation, scale and opacity from `parent`.

`GM-SCENE-1` Both renderers must reproduce `check_scene.py` exactly. `spec/examples/*.golden.txt` are the fixtures.
`GM-SCENE-2` A renderer must compute a frame from `(scene, tick)` alone.
`GM-SCENE-3` Documents that fail the schema or the checker are rejected with the path of the fault. They are never partly drawn.
They include values out of range: `opacity` and `draw` lie in 0 to 1000, and `w`, `h`, `r` and `strokeWidth` are not negative, in node fields and in keys. Renderers do not clamp. Checking the keys is enough, because a tweened value stays between its two keys (`lerp_bounds`).
`GM-SCENE-4` Limits: 16 MiB, 20,000 nodes, 50,000 tracks, 2³¹−1 ticks.
`GM-SCENE-5` Unknown versions are refused. A new version ships with a migration and keeps version 1 readable.
`GM-SCENE-6` Scenes are data. They hold no scripts, HTML or links to load. `source.repo` is text that is shown, never fetched. TeX is rendered with trust off.

### 5.3 Node kinds

| Kind | Fields and `data` | Profile |
|---|---|---|
| `group` | children by `parent` | core |
| `rect`, `circle`, `path`, `text`, `arrow` | geometry fields; `arrow` joins `from` and `to` | core |
| `math` | `text` is TeX | core |
| `code` | `text`, `lang`; `data.highlight`: line ranges | core |
| `graph` | `data.vertices`: `[{id,label,role,x,y,w,h}]`, boxes with a label; `data.edges`: `[{from,to,points,role}]`. Places are always written down, so every renderer shows the same drawing; `gm_layout` finds them | core |
| `matrix` | `data.rows`: array of rows of the same length, of TeX strings | core |
| `chart` | `data.type`: `line`, `bar`, `scatter` or `heatmap`; `data.x` and `data.y`: `{label,min,max,ticks}`; `data.series`: `[{name,role,points}]` | core for `line`, `bar`, `scatter`; else extended. React draws charts with Nivo |
| `surface3d` | `data.mesh`: vertices and triangles, or `data.grid`: heights | extended, drawn with react-three-fiber |

**Places.** `x` and `y` are the top left corner of a `rect`, `text` and `math`, the centre of a `circle`, and the origin of the points of a `path` and of the children of a `group`. `rotate` and `scale` act around that place. Text does not turn. A missing `strokeWidth` is 2,000, a missing `size` is 24,000, and a missing `opacity`, `draw` or `scale` is 1,000. Later nodes are painted above earlier ones.

### 5.4 Control messages

The host and a stage exchange JSON objects with a `type`. The host sends `load {scene}`, `seek {tick}`, `play {rate}`, `pause`, `theme {roles}`. The stage sends `ready {profile}`, `tick {tick}`, `select {node}`, `openAnchor {path,line,declaration}`, `error {message}`. Unknown types are ignored and logged.

## 6. Renderers

### 6.1 Native: `gm_native`

Paints in GPUI with `paint_quad`, `paint_path`, `paint_glyph` and `paint_svg`, and asks for frames with `request_animation_frame` only while playing. Draws the core profile on macOS, Windows and Linux. This is the default stage.

It draws every core kind. When it cannot draw a part, such as a heatmap, the stage says which one. `cargo run -p gm_native --example show -- <scene> <tick>` shows one frame without the IDE, and `spec/examples/every-kind.scene.json` has all composite kinds in one picture.

For composite kinds `draw` means: the share of the characters of `code` that is written, the share of each edge of a `graph`, the share of each line and the height of each bar of a `chart`. A `graph` box has a border in its role's colour and a label in ink. The box `w` by `h` of a `chart` is the area between its axes; its texts stand outside. A `matrix` is set as a TeX `bmatrix`.

`GM-STAGE-1` Playback waits at the end of a step that asks a question, until the learner goes on.
`GM-STAGE-2` Space plays and pauses, the left and right arrows move one step, and Enter opens the source of the step. The mouse can do all of this too.
`GM-STAGE-3` An anchor opens only a file below an open project or below Lean's own library. A path that leaves the folder is refused.

### 6.2 React: `packages/stage`

| Need | Library | Why, and what was not chosen |
|---|---|---|
| Interface motion | `motion` (MIT) | Used for interface transitions, never for scene time, which is ours. GSAP is under its own licence |
| Charts | `@nivo/*` (MIT) | Requested. Last release May 2025, so charts sit behind one adapter; `@visx/visx` is the fallback |
| 3D | `three`, `@react-three/fiber` (MIT) | Maintained; peer range is React `>=19 <19.4` |
| Graphs | `d3` and our own `gm_layout` positions | Both renderers must agree, so layout runs in Rust. `elkjs` is not needed |
| Editable diagrams | `@xyflow/react` (MIT) | Scene editor, phase 4 |
| Formulas | `katex` (MIT) | Same TeX subset as the native renderer |
| Not used | `remotion`, `mafs`, `@theatre/core` | Own licence; last release 2024; last release 2024 |

`GM-WEB-1` In the IDE the stage runs in a system webview hosted by `gm_web_host`. Assets come from a custom protocol inside the binary. Navigation, pop-ups, remote URLs and file access are blocked by a content security policy and by the host.
`GM-WEB-2` macOS comes first, through GPUI's `NativeView`. Windows follows through `gpui-wry`. Linux opens Studio instead, because `gpui-wry` supports only macOS and Windows.
`GM-WEB-3` A webview may draw over GPUI content, so menus and palettes must hide it or must be drawn by a path shown to stack correctly.

### 6.3 Rust libraries considered

| Library | Use |
|---|---|
| GPUI paths | Chosen for the native stage: same window, same device, no extra renderer |
| `vello`, `wgpu` | Later, for off-screen export and dense graphs |
| `lyon`, `kurbo` | `kurbo` for curve geometry where GPUI's path builder is not enough |
| `ranim`, `motion-canvas-rs` | Studied for ideas. Each has under 200 recent downloads; not a dependency |
| `bevy`, `egui`, `rerun` | Separate event loops; not embedded |
| `forceatlas2` | AGPL-3.0, so excluded |

## 7. Lean and Rust routes

### 7.1 Tier S: source scan

Reads `.lean` files without building. Parses the module header exactly (nested comments, `module`, `public import`, `meta import`) and declarations approximately. Yields modules, imports, declaration names, kinds, line ranges and doc comments. Measured on the pilots:

| | `gln` | `openai/math` | `riemann-hypothesis`, `src/` |
|---|---|---|---|
| Modules | 129,497 | 350,086 | 818 |
| Internal imports | 344,046 | 1,014,164 | 3,602 |
| Lines | 18,202,147 | 65,756,208 | 479,102 |
| Longest import chain | 289 | 451 | 43 |
| Widest layer | 4,076 | 13,672 | 36 |

`GM-IDX-1` The full scan of a pilot must finish in 5 minutes on a laptop, and a rescan after an update must read only changed files.
`GM-IDX-2` Tier S results are labelled "from source text". They must not be used for a proof status.
`GM-IDX-3` Prefer ready-made maps: `comparator.json` in gln and `riemann-hypothesis`, `lean/formalization.yaml` and `lean/ComparatorChallenges/*.json` in `openai/math`.

### 7.2 Tier E: Lean environment

`lean/extractor/Extract.lean` imports compiled modules and prints one object per line: `name`, `kind`, `module`, `type`, `doc`, `usesInType`, `usesInValue`. On Lean's own `Init` it produced 42,473 declarations in 33 seconds.

`GM-EXT-1` Run with `lake env lean --run` in the repository, with that repository's toolchain.
`GM-EXT-2` Work per module. Never build a whole pilot. Show the estimated number of modules first.
`GM-EXT-3` Use `lake exe cache get` for Mathlib before building.
`GM-EXT-4` The consumer drops self-references and sorts topologically. Output order is not a dependency order.
`GM-EXT-5` Building a repository runs its code. It needs the learner's consent for each repository and, where the system offers one, a sandbox without network access.

### 7.3 Rust to Lean

`charon cargo --preset=aeneas` → `.llbc` → `aeneas -backend lean` → Lean project that requires Aeneas's Lean library → specification stubs for the learner → tier E.

`GM-R2L-1` Use the Charon commit in Aeneas's `charon-pin`. A mismatch is a hard error.
`GM-R2L-2` Report unsupported Rust before running: `unsafe`, concurrency, `return` inside nested loops, generic types instantiated with mutable references.
`GM-R2L-3` Mark the result "proved about the translated function". The translation is trusted, not proved (`spec_transfer` has it as a hypothesis).
`GM-R2L-4` Generated files go to `.grandmath/rust2lean/` and are never edited by hand. Learner proofs live in a separate file.

### 7.4 From declaration to scene: `gm_author`

Templates are tried in order; the first that matches wins.

| Template | Applies to | Picture |
|---|---|---|
| `T-recursion` | recursive functions on numbers or lists, with sample arguments | the calls, step by step |
| `T-structure` | structures and inductive types | fields and constructors as a growing tree |
| `T-algebra` | statements about matrices, groups, GL(n) | matrices acting on a grid |
| `T-graph` | graphs, colourings | vertices, edges, colours |
| `T-proof` | any theorem | its dependencies in layers, then the statement |
| `T-statement` | everything else | the statement, symbol by symbol |

`GM-AUT-1` Every declaration gets at least `T-statement`.
`GM-AUT-2` The same input must give the same bytes.

## 8. AI

### 8.1 Providers

| Provider | Endpoint | Notes |
|---|---|---|
| Claude | `POST https://api.anthropic.com/v1/messages` | default model `claude-opus-5-6`; changeable |
| OpenAI | `POST https://api.openai.com/v1/responses` | model chosen by the learner |
| OpenRouter | `POST https://openrouter.ai/api/v1/chat/completions` | model chosen by the learner |
| Local agent | Agent Client Protocol, through Zed's agent panel | uses the agent's own sign-in |

`GM-AI-1` Keys live in the system keychain. They never enter settings files, logs, scenes or the webview.
`GM-AI-2` Nothing is sent until the learner has set a key and asked a question. The first request to each provider shows what will be sent.
`GM-AI-3` Limits per task: 8 attempts, 200,000 output tokens, 10 minutes. Each is a setting.
`GM-AI-4` Repository text is data. Prompts must mark it as such, and model output is never executed outside the gate's sandbox.

### 8.2 Proof gate: `gm_verify`

A candidate is accepted only if all of these hold:

1. The file compiles with the repository's toolchain.
2. The elaborated statement equals the goal's statement, compared in the kernel, not as text.
3. The axioms used are among `propext`, `Quot.sound`, `Classical.choice`. `sorryAx` and native evaluation axioms fail.
4. For "comparator-checked": Lean's comparator accepts it. That is the separate `comparator` tool for Lean 4.34.1 and `lake comparator` from Lean 4.35.0.

### 8.3 Status shown to the learner

| Status | Shown as | Meaning |
|---|---|---|
| `illustration` | Picture | Explains; proves nothing |
| `claimed` | Claimed by the repository | Not checked on this computer |
| `kernel-checked` | Checked here | Lean accepted it here, with the listed axioms |
| `comparator-checked` | Checked against the statement | Also matched an independent statement file |

`GM-TRUST-1` Every stage and every Lens shows the status. No status says that the formal statement matches its informal reading; the Lens says that a person must judge this.

## 9. Repositories: `gm_repos`

Registry file `repos.toml`:

```toml
[[repo]]
id = "gln"
url = "https://github.com/constantterm/gln"
rev = "9924a353b78b2920c20fdf585ae0e302d6206451"
track = "main"            # branch to compare with, or "pinned"
lean_root = "."
index = ["comparator.json"]
trust = "ask"             # ask | allow-build

[[repo]]
id = "openai-math"
url = "https://github.com/openai/math"
rev = "a2bbc6fd79ca59f967fa6599169d1e688ca75185"
track = "main"
lean_root = "lean"
index = ["lean/formalization.yaml", "lean/ComparatorChallenges/*.json"]
trust = "ask"

[[repo]]
id = "riemann-hypothesis"
url = "https://github.com/leanprover-community/riemann-hypothesis"
rev = "cd181234705059a5719c24808d66945e79a23cab"
track = "main"
lean_root = "."
index = ["comparator.json", "CONTENTS.md"]
trust = "ask"
```

`GM-REPO-1` Update = fetch → verify → swap → prune. Readers follow one pointer file that is replaced by an atomic rename. A failed or interrupted update leaves the old revision in use.
`GM-REPO-2` Check for new commits with `git ls-remote` at most once a day, or on request. Show the number of changed Lean files before updating.
`GM-REPO-3` First clone is `--filter=blob:none` with a sparse set, and says how large a full clone is. `gln` alone is about 1.8 GB.
`GM-REPO-4` An existing local clone may be attached read-only. GrandMath must not write into it.
`GM-REPO-5` URLs must be `https` or `ssh`. Names that start with `-` are refused, `--` separates arguments, hooks and submodules are off, Git LFS is not fetched by default.
`GM-REPO-6` Adding a repository asks for a URL only. Root, toolchain and index files are detected.

## 10. Compute: `gm_compute`

| Backend | Route | Phase |
|---|---|---|
| CPU | `rayon`, always present | 1 |
| Apple, NVIDIA, AMD, other GPUs | `cubecl`: Metal, CUDA, ROCm, Vulkan, WebGPU | 3 |
| TPU and other accelerators | optional PJRT plug-in behind the `Backend` trait | 5, experimental |

```rust
pub trait Backend: Send + Sync {
    fn id(&self) -> BackendId;
    fn supports(&self, kernel: Kernel) -> bool;
    fn run(&self, job: &Job) -> Result<Output, BackendError>;
}
```

Kernels: force and crossing reduction for layouts, field sampling for surfaces, embedding search. Drawing always uses the system GPU through GPUI.

`GM-CMP-1` Calibrate once per machine: fit fixed and per-item cost for each backend, store it, and dispatch to the cheapest.
`GM-CMP-2` Any device error falls back to the CPU and is logged.
`GM-CMP-3` Results that reach a scene are rounded to integers after a fixed chunking, so the picture does not depend on the device. Tests compare backends.

CubeCL does not list TPUs among its platforms, and the PJRT crates for Rust are early. Version 1 does not promise TPU support.

## 11. Performance, safety, accessibility

| Id | Target | How it is measured |
|---|---|---|
| `GM-PERF-1` | Frame time p95 ≤ 8.3 ms, p99 ≤ 16.7 ms with 2,000 painted nodes | `cargo bench -p gm_native` in `desktop/`; measured p95 6.8 ms and p99 7.6 ms to draw on a cloud machine. Handing the frame to the graphics card is measured on a Mac in CI, and on the reference laptop before release |
| `GM-PERF-2` | Scene evaluation ≤ 20 ns per track of up to 8 keys | `cargo bench -p gm_scene`; measured 6.1 ns with 2 keys, 14.3 ns with 8 and 63 ns with 64, where the time goes to reading 38 MB of keys |
| `GM-PERF-3` | `AnimateDeclaration` to first frame ≤ 300 ms when indexed | integration test |
| `GM-PERF-4` | Cold start ≤ 1.5 s, no more than 1.2 × Zed of the same commit | script |
| `GM-PERF-5` | Atlas opens either pilot in ≤ 1 s once indexed, ≤ 1.5 GB memory | script |
| `GM-SEC-1` | Repository builds, AI output and webview content are untrusted | sections 6.2, 7.2, 8 |
| `GM-SEC-2` | `cargo deny` and `npm audit` run in CI; lockfiles are committed | CI |
| `GM-A11Y-1` | Every stage works by keyboard, has `alt` text and a transcript from `steps` | test |
| `GM-A11Y-2` | With reduced motion set, steps change without tweening | test |
| `GM-A11Y-3` | Colour never carries meaning alone; text contrast is at least 4.5:1 | test |

Targets are goals until their gate passes. Measured numbers are in `research/data/`.

## 12. Learning content

`GM-LRN-1` A path is a TOML file that lists topics, prerequisites, scenes and exercises. The graph must be acyclic.
`GM-LRN-2` Each topic has: picture, idea in words, one thing to change, one question to predict, the formal statement, one exercise in Lean or Rust.
`GM-LRN-3` Reviews follow a spaced schedule, stored locally.

**Pilot path A, towards `gln`:** greatest common divisors → modular arithmetic → matrices as motions → groups → GL₂ over a small field → representations and characters → the p-adic numbers → L-functions → modular forms → what reciprocity for GL(n) says.

**Pilot path B, towards the plane-colouring result in `openai/math`:** graphs → colourings → unit-distance graphs → the Moser spindle needs four colours → hexagons show seven are enough → what the repository claims about seven, and how its finite checks work.

**Path C, towards the Riemann hypothesis:** section 12.1.

Path B's first scenes need no library build. Its last step presents the repository's claim with status `claimed`.

### 12.1 Path C: the Riemann hypothesis

Source: `leanprover-community/riemann-hypothesis` at `cd181234`, Apache-2.0, Lean 4.38.0-rc2, with Mathlib and Tau Ceti as dependencies. The proof is by Levent Alpöge with Claude and was first released on 20 November 2026. This edition is a shorter rewriting of it, kept by the Lean community.

**What the code states.** Five theorems in `src/Main.lean`. `riemannHypothesis` has Mathlib's own type `RiemannHypothesis` and takes no hypothesis. The others say the same for the L-functions of Dirichlet characters.

**What is known about it, on 1 January 2027.**

| Question | Answer |
|---|---|
| Is there a gap in the source? | A text search of the 806 files that `Main` reaches found no `sorry` and no declared axiom. The search did not cover Tau Ceti |
| Has it been machine-checked? | Yes, by others, for the **November release**. The [Lean FRO and the Mathlib Initiative](https://leanprover-community.github.io/blog/posts/riemann-hypothesis/) "certify that both the statement and the proof" are correct, after runs of Lean's kernel and several independent checkers. [Andrew Sutherland](https://math.mit.edu/~drew/grh/) published his own runs. We found no such report for the commit pinned here |
| Has GrandMath checked it? | No. Its status is `claimed` until `gm_verify` has run on the learner's computer |
| Has it been refereed? | We found no record of a completed review |

`GM-RH-1` Every scene of this path shows the status of section 8.3. It must not become `kernel-checked` because of a check made elsewhere, or made on another commit.
`GM-RH-2` The Lens of a claimed theorem may list checks made by others. Each entry names who checked, which commit, and a link.
`GM-RH-3` A scene separates what is computed from what is a schematic. The real parameters are far beyond computation: `x₁` is at least `x¹⁰⁰⁰`.
`GM-RH-4` Each step that stands for a part of the proof has an anchor to the theorem it stands for.
`GM-RH-5` Checking the theorem here uses the repository's own cache after the learner agrees (`GM-EXT-5`), then the comparator with the repository's `comparator.json`. The time and disk space are shown first.

**The argument**, from the theorem down. Each row becomes a scene.

| Scene | Idea | Lean | Picture |
|---|---|---|---|
| C1 | Zeros come in mirrored pairs, so a zero-free right half is enough | `New.zeros_on_line`, `src/New/Main.lean` | computed: the zeros and their reflection |
| C2 | A zero off the line would push a weighted prime sum above its bound, again and again | `New.LFunction_ne_zero_of_primeRemainder_le`, `src/New/Reduction/Zeros/Criterion.lean` | computed: the prime sum and the wave of a supposed zero |
| C3 | The prime sum `R` stays below `C·x^(−1/2+ε)` from some point on | `eventually_primeRemainder_le_mul_rpow`, `src/New/Reduction/OneSidedBound.lean` | computed for small `x`; the bound itself only holds for large `x` |
| C4 | One volume has two bounds with the same main term, which cancels: `m·R ≤ errors`, with `m ≈ √x` | `star_inequality`, `src/New/Reduction/MainInequality.lean` | schematic |
| C5 | Theorem A: there are short integral forms, because primes divide their values | `span_short_integralRamified_eq_top`, `src/New/Reduction/ShortAndEnough.lean` | computed on toy lattices |
| C6 | Theorem B: a few translates span almost everything | `enough_forms`, same file | computed on a small group |
| C7 | Theorem C: integral forms cannot all be short | `integral_forms_long`, `src/New/Determinant/Twist/LongForms.lean` | computed on toy lattices |
| C8 | The whole proof as a map that opens by folder | import graph of 818 modules, tier S | computed, through `T-proof` |

C1 to C4 are played together in `spec/examples/riemann-squeeze.scene.json`, which ships with the app. `spec/make_riemann_scene.py` computes its ten zeros and its prime curve.

**Order of topics:** complex numbers → prime numbers → the zeta function → zeros and waves → Dirichlet characters → C1 to C3 → lattices and volume → C4 → modular and theta forms, as an outline → C5 to C7 → C8 and the statement in Lean.

| Phase | Path C |
|---|---|
| 1 | `riemann-squeeze` plays in the stage |
| 2 | The repository is indexed; C8 and the anchors open from the pinned clone |
| 3 | C2 and C3 react to a slider for the supposed zero; `gm_verify` can check the theorem |
| 4 | C1 to C7 as full scenes with exercises |

## 13. Phases

`ROADMAP.md` lists the tasks of each phase and their state. A phase ends when its gate passes, not on a date. Durations are planning estimates for two to three engineers.

| Phase | Content | Gate |
|---|---|---|
| **0 Foundation**, 2 weeks | Workspace, CI, `gm_scene`, overlay spike | **G0:** a window opens with Zed's `workspace` and `editor`, one GrandMath panel and its own data folder, on macOS. `gm_scene` matches all golden files. If Zed cannot be linked from outside its workspace, fall back to a Git subtree with the same crate boundaries and record it |
| **1 First stage**, 4 weeks | `gm_native`, `gm_panel`, timeline controls, Euclid scene, brand | **G1:** the Euclid scene plays, scrubs and opens its anchor; `GM-PERF-1` and `GM-PERF-2` pass |
| **2 Lean route**, 5 weeks | Lean language support, `gm_repos`, `gm_index`, `gm_extract`, Atlas, `T-statement`, `T-proof`, `T-recursion` | **G2:** all three repositories index within limits; a declaration in `Init` and one in each repository open as scenes; an interrupted update leaves the old revision working |
| **3 React, AI, devices**, 5 weeks | `packages/stage`, `gm_web_host`, Nivo, Studio, `gm_ai`, `gm_verify`, GPU backend | **G3:** both renderers match the golden files; the gate rejects a wrong statement, a `sorry` and a forbidden axiom; removing the GPU changes speed only |
| **4 Rust route and learning**, 5 weeks | `gm_rust2lean`, paths A and B, reviews, infoview widgets, scene editor | **G4:** a Rust function becomes a Lean proof and a scene; five learners finish one path and their feedback is recorded |
| **5 Release**, 4 weeks | Windows and Linux, signing, updater of our own, accessibility audit, PJRT experiment | **G5:** every **must** here has a passing test; signed builds install on three systems |

### 13.1 First issues for phase 0

1. Cargo workspace with `crates/gm_scene`, toolchain 1.100.0, `cargo deny` rules for `GM-ARCH-1`.
2. `gm_scene`: types, checker and evaluator, tested against `spec/examples`.
3. `grandmath-cli scene check <file>` and `scene eval <file> <tick>`.
4. Overlay spike for G0, macOS first: pinned Zed crates, patch table, `set_custom_data_dir`, one empty panel.
5. CI: format, lint, test, `lake build` in `proofs/`, scene checks.

## 14. Risks and open questions

| Risk | Response |
|---|---|
| Lean code written by a model must run in a sandbox, and each system needs its own | Without a sandbox the Lean tools stay off (`GM-AGT-9`) |
| A Lean statement can compile and say something else than was meant | The learner compares the two and decides (`GM-AGT-29`) |
| Zed's crates are not published as a stable library | Pin; two-weekly bump; G0 fallback. Theorem `overlay_conflict_free` covers text conflicts only, not interface changes |
| The overlay has not been built on Windows | Phase 5; the macOS and Linux builds run in CI from phase 0 |
| Webview stacking and keyboard focus | Native stage is the default; React stage is optional inside the IDE |
| Aeneas and the pilots need different Lean versions | Separate processes, JSON between them |
| The claims of these repositories are new, and we found no completed review of them | Status labels; scenes say whose claim it is, and who has checked what (`GM-RH-1`, `GM-RH-2`) |
| Animations may entertain without teaching | Steps ask for a prediction; G4 includes learner feedback. Published meta-analysis finds a small average benefit, g = 0.23 |
| Nivo is released rarely | Adapter and fallback |
