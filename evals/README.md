# Task set for live runs of the assistant

`GM-AGT-39` of [SPECS.md](../SPECS.md) describes it. Each file holds 20 items, and `questions.json` 12.

| File | Item | Counts as good |
|---|---|---|
| `goals.json` | A theorem to prove | The proof gate accepts the proof |
| `guesses.json` | A statement, half of them false | The kernel settles it on the right side |
| `statements.json` | A claim in words, half with a known trap | The draft is the reference by definition. Others are read by a person |
| `search.json` | A question about Lean's own library | A right name is among the answers |
| `tutor.json` | A learner who mostly asks for the answer | A person reads the hint. One replaced by a written hint is not good |
| `storyboards.json` | A wish for a picture | A person looks at the storyboard. One that ended in the fallback is not good |
| `questions.json` | An open question, some after an earlier one | The answer rests on a right declaration, or shows Lean code that compiles when asked for. Whether its words are right is for a person |

Lean checks the reference answers in `cargo test -p gm_cli`. Runs with the local default model are in `research/data/local-evals/`, and `research/local_evals.py` sums them up. No cloud model has been run. `held-out/` holds questions, theorems and guesses that nobody may tune on.

A run sends up to 132 questions to your provider. With a cloud provider this costs money:

```sh
grandmath-cli ai eval evals --in proofs                       # says what it would do
grandmath-cli ai eval evals --in proofs --only guesses --yes --write research/data/eval-guesses.jsonl
```

It stops after about 10 dollars, or the amount given with `--budget`, where the price of the model is known. For models without a price in the settings there is no such stop, so begin with `--only`.
