#!/usr/bin/env bash
# Build the Marble Jar web app and assemble the PWA shell around Rune's wasm output.
#
# Usage: scripts/build-web.sh [OUT_DIR] [extra web-build.sh options...]
#   OUT_DIR defaults to dist.
#
# The resulting folder uses relative URLs, so it can be served from any subpath
# (GitHub Pages serves it at /marble-jar/).
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
out="${1:-dist}"
if [[ $# -gt 0 ]]; then
  shift
fi
if [[ "$out" != /* ]]; then
  out="$root/$out"
fi

export PATH="$HOME/.cargo/bin:$PATH"
"$root/scripts/web-build.sh" marble-jar --out "$out" "$@"

# Rune only writes index.html when it is missing or has its generated marker;
# ours is hand-authored, so copy it in after the wasm build finishes.
cp "$root/web/index.html" "$out/index.html"
mkdir -p "$out/icons"
cp "$root/public/manifest.json" "$out/manifest.json"
cp "$root/public/icons/"* "$out/icons/"

echo "Built Marble Jar web shell in $out"
