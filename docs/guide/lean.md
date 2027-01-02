# Lean and libraries

## Add a library

**Add repository** at the foot of the Atlas takes an address on GitHub. **Attach folder** uses a folder of yours. GrandMath only reads it and never writes into it.

Three public collections are listed from the start: [riemann-hypothesis](https://github.com/leanprover-community/riemann-hypothesis), [gln](https://github.com/constantterm/gln) and [openai/math](https://github.com/openai/math). **Get** downloads one at a fixed version. They are large, and their results are claims of their authors until you check them.

![The Atlas with learning paths, libraries and the two buttons to add one](images/libraries.webp)

## Look around

Choose **Open** on a library. You can search by name, or open its modules like folders.

![A library in the Atlas, with a field to search by name](images/library.webp)

**Map** draws which modules build on which. Click a folder to go into it and a module to read it.

![A map of a small library](images/map.webp)

**Graph** shows what the library rests on, and what belongs to one theorem. [The graph](graph.md) explains it.

## Read code with the Lens

Put the cursor on a declaration. The Lens names it. Inside a proof the Lens shows the goal, which is what is left to prove at this point, and it follows the cursor.

![The Lens shows the goal inside a proof](images/goal.webp)

## Animate code

Choose **Animate** in the Lens, or press Ctrl+Alt+A (Cmd+Option+A on macOS). GrandMath makes an animation from the declaration: a theorem step by step with what it assumes and what follows, a structure with its parts, a function with its cases.

For a function on numbers, lists or similar values, write an example under **Try it with** and choose **Show calls**. Lean runs the function, and the animation shows every call and how the values come back.

![The calls of a recursive function, drawn as a tree beside its code](images/calls.webp)

## Build a library

Lean needs the compiled files of a library to check a goal in it. GrandMath asks before it builds, because building runs code of that repository. Large libraries take hours and many gigabytes.

## See what changed

When a repository has a newer version, the card offers it. After an update, **What changed** lists the statements that are new, changed or gone.

![What changed between two versions of a library](images/changes.webp)

## Type symbols

Write `\alpha`, `\to` or `\forall` and then a space to get α, → or ∀.
