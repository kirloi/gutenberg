#!/bin/bash
# Builds the web version into dist/web. Needs the wasm32-unknown-unknown target and wasm-bindgen-cli.
set -euo pipefail
cd "$(dirname "$0")/.."
${CARGO:-cargo} build --release --target wasm32-unknown-unknown -p gutenberg-app
mkdir -p dist/web
wasm-bindgen --target web --no-typescript --remove-name-section --remove-producers-section --out-name gutenberg --out-dir dist/web target/wasm32-unknown-unknown/release/gutenberg.wasm
sed "s/SIZE_OF_WASM/$(stat -c %s dist/web/gutenberg_bg.wasm)/" web/index.html > dist/web/index.html
ls -la dist/web
