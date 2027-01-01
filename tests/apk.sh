#!/bin/bash
# apk.sh <project dir> <out.apk> [class path]: build a small app with the official tools. It is one under development (android:debuggable), so tests may use its
# screen; RELEASE=1: one as people get it
set -e
B=${BT:-${TOOLS:-$HOME/tinydroid-tools}/android-15}; P=${PF:-${TOOLS:-$HOME/tinydroid-tools}/android-11/android.jar}; D=$(cd "$1" && pwd); O=$(python3 -c 'import os,sys; print(os.path.abspath(sys.argv[1]))' "$2"); T=$(mktemp -d)
unset JAVA_TOOL_OPTIONS _JAVA_OPTIONS
R=; [ -d $D/res ] && $B/aapt2 compile --dir $D/res -o $T/res.zip && R=$T/res.zip
$B/aapt2 link $([ -n "$RELEASE" ] || echo --debug-mode) $([ -d $D/assets ] && echo -A $D/assets) -o $T/a.apk -I $P --manifest $D/AndroidManifest.xml --java $T/gen --auto-add-overlay -0 flac -0 opus $R
mkdir -p $T/c $T/d
javac -nowarn -encoding UTF-8 --release 8 -cp $P${3:+:$3} -d $T/c $(find $D/src $([ -d $T/gen ] && echo $T/gen) -name "*.java") > $T/javac 2>&1 || { grep -v "^Note\|^warning\|warnings$" $T/javac; rm -rf $T; exit 1; }
grep -v "^Note\|^warning\|warnings$" $T/javac || true
(cd $T/c && jar cf0 $T/c.jar .)
java -cp $B/lib/d8.jar com.android.tools.r8.D8 --release --min-api $(sed -n 's/.*minSdkVersion="\([0-9]*\)".*/\1/p' $D/AndroidManifest.xml | head -1) --lib $P ${3:+--classpath $3} --output $T/d $T/c.jar
# what needs instructions that d8 has no way around for older versions of Android
if [ -d $D/src28 ]; then
    mkdir -p $T/c28 $T/d28
    javac -nowarn -encoding UTF-8 --release 11 -cp $T/c:$P -d $T/c28 $(find $D/src28 -name "*.java") > $T/javac 2>&1 || { grep -v "^Note\|^warning\|warnings$" $T/javac; rm -rf $T; exit 1; }
    java -cp $B/lib/d8.jar com.android.tools.r8.D8 --release --min-api 28 --lib $P --classpath $T/c --output $T/d28 $(find $T/c28 -name "*.class")
    mv $T/d28/classes.dex $T/d/classes$(($(ls $T/d | wc -l) + 1)).dex
fi
(cd $T/d && zip -q $T/a.apk classes*.dex)
# native code, against the libc of the image
L=${SYS:-$(dirname "$0")/../image}/system/lib64
if [ -d $D/jni ] && which clang ld.lld > /dev/null && [ -f $L/libc.so ]; then
    mkdir -p $T/n/lib/arm64-v8a
    # There is no compiler runtime under -nostdlib to provide outlined atomic operations.
    for c in $D/jni/*.c; do n=$(sed -n "1s/^\/\/ needs: //p" $c); x=; case "$n" in *\ program) n=${n% program} x="-pie -Wl,-e,_start,--dynamic-linker=/system/bin/linker64";; esac; clang --target=aarch64-linux-android30 -mno-outline-atomics -O2 -fPIC ${x:--shared} -nostdlib -fuse-ld=lld ${n:+-Wl,--unresolved-symbols=ignore-all} -Wl,-soname,lib$(basename $c .c).so -o $T/n/lib/arm64-v8a/lib$(basename $c .c).so $c $L/${n:-libc.so}; done
    (cd $T/n && zip -q0 $T/a.apk lib/arm64-v8a/*.so)
fi
# and what is built already
[ ! -d $D/lib ] || (cd $D && zip -q0 $T/a.apk lib/*/*.so)
# The Android linker maps uncompressed libraries directly from page-aligned ZIP entries.
align=()
if grep -q 'android:extractNativeLibs="false"' "$D/AndroidManifest.xml"; then align=(-p); fi
$B/zipalign -f "${align[@]}" 4 $T/a.apk $T/b.apk
K=${KEY:-${TOOLS:-$HOME/tinydroid-tools}/debug.keystore}; mkdir -p $(dirname $K); [ -f $K ] || keytool -genkeypair -keystore $K -storepass android -keypass android -alias k -keyalg RSA -keysize 2048 -validity 10000 -dname "CN=Tinydroid Test" >/dev/null 2>&1
java -jar $B/lib/apksigner.jar sign --ks $K --ks-pass pass:android --out $O $T/b.apk
rm -rf $T; ls -la $O
