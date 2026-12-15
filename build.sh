#!/usr/bin/env bash
# Build LIBERTY STREET IV (Rust -> WebAssembly -> WebGL2).
#
#   ./build.sh            compile the browser build into web/pkg/
#   ./build.sh test       run the headless Rust test suite
#   ./build.sh shots      render PNG screenshots with the native renderer
#   ./build.sh native     build the native screenshot/preview binary only
#
set -euo pipefail
cd "$(dirname "$0")"

# --- locate a Rust toolchain -------------------------------------------------
if [ -f ".rust/env.sh" ]; then
  # shellcheck disable=SC1091
  . ".rust/env.sh"
fi
if ! command -v cargo >/dev/null 2>&1; then
  echo "error: cargo not found. Install Rust from https://rustup.rs and re-run." >&2
  exit 1
fi

# --- locate wasm-bindgen -----------------------------------------------------
WB=""
if [ -x ".rust/bin/wasm-bindgen" ]; then
  WB=".rust/bin/wasm-bindgen"
elif command -v wasm-bindgen >/dev/null 2>&1; then
  WB="wasm-bindgen"
fi

ensure_target() {
  if ! rustup target list --installed 2>/dev/null | grep -q wasm32-unknown-unknown; then
    echo "==> adding the wasm32-unknown-unknown target"
    rustup target add wasm32-unknown-unknown
  fi
}

build_web() {
  ensure_target
  echo "==> cargo build --release --lib --target wasm32-unknown-unknown"
  cargo build --release --lib --target wasm32-unknown-unknown
  if [ -z "$WB" ]; then
    echo "error: wasm-bindgen not found." >&2
    echo "       cargo install wasm-bindgen-cli --version 0.2.130" >&2
    exit 1
  fi
  echo "==> wasm-bindgen -> web/pkg/"
  mkdir -p web/pkg
  "$WB" --target web --out-dir web/pkg --no-typescript \
    target/wasm32-unknown-unknown/release/liberty.wasm
  ls -la web/pkg/
  echo
  echo "Browser build ready. Serve this folder and open index.html:"
  echo "    python3 -m http.server 8123   # then http://127.0.0.1:8123/"
}

case "${1:-web}" in
  web)
    build_web
    ;;
  test)
    cargo test --lib
    ;;
  native)
    echo "==> cargo build --release --bin liberty-native"
    cargo build --release --bin liberty-native
    echo
    echo "Render screenshots with (needs Mesa EGL, no display required):"
    echo "    EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 \\"
    echo "      ./target/release/liberty-native --out shots --all"
    ;;
  shots)
    cargo build --release --bin liberty-native
    mkdir -p shots
    EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 \
      ./target/release/liberty-native --out shots --all
    ;;
  all)
    build_web
    cargo test --lib
    ;;
  *)
    echo "usage: ./build.sh [web|test|native|shots|all]" >&2
    exit 2
    ;;
esac
