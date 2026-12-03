#!/usr/bin/env bash
# Makes Homebrew's versioned gexiv2 pkg-config file discoverable as "gexiv2".
set -euo pipefail

if [[ "$(uname -s)" != "Darwin" ]]; then
  echo "This script is only needed on macOS." >&2
  exit 1
fi

if ! command -v brew >/dev/null 2>&1; then
  echo "Homebrew is required: https://brew.sh" >&2
  exit 1
fi

if ! brew list gexiv2 >/dev/null 2>&1; then
  brew install gexiv2
fi

prefix="$(brew --prefix)"
pkgdir="$(brew --prefix gexiv2)/lib/pkgconfig"
pc_file="$(find "$pkgdir" -maxdepth 1 -name 'gexiv2-*.pc' | head -n 1)"

if [[ -z "$pc_file" ]]; then
  echo "Could not find a gexiv2 pkg-config file in $pkgdir" >&2
  exit 1
fi

ln -sfn "$pc_file" "$prefix/lib/pkgconfig/gexiv2.pc"
echo "Linked $pc_file -> $prefix/lib/pkgconfig/gexiv2.pc"
pkg-config --modversion gexiv2
