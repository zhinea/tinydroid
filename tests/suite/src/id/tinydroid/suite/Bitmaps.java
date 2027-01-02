package id.tinydroid.suite;

import android.graphics.*;
import android.graphics.drawable.*;
import android.os.*;
import android.util.Base64;
import java.io.*;
import java.nio.ByteBuffer;
import java.util.*;
import java.util.concurrent.*;
import static id.tinydroid.suite.Suite.eq;

/** Pictures: written and read again, photos that were held differently, those that move, parts of large ones, drawn over, bent, and sent along. */
final class Bitmaps {
    // 8x6: red for 40 ms, a green middle for 60, blue for 80; once, and twice. And 16x12: red, then blue, 40 ms each
    static final String ONCE = "R0lGODlhCAAGAPEAAP8AAAD/AAAA/////yH5BAQEAAAALAAAAAAIAAYAAAIcBAgQIECAAAECBAgQIECAAAECBAgQIECAAAECBQAh+QQEBgAAACwCAAIABAACAAACBUyYMGFSACH5BAQIAAAALAAAAAAIAAYAAAIclChRokSJEiVKlChRokSJEiVKlChRokSJEiVKBQA7";
    static final String TWICE = "R0lGODlhCAAGAPEAAP8AAAD/AAAA/////yH/C05FVFNDQVBFMi4wAwEBAAAh+QQEBAAAACwAAAAACAAGAAACHAQIECBAgAABAgQIECBAgAABAgQIECBAgAABAgUAIfkEBAYAAAAsAgACAAQAAgAAAgVMmDBhUgAh+QQECAAAACwAAAAACAAGAAACHJQoUaJEiRIlSpQoUaJEiRIlSpQoUaJEiRIlSgUAOw==";
    static final String WEBP = "UklGRoQAAABXRUJQVlA4WAoAAAACAAAADwAACwAAQU5JTQYAAAD/////AgBBTk1GKAAAAAAAAAAAAA8AAAsAACgAAAJWUDhMDwAAAC8PwAIABxD1j/4HIqL/AQBBTk1GKAAAAAAAAAAAAA8AAAsAACgAAABWUDhMDwAAAC8PwAIABxDR//4HIqL/AQA=";
    /** 64x48, H.265: red and blue above, green and blue below */
    static final String HEIC = "AAAAHGZ0eXBoZWljAAAAAG1pZjFoZWljbWlhZgAAAX1tZXRhAAAAAAAAACFoZGxyAAAAAAAAAABwaWN0AAAAAAAAAAAAAAAAAAAAACJpbG9jAAAAAERAAAEAAQAAAAABoQABAAAAAAAAAJEAAAAjaWluZgAAAAAAAQAAABVpbmZlAgAAAAABAABodmMxAAAAAA5waXRtAAAAAAABAAAA/WlwcnAAAADdaXBjbwAAAHZodmNDAQNwAAAAkAAAAAAAHvAA/P34+AAADwNgAAEAGEABDAH//wNwAAADAJAAAAMAAAMAHroCQGEAAQAqQgEBA3AAAAMAkAAAAwAAAwAeoCCBBZbq5Ka5uAhoMCAAAAMDIAAAAwAhYgABAAZEAcFzwIkAAAATY29scm5jbHgAAQANAAaAAAAAFGlzcGUAAAAAAAAAQAAAAEAAAAAoY2xhcAAAAEAAAAABAAAAMAAAAAEAAAAAAAAAAv////AAAAACAAAAEHBpeGkAAAAAAwgICAAAABhpcG1hAAAAAAAAAAEAAQWBAgMFhAAAAJltZGF0AAAAjSgBrwngIzhH/+Cff/3+Gh9pDbxVd+U3lbigC/Ul//CPZT5T4UOgF///pDe8f0ur//7558XretF11r/2ejVor1/mnpN3icvcnX2gdSOOBICz8cx1D5zdJHnHLVQHWkzlUsNVz8j/UCuiVlHeYyMGfXchkMv3jRFEQJJHQW0fTiVAwQMPnh4+flCAIyJAOQ==";
    static final int R = 0xffff0000, G = 0xff00ff00, B = 0xff0000ff, W = 0xffffffff;

