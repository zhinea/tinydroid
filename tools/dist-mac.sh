#!/bin/bash
# dist-mac.sh <image dir> <out.zip>: build a signed Apple Silicon Tinydroid.app bundle, and place
# openjdk-classes-src.tar.gz beside it as required by GPLv2 section 3 (see tools/licences.sh).
# Environment variables:
#   SIGN_ID          codesign identity (default: "-" ad-hoc with Hardened Runtime + allow-jit)
#   NOTARY_PROFILE   optional notarytool keychain profile to submit and staple the app (requires real SIGN_ID)
set -euo pipefail
cd "$(dirname "$0")/.."
if [ $# -lt 2 ]; then
    echo "usage: $0 <image-dir> <out.zip>" >&2
    exit 2
fi

VER=$(sed -n 's/^version = "\(.*\)"/\1/p' host/Cargo.toml | head -1)
IMG=$(cd "$1" && pwd)
OUT_DIR=$(mkdir -p "$(dirname "$2")" && cd "$(dirname "$2")" && pwd)
OUT="$OUT_DIR/$(basename "$2")"
SIGN_ID="${SIGN_ID:--}"
ENT="$PWD/tools/mac/entitlements.plist"

if [ ! -d "$IMG/system" ]; then
    echo "missing Android system image under $IMG/system" >&2
    exit 1
fi
if [ ! -f target/tinydroid.dex ] || [ ! -f target/home.apk ]; then
    echo "missing target/tinydroid.dex or target/home.apk; run tools/dev/java.sh first" >&2
    exit 1
fi
if [ -n "${NOTARY_PROFILE:-}" ] && [ "$SIGN_ID" = "-" ]; then
    echo "NOTARY_PROFILE requires a Developer ID SIGN_ID (cannot notarize ad-hoc signature)" >&2
    exit 2
fi

bash tools/licences.sh "$IMG" "$OUT_DIR"
python3 -B tools/mkimage.py --world "$IMG"

STAGE=$(mktemp -d)
cleanup() { rm -rf "$STAGE" target/own target/own.zip; }
trap cleanup EXIT

I18N=apex/com.android.i18n/etc/icu
rm -rf target/own target/own.zip
mkdir -p target/own/system/framework target/own/system/app "target/own/$I18N"
cp target/tinydroid.dex target/own/system/framework/
cp target/home.apk target/own/system/app/
cp java/icu/translit66l.dat "target/own/$I18N/"
(cd target/own && zip -q -9 ../own.zip system/framework/tinydroid.dex system/app/home.apk "$I18N/translit66l.dat")
export TINYDROID_OWN="$PWD/target/own.zip"

unset RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_BUILD_RUSTFLAGS CARGO_TARGET_AARCH64_APPLE_DARWIN_RUSTFLAGS
export MACOSX_DEPLOYMENT_TARGET=13.0
export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}/registry/src=/cargo"
cargo build --locked --release --no-default-features -p tinydroid

APP="$STAGE/Tinydroid.app"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"

cp target/release/tinydroid "$APP/Contents/MacOS/tinydroid"
chmod 755 "$APP/Contents/MacOS/tinydroid"
cp -R "$IMG" "$APP/Contents/Resources/image"
cp target/tinydroid.dex "$APP/Contents/Resources/image/system/framework/"
cp target/home.apk "$APP/Contents/Resources/image/system/app/"
mkdir -p "$APP/Contents/Resources/image/$I18N" "$APP/Contents/Resources/image/system/etc"
cp java/icu/translit66l.dat "$APP/Contents/Resources/image/$I18N/"
printf '%s\n' "$VER" > "$APP/Contents/Resources/image/system/etc/tinydroid.version"
python3 -B tools/words.py "$APP/Contents/Resources/image"
python3 tools/arrange.py "$APP/Contents/Resources/image"
cp README.md LICENSE NOTICE "$APP/Contents/Resources/"

cat > "$APP/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key>
    <string>en</string>
    <key>CFBundleDisplayName</key>
    <string>Tinydroid</string>
    <key>CFBundleDocumentTypes</key>
    <array>
        <dict>
            <key>CFBundleTypeExtensions</key>
            <array>
                <string>apk</string>
            </array>
            <key>CFBundleTypeName</key>
            <string>Android Package</string>
            <key>CFBundleTypeRole</key>
            <string>Viewer</string>
        </dict>
    </array>
    <key>CFBundleExecutable</key>
    <string>tinydroid</string>
    <key>CFBundleIdentifier</key>
    <string>id.tinydroid.app</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>CFBundleName</key>
    <string>Tinydroid</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>${VER}</string>
    <key>CFBundleVersion</key>
    <string>${VER}</string>
    <key>LSMinimumSystemVersion</key>
    <string>13.0</string>
    <key>NSHighResolutionCapable</key>
    <true/>
</dict>
</plist>
EOF

SIGN_ARGS=(--force --options runtime --entitlements "$ENT" --sign "$SIGN_ID")
if [ "$SIGN_ID" != "-" ]; then
    SIGN_ARGS+=(--timestamp)
fi
codesign "${SIGN_ARGS[@]}" "$APP"
codesign --verify --deep --strict --verbose=2 "$APP"

rm -f "$OUT"
ditto -c -k --sequesterRsrc --keepParent "$APP" "$OUT"

if [ -n "${NOTARY_PROFILE:-}" ]; then
    xcrun notarytool submit "$OUT" --keychain-profile "$NOTARY_PROFILE" --wait
    xcrun stapler staple "$APP"
    rm -f "$OUT"
    ditto -c -k --sequesterRsrc --keepParent "$APP" "$OUT"
fi

ls -lh "$OUT"
