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
| F4 | Clone, pin, update and remove Lean and Rust repositories, starting with `gln` and `openai/math` |
| F5 | Explore a library as a zoomable map of modules and declarations |
| F6 | Ask Claude, OpenAI, OpenRouter or a local agent to draft Lean code and scenes, with a proof gate |
| F7 | Follow learning paths that order topics by prerequisite and schedule reviews |
| F8 | Play the same scenes outside the IDE, in GrandMath Studio (Tauri) and in a browser |

Not in version 1: collaboration, calls, cloud accounts, a mobile app, rendering video files, checking whole libraries of this size on a laptop.

## 2. Decisions

"Support" says how far each decision is settled. *Proved* names a Lean theorem in `proofs/`. *Measured* names data in `research/data/`. *Assumed* names the gate in section 12 that settles it.

| Id | Decision | Support |
|---|---|---|
| D1 | Build an **overlay**: our own binary crate links Zed's crates at a pinned commit. Do not edit Zed's tree. | Proved: `overlay_conflict_free`. Measured: 142 of 1,179 upstream commits in three months touched a file an in-tree fork would edit. Assumed: the overlay links (gate G0) |
| D2 | A plain Zed extension is not enough for the stage. Offer one only as a launcher for Studio. | Proved: `effect_confined`, applied to extension API 0.8.0, which imports no drawing function |
| D3 | Keep only the dependency closure of the components we need. | Proved: `closure_least`. Measured: 222 to 164 workspace crates |
| D4 | One scene document, two renderers. Numbers are integers, evaluation is integer arithmetic. | Proved: `round_trip`, `enc_injective`, `lerp_bounds` |
| D5 | Scene state is a pure function of the tick. Renderers may not keep animation state. | Proved: `play_eq_seek`, `seq_assoc` |
| D6 | Two extraction tiers: a source scan for the whole library, the Lean environment for what the learner opens. | Measured: the two pilots hold 479,583 modules and 84 million lines |
| D7 | One extractor process per Lean toolchain; JSON is the only boundary. | Measured: pilots use Lean 4.34.1, Aeneas uses 4.38.0-rc2. Compiled files load only in the version that wrote them |
| D8 | The index computes its own topological order. | Proved: `ranked_acyclic`. Measured: compiled order had 42,026 forward references in `Init`, which refuted our first design |
| D9 | Graphs are drawn through clusters that open within a node budget. | Proved: `lod_invariant`. Measured: the widest layer has 13,672 modules |
| D10 | Rebuild only the reverse closure of what changed, keyed by content hash. | Proved: `incremental_sound` |
| D11 | Repository updates stage, verify, then swap. | Proved: `sync_atomic`, `sync_idempotent`, `sync_rejects` |
| D12 | AI output counts as proved only after the gate in section 8. | Proved: `gate_sound`, given a sound kernel |
| D13 | The processor is always available; a device is used only above a measured size. | Proved: `pick_optimal`, `offload_iff`, `chunked_reduce`. Measured: threads pay above 16,000 to 64,000 nodes |
| D14 | GrandMath code is MIT. The built desktop app is GPL-3.0-or-later. | Licence texts; see `LICENSING.md` |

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
| `gm_scene` | Scene types, validation, integer evaluator, codec | `serde`, `serde_json` | MIT |
| `gm_layout` | Layering, ordering, clusters, tree and matrix layout | `gm_scene`, `petgraph` | MIT |
| `gm_index` | Source scanner, import graph, declaration store, search | `gm_scene`, `redb`, `blake3`, `tree-sitter`, `rayon` | MIT |
| `gm_extract` | Runs the Lean extractor, parses its JSON lines | `gm_index`, `tokio` | MIT |
| `gm_rust2lean` | Runs Charon and Aeneas, reports unsupported Rust | `gm_extract` | MIT |
| `gm_repos` | Registry, clone, update, publish, prune | `tokio`, system `git` | MIT |
| `gm_author` | Turns declarations into scenes with templates | `gm_scene`, `gm_layout`, `gm_index` | MIT |
| `gm_ai` | Provider clients, the assistant's loop, tools and use cases, limits, keys | `reqwest`, `keyring`, `gm_scene`, `gm_verify` | MIT |
| `gm_verify` | Proof gate, axiom report, and the sandbox for untrusted Lean | `tokio` | MIT |
| `gm_compute` | Backend probe, calibration, dispatch | `rayon`; `cubecl` behind a feature | MIT |
| `gm_native` | Paints a scene with GPUI | `gpui`, `gm_scene`, a TeX renderer chosen in phase 1 | MIT |
| `gm_web_host` | Serves and controls the React stage in a webview | `gpui`, `wry`, `gm_scene` | MIT |
| `gm_cli` | `grandmath-cli`: the same functions without a window | core crates | MIT |
| `lean/gate` | Lean program that compares two compiled files and replays the second in the kernel | Lean core only | MIT |
| `lean/extractor` | Lean program that prints declarations as JSON lines | Lean core only | MIT |
| `packages/stage` | React renderer `@grandmath/stage` | see section 6.2 | MIT |
| `apps/studio` | Tauri shell around the stage | `packages/stage`, core crates | MIT |

