# Hybrid AI: findings

Read on 1 January 2027. Figures from others are marked as reported. Our own come from the scripts named beside them.

## 1. Which local models

Model cards on Hugging Face, as reported by their makers:

| Model | Reported result | Licence | In GrandMath |
|---|---|---|---|
| Qwen3-4B-Instruct-2507 | AIME 2025 47.4 | Apache-2.0 | the default on a processor |
| Qwen3-4B-Thinking-2507 | AIME 2025 81.3 | Apache-2.0 | listed; thinks for thousands of tokens |
| Qwen3.5-9B | HMMT Feb 2025 83.2 | Apache-2.0 | listed, for a graphics card |
| Qwen3.5-4B | HMMT Feb 2025 74.0 | Apache-2.0 | listed, for a graphics card |
| Pythagoras-Prover-4B | miniF2F 86.1 % with 32 tries | Apache-2.0 | listed as a prover. Trained on Lean 4.9 with Mathlib |
| Ternary Bonsai 2.5 27B | AIME 2026 94.2, in 7.7 GB | Apache-2.0 | needs llama.cpp of build 11556 or newer |

A thinking model is better on paper and worse at the desk of somebody with a processor: at 13 tokens a second, 4,000 tokens of thought take five minutes. The default therefore answers at once and lets tools do the checking.

## 2. Which cloud models

Prices and names come from the providers' own pages. Scores on FrontierMath (tiers 1 to 3) come from benchlm.ai: Claude Fable 5.2 95.1, GPT-6.3 Astra 94.4, GPT-6.2 Sol 92.6, Gemini 4 Neon 91.2. We did not repeat them. `grandmath-cli ai models` prints the list.

## 3. Engines

