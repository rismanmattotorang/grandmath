# Hybrid AI: the brief

The owner's request of 1 January 2027, made exact. It was written before the work began, and is the order of work for phases 6 to 11 of `ROADMAP.md`.

## Goal

GrandMath is a place to learn mathematics with AI that checks itself. A learner chooses where the AI runs:

- **Local AI**, the default. A model on the learner's own computer, with no key, no account and no network after the download.
- **Cloud AI**, by choice. Claude, OpenAI, DeepSeek or OpenRouter with the learner's own key.

Both run the same assistant with the same tools and the same checks. The aim is that a learner gets help of similar use from both, and that we say by measurement how near that is.

## What to build

1. **Cloud AI.** Direct calls to the four providers. Settings that cover model, effort, limits, prices, keys and consent. Only models that are strong at mathematics are listed, and the list says where its figures come from.
2. **Local AI.** The Smiley Core engine from Nafs-Aql, reused with its licence. Models come from Hugging Face, pinned by commit and checked by hash. Only models that fit the learner's memory and run at a usable speed are offered, with one recommended.
3. **A harness for small models.** Whatever code can do, code does: looking things up, trying Lean's tactics, keeping notes of failed attempts, remembering accepted proofs. The model is asked for what is left.
4. **Knowledge.** A graph of the library and a list of mathematical ideas, after Nafs-Aql, so that a question in plain words finds the right theorem.
5. **Hardware.** NVIDIA, AMD and Apple graphics cards where they help, and the processor always.
6. **One settings area** that a beginner can leave alone and an expert can rely on.

## Order

Foundations first. Each phase ends with a sweep of the whole stack from the root: proofs, core, command line, app. When something fails, find the cause before the symptom. A green phase is pushed to `main`.

| Phase | Content |
|---|---|
| 6 | The local engine, the model list, downloads |
| 7 | Hybrid providers and settings |
| 8 | The graph, ideas, memory |
| 9 | The local agent, and Local against Cloud by measurement |
| 10 | Graphics cards |
| 11 | Screenshots, film, README, website, documentation, paper |

## Rules that do not bend

- Local work is never sent to a provider by itself. There is no silent change from Local to Cloud.
- Keys live in the system keychain and nowhere else.
- A model's word is never a proof. Lean decides.
- Figures come from a script in `research/`. What could not be measured is said.
- Nafs-Aql is cited wherever its work is used.