`GM-ARCH-1` Core crates must not depend on any crate of Zed's repository. `cargo deny` must enforce it.
`GM-ARCH-2` Every core crate must compile and pass its tests without a display.
`GM-ARCH-3` GrandMath must not copy code from Zed's `anthropic`, `open_ai` or `open_router` crates into `gm_ai`. They are GPL.

### 3.2 Versions

| Component | Version on 1 January 2027 |
|---|---|
| Zed | 1.36.0, commit `a83ce67129ca2ba66addf5f5707cd2aa775f9f5b` |
| GPUI | 0.3.0, commit `ae352876787d0f3ec39592b7ba8fc6186eb4700e`, the one Zed pins |
| Rust | 1.100.0, as in Zed's `rust-toolchain.toml` |
| Lean for the pilots | `leanprover/lean4:v4.34.1` |
| Lean for Aeneas | `leanprover/lean4:v4.38.0-rc2`, Aeneas `f06cd91e`, Charon at the commit in Aeneas's `charon-pin` |
| wry 0.58, tauri 2.13, wgpu 31.0, cubecl 0.11, petgraph 0.8, redb 5.0, rayon 1.12, blake3 1.8, tree-sitter 0.27 | crates.io |
| react 19.3, motion 15.1, @nivo 0.99, @react-three/fiber 9.8, three 0.188, @xyflow/react 13.1, d3 7.9, katex 0.19, vite 8.4, typescript 7.1, zod 4.6 | npm |

## 4. The shell

### 4.1 Overlay on Zed

`GM-SHELL-1` `crates/grandmath` must depend on Zed crates by Git URL and the pinned commit. GPUI must resolve to exactly the commit that Zed pins, or GPUI types will not match.
`GM-SHELL-2` The root `Cargo.toml` must repeat Zed's `[patch.crates-io]` table, because Cargo ignores patches declared by dependencies.
`GM-SHELL-3` Call `paths::set_custom_data_dir` before anything else. Zed's `APP_NAME` is a constant, so without this call GrandMath would share settings, database and extensions with an installed Zed.
`GM-SHELL-4` Start-up follows the order in Zed's `crates/zed/src/main.rs`, leaving out removed components. Logic in `crates/zed/src/zed.rs` is in a binary crate and cannot be imported; GrandMath writes its own `initialize_workspace`. It is written against public interfaces, not copied.
`GM-SHELL-5` If a Zed crate must change, use `[patch."https://github.com/zed-industries/zed"]` with a copy under `patches/zed/<crate>`, keep its GPL header and record why in `patches/zed/README.md`. Each patch needs an issue for its removal. `release_channel`, which holds the display name "Zed", is the one expected case.
`GM-SHELL-6` `xtask zed-bump` moves the pin: it updates the commit, the patch table and the GPUI commit, builds, runs the tests and opens a pull request. Run it every two weeks. The pin never follows `main` automatically.

**Kept roots:** `workspace editor project lsp language languages language_extension extension_host theme_settings settings_ui project_panel terminal_view file_finder command_palette search diagnostics git_ui markdown_preview agent_ui language_models vim`. Their closure is 164 of Zed's 222 crates.