    static void near(int got, int want, int by) { for (int s = 0; s < 32; s += 8) if (Math.abs((got >>> s & 255) - (want >>> s & 255)) > by) throw new AssertionError("got " + Integer.toHexString(got) + ", want " + Integer.toHexString(want)); }
    static byte[] pack(Bitmap b, Bitmap.CompressFormat f, int q) { ByteArrayOutputStream o = new ByteArrayOutputStream(); eq(b.compress(f, q, o), true); return o.toByteArray(); }
    static Bitmap soft(int w, int h) { Bitmap b = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888); for (int y = 0; y < h; y++) for (int x = 0; x < w; x++) b.setPixel(x, y, 0xff000000 | x * 200 / w << 16 | y * 200 / h << 8 | 90); return b; }
    /** Numbers of two bytes into an array: where, and what */
    static byte[] le(byte[] d, int... v) { for (int i = 0; i < v.length; i += 2) { d[v[i]] = (byte) v[i + 1]; d[v[i] + 1] = (byte) (v[i + 1] >> 8); } return d; }
    /** A PNG with one more chunk of numbers behind its header */
    static byte[] chunk(byte[] p, String name, int... v) { ByteBuffer b = ByteBuffer.allocate(p.length + 12 + v.length * 4); b.put(p, 0, 33).putInt(v.length * 4).put(name.getBytes()); for (int x : v) b.putInt(x); java.util.zip.CRC32 c = new java.util.zip.CRC32(); c.update(b.array(), 37, 4 + v.length * 4); b.putInt((int) c.getValue()).put(p, 33, p.length - 33); return b.array(); }
    static ImageDecoder.Source source(String s) { return ImageDecoder.createSource(ByteBuffer.wrap(Base64.decode(s, 0))); }
    /** What is seen at a place while a picture moves: every colour that is new */
    static List<Integer> watch(AnimatedImageDrawable a, int x, int y, long until) throws Exception {
        Bitmap b = Bitmap.createBitmap(a.getIntrinsicWidth(), a.getIntrinsicHeight(), Bitmap.Config.ARGB_8888); Canvas c = new Canvas(b); List<Integer> l = new ArrayList<>();
        for (long e = SystemClock.uptimeMillis() + until; SystemClock.uptimeMillis() < e; Thread.sleep(4)) { b.eraseColor(0); a.draw(c); int p = b.getPixel(x, y); if (l.isEmpty() || l.get(l.size() - 1) != p) l.add(p); if (!a.isRunning()) break; }
        return l;
    }
    static void all(Suite s) {
        s.test("a renderer of its own", () -> {
            if (android.os.Build.VERSION.SDK_INT < 29) return;
            android.media.ImageReader r = android.media.ImageReader.newInstance(16, 16, android.graphics.PixelFormat.RGBA_8888, 2, android.hardware.HardwareBuffer.USAGE_GPU_SAMPLED_IMAGE | android.hardware.HardwareBuffer.USAGE_CPU_READ_OFTEN);
            android.graphics.HardwareRenderer h = new android.graphics.HardwareRenderer(); h.setSurface(r.getSurface());
            android.graphics.RenderNode n = new android.graphics.RenderNode("n"); n.setPosition(0, 0, 16, 16); h.setContentRoot(n);
            for (int c : new int[] { 0xffff0000, 0xff0000ff }) {
                n.beginRecording().drawColor(c); n.endRecording(); Suite.eq(h.createRenderRequest().setWaitForPresent(true).syncAndDraw(), 0);
                try (android.media.Image i = r.acquireNextImage()) { Suite.eq(i.getPlanes()[0].getBuffer().order(java.nio.ByteOrder.BIG_ENDIAN).getInt(4 * 5), c == 0xffff0000 ? 0xff0000ff : 0x0000ffff); }
            }
            h.destroy(); r.close();
        });
        s.test("how long frames take", () -> {
            java.util.concurrent.LinkedBlockingQueue<Long> q = new java.util.concurrent.LinkedBlockingQueue<>();
            android.view.Window.OnFrameMetricsAvailableListener l = (w, m, lost) -> { long all = m.getMetric(android.view.FrameMetrics.TOTAL_DURATION); q.add(all > 0 && all < 5_000_000_000L && m.getMetric(android.view.FrameMetrics.DRAW_DURATION) >= 0 ? all : -1); };
            s.runOnUiThread(() -> { s.getWindow().addOnFrameMetricsAvailableListener(l, new android.os.Handler(android.os.Looper.getMainLooper())); s.getWindow().getDecorView().invalidate(); });
            Long t = q.poll(5, java.util.concurrent.TimeUnit.SECONDS); Suite.eq(t != null && t > 0, true);
            s.runOnUiThread(() -> s.getWindow().removeOnFrameMetricsAvailableListener(l));
            Suite.eq(android.os.Debug.getRuntimeStats().containsKey("art.gc.gc-count"), true);
        });
        s.test("a bitmap that says that nothing shines through", () -> {
            // its pixels say something else: they are taken as they are, whichever way it is drawn
            Bitmap b = Bitmap.createBitmap(16, 16, Bitmap.Config.ARGB_8888); b.eraseColor(0x80402010); b.setHasAlpha(false); Integer want = null;
            for (int how = 0; how < 5; how++) {
                Bitmap d = Bitmap.createBitmap(48, 48, Bitmap.Config.ARGB_8888); d.eraseColor(0xffff0000); Canvas c = new Canvas(d); Paint p = new Paint(Paint.FILTER_BITMAP_FLAG | Paint.ANTI_ALIAS_FLAG); if (how > 0 && how < 4) c.rotate(90 * how + (how == 3 ? 7 : 0), 24, 24);
                if (how == 4) { Path x = new Path(); x.addCircle(24, 24, 15, Path.Direction.CW); c.clipPath(x); } c.drawBitmap(b, null, new Rect(8, 8, 40, 40), p); int g = d.getPixel(24, 24); if (want == null) want = g; eq(how + " " + Integer.toHexString(g), how + " " + Integer.toHexString(want)); eq(d.getPixel(2, 2), 0xffff0000);
            }
        });
        s.test("a document to print", () -> {
            android.graphics.pdf.PdfDocument d = new android.graphics.pdf.PdfDocument(); Paint p = new Paint(); p.setColor(R); p.setTextSize(20);
            android.graphics.pdf.PdfDocument.Page g = d.startPage(new android.graphics.pdf.PdfDocument.PageInfo.Builder(200, 300, 1).setContentRect(new Rect(10, 20, 190, 280)).create()); eq(g.getCanvas().getWidth(), 180); g.getCanvas().drawRect(-5, 0, 50, 60, p); g.getCanvas().drawText("Hello", 60, 40, p); d.finishPage(g);
            g = d.startPage(new android.graphics.pdf.PdfDocument.PageInfo.Builder(100, 100, 2).create()); g.getCanvas().drawColor(B); d.finishPage(g); eq(d.getPages().size(), 2);
            ByteArrayOutputStream o = new ByteArrayOutputStream(); d.writeTo(o); d.close(); byte[] b = o.toByteArray(); String t = new String(b, "ISO-8859-1"); eq(t.startsWith("%PDF-1.4") && t.endsWith("%%EOF\n") && t.contains("/Count 2") && t.contains("/MediaBox[0 0 200 300]"), true);
            // the table at the end tells where everything is
            int x = Integer.parseInt(t.substring(t.lastIndexOf("startxref") + 10, t.lastIndexOf("%%EOF")).trim()); eq(t.startsWith("xref\n0 9\n", x), true); for (int i = 1; i < 9; i++) eq(t.startsWith(i + " 0 obj", Integer.parseInt(t.substring(x + 9 + i * 20, x + 19 + i * 20))), true);
            // the first picture, three points for one: white around what is drawn on, red where the box is
            int i = t.indexOf("/FlateDecode"), a = t.indexOf("stream\n", i) + 7; java.util.zip.Inflater z = new java.util.zip.Inflater(); z.setInput(b, a, b.length - a); byte[] q = new byte[600 * 900 * 3]; int n = 0; while (n < q.length) { int k = z.inflate(q, n, q.length - n); if (k <= 0) break; n += k; } eq(n, q.length); eq(z.inflate(new byte[1]), 0); eq(z.finished(), true);
            java.util.function.BiFunction<Integer, Integer, Integer> at = (u, v) -> { int k = (v * 600 + u) * 3; return 0xff000000 | (q[k] & 255) << 16 | (q[k + 1] & 255) << 8 | q[k + 2] & 255; }; eq(at.apply(20, 150), W); eq(at.apply(35, 65), R); eq(at.apply(35, 235), R); eq(at.apply(35, 245), W); eq(at.apply(590, 890), W);
            boolean ink = false; for (int v = 120; v < 185; v++) for (int u = 210; u < 330; u++) ink |= at.apply(u, v) == R; eq(ink, true);
        });
        s.test("edges that fade, and shapes that move", () -> {
            // a list whose upper and lower end get thinner, above a blue page
            Bitmap b = Bitmap.createBitmap(40, 100, Bitmap.Config.ARGB_8888); Canvas c = new Canvas(b); c.drawColor(B);
            android.view.View v = new android.view.View(s) { @Override protected void onDraw(Canvas c) { c.drawColor(R); } @Override protected float getTopFadingEdgeStrength() { return 1; } @Override protected float getBottomFadingEdgeStrength() { return 1; } };
            Fingers.ui(s, () -> { v.setVerticalFadingEdgeEnabled(true); v.setFadingEdgeLength(20); v.layout(0, 0, 40, 100); v.draw(c); });
            near(b.getPixel(20, 50), R, 0); near(b.getPixel(20, 0), B, 14); near(b.getPixel(20, 99), B, 14); near(b.getPixel(20, 10), 0xff80007f, 14); near(b.getPixel(20, 89), 0xff80007f, 14); near(b.getPixel(20, 22), R, 0);
            // a path of rectangles, and a region
            Path p = new Path(); p.addRect(1, 2, 5, 6, Path.Direction.CW); p.offset(10, 20); RectF f = new RectF(); p.computeBounds(f, true); eq(f, new RectF(11, 22, 15, 26)); Region g = new Region(1, 2, 3, 4), h = new Region(); g.translate(5, 5); eq(g.getBounds(), new Rect(6, 7, 8, 9)); g.translate(1, 1, h); eq(h.getBounds(), new Rect(7, 8, 9, 10)); eq(g.getBounds(), new Rect(6, 7, 8, 9));
            // a canvas that takes the soft edges from all paints
            Bitmap q = Bitmap.createBitmap(10, 10, Bitmap.Config.ARGB_8888); Canvas e = new Canvas(q); Paint a = new Paint(Paint.ANTI_ALIAS_FLAG); a.setColor(R); e.setDrawFilter(new PaintFlagsDrawFilter(Paint.ANTI_ALIAS_FLAG, 0)); e.drawRect(2.4f, 2.4f, 7.6f, 7.6f, a); for (int x : q.getWidth() == 10 ? new int[] { 2, 3, 7 } : null) eq(q.getPixel(x, 5) == 0 || q.getPixel(x, 5) == R, true); e.setDrawFilter(null); q.eraseColor(0); e.drawRect(2.4f, 2.4f, 7.6f, 7.6f, a); eq(q.getPixel(2, 5) != 0 && q.getPixel(2, 5) != R, true);
            // a recorded picture becomes one for the graphics card
            Picture t = new Picture(); t.beginRecording(8, 8).drawColor(G); t.endRecording(); Bitmap w = Bitmap.createBitmap(t); eq(w.getConfig(), Bitmap.Config.HARDWARE); eq(w.copy(Bitmap.Config.ARGB_8888, false).getPixel(3, 3), G);
            RenderNode n = new RenderNode("knot"); eq(n.getCameraDistance(), 8f); eq(n.isForceDarkAllowed(), true); n.setForceDarkAllowed(false); eq(n.isForceDarkAllowed(), false);
        });
        s.test("picture files", () -> {
            Bitmap b = soft(40, 30); b.setHasAlpha(false);
            Object[][] k = { { Bitmap.CompressFormat.JPEG, "image/jpeg", 8 }, { Bitmap.CompressFormat.PNG, "image/png", 0 }, { Bitmap.CompressFormat.WEBP, "image/webp", 0 }, { Bitmap.CompressFormat.WEBP_LOSSY, "image/webp", 0 }, { Bitmap.CompressFormat.WEBP_LOSSLESS, "image/webp", 0 } };
            for (Object[] f : k) {
                byte[] d = pack(b, (Bitmap.CompressFormat) f[0], 95); BitmapFactory.Options o = new BitmapFactory.Options(); o.inJustDecodeBounds = true;
                eq(BitmapFactory.decodeByteArray(d, 0, d.length, o), null); eq(o.outWidth + "x" + o.outHeight + " " + o.outMimeType, "40x30 " + f[1]);
                Bitmap c = BitmapFactory.decodeByteArray(d, 0, d.length); eq(c.hasAlpha(), false); for (int y = 1; y < 30; y += 7) for (int x = 1; x < 40; x += 9) near(c.getPixel(x, y), b.getPixel(x, y), (Integer) f[2]);
            }
            eq(pack(b, Bitmap.CompressFormat.JPEG, 100).length > pack(b, Bitmap.CompressFormat.JPEG, 10).length + 100, true);
            // holes stay in those that can have them
            Bitmap h = Bitmap.createBitmap(9, 9, Bitmap.Config.ARGB_8888); h.setPixel(4, 4, 0x80ff0000);
            for (Bitmap.CompressFormat f : new Bitmap.CompressFormat[] { Bitmap.CompressFormat.PNG, Bitmap.CompressFormat.WEBP_LOSSLESS }) { byte[] d = pack(h, f, 100); Bitmap c = BitmapFactory.decodeByteArray(d, 0, d.length); eq(c.hasAlpha(), true); eq(c.getPixel(0, 0), 0); eq(c.getPixel(4, 4), 0x80ff0000); }
            eq(h.compress(Bitmap.CompressFormat.PNG, 100, new OutputStream() { public void write(int x) throws IOException { throw new IOException("full"); } }), false);
            // from a camera: brightness, then V and U for every four pixels
            byte[] v = new byte[32 * 16 * 3 / 2]; Arrays.fill(v, 0, 32 * 16, (byte) 76); for (int i = 32 * 16; i < v.length; i += 2) { v[i] = (byte) 255; v[i + 1] = 85; }
            ByteArrayOutputStream o = new ByteArrayOutputStream(); eq(new YuvImage(v, ImageFormat.NV21, 32, 16, null).compressToJpeg(new Rect(4, 2, 28, 14), 95, o), true);
            Bitmap c = BitmapFactory.decodeByteArray(o.toByteArray(), 0, o.size()); eq(c.getWidth() + "x" + c.getHeight(), "24x12"); near(c.getPixel(10, 6), 0xfffe0000, 6);
        });
        s.test("the size of a picture for another screen", () -> {
            // the density makes the bitmap larger, but not outWidth, whatever its documentation says: apps choose inSampleSize by it
            byte[] d = pack(soft(101, 60), Bitmap.CompressFormat.PNG, 100); File f = new File(s.getCacheDir(), "density.png"); try (OutputStream o = new FileOutputStream(f)) { o.write(d); }
            for (int way = 0; way < 4; way++) for (int k = 0; k < 5; k++) {
                // only the size, all of it, half of it, without the density, into a bitmap that there is
                BitmapFactory.Options o = new BitmapFactory.Options(); o.inDensity = way == 3 ? 0 : 160; o.inTargetDensity = 320; o.inJustDecodeBounds = k == 0; o.inSampleSize = k == 2 ? 2 : 1; o.inScaled = k != 3; if (k == 4) o.inBitmap = Bitmap.createBitmap(202, 120, Bitmap.Config.ARGB_8888);
                Bitmap b; try (FileInputStream i = new FileInputStream(f)) { b = way == 0 ? BitmapFactory.decodeByteArray(d, 0, d.length, o) : way == 1 ? BitmapFactory.decodeStream(new ByteArrayInputStream(d), null, o) : way == 2 ? BitmapFactory.decodeFileDescriptor(i.getFD(), null, o) : BitmapFactory.decodeResource(s.getResources(), id.tinydroid.suite.R.drawable.uneven, o); }
                eq(way + " " + k + " " + o.outWidth + "x" + o.outHeight + " " + (b == null ? "" : b.getWidth() + "x" + b.getHeight()), way + " " + k + " " + new String[] { "101x60 ", "101x60 202x120", "50x30 100x60", "101x60 101x60", "101x60 202x120" }[k]);
            }
        });
        s.test("pictures of Windows", () -> {
            // 2x2 with 24 bits, from below: blue, white; red, green
            byte[] d = le(new byte[70], 0, 0x4d42, 10, 54, 14, 40, 18, 2, 22, 2, 26, 1, 28, 24); byte[] px = { 0, 0, -1, 0, -1, 0, 0, 0, -1, 0, 0, -1, -1, -1, 0, 0 }; System.arraycopy(px, 0, d, 54, 16);
            BitmapFactory.Options o = new BitmapFactory.Options(); Bitmap b = BitmapFactory.decodeByteArray(d, 0, d.length, o); eq(o.outMimeType + " " + o.outConfig + " " + o.outColorSpace.getId(), "image/bmp ARGB_8888 0");
            eq(b.getPixel(0, 0) == B && b.getPixel(1, 0) == W && b.getPixel(0, 1) == R && b.getPixel(1, 1) == G, true); eq(b.hasAlpha(), false);
            // an icon: its mask hides the lower left
            byte[] i = le(new byte[22 + 40 + 16 + 8], 2, 1, 4, 1, 6, 0x0202, 10, 1, 12, 24, 14, 64, 18, 22, 22, 40, 26, 2, 30, 4, 34, 1, 36, 24); System.arraycopy(px, 0, i, 62, 16); i[78] = (byte) 0x80;
            eq(ImageDecoder.decodeBitmap(ImageDecoder.createSource(ByteBuffer.wrap(i)), (x, f, q) -> { eq(f.getMimeType() + " " + f.getSize(), "image/x-ico 2x2"); x.setMutableRequired(true); }).getPixel(0, 1), 0);
        });
        s.test("photos of newer phones", () -> {
            byte[] d = Base64.decode(HEIC, 0); BitmapFactory.Options o = new BitmapFactory.Options(); Bitmap b = BitmapFactory.decodeByteArray(d, 0, d.length, o); eq(b.getWidth() + "x" + b.getHeight() + " " + o.outMimeType, "64x48 image/heif"); near(b.getPixel(5, 5), R, 6); near(b.getPixel(50, 40), B, 6); near(b.getPixel(5, 40), G, 6);
            o.inSampleSize = 2; b = BitmapFactory.decodeByteArray(d, 0, d.length, o); eq(b.getWidth() + "x" + b.getHeight(), "32x24"); near(b.getPixel(25, 20), B, 6);
            for (int i = 0; i < d.length; i += 7) { byte[] x = d.clone(); x[i] ^= 0x55; BitmapFactory.decodeByteArray(x, 0, x.length); BitmapFactory.decodeByteArray(d, 0, i); }
        });
        s.test("colours of pictures", () -> {
            Bitmap b = soft(8, 8); b.setPixel(3, 3, 0xffff8000); byte[] p = pack(b, Bitmap.CompressFormat.PNG, 100);
            // the same numbers, but now they are light itself, and those of Display P3
            byte[] l = chunk(p, "gAMA", 100000), w = chunk(chunk(p, "cHRM", 31270, 32900, 68000, 32000, 26500, 69000, 15000, 6000), "gAMA", 45455); BitmapFactory.Options o = new BitmapFactory.Options(); o.inJustDecodeBounds = true;
            BitmapFactory.decodeByteArray(l, 0, l.length, o); eq(o.outColorSpace, ColorSpace.get(ColorSpace.Named.LINEAR_SRGB)); Bitmap c = BitmapFactory.decodeByteArray(l, 0, l.length); near(c.getPixel(3, 3), 0xffffbc00, 1); eq(c.getColorSpace(), ColorSpace.get(ColorSpace.Named.LINEAR_SRGB));
            c = BitmapFactory.decodeByteArray(w, 0, w.length); int k = c.getPixel(3, 3); eq(Color.red(k) == 255 && Color.green(k) < 125 && Color.blue(k) == 0, true); eq(c.getColorSpace().getName(), "Unknown");
            o = new BitmapFactory.Options(); BitmapFactory.decodeByteArray(p, 0, p.length, o); eq(o.outColorSpace, ColorSpace.get(ColorSpace.Named.SRGB));
            // more than 8 bits, and more than sRGB can show
            Bitmap f = Bitmap.createBitmap(4, 4, Bitmap.Config.RGBA_F16); eq(f.getConfig() + " " + f.getByteCount(), "RGBA_F16 128"); long red = Color.pack(1f, 0f, 0f, 1f, ColorSpace.get(ColorSpace.Named.DISPLAY_P3)); f.eraseColor(red);
            Color q = f.getColor(1, 1); eq(q.red() > 1.05f && q.green() < -0.2f, true); eq(f.getPixel(1, 1), R); new Canvas(f).drawColor(0xff102030); eq(f.getPixel(2, 2), 0xff102030); eq(f.copy(Bitmap.Config.ARGB_8888, true).getPixel(2, 2), 0xff102030);
            eq(Bitmap.createScaledBitmap(f, 2, 2, true).getConfig(), Bitmap.Config.RGBA_F16);
        });
        s.test("bitmaps of a phone", () -> {
            byte[] p = pack(soft(20, 20), Bitmap.CompressFormat.PNG, 100); Bitmap h = ImageDecoder.decodeBitmap(ImageDecoder.createSource(ByteBuffer.wrap(p))); eq(h.getConfig(), Bitmap.Config.HARDWARE);
            try { h.getPixel(0, 0); throw new AssertionError("pixels of HARDWARE"); } catch (IllegalStateException e) { } eq(h.copy(Bitmap.Config.ARGB_8888, false).getPixel(5, 5), soft(20, 20).getPixel(5, 5)); eq(Bitmap.createBitmap(h, 2, 2, 5, 5).getConfig(), Bitmap.Config.HARDWARE);
            // straight colours
            BitmapFactory.Options o = new BitmapFactory.Options(); o.inPremultiplied = false; Bitmap a = Bitmap.createBitmap(2, 2, Bitmap.Config.ARGB_8888); a.eraseColor(0x80ff4020); byte[] d = pack(a, Bitmap.CompressFormat.PNG, 100); Bitmap c = BitmapFactory.decodeByteArray(d, 0, d.length, o);
            ByteBuffer f = ByteBuffer.allocate(16); c.copyPixelsToBuffer(f); eq(c.isPremultiplied() + " " + (f.get(0) & 255), "false 255"); near(c.getPixel(1, 1), 0x80ff4020, 1);
            // smaller, and as large as before
            Bitmap r = Bitmap.createBitmap(10, 10, Bitmap.Config.ARGB_8888); r.reconfigure(5, 5, Bitmap.Config.RGB_565); eq(r.getAllocationByteCount() + " " + r.getByteCount(), "400 50"); r.reconfigure(10, 10, Bitmap.Config.ARGB_8888);
            try { r.reconfigure(11, 10, Bitmap.Config.ARGB_8888); throw new AssertionError("larger"); } catch (IllegalArgumentException e) { }
            // a smaller picture in it: the memory is as large as before, and those who keep bitmaps for later (Glide) go by that
            Bitmap old = Bitmap.createBitmap(40, 40, Bitmap.Config.ARGB_8888); BitmapFactory.Options in = new BitmapFactory.Options(); in.inBitmap = old; in.inMutable = true; eq(BitmapFactory.decodeByteArray(p, 0, p.length, in) == old, true); eq(old.getAllocationByteCount() + " " + old.getByteCount(), "6400 1600"); old.reconfigure(40, 40, Bitmap.Config.ARGB_8888); eq(old.getWidth(), 40);
            // half of a file is for those who say so
            ImageDecoder.Source half = ImageDecoder.createSource(ByteBuffer.wrap(p, 0, p.length - 30)); int[] told = { 0 };
            try { ImageDecoder.decodeBitmap(half); throw new AssertionError("half a picture"); } catch (ImageDecoder.DecodeException e) { eq(e.getError(), ImageDecoder.DecodeException.SOURCE_INCOMPLETE); }
            eq(ImageDecoder.decodeBitmap(half, (x, i, q) -> x.setOnPartialImageListener(e -> { told[0]++; return true; })).getWidth(), 20); eq(told[0], 1);
        });
        s.test("pictures out of every measure", () -> {
            // numbers that are none, in one that is large enough for a helper
            Bitmap f = Bitmap.createBitmap(300, 300, Bitmap.Config.RGBA_F16); ByteBuffer n = ByteBuffer.allocate(300 * 300 * 8); while (n.hasRemaining()) n.putShort((short) 0xff7f); n.rewind(); f.copyPixelsFromBuffer(n);
            pack(f, Bitmap.CompressFormat.PNG, 100); f.getPixel(5, 5); f.copy(Bitmap.Config.ARGB_8888, false); new Canvas(soft(9, 9)).drawBitmap(f, 0, 0, null);
            // larger than there is room for
            byte[] d = pack(soft(20, 20), Bitmap.CompressFormat.PNG, 100);
            try { ImageDecoder.decodeBitmap(ImageDecoder.createSource(ByteBuffer.wrap(d)), (x, i, q) -> x.setTargetSize(100000, 100000)); throw new AssertionError("40 GB"); } catch (OutOfMemoryError e) { }
            BitmapFactory.Options o = new BitmapFactory.Options(); o.inDensity = 1; o.inTargetDensity = 10000; eq(BitmapFactory.decodeByteArray(d, 0, d.length, o), null);
            // smaller than there are pixels
            o = new BitmapFactory.Options(); o.inSampleSize = 1 << 30; Bitmap t = BitmapFactory.decodeByteArray(d, 0, d.length, o); eq(t.getWidth() + "x" + t.getHeight(), "1x1"); eq(Color.alpha(t.getPixel(0, 0)), 255);
        });
        s.test("a bitmap that a canvas still has", () -> {
            // it becomes another one and goes, and others get its memory: whoever draws on it draws nowhere else
            for (int k = 0; k < 30; k++) {
                Bitmap b = Bitmap.createBitmap(300, 300, Bitmap.Config.ARGB_8888); Canvas c = new Canvas(b); b.reconfigure(299, 299, Bitmap.Config.ARGB_8888); b.recycle();
                Bitmap[] l = new Bitmap[6]; for (int i = 0; i < 6; i++) l[i] = Bitmap.createBitmap(299, 299, Bitmap.Config.ARGB_8888);
                c.drawColor(R); for (Bitmap x : l) { eq(x.getPixel(150, 150), 0); x.recycle(); }
            }
        });
        s.test("the thinnest lines", () -> {
            Bitmap b = Bitmap.createBitmap(8, 8, Bitmap.Config.ARGB_8888); Canvas c = new Canvas(b); Paint p = new Paint(); p.setColor(R); c.drawLine(0, 0, 8, 0, p); c.drawPoint(3, 5, p); eq(b.getPixel(0, 0) == R && b.getPixel(7, 0) == R && b.getPixel(0, 1) == 0 && b.getPixel(3, 5) == R && b.getPixel(2, 5) == 0, true);
            p.setStrokeWidth(4); p.setStrokeWidth(-1); p.setTextSize(9); p.setTextSize(-2); eq(p.getStrokeWidth() + " " + p.getTextSize(), "4.0 9.0");
            Region r = new Region(1, 2, 5, 6); r.op(3, 3, 9, 9, Region.Op.UNION); Parcel q = Parcel.obtain(); r.writeToParcel(q, 0); q.setDataPosition(0); eq(Region.CREATOR.createFromParcel(q), r); q.recycle();
            r = new Region(1, 2, 5, 6); eq(r.quickContains(new Rect(1, 2, 5, 6)) + " " + r.quickContains(new Rect(2, 3, 4, 7)) + " " + r.quickContains(2, 3, 4, 5) + " " + r.quickReject(new Rect(5, 2, 9, 6)) + " " + r.quickReject(new Rect(4, 5, 9, 9)), "true false true true false");
        });
        s.test("big pictures side by side", () -> {
            // others compute them: each thread gets its own, also one that is interrupted meanwhile, and what is broken comes back as nothing
            int n = 6; byte[][] d = new byte[n][]; Bitmap.CompressFormat[] k = { Bitmap.CompressFormat.PNG, Bitmap.CompressFormat.WEBP_LOSSLESS, Bitmap.CompressFormat.JPEG };
            for (int i = 0; i < n; i++) { Bitmap b = Bitmap.createBitmap(400 + i * 8, 400, Bitmap.Config.ARGB_8888); b.eraseColor(0xff000000 | i * 40 << 8 | 200 - i * 30); d[i] = pack(b, k[i % 3], 95); }
            Throwable[] bad = { null }; Thread[] t = new Thread[n];
            for (int i = 0; i < n; i++) { int me = i; t[i] = new Thread(() -> { try { for (int r = 0; r < 12; r++) {
                int w = (me + r) % n; if (r % 3 == me % 3) Thread.currentThread().interrupt();
                Bitmap b = r % 2 == 0 ? BitmapFactory.decodeByteArray(d[w], 0, d[w].length) : BitmapFactory.decodeStream(new ByteArrayInputStream(d[w])); eq(Thread.interrupted(), r % 3 == me % 3); eq(b.getWidth() + "x" + b.getHeight(), 400 + w * 8 + "x400"); near(b.getPixel(200, 399), 0xff000000 | w * 40 << 8 | 200 - w * 30, 3);
            } } catch (Throwable e) { bad[0] = e; } }); t[i].start(); }
            for (Thread x : t) x.join(); if (bad[0] != null) throw new AssertionError(bad[0]);
            // a new thread may get the number of one that has just ended
            for (int i = 0; i < 20; i++) { int w = i % n; Bitmap[] o = { null }; Thread x = new Thread(() -> o[0] = BitmapFactory.decodeByteArray(d[w], 0, d[w].length)); x.start(); x.join(); eq(o[0].getWidth(), 400 + w * 8); }
            byte[] z = d[1].clone(); Arrays.fill(z, 40, z.length, (byte) 0x55); eq(BitmapFactory.decodeByteArray(z, 0, z.length), null);
        });
        s.test("photos that come back", () -> {
            // pixels of a photo may go while nobody looks (TINYDROID_PHOTOS=0: at once), and are made of the file again: the same ones, unless somebody has changed them
            Bitmap b = soft(640, 480); for (int i = 0; i < 3000; i++) b.setPixel(i * 37 % 640, i * 91 % 480, 0xff000000 | i * 7919); byte[] d = pack(b, Bitmap.CompressFormat.JPEG, 90); List<Bitmap> l = new ArrayList<>(); List<int[]> was = new ArrayList<>();
            for (int i = 0; i < 5; i++) { BitmapFactory.Options o = new BitmapFactory.Options(); if (i == 1) o.inSampleSize = 2; if (i == 2) o.inPreferredConfig = Bitmap.Config.RGB_565; if (i == 3) { o.inScaled = true; o.inDensity = 200; o.inTargetDensity = 130; } o.inMutable = i > 2; l.add(BitmapFactory.decodeByteArray(d, 0, d.length, o)); }
            l.add(ImageDecoder.decodeBitmap(ImageDecoder.createSource(ByteBuffer.wrap(d)), (h, i, x) -> h.setAllocator(ImageDecoder.ALLOCATOR_SOFTWARE))); l.add(ImageDecoder.decodeBitmap(ImageDecoder.createSource(ByteBuffer.wrap(d)), (h, i, x) -> { h.setAllocator(ImageDecoder.ALLOCATOR_SOFTWARE); h.setTargetSize(300, 225); }));
            for (Bitmap x : l) { int[] q = new int[x.getWidth() * x.getHeight()]; x.getPixels(q, 0, x.getWidth(), 0, 0, x.getWidth(), x.getHeight()); was.add(q); }
            for (int r = 0; r < 3; r++) {
                Thread.sleep(150);
                for (int i = 0; i < l.size(); i++) { Bitmap x = l.get(i); int n = x.getAllocationByteCount(); int[] q = new int[was.get(i).length]; x.getPixels(q, 0, x.getWidth(), 0, 0, x.getWidth(), x.getHeight()); eq(i + " " + Arrays.equals(q, was.get(i)), i + " true"); eq(n, x.getAllocationByteCount()); }
                // drawn over, and one pixel: that stays
                Bitmap x = l.get(3); new Canvas(x).drawRect(9, 9, 60, 60 + r * 9, new Paint()); x.getPixels(was.get(3), 0, x.getWidth(), 0, 0, x.getWidth(), x.getHeight()); eq(x.getPixel(30, 30), 0xff000000);
                l.get(4).setPixel(7, 8 + r, R); was.get(4)[(8 + r) * l.get(4).getWidth() + 7] = R;
            }
            // recycled while its pixels are away
            Thread.sleep(150); l.get(0).recycle(); eq(l.get(0).isRecycled(), true); eq(l.get(1).copy(Bitmap.Config.ARGB_8888, false).sameAs(l.get(1)), true);
        });
        s.test("big work side by side", () -> {
            byte[] d = new byte[700000]; new Random(5).nextBytes(d); for (int i = 0; i < d.length; i++) d[i] &= 31;
            java.security.MessageDigest one = java.security.MessageDigest.getInstance("SHA-256"); for (int i = 0; i < d.length; i += 1000) one.update(d, i, Math.min(1000, d.length - i)); byte[] want = one.digest();
            Bitmap b = soft(600, 500); b.setHasAlpha(false); byte[] png = pack(b, Bitmap.CompressFormat.PNG, 100); File f = new File(s.getCacheDir(), "large.png"); try (OutputStream o = new FileOutputStream(f)) { o.write(png); }
            Throwable[] bad = { null }; Thread[] t = new Thread[5];
            for (int i = 0; i < t.length; i++) { int me = i; t[i] = new Thread(() -> { try { for (int r = 0; r < 5; r++) switch ((me + r) % 5) {
                case 0: { eq(Arrays.equals(java.security.MessageDigest.getInstance("SHA-256").digest(d), want), true); javax.crypto.Mac m = javax.crypto.Mac.getInstance("HmacSHA1"), n = javax.crypto.Mac.getInstance("HmacSHA1"); javax.crypto.SecretKey k = new javax.crypto.spec.SecretKeySpec(want, "HmacSHA1"); m.init(k); n.init(k); for (int i2 = 0; i2 < 700; i2++) n.update(d, i2 * 1000, 1000); eq(Arrays.equals(m.doFinal(d), n.doFinal()), true); break; }
                case 1: { java.util.zip.Deflater z = new java.util.zip.Deflater(); z.setInput(d); z.finish(); byte[] o = new byte[d.length], q = new byte[d.length + 1]; int n = 0, k; while (!z.finished()) n += z.deflate(o, n, Math.min(5000, o.length - n)); z.end(); java.util.zip.Inflater y = new java.util.zip.Inflater(); y.setInput(o, 0, n); k = 0; while (!y.finished()) k += y.inflate(q, k, q.length - k); y.end(); eq(k, d.length); eq(Arrays.equals(Arrays.copyOf(q, k), d), true); break; }
                case 2: for (String w : new String[] { "AES/CBC/PKCS5Padding", "AES/CTR/NoPadding", "AES/GCM/NoPadding" }) {
                    javax.crypto.Cipher c = javax.crypto.Cipher.getInstance(w); javax.crypto.SecretKey k = new javax.crypto.spec.SecretKeySpec(want, 0, 16, "AES"); java.security.spec.AlgorithmParameterSpec v = w.contains("GCM") ? new javax.crypto.spec.GCMParameterSpec(128, want, 0, 12) : new javax.crypto.spec.IvParameterSpec(want, 0, 16);
                    c.init(1, k, v); byte[] e = c.doFinal(d, 0, 100003); c.init(2, k, v); eq(Arrays.equals(c.doFinal(e), Arrays.copyOf(d, 100003)), true); if (w.contains("GCM")) { e[5]++; c.init(2, k, v); try { c.doFinal(e); eq("read", "refused"); } catch (javax.crypto.AEADBadTagException x) { } } } break;
                case 3: { eq(Arrays.equals(pack(b, Bitmap.CompressFormat.PNG, 100), png), true); Bitmap c = b.copy(Bitmap.Config.RGB_565, true); near(c.getPixel(300, 250), b.getPixel(300, 250), 8); eq(c.copy(Bitmap.Config.ARGB_8888, false).getPixel(9, 9), c.getPixel(9, 9)); break; }
                case 4: {
                    BitmapRegionDecoder x = BitmapRegionDecoder.newInstance(png, 0, png.length, false); BitmapFactory.Options o = new BitmapFactory.Options(); for (int q = 0; q < 4; q++) { Bitmap p = x.decodeRegion(new Rect(q * 100, 50, q * 100 + 80, 90), o); eq(p.getWidth() + "x" + p.getHeight(), "80x40"); eq(p.getPixel(10, 10), b.getPixel(q * 100 + 10, 60)); } x.recycle();
                    Bitmap p = ImageDecoder.decodeBitmap(ImageDecoder.createSource(f), (h, i3, src) -> { h.setAllocator(ImageDecoder.ALLOCATOR_SOFTWARE); h.setCrop(new Rect(100, 20, 300, 220)); }); eq(p.getWidth() + "x" + p.getHeight(), "200x200"); eq(p.getPixel(50, 60), b.getPixel(150, 80)); break; }
            } } catch (Throwable e) { bad[0] = e; } }); t[i].start(); }
            for (Thread x : t) x.join(); if (bad[0] != null) throw new AssertionError(bad[0]);
        });
        s.test("photos held differently", () -> {
            // red, green over blue, white
            Bitmap b = Bitmap.createBitmap(64, 32, Bitmap.Config.ARGB_8888); Canvas c = new Canvas(b); Paint p = new Paint(); int[] q = { R, G, B, W }; for (int i = 0; i < 4; i++) { p.setColor(q[i]); c.drawRect(i % 2 * 32, i / 2 * 16, i % 2 * 32 + 32, i / 2 * 16 + 16, p); }
            File f = new File(s.getCacheDir(), "photo.jpg"); try (OutputStream o = new FileOutputStream(f)) { eq(b.compress(Bitmap.CompressFormat.JPEG, 95, o), true); }
            int[] left = { R, G, W, B, R, B, W, G }, right = { G, R, B, W, B, R, G, W };
            for (int k = 1; k <= 8; k++) {
                android.media.ExifInterface e = new android.media.ExifInterface(f.getPath()); e.setAttribute(android.media.ExifInterface.TAG_ORIENTATION, "" + k); e.saveAttributes(); eq(new android.media.ExifInterface(f.getPath()).getAttributeInt(android.media.ExifInterface.TAG_ORIENTATION, 0), k);
                android.util.Size z = k < 5 ? new android.util.Size(64, 32) : new android.util.Size(32, 64); android.util.Size[] told = { null };
                Bitmap d = ImageDecoder.decodeBitmap(ImageDecoder.createSource(f), (x, i, r) -> { told[0] = i.getSize(); eq(i.isAnimated(), false); x.setMutableRequired(true); }); eq(told[0], z); eq(new android.util.Size(d.getWidth(), d.getHeight()), z);
                near(d.getPixel(3, 3), left[k - 1], 12); near(d.getPixel(d.getWidth() - 4, 3), right[k - 1], 12);
                eq(BitmapFactory.decodeFile(f.getPath()).getWidth(), 64);
            }
            f.delete();
        });
        s.test("moving pictures", () -> {
            for (String g : new String[] { ONCE, TWICE }) {
                AnimatedImageDrawable a = (AnimatedImageDrawable) ImageDecoder.decodeDrawable(source(g)); boolean two = g == TWICE; eq(a.getIntrinsicWidth() + "x" + a.getIntrinsicHeight(), "8x6"); eq(a.getRepeatCount(), two ? 1 : 0); eq(a.isRunning(), false);
                CountDownLatch l = new CountDownLatch(2); a.registerAnimationCallback(new Animatable2.AnimationCallback() { public void onAnimationStart(Drawable d) { l.countDown(); } public void onAnimationEnd(Drawable d) { l.countDown(); } });
                a.start(); eq(a.isRunning(), true); long t = SystemClock.uptimeMillis(); eq(watch(a, 3, 3, 5000), two ? Arrays.asList(R, G, B, R, G, B) : Arrays.asList(R, G, B)); t = SystemClock.uptimeMillis() - t; if (t < (two ? 350 : 170)) throw new AssertionError("over after " + t + " ms"); eq(l.await(2, TimeUnit.SECONDS), true);
            }
            AnimatedImageDrawable a = (AnimatedImageDrawable) ImageDecoder.decodeDrawable(source(WEBP), (d, i, x) -> { eq(i.isAnimated(), true); d.setTargetSize(32, 24); d.setPostProcessor(c -> { Paint p = new Paint(); p.setColor(G); c.drawRect(0, 0, 8, 8, p); return PixelFormat.UNKNOWN; }); });
            eq(a.getIntrinsicWidth() + "x" + a.getIntrinsicHeight(), "32x24"); a.setRepeatCount(0); a.start(); eq(watch(a, 20, 20, 5000), Arrays.asList(0xfffe0000, B)); a.setRepeatCount(AnimatedImageDrawable.REPEAT_INFINITE); a.start(); eq(watch(a, 2, 2, 300), Arrays.asList(G)); eq(a.isRunning(), true); a.stop(); eq(a.isRunning(), false);
            // in a view it goes on by itself
            AnimatedImageDrawable v = (AnimatedImageDrawable) ImageDecoder.decodeDrawable(source(ONCE)); CountDownLatch l = new CountDownLatch(1); android.widget.ImageView[] w = { null };
            s.runOnUiThread(() -> { w[0] = new android.widget.ImageView(s); w[0].setImageDrawable(v); s.addContentView(w[0], new android.view.ViewGroup.LayoutParams(80, 60)); v.registerAnimationCallback(new Animatable2.AnimationCallback() { public void onAnimationEnd(Drawable d) { l.countDown(); } }); v.start(); });
            eq(l.await(5, TimeUnit.SECONDS), true); s.runOnUiThread(() -> ((android.view.ViewGroup) w[0].getParent()).removeView(w[0]));
            byte[] d = Base64.decode(ONCE, 0); Movie m = Movie.decodeByteArray(d, 0, d.length); eq(m.width() + "x" + m.height() + " " + m.duration(), "8x6 180"); Bitmap b = Bitmap.createBitmap(10, 10, Bitmap.Config.ARGB_8888);
            for (int[] k : new int[][] { { 0, R }, { 39, R }, { 50, G }, { 120, B }, { 10, R }, { 9999, B } }) { m.setTime(k[0]); m.draw(new Canvas(b), 1, 2); eq(b.getPixel(4, 5), k[1]); } eq(Movie.decodeStream(new ByteArrayInputStream(d)).duration(), 180); eq(Movie.decodeByteArray(new byte[20], 0, 20), null);
        });
        // a Paint compares numbers to see that a shader or filter has changed: what comes next must not have the number of what it still has
        s.test("RenderScript", () -> {
            android.renderscript.RenderScript rs = android.renderscript.RenderScript.create(s); Bitmap b = Bitmap.createBitmap(60, 40, Bitmap.Config.ARGB_8888); b.eraseColor(0xff204060); for (int y = 0; y < 40; y++) for (int x = 30; x < 60; x++) b.setPixel(x, y, 0xffffffff);
            android.renderscript.Allocation in = android.renderscript.Allocation.createFromBitmap(rs, b), out = android.renderscript.Allocation.createTyped(rs, in.getType()); Bitmap o = Bitmap.createBitmap(60, 40, Bitmap.Config.ARGB_8888);
            android.renderscript.ScriptIntrinsicBlur k = android.renderscript.ScriptIntrinsicBlur.create(rs, android.renderscript.Element.U8_4(rs)); k.setRadius(8); k.setInput(in); k.forEach(out); out.copyTo(o);
            eq(o.getPixel(5, 20), 0xff204060); eq(o.getPixel(55, 20), 0xffffffff); int m = o.getPixel(30, 20) & 255; eq(m > 150 && m < 200, true); for (int x = 1; x < 60; x++) eq((o.getPixel(x, 7) & 255) >= (o.getPixel(x - 1, 7) & 255), true);
            android.renderscript.ScriptIntrinsicColorMatrix g = android.renderscript.ScriptIntrinsicColorMatrix.create(rs, android.renderscript.Element.U8_4(rs)); g.setGreyscale(); g.forEach(in, out); out.copyTo(o); int c = o.getPixel(3, 3); eq((c & 255) == (c >> 8 & 255) && (c & 255) == (c >> 16 & 255), true);
            android.renderscript.Allocation n = android.renderscript.Allocation.createSized(rs, android.renderscript.Element.I32(rs), 256); android.renderscript.ScriptIntrinsicHistogram h = android.renderscript.ScriptIntrinsicHistogram.create(rs, android.renderscript.Element.U8_4(rs)); h.setOutput(n); h.forEach_Dot(in); int[] v = new int[256]; n.copyTo(v); eq(v[255], 1200); int all = 0; for (int x : v) all += x; eq(all, 2400);
            byte[] p = new byte[60 * 40 * 4]; in.copyTo(p); eq(p[0] + " " + p[1] + " " + p[2] + " " + p[3], "32 64 96 -1"); in.copyFrom(new byte[p.length]); in.copyTo(p); eq(p[2], (byte) 0); rs.destroy();
        });
        s.test("a gradient that moves", () -> {
            Bitmap b = Bitmap.createBitmap(64, 1, Bitmap.Config.ARGB_8888); Canvas c = new Canvas(b); Paint p = new Paint(); Matrix m = new Matrix();
            LinearGradient g = new LinearGradient(0, 0, 1, 0, 0xffff0000, 0xff0000ff, Shader.TileMode.CLAMP); p.setShader(g);
            for (int i = 1; i < 60; i++) { m.setTranslate(i, 0); g.setLocalMatrix(m); c.drawRect(0, 0, 64, 1, p); eq(Integer.toHexString(b.getPixel(i - 1, 0)) + " " + Integer.toHexString(b.getPixel(i + 1, 0)), "ffff0000 ff0000ff"); }
            p.setShader(null); p.setColor(-1);
            for (int i = 1; i < 60; i++) { p.setColorFilter(new PorterDuffColorFilter(0xff000000 | i, PorterDuff.Mode.SRC_IN)); if (i % 20 == 0) System.gc(); c.drawRect(0, 0, 64, 1, p); eq(b.getPixel(5, 0), 0xff000000 | i); }
        });
        s.test("drawn over", () -> {
            byte[] d = pack(soft(20, 20), Bitmap.CompressFormat.PNG, 100);
            Bitmap b = ImageDecoder.decodeBitmap(ImageDecoder.createSource(ByteBuffer.wrap(d)), (x, i, q) -> { x.setAllocator(ImageDecoder.ALLOCATOR_SOFTWARE); x.setCrop(new Rect(5, 5, 15, 17)); x.setPostProcessor(c -> { eq(c.getWidth() + "x" + c.getHeight(), "10x12"); Paint p = new Paint(); p.setXfermode(new PorterDuffXfermode(PorterDuff.Mode.CLEAR)); c.drawRect(0, 0, 3, 3, p); return PixelFormat.TRANSLUCENT; }); });
            eq(b.getPixel(1, 1), 0); eq(b.getPixel(4, 4), soft(20, 20).getPixel(9, 9)); eq(b.hasAlpha(), true); eq(b.getWidth() + "x" + b.getHeight(), "10x12");
            try { ImageDecoder.decodeBitmap(ImageDecoder.createSource(ByteBuffer.wrap(d)), (x, i, q) -> x.setPostProcessor(c -> { throw new IllegalStateException("ouch"); })); throw new AssertionError("the exception is gone"); } catch (IllegalStateException e) { eq(e.getMessage(), "ouch"); }
        });
        s.test("parts of pictures", () -> {
            Bitmap b = soft(64, 48); byte[] d = pack(b, Bitmap.CompressFormat.PNG, 100);
            BitmapRegionDecoder[] l = { BitmapRegionDecoder.newInstance(d, 0, d.length, false), BitmapRegionDecoder.newInstance(new ByteArrayInputStream(d), false) };
            for (BitmapRegionDecoder r : l) {
                eq(r.getWidth() + "x" + r.getHeight(), "64x48"); Bitmap c = r.decodeRegion(new Rect(10, 8, 30, 33), null); eq(c.sameAs(Bitmap.createBitmap(b, 10, 8, 20, 25)), true);
                BitmapFactory.Options o = new BitmapFactory.Options(); o.inSampleSize = 2; c = r.decodeRegion(new Rect(32, 24, 64, 48), o); eq(c.getWidth() + "x" + c.getHeight() + " " + o.outMimeType, "16x12 image/png"); near(c.getPixel(8, 6), b.getPixel(48, 36), 4);
                o.inBitmap = Bitmap.createBitmap(16, 12, Bitmap.Config.ARGB_8888); eq(r.decodeRegion(new Rect(0, 0, 32, 24), o) == o.inBitmap, true); near(o.inBitmap.getPixel(3, 4), b.getPixel(6, 8), 4); r.recycle(); eq(r.isRecycled(), true);
            }
            try { BitmapRegionDecoder.newInstance(new byte[40], 0, 40, false); throw new AssertionError("not a picture"); } catch (IOException e) { }
        });
        s.test("pictures in parcels", () -> {
            for (boolean free : new boolean[] { true, false }) {
                Bitmap b = soft(12, 9).copy(Bitmap.Config.ARGB_8888, free); b.setDensity(240); Bundle k = new Bundle(); k.putString("a", "before"); k.putParcelable("b", b); k.putParcelable("c", new android.content.Intent("x").putExtra("again", b)); k.putInt("d", 7);
                Parcel p = Parcel.obtain(); p.writeInt(5); p.writeBundle(k); p.writeInt(6); p.setDataPosition(0); eq(p.readInt(), 5); Bundle q = p.readBundle(Bitmaps.class.getClassLoader()); eq(p.readInt(), 6); p.recycle();
                Bitmap c = q.getParcelable("b"), e = ((android.content.Intent) q.getParcelable("c")).getParcelableExtra("again"); eq(q.getString("a") + q.getInt("d"), "before7"); eq(c.sameAs(b), true); eq(e.sameAs(b), true); eq(c.getDensity(), 240); eq(c.isMutable(), free);
                if (free) { c.setPixel(0, 0, W); eq(b.getPixel(0, 0), 0xff00005a); eq(e.getPixel(0, 0), 0xff00005a); }
            }
            Bitmap b = soft(5, 5), c = (Bitmap) Bitmap.class.getMethod("createAshmemBitmap").invoke(b); eq(c.sameAs(b), true); eq(c.isMutable(), false);
        });
        s.test("effects of lines", () -> {
            Bitmap b = Bitmap.createBitmap(60, 20, Bitmap.Config.ARGB_8888); Canvas c = new Canvas(b); Paint p = new Paint(); p.setStyle(Paint.Style.STROKE); Path t = new Path(); t.addRect(0, -2, 3, 2, Path.Direction.CW); Path l = new Path(); l.moveTo(0, 10); l.lineTo(60, 10);
            p.setPathEffect(new PathDashPathEffect(t, 10, 0, PathDashPathEffect.Style.ROTATE)); c.drawPath(l, p); for (int x = 0; x < 60; x++) eq(b.getPixel(x, 10) != 0, x % 10 < 3); eq(b.getPixel(1, 13), 0); eq(b.getPixel(1, 11) != 0, true);
            // a corner that is cut keeps its place empty; one inside of the other; both next to each other
            Path z = new Path(); z.moveTo(5, 18); z.lineTo(30, 3); z.lineTo(55, 18); for (PathEffect e : new PathEffect[] { null, new CornerPathEffect(12), new ComposePathEffect(new CornerPathEffect(12), new DiscretePathEffect(9, 0)), new SumPathEffect(new CornerPathEffect(12), new DashPathEffect(new float[] { 1, 99 }, 0)) }) { b.eraseColor(0); p.setPathEffect(e); p.setStrokeWidth(2); c.drawPath(z, p); eq(b.getPixel(30, 2) != 0, e == null); eq(b.getPixel(10, 15) != 0, true); eq(b.getPixel(50, 15) != 0, true); }
            b.eraseColor(0); p.setPathEffect(null); p.setStyle(Paint.Style.FILL); c.drawDoubleRoundRect(new RectF(0, 0, 40, 20), new float[] { 8, 8, 0, 0, 0, 0, 8, 8 }, new RectF(10, 5, 30, 15), new float[8], p); eq(b.getPixel(0, 0), 0); eq(b.getPixel(39, 0) != 0, true); eq(b.getPixel(20, 10), 0); eq(b.getPixel(5, 10) != 0, true);
        });
        s.test("pictures bent", () -> {
            Bitmap k = Bitmap.createBitmap(4, 2, Bitmap.Config.ARGB_8888); for (int x = 0; x < 4; x++) { k.setPixel(x, 0, x < 2 ? R : G); k.setPixel(x, 1, x < 2 ? B : W); } Bitmap b = Bitmap.createBitmap(40, 40, Bitmap.Config.ARGB_8888); Canvas c = new Canvas(b); Paint p = new Paint();
            // upside down, and twice as high on the right
            c.drawBitmapMesh(k, 2, 1, new float[] { 0, 20, 20, 20, 40, 20, 0, 0, 20, 0, 40, -20 }, 0, null, 0, p); eq(b.getPixel(5, 16), R); eq(b.getPixel(5, 4), B); near(b.getPixel(38, 10), G, 12); for (int x = 0; x < 40; x++) for (int y = 0; y < 20; y++) if (b.getPixel(x, y) == 0) throw new AssertionError("a hole at " + x + ", " + y);
            b.eraseColor(0); p.setShader(new BitmapShader(k, Shader.TileMode.CLAMP, Shader.TileMode.CLAMP)); c.drawVertices(Canvas.VertexMode.TRIANGLE_STRIP, 8, new float[] { 0, 0, 40, 0, 0, 40, 40, 40 }, 0, new float[] { 0, 0, 4, 0, 0, 2, 4, 2 }, 0, null, 0, null, 0, 0, p); eq(b.getPixel(3, 3), R); eq(b.getPixel(36, 3), G); eq(b.getPixel(3, 36), B); eq(b.getPixel(36, 36), W);
            b.eraseColor(0); p.setShader(null); c.drawVertices(Canvas.VertexMode.TRIANGLES, 8, new float[] { 0, 0, 40, 0, 0, 40, 40, 40 }, 0, null, 0, new int[] { G, G, G, G }, 0, new short[] { 0, 1, 2 }, 0, 3, p); eq(b.getPixel(3, 3), G); eq(b.getPixel(36, 36), 0);
        });
        s.test("a matrix and its opposite", () -> {
            Matrix m = new Matrix(), i = new Matrix(); m.setScale(2, 4); m.postTranslate(10, 20); String was = m.toShortString(); eq(m.invert(i), true); eq(m.toShortString(), was);
            float[] p = { 10, 20, 12, 24 }; i.mapPoints(p); eq(Arrays.toString(p), "[0.0, 0.0, 1.0, 1.0]"); eq(m.invert(m), true); eq(m, i); eq(new Matrix().setRectToRect(new RectF(), new RectF(0, 0, 1, 1), Matrix.ScaleToFit.FILL), false);
            m.setScale(0, 1); was = i.toShortString(); eq(m.invert(i), false); eq(i.toShortString(), was);
        });
        s.test("numbers in object streams", () -> {
            float[] f = new float[700]; double[] d = new double[500]; for (int i = 0; i < f.length; i++) f[i] = i * 1.37f - 100; for (int i = 0; i < d.length; i++) d[i] = Math.sqrt(i) * (i % 2 * 2 - 1); f[3] = Float.NaN; f[4] = -0f; d[5] = Double.NEGATIVE_INFINITY; d[6] = Double.NaN;
            ByteArrayOutputStream o = new ByteArrayOutputStream(); try (ObjectOutputStream x = new ObjectOutputStream(o)) { x.writeObject(f); x.writeObject(d); x.writeFloat(2.5f); }
            try (ObjectInputStream x = new ObjectInputStream(new ByteArrayInputStream(o.toByteArray()))) { eq(Arrays.equals((float[]) x.readObject(), f), true); eq(Arrays.equals((double[]) x.readObject(), d), true); eq(x.readFloat(), 2.5f); }
        });
    }
}
