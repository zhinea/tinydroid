package id.tinydroid.suite;

import android.graphics.Bitmap;
import android.opengl.*;
import android.os.ParcelFileDescriptor;
import java.io.*;
import java.nio.*;
import java.util.*;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.locks.LockSupport;
import static android.opengl.GLES30.*;
import static id.tinydroid.suite.Suite.eq;

/** What apps do wrong: they get an exception for it, or an error, and the device goes on. */
final class Robust {
    /** Begins a task in its constructor and only then sets what that needs. On a phone the task begins a moment later, on another processor, so many an app does this and nobody has noticed. */
    private static final class Early {
        private Object needed;
        Early(java.util.concurrent.Executor e, Runnable without, java.util.concurrent.CountDownLatch done) { e.execute(() -> { if (needed == null) without.run(); done.countDown(); }); needed = new Object(); }
    }
    static native long form(android.graphics.Bitmap b);
    static native int sound();
    static native int probe();
    static native int lock(Bitmap b, long[] at);
    static native void content(long at, int n);
    static native int release(Bitmap b);
    static native int twice(Object a, Object b);
    static native int large();
    static native int keep(int how);
    static native void drop(int how);
    static native long mask(int clean);
    static native int pipe();
    static native int spare();
    static native int cage();
    static native int visit();
    static native int leave();
    static native int table(int how);
    static native void cycle(Throwable t);
    static native void crash();
    static native int nothing(String s);
    static native int wild(Object o, int how);
    static volatile Object held;
    static Thread guest;
    static void record() { guest = Thread.currentThread(); }
    /** Of the thread that was here last: 1 if it lives, 2 if it is this one */
    static int over() { return (guest.isAlive() ? 1 : 0) | (guest == Thread.currentThread() ? 2 : 0); }

    /** Many apps keep nothing but the descriptor: the finalizer of who opened the file closes it. */
    static FileDescriptor borrow(File f) throws IOException { return ParcelFileDescriptor.open(f, ParcelFileDescriptor.MODE_READ_ONLY).getFileDescriptor(); }

    interface T { void run() throws Throwable; }
    static <E extends Throwable> E fails(Class<E> c, T t) { try { t.run(); } catch (Throwable e) { if (c.isInstance(e)) return c.cast(e); throw new AssertionError("another one", e); } throw new AssertionError("no " + c.getSimpleName()); }
    static final class Node { Node next; long a, b, c, d; }
    /** Loaded by a loader whose parent does not know them */
    public static class Child { public static String attempt() { return new Grandchild().name(); } }
    static class Grandchild { String name() { return "grandchild"; } }
    static class Slanted { }
    static class Parent extends ClassLoader {
        final List<String> asked = new ArrayList<>();
        Parent(ClassLoader p) { super(p); }
        @Override protected Class<?> loadClass(String n, boolean r) throws ClassNotFoundException { if (n.startsWith("id.tinydroid.suite.Robust$")) { asked.add(n); throw new ClassNotFoundException(n); } return super.loadClass(n, r); }
    }
    static class Superior { }
    public static class Subordinate extends Superior { }
    public static class Content { }
    interface Note { Content content(); }
    /** Loaded together with `Note` by a loader that has `Content` from its parent */
    public static class Clerk { public static Object ask(java.lang.reflect.InvocationHandler h) { return ((Note) java.lang.reflect.Proxy.newProxyInstance(Clerk.class.getClassLoader(), new Class<?>[] { Note.class }, h)).content(); } }
    static String sh(String c) throws Exception { Process p = new ProcessBuilder("sh", "-c", c).redirectErrorStream(true).start(); p.getOutputStream().close(); String s = new String(Suite.all(p.getInputStream())); p.waitFor(); return s; }

