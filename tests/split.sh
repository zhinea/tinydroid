#!/bin/bash
# split.sh: an app in several parts, as archives of all kinds and as a folder. P=<profile> SYS=<image>
cd "$(dirname "$0")/.."; S=$(realpath ${SYS:-image}); M=$(realpath target/${P:-debug}/tinydroid)
T=$(mktemp -d); X=tests/split; N=0; E=0
bash $X/build.sh $T/s || exit 1
python3 -I - $T/s $T <<'PY'
import os, sys, zipfile
s, t = sys.argv[1:]
names = sorted(os.listdir(s))
def make(to, name, how, mode="w", obb=None):
    with zipfile.ZipFile(to, mode, how) as z:
        for n in names: z.write(f"{s}/{n}", name(n))
        if obb: z.writestr(obb, "obb\n")
        z.writestr("manifest.json", "{}")
O = "main.1.id.tinydroid.split.obb"
make(f"{t}/a.xapk", lambda n: n if n != "base.apk" else "id.tinydroid.split.apk", zipfile.ZIP_STORED, obb="Android/obb/id.tinydroid.split/" + O)
make(f"{t}/b.apks", lambda n: "splits/" + (n[7:].join(["base-", ""]) if n.startswith("config.") else n.replace(".apk", "-master.apk")), zipfile.ZIP_DEFLATED, obb=O)
make(f"{t}/c.apkm", lambda n: n if n == "base.apk" else "split_" + n, zipfile.ZIP_DEFLATED, obb=O)
make(f"{t}/g.apk+", lambda n: n if n == "base.apk" else "split_" + n, zipfile.ZIP_DEFLATED, obb=O)
# everything behind the first 4 GB; the hole before it takes no room on the disk
with open(f"{t}/d.zip", "wb") as f: f.truncate(4400 << 20)
make(f"{t}/d.zip", lambda n: "Split/" + n, zipfile.ZIP_STORED, "a", obb=O)
zipfile.ZipFile(f"{t}/e.xapk", "w").write(f"{s}/base.apk", "base.apk")
z = zipfile.ZipFile(f"{t}/f.xapk", "w"); [z.write(f"{s}/{n}", n) for n in ("base.apk", "config.armeabi_v7a.apk")]; z.close()
PY
mkdir $T/folder; for a in base feature assetpack config.xhdpi config.in config.arm64_v8a; do cp $T/s/$a.apk $T/folder/$([ $a = base ] || echo split_)$a.apk; done; echo obb > $T/folder/main.1.id.tinydroid.split.obb
is() { if [ "$2" = "$3" ]; then N=$((N + 1)); else E=$((E + 1)); echo "FAILED: $1: $2"; fi; }
run() { timeout 60 $M "$@" --sys $S --locale id-ID --log 4 > $T/log 2>&1; }
good() { is "$1" "$(grep -c 'Split: .*: ok' $T/log) $(grep -a 'Split: .*FAILED\|Crash\|toast' $T/log | cut -c1-200)" "40 "; }
for a in a.xapk b.apks c.apkm g.apk+ folder d.zip; do rm -rf $T/data; run $T/$a --data $T/data --script "until Split 15000; wait 600"; good $a; done
run --data $T/data --open /data/app/id.tinydroid.split --script "until Split 15000; wait 600"; good "again, from the storage"
is "nothing is left over" "$(ls -A $T/data/data/app)" id.tinydroid.split
# an archive that lies among the apps is installed and goes
rm -rf $T/data; mkdir -p $T/data/data/app; cp $T/a.xapk $T/data/data/app/; run --data $T/data --script "wait 4000"
is "put there by hand" "$(ls -A $T/data/data/app)" id.tinydroid.split
# (the log has the words of Android, and is in English, whatever the device speaks)
for a in "e.xapk:Missing split" "f.xapk:only has code for other processors"; do rm -rf $T/data; run $T/${a%%:*} --data $T/data --script "wait 3000"; is "${a%%:*} is refused" "$(ls -A $T/data/data/app)$(grep -a 'not installed' $T/log | grep -c "${a#*:}")" 1; done
[ -n "$KEEP" ] && cp -r $T/s $T/*.xapk $T/*.apk[sm] $KEEP; cp $T/log /tmp/split.log; rm -rf $T
echo "split: $N ok, $E failed"; [ $E = 0 ]