**Not initialised:** `collab_ui`, `call`, `channel`, `notifications`, `auto_update`, `auto_update_ui`, `onboarding`, `feedback`, `crashes`, `debugger_ui`, `dap_adapters`, `dev_container`, `journal`, `repl`, `edit_prediction_ui`, `copilot_ui`, `web_search_providers`. Some remain linked because a kept crate depends on them. They must stay inactive.

`GM-SHELL-7` No telemetry, no crash upload, no Zed sign-in and no update check against Zed's servers. A network test must show that a fresh start opens no connection.
`GM-SHELL-8` Name "GrandMath", bundle identifier `id.gaussian.grandmath`, icons and theme from `brand/`. The Zed name and logo must not appear except in credits. `brand/zed-overlay/` mirrors Zed's icon paths.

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
`GM-SCENE-4` Limits: 16 MiB, 20,000 nodes, 50,000 tracks, 2³¹−1 ticks.
`GM-SCENE-5` Unknown versions are refused. A new version ships with a migration and keeps version 1 readable.
`GM-SCENE-6` Scenes are data. They hold no scripts, HTML or URLs. TeX is rendered with trust off.

### 5.3 Node kinds

| Kind | Fields and `data` | Profile |
|---|---|---|
| `group` | children by `parent` | core |
| `rect`, `circle`, `path`, `text`, `arrow` | geometry fields; `arrow` joins `from` and `to` | core |
| `math` | `text` is TeX | core |
| `code` | `text`, `lang`; `data.highlight`: line ranges | core |
| `graph` | `data.vertices`: `[{id,label,role}]`, `data.edges`: `[[a,b]]`, `data.layout`: `layered`, `tree` or `given` | core |
| `matrix` | `data.rows`: array of arrays of TeX strings | core |
| `chart` | `data.type`: `line`, `bar`, `scatter` or `heatmap`; `data.series` | core for `line`, `bar`, `scatter`; else extended. React draws charts with Nivo |
| `surface3d` | `data.mesh`: vertices and triangles, or `data.grid`: heights | extended, drawn with react-three-fiber |

### 5.4 Control messages

The host and a stage exchange JSON objects with a `type`. The host sends `load {scene}`, `seek {tick}`, `play {rate}`, `pause`, `theme {roles}`. The stage sends `ready {profile}`, `tick {tick}`, `select {node}`, `openAnchor {path,line,declaration}`, `error {message}`. Unknown types are ignored and logged.

## 6. Renderers

### 6.1 Native: `gm_native`

Paints in GPUI with `paint_quad`, `paint_path`, `paint_glyph` and `paint_svg`, and asks for frames with `request_animation_frame` only while playing. Draws the core profile on macOS, Windows and Linux. This is the default stage.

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

| | `gln` | `openai/math` |
|---|---|---|
| Modules | 129,497 | 350,086 |
| Internal imports | 344,046 | 1,014,164 |
| Lines | 18,202,147 | 65,756,208 |
| Longest import chain | 289 | 451 |
| Widest layer | 4,076 | 13,672 |

`GM-IDX-1` The full scan of a pilot must finish in 5 minutes on a laptop, and a rescan after an update must read only changed files.
`GM-IDX-2` Tier S results are labelled "from source text". They must not be used for a proof status.
`GM-IDX-3` Prefer ready-made maps: `comparator.json` in gln, `lean/formalization.yaml` and `lean/ComparatorChallenges/*.json` in `openai/math`.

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

`lean/gate/Gate.lean` decides points 2 and 3. It runs in a process of its own and reads the compiled original and the compiled candidate as data, so none of the candidate's code runs in it. It replays every new declaration through the kernel, because code that runs while a file compiles can add a declaration that the kernel never saw. It also refuses a candidate that changes a definition, drops a declaration, adds an axiom or changes the imports. Point 4 is not built yet: no status `comparator-checked` is given by this program until it is.

### 8.3 Status shown to the learner

| Status | Shown as | Meaning |
|---|---|---|
| `illustration` | Picture | Explains; proves nothing |
| `claimed` | Claimed by the repository | Not checked on this computer |
| `kernel-checked` | Checked here | Lean accepted it here, with the listed axioms |
| `comparator-checked` | Checked against the statement | Also matched an independent statement file |

`GM-TRUST-1` Every stage and every Lens shows the status. No status says that the formal statement matches its informal reading; the Lens says that a person must judge this.

### 8.4 Agents: how they work here

