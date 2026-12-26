#!/usr/bin/env bash
# Usage: bash scripts/package.sh <path/to/libchristmaschests.so>
set -euo pipefail
cd "$(dirname "$0")/.."
stage="$(mktemp -d)"
cp manifest.json assets/icon.png "$stage/"
cp "${1:?path to .so}" "$stage/libchristmaschests.so"
rm -f ChristmasChests.mcmod
(cd "$stage" && zip -9 -q "$OLDPWD/ChristmasChests.mcmod" manifest.json icon.png libchristmaschests.so)
rm -rf "$stage"
