# The graph

A library says which statement names which declaration, and which proof uses which theorem. GrandMath draws this as a picture that you can walk through.

![What Lean's own library rests on, in six groups of colour](images/graph.webp)

## Open it

- **The whole library.** Open a library in the Atlas and choose **Graph**. You see what most of it rests on.
- **One declaration.** Point at it in the list and press the small graph, or put the cursor on it in the editor and press Ctrl+Alt+G (Cmd+Option+G on macOS).
- **Any name.** Type a part of it under **Find a declaration**.

## Read it

- A **circle** is a declaration. The larger it is, the more others name it.
- An **arrow** leads to what is named. A full line comes from a statement, a broken one from a proof.
- A **colour** is a group that names each other more than it names others. Press its name to see it alone. Grey is for the smaller groups.

A picture of thousands of circles says nothing, so this one chooses, and the line below it says how many it shows and how many links it leaves out.

## Walk through it

Point at a circle to light up its neighbours. Click it, and choose:

| Button | What you see |
|---|---|
| **What belongs to it** | The fifty declarations nearest to it. A double click does the same |
| **How … rests on it** | The shortest way from the declaration in the middle to this one, proof by proof |
| **Read its source** | Its code |
| **Animate** | Its animation |

![What belongs to Nat.gcd_comm, with one theorem chosen and its links in the light](images/graph-one.webp)

Scroll to zoom and drag to move. From the keyboard, Up and Down choose, Enter goes there, Left goes back, + and - zoom, 0 shows everything and Escape lets go. The arrow pointing down in the corner saves the picture as SVG.

## What it is good for

| You are | Ask the graph | The limit |
|---|---|---|
| learning | What must I know before this theorem? | It shows what the formal proof uses, which is not always the best order to learn |
| reading a large development | What does the main theorem rest on? | The links come from source text. Names hidden in notation or tactics are missing |
| changing a library | Who uses this definition? | Only declarations of this library are read |
| teaching or writing | A picture for a page or a slide | It is a picture, not a proof |

A library with more than 2,600 modules is not read as a whole, because that would take minutes. GrandMath then draws its modules, and for a declaration it reads the 400 modules nearest to it.

## Where it comes from

The graph follows [Nafs-Aql](https://github.com/rismanmattotorang/nafsaql), a private assistant that draws such graphs for [a public office's files or a laboratory's papers](https://rismanmattotorang.github.io/nafsaql/use-cases.html). Its layout, its walk through the neighbourhood and its groups are used here, in Rust and changed for Lean. In Nafs-Aql a model reads the links out of prose. Here the code itself says them, so nothing is guessed.