    static void all(Suite s) {
        s.test("pictures as native code sees them", () -> {
            System.loadLibrary("robust");
            android.graphics.Bitmap a = android.graphics.Bitmap.createBitmap(200, 100, android.graphics.Bitmap.Config.ARGB_8888); a.eraseColor(0xff306090); a.setHasAlpha(false); java.io.ByteArrayOutputStream o = new java.io.ByteArrayOutputStream(); a.compress(android.graphics.Bitmap.CompressFormat.PNG, 100, o); byte[] d = o.toByteArray();
            // whoever has not asked for 565 finds four bytes for each point, whatever is kept meanwhile
            android.graphics.Bitmap b = android.graphics.BitmapFactory.decodeByteArray(d, 0, d.length), c = android.graphics.Bitmap.createBitmap(b, 10, 10, 100, 50), e = b.copy(b.getConfig(), true);
            for (android.graphics.Bitmap x : new android.graphics.Bitmap[] { c, e, b }) { long r = form(x); Suite.eq(r >>> 32, 1L); for (int k = 0; k < 32; k += 8) { int want = 0xff906030 >>> k & 255, got = (int) r >>> k & 255; if (Math.abs(want - got) > 8) throw new AssertionError(Integer.toHexString((int) r)); } Suite.eq(x.getConfig(), android.graphics.Bitmap.Config.ARGB_8888); Suite.eq(x.getByteCount(), x.getWidth() * x.getHeight() * 4); }
            b = android.graphics.BitmapFactory.decodeByteArray(d, 0, d.length); java.nio.ByteBuffer f = java.nio.ByteBuffer.allocateDirect(200 * 100 * 4); b.copyPixelsToBuffer(f); Suite.eq(f.get(3), (byte) 255); Suite.eq(f.get(200 * 100 * 4 - 1), (byte) 255);
            // and whoever has, gets it
            android.graphics.BitmapFactory.Options q = new android.graphics.BitmapFactory.Options(); q.inPreferredConfig = android.graphics.Bitmap.Config.RGB_565; Suite.eq(form(android.graphics.BitmapFactory.decodeByteArray(d, 0, d.length, q)) >>> 32, 4L);
            Suite.eq(form(android.graphics.Bitmap.createBitmap(8, 8, android.graphics.Bitmap.Config.RGB_565)) >>> 32, 4L);
        });
        // what is stored in old arrays, by all ways to do that, survives small collections (heap::LONG: long ones have a card for each few elements)
        s.test("old arrays with new elements", () -> {
            int[] sizes = { 5, 100, 1023, 1024, 1025, 3069, 3070, 3071, 3072, 16382, 16384, 50000 };
            Object[][] all = new Object[sizes.length][];
            for (int i = 0; i < sizes.length; i++) all[i] = new Object[sizes[i]];
            for (int i = 0; i < 40; i++) garbage(200);
            System.gc();
            for (int turn = 1; turn < 25; turn++) {
                for (Object[] a : all) { fill(a, turn); Object[] few = { "copied " + turn, "too " + turn }; System.arraycopy(few, 0, a, a.length - 4, 2); }
                java.util.concurrent.atomic.AtomicReferenceArray<Object> r = new java.util.concurrent.atomic.AtomicReferenceArray<>(all[9]);
                r.set(7, "set " + turn);
                garbage(300);
                for (Object[] a : all) check(s, a, turn);
                s.eq(r.get(7), "set " + turn);
            }
        });
        s.test("the heap is full", () -> {
            fails(OutOfMemoryError.class, () -> held = new long[1 << 27]); fails(OutOfMemoryError.class, () -> held = new long[Integer.MAX_VALUE]);
            fails(OutOfMemoryError.class, () -> ByteBuffer.allocateDirect(Integer.MAX_VALUE - 8)); fails(OutOfMemoryError.class, () -> java.lang.reflect.Array.newInstance(long.class, 1 << 30)); fails(OutOfMemoryError.class, () -> java.lang.reflect.Array.newInstance(Object.class, 1 << 30));
            fails(OutOfMemoryError.class, () -> java.lang.reflect.Array.newInstance(long.class, 1 << 14, 1 << 14)); fails(NegativeArraySizeException.class, () -> held = new int[s.out.size() - 100000]);
            // a cache that takes what it gets, and goes on without; what other tests have left for the finalizers is not to be in its way
            System.runFinalization(); java.lang.ref.SoftReference<byte[]> soft = new java.lang.ref.SoftReference<>(new byte[1 << 20]);
            for (int k = 0; k < 2; k++) {
                List<byte[]> l = new ArrayList<>(); fails(OutOfMemoryError.class, () -> { while (true) l.add(new byte[4 << 20]); }); int n = l.size(); if (n < 32 || n > 160) throw new AssertionError(n + " times 4 MiB");
                // the rest in small pieces
                Node[] all = { null }; int[] made = { 0 }; if (k == 1) { fails(OutOfMemoryError.class, () -> { while (true) { Node x = new Node(); x.next = all[0]; all[0] = x; made[0]++; } }); if (made[0] < 1000) throw new AssertionError(made[0] + " small ones"); }
                all[0] = null; l.clear(); eq(soft.get() == null, true);
            }
            held = new byte[16 << 20]; held = null; StringBuilder b = new StringBuilder("abcdefgh"); fails(OutOfMemoryError.class, () -> { while (true) b.append(b.toString()); });
        });
        s.test("parents that do not know a class", () -> {
            Parent p = new Parent(Robust.class.getClassLoader()); ClassLoader c = new dalvik.system.PathClassLoader(s.getPackageCodePath(), p); Class<?> k = c.loadClass("id.tinydroid.suite.Robust$Child"); eq(k.getClassLoader(), c);
            eq(k.getMethod("attempt").invoke(null), "grandchild"); eq(p.asked.contains("id.tinydroid.suite.Robust$Grandchild"), true); eq(Class.forName("id.tinydroid.suite.Robust$Node", false, c).getClassLoader(), c);
            fails(ClassNotFoundException.class, () -> Class.forName("id.tinydroid.suite.Robust$Missing", false, c)); fails(ClassNotFoundException.class, () -> c.loadClass("id.tinydroid.suite.Robust$Missing"));
            // a loader that gives something else than what it was asked for
            ClassLoader wild = new ClassLoader(Robust.class.getClassLoader()) { @Override public Class<?> loadClass(String n) throws ClassNotFoundException { return n.endsWith("Other") ? String.class : super.loadClass(n); } };
            // names with slashes: Class.forName refuses them, and loaders that look into files take them, whether somebody has loaded the class before or not (package:jni of Flutter does that)
            ClassLoader own = Robust.class.getClassLoader();
            eq(own.loadClass("java/util/zip/CheckedInputStream").getName(), "java.util.zip.CheckedInputStream"); eq(own.loadClass("id/tinydroid/suite/Robust$Slanted").getName(), "id.tinydroid.suite.Robust$Slanted");
            fails(ClassNotFoundException.class, () -> Class.forName("java/util/zip/CheckedInputStream")); fails(ClassNotFoundException.class, () -> own.loadClass("java/util/zip/Nobody")); fails(ClassNotFoundException.class, () -> own.loadClass("id.tinydroid.suite.Nobody"));
            // one with a loader of the app above it does not know by itself what that one would say
            fails(ClassNotFoundException.class, () -> new dalvik.system.PathClassLoader("", new Parent(null)).loadClass("id/tinydroid/suite/Robust$Slanted"));
            fails(ClassNotFoundException.class, () -> Class.forName("a.Other", false, new dalvik.system.PathClassLoader("", wild)));
        });
        s.test("a loader that did not know a class is asked again", () -> {
            // the first time it does not know the class, and fails with the one above it; then it knows both
            boolean[] ready = { false }; ClassLoader app = Robust.class.getClassLoader();
            ClassLoader p = new ClassLoader(app) { @Override protected Class<?> loadClass(String n, boolean r) throws ClassNotFoundException { if (!ready[0]) { if (n.endsWith("Subordinate")) throw new ClassNotFoundException(n); if (n.endsWith("Superior")) throw new IllegalStateException(n); } return super.loadClass(n, r); } };
            ClassLoader c = new dalvik.system.PathClassLoader(s.getPackageCodePath(), p); boolean fell = false;
            for (int i = 0; i < 2; i++) { ready[0] = i == 1; try { eq(Class.forName("id.tinydroid.suite.Robust$Subordinate", false, c).getClassLoader(), app); } catch (ClassNotFoundException | IllegalStateException e) { if (i == 1) throw e; fell = true; } }
            eq(fell, true);
        });
        s.test("a proxy asks once", () -> {
            // what it returns has a type that the loader of the interface has not been asked for yet
            ClassLoader l = new dalvik.system.PathClassLoader(s.getPackageCodePath(), Robust.class.getClassLoader()) { @Override protected Class<?> loadClass(String n, boolean r) throws ClassNotFoundException { if (n.endsWith("Robust$Note") || n.endsWith("Robust$Clerk")) { Class<?> k = findLoadedClass(n); return k != null ? k : findClass(n); } return super.loadClass(n, r); } };
            Class<?> k = l.loadClass("id.tinydroid.suite.Robust$Clerk"); eq(k.getClassLoader(), l); java.lang.reflect.Method m = k.getMethod("ask", java.lang.reflect.InvocationHandler.class);
            int[] n = { 0 }; Object o = new Content(); eq(m.invoke(null, (java.lang.reflect.InvocationHandler) (x, y, z) -> { n[0]++; return o; }) == o, true); eq(n[0], 1);
            java.lang.reflect.InvocationTargetException e = fails(java.lang.reflect.InvocationTargetException.class, () -> m.invoke(null, (java.lang.reflect.InvocationHandler) (x, y, z) -> "text")); eq(e.getCause().getClass(), ClassCastException.class);
        });
        s.test("code that is no dex", () -> {
            byte[] junk = new byte[4000]; new Random(5).nextBytes(junk); byte[] half = junk.clone(); System.arraycopy("dex\n035\0".getBytes(), 0, half, 0, 8);
            for (byte[] d : new byte[][] { junk, half, new byte[3] }) { ClassLoader l = new dalvik.system.InMemoryDexClassLoader(ByteBuffer.wrap(d), Robust.class.getClassLoader()); fails(ClassNotFoundException.class, () -> l.loadClass("a.B")); eq(l.loadClass("java.lang.String"), String.class); }
        });
        s.test("pipes with a slow reader", () -> {
            ParcelFileDescriptor[] p = ParcelFileDescriptor.createPipe(); int n = 5 << 20; int[] at = { 0 };
            Thread t = new Thread(() -> { byte[] b = new byte[64 << 10]; try (OutputStream o = new ParcelFileDescriptor.AutoCloseOutputStream(p[1])) { for (; at[0] < n; at[0] += b.length) { Arrays.fill(b, (byte) (at[0] >> 16)); o.write(b); } } catch (IOException e) { at[0] = -1; } }); t.start();
            Thread.sleep(150); if (at[0] > 2 << 20) throw new AssertionError(at[0] + " bytes that nobody has read"); eq(t.isAlive(), true);
            int got = 0; byte[] b = new byte[100000]; try (InputStream i = new ParcelFileDescriptor.AutoCloseInputStream(p[0])) { int k; while ((k = i.read(b)) > 0) for (int j = 0; j < k; j++, got++) if (b[j] != (byte) (got >> 16)) throw new AssertionError("wrong at " + got); } t.join(); eq(got, n); eq(at[0], n);
            // whoever waits hears that nobody will read any more
            ParcelFileDescriptor[] q = ParcelFileDescriptor.createPipe(); IOException[] e = { null }; t = new Thread(() -> { try (OutputStream o = new ParcelFileDescriptor.AutoCloseOutputStream(q[1])) { while (true) o.write(b); } catch (IOException x) { e[0] = x; } }); t.start(); Thread.sleep(50); q[0].close(); t.join(2000); eq(e[0] != null, true);
        });
        s.test("commands that write without an end", () -> {
            Process p = new ProcessBuilder("sh", "-c", "yes > /dev/null").start(); Thread.sleep(50); long t = System.nanoTime(); Thread.sleep(10); if (System.nanoTime() - t > 400000000L) throw new AssertionError("the device stood still"); p.destroy(); eq(p.waitFor(5, TimeUnit.SECONDS), true);
            eq(sh("echo a b | xargs -n 0 echo"), "a\nb\n"); eq(sh("printf %99999999999999999999d 1").length() > 1000, true); eq(sh("x=abc; echo ${x:1:9223372036854775807}"), "bc\n"); eq(sh("log -p \u00e9 x; echo $(( (-9223372036854775807 - 1) / -1 ))").isEmpty(), false); eq(sh("x=$((-9223372036854775807 - 1)); echo $((x /= -1)) | wc -l").trim(), "1");
        });
        s.test("OpenGL with wrong numbers", () -> {
            Gl.open(3); int[] i = new int[2]; ByteBuffer b = ByteBuffer.allocateDirect(64 * 48 * 4);
            // textureSize in a program that reads no texture, drawn twice
            int[] t = { Gl.texture(GL_TEXTURE_2D) }; glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA, 32, 8, 0, GL_RGBA, GL_UNSIGNED_BYTE, null);
            Gl.program("#version 300 es\nin vec2 a; uniform sampler2D s; out float w; void main() { w = float(textureSize(s, 0).x) / 64.; gl_Position = vec4(a, 0., 1.); }", "#version 300 es\nprecision mediump float; in float w; out vec4 o; void main() { o = vec4(w, 0., 0., 1.); }");
            Gl.all(); Gl.all(); Gl.near(Gl.pixel(5, 5), 0x800000ff, 1); eq(glGetError(), 0);
            // a layer that is not there
            glGenTextures(2, i, 0); glBindTexture(GL_TEXTURE_2D_ARRAY, i[0]); glTexImage3D(GL_TEXTURE_2D_ARRAY, 0, GL_RGBA8, 16, 16, 2, 0, GL_RGBA, GL_UNSIGNED_BYTE, null); glGenFramebuffers(1, i, 1); glBindFramebuffer(GL_FRAMEBUFFER, i[1]);
            glFramebufferTextureLayer(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, i[0], 0, 1); eq(glCheckFramebufferStatus(GL_FRAMEBUFFER), GL_FRAMEBUFFER_COMPLETE); glCopyTexSubImage3D(GL_TEXTURE_2D_ARRAY, 0, 0, 0, 7, 0, 0, 8, 8); eq(glGetError(), GL_INVALID_VALUE);
            glFramebufferTextureLayer(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, i[0], 0, 9); while (glGetError() != 0) { } glClear(GL_COLOR_BUFFER_BIT); glFinish(); glCopyTexSubImage3D(GL_TEXTURE_2D_ARRAY, 0, 0, 0, 0, 0, 0, 8, 8); eq(glGetError() != 0, true); while (glGetError() != 0) { } glBindFramebuffer(GL_FRAMEBUFFER, 0);
            // buffers that are too small for what goes into them, or comes out of them
            glGenBuffers(1, i, 0); glBindBuffer(GL_PIXEL_PACK_BUFFER, i[0]); glBufferData(GL_PIXEL_PACK_BUFFER, 1000, null, GL_STREAM_READ); glReadPixels(0, 0, 64, 48, GL_RGBA, GL_UNSIGNED_BYTE, 0); eq(glGetError(), GL_INVALID_OPERATION); glReadPixels(0, 0, 10, 25, GL_RGBA, GL_UNSIGNED_BYTE, 0); eq(glGetError(), 0); glBindBuffer(GL_PIXEL_PACK_BUFFER, 0);
            glBindBuffer(GL_PIXEL_UNPACK_BUFFER, i[0]); glTexSubImage3D(GL_TEXTURE_2D_ARRAY, 0, 0, 0, 0, 16, 16, 1, GL_RGBA, GL_UNSIGNED_BYTE, 4); eq(glGetError(), GL_INVALID_OPERATION); glTexImage3D(GL_TEXTURE_2D_ARRAY, 0, GL_RGBA8, 64, 64, 2, 0, GL_RGBA, GL_UNSIGNED_BYTE, 0); eq(glGetError(), GL_INVALID_OPERATION); glBindBuffer(GL_PIXEL_UNPACK_BUFFER, 0); glBindTexture(GL_TEXTURE_2D, t[0]);
            // more than there can be (ANGLE on Metal calls the texture an invalid operation)
            glTexImage3D(GL_TEXTURE_2D_ARRAY, 0, GL_RGBA8, 2048, 2048, 2048, 0, GL_RGBA, GL_UNSIGNED_BYTE, null); int big = glGetError(); if (big != GL_INVALID_OPERATION) eq(big, GL_OUT_OF_MEMORY); glCopyTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA, 0, 0, 1 << 20, 1 << 20, 0); eq(glGetError(), GL_INVALID_VALUE);
            int h = glCreateProgram(); glAttachShader(h, Gl.shader(GL_VERTEX_SHADER, "#version 300 es\nin mat4 a, b, c, d, e; void main() { gl_Position = a[0] + b[0] + c[0] + d[0] + e[0]; }")); glAttachShader(h, Gl.shader(GL_FRAGMENT_SHADER, "#version 300 es\nprecision mediump float; out vec4 o; void main() { o = vec4(1.); }")); glLinkProgram(h); glGetProgramiv(h, GL_LINK_STATUS, i, 0); eq(i[0], 0);
            // coordinates that are no numbers
            Gl.program("#version 300 es\nin vec2 a; out vec2 v; void main() { v = a * .5 + .5; gl_Position = vec4(a, 0., 1.); }", "#version 300 es\nprecision highp float; in vec2 v; uniform sampler2D s; uniform float z; out vec4 o; void main() { o = texture(s, v / z) + texture(s, vec2(v.x, log(z - 1.))) + texture(s, v * 1e30); }");
            for (int w : new int[] { GL_REPEAT, GL_CLAMP_TO_EDGE, GL_MIRRORED_REPEAT }) for (int f : new int[] { GL_NEAREST, GL_LINEAR }) { glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, w); glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, w); glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, f); Gl.all(); glFinish(); Gl.pixel(1, 1); }
            eq(glGetError(), 0);
            // more points than there can be. They come last, because ANGLE on Metal ends the program with whatever is drawn after them
            glDrawArrays(GL_POINTS, 0, 2000000000); eq(glGetError(), GL_OUT_OF_MEMORY); Gl.close();
        });
        s.test("natives of the framework with handles that are none", () -> {
            // what an app does that keeps a handle for itself, or uses a thing that it has closed
            java.lang.reflect.Method size = android.graphics.Paint.class.getDeclaredMethod("nGetTextSize", long.class), empty = android.graphics.Path.class.getDeclaredMethod("nIsEmpty", long.class); size.setAccessible(true); empty.setAccessible(true);
            // often enough that it is translated, too
            android.graphics.Paint p = new android.graphics.Paint(); p.setTextSize(7); float f = 0;
            for (int k = 0; k < 300; k++) for (long h : new long[] { 0, 16, 1L << 46 }) { for (java.lang.reflect.Method m : new java.lang.reflect.Method[] { size, empty }) eq(fails(java.lang.reflect.InvocationTargetException.class, () -> m.invoke(null, h)).getCause() instanceof InternalError, true); f += p.getTextSize(); }
            eq(f, 6300f);
            // a number that no list has: that is a panic and no fault
            java.lang.reflect.Method w = android.os.MessageQueue.class.getDeclaredMethod("nativeWake", long.class); w.setAccessible(true); for (int k = 0; k < 3; k++) eq(fails(java.lang.reflect.InvocationTargetException.class, () -> w.invoke(null, 99999L)).getCause() instanceof InternalError, true);
        });
        if (Robust.class.getClassLoader().getResource("lib/arm64-v8a/librobust.so") == null) return;
        System.loadLibrary("robust");
        s.test("players taken away in the middle of a callback", () -> eq(sound(), 0));
        s.test("bitmaps recycled in the middle of drawing", () -> {
            Bitmap b = Bitmap.createBitmap(200, 200, Bitmap.Config.ARGB_8888); long[] at = { 0 }; eq(lock(b, at), 0); b.recycle(); byte[][] others = new byte[50][]; for (int k = 0; k < 50; k++) others[k] = new byte[1000]; Bitmap c = Bitmap.createBitmap(200, 200, Bitmap.Config.ARGB_8888);
            content(at[0], 160000); eq(c.getPixel(10, 10), 0); eq(release(b), 0); eq(lock(b, at) < 0, true);
            // the same picture gets another shape meanwhile
            eq(lock(c, at), 0); c.reconfigure(100, 100, Bitmap.Config.ARGB_8888); content(at[0], 40000); eq(release(c), 0); eq(lock(c, at), 0); eq(release(c), 0); c.recycle();
        });
        s.test("references given back twice", () -> eq(twice("one", new Object()), 0));
        s.test("absurd sizes in native code", () -> eq(large(), 0));
        s.test("calls that are to write where nobody may", () -> eq(probe(), 0));
        s.test("descriptors used wrongly", () -> eq(pipe(), 0));
        s.test("a descriptor outlives its owner for a while", () -> {
            File f = new File(s.getFilesDir(), "left"); Suite.write(f, "left"); byte[] b = new byte[4]; long t = android.os.SystemClock.elapsedRealtime(); FileDescriptor d = borrow(f), e = borrow(f);
            for (int k = 0; k < 4; k++) { Runtime.getRuntime().gc(); Thread.sleep(30); }
            // (the while is 300 ms at least. For a computer that needed longer to come here it may be over)
            try { for (FileDescriptor x : new FileDescriptor[] { d, e }) { eq(android.system.Os.pread(x, b, 0, 4, 0), 4); eq(new String(b), "left"); } } catch (android.system.ErrnoException x) { if (android.os.SystemClock.elapsedRealtime() - t < 300) throw x; }
            // it is closed all the same some time later, or at once for somebody who asks for that
            for (int k = 0; (d.valid() || e.valid()) && k < 400; k++) Thread.sleep(40);
            eq(d.valid() || e.valid(), false); d = borrow(f); Runtime.getRuntime().gc(); System.runFinalization(); eq(d.valid(), false); f.delete();
        });
        s.test("16 MiB of nothing", () -> eq(spare(), 0));
        s.test("a heap in a place of four gigabytes", () -> eq(cage(), 0));
        s.test("native threads that just end", () -> { eq(visit(), 0); Thread t = guest; LockSupport.unpark(t); t.join(2000); eq(t.isAlive(), false); LockSupport.unpark(t); });
        s.test("native threads that leave Java and come again", () -> { eq(leave(), 0); guest.join(2000); eq(guest.isAlive(), false); });
        s.test("whoever starts something goes on for a moment first", () -> {
            java.util.concurrent.ExecutorService pool = java.util.concurrent.Executors.newSingleThreadExecutor();
            android.os.HandlerThread h = new android.os.HandlerThread("early"); h.start(); android.os.Handler post = new android.os.Handler(h.getLooper());
            java.util.concurrent.Executor[] how = { pool, post::post, r -> new Thread(r).start() };
            int[] early = new int[how.length];
            Thread t = new Thread(() -> { for (int k = 0; k < 150; k++) try {
                int i = k % how.length; java.util.concurrent.CountDownLatch done = new java.util.concurrent.CountDownLatch(1);
                // (so that whoever is to do it waits)
                Thread.sleep(1); new Early(how[i], () -> { early[i]++; }, done); done.await();
            } catch (InterruptedException e) { return; } });
            t.start(); t.join(); pool.shutdown(); h.quit();
            // (the computer may have something else to do in just that moment)
            for (int n : early) eq(n < 4 ? "in time" : n + " of 50 too early", "in time");
        });
        s.test("exceptions that cause each other", () -> { Exception a = new Exception("a"), b = new RuntimeException("b", a); a.initCause(b); cycle(b); });
        s.test("functions of JNI that a library replaces for its own thread", () -> {
            eq(table(0), 0x10006); eq(table(1), 77);
            try { int[] n = new int[1]; Thread t = new Thread(() -> n[0] = table(0)); t.start(); t.join(); eq(n[0], 0x10006); eq(table(3), 77); } finally { table(2); }
            eq(table(0), 0x10006);
            // it falls before it has put the old ones back
            eq(table(1), 77); fails(InternalError.class, () -> keep(0)); eq(table(0), 0x10006);
        });
        s.test("native code that falls", () -> { for (int k = 0; k < 3; k++) fails(InternalError.class, () -> crash()); });
        s.test("code that gives up, and a handler that falls", () -> {
            for (int k = 0; k < 6; k++) { long was = mask(1); int how = k % 3; fails(InternalError.class, () -> drop(how)); eq(mask(1), was); eq(keep(1) & 1, 1); }
        });
        s.test("what it had on its stack is gone for its thread, too", () -> { for (int k = 0; k < 2; k++) { fails(InternalError.class, () -> keep(0)); eq(keep(1), 3); } });
        s.test("handles that are none", () -> { eq(nothing("hello"), 0); for (int k = 0; k < 4; k++) { int how = k; fails(Error.class, () -> wild("x", how)); } });
    }
    static void garbage(int n) { Object[] o = new Object[n]; for (int i = 0; i < n; i++) o[i] = new int[2500]; }
    /** The first, the last and some others get something new */
    static void fill(Object[] a, int turn) { int n = a.length, by = Math.max(1, n / 40); for (int i = turn % by; i < n; i += by) a[i] = "new " + turn + " at " + i; a[0] = "first " + turn; a[n - 1] = "last " + turn; }
    static void check(Suite s, Object[] a, int turn) {
        int n = a.length, by = Math.max(1, n / 40);
        for (int i = turn % by; i < n; i += by) if (i != 0 && i < n - 4) s.eq(n + ": " + a[i], n + ": new " + turn + " at " + i);
        s.eq(a[0], "first " + turn); s.eq(a[n - 1], "last " + turn); s.eq(a[n - 4], "copied " + turn); s.eq(a[n - 3], "too " + turn);
    }
}
