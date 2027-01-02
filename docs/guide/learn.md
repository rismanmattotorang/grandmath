# Learn

## Play a lesson

Choose a card in the Atlas. Press Space to play and pause. The left and right arrows move one step. You can also drag the handle on the timeline; each mark on it is a step.

Some steps end with a question. Think of an answer before you choose **Show me**. **Transcript** shows the whole lesson as text.

![The last step of the lesson on the Riemann hypothesis, with a button that opens the theorem](images/riemann.webp)

## Change something

A lesson of a learning path has a column beside the picture. It holds the idea in two sentences and sliders for the numbers of the lesson. Move one and the picture is drawn again for your number.

![A lesson with sliders for the hours on a clock and the factor](images/lesson.webp)

Then the column goes on, in this order:

1. **Answer first** asks a question before it explains.
2. **Explain it in your own words** lets the assistant compare your words with the points of the lesson.
3. **The statement** is the same idea in Lean.
4. **Prove it in Lean** is an exercise.

## Learning paths

| Path | From | To | Topics |
|---|---|---|---|
| From common divisors to reciprocity | Euclid's algorithm | a theorem of the Langlands programme, as written in Lean | 11 |
| The colours of the plane | a puzzle about a party | how many colours the plane needs | 6 |
| The Riemann hypothesis | a number that turns the plane | the statement in Lean, and the plan of a proof | 15 |

![A learning path in the Atlas, with the topics in order](images/path.webp)

**Next** marks the topic that fits best now. Rest the pointer on a topic to see what it builds on. Nothing is locked.

Topics you have learned come back for review, sooner if they were hard and later if they were easy. Your record stays on your computer.

## Prove something yourself

Choose **Open** under **Prove it in Lean**. A file opens with a theorem that ends in `sorry`, which is Lean's word for a missing proof. Replace it, and choose **Check**.

![An exercise that was solved, with the message from Lean's kernel](images/exercise.webp)

Lean checks your proof from the beginning, in a process of its own. `sorry` and new axioms are refused. If you are stuck:

- **Hint** shows the next of the written hints.
- **Hint for my attempt** asks the assistant to read what you have so far. It gives a nudge and not the answer.
- **Show a solution** is always there. The topic then comes back earlier.
