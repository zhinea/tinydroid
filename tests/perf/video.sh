#!/bin/bash
# video.sh [kind...]: feeds with videos (tests/video): cards (a list of cards), page (pages as high as the screen), surface (pages in SurfaceViews), simple (pages with
# MediaPlayer), still (one 720p clip, nobody touches anything), calm (the same with MediaPlayer), scroll (the list, always in motion), load (the same with a photo between two videos and 80 MB of Java objects, half of them never needed again), fast (300 pages one after the other, so that decoders end in the middle of their work), leave (something
# else in front and back, then to the home screen and opened again). For each: what the app saw and heard, the work for each picture, memory. From outside: BIN, SYS, O (logs, pictures), Z (size), DPI, ARGS, CLIPS (the first letters of the clips; ijkl are H.265)
cd "$(dirname "$0")/../.."; BIN=${BIN:-target/${P:-quick}/tinydroid}; SYS=${SYS:-image}; O=${O:-target/video}; W=target/video.src; mkdir -p $O; A=target/video.apk
# clip <name> <profile> <kbit> <channels> <more> <what else>: H.264, or H.265 if there is no profile; name-width-height-fps-ms. Its pictures have their number in the first line, and a blue corner
coded() { [ $1 = hevc ] && echo "-c:v libx265 -tag:v hvc1 -preset fast -x265-params log-level=none:pools=2:info=0" || echo "-c:v libx264 -threads 2 -preset fast -profile:v $1"; }
clip() {
  local n=$1 w h f ms k i m; IFS=- read -r _ w h f ms <<< "$n"; m="drawbox=0:0:iw:ih/20:black:fill,drawbox=0:0:iw/10:ih/20:white:fill,drawbox=iw*9/10:0:iw/10:ih/20:red:fill,drawbox=0:ih*19/20:iw/10:ih/20:blue:fill"
  for k in 0 1 2 3 4 5 6 7; do m+=",drawbox=iw*$((k + 1))/10:0:iw/10+1:ih/20:white:fill:enable='mod(floor(n/$((1 << k))),2)'"; done
  i="testsrc2=s=${w}x$h:r=$f,noise=alls=5:allf=t,$m"; [ "$6" = turned ] && i+=",transpose=2"
  # the end of the sound and of the pictures is the same moment, as near as can be
  ffmpeg -v error -y -f lavfi -i "$i" -f lavfi -i "sine=440:r=44100:b=2" -t $(awk "BEGIN { print $ms / 1000 }") -pix_fmt yuv420p $(coded $2) -b:v $3k -maxrate $3k -bufsize $(($3 * 2))k -g $((f * 2)) -c:a aac -ac $4 -movflags +faststart $5 $W/assets/$n.tmp.mp4 < /dev/null || return 1
  if [ "$6" = turned ]; then ffmpeg -v error -y -display_rotation 270 -i $W/assets/$n.tmp.mp4 -c copy -movflags +faststart $W/assets/$n.mp4 < /dev/null; rm $W/assets/$n.tmp.mp4; else mv $W/assets/$n.tmp.mp4 $W/assets/$n.mp4; fi
  # it ends in the middle: its tables speak of more than there is
  [ "$6" != cut ] || truncate -s $(($(stat -c %s $W/assets/$n.mp4) * 6 / 10)) $W/assets/$n.mp4
}
if [ ! -f $A ] || [ -n "$(find tests/video tests/perf/video.sh -newer $A -type f)" ]; then
  mkdir -p $W/assets; cp -r tests/video/. $W/
  if [ ! -f $W/assets/made ] || [ "$(cat $W/assets/made)" != "$(declare -f clip coded | md5sum)" ]; then
    rm -f $W/assets/*; clip a-480-854-30-6000 baseline 900 2 & clip b-540-960-30-5000 main 1200 1 & clip c-720-1280-30-6000 high 2000 2 & clip d-720-1280-60-4000 high 3000 2 & wait
    clip e-1080-1920-30-5000 high 4500 2 & clip f-1280-720-30-5000 main 2000 2 & clip g-720-1280-30-5000 high 1800 2 "" turned & clip h-540-960-30-6000 high 1200 2 "" cut & wait
    clip i-540-960-30-5000 hevc 800 2 & clip j-720-1280-30-6000 hevc 1400 2 & wait; clip k-720-1280-60-4000 hevc 2000 2 & clip l-1080-1920-30-5000 hevc 3000 2 & wait
    declare -f clip coded | md5sum > $W/assets/made
  fi
  ls $W/assets/*.mp4 | wc -l | grep -qx 12 || { echo "clips are missing"; exit 1; }
  bash tests/apk.sh $W $A > $O/apk.log 2>&1 && [ -f $A ] || { cat $O/apk.log; exit 1; }
fi
IFS=x read -r w h <<< "${Z:=540x960}"; up="swipe $((w / 2)) $((h * 3 / 4)) $((w / 2)) $((h / 4)) 160"; bad=0; all=(cards page surface simple still calm scroll load fast leave)
one() {
  local n=$1 how=exo view=1 load=0 s="wait 2000; jank on; " i D k=$CLIPS; D=$(mktemp -d)
  case $n in
    cards) view=0; for i in {1..14}; do s+="$up; wait 1200; $up; $up; wait 2200; "; done;;
    page|surface|simple) [ $n = page ] || how=$n; for i in {1..16}; do s+="$up; wait 3300; "; done;;
    still|calm) [ $n = still ] || how=simple; k=${CLIPS:-c}; s+="wait 30000; ";;
    fast) for ((i = 1; i <= ${PAGES:-300} / 4; i++)); do s+="$up; wait 90; $up; wait 250; $up; wait 20; $up; wait 400; "; [ $((i % 25)) = 0 ] && s+="mem $((i * 4)); "; done;;
    scroll|load) view=0; [ $n = scroll ] || load=80; for i in {1..60}; do s+="swipe $((w / 2)) $((h * 3 / 4)) $((w / 2)) $((h / 3)) 250; wait 60; "; done;;
    leave) for i in 1 2 3 4; do s+="$up; wait 1500; key 82; wait 700; key 4; wait 1500; "; done; s+="mem back; "; for i in 1 2 3; do s+="key 3; wait 1200; tap $((w * 333 / 540)) $((w * 519 / 540)); wait 2500; $up; wait 300; "; done;;
    *) echo "$n: no such kind"; return 1;;
  esac
  timeout ${T:-150} $BIN $A --sys $SYS --data $D --no-adb --log 4 --size $Z --dpi ${DPI:-240} $ARGS --open "/data/app/base.apk intent:#Intent;action=android.intent.action.MAIN;component=id.tinydroid.video/.Video;S.scene=$view;S.way=$how;S.clip=$k;S.load=$load;end" \
    --script "${s}jank off $n; shot $O/$n.png; mem end; rate 3000; $MORE key 3; wait 1500" > $O/$n.log 2>&1 < /dev/null & local t=$! p m most=; sleep .3; p=$(pgrep -P $t)
  # not VmHWM: whoever cleans up sets that back
  most=0; while m=$(grep -s VmRSS /proc/$p/status | tr -dc 0-9) && [ -n "$m" ]; do [ $m -gt $most ] && most=$m; sleep .1; done; wait $t || bad=1
  echo "$n: memory at most $((most / 1024)) MB; $(grep -a " jank $n:" $O/$n.log | sed "s/.* jank $n: //" | cut -c1-240)"
  grep -aE " mem [a-z0-9]+:" $O/$n.log | sed -E 's/.* (mem [a-z0-9]+): rss ([0-9]+) .*java heap ([0-9]+).* ([0-9]+) threads, ([0-9]+) pictures of video.*/  \1: \2 KiB, java \3, \4 threads, \5 decoded pictures/'
  grep -a " Video: stopped" $O/$n.log | tail -1 | sed 's/.* Video: stopped/  the app/'; grep -a " rate:" $O/$n.log | sed 's/.* rate:/  at the end:/' | cut -c1-200
  grep -aE "Video: [a-l]-.*: [0-9]+ clips" $O/$n.log | tail -8 | sed -E 's/.* Video: /    /' | cut -c1-400 > $O/$n.each; [ -z "$V" ] || cat $O/$n.each
  ! grep -aE "FATAL|panicked|WRONG" $O/$n.log | cut -c1-300 | head -4 | grep . || bad=1; rm -rf $D
}
for n in "${@:-${all[@]}}"; do one $n || bad=1; done; exit $bad
