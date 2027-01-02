#!/usr/bin/env python3
"""angle.py <arm64|x86_64> <out dir>: ANGLE for the Mac, OpenGL ES on top of Metal, built from its source with the compiler of Xcode and nothing else.

Nobody else's program takes part: no depot_tools, no gn, no libraries that are ready. The source comes from the project itself and is named by its
commit, which is a checksum of every file in it: git refuses anything else. Of the many parts of ANGLE only the one for Metal is built, without
Vulkan, desktop OpenGL, OpenCL and the recorder. To take a newer version: put its commit here (that of the stable Chrome is well tested) and run it."""
import concurrent.futures, os, re, shutil, subprocess, sys
from pathlib import Path

SITE = 'https://chromium.googlesource.com/'
ANGLE = 'angle/angle', 'a7c669049dfa4981aa817c3132148d7e765645e2'  # of Chrome 159.0.8154.113
# two files of it, which call the zlib that every Mac has
ZLIB = 'chromium/src/third_party/zlib', '9f9f52c60a14e8e772fb561029ae0a121fef7609'
OLDEST = '11.0'

arch, out = sys.argv[1], Path(sys.argv[2]).resolve()
assert arch in ('arm64', 'x86_64')
work = Path(__file__).resolve().parent.parent / 'target' / 'angle'
gen, obj = work / 'gen', work / arch

def run(*a, **k): return subprocess.run([str(x) for x in a], check=True, **k)
def text(*a): return run(*a, stdout=subprocess.PIPE, text=True).stdout.strip()

def fetch(name, commit, to):
    if not (to / '.git').exists(): run('git', 'init', '-q', to); run('git', '-C', to, 'remote', 'add', 'origin', SITE + name)
    if subprocess.run(['git', '-C', str(to), 'cat-file', '-e', commit + '^{commit}'], stderr=subprocess.DEVNULL).returncode:
        run('git', '-C', to, 'fetch', '-q', '--depth', '1', 'origin', commit)
    run('git', '-C', to, '-c', 'advice.detachedHead=false', 'checkout', '-q', '-f', commit); run('git', '-C', to, 'clean', '-q', '-f', '-d', '-x')
    assert text('git', '-C', to, 'rev-parse', 'HEAD') == commit

src, zlib = work / 'src', work / 'zlib'
fetch(*ANGLE, src); fetch(*ZLIB, zlib)

def lists(name):
    """What stands at the left edge of a .gni: the lists without a condition. Those for a Mac are named below"""
    l = {}
    for m in re.finditer(r'^(\w+)\s*\+?=(.*?)(?=^[^\s\]])', re.sub(r'#.*', '', (src / name).read_text()) + '\nend', re.M | re.S):
        l.setdefault(m[1], []).extend(re.findall(r'"([^"]+\.(?:c|cc|cpp|mm))"', m[2]))
    return l
gles, comp, metal = lists('src/libGLESv2.gni'), lists('src/compiler.gni'), lists('src/libANGLE/renderer/metal/metal_backend.gni')
M = 'src/libANGLE/renderer/metal/'

common = gles['libangle_common_sources'] + gles['libangle_common_shader_state_sources'] + gles['xxhash_sources'] + ['src/common/' + n for n in
    ('backtrace_utils_noop.cpp', 'apple_platform_utils.mm', 'system_utils_apple.cpp', 'system_utils_posix.cpp', 'system_utils_mac.cpp', 'gl/cgl/FunctionsCGL.cpp', 'angle_version_info.cpp')]
inner = (gles['libangle_image_util_sources'] + ['src/image_util/AstcDecompressorNoOp.cpp'] + gles['libangle_gpu_info_util_sources'] + gles['libangle_gpu_info_util_mac_sources']
    + comp['angle_preprocessor_sources'] + comp['angle_translator_sources'] + comp['angle_translator_essl_symbol_table_sources'] + comp['angle_translator_lib_msl_sources']
    + gles['libangle_sources'] + gles['libangle_mac_sources'] + ['src/libANGLE/capture/FrameCapture_mock.cpp', 'src/libANGLE/capture/serialize_mock.cpp']
    + [M + n for n in metal['metal_backend_sources']])
outer = gles['libglesv2_entry_point_sources'] + gles['libglesv2_sources']
egl = gles['libegl_sources'] + ['src/libEGL/egl_loader_autogen.cpp']

shutil.rmtree(gen, ignore_errors=True); shutil.rmtree(obj, ignore_errors=True); gen.mkdir(parents=True); obj.mkdir(parents=True); out.mkdir(parents=True, exist_ok=True)
c = ANGLE[1]; day = text('git', '-C', src, 'show', '-s', '--format=%ci', 'HEAD')
(gen / 'angle_commit.h').write_text(f'#define ANGLE_COMMIT_HASH "{c[:12]}"\n#define ANGLE_COMMIT_HASH_SIZE 12\n#define ANGLE_COMMIT_DATE "{day}"\n#define ANGLE_COMMIT_POSITION 0\n')
# shaders that were kept by another version are not taken
(gen / 'ANGLEShaderProgramVersion.h').write_text(f'#define ANGLE_PROGRAM_VERSION "{c[:32]}"\n#define ANGLE_PROGRAM_VERSION_HASH_SIZE 16\n')
# the shaders of ANGLE itself, translated now and not at each start. Only Xcode has the compiler for them: with its command line tools alone ANGLE translates them when it starts
ready = subprocess.run(['xcrun', 'metal', '--version'], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL).returncode == 0
if ready:
    air, lib = gen / 'own.air', gen / 'own.metallib'
    run('xcrun', 'metal', '-c', src / M / 'shaders/mtl_internal_shaders_autogen.metal', '-o', air, '--std=macos-metal2.1', '-mmacosx-version-min=10.14'); run('xcrun', 'metallib', air, '-o', lib)
    (gen / 'mtl_internal_shaders_metallib.h').write_text('static constexpr uint8_t gDefaultMetallib[] = {' + ','.join(map(str, lib.read_bytes())) + '};\n')
