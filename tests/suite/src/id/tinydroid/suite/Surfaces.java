package id.tinydroid.suite;

import android.graphics.*;
import android.hardware.HardwareBuffer;
import android.media.*;
import android.opengl.*;
import android.os.*;
import android.system.ErrnoException;
import android.view.Surface;
import java.io.*;
import java.nio.ByteBuffer;
import java.util.*;
import java.util.concurrent.*;
import static id.tinydroid.suite.Suite.eq;

/** ImageReader, HardwareBuffer and shared memory: pictures that an app takes out of a surface by itself. */
final class Surfaces {
    static native int box(Bitmap b);
    static native int kinds();
    static native int images();
    static native int missing();
    static native int points(android.graphics.Path p);
    static native int artMethod(java.lang.reflect.Method m, java.lang.reflect.Field f);
    static native int letters(boolean asian);
    static native int nativeImage(HardwareBuffer h, SharedMemory m, byte[] png, Object[] back);
    static native int video(Surface s, int w, int h, int n, int format);
    static native int smaller(Surface s, int w, int h);
    static final int RED = 0xffff0000, GREEN = 0xff00ff00, BLUE = 0xff0000ff;
    static final long GPU = HardwareBuffer.USAGE_GPU_SAMPLED_IMAGE | HardwareBuffer.USAGE_CPU_READ_OFTEN | HardwareBuffer.USAGE_CPU_WRITE_OFTEN;
    static int rgba(Image.Plane p, int x, int y) { int o = y * p.getRowStride() + x * p.getPixelStride(); ByteBuffer b = p.getBuffer(); return (b.get(o + 3) & 255) << 24 | (b.get(o) & 255) << 16 | (b.get(o + 1) & 255) << 8 | b.get(o + 2) & 255; }
    static int at(Image.Plane p, int x, int y) { return p.getBuffer().get(y * p.getRowStride() + x * p.getPixelStride()) & 255; }
    static void near(int got, int want, int by) { if (Math.abs(got - want) > by) throw new AssertionError("got " + got + ", want about " + want); }
    interface Each { void take(int n, long time) throws Exception; }
    /** The small video, picture by picture, into a surface or without one; how many there were */
    static int play(Suite s, Surface to, MediaCodec[] c, Each f) throws Exception {
        MediaExtractor e = new MediaExtractor(); e.setDataSource(s, android.net.Uri.parse("android.resource://" + s.getPackageName() + "/" + R.raw.mp4_stereo), null); int t = 0; while (!e.getTrackFormat(t).getString(MediaFormat.KEY_MIME).startsWith("video/")) t++; e.selectTrack(t);
        MediaCodec d = c[0] = MediaCodec.createDecoderByType("video/avc"); d.configure(e.getTrackFormat(t), to, null, 0); d.start(); MediaCodec.BufferInfo b = new MediaCodec.BufferInfo(); int n = 0; boolean in = true;
        while (true) {
            if (in) { int i = d.dequeueInputBuffer(10000); if (i >= 0) { int k = e.readSampleData(d.getInputBuffer(i), 0); d.queueInputBuffer(i, 0, Math.max(k, 0), Math.max(0, e.getSampleTime()), k < 0 ? MediaCodec.BUFFER_FLAG_END_OF_STREAM : 0); in = k >= 0; e.advance(); } }
            int i = d.dequeueOutputBuffer(b, 10000); if (i < 0) continue; if (b.size > 0) { if (to != null) d.releaseOutputBuffer(i, true); f.take(to != null ? n : i, b.presentationTimeUs); if (to == null) d.releaseOutputBuffer(i, false); n++; } else d.releaseOutputBuffer(i, false);
            if ((b.flags & MediaCodec.BUFFER_FLAG_END_OF_STREAM) != 0) break;
        }
        d.stop(); d.release(); e.release(); return n;
    }
    static Image next(ImageReader r) throws Exception { Image i; for (long e = SystemClock.uptimeMillis() + 5000; (i = r.acquireNextImage()) == null; Thread.sleep(2)) if (SystemClock.uptimeMillis() > e) throw new AssertionError("no picture"); return i; }
    static void all(Suite s) {
        s.test("image readers", () -> {
            HandlerThread h = new HandlerThread("reader"); h.start(); Semaphore got = new Semaphore(0); Thread[] who = { null };
            ImageReader r = ImageReader.newInstance(20, 10, PixelFormat.RGBA_8888, 2); r.setOnImageAvailableListener(x -> { who[0] = Thread.currentThread(); got.release(); }, new Handler(h.getLooper())); eq(r.acquireNextImage(), null); Surface t = r.getSurface(); eq(t.isValid(), true); long before = System.nanoTime();
            for (int c : new int[] { RED, GREEN, BLUE }) { Canvas k = t.lockCanvas(null); eq(k.getWidth() + "x" + k.getHeight(), "20x10"); k.drawColor(c); Paint p = new Paint(); p.setColor(0x80ffffff); k.drawRect(0, 0, 5, 5, p); t.unlockCanvasAndPost(k); }
            eq(got.tryAcquire(3, 5, TimeUnit.SECONDS), true); eq(who[0], h);
            Image a = r.acquireNextImage(), b = r.acquireNextImage(); try { r.acquireNextImage(); throw new AssertionError("a third one"); } catch (IllegalStateException e) { }
            eq(a.getWidth() + "x" + a.getHeight() + " " + a.getFormat() + " " + a.getPlanes().length + " " + a.getCropRect(), "20x10 1 1 Rect(0, 0 - 20, 10)"); eq(a.getTimestamp() >= before && a.getTimestamp() <= b.getTimestamp() && b.getTimestamp() <= System.nanoTime(), true);
            eq(rgba(a.getPlanes()[0], 9, 9), RED); eq(rgba(a.getPlanes()[0], 2, 2), 0xffff8080); eq(rgba(b.getPlanes()[0], 9, 9), GREEN); a.close(); try { a.getPlanes(); throw new AssertionError("still there"); } catch (IllegalStateException e) { }
            HardwareBuffer w = b.getHardwareBuffer(); eq(w.getWidth() + "x" + w.getHeight() + " " + w.getFormat() + " " + w.getLayers(), "20x10 1 1"); Bitmap m = Bitmap.wrapHardwareBuffer(w, ColorSpace.get(ColorSpace.Named.SRGB)); b.close(); eq(m.copy(Bitmap.Config.ARGB_8888, false).getPixel(9, 9), GREEN); w.close(); eq(w.isClosed(), true);
            a = r.acquireLatestImage(); eq(rgba(a.getPlanes()[0], 9, 9), BLUE); a.close(); eq(r.acquireLatestImage(), null);
            // what OpenGL draws comes the same way
            Gl.open(2); EGLSurface e = EGL14.eglCreateWindowSurface(Gl.d, Gl.f, t, new int[] { EGL14.EGL_NONE }, 0); eq(EGL14.eglMakeCurrent(Gl.d, e, e, Gl.c), true); GLES20.glClearColor(0, 1, 1, 1); GLES20.glClear(GLES20.GL_COLOR_BUFFER_BIT); EGLExt.eglPresentationTimeANDROID(Gl.d, e, 123456789); eq(EGL14.eglSwapBuffers(Gl.d, e), true);
            a = next(r); eq(rgba(a.getPlanes()[0], 10, 5), 0xff00ffff); eq(a.getTimestamp(), 123456789L); a.close(); EGL14.eglMakeCurrent(Gl.d, Gl.p, Gl.p, Gl.c); EGL14.eglDestroySurface(Gl.d, e); Gl.close();
            r.close(); eq(t.isValid(), false); h.quit();
        });
        s.test("pictures of a video", () -> {
            MediaCodec[] c = { null }; ImageReader r = ImageReader.newInstance(64, 48, ImageFormat.YUV_420_888, 3); List<Long> times = new ArrayList<>(); int[][] first = new int[3][];
            int n = play(s, r.getSurface(), c, (k, us) -> { try (Image i = next(r)) { Image.Plane[] p = i.getPlanes(); eq(p.length + " " + i.getWidth() + "x" + i.getHeight() + " " + i.getFormat(), "3 64x48 35"); eq(i.getTimestamp(), us * 1000); times.add(us); if (k == 0) { near(at(p[0], 60, 5), 235, 2); near(at(p[0], 5, 5), 16, 2); near(at(p[1], 16, 12), 16, 3); near(at(p[2], 16, 12), 144, 3); } } });
            eq(n, 10); for (int k = 0; k < 10; k++) eq(times.get(k), k * 100000L); r.close();
            // without a surface
            n = play(s, null, c, (i, us) -> { Image k = c[0].getOutputImage(i); eq(k.getWidth() + "x" + k.getHeight() + " " + k.getFormat() + " " + k.getTimestamp(), "64x48 35 " + us); Image.Plane[] p = k.getPlanes(); if (us == 0) { near(at(p[0], 60, 5), 235, 2); near(at(p[1], 16, 12), 16, 3); near(at(p[2], 16, 12), 144, 3); } }); eq(n, 10);
            // for whoever only passes them on, as Flutter does
            ImageReader o = ImageReader.newInstance(1, 1, ImageFormat.PRIVATE, 5, HardwareBuffer.USAGE_GPU_SAMPLED_IMAGE);
            n = play(s, o.getSurface(), c, (k, us) -> { try (Image i = next(o)) { eq(i.getPlanes().length, 0); eq(i.getWidth() + "x" + i.getHeight(), "64x48"); HardwareBuffer w = i.getHardwareBuffer(); Bitmap b = Bitmap.wrapHardwareBuffer(w, null).copy(Bitmap.Config.ARGB_8888, false); w.close(); if (k == 0) { int p = b.getPixel(60, 5); near(p >> 16 & 255, 255, 6); near(p >> 8 & 255, 255, 6); near(p & 255, 255, 6); p = b.getPixel(32, 24); near(p >> 16 & 255, 252, 8); near(p & 255, 0, 8); } } }); eq(n, 10); o.close();
        });
        s.test("hardware buffers", () -> {
            HardwareBuffer h = HardwareBuffer.create(4, 2, HardwareBuffer.RGBA_8888, 1, GPU); eq(h.getUsage(), GPU); eq(HardwareBuffer.isSupported(4, 2, HardwareBuffer.RGBA_8888, 1, GPU), true);
            Parcel p = Parcel.obtain(); p.writeParcelable(h, 0); p.setDataPosition(0); HardwareBuffer k = p.readParcelable(HardwareBuffer.class.getClassLoader()); p.recycle(); eq(k.getWidth() + "x" + k.getHeight(), "4x2"); k.close(); try { h.close(); h.getWidth(); throw new AssertionError("closed"); } catch (IllegalStateException e) { }
        });
        s.test("shared memory", () -> {
            SharedMemory m = SharedMemory.create("attempt", 5000); eq(m.getSize(), 5000); ByteBuffer a = m.mapReadWrite(), b = m.mapReadWrite(); eq(a.capacity(), 5000); a.put(0, (byte) 7); a.putInt(4000, 0x12345678); eq(b.get(0), (byte) 7); eq(b.getInt(4000), 0x12345678);
            Bundle k = new Bundle(); k.putParcelable("m", m); Parcel p = Parcel.obtain(); p.writeBundle(k); p.setDataPosition(0); SharedMemory o = p.readBundle(getClass0()).getParcelable("m"); p.recycle(); eq(o.getSize(), 5000); eq(o.mapReadOnly().get(0), (byte) 7);
            eq(m.setProtect(android.system.OsConstants.PROT_READ), true); try { m.mapReadWrite(); throw new AssertionError("written all the same"); } catch (ErrnoException e) { eq(e.errno, android.system.OsConstants.EPERM); } eq(m.setProtect(android.system.OsConstants.PROT_READ | android.system.OsConstants.PROT_WRITE), false); ByteBuffer c = m.mapReadOnly(); a.put(1, (byte) 8); eq(c.get(1), (byte) 8); eq(c.isReadOnly(), true); SharedMemory.unmap(a); SharedMemory.unmap(b); SharedMemory.unmap(c); m.close(); o.close(); try { m.mapReadOnly(); throw new AssertionError("closed"); } catch (IllegalStateException e) { }
            MemoryFile f = new MemoryFile("x", 300); f.writeBytes(new byte[] { 1, 2, 3 }, 0, 290, 3); byte[] d = new byte[10]; eq(f.readBytes(d, 290, 0, 10), 10); eq(Arrays.toString(d), "[1, 2, 3, 0, 0, 0, 0, 0, 0, 0]"); eq(f.length(), 300); try (InputStream i = f.getInputStream()) { eq(Suite.all(i).length, 300); } f.close();
            // a picture is read from it as from a file, although the file says that it has no size
            byte[] g = Bitmaps.pack(Bitmap.createBitmap(3, 2, Bitmap.Config.ARGB_8888), Bitmap.CompressFormat.PNG, 100); f = new MemoryFile("y", g.length); f.writeBytes(g, 0, 0, g.length); FileDescriptor t = (FileDescriptor) MemoryFile.class.getMethod("getFileDescriptor").invoke(f);
            android.system.StructStat z = android.system.Os.fstat(t); eq(android.system.OsConstants.S_ISCHR(z.st_mode) + " " + z.st_size + " " + (z.st_rdev == android.system.Os.stat("/dev/ashmem").st_rdev), "true 0 true"); eq(BitmapFactory.decodeFileDescriptor(t).getWidth(), 3); f.close();
        });
        if (Surfaces.class.getClassLoader().getResource("lib/arm64-v8a/libsurfaces.so") != null) s.test("which kind of shared memory it is", () -> { System.loadLibrary("surfaces"); eq(kinds(), 0); });
        if (Surfaces.class.getClassLoader().getResource("lib/arm64-v8a/libsurfaces.so") != null) s.test("native pictures", () -> {
            System.loadLibrary("surfaces"); Bitmap q = Bitmap.createBitmap(4, 2, Bitmap.Config.ARGB_8888); q.setPixel(1, 0, RED); HardwareBuffer h; ImageReader r = ImageReader.newInstance(4, 2, PixelFormat.RGBA_8888, 1); Canvas c = r.getSurface().lockCanvas(null); c.drawBitmap(q, 0, 0, null); r.getSurface().unlockCanvasAndPost(c); Image i = next(r); h = i.getHardwareBuffer();
            SharedMemory m = SharedMemory.create("pal", 5000); ByteBuffer b = m.mapReadWrite(); b.put(new byte[] { 1, 2, 3 }); Bitmap z = Bitmap.createBitmap(3, 2, Bitmap.Config.ARGB_8888); z.setPixels(new int[] { RED, GREEN, BLUE, 0x80ffffff, 0x80ffffff, 0x80ffffff }, 0, 3, 0, 0, 3, 2); Object[] back = new HardwareBuffer[1];
            Gl.open(2); eq(nativeImage(h, m, Bitmaps.pack(z, Bitmap.CompressFormat.PNG, 100), back), 0); Gl.close(); eq(b.get(4999), (byte) 42); eq(rgba(i.getPlanes()[0], 1, 0), GREEN); HardwareBuffer o = (HardwareBuffer) back[0]; eq(o.getWidth() + "x" + o.getHeight(), "16x8"); eq(Bitmap.wrapHardwareBuffer(o, null).copy(Bitmap.Config.ARGB_8888, false).getPixel(3, 4), 0xff308000); r.close();
        });
        if (Surfaces.class.getClassLoader().getResource("lib/arm64-v8a/libsurfaces.so") != null) s.test("textures that share an image", () -> { System.loadLibrary("surfaces"); Gl.open(2); eq(images(), 0); Gl.close(); });
        if (Surfaces.class.getClassLoader().getResource("lib/arm64-v8a/libsurfaces.so") != null) s.test("an image of a texture that is not there", () -> { System.loadLibrary("surfaces"); Gl.open(2); eq(missing(), 0); Gl.close(); });
        if (Surfaces.class.getClassLoader().getResource("lib/arm64-v8a/libsurfaces.so") != null) s.test("a path that native code walks along", () -> {
            System.loadLibrary("surfaces"); android.graphics.Path p = new android.graphics.Path(); p.lineTo(9, 9); eq(points(p) != 0, true); p.rewind(); p.moveTo(1, 2); p.lineTo(3, 4); p.quadTo(5, 6, 7, 8); p.cubicTo(9, 10, 11, 12, 13, 14); p.close(); eq(points(p), 0);
        });
        if (Surfaces.class.getClassLoader().getResource("lib/arm64-v8a/libsurfaces.so") != null) s.test("Executable.artMethod over JNI", () -> {
            System.loadLibrary("surfaces");
            java.lang.reflect.Method m = Surfaces.class.getDeclaredMethod("kinds");
            java.lang.reflect.Field f = java.lang.reflect.Executable.class.getDeclaredField("artMethod");
            eq(artMethod(m, f), 0);
        });
        if (Surfaces.class.getClassLoader().getResource("lib/arm64-v8a/libletters.so") != null) s.test("fonts for native code", () -> {
            System.loadLibrary("letters"); eq(letters(Arrays.asList(new File("/system/fonts").list()).contains("NotoSansCJK-Regular.ttc")), 0);
        });
        if (Surfaces.class.getClassLoader().getResource("lib/arm64-v8a/libsurfaces.so") != null) s.test("the buffer of a bitmap", () -> {
            System.loadLibrary("surfaces"); Bitmap b = Bitmap.createBitmap(4, 2, Bitmap.Config.ARGB_8888); b.setPixel(1, 0, RED); eq(box(b), -1); eq(b.getPixel(1, 0), RED); eq(box(b.copy(Bitmap.Config.HARDWARE, false)), 0);
        });
        if (Surfaces.class.getClassLoader().getResource("lib/arm64-v8a/libsurfaces.so") != null) s.test("videos of an app's own decoder", () -> {
            System.loadLibrary("surfaces"); Gl.open(2); SurfaceTexture x = new SurfaceTexture(Gl.texture(GLES11Ext.GL_TEXTURE_EXTERNAL_OES)); Surface o = new Surface(x);
            for (int f : new int[] { ImageFormat.YV12, ImageFormat.NV21, 0x36 }) for (int[] z : new int[][] { { 64, 48 }, { 50, 35 }, { 720, 1280 } }) {
                ImageReader r = ImageReader.newInstance(z[0], z[1], ImageFormat.YUV_420_888, 5); eq(video(r.getSurface(), z[0], z[1], 4, f), 0);
                for (int k = 0; k < 4; k++) try (Image i = next(r)) {
                    Image.Plane[] p = i.getPlanes(); eq(i.getWidth() + "x" + i.getHeight() + " " + p.length, z[0] + "x" + z[1] + " 3");
                    for (int[] q : new int[][] { { 0, 1 }, { z[0] - 1, z[1] - 1 }, { 7, 6 } }) { eq(at(p[0], q[0], q[1]), 60 + 20 * k); eq(at(p[1], q[0] / 2, q[1] / 2), 90); eq(at(p[2], q[0] / 2, q[1] / 2), 200); } eq(at(p[0], 5, 0), 20 + 20 * k);
                }
                r.close();
                // in colours: 1.402 * 72 more red, 0.344 * -38 and 0.714 * 72 less green, 1.772 * -38 more blue
                eq(video(o, z[0], z[1], 5, f), 0); x.updateTexImage(); Gl.outer(x); /* small and in 16 bits now that the player is gone */ Gl.near(Gl.pixel(30, 20), 0xf16649ff, 8);
            }
            for (int f : new int[] { PixelFormat.RGBX_8888, PixelFormat.RGBA_1010102 }) { eq(video(o, 64, 48, 1, f), 0); x.updateTexImage(); Gl.outer(x); Gl.near(Gl.pixel(30, 20), 0xff8040ff, 1); }
            // a game that draws smaller pictures than its window is
            x.setDefaultBufferSize(192, 108); eq(smaller(o, 128, 72), 0);
            o.release(); x.release(); Gl.close();
        });
    }
    static ClassLoader getClass0() { return Surfaces.class.getClassLoader(); }
}