An agent is a loop: a model asks for a tool, GrandMath runs it, the model reads the result, until the task is done or a limit is reached. The sources behind this part, with what each one showed and how closely we read it, are in `research/agentic-ai.md`. Nothing here has been measured on GrandMath yet.

Three ideas carry the design.

1. **Code owns the workflow, the model fills in the steps.** GrandMath decides the order, the checks and the stop. Published work finds that compiler feedback and retrying give most of the gain, and that a small agent competes with large ones.
2. **The model proposes, a checker decides.** Lean decides proofs, `gm_scene` decides scenes, the learner decides meaning. A second model may criticise but never approves.
3. **The learner does the thinking.** In a field experiment, pupils who practised with an unrestricted chat assistant did 17% worse afterwards than pupils who never had one. Hints designed to protect learning largely removed that harm.

```text
 learner asks ──> plan shown: steps, limit, what is sent
                     |
        +------------v-------------+
        | model <──> tools         |   read: index, goals, source lines
        |   ^          |           |   check: Lean sandbox, scene checker
        |   +- errors -+           |   propose: edit, scene, path
        +------------|-------------+
                     v
       gate (8.2) or scene checker ──> proposal with its status ──> learner accepts or not
```

`GM-AGT-1` One loop in `gm_ai` serves every use case. A use case is data: instructions, allowed tools, output schema, limits and the check that ends it. Adding one must not add a loop.
`GM-AGT-2` Every task ends in one of `done`, `partial`, `stopped`, `limit`, `refused` or `failed`, with the reason in words. A task that could not do what was asked must have a way to say so; the interface never forces an answer.
`GM-AGT-3` The learner sees each step as it happens in **Jobs**, can stop it, and can read the whole exchange later. Stopping ends requests and Lean processes within 1 second.
`GM-AGT-4` Limits are those of `GM-AI-3`. Input tokens, output tokens and elapsed time are shown while the task runs, and money where the provider's price is known. The loop stops early when the same error comes back three times.
`GM-AGT-5` An agent never starts by itself: not on opening a file, not on a schedule, not on an update.
`GM-AGT-6` Every feature except the writing itself works without a key. Search, templates, checks, hints written by people and reviews stay available offline.

### 8.5 Tools and safety

| Tool | Does | Crate | Effect |
|---|---|---|---|
| `search_library` | Finds declarations by name, type or words | `gm_index` | read |
| `read_declaration` | Statement, documentation, kind, source lines, status | `gm_index`, `gm_extract` | read |
| `read_lines` | Lines of a file of the library, and of no other file | `gm_index` | read |
| `read_dependencies` | What a declaration uses, and what uses it | `gm_index` | read |
| `read_goal` | Goal and messages at a position | Lean server | read |
| `check_lean` | Compiles a candidate and returns errors and open goals | `gm_verify` | sandbox |
| `try_proof` | Puts a proof in the place of the open `sorry` and compiles the file | `gm_verify` | sandbox |
| `try_tactics` | Tries up to 8 short candidates at one position | `gm_verify` | sandbox |
| `find_counterexample` | Lets Lean refute a statement by calculation, also at small numbers | `gm_verify` | sandbox |

A model does not propose through a tool. Its final answer is the proposal, and the host checks it: a proof goes to the gate, a storyboard to the scene checker and the layout check, a path to the graph check. There is no tool for a shell, the network, Git, settings, keys, consent or status.

`GM-AGT-7` Each tool is a Rust function with a typed input and output. The JSON schema the model sees is generated from the type, and every input is validated before use. Any declaration a tool returns carries repository, commit and status.
`GM-AGT-8` Proposals are staged. Nothing changes in a file until the learner accepts a difference, and one undo reverts it. Pilot clones and attached clones are never targets.
`GM-AGT-9` Compiling Lean runs code: `#eval`, macros and `initialize` can do anything the process can. Candidates are compiled in a separate process without network, with the repository read-only, a temporary folder for output, an empty environment, and limits on time and memory. It cannot read the learner's home folder or other projects. Lake is not run, because that would run the repository's lakefile; libraries are found by convention among what has been built. The sandbox is Bubblewrap on Linux and `sandbox-exec` on macOS. There is none for Windows yet. If the system offers no such sandbox, the sandbox tools are off and the task says so. Consent for the repository (`GM-EXT-5`) is asked for by the host; a model cannot give it or word the question.
`GM-AGT-10` Files that address agents, such as `CLAUDE.md` or `AGENTS.md`, are never loaded as instructions from a repository. Comments and documentation reach the model only inside tool results marked as data.
`GM-AGT-11` Model text is displayed as text, mathematics and links to declarations in the index. Images and web addresses in it are not fetched, and a link opens only after a click that shows its target.
`GM-AGT-12` The host writes the status of section 8.3 and the field `source` of a scene. If model output contains either, it is ignored.

