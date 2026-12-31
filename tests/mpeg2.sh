#!/bin/bash
# mpeg2.sh: MPEG-2 streams must decode through the video unit of the graphics card like ffmpeg decodes them itself.
# Needs a Windows host with a graphics card that decodes MPEG-2 (D3D11VA); on anything else it builds and does nothing.
# The pictures are compared by their mean absolute difference: hardware and software IDCT differ in the last bit.
# The checker in host/src/win/film.rs puts the pictures out in display order, whole macroblocks.
cd "$(dirname "$0")/.."; D=${D:-$(mktemp -d)}; mkdir -p $D; ok=0; bad=0; PY=${PY:-python3}
case "$(uname -s)" in MINGW*|MSYS*|CYGWIN*) ;; *) echo "skipped: no video unit of a Windows graphics card"; exit 0 ;; esac
# one stream: name, the ffmpeg arguments for the encoder, width and height as encoded (the checker's frames are rounded up to 16)
one() {
    ffmpeg -v error -y $2 -f mpeg2video $D/$1.m2v < /dev/null || { echo "BAD $1: not encoded"; bad=$((bad + 1)); return; }
    ffmpeg -v error -y -i $D/$1.m2v -f rawvideo -pix_fmt yuv420p $D/$1.a < /dev/null
    M2V=$D/$1.m2v M2V_OUT=$D/$1.b cargo test --profile quick -q -p tinydroid film_decodes -- --nocapture 2>&1 | grep -E "pictures|error" | tail -1 > $D/$1.log
    if [ ! -s $D/$1.b ]; then echo "BAD $1: not decoded: $(cat $D/$1.log)"; bad=$((bad + 1)); return; fi
    r=$($PY - "$3" "$4" $D/$1.a $D/$1.b <<'EOF'
import sys
W, H = int(sys.argv[1]), int(sys.argv[2]); a = open(sys.argv[3], 'rb').read(); b = open(sys.argv[4], 'rb').read()
Wm, Hm = (W + 15) // 16 * 16, (H + 15) // 16 * 16
fs, fsm = W * H * 3 // 2, Wm * Hm * 3 // 2
n = len(a) // fs
if n == 0 or n != len(b) // fsm: print("BAD pictures %d of %d" % (len(b) // fsm, n)); sys.exit(1)
worst = 0.0
lw, lh, cw, ch, lwm, cwm = W, H, W // 2, H // 2, Wm // 2, Wm // 2
for k in range(n):
    # (offset in ffmpeg's frame, offset in ours, width, stride of ours, height)
    for ca, cb, w, wm, h in [(0, 0, lw, Wm, lh), (lw * lh, Wm * Hm, cw, cwm, ch), (lw * lh + cw * ch, Wm * Hm + cwm * (Hm // 2), cw, cwm, ch)]:
        for y in range(h):
            ra = a[k * fs + ca + y * w: k * fs + ca + (y + 1) * w]; rb = b[k * fsm + cb + y * wm: k * fsm + cb + y * wm + w]
            worst = max(worst, sum(abs(x - y) for x, y in zip(ra, rb)) / w)
print("%d pictures, worst line %.3f" % (n, worst))
sys.exit(0 if worst <= 2.0 else 1)
EOF
) || { echo "BAD $1: $r"; bad=$((bad + 1)); return; }
    echo "ok $1: $r"; ok=$((ok + 1))
}
one t "-f lavfi -i testsrc2=size=320x240:rate=25 -t 2 -c:v mpeg2video -q:v 3" 320 240
one nb "-f lavfi -i testsrc2=size=320x240:rate=25 -t 2 -c:v mpeg2video -q:v 3 -bf 0" 320 240
one odd "-f lavfi -i testsrc2=size=256x180:rate=25 -t 1 -c:v mpeg2video -q:v 3" 256 180
one p720 "-f lavfi -i testsrc2=size=1280x720:rate=25 -t 1 -c:v mpeg2video -q:v 4 -b:v 8M -bf 2 -g 12" 1280 720
one p1080 "-f lavfi -i testsrc2=size=1920x1080:rate=25 -t 1 -c:v mpeg2video -q:v 4 -b:v 15M -maxrate 18M -bufsize 6M -bf 2 -g 12" 1920 1080
[ -z "$KEEP" ] && rm -rf $D
echo "$ok same, $bad different"; [ $bad = 0 ]
