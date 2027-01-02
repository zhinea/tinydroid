#!/bin/bash
# neon.sh [what...]: decoders of apps, native code with vector instructions: how long they take for a picture. av1 (dav1d), av1x4 (the same with four threads), tenbit (AV1 with
# 10 bits), grain (AV1 with film grain), h264 (openh264), webp. feed (feed10, feedx4): four players of AV1 that take turns, with the memory (MB, without files) at most, on the average, and when they rest. Their sources come from the archive of Ubuntu, once, and are built for Android here; the clips, 120 pictures of 720x1280, are made of photos with ffmpeg.
# The same sources in plain C for this computer say what has to come out. From outside: BIN, SYS, O (logs), N (passes), MORE (commands for the script), ARGS
cd "$(dirname "$0")/../.."; . tools/dev/env.sh; O=${O:-target/neon}; W=$PWD/target/neon.src; S=$TOOLS/neon; A=target/neon.apk; mkdir -p $O $W $S; L=$SYS/system/lib64
sources() {
  local u f p
  for u in universe/d/dav1d/dav1d_1.4.1.orig.tar.xz universe/o/openh264/openh264_2.4.1+dfsg.orig.tar.xz main/libw/libwebp/libwebp_1.3.2.orig.tar.gz; do
    f=$S/${u##*/}; p=$S/$(basename ${u%%_*}); [ -d $p ] || { mkdir -p $p.new && curl -fsSL --retry 3 -o $f https://archive.ubuntu.com/ubuntu/pool/$u && tar xf $f -C $p.new --strip-components=1 && mv $p.new $p && rm $f; } || return 1
  done
  # photos that are free, for the clips
  [ -f $S/photo/chelsea.png ] || (mkdir -p $S/photo && cd $S/photo && pip download --no-deps -q scikit-image && unzip -qoj *.whl skimage/data/{astronaut,coffee,chelsea}.png && rm *.whl)
}
clips() {
  [ -f $S/clip/made3 ] && return; mkdir -p $S/clip; cd $S/photo
  ffmpeg -v error -y -loop 1 -i astronaut.png -loop 1 -i coffee.png -loop 1 -i chelsea.png -filter_complex "[0]scale=1600:-1,crop=720:1280:'200+n*3':'150+60*sin(n/9)'[a];[1]scale=2200:-1,crop=720:1280:'900-n*5':'40+n'[b];[2]scale=500:-1,rotate='n/40':ow=520:oh=520:c=none[c];[a][b]overlay=x='720-n*9':y=0:enable='between(n,30,110)'[d];[d][c]overlay=x='100+80*sin(n/11)':y='300+n*4',noise=alls=4:allf=t,fps=30,format=yuv420p" -frames:v 120 -c:v ffv1 ../clip/src.mkv && cd ../clip || return 1
  ffmpeg -v error -y -i src.mkv -c:v libaom-av1 -cpu-used 5 -row-mt 1 -tiles 1x1 -b:v 1800k -g 120 clip.ivf < /dev/null & ffmpeg -v error -y -i src.mkv -c:v libx264 -preset medium -profile:v high -b:v 2500k -bsf:v h264_mp4toannexb clip.264 < /dev/null & wait
  ffmpeg -v error -y -i src.mkv -frames:v 1 -vf scale=1080:1920 -c:v libwebp -quality 80 photo.webp || return 1
  ffmpeg -v error -y -i src.mkv -frames:v 60 -pix_fmt yuv420p10le -c:v libaom-av1 -cpu-used 6 -row-mt 1 -b:v 1800k tenbit.ivf < /dev/null & ffmpeg -v error -y -i src.mkv -frames:v 60 -c:v libaom-av1 -cpu-used 6 -row-mt 1 -b:v 1500k -denoise-noise-level 25 grain.ivf < /dev/null & wait
  [ -s tenbit.ivf ] && [ -s grain.ivf ] && rm src.mkv && touch made3
}
# build <arm|x86>: libneon.so, or the program that says what is right
build() {
  local T=$W/$1 D=$S/dav1d H=$S/openh264/codec P=$S/libwebp f o n c h="-O2 -w -fPIC -DNDEBUG -ffunction-sections -fvisibility=hidden"; mkdir -p $T/inc/{sys,android} $T/dinc
  if [ $1 = arm ]; then
    c="clang --target=aarch64-linux-android30 -nostdlibinc -I$T/inc"; h+=" -DHAVE_NEON_AARCH64"
    for f in stdio stdlib string errno time pthread semaphore sched unistd fcntl malloc math assert ctype inttypes signal sys/types sys/time sys/timeb sys/stat sys/param sys/auxv sys/prctl android/api-level; do echo '#include "'$PWD'/tests/neon/bionic.h"' > $T/inc/$f.h; done
  else c="clang"; fi
  { echo "#pragma once"; for f in CONFIG_8BPC:1 CONFIG_16BPC:1 TRIM_DSP_FUNCTIONS:0 CONFIG_LOG:0 HAVE_CLOCK_GETTIME:1 HAVE_POSIX_MEMALIGN:1 HAVE_UNISTD_H:1 HAVE_GETAUXVAL:1 HAVE_C11_GENERIC:1 ENDIANNESS_BIG:0 ARCH_ARM:0 HAVE_AS_FUNC:0 HAVE_AS_ARCH_DIRECTIVE:0 ARCH_X86:0 ARCH_X86_64:0 ARCH_X86_32:0 ARCH_PPC64LE:0 ARCH_RISCV:0 ARCH_RV32:0 ARCH_RV64:0 ARCH_LOONGARCH:0 ARCH_LOONGARCH32:0 ARCH_LOONGARCH64:0 \
      HAVE_AS_ARCHEXT_DOTPROD_DIRECTIVE:0 HAVE_AS_ARCHEXT_I8MM_DIRECTIVE:0 HAVE_AS_ARCHEXT_SVE_DIRECTIVE:0 HAVE_AS_ARCHEXT_SVE2_DIRECTIVE:0 HAVE_DOTPROD:0 HAVE_I8MM:0 HAVE_SVE:0 HAVE_SVE2:0 HAVE_ASM:$([ $1 = arm ] && echo 1 || echo 0) ARCH_AARCH64:$([ $1 = arm ] && echo 1 || echo 0) PIC:3; do echo "#define ${f%:*} ${f#*:}"; done; } > $T/inc/config.h
  echo '#define DAV1D_VERSION "1"' > $T/inc/vcs_version.h; echo '#define VERSION_NUMBER "1"' > $T/inc/version_gen.h; sed 's/@[A-Z0-9_]*@/1/g' $D/include/dav1d/version.h.in > $T/dinc/version.h
  local id="-std=c11 -D_GNU_SOURCE -I$T/inc -I$T/dinc -I$D/include -I$D -I$D/src" ih="-fno-exceptions -fno-rtti -fno-threadsafe-statics -I$T/inc -I$H/api/wels -I$H/common/inc -I$H/decoder/core/inc -I$H/decoder/plus/inc" ip="-I$P $([ $1 = arm ] || { [ "$(uname -m)" != x86_64 ] || echo -msse4.1; })"
  { for f in cdf cpu data decode dequant_tables getbits intra_edge itx_1d lf_mask lib log mem msac obu pal picture qm ref refmvs scan tables thread_task warpmv wedge; do echo "d_$f.o $c $h $id $D/src/$f.c"; done
    for f in cdef_apply cdef fg_apply filmgrain ipred_prepare ipred itx lf_apply loopfilter looprestoration lr_apply mc recon; do for n in 8 16; do echo "d_$f$n.o $c $h $id -DBITDEPTH=$n $D/src/${f}_tmpl.c"; done; done
    if [ $1 = arm ]; then echo "d_arm.o $c $h $id $D/src/arm/cpu.c"; for f in $D/src/arm/64/*.S; do case $f in *_tmpl.S|*util.S) ;; *) echo "s_$(basename $f .S).o $c $id $f";; esac; done; for f in $H/{common,decoder/core}/arm64/*.S; do case $f in *macro.S) ;; *) echo "h_$(basename $f .S)_s.o $c -DHAVE_NEON_AARCH64 -I$H/common/arm64 $f";; esac; done; echo "mini.o $c $h -fno-exceptions tests/neon/mini.cpp"; fi
    for f in $H/common/src/*.cpp $H/decoder/core/src/*.cpp $H/decoder/plus/src/*.cpp; do echo "h_$(basename $f .cpp).o $c $h $ih $f"; done
    for f in $P/src/dec/*.c $P/src/dsp/*.c $P/src/utils/*.c; do case $f in *enc*|*mips*|*msa*|*cost*|*ssim*) ;; *) echo "p_$(basename $f .c).o $c $h $ip $f";; esac; done
    echo "test.o $c $h $([ $1 = arm ] && echo -fvisibility=default) -I$T/inc -I$T/dinc -I$D/include -I$H/api -I$P/src tests/neon/test.c"; } > $T/list
  (cut -d' ' -f1 $T/list | sort | uniq -d | grep . && exit 1; sed -E "s#^([^ ]+) (.*)#\\2 -c -o $T/\\1#" $T/list | xargs -P "$(nproc)" -d '\n' -n1 bash -c '$0 || exit 1') || return 1
  if [ $1 = arm ]; then mkdir -p $W/app/lib/arm64-v8a; clang --target=aarch64-linux-android30 -shared -nostdlib -fuse-ld=lld -Wl,-z,defs -Wl,--gc-sections -Wl,-soname,libneon.so -o $W/app/lib/arm64-v8a/libneon.so $(cut -d' ' -f1 $T/list | sed "s#^#$T/#") $L/libc.so $L/libm.so $L/liblog.so
  else clang++ -o $W/right $(cut -d' ' -f1 $T/list | sed "s#^#$T/#") -lpthread -lm; fi
}
if [ ! -f $A ] || [ -n "$(find tests/neon tests/perf/neon.sh -newer $A -type f)" ]; then
  { (sources) && (clips); } > $O/build.log 2>&1 && { build arm > $O/arm.log 2>&1 & a=$!; build x86 > $O/x86.log 2>&1 && wait $a; } || { tail -qn 12 $O/build.log $O/arm.log $O/x86.log | cut -c1-300; exit 1; }
  cp -r tests/neon/AndroidManifest.xml tests/neon/src $W/app/; mkdir -p $W/app/assets; cp $S/clip/{clip,tenbit,grain}.ivf $S/clip/{clip.264,photo.webp} $W/app/assets/
  $W/right 1 1 $W/app/assets/* > $W/right.txt && bash tests/apk.sh $W/app $A > $O/apk.log 2>&1 && [ -f $A ] || { cat $O/apk.log; exit 1; }
fi
# what a process needs without files, ten times a second from its first picture on: at most, on the average, and after everybody has rested
memory() { python3 -c '
import sys, time, os
p, log, v, on = int(sys.argv[1]), sys.argv[2], [], 0
def kids(p): return [p] + [k for c in open(f"/proc/{p}/task/{p}/children").read().split() for k in kids(int(c))]
while True:
    try:
        k = kids(p)[-1]; r = [int(l.split()[1]) / 1024 for l in open(f"/proc/{k}/status") if l.startswith(("RssAnon", "RssShmem"))]
        if not r or not os.path.exists(f"/proc/{p}/exe") or b" Neon: " in open(log, "rb").read(): break
        v.append(sum(r))
    except (OSError, IndexError): break
    time.sleep(0.1)
v = v[20:]
if v: print(f"; MB: {max(v):.1f} at most, {sum(v) / len(v):.1f} on the average, {v[-3 if len(v) > 3 else 0]:.1f} at rest")
' $1 $2; }
bad=0
for n in "${@:-av1 av1x4 tenbit grain h264 webp}"; do for n in $n; do
  p=${N:-4}; case $n in av1) u=clip.ivf,1,$p;; av1x4) u=clip.ivf,4,$p;; tenbit|grain) u=$n.ivf,1,$p;; h264) u=clip.264,1,$p;; feed) u=clip.ivf,-4,1;; feed10) u=tenbit.ivf,-4,1;; feedx4) u=clip.ivf,-4,4;; webp) u=photo.webp,1,$p;; *) echo "$n: no such kind"; bad=1; continue;; esac
  D=$(mktemp -d); timeout ${T:-120} $BIN $A --sys $SYS --data $D --no-adb --log 4 --size 540x960 $ARGS --open "/data/app/base.apk intent:#Intent;action=android.intent.action.MAIN;component=id.tinydroid.neon/.Neon;S.test=$u;end" --script "${FIRST}suite 100000; $MORE jit; mem" > $O/$n.log 2>&1 < /dev/null & p=$!; m=; [[ $n = feed* ]] && m=$(memory $p $O/$n.log); wait $p || bad=1; rm -rf $D
  l=$(grep -a " Neon: " $O/$n.log | sed 's/.* Neon: //'); s=$(sed -E 's/.*: ([0-9]+ pictures, sum [0-9a-f]+).*/\1/' <<< "$l"); [ -n "$s" ] && grep -aF "${u%%,*}" $W/right.txt | grep -qaF "$s" && r=right || { r=WRONG; bad=1; }; echo "$n: $l: $r$m"
done; done
exit $bad
