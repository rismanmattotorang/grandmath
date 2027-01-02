# GrandMath user guide

GrandMath is an editor for relearning mathematics. You see an idea move, change its numbers, and then read the same idea in Lean, a language exact enough for a computer to check.

![GrandMath after it starts: the Atlas on the left, a lesson in the middle](images/start.webp)

| If you want to | Read |
|---|---|
| get GrandMath running | [Install](install.md) |
| play a lesson, change a number, prove something | [Learn](learn.md) |
| read a Lean library and animate what is in it | [Lean and libraries](lean.md) |
| see what a theorem rests on | [The graph](graph.md) |
| ask for an explanation, a proof or an animation | [The assistant](assistant.md) |
| choose between Local AI and Cloud AI | [Local AI and Cloud AI](ai-settings.md) |
| use lessons in a browser, or draw a scene by hand | [Studio](studio.md) |
| turn a Rust function into Lean | [Rust to Lean](rust.md) |
| know the keys, the settings, and how to work without a mouse | [Keys and settings](keys.md) |
| work from a terminal, or connect another agent | [Command line](command-line.md) |
| solve a problem | [Help](help.md) |

## Three words used everywhere

- **Atlas**: the panel on the left. Lessons, learning paths and libraries are here.
- **Stage**: the tab in which an animation plays.
- **Lens**: the panel on the right that says what the cursor is on, and what is left to prove.

## What a label under a picture means

| Label | Meaning |
|---|---|
| Picture | It explains. It proves nothing. |
| Claimed by the repository | Somebody says so. It was not checked on your computer. |
| Checked here | Lean accepted it on your computer, with the axioms that are listed. |

Even a checked theorem only says what its formal statement says. Whether that is what you meant is for a person to judge.
