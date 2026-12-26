#!/bin/bash
# What people download, made on the system it is for: pack.sh folder-for-them. Needs `cargo build --release` first.
set -euo pipefail
cd "$(dirname "$0")/.."
out=$1
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
name=Gutenberg-$version
work=target/pack-$version-$$
mkdir -p "$out" "$work"
case $(uname -s) in
  Linux)
    mkdir "$work/$name-linux"
    cp target/release/gutenberg LICENSE "$work/$name-linux/"
    tar -C "$work" -czf "$out/$name-linux.tar.gz" "$name-linux"
    ;;
  Darwin)
    app=$work/disk/Gutenberg.app/Contents
    mkdir -p "$app/MacOS" "$app/Resources" "$work/icon.iconset"
    cp target/release/gutenberg "$app/MacOS/"
    cp LICENSE "$app/Resources/"
    for s in 16 32 128 256 512; do
      sips -z $s $s packaging/icon-mac.png --out "$work/icon.iconset/icon_${s}x$s.png" > /dev/null
      sips -z $((s * 2)) $((s * 2)) packaging/icon-mac.png --out "$work/icon.iconset/icon_${s}x$s@2x.png" > /dev/null
    done
    iconutil -c icns "$work/icon.iconset" -o "$app/Resources/icon.icns"
    sed "s/VERSION/$version/" packaging/Info.plist > "$app/Info.plist"
    plutil -lint "$app/Info.plist"
    # Not a signature that says who made it, only the one without which Apple silicon runs nothing.
    codesign --force --sign - "$work/disk/Gutenberg.app"
    codesign --verify --strict "$work/disk/Gutenberg.app"
    ln -s /Applications "$work/disk/Applications"
    # Now and then the disk is still being looked at by something else.
    for try in 1 2 3; do hdiutil create -volname Gutenberg -srcfolder "$work/disk" -fs HFS+ -format UDZO -ov "$out/$name-macos.dmg" && break; [ $try = 3 ] && exit 1; sleep 5; done
    hdiutil verify "$out/$name-macos.dmg"
    ;;
  *)
    mkdir "$work/$name-windows"
    cp target/release/gutenberg.exe LICENSE "$work/$name-windows/"
    # The installer, by WiX 3, which GitHub's machines have and WIX says where.
    "$WIX/bin/candle" -nologo -arch x64 -dVersion="$version" -out "$work/" packaging/windows.wxs
    "$WIX/bin/light" -nologo -ext WixUIExtension -ext WixUtilExtension -spdb -out "$work/$name-windows.msi" "$work/windows.wixobj"
    cp "$work/$name-windows.msi" "$out/"
    # For those who may not install anything, or don't want to.
    here=$PWD
    (cd "$out" && absolute=$PWD && cd "$here/$work" && 7z a -tzip -bso0 "$(cygpath -w "$absolute/$name-windows.zip")" "$name-windows")
    ;;
esac
ls -l "$out"
