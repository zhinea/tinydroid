package id.tinydroid.suite;

import android.content.*;
import android.content.res.Configuration;
import android.content.res.loader.*;
import android.media.*;
import android.net.*;
import android.os.ParcelFileDescriptor;
import android.system.*;
import java.io.*;
import java.lang.invoke.*;
import java.net.InetSocketAddress;
import java.nio.*;
import java.nio.channels.*;
import java.util.Arrays;
import java.util.concurrent.*;

/** Parts of the platform that apps with native libraries rely on. */
class Parts {
    static void eq(Object a, Object b) { Suite.eq(a, b); }
    public static class Tunnel extends VpnService { }
    public static class Widget extends android.appwidget.AppWidgetProvider { }
    static class Held { long n; }
    static String join(byte a, char b, long c, double d, Object e) { return "" + a + b + c + d + e; }
    @Override public String toString() { return "own"; }
    static int tunnels(Suite s) { ConnectivityManager c = s.getSystemService(ConnectivityManager.class); int n = 0; for (Network w : c.getAllNetworks()) if (c.getNetworkCapabilities(w).hasTransport(NetworkCapabilities.TRANSPORT_VPN)) { n++; eq(c.getLinkProperties(w).getInterfaceName(), "tun0"); } return n; }
    /** A table that gives one colour another value, as libraries for colours of the user's choice make them at run time */
    static byte[] table(int id, int color) {
        int type = id >> 16 & 255, entry = id & 65535; String[] types = new String[type]; Arrays.fill(types, "color");
        byte[] global = pool(), t = pool(types), k = pool("other");
        ByteBuffer spec = le(16 + 4 * (entry + 1)); spec.putInt(0x100202).putInt(spec.capacity()).putInt(type).putInt(entry + 1);
        int start = 84 + 4 * (entry + 1); ByteBuffer of = le(start + 16); of.putInt(0x540201).putInt(of.capacity()).putInt(type).putInt(entry + 1).putInt(start).putInt(64); of.position(84); for (int i = 0; i < entry; i++) of.putInt(-1); of.putInt(0).putInt(8).putInt(0).putInt(0x1d000008).putInt(color);
        int size = 288 + t.length + k.length + spec.capacity() + of.capacity();
        ByteBuffer o = le(12 + global.length + size); o.putInt(0xc0002).putInt(o.capacity()).putInt(1).put(global).putInt(0x1200200).putInt(size).putInt(id >>> 24); int name = o.position(); for (char c : "id.tinydroid.suite".toCharArray()) o.putChar(c); o.position(name + 256);
        o.putInt(288).putInt(type).putInt(288 + t.length).putInt(1).putInt(0).put(t).put(k).put(spec.array()).put(of.array()); return o.array();
    }
    static ByteBuffer le(int n) { return ByteBuffer.allocate(n).order(ByteOrder.LITTLE_ENDIAN); }
    static byte[] pool(String... l) {
        ByteBuffer d = le(256); int[] at = new int[l.length]; for (int i = 0; i < l.length; i++) { at[i] = d.position(); d.put((byte) l[i].length()).put((byte) l[i].length()).put(l[i].getBytes()).put((byte) 0); } while (d.position() % 4 != 0) d.put((byte) 0);
        int start = 28 + 4 * l.length; ByteBuffer o = le(start + d.position()); o.putInt(0x1c0001).putInt(o.capacity()).putInt(l.length).putInt(0).putInt(0x100).putInt(start).putInt(0); for (int x : at) o.putInt(x); o.put(d.array(), 0, d.position()); return o.array();
    }
    static native int children(); static native int childrenElsewhere(); static native int program(); static native int terminal(); static native int files(int a, int b); static native int muxer(int fd); static native int platform();
    /** Everything that is in a film: a line for each track, and one for each sample in it */
    static String film(MediaExtractor e) {
        StringBuilder o = new StringBuilder(); ByteBuffer b = ByteBuffer.allocateDirect(1 << 18);
        for (int t = 0; t < e.getTrackCount(); t++) {
            MediaFormat f = e.getTrackFormat(t); o.append(f.getString(MediaFormat.KEY_MIME)).append(f.containsKey(MediaFormat.KEY_WIDTH) ? " " + f.getInteger(MediaFormat.KEY_WIDTH) + "x" + f.getInteger(MediaFormat.KEY_HEIGHT) : " " + f.getInteger(MediaFormat.KEY_SAMPLE_RATE) + " " + f.getInteger(MediaFormat.KEY_CHANNEL_COUNT));
            for (int k = 0; k < 2; k++) if (f.containsKey("csd-" + k)) o.append(' ').append(f.getByteBuffer("csd-" + k)); o.append('\n');
            e.selectTrack(t); e.seekTo(0, MediaExtractor.SEEK_TO_PREVIOUS_SYNC); long first = -1;
            for (int n; (n = e.readSampleData(b, 0)) >= 0; e.advance()) { if (first < 0) first = e.getSampleTime(); int sum = 0; for (int i = 0; i < n; i++) sum = sum * 31 + b.get(i); o.append((e.getSampleTime() + 500) / 1000).append(' ').append(n).append(' ').append(sum).append(' ').append(e.getSampleFlags()).append('\n'); }
            e.unselectTrack(t);
        }
        return o.toString();
    }
    /** Writes all of that into another file. */
    static File copy(Suite s, MediaExtractor e, int format, int turned) throws IOException {
        File f = new File(s.getFilesDir(), "copy." + format); MediaMuxer m = new MediaMuxer(f.getPath(), format); m.setOrientationHint(turned); m.setLocation(-6.2f, 106.8f);
        int n = e.getTrackCount(); for (int t = 0; t < n; t++) { m.addTrack(e.getTrackFormat(t)); e.selectTrack(t); } e.seekTo(0, MediaExtractor.SEEK_TO_PREVIOUS_SYNC); m.start();
        ByteBuffer b = ByteBuffer.allocateDirect(1 << 18); MediaCodec.BufferInfo i = new MediaCodec.BufferInfo();
        for (int k; (k = e.readSampleData(b, 100)) >= 0; e.advance()) { i.set(100, k, e.getSampleTime(), e.getSampleFlags()); m.writeSampleData(e.getSampleTrackIndex(), b, i); }
        for (int t = 0; t < n; t++) e.unselectTrack(t); m.stop(); m.release(); return f;
    }
    static MediaExtractor open(Suite s, int raw) throws IOException { MediaExtractor e = new MediaExtractor(); try (android.content.res.AssetFileDescriptor a = s.getResources().openRawResourceFd(raw)) { e.setDataSource(a.getFileDescriptor(), a.getStartOffset(), a.getLength()); } return e; }
    /** A program without a linker that says "ok" and ends with 5; type 2: it lies at a fixed address, 3: anywhere, but not from 0 on */
    static byte[] alone(int type) {
        long at = type == 2 ? 0x400000 : 0x10000; int[] code = { 0xd2800808, 0xd2800020, 0x100000c1, 0xd2800042, 0xd4000001, 0xd28000a0, 0xd2800ba8, 0xd4000001 }; ByteBuffer b = le(120 + 34);
        b.putInt(0x464c457f).putInt(0x10102).putLong(0).putShort((short) type).putShort((short) 183).putInt(1).putLong(at + 120).putLong(64).putLong(0).putInt(0).putShort((short) 64).putShort((short) 56).putShort((short) 1).putShort((short) 64).putInt(0);
        b.putInt(1).putInt(5).putLong(0).putLong(at).putLong(at).putLong(b.capacity()).putLong(b.capacity()).putLong(4096); for (int x : code) b.putInt(x); return b.put((byte) 'o').put((byte) 'k').array();
    }
    static void handles() throws Throwable {
        MethodHandles.Lookup l = MethodHandles.lookup(); MethodType tt = MethodType.methodType(String.class);
        MethodHandle join = l.findStatic(Parts.class, "join", MethodType.methodType(String.class, byte.class, char.class, long.class, double.class, Object.class)), up = l.findVirtual(Object.class, "toString", tt), size = l.findVirtual(java.util.List.class, "size", MethodType.methodType(int.class));
        Object[] a = { (byte) -3, 'x', 1L << 40, 0.5, "o" }; eq(join.invokeWithArguments(a), "-3x10995116277760.5o"); eq(join.invokeWithArguments((byte) 1, 'y', 7L, 2.0, null), "1y72.0null"); try { join.invokeWithArguments(1L, 'x', 1L, 0.5, "o"); eq(1, 2); } catch (ClassCastException e) { }
        eq(up.invokeWithArguments(12), "12"); eq(size.invokeWithArguments((Object) Arrays.asList(1, 2, 3)), 3); try { size.invokeWithArguments((Object) null); eq(1, 2); } catch (NullPointerException e) { }
        eq(MethodHandles.insertArguments(join, 0, (byte) 9, 'z').invokeWithArguments(5L, 1.5, 'c'), "9z51.5c"); eq(MethodHandles.filterReturnValue(join, l.findVirtual(String.class, "trim", tt)).asSpreader(Object[].class, 5).invokeWithArguments((Object) a), "-3x10995116277760.5o");
        eq(l.findStatic(String.class, "format", MethodType.methodType(String.class, String.class, Object[].class)).invokeWithArguments("%s-%s", new Object[] { 1, "b" }), "1-b"); eq(l.findConstructor(StringBuilder.class, MethodType.methodType(void.class, String.class)).invokeWithArguments("fresh").toString(), "fresh");
        int[] box = { 4 }; MethodHandles.arrayElementSetter(int[].class).invokeWithArguments(box, 0, 6); eq(MethodHandles.arrayElementGetter(int[].class).invokeWithArguments(box, 0), 6);
        MethodHandle put = l.findSetter(Held.class, "n", long.class), get = l.findGetter(Held.class, "n", long.class); Held h = new Held(); put.invokeWithArguments(h, 8L); eq(get.invokeWithArguments(h), 8L); eq(l.findSpecial(Object.class, "toString", tt, Parts.class).invokeWithArguments(new Parts()).toString().startsWith("id.tinydroid"), true);
        MethodHandle bad = l.findStatic(Integer.class, "parseInt", MethodType.methodType(int.class, String.class)); eq(MethodHandles.catchException(bad, NumberFormatException.class, MethodHandles.dropArguments(MethodHandles.constant(int.class, -1), 0, NumberFormatException.class)).invokeWithArguments("x"), -1); try { bad.invokeWithArguments("x"); eq(1, 2); } catch (NumberFormatException e) { }
        eq(l.revealDirect(size).getName(), "size"); eq(l.revealDirect(get).reflectAs(java.lang.reflect.Field.class, l).getName(), "n"); try { join.asType(MethodType.genericMethodType(3)); eq(1, 2); } catch (WrongMethodTypeException e) { }
    }
    static void all(Suite s) {
        s.test("asynchronous sockets", () -> {
            AsynchronousServerSocketChannel l = AsynchronousServerSocketChannel.open().bind(new InetSocketAddress("127.0.0.1", 0)); Future<AsynchronousSocketChannel> come = l.accept(); AsynchronousSocketChannel a = AsynchronousSocketChannel.open(); a.connect(l.getLocalAddress()).get(5, TimeUnit.SECONDS); AsynchronousSocketChannel b = come.get(5, TimeUnit.SECONDS);
            CompletableFuture<Integer> got = new CompletableFuture<>(); ByteBuffer x = ByteBuffer.allocate(16); b.read(x, "x", new CompletionHandler<Integer, String>() { public void completed(Integer n, String s) { got.complete(n); } public void failed(Throwable t, String s) { got.completeExceptionally(t); } });
            Thread.sleep(20); eq(got.isDone(), false); eq(a.write(ByteBuffer.wrap("halo".getBytes())).get(5, TimeUnit.SECONDS), 4); eq(got.get(5, TimeUnit.SECONDS), 4); eq(new String(x.array(), 0, 4), "halo"); a.close(); x.clear(); eq(b.read(x).get(5, TimeUnit.SECONDS), -1); b.close();
            InetSocketAddress at = (InetSocketAddress) l.getLocalAddress(); l.close(); try { AsynchronousSocketChannel.open().connect(at).get(5, TimeUnit.SECONDS); eq(1, 2); } catch (ExecutionException e) { eq(e.getCause() instanceof IOException, true); }
        });
        s.test("method handles", () -> { try { handles(); } catch (Exception | Error e) { throw e; } catch (Throwable e) { throw new Exception(e); } });
        s.test("nobody may see what is played", () -> { eq(android.media.audiofx.Visualizer.getCaptureSizeRange()[1], 1024); try { new android.media.audiofx.Visualizer(0); eq(1, 2); } catch (RuntimeException e) { eq(e.getMessage().contains("Cannot initialize Visualizer engine"), true); } });
        s.test("films are written", () -> {
            for (int[] k : new int[][] { { R.raw.mp4_stereo, 0 }, { R.raw.hevc_video, 0 }, { R.raw.m4a_titles, 2 }, { R.raw.opus_stereo, 1 }, { R.raw.ogg_stereo, 1 } }) {
                MediaExtractor e = open(s, k[0]); String was = film(e); File f = copy(s, e, k[1], k[0] == R.raw.mp4_stereo ? 90 : 0); e.release();
                MediaExtractor x = new MediaExtractor(); x.setDataSource(f.getPath()); eq(film(x), was); if (k[0] == R.raw.mp4_stereo) eq(x.getTrackFormat(0).containsKey(MediaFormat.KEY_ROTATION) || x.getTrackFormat(1).containsKey(MediaFormat.KEY_ROTATION), true); x.release(); f.renameTo(new File(f.getPath() + "." + k[0]));
            }
            MediaMuxer m = new MediaMuxer(new File(s.getFilesDir(), "x").getPath(), 0); try { m.addTrack(MediaFormat.createAudioFormat("audio/opus", 48000, 2)); eq(1, 2); } catch (IllegalStateException e) { } m.release();
        });
        if (Parts.class.getClassLoader().getResource("lib/arm64-v8a/libchild.so") != null) {
            System.loadLibrary("child"); System.loadLibrary("parts");
            s.test("fonts, configurations, cameras and the log for native code", () -> { for (int k = 0; k < 2; k++) eq(platform(), 0); });
            s.test("programs that native code starts", () -> { for (int k = 0; k < 2; k++) { eq(children(), 20); eq(childrenElsewhere(), 20); } eq(program(), 4); });
            s.test("films that native code writes", () -> { File f = new File(s.getCacheDir(), "f.m4a"); try (ParcelFileDescriptor p = ParcelFileDescriptor.open(f, 0x3c000000)) { eq(muxer(p.getFd()), 7); } MediaExtractor e = new MediaExtractor(); e.setDataSource(f.getPath()); String[] l = film(e).split("\n"); eq(l[0].startsWith("audio/mp4a-latm 44100 2 "), true); eq(l[1].split(" ")[0] + " " + l[2].split(" ")[0] + " " + l.length, "0 23 3"); e.release(); f.delete(); });
            s.test("times and locks of files", () -> { File f = new File(s.getCacheDir(), "lock"); Suite.write(f, "x"); try (FileInputStream a = new FileInputStream(f); FileInputStream b = new FileInputStream(f); ParcelFileDescriptor p = ParcelFileDescriptor.dup(a.getFD()); ParcelFileDescriptor q = ParcelFileDescriptor.dup(b.getFD())) { eq(files(p.getFd(), q.getFd()), 9); } eq(f.lastModified(), 1500000000250L); f.delete(); });
            s.test("a terminal", () -> { for (int k = 0; k < 2; k++) eq(terminal(), 24); });
        }
        s.test("programs without a linker", () -> {
            // (macOS keeps everybody away from the lowest four gigabytes, where those of type 2 want to lie)
            for (int type = Suite.prop("debug.high").isEmpty() ? 2 : 3; type <= 3; type++) { File f = new File(s.getFilesDir(), "own" + type); java.nio.file.Files.write(f.toPath(), alone(type)); eq(f.setExecutable(true), true); Process p = new ProcessBuilder(f.getPath()).start(); eq(new BufferedReader(new InputStreamReader(p.getInputStream())).readLine(), "ok"); eq(p.waitFor(), 5); }
        });
        s.test("resources made at run time", () -> {
            Context c = s.createConfigurationContext(new Configuration()); int was = c.getColor(R.color.test_color);
            for (int k = 0; k < 2; k++) {
                FileDescriptor f = Os.memfd_create("color", 0); byte[] t = table(R.color.test_color, 0xff123456 + k); eq(Os.write(f, t, 0, t.length), t.length);
                ResourcesLoader l = new ResourcesLoader(); try (ParcelFileDescriptor p = ParcelFileDescriptor.dup(f)) { l.addProvider(ResourcesProvider.loadFromTable(p, null)); } Os.close(f);
                c.getResources().addLoaders(l); eq(c.getColor(R.color.test_color), 0xff123456 + k); c.getResources().removeLoaders(l); eq(c.getColor(R.color.test_color), was);
            }
            try (ParcelFileDescriptor p = ParcelFileDescriptor.open(new File(s.getPackageCodePath()), ParcelFileDescriptor.MODE_READ_ONLY)) { ResourcesLoader l = new ResourcesLoader(); l.addProvider(ResourcesProvider.loadFromApk(p)); l.addProvider(ResourcesProvider.empty(new android.content.res.loader.AssetsProvider() { })); c.getResources().addLoaders(l); eq(c.getColor(R.color.test_color), was); }
            try (ParcelFileDescriptor p = ParcelFileDescriptor.open(new File("/proc/self/maps"), ParcelFileDescriptor.MODE_READ_ONLY)) { ResourcesProvider.loadFromTable(p, null); eq(1, 2); } catch (IOException e) { }
        });
        s.test("what the settings allow", () -> {
            android.app.AppOpsManager o = s.getSystemService(android.app.AppOpsManager.class); java.util.function.IntSupplier use = () -> o.unsafeCheckOpNoThrow("android:get_usage_stats", android.os.Process.myUid(), s.getPackageName());
            Intent q = new Intent(s, Phonebook.Request.class).putExtra("i", new Intent("android.settings.USAGE_ACCESS_SETTINGS")), over = new Intent(s, Phonebook.Request.class).putExtra("i", new Intent("android.settings.action.MANAGE_OVERLAY_PERMISSION", Uri.parse("package:" + s.getPackageName())));
            eq(use.getAsInt() == 0, false); eq(Phonebook.ask(s, q, "Allow"), "9 0"); eq(use.getAsInt(), 0); eq(Phonebook.ask(s, q, "Don't allow"), "9 0"); eq(use.getAsInt() == 0, false);
            eq(android.provider.Settings.canDrawOverlays(s), false); eq(Phonebook.ask(s, over, "Allow"), "9 0"); eq(android.provider.Settings.canDrawOverlays(s), true); eq(Phonebook.ask(s, over, "Don't allow"), "9 0"); eq(android.provider.Settings.canDrawOverlays(s), false);
        });
        s.test("widgets of an app, and which WebView there is", () -> {
            android.appwidget.AppWidgetManager m = android.appwidget.AppWidgetManager.getInstance(s); ComponentName me = new ComponentName(s, Widget.class); eq(m.getAppWidgetIds(me).length, 0);
            android.appwidget.AppWidgetProviderInfo i = m.getInstalledProvidersForPackage(s.getPackageName(), null).get(0); eq(i.provider, me); eq(i.minWidth, Math.round(110 * s.getResources().getDisplayMetrics().density)); eq(i.initialLayout, R.layout.widget); eq(i.resizeMode, 3); eq(m.getInstalledProviders().size(), 1);
            // it can be shown in a page, as a list of widgets to choose from does
            FutureTask<String> t = new FutureTask<>(() -> { android.appwidget.AppWidgetHostView v = new android.appwidget.AppWidgetHostView(s); v.setAppWidget(-1, i); android.widget.RemoteViews r = new android.widget.RemoteViews(s.getPackageName(), R.layout.widget); r.setTextViewText(android.R.id.text1, "halo"); v.updateAppWidget(r); return ((android.widget.TextView) v.findViewById(android.R.id.text1)).getText().toString(); }); s.runOnUiThread(t); eq(t.get(), "halo");
            android.content.pm.PackageInfo p = android.webkit.WebView.getCurrentWebViewPackage(); eq(p.packageName, "com.android.webview"); eq(android.webkit.WebSettings.getDefaultUserAgent(s).contains("Chrome/" + p.versionName + " "), true); eq(p.versionCode > 100000, true);
        });
        s.test("a network of an app's own", () -> {
            Intent i = VpnService.prepare(s); eq(i != null, true); eq(new Tunnel().new Builder().addAddress("10.1.2.3", 24).establish(), null);
            Intent q = new Intent(s, Phonebook.Request.class).putExtra("i", i);
            eq(Phonebook.ask(s, q, "Cancel"), "9 0"); eq(VpnService.prepare(s) != null, true); eq(Phonebook.ask(s, q, "OK"), "9 -1"); eq(VpnService.prepare(s), null); eq(tunnels(s), 0);
            try (ParcelFileDescriptor p = new Tunnel().new Builder().setSession("test").setMtu(1400).addAddress("10.1.2.3", 24).addRoute("0.0.0.0", 0).addDnsServer("10.1.2.1").establish()) {
                byte[] b = new byte[1400]; b[0] = 0x45; eq(Os.write(p.getFileDescriptor(), b, 0, 40), 40);
                try { Os.read(p.getFileDescriptor(), b, 0, 1400); eq(1, 2); } catch (ErrnoException e) { eq(e.errno, OsConstants.EAGAIN); }
                StructPollfd f = new StructPollfd(); f.fd = p.getFileDescriptor(); f.events = (short) (OsConstants.POLLIN | OsConstants.POLLOUT); eq(Os.poll(new StructPollfd[] { f }, 0), 1); eq((int) f.revents, OsConstants.POLLOUT); eq(tunnels(s), 1);
            }
            eq(tunnels(s), 0); eq(new Tunnel().protect(new java.net.Socket()), true);
        });
    }
}
