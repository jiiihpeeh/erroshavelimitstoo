#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

latex=0
for arg in "$@"; do
  case "$arg" in
    --latex) latex=1 ;;
    --typst) latex=0 ;;
    *) echo "usage: $0 [--latex]" >&2; exit 2 ;;
  esac
done

features=()
if [ "$latex" = 1 ]; then
  features=(--no-default-features)
  echo "Building the smaller LaTeX-only bundle…"
else
  echo "Including the Typst preview backend…"
fi

cargo build --target wasm32-unknown-unknown --profile wasm-release --lib "${features[@]}"
wasm-bindgen \
  --target web \
  --out-dir web/pkg \
  --out-name erroshavelimitstoo \
  target/wasm32-unknown-unknown/wasm-release/erroshavelimitstoo.wasm

WASM=web/pkg/erroshavelimitstoo_bg.wasm

# `wasm-opt` is worth roughly 7 MB here.  Keep the original if the local
# Binaryen is too old or does not know one of the feature flags.
if command -v wasm-opt >/dev/null 2>&1; then
  tmp="$(mktemp)"
  if wasm-opt -Oz \
      --enable-bulk-memory \
      --enable-nontrapping-float-to-int \
      --enable-sign-ext \
      --enable-mutable-globals \
      --enable-multivalue \
      --enable-reference-types \
      --enable-simd \
      "$WASM" -o "$tmp"; then
    mv "$tmp" "$WASM"
  else
    rm -f "$tmp"
    echo "wasm-opt failed; keeping the unoptimized wasm" >&2
  fi
fi

# Pre-compress for the tiny local server (and for static hosts that support
# pre-compressed assets).
if command -v brotli >/dev/null 2>&1; then
  brotli -q 11 -f -o "$WASM.br" "$WASM"
fi
if command -v gzip >/dev/null 2>&1; then
  gzip -9 -c "$WASM" > "$WASM.gz"
fi

chmod 644 "$WASM" "$WASM.br" "$WASM.gz" 2>/dev/null || true
ls -lh web/pkg/erroshavelimitstoo_bg.wasm*
echo
echo "Web build ready in web/."
echo "Serve it with: python3 web/serve.py"