else: print('there is no compiler for Metal here (Xcode has it): ANGLE translates its shaders when it starts', flush=True)

seen = '__attribute__((visibility("default")))'
flags = ['-arch', arch, f'-mmacosx-version-min={OLDEST}', '-O2', '-DNDEBUG', '-w', '-fvisibility=hidden', '-fno-strict-aliasing', f'-ffile-prefix-map={work}=angle',
    *('-I' + str(p) for p in (src / 'include', src / 'src', src / 'src/common/base', src / 'src/common/third_party/xxhash/src', gen, zlib / 'google')),
    '-DUSE_SYSTEM_ZLIB', '-DANGLE_OUTSIDE_WEBKIT', '-DANGLE_ENABLE_SHARE_CONTEXT_LOCK=1', '-DANGLE_ENABLE_CONTEXT_MUTEX=1', '-DEGL_NO_X11', '-DANGLE_CAPTURE_ENABLED=0', '-DANGLE_PLATFORM_EXPORT=',
    '-DANGLE_ENABLE_METAL', *(['-DANGLE_METAL_HAS_PREBUILT_INTERNAL_SHADERS=1'] if ready else [])]
plain = ['-DGL_GLES_PROTOTYPES=0', '-DEGL_EGL_PROTOTYPES=0', '-DLIBANGLE_IMPLEMENTATION']
named = ['-DGL_GLES_PROTOTYPES=1', '-DEGL_EGL_PROTOTYPES=1', '-DGL_GLEXT_PROTOTYPES', '-DEGL_EGLEXT_PROTOTYPES']
parts = {
    'common': (common, plain), 'inner': (inner, plain), 'zlib': ([zlib / 'google/compression_utils_portable.cc'], plain),
    'outer': (outer, named + ['-DLIBGLESV2_IMPLEMENTATION', f'-DGL_APICALL={seen}', f'-DGL_API={seen}']),
    'egl': (egl, named + ['-DLIBEGL_IMPLEMENTATION', f'-DEGLAPI={seen}', '-DANGLE_USE_EGL_LOADER', '-DANGLE_DISPATCH_LIBRARY="libGLESv2"']),
}
def build(part, f, more):
    o = obj / f'{part}-{re.sub(r"[^A-Za-z0-9]+", "-", str(f) if isinstance(f, str) else f.name)}.o'
    lang = [] if str(f).endswith('.c') else ['-std=c++20', '-fno-exceptions', '-fno-rtti', '-fvisibility-inlines-hidden'] + (['-fno-objc-arc'] if str(f).endswith('.mm') else [])
    r = subprocess.run(['xcrun', 'clang', *flags, *more, *lang, '-c', str(src / f), '-o', str(o)], stderr=subprocess.PIPE, text=True)
    return part, o, f, r.returncode, r.stderr
objects, bad = {p: [] for p in parts}, 0
with concurrent.futures.ThreadPoolExecutor(os.cpu_count()) as pool:
    for w in concurrent.futures.as_completed([pool.submit(build, p, f, m) for p, (l, m) in parts.items() for f in dict.fromkeys(l)]):
        p, o, f, code, err = w.result(); objects[p].append(o)
        if code: bad += 1; print(f'--- {f}\n' + '\n'.join(err.splitlines()[:12]), flush=True)
if bad: sys.exit(f'{bad} files do not compile')

def link(name, ps, *more):
    # always in the same order, so that whoever builds it again gets the same bytes
    run('xcrun', 'clang++', '-dynamiclib', '-arch', arch, f'-mmacosx-version-min={OLDEST}', '-o', out / name, *(o for p in ps for o in sorted(objects[p])), f'-Wl,-install_name,@rpath/{name}', '-Wl,-dead_strip', '-Wl,-x', *more)
fw = [x for n in ('IOSurface', 'QuartzCore', 'Cocoa', 'CoreFoundation', 'CoreGraphics', 'IOKit') for x in ('-framework', n)]
link('libGLESv2.dylib', ('common', 'inner', 'zlib', 'outer'), *fw, '-weak_framework', 'Metal', '-lz')
link('libEGL.dylib', ('common', 'egl'), '-framework', 'Foundation', '-weak_framework', 'Metal')
(out / 'LICENSE.ANGLE').write_text('\n\n'.join(t + '\n\n' + (src / f).read_text() for t, f in (('ANGLE, and two files of Chromium under the same licence:', 'LICENSE'), ('xxHash, which is part of it:', 'src/common/third_party/xxhash/src/LICENSE'))))
for n in ('libEGL.dylib', 'libGLESv2.dylib'): print(text('shasum', '-a', '256', out / n), (out / n).stat().st_size)
