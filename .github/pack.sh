#!/bin/bash
# One archive for each system, with the licence in it: pack.sh version folder-of-builds folder-for-archives
set -euo pipefail
version=$1 apps=$2 out=$3
mkdir -p "$out"
for system in windows macos ubuntu; do
  name=Gutenberg-$version-${system/ubuntu/linux}
  mkdir -p "$apps/$name"
  cp "$apps/gutenberg-$system-latest/"gutenberg* LICENSE "$apps/$name/"
  if [ $system = windows ]; then (cd "$apps" && zip -qr - "$name") > "$out/$name.zip"; else
    # Kept builds lose the right to run.
    chmod +x "$apps/$name/gutenberg"
    tar -C "$apps" -czf "$out/$name.tar.gz" "$name"
  fi
done
