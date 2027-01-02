# The assistant

Open it with the star at the lower right, or with **View**, **Assistant**. Put the cursor on what you want to talk about, choose a job, and choose **Ask**. Or just ask a question: that is the first job.

![The assistant wrote a proof, and Lean's kernel checked it](images/proof.webp)

| Job | What you get | Who checks it |
|---|---|---|
| Question | An answer to anything about mathematics, Lean or the open library. Every sentence names its source, or says that it is general knowledge. It may come with a Lean example | Code checks that the sources exist, and Lean reads the example. You judge the words |
| Explain | What a declaration or a message of Lean says. Every sentence names its source, or says that it is general knowledge | Code checks that the source exists |
| Find | Declarations that answer a question in words | Code checks that each one exists |
| Animate | A short animation. Ask for changes until you like it | Code checks the scene before it plays |
| Finish a proof | A proof for the `sorry` at the cursor | Lean |
| Long proof | The same in steps, with a plan that you see | Lean |
| Test a guess | Whether a statement is true, with a proof or a counterexample | Lean |
| Write in Lean | Your sentence as a formal statement, with what to look out for | Lean checks the form. You judge the meaning |
| Read a claim | What a theorem says, what it assumes, and what it does not say | You |
| Plan a path | Which topics to learn, and in which order | Code checks that the topics exist |

A proof goes into your file only when you choose **Put it into the file**. One undo takes it back.

## A conversation

After an answer you can go on: "And why?" or "Show me one with numbers." The assistant knows your last six questions and the declaration at the cursor. **New conversation** starts again. So does a change of the provider, because what you asked Local AI never goes to the cloud.

![A question, and a second one that goes on from it](images/conversation.webp)

In an exercise it explains ideas and does not write the proof for you.

## Proofs are checked, not trusted

A model can be wrong and sound sure. So a proof counts only after a fresh Lean process has accepted it, without `sorry`, without new axioms and without a change to the statement. You see the axioms it rests on. If Lean refuses it, the assistant reads the message and tries again until it reaches its limit, and then it says that it failed.

Before a model is asked for a proof or about a guess, GrandMath tries Lean's own tactics. This takes a few seconds, costs nothing, and is often enough. You can turn it off.

## It looks things up first

GrandMath reads the open library as a graph: which statement names which declaration, and which proof uses which theorem. It also knows more than a hundred mathematical ideas and the usual words for them. So the question "does the order matter when I add" finds `Nat.add_comm`, although no word is the same. What it finds goes into the question, so that the model talks about declarations that exist. It also knows which declarations belong together, so you can ask "what is this library about?"

![An explanation from a local model, with its sources](images/local-answer.webp)

## In a lesson

**Hint for my attempt** and **Explain it in your own words** use the same assistant.

![An exercise with hints, beside the assistant](images/hint.webp)

## Cost and time

Each answer says how long it took and how many tokens it used. Local AI says "no cost". For Cloud AI you see an estimate in dollars. **Stop** ends the work at once.
