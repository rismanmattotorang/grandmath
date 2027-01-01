# Local AI and Cloud AI

The same assistant works with a model on your computer or with a model at a company. Jobs, checks and buttons are the same. The gear in the assistant opens the settings.

| Question | Local AI | Cloud AI |
|---|---|---|
| Needs | Space for a model, and 8 GB of memory or more | A key from a provider |
| Costs | Nothing | Each request |
| Your questions | Stay on your computer | Go to the provider you chose |
| Without internet | Works | Does not |
| Speed | Seconds to minutes, depending on your computer | Usually seconds |
| Hard proofs | Often too hard | Larger models, usually better |

Local AI is the default. GrandMath never changes from one to the other by itself, and a local question is never sent anywhere.

## Local AI

![The list of local models that suit this computer](images/local.webp)

GrandMath looks at your processor, memory and graphics card and lists the models that fit. One is **recommended**. Choose **Download**; the download can be stopped and continued later, and is used only when its checksum is right.

| Model | Download | Good for |
|---|---|---|
| Qwen3 4B Instruct | 2.5 GB | The default on a processor: explaining, finding, drawing, Lean |
| Qwen3 1.7B | 1.8 GB | Computers with little memory |
| Qwen3 4B Thinking | 2.5 GB | Harder problems, if you can wait |
| Qwen3 8B | 5.0 GB | More knowledge at half the speed |
| Pythagoras Prover 4B, Goedel Prover V2 8B | 2.7 and 5.0 GB | Lean proofs and nothing else |
| Qwen3.5 4B and 9B | 2.7 and 5.7 GB | Graphics cards |
| Ternary Bonsai 2.5 27B | 7.7 GB | A graphics card with 10 GB, or a Mac with 24 GB |
| Qwen3.8 27B | 16.6 GB | A graphics card with 24 GB, or a Mac with 48 GB or more |

All come from Hugging Face under the Apache 2.0 licence. **Show all** also lists those that do not fit, with the reason.

### On the processor

This works without anything else. The engine is Smiley Core, which comes from [Nafs-Aql](https://github.com/rismanmattotorang/nafsaql) and is part of GrandMath.

### On a graphics card

Cards from NVIDIA, AMD, Intel and Apple are used through [llama.cpp](https://github.com/ggml-org/llama.cpp). Install build 11556 or newer so that `llama-server` is on the search path, and open GrandMath again. On macOS, `brew install llama.cpp` does this.

Under **Where a model runs**, **Automatic** takes the card when the model fits on it. If the card fails, the processor takes over and GrandMath tells you. On a Mac with an Intel processor the card is used only if you choose **Graphics card**.

### Further choices

![Choices for how hard a model thinks and whether tactics come first](images/local-more.webp)

- **How hard it thinks**: low is quick, high is thorough.
- **Try tactics first**: whether Lean's own tactics come before the model.
- **Always use the best one here**: GrandMath chooses among the models you have.

Proofs that Lean accepted are remembered on your computer so that similar ones are found sooner. They are never shown to a cloud provider. `grandmath-cli ai memory` shows them and `grandmath-cli ai memory forget` deletes them.

## Cloud AI

![Cloud AI with four providers, a field for the key and a list of models](images/cloud.webp)

1. Choose Claude, OpenAI, DeepSeek or OpenRouter.
2. Paste your key. It goes into the keychain of your system, and not into a file.
3. Choose a model. The list is short on purpose: only those that are strong in mathematics, with their price. **Another model** takes the name of any other.
4. Read **What is sent** and agree.

| Provider | Where to get a key | What to know |
|---|---|---|
| Claude | [platform.claude.com](https://platform.claude.com) | Requests to the newest models are kept for 30 days |
| OpenAI | [platform.openai.com](https://platform.openai.com) | GrandMath asks that requests are not stored. They may be kept up to 30 days to look for abuse |
| DeepSeek | [platform.deepseek.com](https://platform.deepseek.com) | Data is stored in China and may be used for training, unless you object |
| OpenRouter | [openrouter.ai](https://openrouter.ai) | Passes requests on. GrandMath allows only companies that say they do not collect data |

Your question is sent with the code it is about and the parts of the library that the assistant looks up. In an exercise, your attempt is sent too. Your learning record and your remembered proofs are not.
