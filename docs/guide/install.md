# Install

## Ready-made packages

Packages are published on the [releases page](https://github.com/rismanmattotorang/grandmath/releases). If that page is empty, build from source as shown below.

| System | File | How to open it |
|---|---|---|
| macOS, Apple silicon | `GrandMath-macos-apple-silicon.zip` | Unpack it and move GrandMath to Applications |
| macOS, Intel | `GrandMath-macos-intel.zip` | The same |
| Windows | `GrandMath-windows-x86_64-setup.exe` | Run it |
| Debian, Ubuntu | `GrandMath-linux-x86_64.deb` | `sudo apt install ./GrandMath-linux-x86_64.deb` |
| Other Linux | `GrandMath-linux-x86_64.tar.gz` | Unpack it anywhere and run `grandmath` |

The packages are not signed by a registered developer yet. macOS and Windows therefore ask before they open GrandMath for the first time. On macOS, open **System Settings**, **Privacy & Security**, and choose **Open Anyway**.

## From source

You need [Rust](https://rustup.rs), [Node.js](https://nodejs.org) 22 or newer, and about 13 GB of free space.

```sh
git clone https://github.com/rismanmattotorang/grandmath.git
cd grandmath
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.132 --locked
npm ci && npm run build
cd desktop && cargo run --release
```

On Linux, install these first:

```sh
sudo apt install clang cmake lld libasound2-dev libfontconfig-dev libglib2.0-dev libsqlite3-dev \
  libssl-dev libwayland-dev libx11-xcb-dev libxkbcommon-x11-dev libzstd-dev mesa-vulkan-drivers libvulkan1
```

On macOS, install Xcode's command line tools with `xcode-select --install`.

To free the space afterwards, run `cargo clean` in the main folder and in `desktop`.

## Lean

Lessons play without Lean. To read goals in a proof, to check your own proofs and to let the assistant check its own, install [elan](https://github.com/leanprover/elan), Lean's version manager, and then the version that GrandMath uses:

```sh
elan toolchain install leanprover/lean4:v4.34.1
```

## An assistant

Open the assistant with the star at the lower right. It offers to download a small model that runs on your computer, about 2.5 GB. It needs no account and no key. [Local AI and Cloud AI](ai-settings.md) describes every choice.

## Updates

**Check for updates** is at the foot of the Atlas. GrandMath downloads nothing until you agree. An app from the `.deb` package is updated with a newer package.
