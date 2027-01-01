# Handoff: hybrid AI

State of phases 6 to 11, for whoever goes on with them. `HANDOFF.md` has the rest. Update this file with every push.

## Read first

`research/hybrid-ai-brief.md` is the order of work, section 15 of `SPECS.md` the contract, and `research/hybrid-ai.md` what we learned and where from.

## Done

- **Local engine.** `crates/smiley_core` (from Nafs-Aql) and `crates/gm_local`. Try it: `grandmath-cli local`, `grandmath-cli local get`, `grandmath-cli local try qwen3-4b "What is a prime number?"`.
- **Providers.** Local AI by default, Claude, OpenAI, DeepSeek, OpenRouter, each with a short list: `grandmath-cli ai models`.
- **Knowledge.** `crates/gm_graph`. Measure it: see `research/data/graph-search.json`, which names its two programs.
- **Agent.** Look-up, tactics, hints and memory are in `crates/gm_ai/src/cases/finish.rs`, `by_code.rs`, `memory.rs` and `task.rs`.
- **Task sets.** `evals/` and `evals/held-out/`. Do not tune on the second.

## Next

1. One settings area in the app. `desktop/gm_panel/src/assistant/setup.rs` must use `gm_local::Hybrid` in place of `Web`, and the app's `main` must answer to `local-engine` before it opens a window, as `grandmath-cli` does.
2. `llama-server` works (`crates/gm_local/src/llama.rs`), tried with Qwen3.5 4B on a processor. It has not been tried on a real graphics card.
3. Search by meaning was tried and left out: 35 instead of 32 of 40 questions have the right answer among ten, for about 20 seconds more each on a processor. With a graphics card it may be worth it.
4. Phase 11, after phases 3 to 5 are on `main`.

## Good to know

- `GRANDMATH_MODELS` names another folder for the models.
- Tests of the engine with a real model skip when there is none.
- `ai eval … --model-only` leaves out the tactics, to see what the model itself can do.
- Cloud providers have never been called: that needs the owner's keys.
