#!/bin/bash
# gallery.sh [photos] [films] | old: the media store with 2000 photos and 200 films: how long a gallery waits for the first question of all, the first of a process, the
# next ones, and the one after a new file; memory before, while and 10 s after; what goes to the disk. Needs ffmpeg. From outside: BIN, SYS, O (logs)
cd "$(dirname "$0")/../.."; BIN=${BIN:-target/${P:-quick}/tinydroid}; SYS=${SYS:-image}; O=${O:-target/gallery}; mkdir -p $O; A=$O/gallery.apk; N=${1:-2000}; V=${2:-200}
[ -f $A ] && [ -z "$(find tests/gallery tests/apk.sh -newer $A -type f)" ] || bash tests/apk.sh tests/gallery $A > $O/apk.log 2>&1 || { cat $O/apk.log; exit 1; }
[ -f $O/v.mp4 ] || {
  ffmpeg -loglevel error -y -f lavfi -i "testsrc2=s=4000x3000:r=1" -frames:v 1 -q:v 4 $O/p.jpg
  ffmpeg -loglevel error -y -f lavfi -i "testsrc2=s=1280x720:r=30:d=3" -f lavfi -i "sine=d=3" -c:v libx264 -preset veryfast -pix_fmt yuv420p -c:a aac $O/v.mp4; }
# first the same app as one for Android 9, which asks in ways that nobody has ever promised
[ -f $O/old.apk ] && [ $O/old.apk -nt $A ] || { rm -rf $O/old; cp -r tests/gallery $O/old; sed -i 's/targetSdkVersion="30"/targetSdkVersion="28"/' $O/old/AndroidManifest.xml; bash tests/apk.sh $O/old $O/old.apk > $O/apk.log 2>&1 || { cat $O/apk.log; exit 1; }; }
D=$(mktemp -d); timeout 30 $BIN $O/old.apk --sys $SYS --data $D --no-adb --log 4 --script "wait 6000" > $O/old.log 2>&1 < /dev/null; rm -rf $D
grep -aE -A6 "FAILED|FATAL|panicked" $O/old.log; echo "== for Android 9: $(grep -ac ' gallery: old: .*: ok' $O/old.log) ok, $(grep -acE ' gallery: old: .*: FAILED|FATAL' $O/old.log) failed"; [ "$1" = old ] && exit
D=$(mktemp -d); trap 'rm -rf $D' EXIT
python3 - $D/storage/emulated/0 $O $N $V <<'P'
import os, sys
root, src, n, v = sys.argv[1], sys.argv[2], int(sys.argv[3]), int(sys.argv[4])
# the head of a photo is enough for the store, and 2000 whole ones are 5 GB
p, f = open(src + '/p.jpg', 'rb').read(), open(src + '/v.mp4', 'rb').read()
for i in range(n + v):
    d = '%s/%s/%d' % (root, 'DCIM' if i % 3 < 2 else 'Pictures', i % 12 if i else 0)
    os.makedirs(d, exist_ok=True)
    q = '%s/%d.%s' % (d, i, 'jpg' if i < n else 'mp4')
    open(q, 'wb').write((p if i < 5 else p[:40000]) if i < n else f)
    os.utime(q, (1.6e9 + i * 5000,) * 2)
P
for k in "the first time" "the next process"; do
  echo "== $k"
  timeout 60 $BIN $A --sys $SYS --data $D --no-adb --log 4 --size 480x854 --script "wait 2500; mem; io; wait 2500; mem; wait 13000; mem; io" > $O/log 2>&1 < /dev/null
  grep -aE " gallery: | mem|written to the disk|FATAL|panicked" $O/log | sed 's/^/   /' | cut -c1-230
done
ls -la $D/data/system/media.db* | sed 's/^/   /'