**Connections.**

| Provider | What the loop must do |
|---|---|
| All | Keep the exchange append-only, and resend reasoning items unchanged to the model that wrote them. Run tools only when the reply stopped for tools. Treat a refusal, a cut-off reply and a schema failure as outcomes, never as an empty answer. Read capabilities from the provider where it lists them |
| Claude | Set `effort` explicitly. Forced tool choice is rejected by the current Opus and Sonnet models, so ask for the tool in the instructions and mark it `strict`. Put stable instructions and tools first, for prompt caching. `claude-opus-5-6` needs 30-day data retention at Anthropic, which the first-request notice of `GM-AI-2` must say |
| OpenAI | Send `store: false`, or responses are kept for 30 days as application state, and ask for `reasoning.encrypted_content` to continue a tool loop. Use `strict` functions and `text.format` |
| OpenRouter | Send `provider.require_parameters: true`, or a request may reach a host that ignores tools or schemas, and `provider.data_collection: "deny"` by default. Show which host answered |
| Local agent | `grandmath-cli mcp` offers the read and check tools over standard input and output, which every ACP agent must support. Zed's documentation says configured servers *may* be forwarded to external agents, so test this with each agent we name |

`GM-AGT-13` A local agent has tools of its own, such as a shell, that GrandMath does not control. The app says so before the first use. Its Lean output passes the same gate and its scenes the same checker.
Replies are read whole, not streamed: an answer is judged before it is shown, and steps are shown as they happen. Requests to Claude name API version `2026-10-21`.

`GM-AGT-14` Plain HTTP stays the transport, because one small client serves three providers. The official Rust SDK for Claude is in beta (0.5.0) and has the same crate name as Zed's GPL `anthropic` crate; do not confuse them (`GM-ARCH-3`).

### 8.6 Use cases

| Id | The learner says | What the agent does | What decides | Phase |
|---|---|---|---|---|
| **A1 Explain** | "What does this say?" | Explains a declaration, goal or error at the chosen level, with links to what it relied on | Links must exist in the index; the learner judges the words | 3 |
| **A2 Find** | "Is there a lemma for this?" | Rewrites the question into several searches, reads the candidates, ranks a few | Lean confirms that each candidate elaborates, and if asked that it applies | 3 |
| **A3 Draw** | "Animate this" when no template fits well | Writes a storyboard; `gm_author` turns it into a scene | Scene checker, layout check, learner | 3 |
| **A4 Finish a proof** | "Help me close this goal" | Drafts, compiles, reads errors, searches, retries | Proof gate | 3 |
| **A5 Tutor** | Works on an exercise | Gives the smallest useful hint, one level at a time | Lean checks the learner's own answer | 4 |
| **A6 Explain back** | Explains an idea or predicts a step in their own words | Compares it with the lesson's key points, asks about one gap | Advisory; never a grade | 4 |
| **A7 Plan a path** | "I want to understand modular forms" | Proposes topics and order from the index and existing paths | Graph check for cycles and missing topics, learner edits | 4 |
| **A8 Write it in Lean** | States a claim in words | Drafts the Lean statement, then reads it back from the Lean alone | Learner confirms the reading | 4 |
| **A9 Test a guess** | "Is this always true?" | Looks for a counterexample, then for a proof | Kernel, in both directions | 4 |
| **A10 Read a claim** | "What exactly does this repository prove?" | Gathers hypotheses, definitions, axioms and outside checks into one page | Facts from tools; no verdict | 4 |
| **A11 Prove Rust** | "Show this function is correct" | Drafts the specification and proof for Aeneas's output | Learner confirms the specification, then the gate | 4 |
| **A12 Long proof** | "Work on this theorem" | Splits it into lemmas as a map, proves them one by one, keeps what worked | Proof gate for each lemma and the whole | 5 |
| **A13 What changed** | Updates a repository | Describes changed statements that matter for the learner's paths | The difference is computed; only the words are the model's | 5 |

