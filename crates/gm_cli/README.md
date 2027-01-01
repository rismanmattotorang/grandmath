# grandmath-cli

GrandMath's functions without a window: scene checks, the assistant, and tools for local agents.

## Try the assistant with your own key

Nothing is sent before you have agreed to the provider's notice, stored a key and asked a question. The key goes into the system keychain and nowhere else.

```sh
cargo build --release -p gm_cli
alias gm=target/release/grandmath-cli

gm ai accept claude          # shows what will be sent
gm ai accept claude --yes    # agrees
gm ai key set claude         # paste the key, press Enter
gm ai status
```

For OpenAI or OpenRouter, also choose a model: `gm ai use openai <model>`.

Then ask, here with the proofs of this repository as the library. Run `lake build` in `proofs` once before.

```sh
gm ai explain GrandMath.gate_sound --in proofs
gm ai find "the cheapest backend is chosen" --in proofs
gm ai guess "(a b : Nat) : a - b + b = a" --in proofs
gm ai state "every number is even or odd" --in proofs
gm ai finish MyFile.lean --in proofs --write MyFile.finished.lean
```

`gm ai` lists all commands. No command changes a file of yours.

Questions that need Lean run it in a sandbox: Bubblewrap on Linux (`apt install bubblewrap`), `sandbox-exec` on macOS. On Windows there is none yet, so those questions say that they cannot run.

Settings are in `~/.config/grandmath/ai.json`, on Windows in `%APPDATA%\GrandMath\ai.json`. Beside it, `ai-records` holds the whole exchange of each task, without keys. Delete the records whenever you like.

## Let a local agent use the library and Lean

`grandmath-cli mcp --in <folder>` speaks the Model Context Protocol over standard input and output. It offers reading and checking only. An agent you connect has tools of its own, which GrandMath does not control.
