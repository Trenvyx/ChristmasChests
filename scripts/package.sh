#!/usr/bin/env bash
# Usage: bash scripts/package.sh <path/to/libcristmaschests.so>
set -euo pipefail
cd "$(dirname "$0")/.."
stage="$(mktemp -d)"
cp manifest.json assets/icon.png "$stage/"
cp "${1:?path to .so}" "$stage/libcristmaschests.so"
rm -f CristmasChests.mcmod
(cd "$stage" && zip -9 -q "$OLDPWD/CristmasChests.mcmod" manifest.json icon.png libcristmaschests.so)
rm -rf "$stage"
