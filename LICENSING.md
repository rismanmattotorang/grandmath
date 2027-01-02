# Licensing

| What | Licence |
|---|---|
| Everything written for GrandMath in this repository: every crate, the React package, the Lean extractor, documents | MIT, see [LICENSE](LICENSE) |
| Zed crates that the desktop app links, such as `workspace`, `editor` and `project` | GPL-3.0-or-later, owned by Zed Industries and contributors |
| The Lexend font in `brand/fonts` and KaTeX's fonts in the app | SIL Open Font License 1.1, see [brand/fonts/OFL.txt](brand/fonts/OFL.txt) |
| The table of abbreviations in `crates/gm_lean/src/abbreviations.json`, from `leanprover/vscode-lean4` | Apache-2.0 |
| The Lean grammar `tree-sitter-lean` and the colour rules in `desktop/gm_panel/src/lean/highlights.scm`, adapted from it | MIT, Julian Berman |
| Smiley Core in `crates/smiley_core`, and `louvain.rs`, `topics.rs`, `export.rs`, `web.rs`, `place.rs` and `view.rs` in `crates/gm_graph/src`, from [Nafs-Aql](https://github.com/rismanmattotorang/nafsaql) | Apache-2.0, Copyright 2026 Dirac R&D Team, see [crates/smiley_core/NOTICE](crates/smiley_core/NOTICE) |
| Models for Local AI. The app downloads them from Hugging Face when a learner asks; they are not part of GrandMath | Each has its own licence, shown before the download. All in the list are Apache-2.0 or MIT |
| GPUI and Zed's `extension_api` | Apache-2.0 |
| **The built GrandMath desktop app**, because it links Zed's GPL crates | GPL-3.0-or-later as a whole, see [LICENSES/GPL-3.0-or-later.txt](LICENSES/GPL-3.0-or-later.txt) |
| Charon and Aeneas, which the app downloads when a learner asks for Rust to Lean. They run as programs of their own and are not part of GrandMath | Apache-2.0 |
| GrandMath Studio, the React package, the command-line tool and the library crates, which link no Zed GPL crate | MIT, plus the notices of their own dependencies |

What this means in practice:

- Anyone may reuse GrandMath's own source under MIT, including in closed products.
- Anyone who distributes the desktop app must offer its complete source under GPL-3.0-or-later. MIT does not remove that duty, because only Zed's copyright holders can relicense Zed.
- Code copied from a Zed GPL crate stays GPL-3.0-or-later. It is not allowed in the MIT crates. If a patch to Zed is ever needed, it lives under `desktop/patches/zed/` with a GPL header.
- Only `desktop/grandmath` and `desktop/gm_panel` may depend on Zed's GPL crates. `cargo deny` checks this.

This describes how the project is organised. It is not legal advice.