A1 to A4 share every part of the loop, so they come first. A5 to A7 teach. A8 to A12 are for research, where a wrong statement is the main danger.

### 8.7 Rules for the use cases

**Explaining and finding: A1, A2, A10, A13**

`GM-AGT-15` Each sentence about the library links to a declaration, file line or tool result. Links are resolved by the host; one that does not resolve is removed and marked. Sentences from general knowledge are labelled as such.
`GM-AGT-16` A2 searches the local index first. Online search services such as Loogle and LeanSearch are off by default; when on, the notice says that the query leaves the computer.
`GM-AGT-17` A10 keeps four things apart: what the Lean statement says, what the repository's text says, who checked what (`GM-RH-2`), and what was checked here. It does not say whether the claim is true.

**Drawing: A3**

`GM-AGT-18` The model writes a **storyboard**, not coordinates: template, parameters, and for each step a title, narration, anchor and optional question. `gm_author` computes positions, times and nodes. The same storyboard gives the same bytes, so `GM-AUT-2` holds after the model has finished.

```json
{
  "template": "T-recursion",
  "declaration": "Nat.gcd",
  "parameters": [
    { "name": "arguments", "value": "[48, 18]" }, { "name": "view", "value": "\"squares\"" }
  ],
  "steps": [
    { "show": "call:0", "title": "Start with 48 and 18",
      "narration": "Cut the largest square you can from a 48 by 18 board.",
      "question": { "ask": "How many 18 by 18 squares fit?", "answerFrom": "quotient:0" } }
  ]
}
```

Parameters are a list of names and JSON values, because strict schemas do not allow free keys. `gm_author` checks them against the template's types.

`GM-AGT-19` Numbers in a picture come from evaluation, never from the model. `answerFrom` and `show` name values that `gm_author` computed. A step that cannot be computed is marked as a schematic (`GM-RH-3`).
`GM-AGT-20` A storyboard may compose existing templates. A new kind of picture is a pull request with a template, not model output.
`GM-AGT-21` The learner can ask for changes in words ("slower", "use 21 and 13", "explain step 3 more simply"). The model edits the storyboard, and the app shows which steps changed.
`GM-AGT-22` The layout check samples every step's start, middle and end. It reports text outside the canvas, text overlapping text, and nodes left without a role, with the node's id. At most three repair rounds follow; then the best earlier scene or `T-statement` is shown. It is ordinary geometry and runs without a model. Templates written by hand must pass it too.

**Proving: A4, A9, A11, A12**

`GM-AGT-23` The goal's statement is fixed by the host before the loop starts and handed to the gate from there. The model never supplies the statement it is judged against.
`GM-AGT-24` The gate runs in a fresh process on the final text. A candidate that compiled during the loop is not yet accepted: proofs have passed a compile check while depending on `sorryAx`, which only the axiom report revealed.
`GM-AGT-25` After a failure the model receives the errors, the open goals and a short record of what was tried. The record is kept by code, as attempt, error class and position.
`GM-AGT-26` An accepted proof is followed by an offer, not a wall of text: explain it, draw it with `T-proof`, or remove it and try by hand.
`GM-AGT-27` A9 has exactly three answers. *False* needs a counterexample that Lean's kernel accepts as a proof of the negation. *Proved* needs the gate. Anything else is *Not settled*, with what was tried. A failed proof is not evidence that a statement is false.
`GM-AGT-28` A12 keeps a graph of lemmas in `.grandmath/blueprints/`, drawn with the Atlas. Each lemma is open, proved or abandoned. Lemmas that passed the gate are kept and reused. Before starting it shows a limit for the whole job, and it pauses at each tenth of it. It can resume after the app was closed.

**Statements: A8, A11**

`GM-AGT-29` A statement that compiles may still say something else. One study accepted 57.7% of an agent's statements as faithful although 87.2% compiled. So the app shows the draft, a reading made in a separate request that sees only the Lean, each definition used, and small true and false instances where they can be evaluated. It asks the learner to confirm.
`GM-AGT-30` Warn when the hypotheses are contradictory, when Lean proves the statement at once, or when it refutes it in general or at one of the small instances, as far as calculation can find out. Say "no problem found", never "correct".
`GM-AGT-31` The learner's confirmation is stored with the exact statement and its hash. If the text changes, the confirmation is gone. It is not a status of section 8.3.

