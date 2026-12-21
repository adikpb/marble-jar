#!/usr/bin/env bash
# Install the Rune CLI at the exact revision pinned in .rune-pin.json.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export PATH="$HOME/.cargo/bin:$PATH"

rev="$(python3 - "$root/.rune-pin.json" <<'PY'
import json, sys
print(json.load(open(sys.argv[1]))["rev"])
PY
)"

if command -v rune >/dev/null 2>&1 && rune --version 2>/dev/null | grep -q "(${rev:0:12})"; then
  echo "Rune CLI already installed at pinned rev ${rev:0:12}: $(rune --version)"
  exit 0
fi

echo "Installing Rune CLI at rev $rev..."
cargo install --git https://github.com/anomalyco/rune --rev "$rev" rune-cli --locked
rune --version
