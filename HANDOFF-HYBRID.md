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

- **Settings area and window.** `desktop/gm_panel/src/assistant/{local,local_pane,setup}.rs`. `desktop/check_local.py` plays it with a real model.
- **Graphics cards** through `llama-server` (`crates/gm_local/src/llama.rs`), tried with Qwen3.5 4B on a processor only.
- **Measured**: section 15.6 of `SPECS.md`. Search by meaning was tried and left out.
- **Documents**: README, `docs/guide/`, the website in `site/`, the film in `film/`, the paper in `paper/`. Pictures come from the `check_*.py` scripts with `GM_SCALE=2` and `--pictures`, and from `apps/studio/pictures.mjs`.

## Next

1. Pages must be set to "GitHub Actions" once (Settings, Pages, Source). Then `.github/workflows/site.yml` publishes the website from `main`.
2. Local against Cloud on the same task sets. Needs keys.
3. Gate G10 on a computer with a graphics card.
4. A release: push a tag `v0.1.0`, and `packages.yml` publishes the packages.

## Good to know

- `GRANDMATH_MODELS` names another folder for the models.
- Tests of the engine with a real model skip when there is none.
- `ai eval … --model-only` leaves out the tactics, to see what the model itself can do.
- Cloud providers have never been called: that needs the owner's keys.
