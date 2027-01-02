# Command line

`grandmath-cli` does most of what the app does, without a window. Build it with `cargo build --release -p gm_cli`; it is then in `target/release`. Run it without arguments for the whole list.

## Lessons and scenes

```sh
grandmath-cli explore                            # the lessons and their numbers
grandmath-cli explore clock-arithmetic n=7 k=3 # the scene of a lesson with your numbers
grandmath-cli scene check my.scene.json          # is this scene right?
```

## Libraries

```sh
grandmath-cli index build ~/lean/my-library my.index
grandmath-cli index search my.index add comm
grandmath-cli index topics my.index               # what the library is about
grandmath-cli index graph my.index library.ttl   # its graph: .json, .ttl, .jsonld, .graphml, .nodes.csv, .links.csv
grandmath-cli index picture my.index library.svg # a picture of what it rests on
grandmath-cli index picture my.index one.svg Nat.gcd_comm                # what belongs to one declaration
grandmath-cli index picture my.index way.svg Nat.gcd_comm Nat.add_comm   # how one rests on another
grandmath-cli author scene my.index Nat.add_comm > comm.scene.json
```

## Models

```sh
grandmath-cli local                              # which models fit, and which are here
grandmath-cli local get qwen3-4b
grandmath-cli local try qwen3-4b "Why is zero even?"
grandmath-cli ai use local
grandmath-cli ai use claude                      # or openai, deepseek, openrouter
grandmath-cli ai key set claude                  # reads the key from standard input
```

## The assistant

```sh
grandmath-cli ai ask "why is the remainder always smaller?" --in ~/lean/my-library --talk talk.json
grandmath-cli ai find "does the order matter when I add" --in ~/lean/my-library
grandmath-cli ai explain Nat.add_comm --level new
grandmath-cli ai finish Proof.lean --write Proved.lean
grandmath-cli ai guess "∀ n : Nat, n * n + n + 41 < 2000"
```

The file of `--talk` holds the conversation, and the next question with it goes on from there. No other command changes a file of yours. `--write` only creates a new one. `--json` gives an answer that a program can read.

## For other agents

```sh
grandmath-cli mcp --in ~/lean/my-library
```

This serves the library and Lean to any program that speaks the Model Context Protocol: searching, reading declarations and topics, and checking a proof.
