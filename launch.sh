#!/bin/bash
# LIBERTY STREET IV — game launcher (Linux / macOS)
# Serves the prebuilt Rust/WebAssembly build on http://localhost:8123/
set -e
cd "$(dirname "$0")"

if [ ! -f "web/pkg/liberty_bg.wasm" ]; then
  echo "web/pkg is missing — running ./build.sh first (needs Rust + wasm-bindgen)"
  ./build.sh web
fi

PORT="${1:-8123}"
echo "=================================================="
echo "  LIBERTY STREET IV — Rust + WebGL2"
echo "  Open: http://localhost:${PORT}/"
echo "  Ctrl+C to stop"
echo "=================================================="
python3 -m http.server "$PORT"