**Teaching: A5, A6, A7**

`GM-AGT-32` In an exercise the assistant is the tutor. Hints have five levels: a question back, the idea, the name of a lemma, the next step, the full answer. The tutor starts at the first and moves up only when asked. Level 5 needs a separate click, and A4 is not offered inside an open exercise.
`GM-AGT-33` An exercise solved with level 4 or 5 counts as seen, not as learned. Its review comes sooner and is done without help.
`GM-AGT-34` The tutor sees the exercise, its reference solution, the learner's attempt and Lean's messages. Hints at levels 1 to 4 are searched for the reference solution's text before they are shown, and replaced by a written hint if it is there.
`GM-AGT-35` Reviews are scheduled by the ordinary algorithm of `GM-LRN-3` from recorded answers. A model does not estimate what the learner knows; published comparisons favour dedicated models for this. A6 may add a question to the next review, and the learner can remove it.
`GM-AGT-36` A7 uses only topics that exist or declarations in the index. A topic without a lesson is shown as missing, not invented. The result is a path file (`GM-LRN-1`) that the learner can edit.
`GM-AGT-37` What the learner wrote, and the record of answers, stay on the computer. They are sent only within the task where the learner is writing.

### 8.8 How agents are tested

`GM-AGT-38` Tests use recorded exchanges and a scripted model that can misbehave. Continuous integration needs no key and spends nothing.
`GM-AGT-39` A fixed task set is in `evals/`: 20 goals with the library pinned, 20 storyboards, 20 search questions, 20 claims to state in Lean of which half have a known trap, 20 guesses of which half are false, and 20 tutor dialogues that ask for the answer. Lean checks every reference proof, and that no trap says the same as the right statement. A draft counts as right only if it is the reference by definition; two true statements are always equivalent, so a proof of that would show nothing. The others are read by a person. A live run is started by a person, with `grandmath-cli ai eval`. It records model, date, tokens, cost and every outcome in `research/data/`. Results are reported with their number of tasks, also when they are poor.
`GM-AGT-40` A change to instructions, tools or default model is compared on that set before it ships.

| Gate | Must pass |
|---|---|
| **G3**, with A1 to A4 | A scripted model that changes the statement, uses `sorry`, adds an axiom or redefines a name is rejected, each in its own test. One that asks for an unknown tool, a path outside the repository or a network address gets an error and no effect. Instructions hidden in a doc comment cause no call outside the allowed tools. A refusal, a cut-off reply and a schema failure each end in the right state. The same storyboard gives the same bytes. Every storyboard in `evals/` ends in a valid scene, if need be the fallback. All three providers complete A1 and A4 in a recorded run |
| **G4**, with A5 to A11 | No hint at levels 1 to 4 contains the reference solution. An edited statement loses its confirmation. A true statement is never reported false, and a failed search reads *Not settled*. A path with a cycle is refused. In the learner sessions of G4, record which hints were used and how the later review without help went |
| **G5**, with A12 and A13 | A12 survives a forced quit without losing an accepted lemma, and stays within its limit. Each name A13 mentions is in the computed difference |

Success rates are reported, not required: they depend on the model and the day. What is required is that failure is safe and plainly shown.

### 8.9 Considered and left out

