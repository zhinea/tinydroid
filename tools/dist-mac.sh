#!/bin/bash
# dist-mac.sh <image dir> <out.dmg>: the Mac version for this kind of processor, with the image in it, and <out.dmg>.sha256 beside it. Run tools/dev/java.sh before, or take an image that is of this
# version. No Tinydroid may run meanwhile. The app is not signed with a certificate of Apple, so other Macs ask before they open it (docs/usage.md).
set -e
cd "$(dirname "$0")/.."; I=$1; O=$2; [ -d "$I/system" ] && [ -n "$O" ] || { sed -n 's/^# \(dist-mac.sh [^:]*\):.*/\1/p' "$0"; exit 2; }
[ -f "$I/NOTICE.txt" ] || { echo "$I/NOTICE.txt is missing, the notices of what is in the image"; exit 1; }
T=$(mktemp -d); trap 'rm -rf "$T"' EXIT; mkdir "$T/dmg"; A=$T/dmg/Tinydroid.app; S=$A/Contents/Resources/image/system
tools/app.sh "$I" "$A"
# the class index and what is known about the methods of the platform are made on the first start, the latter in its pauses; ship them (as tools/dist.sh does), and sign again
"$A/Contents/Helpers/tinydroid" --sys "$A/Contents/Resources/image" --data "$T/storage" --no-adb --no-stats --script "wait 12000" > "$T/log" 2>&1 || { tail -3 "$T/log"; exit 1; }
for x in classes facts; do n=$(ls -S "$T"/storage/data/cache/$x-*.idx 2> /dev/null | head -1); [ -z "$n" ] || { rm -f "$S"/framework/$x-*.idx; cp "$n" "$S/framework/"; }; done
mkdir -p "$S/etc/apps"; cp "$T"/storage/data/system/apps/system-app-home.apk.{txt,png} "$S/etc/apps/" 2> /dev/null || true
codesign --force --sign - "$A"; codesign --verify --strict --deep "$A"
! strings -a "$A/Contents/Helpers/tinydroid" "$A/Contents/MacOS/Tinydroid" | grep -F "$HOME/" || { echo "the program names a folder of whoever has built it"; exit 1; }
cp LICENSE "$T/dmg/LICENSE.txt"; cp NOTICE "$T/dmg/NOTICE.txt"; ln -s /Applications "$T/dmg/Applications"
mkdir -p "$(dirname "$O")"; rm -f "$O"; hdiutil create -quiet -volname Tinydroid -srcfolder "$T/dmg" -format ULMO "$O"; hdiutil verify -quiet "$O"
(cd "$(dirname "$O")" && shasum -a 256 "$(basename "$O")" | tee "$(basename "$O").sha256"); ls -la "$O"
echo "The source code of the OpenJDK classes (openjdk-classes-src.tar.gz, tools/licences.sh) has to be offered at the same place."
