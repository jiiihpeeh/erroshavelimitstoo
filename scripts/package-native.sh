#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

latex=0
typst=0
size_profile=0
for arg in "$@"; do
  case "$arg" in
    --latex) latex=1 ;;
    --typst) typst=1 ;;
    --size) size_profile=1 ;;
    *) echo "usage: $0 [--latex|--typst] [--size]" >&2; exit 2 ;;
  esac
done

if [ "$latex" = 1 ] && [ "$typst" = 1 ]; then
  echo "error: --latex and --typst are mutually exclusive" >&2
  exit 2
fi

features=()
suffix=""
if [ "$latex" = 1 ]; then
  features=(--no-default-features)
  suffix="-latex"
elif [ "$typst" = 1 ]; then
  suffix="-typst"
fi

if [ "$size_profile" = 1 ]; then
  cargo build --profile release-size "${features[@]}"
  source_dir="target/release-size"
  suffix="${suffix}-size"
else
  cargo build --release "${features[@]}"
  source_dir="target/release"
fi

mkdir -p dist
name="erroshavelimitstoo${suffix}-linux-x86_64"
cp "$source_dir/erroshavelimitstoo" "dist/$name"

if command -v upx >/dev/null 2>&1; then
  echo "Packing with UPX (LZMA)…"
  upx --best --lzma "dist/$name"
  upx -t "dist/$name"
else
  echo "UPX not found; leaving the binary uncompressed."
fi

ls -lh "dist/$name"
echo
echo "Note: UPX-packed binaries are convenient for a personal Linux download,"
echo "but avoid them for signed Windows/macOS releases and expect some antivirus"
echo "false positives."
