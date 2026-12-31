#!/bin/bash
# app.sh [image dir [out.app]]: target/Tinydroid.app or another one, for this kind of Mac. With the folder `image` in it if there is one, otherwise the app looks for it in ~/Library/Application Support/Tinydroid.
# It needs Rust and the command line tools of Xcode. It is signed for this computer only: to pass it on takes a certificate of Apple and their notarization, and this script does neither.
set -e
cd "$(dirname "$0")/.."; I=${1:-image}; A=${2:-target/Tinydroid.app}; C=$A/Contents; W=$(mktemp -d); trap 'rm -rf "$W"' EXIT
[ -d "$I/system" ] || { [ -z "$1" ] || { echo "$1 is no system image: it has no folder \"system\""; exit 1; }; I=; }
export MACOSX_DEPLOYMENT_TARGET=12.0
# (messages about faults name the file, but not where the libraries lie on the computer that builds, which has the name of somebody in it)
cargo build --release -p tinydroid --no-default-features --config "target.$(rustc -vV | sed -n 's/^host: //p').rustflags=['--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}/registry/src=/cargo','--remap-path-prefix=$(rustc --print sysroot)/lib/rustlib/src/rust=/rust']"
rm -rf "$A"; mkdir -p "$C/MacOS" "$C/Helpers" "$C/Resources"
xcrun swiftc -O -target "$(uname -m)-apple-macos$MACOSX_DEPLOYMENT_TARGET" host/mac/Tinydroid.swift -o "$C/MacOS/Tinydroid"
"$C/MacOS/Tinydroid" --test > /dev/null
# (not beside the other one: for the file system of a Mac they have the same name)
cp target/release/tinydroid "$C/Helpers/"; cp LICENSE NOTICE "$C/Resources/"
sed "s/VERSION/$(sed -n 's/^version = "\(.*\)"/\1/p' host/Cargo.toml | head -1)/" host/mac/Info.plist > "$C/Info.plist"; plutil -lint -s "$C/Info.plist"
mkdir "$W/Tinydroid.iconset"
for n in 16 32 128 256; do for k in 1 2; do sips -z $((n * k)) $((n * k)) website/public/icon-512.png --out "$W/Tinydroid.iconset/icon_${n}x$n$([ $k = 1 ] || echo @2x).png" > /dev/null; done; done
iconutil -c icns "$W/Tinydroid.iconset" -o "$C/Resources/Tinydroid.icns"
if [ -n "$I" ]; then
    # (-c: on the file system of macOS the copy shares its blocks with the original)
    cp -cR "$I" "$C/Resources/image" 2> /dev/null || cp -R "$I" "$C/Resources/image"
    # what belongs to this very version, if it has been built (tools/dev/java.sh)
    D=$C/Resources/image/system; for p in tinydroid.dex:framework home.apk:app; do [ ! -f "target/${p%:*}" ] || { mkdir -p "$D/${p#*:}"; cp "target/${p%:*}" "$D/${p#*:}/"; }; done
    # a signature takes no links that begin at the root: they become relative ones to the same place
    (cd "$C/Resources/image" && find . -type l | while read -r l; do t=$(readlink "$l"); case $t in /*) d=${l#./}; u=; while [ "$d" != "${d#*/}" ]; do d=${d#*/}; u=../$u; done; ln -sfn "$u${t#/}" "$l";; esac; done)
fi
codesign --force --sign - "$C/Helpers/tinydroid"; codesign --force --sign - "$A"
codesign --verify --strict "$A"
du -sh "$A"
[ -n "$I" ] || echo "There is no system image in it. See docs/building.md"
