# GrandMath: the revised prompt

This is the original request, made precise enough to execute and to check. Work in this repository follows it. Where the request left a choice open, the choice is listed under "Readings".

## Role and outcome

Act as the principal engineer and researcher of GrandMath. Deliver a desktop IDE, built from Zed, in which a person relearns mathematics by watching, scrubbing and editing animations that come from Lean and Rust code. The learner should meet a picture first, the idea second and the formal statement last.

## Inputs

| Input | Role |
|---|---|
| `zed-industries/zed`, `zed-industries/gpui` | Base of the IDE and its UI framework |
| `constantterm/gln` | Pilot 1: Lean library with claimed results for GL(n) |
| `openai/math` | Pilot 2: manuscripts, Lean library, Rust and Python generators |
| `AeneasVerif/charon`, `AeneasVerif/aeneas` | Rust to Lean route |
| The learner's own folders and any further GitHub repository | Added at run time |

## Requirements

1. **Shell.** Use Zed's workspace, editor, project, terminal, Git and agent components. Rust and Lean are first-class. JavaScript, TypeScript and React stay supported because animations are written in them. Remove collaboration, calls, billing, telemetry and everything else that does not serve learning. Carry GrandMath's own name, icon and data folders.
2. **Lean to animation.** Lean declarations → JSON → Rust → two renderers: native GPUI and React. Nivo draws charts. Tauri hosts the same React stage outside the IDE.
3. **Rust to animation.** When no Lean exists: Rust → Charon → Aeneas → Lean functions → the learner's specifications and proofs → the same JSON.
4. **Repositories.** Clone the pilots, show when upstream has moved, update on request, and add any GitHub repository the same way.
5. **AI.** Connect to Claude, OpenAI or OpenRouter with the learner's own key, or to a local agent. AI may write Lean code and scenes. It may never decide that a statement is proved.
6. **Acceleration.** Use CPU and GPU, and allow TPU and other devices, without making any of them necessary.
7. **Performance.** 120 frames per second is the target, 60 the floor, on a laptop, with graphs drawn from libraries of more than 100,000 modules.

## Method

1. Read the source before deciding. Cite the file, commit or measurement.
2. State each architectural decision as a problem, give a hypothesis, and prove the proposition that supports it. Check the proof in Lean when it can be formalised.
3. Separate three kinds of support: *proved* (Lean or paper proof), *measured* (script and data in `research/`), and *assumed* (named, with the test that will settle it).
4. Record hypotheses that turned out false.
5. Compare alternatives and choose one. Prefer maintained libraries with permissive licences.

## Deliverables and acceptance

| Deliverable | Accepted when |
|---|---|
| `proofs/` | `lake build` passes with no `sorry` |
| `SPECS.md`, `spec/` | A developer can start phase 0 without asking a design question; the example scene passes the checker |
| `CLAUDE.md` | Gives commands, boundaries and the definition of done |
| `paper/` | IEEE format, TikZ figures inside the column or page width, citations verified, appendix with specification and roadmap, author Gaussian R&D Team |
| README and brand | Landing-page quality, no Mermaid |
| Application | Phase gates in `SPECS.md` pass |

## Truthfulness rules

- Theorems in the pilot repositories are presented as those repositories' claims until the checks in `SPECS.md` pass on the learner's machine. Even then the app says "kernel-checked", which is a statement about the formal text and not about its informal reading.
- An animation is an illustration. It is never labelled as a proof.
- No benchmark figure is published without the script that produced it.

## Readings

- "Learn codes" means Lean code.
- "gln" is `constantterm/gln` and "OpenAI math" is `openai/math`. Both clones are in the owner's local folder.
- "XPU" means any accelerator reached through a plug-in backend.
- "Validated mathematically" covers what mathematics can settle. Claims about software and people need measurements, and are marked so.
- GrandMath's own code is MIT, by the owner's instruction. The built desktop app is GPL-3.0-or-later because it links Zed. See `LICENSING.md`.
