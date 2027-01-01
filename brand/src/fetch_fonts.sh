#!/usr/bin/env bash
# Fetches the three OFL fonts the generators outline. They are not committed.
set -euo pipefail
cd "$(dirname "$0")" && mkdir -p fonts && cd fonts
base=https://raw.githubusercontent.com/google/fonts/main/ofl
curl -sSfL -o Lexend.ttf "$base/lexend/Lexend%5Bwght%5D.ttf"
curl -sSfL -o STIXTwoText-Italic.ttf "$base/stixtwotext/STIXTwoText-Italic%5Bwght%5D.ttf"
curl -sSfL -o FiraCode.ttf "$base/firacode/FiraCode%5Bwght%5D.ttf"