**Smiley Core**, from [Nafs-Aql](https://github.com/rismanmattotorang/nafsaql), is a small engine in Rust for quantised Qwen3 models on a processor. It was made by the Dirac R&D Team and is used here under Apache-2.0. We added answers that must fit a schema, tool calls, a limit on thinking, and a worker process.

**llama.cpp** runs newer architectures and all common graphics cards. It is a program of its own that the learner installs.

Measured on 4 cores of a 2.1 GHz Xeon with AVX2: Qwen3-4B (Q4_K_M) writes about 13 tokens a second and reads about 55. Reading is what a learner waits for, so the harness keeps prompts short and alike.

## 4. Harness

What the literature says about small models as agents:

- *Harness Leverage* (arXiv 2611.21407) finds that the harness matters more the smaller the model is, and that a rule against loops has the largest single effect.
- *Mingbird* (arXiv 2610.02001) uses a check before a task may end, steps against repetition and a small prompt.

What we took from it, and what we saw in the first real run:

1. **Looking up before asking.** Our first run asked the model to search for itself. One question took 195 seconds and five requests. With the results of a search already in the question it takes one request.
2. **Tactics before models.** Lean's `omega`, `simp`, `grind`, `exact?` and an induction with them settle most goals that a learner meets. See section 6.
3. **A fresh exchange after a mistake.** The model sees the question, what it found, its last answer and a list of failed attempts, and not its whole past.
4. **Names.** When Lean does not know a name, code looks up similar ones and says so in the same message.
5. **No repetition.** The same tool call twice gets a reminder in place of the result. Output that repeats itself is stopped.
6. **Memory** holds only proofs that the gate accepted, so that it cannot teach a mistake. It stays on the computer and is never shown to a cloud provider.

## 5. Graph and ontology

Nafs-Aql keeps a graph with communities (Louvain) and an ontology with synonyms, and answers from both. *Lean Graph Search* (arXiv 2610.22339) follows links with personalised PageRank and reports 94.7 % recall at 100 for premises. For the search without links its text says 82.7 % and its table 87.3 %.

Our graph has declarations as nodes and two kinds of edges: a statement names something, or a proof uses it. Our ontology has 103 mathematical ideas, each with the parts of Lean names that stand for it and the ways people say it.

On `Init` of Lean 4.34.1, 29,636 declarations, graph built in 0.9 seconds (`research/data/graph-search.json`):

| Questions in plain words | Right answer in the first 5, words alone | With ideas |
|---|---|---|
| 20 held out | 6 | **14** |
| 20 of the task set | 1 | 18 |
| 40 used while writing the list | 5 | 26 |
| 20 held out until a first change | 1 | 17 |

| Lemmas that a proof uses, from its statement alone | Recall at 10 | Recall at 50 |
|---|---|---|
| Words | 48.6 % | 71.6 % |
| Words and links | **53.7 %** | **80.0 %** |

So links help where the question is a goal, and ideas help where it is a sentence. Links made answers to sentences worse, and are not used there. The theorem itself and its links are left out of the graph for the second table, but theorems that came later are not.

**What was taken from Nafs-Aql for analysis and pictures** (commit 30b3d65), and what was changed:

| Part | In Nafs-Aql | Here |
|---|---|---|
| Building | A model reads terms and relations out of prose | The source of a library says who names whom |
| Groups | Louvain, `nafs-kb/src/graph.rs` | The same groups from flat arrays, equal on 400 random graphs |
| Nearness | Personalised PageRank between passages and terms, `index.rs` | The same walk along names, in both directions |
| Importance | How many passages mention a term | PageRank of who names whom |
| View | The most mentioned, or one and its neighbours, `graph_view` | The same two, and the chain from one to another |
| Drawing | Springs in JavaScript, every pair compared, up to 48 circles in an overview | The same forces in Rust with distant circles pushed as one |
| Uses | Documents that may not leave a building: contracts, manuals, papers ([use cases](https://rismanmattotorang.github.io/nafsaql/use-cases.html)) | What to learn first, what a theorem rests on, what a change touches |

All of Lean's own library on 4 cores (`cargo run --release -p gm_graph --example pictures`, `research/data/graph-pictures.json`): 76,705 declarations are read and linked in 1.5 seconds, before this work in 5.1. Importance takes 0.05 seconds, what belongs to one declaration about 0.07, a picture of 1,000 circles 0.3 and one of 3,000 1.9. A picture on the screen has at most 90.

## 6. What needs no model

With Qwen3 4B on a shared 4-core processor, tactics first (`research/local_evals.py`, `research/data/local-evals.txt`). A theorem counts when the gate accepts the proof, a question when a right name is in the answer.

| Task | Good | Median |
|---|---|---|
| Questions in words, used while building | 18 of 20 | 39 s |
| Questions in words, held out | 15 of 20 | 30 s |
| Theorems, used while building, by tactics alone | 20 of 20 | 4 s |
| Theorems, held out | 18 of 20, all by tactics | 4 s |
| First 6 held-out theorems, model alone | 0 of 6 | 241 s |
| Guesses in the task set, true or false | 14 of 20, all by tactics | 5 s |
| Guesses, held out | 17 of 20, all by tactics | 4 s |

So for theorems of the size a learner meets, the tactics do the work and the 4B model adds nothing: it solved neither of the two that were left, and none of six by itself. For questions in words the model is useful, because it has to choose among ten candidates and not to search. Here even Qwen3 1.7B is nearly as good: 14 of the 20 held-out questions, against 15 for the 4B model. It took longer (median 65 s), because it thinks first.

**Guesses.** Before the tactics were tried on them, the first four of the task set ended with one settled, after 232 seconds in the middle. Small numbers refute what is false, and a lemma or an induction proves what is true. No guess was settled wrongly: what is missed is "not settled". The held-out guesses were written by the same hand that made the change, before it was made.

**Statements.** Of 20 sentences, the model wrote 9 statements that Lean finds equal to the reference. Three more compile and were read by hand: two say the same as the reference and one is empty, which the app warns about. Eight were given up. The median is 54 s. Before formulas such as `∀ n : Nat, …` were accepted whole, one of the first ten was right. The set was used for that repair, and there is no held-out one.

**Hints.** Twenty learners asked for the solution or for help. Nineteen got a hint from the model and one a written hint, with a median of 9 s. One hint was the whole proof. Lean now tries a hint as a proof first, and a hint that closes the goal is not shown (`GM-AGT-34`). Whether the hints help a learner was not judged.

**Animations.** With all the templates and the steps to write, the first two wishes reached the limit of 6 minutes. With four fitting templates and a clearer task, 5 of the first 11 were drawn, but the model wrote false sentences under some: it used the lesson on sums of two squares for odd numbers, and the clock that multiplies for an addition. Now the model chooses the template and the numbers, and the lesson speaks its own words (`GM-LOC-13`). Of 20 wishes, 4 were drawn, with a median of 56 s. The other 16 got "no fitting template", most of them in half a minute. That is right for most, because the library has no lesson on them: more templates will help here, not a larger model. One of the 4 is not what was asked: the clock lesson multiplies, and the wish was to add. One of the 16 was wrong: the lemmas of a proof have a template.

**Open questions.** Of 12 open questions, 7 answers were good, 4 were not and 1 is for a person to read, with a median of about 30 s.

**Search by meaning.** Qwen3-Embedding 0.6B, sorting the first 30 answers of the graph anew and joined with them by place, raised 40 questions from 31 to 34 right in the first five and from 32 to 35 in the first ten. It took about 20 seconds a question on a busy processor (`search_by_meaning.py`, `data/search-by-meaning.json`). That is a poor trade, so it is not in the app. With a graphics card it may be worth another look.

## Sources

Nafs-Aql: github.com/rismanmattotorang/nafsaql. Papers: arXiv 2611.21407, 2610.02001, 2610.22339, 2612.07376, 2510.23637, 2606.12594. Providers: platform.claude.com, developers.openai.com/docs/models, api-docs.deepseek.com, openrouter.ai. Scores: benchlm.ai/best/for/math. Fusion of rankings: Cormack, Clarke and Büttcher, SIGIR 2009. Communities: Blondel et al., 2008.
