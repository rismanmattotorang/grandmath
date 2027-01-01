# Agentic AI: evidence for `SPECS.md`, sections 8.4 to 8.9

Read on 1 January 2027. This is a literature review, not a measurement of GrandMath.

**How it was read.** Web pages and papers were read through a tool that answers questions about a page's text, not line by line. "Abstract" means only the abstract page was read, "part" that the text was cut off before the end. Check a number against the paper before printing it in our own paper.

| Source | What it reports | Read | Used for |
|---|---|---|---|
| [A Minimal Agent for Automated Theorem Proving](https://arxiv.org/html/2602.24273) | Retrying with compiler feedback gives the largest gain, memory of attempts the second, search a smaller one. With Claude Opus 4.5 and 50 iterations: 54.7% of PutnamBench, 98% of FATE-M, 24% of FATE-X. 12.6 dollars per problem on average | part | `GM-AGT-1`, `GM-AGT-25` |
| [Understanding Tool-Augmented Agents for Lean Formalization](https://arxiv.org/pdf/2604.16538) | On 400 theorems, compiler feedback adds 32.3 points of faithful accuracy (95% interval 28.7 to 35.9), symbol search 6.8 | whole | tools, A8 |
| [Optimizing the Cost-Quality Tradeoff of Agentic Theorem Provers in Lean](https://arxiv.org/pdf/2606.04883) | Stopping unpromising attempts lowers cost by about a quarter at similar quality. Repeated errors and attempt count are among the signals | whole | `GM-AGT-4` |
| [LEAP](https://arxiv.org/pdf/2606.03303) | A general model with a graph of lemmas: 83.3% of basic and 56.7% of advanced IMO problems in Lean, against 20.0% and 3.3% for one-shot answers with 128 samples. 60 problems | whole | A12 |
| [LeanSearch v2](https://arxiv.org/pdf/2605.13137) | In a fixed loop on 100 hard problems: 4 solved without retrieval, 20 with | whole | A2 |
| [Beyond Compilation](https://arxiv.org/abs/2606.31002) | 87.2% of an agent's statements compile, 57.7% are accepted as faithful. For two recent models only 4 of 54 rejections by a model judge were real errors, so judges err as well | abstract page | `GM-AGT-29`, no model as judge |
| [Reward-Oracle MCTS and kernel-level auditing](https://arxiv.org/pdf/2608.28639) | One prover's compiled proofs depended on `sorryAx`; an axiom check cut its solves from 44 to 25 of 659 in one setting. Two other provers showed none | whole | `GM-AGT-24` |
| [OEIS Open](https://arxiv.org/pdf/2608.11941) | Claude Opus 4.8 settled 147 of 492 formal conjectures, many by counterexample. A simple harness was enough. Some formal statements may be wrong | whole | A9 |
| [Lean Disprove](https://icml.cc/virtual/2026/82610) | Three outcomes; *refuted* only when Lean accepts it | abstract | `GM-AGT-27` |
| [Beyond the Compile Check](https://neurips.cc/virtual/2026/168537) | Of 120 conjectures that failed, 31 were false and 89 unresolved. The model never abstained because the interface had no way to | abstract | `GM-AGT-2`, `GM-AGT-27` |
| [TheoremExplainAgent](https://arxiv.org/abs/2502.19400) | 93.8% of long theorem videos render, most with small layout faults | abstract | `GM-AGT-22` |
| [See Before You Code](https://arxiv.org/pdf/2605.15585) | Planning the layout first, then local repair, raises layout quality from 0.742 to 0.931 with the same kind of model | part | `GM-AGT-18`, `GM-AGT-22` |
| [Generative AI without guardrails can harm learning](https://doi.org/10.1073/pnas.2422633122), PNAS 2025 | Nearly 1,000 pupils. With a plain chat assistant practice grades rose 48% and later grades fell 17% against pupils who never had it. With a guarded tutor practice rose 127% and the harm was largely gone | abstract | `GM-AGT-32`, `GM-AGT-33` |
| [AI tutoring in UK classrooms](https://arxiv.org/html/2512.23633v1) | 165 pupils. Tutoring by a model with a human approving each message: 66.2% solved a transfer problem, 60.7% with human tutors, 56.2% with written hints. Exploratory, and supervised, which ours is not | part | A5 |
| [Practice Less, Explain More](https://arxiv.org/abs/2604.00142) | 92 learners. Explaining in one's own words with model feedback improved later explanations (11.9 points) but not test scores overall | abstract | A6 is advisory |
| [Problems with LLMs for learner modelling](https://arxiv.org/abs/2512.23036) | A dedicated model predicts the next answer better than a language model, even a fine-tuned one | abstract | `GM-AGT-35` |
| [GitInject](https://arxiv.org/html/2606.09935) | Instructions in files such as `CLAUDE.md` steered seven of the tested models. Limiting tools blocked some attacks, not all | part | `GM-AGT-10`, tool list |

## Interfaces

| Source | Fact used |
|---|---|
| Claude API documentation, cached 10 December 2026 | Forced tool choice, disabled thinking and edited history are rejected by `claude-opus-5-6`; stop reasons `refusal` and `schema_enforcement_failed`; 30-day retention; default effort `medium` |
| [OpenAI data controls](https://developers.openai.com/api/docs/guides/your-data), [Responses](https://developers.openai.com/api/docs/api-reference/responses/create), [structured outputs](https://developers.openai.com/api/docs/guides/structured-outputs.md) | Application state kept 30 days by default; `reasoning.encrypted_content` for stateless use; `text.format` |
| [OpenRouter provider selection](https://openrouter.ai/docs/guides/routing/provider-selection.md) | `require_parameters` is false and `data_collection` is `allow` by default |
| [ACP session setup](https://agentclientprotocol.com/protocol/session-setup.md), [MCP over ACP](https://agentclientprotocol.com/rfds/mcp-over-acp.md) | Every agent must support MCP over standard input and output. Tools over the ACP connection itself are still a draft |
| [Zed external agents](https://zed.dev/docs/ai/external-agents.md) | Configured MCP servers "may be forwarded" |
| [lean-lsp-mcp](https://raw.githubusercontent.com/oOo0oOo/lean-lsp-mcp/HEAD/README.md), MIT | A working set of Lean tools for agents. Ours are similar but use our index and sandbox. The public Loogle service allows 3 requests in 30 seconds |

## What this does not show

- No study tested adults relearning mathematics with Lean and animations.
- Benchmark problems are not our learners' goals, and the models behind most numbers are older than today's.
- The tutoring results come from schools, and the best one had a human approving each message.
