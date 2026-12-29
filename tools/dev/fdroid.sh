#!/bin/bash
# fdroid.sh: the free apps that the suites open (adb.sh, smooth.sh), from f-droid.org into $TOOLS/fdroid/<package>_<version>/base.apk. It ends with 1 if one of them could not be had.
. "$(dirname "$0")/env.sh"; bad=0
for n in com.tananaev.calculator_11 org.billthefarmer.editor_198 org.andstatus.game2048_49 org.fossify.calendar_25 org.fossify.notes_13 com.fsck.k9_39049 net.gsantner.markor_164; do
    d=$TOOLS/fdroid/$n; [ -f "$d/base.apk" ] && continue; mkdir -p "$d"; echo "$n"
    # versions that are no longer the newest move to the archive
    for r in repo archive; do curl -fsL --retry 3 -o "$d/t" "https://f-droid.org/$r/$n.apk" && mv "$d/t" "$d/base.apk" && break; done
    [ -f "$d/base.apk" ] || { echo "no longer there: $n"; rm -rf "$d"; bad=1; }
done
exit $bad
