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
| F6 | Ask an assistant on this computer, or Claude, OpenAI, DeepSeek, OpenRouter or a local agent, to explain, find, draft Lean code and draw scenes, with a proof gate |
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
| D20 | The index is one flat file of plain arrays, without a database. | Measured: 7.4 million declarations open and answer a search in under a second; a second scan reads only changed files. A database, hashes and a parser for the scan were planned and turned out to be unnecessary |
| D21 | GrandMath starts Lean's server through a small relay of its own. | Lean's server builds a file's imports as soon as the file opens. The relay turns that off until the learner asks (`GM-LEAN-3`) |
| D22 | Lean's colours come from `tree-sitter-lean` by Julian Berman and from Lean's server. | Zed offers Lean only as an extension from its registry, which GrandMath does not contact |
| D23 | `gm_compute` uses `wgpu` with one kernel of whole numbers. CubeCL was planned. | `wgpu` is the library below CubeCL and below many apps, reaches Metal, Vulkan and DirectX, and the one kernel we need is short. With whole numbers the graphics card and the processor give equal bits, which tests compare |
| D24 | No PJRT backend is shipped. | Measured in `research/data/pjrt_experiment.csv`: the same kernel through PJRT gives equal bits and is 2 to 9 times slower than ours on the same processor. No TPU was available to try |
| D25 | The webview uses `wry` directly. | `gm_web_host` is small, holds all `unsafe` code, and needs no second wrapper that follows GPUI at its own speed |
| D26 | One file of ours, `desktop/grandmath/src/parts.rs`, adds Zed's files, find, palette, terminal and problems to a window. | Zed puts its parts together in its binary, which cannot be linked. Git, Vim keys, the settings window and extensions are left out of version 1: each adds surface to learn, and none is needed for a lesson |
| D17 | Code owns an agent's workflow: one loop, and tools without a shell or network. | Assumed, G3. See section 8.4 and after |
| D18 | A model writes a storyboard; `gm_author` computes the scene. | Assumed, G3 |
| D19 | In exercises the assistant gives hints before answers. | Assumed, G4 |
| D30 | Local AI is the default, and Cloud AI a choice. | A new learner gets help without an account, a key or a cost. Measured: section 15.6 |
| D31 | The engine for a processor is Smiley Core from Nafs-Aql. | In Rust, small, by the same owner. Measured: 13 tokens a second with a 4B model on 4 cores |
| D32 | Models run in a process of their own, without a port. | A model needs gigabytes and may fail; the editor must survive both. Nothing else on the computer can talk to it |
| D33 | Graphics cards are served by llama.cpp, a program that the learner installs. | It covers NVIDIA, AMD and Apple, and newer models. Writing our own kernels for three makers would take longer than the rest of the project |
| D34 | Code searches and tries tactics before a model is asked. | Measured: 20 of 20 task goals and 18 of 20 held-out goals need no model (section 15.6) |
| D35 | Links between declarations are followed for goals and not for questions in words. | Measured: recall at 50 rises from 71.6 % to 80.0 % for goals; for sentences the links moved answers down |
| D36 | Only proofs that passed the gate are remembered, and only on this computer. | A memory of what a model said would keep its mistakes. Other work of the learner was never agreed to be sent |
| D37 | The assistant also answers open questions, in a conversation. | Ten set jobs left no place for "why?". The words of such an answer cannot be checked by code, so its sources and its Lean examples are |
| D38 | Topics and export of the graph are code from Nafs-Aql; its reading of text by a model is not taken. | A Lean library says itself what names what, so nothing has to be guessed from prose |
| D39 | The graph has a tab of its own, and its layout is code from Nafs-Aql in Rust. A scene of a graph stays as it is. | The map shows folders and not theorems. The layout runs in Rust, so that the app, the command line and a page show the same picture, and it keeps to operations with equal bits. Exact pushes between near nodes and one push for each distant cell place 1,000 things in 0.3 seconds, where the original compared every pair |

## 3. Architecture

