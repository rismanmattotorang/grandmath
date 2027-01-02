# Rust to Lean

GrandMath can turn a Rust function into a Lean function, so that you can prove something about it. [Charon](https://github.com/AeneasVerif/charon) and [Aeneas](https://github.com/AeneasVerif/aeneas) do the translation.

1. Open a Rust package and put the cursor in a function.
2. Choose **View**, **Translate Rust to Lean**. The first time, GrandMath offers to download both programs, about 160 MB.
3. GrandMath lists what will most likely not work, such as `unsafe` code. Choose **Translate** if you trust the package, because this compiles it.

![The question before a package is translated](images/rust-question.webp)

An animation shows the function in Rust and then in Lean. **Open theorems** opens a file with one theorem for each function. The statements are yours to write and prove.

![A Rust function beside its animation](images/rust.webp)

Your package is not changed. What cannot be translated is named and left out. In Lean, a function returns a result that may also be an error, because Rust can overflow or panic.
