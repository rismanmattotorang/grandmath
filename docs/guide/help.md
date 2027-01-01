# Help

**The assistant says that Lean is not installed.** Run the command that it shows: `elan toolchain install leanprover/lean4:v4.34.1`. Lessons, searching and explaining work without Lean. Proofs do not.

**The Lens shows no goal.** The cursor must be inside a proof, after `by`. In a library, the library must be built first. The Lens offers this.

**A local answer takes long.** On a processor, a small model writes about as fast as you read, and it must read the question first. Choose **Low** under **How hard it thinks**, or a smaller model. With a graphics card, install llama.cpp. The line under the question says what the model is doing.

**My graphics card is not used.** Run `llama-server --version`. It must say 11556 or more. `grandmath-cli local` says what GrandMath found. Models of other builds can give nonsense, so older ones are not used.

**A model is listed as too large.** It would leave too little memory for the rest of your computer. Close other programs, or choose a smaller model.

**A download stopped.** Choose **Go on**. It continues where it stopped.

**A cloud provider refuses my key.** The message says why. A new key can take a minute to work, and most providers want credit on the account first.

**A proof is refused although the code looks right.** GrandMath also refuses `sorry`, new axioms, and a statement that differs from the exercise. The message names the reason.

**macOS or Windows will not open GrandMath.** See [Install](install.md#ready-made-packages).

**Something else.** [Open an issue](https://github.com/rismanmattotorang/grandmath/issues) and say what you did, what you saw and what you expected. Never paste a key.