```text
 learner
    |
 grandmath (binary, overlay on Zed) ------ gm_panel (stage, atlas, lens, assistant)
    |                                          |                 |
 Zed crates, pinned                        gm_native         gm_web_host
 workspace editor project lsp              GPUI painter      webview + React stage
 search terminal diagnostics                   |                 |
                                               +---- scene v1 ---+---- Studio (Tauri), browser
                                                       |
                         gm_author <--- gm_index ---> gm_layout ---> gm_compute
                             |              |
                          gm_ai        gm_extract (one Lean process per toolchain)
                             |              |
                         gm_verify      gm_repos ---- three first libraries, any repository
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
| `gm_layout` | Layering, ordering, clusters, with integers only | nothing | MIT |
| `gm_index` | Source scanner, import graph, declaration store, search | `memchr`, `rayon` | MIT |
| `gm_extract` | Runs the Lean extractor and the trace of a recursion, parses their JSON lines | `gm_author`, `gm_process` | MIT |
| `gm_lean` | What the editor needs for Lean without an editor: abbreviations, goals, finding Lean, the relay of D21 | `serde_json` | MIT |
| `gm_process` | Runs one program, listens to it and can stop it with its children | `rustix` | MIT |
| `gm_rust2lean` | Downloads and runs Charon and Aeneas, reports unsupported Rust | `gm_author`, `gm_index`, `gm_process`, `reqwest` | MIT |
| `gm_repos` | Registry, clone, update, publish, prune | `gm_process`, `toml`, system `git` | MIT |
| `gm_author` | Turns declarations into scenes with templates, draws maps, checks that texts can be read | `gm_scene`, `gm_layout`, `gm_index`, RaTeX for the size of formulas | MIT |
| `smiley_core` | The engine for local models on a processor, from Nafs-Aql | no GrandMath crate | Apache-2.0 |
| `gm_local` | Model list, downloads, the engine's process, the choice for this computer | `smiley_core`, `gm_ai` | MIT |
| `gm_graph` | Graph of a library, mathematical ideas, search, topics, analysis, pictures, export | `gm_index` | MIT; `louvain.rs`, `topics.rs`, `export.rs`, `web.rs`, `place.rs` and `view.rs` Apache-2.0 from Nafs-Aql |
| `gm_ai` | Provider clients, the assistant's loop, tools and use cases, limits, keys | `reqwest`, `keyring`, `gm_scene`, `gm_verify` | MIT |
| `gm_verify` | Proof gate, axiom report, and the sandbox for untrusted Lean | `tokio` | MIT |
| `gm_compute` | Sums of waves on the processor or the graphics card, and which is faster here | `rayon`; `wgpu` behind a feature | MIT |
| `gm_explore` | Lessons as functions of numbers, for sliders | `gm_author`, `gm_compute` | MIT |
| `gm_learn` | Paths, exercises and the schedule of reviews | `gm_explore`, `toml` | MIT |
| `gm_desk` | The assistant's index and templates, without a window | `gm_ai`, `gm_author`, `gm_index`, `gm_explore` | MIT |
| `gm_update` | Looks for a newer GrandMath and exchanges the files | `reqwest`, `sha2` | MIT |
| `gm_wasm` | Sliders, paths and reviews for the browser | `gm_explore`, `gm_learn`, `wasm-bindgen` | MIT |
| `gm_native` | Paints a scene with GPUI | `gpui`, `gm_scene`, RaTeX (D16) | MIT |
| `gm_web_host` | Serves and controls the React stage in a webview or the browser | `gpui`, `wry`, `gm_scene`, `gm_explore` | MIT |
| `gm_cli` | `grandmath-cli`: the same functions without a window | core crates | MIT |
| `lean/gate` | Lean program that compares two compiled files and replays the second in the kernel | Lean core only | MIT |
| `lean/extractor` | Lean program that prints declarations as JSON lines | Lean core only | MIT |
| `packages/stage` | React renderer `@grandmath/stage` | see section 6.2 | MIT |
| `apps/studio` | Studio: lessons, paths and the scene editor, in a browser or a Tauri window | `packages/stage`, `gm_wasm` | MIT |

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
| wry 0.58, tauri 2.13, wgpu 31.0, rayon 1.12 | crates.io |
| react 19.3, motion 15.1, @nivo 0.99, @react-three/fiber 9.8, three 0.188, @xyflow/react 13.1, d3 7.9, katex 0.19, vite 8.4, typescript 7.1, zod 4.6 | npm |

## 4. The shell

### 4.1 Overlay on Zed

`GM-SHELL-1` `desktop/grandmath` must depend on Zed crates by Git URL and the pinned commit. GPUI must resolve to exactly the commit that Zed pins, or GPUI types will not match.
`GM-SHELL-2` `desktop/Cargo.toml` must repeat the entries of Zed's `[patch.crates-io]` table that the app uses, because Cargo ignores patches declared by dependencies. `desktop/Cargo.lock` starts from Zed's own, so that shared dependencies keep the versions Zed tests. It moves past them only for known security faults; `desktop/deny.toml` names the ones that stay and why. Zed's `util` needs the feature `debug-embed`, or a debug build looks for Zed's assets in the folder it runs from.
`GM-SHELL-3` GrandMath must share no folder with an installed Zed. Zed's `APP_NAME` names the data, settings, log and cache folders, so `desktop/patches/zed/paths` changes that constant. `paths::set_custom_data_dir` alone is not enough: on macOS it leaves logs and caches in Zed's folders. It serves the `--data-dir` option, and must then be called before anything else.
`GM-SHELL-4` Start-up follows the order in Zed's `crates/zed/src/main.rs`, leaving out removed components. Logic in `crates/zed/src/zed.rs` is in a binary crate and cannot be imported; GrandMath writes its own `initialize_workspace`. It is written against public interfaces, not copied.
`GM-SHELL-5` If a Zed crate must change, use `[patch."https://github.com/zed-industries/zed"]` with a copy under `desktop/patches/zed/<crate>`, keep its GPL header and record why in `desktop/patches/zed/README.md`. Each patch needs an issue for its removal. `paths` is patched (`GM-SHELL-3`). No other crate is patched.
`GM-SHELL-6` `desktop/zed_bump.py` moves the pin: it shows which commit, patches and GPUI commit would change, writes them when asked with `--write`, and names the checks to run. A person reads the result and opens the pull request. Run it every two weeks. The pin never follows `main` automatically.

**Parts of Zed in a window:** the editor and its tabs, `language`, `languages`, `lsp`, `project_panel` (files), `search` (in a file and in all files), `file_finder`, `go_to_line`, `outline`, `command_palette`, `terminal_view` and `diagnostics` (problems). `desktop/grandmath/src/parts.rs` starts them (D26). Settings, also light or dark, are a file that explains itself, opened from the menu.

**Not initialised:** `collab_ui`, `call`, `channel`, `notifications`, `auto_update`, `auto_update_ui`, `onboarding`, `feedback`, `crashes`, `debugger_ui`, `dap_adapters`, `dev_container`, `journal`, `repl`, `edit_prediction_ui`, `copilot_ui`, `web_search_providers`, `agent_ui`, `git_ui`, `settings_ui`, `vim`, `extension_host`. Some remain linked because a kept crate depends on them. They must stay inactive.

`GM-SHELL-7` No telemetry, no crash upload, no Zed sign-in and no update check against Zed's servers. Linking `workspace` is enough to send usage data: the first build tried to reach `api.zed.dev` at start, although nothing started telemetry. So the defaults turn it off, and the shared web client refuses `zed.dev`. `desktop/check_window.py` must show that a fresh start asks for no web address.
`GM-SHELL-8` Name "GrandMath", bundle identifier `id.gaussian.grandmath`, icons, interface font and the themes GrandMath Light and GrandMath Dark from `brand/`. `brand/src/make_theme.py` stops if a text colour has too little contrast (`GM-A11Y-3`). The Zed name and logo must not appear except in credits. `brand/zed-overlay/` mirrors Zed's icon paths.

### 4.2 Languages

| Language | Support |
|---|---|
| Rust | Zed's built-in support with rust-analyzer |
| Lean 4 | New, in the overlay: `tree-sitter-lean` grammar, `lake serve` as language server behind the relay of D21, goals in the Lens, abbreviation input (`\alpha` → `α`) with the table of `vscode-lean4` |
| JavaScript, TypeScript, JSX, TSX, JSON, CSS, Markdown | Zed's built-in support |

Zed's built-in support downloads what a language needs when its first file opens, for example rust-analyzer from GitHub or Prettier from npm. Nothing about the learner's file is sent.

`GM-LEAN-1` The infoview must use Lean's own requests `$/lean/plainGoal` and `$/lean/plainTermGoal` first. Interactive widgets through `$/lean/rpc/*` are not in version 1; goals are shown as text.
`GM-LEAN-2` The Lean server runs with the toolchain of the file's own repository.
`GM-LEAN-3` Opening a file in a pilot repository must not start a build. The learner sees the cost and decides. `grandmath --lean-server` is the relay that sets `dependencyBuildMode` to `never` and passes everything else on. "Build imports" in the Lens says how many modules that means, and only then sends the one request that builds.
`GM-LEAN-4` Lean is looked for in the learner's shell, on the app's own search path and in `~/.elan/bin`. If it or the version that a project wants is missing, the Lens says which command installs it. GrandMath does not install it.
`GM-LEAN-5` Zed asks whether to trust a folder before any language server starts in it. Without trust a file can be read and animated, and Lean does not run.
`GM-LEAN-6` For a function that calls itself the Lens offers "Try it with". After a question Lean runs it on the learner's inputs, and `T-recursion` shows the calls beside the code.

### 4.3 Layout

| Area | Content |
|---|---|
| Left dock | **Atlas** (lessons, paths, libraries, search) or the file tree |
| Centre | Editor tabs and **Stage** tabs, side by side |
| Right dock | **Lens** (statement in words, goals, axioms, status) or the **Assistant** |
| Bottom dock | Terminal. The list of problems opens as a tab |

Actions are in the namespace `grandmath`: `ToggleAtlas`, `ToggleLens`, `ToggleAssistant`, `OpenStage`, `OpenWebStage`, `AnimateDeclaration`, `RustToLean`, `BuildImports`, `AddRepository`, `AttachFolder`, `TogglePlay`, `StepForward`, `StepBack`, `OpenSource`, `CheckForUpdates`, and `FocusNext` and `FocusPrevious` for Tab. The command palette finds them all. Default keys: `space` plays when the stage has focus, arrow keys step, `cmd-alt-a` (`ctrl-alt-a` on Linux and Windows) animates the declaration under the cursor.

### 4.4 Packages and updates

`desktop/package.py` makes a zip with the app for macOS, an archive and a `.deb` for Linux, and a zip and an installer for Windows. The workflow `packages` builds all of them, opens the packed app on each system and, for a tag, puts them in a draft release that a person publishes.

`GM-UPD-1` GrandMath looks for a newer version only when the learner chooses "Check for updates". It downloads after a question, compares the file with the SHA-256 that GitHub names for it, and installs when GrandMath restarts. A download that is damaged or is not GrandMath changes nothing.
`GM-UPD-2` Only an installation with the file `grandmath-package` updates itself. It names the download that the installation came from. A `.deb` or a copy built from source has none and is left to the system or the person who built it. If the exchange of files fails half-way, the old version comes back.
`GM-UPD-3` The checksum and the download come from the same place, so they show damage and not fraud by someone who controls the repository. Signing with certificates of Apple and Microsoft needs accounts that the project does not have yet. Until then macOS and Windows warn before the first start.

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
`GM-WEB-2` On macOS and Windows the stage is a tab of its own, opened with the arrow next to the timeline, or with "Show all of it" when the native stage leaves something out. macOS shows the view through GPUI's `NativeView`, Windows as a child window below the element's bounds. On Linux, where GPUI can show no webview, the same button opens Studio in the browser. It comes from a small server inside the app that answers only this computer, only under an address with a random secret, and only requests that name that address as their host.
`GM-WEB-3` A webview may draw over GPUI content, so menus and palettes must hide it or must be drawn by a path shown to stack correctly.

`GM-EDIT-1` Studio has an editor for scenes (`apps/studio/src/Editor.tsx`, on `@xyflow/react`). It shows the same picture as the stage at one moment, with a handle on each part. Everything it does is a function from a scene to a scene in `edit.ts`, and the result passes the same check as a file before it is taken.
`GM-EDIT-2` A scene that was edited has the origin `hand` and the status "illustration". It can no longer claim what a repository claims or what Lean has checked.
`GM-EDIT-3` Each change can be undone as a whole. Parts can be chosen, moved and changed by keyboard. The editor takes up to 400 parts.

### 6.3 Rust libraries considered

| Library | Use |
|---|---|
| GPUI paths | Chosen for the native stage: same window, same device, no extra renderer |
| `wgpu` | For sums in `gm_compute` (D23). Not for drawing |
| `vello` | Later, for off-screen export and dense graphs |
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
`research/index_pilots.py` measures this on the real libraries; its results are in `research/data/index_pilots.csv`.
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

`GM-R2L-1` Use the Charon commit in Aeneas's `charon-pin`. A mismatch is a hard error. GrandMath downloads the release that Aeneas publishes for the pinned commit, after the learner agreed, and compares it with a SHA-256 in `crates/gm_rust2lean/src/tools.rs`. Aeneas has releases for Linux and for Apple Silicon.
`GM-R2L-2` Report unsupported Rust before running: `unsafe`, concurrency, `return` inside nested loops, jumps to an outer loop, generic types instantiated with mutable references. The report reads syntax and knows no types, so it can miss a case. It is a warning: Aeneas translates the rest, and a function that it cannot translate is shown as missing.
`GM-R2L-3` Mark the result "proved about the translated function". The translation is trusted, not proved (`spec_transfer` has it as a hypothesis). The scene of a translation (`T-translation`) ends with this.
`GM-R2L-4` Generated files go to `.grandmath/rust2lean/` and are never edited by hand. Learner proofs live in `.grandmath/proofs/`, which GrandMath writes once, with a theorem to fill in for each function.
`GM-R2L-5` Charon compiles the package, which runs its build script and macros, so it needs the learner's consent as in `GM-EXT-5`.

### 7.4 From declaration to scene: `gm_author`

A declaration gets the first of these that fits:

| Template | Applies to | Picture |
|---|---|---|
| `T-recursion` | recursive functions, with the learner's own inputs | the calls, step by step |
| `T-translation` | a Rust function or type and its translation | both side by side, then what the translation adds and leaves open |
| `T-proof` | any theorem | its dependencies in layers, then the statement |
| `T-statement` | everything else | the statement, symbol by symbol |

Matrices, groups, graphs, colourings, lattices and surfaces are not guessed from a declaration. A template that recognises them by their type would sometimes show a picture that is about something else. They are lessons in `gm_explore` instead: functions of numbers, chosen by a person or by the assistant's storyboard. A running example of a translated Rust function (`T-recursion` after `T-translation`) is not in version 1.

`GM-AUT-1` Every declaration gets at least `T-statement`.
`GM-AUT-2` The same input must give the same bytes.

## 8. AI

### 8.1 Providers

| Provider | Endpoint | Notes |
|---|---|---|
| **Local AI**, the default | none; a process of GrandMath | see section 15 |
| Claude | `POST https://api.anthropic.com/v1/messages` | default model `claude-opus-5-6`; changeable |
| OpenAI | `POST https://api.openai.com/v1/responses` | default `gpt-6.2-sol`; changeable |
| DeepSeek | `POST https://api.deepseek.com/beta/chat/completions` | the answer comes through a strict tool, because it offers no answer schema |
| OpenRouter | `POST https://openrouter.ai/api/v1/chat/completions` | changeable; keeps hosts out that store or train, unless the learner allows it |
| Local agent | `grandmath-cli mcp`: GrandMath's read and check tools over standard input and output | uses the agent's own sign-in; the agent runs outside the app |

`GM-AI-1` Keys live in the system keychain. They never enter settings files, logs, scenes or the webview.
`GM-AI-2` Nothing is sent until the learner has set a key and asked a question. The first request to each provider shows what will be sent.
`GM-AI-3` Limits per task: 8 attempts, 200,000 output tokens, 10 minutes. Each is a setting.
`GM-AI-5` Each provider has a short list of models that are strong at mathematics, with where that is known from and their prices. Any other model can be typed in.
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

An agent is a loop: a model asks for a tool, GrandMath runs it, the model reads the result, until the task is done or a limit is reached. The sources behind this part, with what each one showed and how closely we read it, are in `research/agentic-ai.md`. Section 15.6 has the first measurements.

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
`GM-AGT-3` The learner sees each step as it happens in the Assistant, can stop it, and can read the whole exchange later. Stopping ends requests and Lean processes within 1 second.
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
| `read_topics` | The largest topics of the library, with their ideas and most used declarations (A14 and outside agents) | `gm_graph` | read |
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
| **A14 Ask anything** | "Why does it need that?" | Answers an open question, and goes on from the last answer. Looks things up first, and may show a Lean example | Links must exist in the index; Lean reads the example; the learner judges the words | 11 |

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
`GM-AGT-27` A9 has exactly three answers. Code first tries small numbers, up to three at a time, and then the tactics of `GM-LOC-10`. *False* needs a counterexample that Lean's kernel accepts as a proof of the negation. *Proved* needs the gate. Anything else is *Not settled*, with what was tried. A failed proof is not evidence that a statement is false.
`GM-AGT-28` A12 keeps a graph of lemmas in the folder `blueprints` of the app's data, because a library is never written to. The Assistant shows it as a list: each lemma's state, its idea, and the lemmas it builds on. Each lemma is open, proved or abandoned. Lemmas that passed the gate are kept and reused. Before starting it shows a limit for the whole job, and it pauses at each tenth of it. It can resume after the app was closed.

**Statements: A8, A11**

`GM-AGT-29` A statement that compiles may still say something else. One study accepted 57.7% of an agent's statements as faithful although 87.2% compiled. So the app shows the draft, a reading made in a separate request that sees only the Lean, each definition used, and small true and false instances where they can be evaluated. It asks the learner to confirm.
`GM-AGT-30` Warn when the hypotheses are contradictory, when Lean proves the statement at once, or when it refutes it in general or at one of the small instances, as far as calculation can find out. Say "no problem found", never "correct".
`GM-AGT-31` The learner's confirmation is stored with the exact statement and its hash. If the text changes, the confirmation is gone. It is not a status of section 8.3.

**Teaching: A5, A6, A7**

`GM-AGT-32` In an exercise the assistant is the tutor. Hints have five levels: a question back, the idea, the name of a lemma, the next step, the full answer. The tutor starts at the first and moves up only when asked. Level 5 needs a separate click, and A4 is not offered inside an open exercise.
`GM-AGT-33` An exercise solved with level 4 or 5 counts as seen, not as learned. Its review comes sooner and is done without help.
`GM-AGT-34` The tutor sees the exercise, its reference solution, the learner's attempt and Lean's messages. Hints at levels 1 to 4 are searched for the reference solution's text before they are shown, and Lean tries whether the hint or code in it is a whole proof. If so, a written hint takes its place.
`GM-AGT-35` Reviews are scheduled by the ordinary algorithm of `GM-LRN-3` from recorded answers. A model does not estimate what the learner knows; published comparisons favour dedicated models for this. A6 may add a question to the next review, and the learner can remove it.
`GM-AGT-36` A7 uses only topics that exist or declarations in the index. A topic without a lesson is shown as missing, not invented. The result is a path file (`GM-LRN-1`) that the learner can edit.
`GM-AGT-37` What the learner wrote, and the record of answers, stay on the computer. They are sent only within the task where the learner is writing.

**Open questions: A14**

`GM-AGT-41` An open question gets the last six turns of the conversation, the declaration at the cursor and the nearest declarations. Each sentence names a source that code looks up, or says that it is general knowledge. Lean compiles an example before the learner sees it. If it still fails after two corrections, it is shown with that verdict. That an example compiles is never called a proof.
`GM-AGT-42` A conversation belongs to one provider. When the learner changes the provider it begins again, so that what was asked of Local AI is never sent to the cloud. It lives in the window and is not stored, apart from the record of each exchange (`GM-AGT-3`).
`GM-AGT-43` In an exercise an open question explains ideas and shows no code (`GM-AGT-32`).

### 8.8 How agents are tested

`GM-AGT-38` Tests use recorded exchanges and a scripted model that can misbehave. Continuous integration needs no key and spends nothing.
`GM-AGT-39` A fixed task set is in `evals/`: 20 goals with the library pinned, 20 storyboards, 20 search questions, 20 claims to state in Lean of which half have a known trap, 20 guesses of which half are false, 20 tutor dialogues that ask for the answer, and 12 open questions. Lean checks every reference proof, and that no trap says the same as the right statement. A draft counts as right only if it is the reference by definition; two true statements are always equivalent, so a proof of that would show nothing. The others are read by a person. A live run is started by a person, with `grandmath-cli ai eval`. It records model, date, tokens, cost and every outcome in `research/data/`. Results are reported with their number of tasks, also when they are poor.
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
trust = "ask"             # version 1 always asks before a build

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
`GM-REPO-3` GrandMath fetches one commit without its history (`--depth 1`), and only the Lean files and the files that describe the project. The Atlas says what it is fetching and can stop. The Riemann hypothesis repository takes 41 MB this way; a full clone of `gln` takes about 1.8 GB.
`GM-REPO-4` An existing local clone may be attached read-only. GrandMath must not write into it.
`GM-REPO-5` URLs must be `https` or `ssh`. Names that start with `-` are refused, `--` separates arguments, hooks and submodules are off, Git LFS is not fetched by default.
`GM-REPO-6` Adding a repository asks for a URL only. Root, toolchain and index files are detected.

## 10. Compute: `gm_compute`

| Backend | Route | State |
|---|---|---|
| Processor | `rayon`, always present | used everywhere, also in the browser on one thread |
| Graphics card: Apple, NVIDIA, AMD, Intel | `wgpu`: Metal, Vulkan, DirectX 12 (D23) | used by the desktop app when it is faster |
| TPU and other accelerators | PJRT | tried, not shipped (D24) |

```rust
pub trait Backend: Send + Sync {
    fn name(&self) -> &str;
    fn run(&self, job: &Job) -> Result<Vec<i32>, ComputeError>;
}
```

There is one kernel: a sum of waves at every place of a grid. It draws the surfaces and the curves of the zeta function. Layouts take a few milliseconds on the processor and stay there. Drawing always uses the system's graphics card through GPUI.

`GM-CMP-1` Calibrate once per machine: fit fixed and per-item cost for each backend, store them in `devices.json` in the app's data folder, and dispatch to the cheapest. The app does this in the background, so the first picture does not wait. A graphics card that is only simulated on the processor is not used.
`GM-CMP-2` Any device error falls back to the processor and is logged.
`GM-CMP-3` Results are whole numbers computed with whole numbers, so they are equal on every device. Tests compare the backends bit by bit; CI does so with a simulated card.

`research/pjrt_experiment.py` runs the same sum through PJRT. Bits are equal in all four sizes, and it took 2 to 9 times as long as the processor backend on the same machine. Nothing here was measured on a TPU.

## 11. Performance, safety, accessibility

| Id | Target | How it is measured |
|---|---|---|
| `GM-PERF-1` | Frame time p95 ≤ 8.3 ms, p99 ≤ 16.7 ms with 2,000 painted nodes | `cargo bench -p gm_native` in `desktop/`; measured p95 6.8 ms and p99 7.6 ms to draw on a cloud machine. Handing the frame to the graphics card is measured on a Mac in CI, and on the reference laptop before release |
| `GM-PERF-2` | Scene evaluation ≤ 20 ns per track of up to 8 keys | `cargo bench -p gm_scene`; measured 6.1 ns with 2 keys, 14.3 ns with 8 and 63 ns with 64, where the time goes to reading 38 MB of keys |
| `GM-PERF-3` | `AnimateDeclaration` to first frame ≤ 300 ms when indexed | integration test |
| `GM-PERF-4` | Cold start ≤ 1.5 s, no more than 1.2 × Zed of the same commit | script |
| `GM-PERF-5` | Atlas opens either pilot in ≤ 1 s once indexed, ≤ 1.5 GB memory | script |
| `GM-SEC-1` | Repository builds, AI output and webview content are untrusted | sections 6.2, 7.2, 8 |
| `GM-SEC-2` | `cargo deny` and `npm audit` run in CI, for the app the check of known faults (`desktop/deny.toml`); lockfiles are committed | CI |
| `GM-A11Y-1` | Every stage works by keyboard, has `alt` text and a transcript from `steps` | test |
| `GM-A11Y-2` | With reduced motion set, steps change without tweening | test |
| `GM-A11Y-3` | Colour never carries meaning alone; text contrast is at least 4.5:1 | test |
| `GM-A11Y-4` | In the app, Tab reaches every control of our panels and Enter presses it. Controls, pictures and texts have names for a screen reader, which says each new step when the animation stands still | `gm_panel` tests, `check_lessons.py`, `check_screen_reader.py` (Linux, AT-SPI) |
| `GM-A11Y-5` | axe-core finds no violation on any kind of page in Studio | `apps/studio/test/a11y.e2e.mjs` |

Targets are goals until their gate passes. Measured numbers are in `research/data/`.

## 12. Learning content

`GM-LRN-1` A path is a TOML file that lists topics, prerequisites, scenes and exercises. The graph must be acyclic.
`GM-LRN-2` Each topic has: picture, idea in words, one thing to change, one question to predict, the formal statement, one exercise in Lean or Rust.
`GM-LRN-3` Reviews follow a spaced schedule, stored locally.

**Pilot path A, towards `gln`:** greatest common divisors → modular arithmetic → matrices as motions → groups → GL₂ over a small field → representations and characters → the p-adic numbers → L-functions → modular forms → what reciprocity for GL(n) says.

**Pilot path B, towards the plane-colouring result in `openai/math`:** graphs → colourings → unit-distance graphs → the Moser spindle needs four colours → hexagons show seven are enough → what the repository claims about seven.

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
| **4 Rust route and learning**, 5 weeks | `gm_rust2lean`, paths A and B, reviews, scene editor | **G4:** a Rust function becomes a Lean proof and a scene; five learners finish one path and their feedback is recorded |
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
| There is no sandbox for Lean on Windows yet, and Apple calls `sandbox-exec` deprecated although it still works | On Windows the tools that compile a model's code stay off. On macOS, check each new system before release |
| A Lean statement can compile and say something else than was meant | The learner compares the two and decides (`GM-AGT-29`) |
| Zed's crates are not published as a stable library | Pin; two-weekly bump; G0 fallback. Theorem `overlay_conflict_free` covers text conflicts only, not interface changes |
| Nobody has used the app on Windows yet | CI builds the package and opens the packed app there. Lean tools of the assistant stay off |
| Webview stacking and keyboard focus | Native stage is the default; React stage is optional inside the IDE |
| Aeneas and the pilots need different Lean versions | Separate processes, JSON between them |
| The claims of these repositories are new, and we found no completed review of them | Status labels; scenes say whose claim it is, and who has checked what (`GM-RH-1`, `GM-RH-2`) |
| Animations may entertain without teaching | Steps ask for a prediction; G4 includes learner feedback. Published meta-analysis finds a small average benefit, g = 0.23 |
| Nivo is released rarely | Adapter and fallback |

## 15. Local AI and the knowledge behind it

Findings and sources are in `research/hybrid-ai.md`. Words like **must** have the same force as elsewhere.

### 15.1 How it fits together

One assistant (section 8) serves Local AI and Cloud AI: the same use cases, tools, checks and gate. What differs is the transport. `gm_local::Hybrid` gives the address `local:` to a process on this computer and everything else to the network.

```
question -> code looks things up (gm_graph) -> code tries tactics (Lean) -> accepted? done
                                                   |
                                                   v
                            model: local process, or provider by key
                                                   |
                                                   v
                                answer -> check by code or gate -> learner
```

### 15.2 Requirements

`GM-LOC-1` Local AI is the default. It **must** work without a key, a notice or a network, once a model is there.
`GM-LOC-2` A request for Local AI **must** never leave the computer. The address `local:` is refused by everything that sends to the network, and GrandMath never changes the provider by itself.
`GM-LOC-3` A download happens only when the learner asks. It is pinned to a commit, resumes after a break, and is used only when its size and SHA-256 are right.
`GM-LOC-4` Smiley Core runs as a process of its own that reads and writes JSON lines on its standard input and output. It opens no port, knows no key and writes no file. When the app ends, it ends.
`GM-LOC-5` Only models that fit are offered: memory for the weights, the context and the rest of the computer, and a speed that a person can wait for. One is recommended. The others are listed with the reason why not.
`GM-LOC-6` An answer **must** fit its schema. The engine allows only words that keep it valid, so that a small model cannot fail at the form.
`GM-LOC-7` After a mistake a local model starts again with the question, what it found, its last answer and a list of failed attempts. A reply that repeats itself is stopped.
`GM-LOC-8` Settings: where it runs, the model, effort, limits, the folder of the models, and when memory is given back. Each has a default that works.
`GM-LOC-9` Accepted proofs are remembered in one file that the learner can read and delete. The gate decides again before an old proof is used. A cloud provider **must** never see them.
`GM-LOC-10` Before a model is asked for a proof or about a guess, code tries the usual tactics, in processes that end after 30 seconds. What it finds passes the same gate. A learner who asks for a certain kind of proof, or switches this off, goes to the model at once.
`GM-LOC-11` Before a model is asked to find or prove something, code searches the library and puts the ten nearest declarations into the question. When Lean does not know a name, similar ones are added to what it said.
`GM-LOC-12` With a graphics card, GrandMath uses `llama-server` if it is installed and the model fits on the card. If that fails for any reason, the processor takes over and the learner is told. `llama-server` must be build 11556 or newer: older ones load newer models without a warning and answer with nonsense. It is the one engine with a port. The port is free at random and open to this computer only, nobody is answered without a key that is made for each start, and the key goes to the program through its environment, where other accounts cannot read it. Cards of Macs with Intel processors are used only when the learner asks for it.
`GM-LOC-13` For a picture, a local model chooses the template and its numbers from the four templates that fit the wish best, and the template tells it in its own checked words. Sentences of a small model about a picture were often wrong. If nothing fits, it says so and the learner gets the fallback.

### 15.3 Models

`crates/gm_local/src/models.json` holds the list: what a model is for, its licence, where it comes from, its size and hash, what it needs, and its reported results with their source. `grandmath-cli local` shows which of them fit. Ranks in the list are provisional until `evals/` has been run with each.

### 15.4 Graph and ideas

`GM-KG-1` Nodes are the declarations of a library. An edge says that a statement names another declaration, or that a proof uses it. Both come from the index and are labelled "from source text" like everything of tier S.
`GM-KG-2` Ideas are data in `ideas.json`: a name, a kind, the parts of Lean names that stand for it, and how people say it. Adding one needs no code.
`GM-KG-3` A question in words is searched by words and ideas. Rankings of different kinds are joined by their places, not their scores.
`GM-KG-4` A goal is searched by words, and by following links from the theorems most like it. Results that say the same for another type are left out.
`GM-KG-5` Up to 2,600 modules are read in full: 76,705 declarations in 1.5 seconds on 4 cores (`research/data/graph-pictures.json`). Beyond that the assistant searches names only, and pictures follow `GM-KG-11`.
`GM-KG-6` The groups of declarations that belong together are the topics of a library. Each is shown with the ideas in its names and the declarations that its others use most. No model is asked. The assistant reads them for questions about a whole library.
`GM-KG-7` The graph can be written for other programs, as JSON, Turtle, JSON-LD, GraphML or the two CSV files of Neo4j, with its schema: declarations, modules and ideas, joined by `states`, `uses`, `in_module`, `imports` and `about`. It is checked against that schema before it is written, and no file is replaced.

`GM-KG-8` A picture shows one of three things: what the library rests on (PageRank over who names whom, with no part of the library filling more than a fifth), one declaration with the fifty nearest to it (a short personalised PageRank in both directions, where a rare name counts more), or the shortest chain by which one declaration rests on another. It **must** say how many things there are in all and how many links it leaves out.
`GM-KG-9` Places come from a layout of springs and pushes in `gm_graph`, with `+ - * /` and the square root only, and are rounded to whole thousandths. The same graph has the same picture on every computer, in the app and as SVG. Circles do not touch. Names do not cover each other or other circles, except those of what is chosen.
`GM-KG-10` In the app a picture can be zoomed, moved, walked through, searched by name, seen one group at a time, and saved as SVG. All of it except dragging works from the keyboard, and a screen reader says what is chosen. With reduced motion nothing glides. Colour is never the only sign: groups are named, and lines from proofs are broken.
`GM-KG-11` Of a library with more modules than `GM-KG-5` allows, the picture shows the modules and who imports whom, which needs no file. For a declaration, the 400 modules nearest to its own are read, and the picture says so.

Louvain's method, the topics, the export, the walk, the layout and the choice of what to show are code from Nafs-Aql, changed for Lean libraries. Its graph page for documents was the model for the one in the app.

### 15.5 Cloud AI beside it

Keys, consent and prices follow section 8.1. The assistant says with each answer where it came from. When Local AI cannot do something, it says so and does not go elsewhere.

### 15.6 Measured

With Qwen3 4B on a shared 4-core processor, tactics first (`research/local_evals.py`, `research/data/local-evals.txt`). A theorem counts when the gate accepts the proof, a question when a right name is in the answer.

| Task | Good | Median |
|---|---|---|
| Questions in words, used while building | 18 of 20 | 39 s |
| Questions in words, held out | 15 of 20 | 30 s |
| Theorems, used while building, by tactics alone | 20 of 20 | 4 s |
| Theorems, held out | 18 of 20, all by tactics | 4 s |
| First 6 held-out theorems, model alone | 0 of 6 | 241 s |

Retrieval is in `research/data/graph-search.json`. A second model that searches by meaning raised 40 questions from 32 to 35 right in the first ten, for about 20 seconds each on a processor, and was left out (`research/search_by_meaning.py`). Not measured: cloud models, which need keys, a graphics card, and the speed of each model on a quiet computer.