| Idea | Why not |
|---|---|
| Several agents that talk to each other | More cost and harder to follow. A separate reading in a fresh request (A8) is the one case with a clear reason |
| Agents that write React, TypeScript or scripts for a scene | Breaks `GM-SCENE-6` and the one-scene, two-renderers rule |
| A model as judge of proofs, learning or faithfulness | The kernel is better at the first. For the others the evidence is mixed; a person decides |
| Agents that commit, push, publish or open pull requests | The learner's name is on them. The Git panel is one click away |
| Agents that run overnight or on updates | Spending without the learner present; conflicts with `GM-AI-2` |
| Free web browsing | Brings in untrusted text and a way out for private text, for little gain over the index |
| Running the loop on a provider's servers | Repository text and learner records would be stored there, and only one provider would work |
| Training or fine-tuning a prover | Out of scope for version 1; the provider's models change faster |
| Voice | Useful, but not agentic. Narration from `steps` can use the system's voice later |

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
| `GM-PERF-1` | Frame time p95 ≤ 8.3 ms, p99 ≤ 16.7 ms with 2,000 painted nodes | `cargo bench -p gm_native`, and a recorded trace on the reference laptop |
| `GM-PERF-2` | Scene evaluation ≤ 20 ns per track | `gm_scene` bench; prototype measured 4.4 to 6.0 ns per four-value node |
| `GM-PERF-3` | `AnimateDeclaration` to first frame ≤ 300 ms when indexed | integration test |
| `GM-PERF-4` | Cold start ≤ 1.5 s, no more than 1.2 × Zed of the same commit | script |
| `GM-PERF-5` | Atlas opens either pilot in ≤ 1 s once indexed, ≤ 1.5 GB memory | script |
| `GM-SEC-1` | Repository builds, AI output and webview content are untrusted | sections 6.2, 7.2, 8 |
| `GM-SEC-2` | `cargo deny` and `npm audit` run in CI; lockfiles are committed | CI |
| `GM-A11Y-1` | Every stage works by keyboard, has `alt` text and a transcript from `steps` | test |
| `GM-A11Y-2` | With reduced motion set, steps change without tweening | test |
| `GM-A11Y-3` | Colour never carries meaning alone; text contrast is at least 4.5:1 | test |

Targets are goals until their gate passes. Nobody has measured them on the application yet.

## 12. Learning content

`GM-LRN-1` A path is a TOML file that lists topics, prerequisites, scenes and exercises. The graph must be acyclic.
`GM-LRN-2` Each topic has: picture, idea in words, one thing to change, one question to predict, the formal statement, one exercise in Lean or Rust.
`GM-LRN-3` Reviews follow a spaced schedule, stored locally.

**Pilot path A, towards `gln`:** greatest common divisors → modular arithmetic → matrices as motions → groups → GL₂ over a small field → representations and characters → the p-adic numbers → L-functions → modular forms → what reciprocity for GL(n) says.

**Pilot path B, towards the plane-colouring result in `openai/math`:** graphs → colourings → unit-distance graphs → the Moser spindle needs four colours → hexagons show seven are enough → what the repository claims about seven, and how its finite checks work.

Path B's first scenes need no library build. Its last step presents the repository's claim with status `claimed`.

## 13. Phases

A phase ends when its gate passes, not on a date. Durations are planning estimates for two to three engineers.

| Phase | Content | Gate |
|---|---|---|
| **0 Foundation**, 2 weeks | Workspace, CI, `gm_scene`, overlay spike | **G0:** a window opens with Zed's `workspace` and `editor`, one GrandMath panel and its own data folder, on macOS. `gm_scene` matches all golden files. If Zed cannot be linked from outside its workspace, fall back to a Git subtree with the same crate boundaries and record it |
| **1 First stage**, 4 weeks | `gm_native`, `gm_panel`, timeline controls, Euclid scene, brand | **G1:** the Euclid scene plays, scrubs and opens its anchor; `GM-PERF-1` and `GM-PERF-2` pass |
| **2 Lean route**, 5 weeks | Lean language support, `gm_repos`, `gm_index`, `gm_extract`, Atlas, `T-statement`, `T-proof`, `T-recursion` | **G2:** both pilots index within limits; a declaration in `Init` and one in each pilot open as scenes; an interrupted update leaves the old revision working |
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
| Zed's crates are not published as a stable library | Pin; two-weekly bump; G0 fallback. Theorem `overlay_conflict_free` covers text conflicts only, not interface changes |
| The overlay build has not been tried | First work of phase 0 |
| Webview stacking and keyboard focus | Native stage is the default; React stage is optional inside the IDE |
| Aeneas and the pilots need different Lean versions | Separate processes, JSON between them |
| The pilots' claims are new and not yet reviewed by mathematicians | Status labels; scenes say whose claim it is |
| Animations may entertain without teaching | Steps ask for a prediction; G4 includes learner feedback. Published meta-analysis finds a small average benefit, g = 0.23 |
| Nivo is released rarely | Adapter and fallback |
