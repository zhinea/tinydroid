package id.tinydroid.suite;

import android.app.Activity;
import android.content.*;
import android.database.*;
import android.database.sqlite.*;
import android.media.*;
import android.opengl.EGL14;
import android.os.Bundle;
import android.util.Log;
import android.widget.*;
import java.io.*;
import java.net.*;
import java.nio.*;
import java.nio.channels.*;
import java.nio.charset.StandardCharsets;
import java.nio.file.*;
import java.security.*;
import java.util.*;
import java.util.concurrent.*;
import java.util.concurrent.atomic.*;
import java.util.concurrent.locks.ReentrantLock;

/** Checks the runtime from the inside. Prints one line per test. */
public class Suite extends Activity {
    interface T { void run() throws Exception; }
    final List<String> out = new ArrayList<>();
    static final BlockingQueue<String> results = new LinkedBlockingQueue<>();
    @Override protected void onActivityResult(int req, int code, Intent data) { results.add(req + " " + code); }
    static void eq(Object a, Object b) { if (!Objects.equals(a, b)) throw new AssertionError("got " + a + ", want " + b); }
    /** Only tests that have one of these words in their names, with --prop debug.only=one,two */
    static final String[] ONLY = prop("debug.only").isEmpty() ? null : prop("debug.only").split(",");
    /** Who has sent this; what comes before it is not looked at */
    static SocketAddress heard(java.nio.channels.DatagramChannel c, String what) throws Exception {
        ByteBuffer b = ByteBuffer.allocate(100);
        for (int i = 0; i < 200; i++) { b.clear(); SocketAddress a = c.receive(b); if (a == null) Thread.sleep(10); else if (new String(b.array(), 0, b.position()).equals(what)) return a; }
        return null;
    }
    static boolean wanted(String n) { if (ONLY == null) return true; for (String o : ONLY) if (n.contains(o)) return true; return false; }
    void test(String n, T t) {
        if (!wanted(n)) return;
        long s = System.nanoTime();
        String r;
        try { t.run(); r = "ok"; } catch (Throwable e) { StringWriter w = new StringWriter(); e.printStackTrace(new PrintWriter(w)); r = "FAILED " + w; }
        String l = n + ": " + r + " (" + (System.nanoTime() - s) / 1000000 + " ms)";
        out.add(l); Log.i("Suite", l);
    }
    @Override protected void onCreate(Bundle b) {
        super.onCreate(b);
        TextView v = new TextView(this); v.setTextSize(11);
        ScrollView s = new ScrollView(this); s.setFitsSystemWindows(true); s.addView(v); setContentView(s);
        if (prop("debug.write").length() > 0) { new Thread(() -> { try { Disk.loop(this); } catch (Exception e) { Log.e("Suite", "loop", e); } }).start(); return; }
        if (prop("debug.page").length() > 0) { String[] p = prop("debug.page").split(","); Letters.page(this, Float.parseFloat(p[0]), Integer.parseInt(p[1])); return; }
        // falls on a thread of its own, with something that cannot be printed (tests/away.sh)
        if (prop("debug.fall").length() > 0) { new Thread(() -> { throw new RuntimeException("falls") { @Override public void printStackTrace(PrintWriter w) { throw new IllegalStateException("not now"); } }; }).start(); return; }
        new Thread(() -> { all(); Rotate.last(this); Log.i("Suite", "done"); runOnUiThread(() -> v.setText(String.join("\n", out))); }, "suite").start();
    }
    @Override protected void onNewIntent(Intent i) { super.onNewIntent(i); if (i.hasExtra("again")) results.add("again"); }
    /** testsrc of ffmpeg, 64 x 48, with B pictures; sizes and times of the pictures in it */
    static final byte[] CLIP = Base64.getDecoder().decode("AAAAAWdNQArsoj2AiAAAAwAIAAADAZB4kSywAAAAAWjvvIAAAAFliIQAJf8RxMnUDv//hsHpeUUoK9Zc69NFeLNRVLEO80jalaiGJFD1SQchm1rcX91Zff354iusgAkTPmwjNHA8qhBnYJUUxtTGoRQMR3eP9FPId8zOykxRikazabzlA3durcugrXhBW5TetE7+uquIERH01MYdjVKA55wat9EKN0vr89VgXSVcSZ0Fy2jobQnPppKsKO3kBNr23s0RXrUorCa/tjSV0tFVsrGWUi8IdZOoYtrOwjKxe2nmQTzQV0uEsZHE8Hn2PKxbGuZv6zhh8ibpxnUkQyItRCbIlr9MzyvC8XE594TWQnLvIQMcvgsppJJnxI+UfKRsA4vdsbkXCEJHNRfvumjBDl2kKopvhBnIXR1fYV3CESv3IvnG5VefZfJdllEKfOx2R+xUSFPuxCfSKA1AdY2YLQoluKRVAqF2ws4ihEMit6yEETIWA5lVCbo9Fi3vGT3YT8MkSrP3fYWZpr4/DEwfhzBipXCemD9dh3mIPhrZgnhXrC8YKqVABr71r6JtBFgkO5+wonShbwAAAAFBmiMYhT8/CM9Hwx9btd/RDheZnAAAAAFBnkFCHv+cgQAAAAEBnmJEEH+ggAAAAAFBmmY0TEMfTfjp0kRjrMRGU91f5V/sku9dL99cwuA9AAAAAUGehEURLD3/nIEAAAABAZ6lRBB/oIEAAAABQZqpNExBB2lI3FGNV9wYmnekA2Y6TlTRAAAAAUGex0UVLD3/nIAAAAABAZ7oRBB/oIA=");
    static final int[] SIZES = { 439, 24, 12, 12, 35, 14, 12, 28, 14, 12 }, TIMES = { 0, 3, 1, 2, 6, 4, 5, 9, 7, 8 };
    static class Db extends SQLiteOpenHelper {
        static int ups;
        Db(Context c, int v) { super(c, "t.db", null, v); }
        public void onCreate(SQLiteDatabase d) { d.execSQL("CREATE TABLE t(id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT UNIQUE NOT NULL, v REAL, b BLOB)"); d.execSQL("CREATE VIRTUAL TABLE f USING fts4(body)"); }
        public void onUpgrade(SQLiteDatabase d, int a, int b) { ups++; d.execSQL("ALTER TABLE t ADD COLUMN extra TEXT DEFAULT 'x'"); }
    }
    static String prop(String k) { try { return (String) Class.forName("android.os.SystemProperties").getMethod("get", String.class, String.class).invoke(null, k, ""); } catch (Exception e) { return ""; } }
    /** What began at that time (System.nanoTime) has had so many ms at most. More where each collection is checked, which takes many times as long as the collection (tests/suite.sh) */
    static void within(long began, long ms, String what) {
        long t = (System.nanoTime() - began) / 1000000;
        if (t > (prop("debug.checked").isEmpty() ? ms : ms * 4)) throw new AssertionError(what + " took " + t + " ms");
    }
    static byte[] all(InputStream i) throws IOException { ByteArrayOutputStream o = new ByteArrayOutputStream(); byte[] b = new byte[8192]; int n; while ((n = i.read(b)) > 0) o.write(b, 0, n); return o.toByteArray(); }
    static void write(File f, String s) throws IOException { try (FileOutputStream o = new FileOutputStream(f)) { o.write(s.getBytes()); } }
    static void wipe(File f) { File[] l = f.listFiles(); if (l != null) for (File x : l) wipe(x); f.delete(); }
    static String hex(byte[] b) { StringBuilder s = new StringBuilder(); for (byte x : b) s.append(String.format("%02x", x)); return s.toString(); }
    static java.security.cert.X509Certificate cert(byte[] b) throws Exception { return (java.security.cert.X509Certificate) java.security.cert.CertificateFactory.getInstance("X.509").generateCertificate(new ByteArrayInputStream(b)); }
    static byte[] get(String u, javax.net.ssl.SSLSocketFactory f) throws Exception {
        HttpURLConnection c = (HttpURLConnection) new URL(u).openConnection();
        if (f != null) ((javax.net.ssl.HttpsURLConnection) c).setSSLSocketFactory(f);
        c.setConnectTimeout(5000); c.setReadTimeout(5000);
        eq(c.getResponseCode(), 200);
        return all(c.getInputStream());
    }
    void all() {
        if (prop("debug.only").equals("few")) World.few(this);
        Read.all(this); Keys.all(this); Gallery.all(this); Other.all(this); Answers.all(this); World.all(this); Letters.all(this); Tables.all(this); Fingers.all(this); Broadcasts.all(this); Phonebook.all(this); Services.all(this); Pages.all(this); Toolkit.all(this); Sound.all(this); Platform.all(this); Crowd.all(this); Google.all(this); Parts.all(this); Native.all(this); Disk.all(this); Rotate.all(this); Bitmaps.all(this); Surfaces.all(this); Logins.all(this); Handset.all(this); Text.all(this); Stress.all(this); Robust.all(this);
        test("keys", () -> {
            KeyPairGenerator g = KeyPairGenerator.getInstance("EC"); g.initialize(new java.security.spec.ECGenParameterSpec("secp256r1"));
            KeyPair a = g.generateKeyPair(), b = g.generateKeyPair();
            byte[] m = "note".getBytes();
            Signature s = Signature.getInstance("SHA256withECDSA"); s.initSign(a.getPrivate()); s.update(m); byte[] x = s.sign();
            s.initVerify(a.getPublic()); s.update(m); eq(s.verify(x), true);
            s.initVerify(b.getPublic()); s.update(m); eq(s.verify(x), false);
            javax.crypto.KeyAgreement k = javax.crypto.KeyAgreement.getInstance("ECDH"); k.init(a.getPrivate()); k.doPhase(b.getPublic(), true); byte[] p = k.generateSecret();
            k = javax.crypto.KeyAgreement.getInstance("ECDH"); k.init(b.getPrivate()); k.doPhase(a.getPublic(), true); eq(hex(k.generateSecret()), hex(p));
            PublicKey q = KeyFactory.getInstance("EC").generatePublic(new java.security.spec.X509EncodedKeySpec(a.getPublic().getEncoded())); eq(q, a.getPublic());
            KeyPairGenerator r = KeyPairGenerator.getInstance("RSA"); r.initialize(1024); KeyPair o = r.generateKeyPair();
            s = Signature.getInstance("SHA256withRSA"); s.initSign(o.getPrivate()); s.update(m); x = s.sign(); s.initVerify(o.getPublic()); s.update(m); eq(s.verify(x), true);
            s = Signature.getInstance("SHA256withRSA/PSS"); s.initSign(o.getPrivate()); s.update(m); x = s.sign(); s.initVerify(o.getPublic()); s.update(m); eq(s.verify(x), true);
            javax.crypto.Cipher c = javax.crypto.Cipher.getInstance("RSA/ECB/OAEPWithSHA-256AndMGF1Padding"); c.init(1, o.getPublic()); x = c.doFinal(m); c.init(2, o.getPrivate()); eq(new String(c.doFinal(x)), "note");
            c = javax.crypto.Cipher.getInstance("DESede/CBC/PKCS5Padding"); javax.crypto.SecretKey d = new javax.crypto.spec.SecretKeySpec(new byte[24], "DESede"); javax.crypto.spec.IvParameterSpec iv = new javax.crypto.spec.IvParameterSpec(new byte[8]);
            c.init(1, d, iv); x = c.doFinal(m); c.init(2, d, iv); eq(new String(c.doFinal(x)), "note");
        });
        test("certificates", () -> {
            byte[] pem = get("http://10.0.2.2:" + prop("debug.port") + "/ca.pem", null);
            java.security.cert.X509Certificate c = cert(pem);
            eq(c.getSubjectDN().getName(), "CN=Tinydroid test CA"); eq(c.getSigAlgName(), "SHA256withRSA"); eq(c.getBasicConstraints() >= 0, true);
            c.checkValidity(); c.verify(c.getPublicKey());
            KeyStore k = KeyStore.getInstance("AndroidCAStore"); k.load(null, null);
            int n = 0; for (Enumeration<String> e = k.aliases(); e.hasMoreElements(); e.nextElement()) n++;
            eq(n > 100, true);
        });
        test("tls", () -> {
            String u = "https://10.0.2.2:" + prop("debug.tls");
            try { get(u + "/hello", null); eq(1, 2); } catch (javax.net.ssl.SSLHandshakeException e) { }
            KeyStore k = KeyStore.getInstance(KeyStore.getDefaultType()); k.load(null, null); k.setCertificateEntry("ca", cert(get("http://10.0.2.2:" + prop("debug.port") + "/ca.pem", null)));
            javax.net.ssl.TrustManagerFactory t = javax.net.ssl.TrustManagerFactory.getInstance(javax.net.ssl.TrustManagerFactory.getDefaultAlgorithm()); t.init(k);
            for (String v : new String[] { "TLSv1.3", "TLSv1.2" }) {
                javax.net.ssl.SSLContext x = javax.net.ssl.SSLContext.getInstance(v); x.init(null, t.getTrustManagers(), null);
                eq(new String(get(u + "/tls", x.getSocketFactory())), v);
                eq(new String(get(u + "/hello", x.getSocketFactory())), "hail from server");
                long a = System.nanoTime(); eq(get(u + "/big", x.getSocketFactory()).length, 2 << 20); Log.i("Suite", v + " 2 MB in " + (System.nanoTime() - a) / 1000000 + " ms");
            }
        });
        test("files", () -> {
            Path d = getFilesDir().toPath().resolve("n/a/b");
            Files.createDirectories(d);
            Files.write(d.resolve("x.txt"), "this\none\n".getBytes());
            eq(Files.readAllLines(d.resolve("x.txt")).size(), 2);
            Files.copy(d.resolve("x.txt"), d.resolve("y.txt")); Files.move(d.resolve("y.txt"), d.resolve("z.txt"));
            eq(Files.exists(d.resolve("y.txt")), false); eq(Files.size(d.resolve("z.txt")), 9L);
            try { Files.newInputStream(d.resolve("none")); eq(1, 2); } catch (NoSuchFileException e) { }
            int[] n = { 0 };
            Files.walk(getFilesDir().toPath().resolve("n")).sorted(Comparator.reverseOrder()).forEach(p -> { n[0]++; p.toFile().delete(); });
            eq(n[0], 5); eq(new File(getFilesDir(), "n").exists(), false);
        });
        test("storage", () -> {
            File r = android.os.Environment.getExternalStorageDirectory();
            eq(r.getPath(), "/storage/emulated/0"); eq(android.os.Environment.getExternalStorageState(), "mounted"); eq(android.os.Environment.isExternalStorageEmulated(), true); eq(android.os.Environment.isExternalStorageRemovable(), false);
            for (String n : new String[] { "Download", "Pictures", "DCIM", "Movies", "Music", "Documents" }) eq(new File(r, n).isDirectory(), true);
            eq(android.os.Environment.getExternalStoragePublicDirectory(android.os.Environment.DIRECTORY_DOWNLOADS).canWrite(), true);
            eq(checkSelfPermission("android.permission.READ_EXTERNAL_STORAGE"), 0); eq(checkSelfPermission("android.permission.WRITE_EXTERNAL_STORAGE"), 0); eq(checkSelfPermission("android.permission.CAMERA"), -1);
            eq(android.os.Environment.isExternalStorageManager(), false);
            android.os.storage.StorageManager m = getSystemService(android.os.storage.StorageManager.class);
            eq(m.getStorageVolumes().size(), 1); android.os.storage.StorageVolume v = m.getPrimaryStorageVolume(); eq(v.isPrimary(), true); eq(v.getState(), "mounted"); eq(v.getDirectory(), r); eq(v.getMediaStoreVolumeName(), "external_primary");
            eq(m.getUuidForPath(getFilesDir()), android.os.storage.StorageManager.UUID_DEFAULT); eq(m.getAllocatableBytes(android.os.storage.StorageManager.UUID_DEFAULT) > 0, true);
            eq(getApplicationInfo().storageUuid, android.os.storage.StorageManager.UUID_DEFAULT); eq(getPackageManager().getApplicationInfo("android", 0).storageUuid, android.os.storage.StorageManager.UUID_DEFAULT);
            // what SELinux calls a file, as file managers show it
            eq(new String(android.system.Os.getxattr(r.getPath(), "security.selinux"), "US-ASCII"), "u:object_r:fuse:s0\0"); try { android.system.Os.getxattr(r.getPath(), "user.none"); eq(1, 2); } catch (android.system.ErrnoException e) { eq(e.errno, android.system.OsConstants.ENODATA); eq(e.getMessage(), "getxattr failed: ENODATA (No data available)"); }
            // room that an app asks for before it writes, as those do that load big files
            File room = new File(getCacheDir(), "ruang"); try (RandomAccessFile w = new RandomAccessFile(room, "rw")) { w.write(7); m.allocateBytes(w.getFD(), 70000); eq(w.length(), 70000L); w.seek(0); eq(w.read(), 7); eq(w.read(), 0); android.system.Os.posix_fallocate(w.getFD(), 10, 20); eq(w.length(), 70000L);
                try { android.system.Os.posix_fallocate(w.getFD(), 0, 0); eq(1, 2); } catch (android.system.ErrnoException e) { eq(e.errno, android.system.OsConstants.EINVAL); } } room.delete();
            android.os.StatFs f = new android.os.StatFs(r.getPath()); eq(f.getTotalBytes() >= f.getAvailableBytes() && f.getAvailableBytes() > 1 << 20, true); eq(r.getTotalSpace(), f.getTotalBytes());
            eq(getExternalFilesDir(null).getPath(), r + "/Android/data/id.tinydroid.suite/files"); eq(getExternalFilesDir("Pictures").isDirectory(), true); eq(getExternalFilesDirs(null).length, 1);
            eq(getExternalCacheDir().canWrite(), true); eq(getObbDir().getPath(), r + "/Android/obb/id.tinydroid.suite"); eq(getExternalMediaDirs()[0].isDirectory(), true);
            android.app.usage.StorageStatsManager u = getSystemService(android.app.usage.StorageStatsManager.class); eq(u.getTotalBytes(android.os.storage.StorageManager.UUID_DEFAULT), f.getTotalBytes());
        });
        test("types of files", () -> {
            android.webkit.MimeTypeMap m = android.webkit.MimeTypeMap.getSingleton();
            String[] t = { "jpg image/jpeg", "webp image/webp", "heic image/heic", "gif image/gif", "mp4 video/mp4", "webm video/webm", "3gp video/3gpp", "ogg audio/ogg", "apk application/vnd.android.package-archive", "pdf application/pdf", "json application/json", "txt text/plain" };
            for (String x : t) { String[] p = x.split(" "); eq(m.getMimeTypeFromExtension(p[0]), p[1]); eq(m.getMimeTypeFromExtension(m.getExtensionFromMimeType(p[1])), p[1]); }
            eq(m.hasMimeType("image/avif"), false); eq(m.getExtensionFromMimeType("not/there"), null); eq(URLConnection.guessContentTypeFromName("/a/b.mp4"), "video/mp4");
        });
        test("addresses in digits", () -> {
            String[] t = { "1.2.3.4 1.2.3.4", "0177.00.00.01 177.0.0.1", "64:ff9b::1.2.3.4 64:ff9b::102:304", "::9abc:5678 ::154.188.86.120", "::ffff:127.0.0.1 127.0.0.1", "::1 ::1", "2001:DB8::1:2 2001:db8::1:2" };
            for (String x : t) { String[] p = x.split(" "); eq(android.net.InetAddresses.isNumericAddress(p[0]), true); eq(android.net.InetAddresses.parseNumericAddress(p[0]).getHostAddress(), p[1]); }
            for (String x : new String[] { "", " ", "1.2.3.4.", "1.2.3", "1234", "0", "0x7f.0.0.1", "0256.0.0.1", "localhost", "www.google.com", "[fe80::6:2222]" }) eq(android.net.InetAddresses.isNumericAddress(x), false);
            eq(((Inet6Address) InetAddress.getByName("fe80::1%2")).getScopeId(), 2); eq(InetAddress.getByName("localhost").isLoopbackAddress(), true);
        });
        test("clipboard", () -> {
            ClipboardManager c = getSystemService(ClipboardManager.class); CountDownLatch l = new CountDownLatch(1); runOnUiThread(() -> c.addPrimaryClipChangedListener(l::countDown)); Thread.sleep(20);
            c.setPrimaryClip(ClipData.newPlainText("test", "copied é")); eq(l.await(2, TimeUnit.SECONDS), true); eq(c.hasPrimaryClip(), true); eq(c.getPrimaryClip().getItemAt(0).coerceToText(this).toString(), "copied é"); eq(c.getPrimaryClipDescription().hasMimeType("text/plain"), true);
            c.clearPrimaryClip(); eq(c.hasPrimaryClip(), false);
        });
        test("documents", () -> {
            ContentResolver c = getContentResolver(); String au = "com.android.externalstorage.documents";
            File d = new File("/sdcard/Documents/test"); wipe(d); eq(d.mkdirs(), true); write(new File(d, "this.txt"), "halo"); new File(d, "sub").mkdir();
            android.net.Uri tree = android.provider.DocumentsContract.buildTreeDocumentUri(au, "primary:Documents/test"), top = android.provider.DocumentsContract.buildDocumentUriUsingTree(tree, "primary:Documents/test");
            eq(android.provider.DocumentsContract.isTreeUri(tree), true); eq(android.provider.DocumentsContract.isDocumentUri(this, top), true);
            try (Cursor q = c.query(android.provider.DocumentsContract.buildRootsUri(au), null, null, null, null)) { eq(q.getCount(), 1); q.moveToFirst(); eq(q.getString(q.getColumnIndex("document_id")), "primary:"); }
            try (Cursor q = c.query(android.provider.DocumentsContract.buildChildDocumentsUriUsingTree(tree, "primary:Documents/test"), new String[] { "document_id", "_display_name", "_size", "mime_type", "flags" }, null, null, null)) {
                eq(q.getCount(), 2); Map<String, String> m = new HashMap<>(); while (q.moveToNext()) m.put(q.getString(1), q.getString(0) + " " + q.getString(2) + " " + q.getString(3));
                eq(m.get("this.txt"), "primary:Documents/test/this.txt 4 text/plain"); eq(m.get("sub"), "primary:Documents/test/sub null vnd.android.document/directory");
            }
            android.net.Uri n = android.provider.DocumentsContract.createDocument(c, top, "text/plain", "fresh"); eq(new File(d, "fresh.txt").exists(), true); eq(c.getType(n), "text/plain");
            try (OutputStream o = c.openOutputStream(n)) { o.write("very long".getBytes()); } try (OutputStream o = c.openOutputStream(n, "rwt")) { o.write("old".getBytes()); } try (OutputStream o = c.openOutputStream(n, "wa")) { o.write("+".getBytes()); } eq(new String(all(c.openInputStream(n))), "old+");
            try (Cursor q = c.query(n, new String[] { android.provider.OpenableColumns.DISPLAY_NAME, android.provider.OpenableColumns.SIZE }, null, null, null)) { eq(q.moveToFirst(), true); eq(q.getString(0), "fresh.txt"); eq(q.getLong(1), 4L); }
            n = android.provider.DocumentsContract.renameDocument(c, n, "other.md"); eq(new File(d, "other.md").exists(), true); eq(android.provider.DocumentsContract.getDocumentId(n), "primary:Documents/test/other.md");
            android.net.Uri sub = android.provider.DocumentsContract.buildDocumentUriUsingTree(tree, "primary:Documents/test/sub"); n = android.provider.DocumentsContract.moveDocument(c, n, top, sub); eq(new File(d, "sub/other.md").exists(), true);
            eq(android.provider.DocumentsContract.copyDocument(c, n, top) != null, true); eq(new File(d, "other.md").length(), 4L);
            eq(android.provider.DocumentsContract.isChildDocument(c, top, n), true); eq(android.provider.DocumentsContract.deleteDocument(c, sub), true); eq(new File(d, "sub").exists(), false);
            try { c.openInputStream(android.provider.DocumentsContract.buildDocumentUri(au, "primary:../../../data/system")); eq(1, 2); } catch (FileNotFoundException e) { }
            try { c.openInputStream(android.provider.DocumentsContract.buildDocumentUriUsingTree(tree, "primary:Download/x")); eq(1, 2); } catch (SecurityException e) { }
            c.takePersistableUriPermission(tree, 3); eq(c.getPersistedUriPermissions().size(), 1); eq(c.getPersistedUriPermissions().get(0).getUri(), tree); eq(c.getPersistedUriPermissions().get(0).isWritePermission(), true); c.releasePersistableUriPermission(tree, 3); eq(c.getPersistedUriPermissions().size(), 0);
            for (String a : new String[] { Intent.ACTION_GET_CONTENT, Intent.ACTION_OPEN_DOCUMENT, Intent.ACTION_CREATE_DOCUMENT }) eq(new Intent(a).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*").resolveActivity(getPackageManager()) != null, true);
            wipe(d);
        });
        // nobody looks at this canvas again after the call has begun, and yet it has to live until the call is over
        test("canvas without a name", () -> {
            AtomicBoolean stop = new AtomicBoolean(); AtomicInteger bad = new AtomicInteger(); Thread[] t = new Thread[4];
            Thread g = new Thread(() -> { byte[][] keep = new byte[64][]; for (int k = 0; !stop.get(); ) { keep[k++ & 63] = new byte[2000]; if (k % 50 == 0) Runtime.getRuntime().gc(); } });
            for (int i = 0; i < 4; i++) t[i] = new Thread(() -> { for (int k = 0; k < 4000; k++) {
                android.graphics.Bitmap b = android.graphics.Bitmap.createBitmap(40, 40, android.graphics.Bitmap.Config.ARGB_8888); android.graphics.Paint p = new android.graphics.Paint(); p.setColor(0xff00ff00); p.setShadowLayer(3, 1, 1, 0xff000000);
                new android.graphics.Canvas(b).drawRoundRect(4, 4, 36, 36, 6, 6, p); if (b.getPixel(20, 20) != 0xff00ff00) bad.incrementAndGet();
            } });
            g.start(); for (Thread x : t) x.start(); for (Thread x : t) x.join(); stop.set(true); g.join(); eq(bad.get(), 0);
        });
        test("media", () -> {
            ContentResolver c = getContentResolver(); android.net.Uri im = android.provider.MediaStore.Images.Media.EXTERNAL_CONTENT_URI; File d = new File("/sdcard/Pictures/Test"); wipe(d);
            ContentValues v = new ContentValues(); v.put("_display_name", "a.png"); v.put("mime_type", "image/png"); v.put("relative_path", "Pictures/Test"); v.put("is_pending", 1);
            android.net.Uri u = c.insert(im, v); android.graphics.Bitmap b = android.graphics.Bitmap.createBitmap(300, 200, android.graphics.Bitmap.Config.ARGB_8888); b.eraseColor(0xff1f57c3);
            try (OutputStream o = c.openOutputStream(u)) { eq(b.compress(android.graphics.Bitmap.CompressFormat.PNG, 100, o), true); }
            String[] p = { "_id", "_display_name", "_size", "width", "height", "bucket_display_name", "relative_path", "_data" };
            try (Cursor q = c.query(im, p, "relative_path=?", new String[] { "Pictures/Test/" }, null)) { eq(q.getCount(), 0); }
            v.clear(); v.put("is_pending", 0); eq(c.update(u, v, null, null), 1);
            for (int i = 0; i < 5; i++) { write(new File(d, "b" + i + ".jpg"), "other picture"); new File(d, "b" + i + ".jpg").setLastModified(1600000000000L + i * 1000000L); } write(new File(d, "c.txt"), "text"); new File(d, "hidden").mkdir(); write(new File(d, "hidden/.nomedia"), ""); write(new File(d, "hidden/x.jpg"), "x");
            try (Cursor q = c.query(im, p, "relative_path=? AND _size>?", new String[] { "Pictures/Test/", "50" }, null)) { eq(q.getCount(), 1); q.moveToFirst(); eq(ContentUris.withAppendedId(im, q.getLong(0)), u); eq(q.getString(1), "a.png"); eq(q.getInt(3), 300); eq(q.getInt(4), 200); eq(q.getString(5), "Test"); eq(new File(q.getString(7)).length(), q.getLong(2)); }
            try (Cursor q = c.query(im, new String[] { "_display_name", "owner_package_name" }, "bucket_display_name='Test' AND mime_type LIKE 'image/%'", null, "date_modified ASC")) { eq(q.getCount(), 6); q.moveToPosition(1); eq(q.getString(0), "b1.jpg"); eq(q.getString(1), getPackageName()); }
            Bundle a = new Bundle(); a.putInt(ContentResolver.QUERY_ARG_LIMIT, 3); a.putInt(ContentResolver.QUERY_ARG_OFFSET, 2); a.putStringArray(ContentResolver.QUERY_ARG_SORT_COLUMNS, new String[] { "_display_name" }); a.putInt(ContentResolver.QUERY_ARG_SORT_DIRECTION, ContentResolver.QUERY_SORT_DIRECTION_ASCENDING); a.putString(ContentResolver.QUERY_ARG_SQL_SELECTION, "relative_path LIKE 'Pictures/Test/%'");
            try (Cursor q = c.query(android.provider.MediaStore.Files.getContentUri("external"), new String[] { "_display_name", "media_type" }, a, null)) { eq(q.getCount(), 3); q.moveToLast(); eq(q.getString(0), "b2.jpg"); eq(q.getInt(1), 1); }
            android.graphics.Bitmap t = c.loadThumbnail(u, new android.util.Size(96, 96), null); eq(t.getWidth() <= 200 && t.getWidth() >= 96, true); eq(t.getPixel(5, 5), 0xff1f57c3); eq(c.getType(u), "image/png");
            android.net.Uri[] got = { null }; CountDownLatch l = new CountDownLatch(1); MediaScannerConnection.scanFile(this, new String[] { "/sdcard/Pictures/Test/b0.jpg" }, null, (s, x) -> { got[0] = x; l.countDown(); }); eq(l.await(3, TimeUnit.SECONDS), true); eq(new String(all(c.openInputStream(got[0]))), "other picture");
            eq(android.provider.MediaStore.createDeleteRequest(c, Arrays.asList(u)) != null, true);
            eq(c.delete(im, "relative_path='Pictures/Test/' AND _display_name LIKE 'b%'", null), 5); eq(c.delete(u, null, null), 1); eq(d.list().length, 2); wipe(d);
        });
        test("watched folders", () -> {
            File d = new File(getFilesDir(), "spy"), f = new File(d, "a"); wipe(d); d.mkdirs(); LinkedBlockingQueue<String> got = new LinkedBlockingQueue<>();
            android.os.FileObserver o = new android.os.FileObserver(d) { @Override public void onEvent(int e, String p) { got.add(Integer.toHexString(e) + " " + p); } };
            o.startWatching(); write(f, "x"); eq(f.renameTo(new File(d, "b")), true); eq(new File(d, "b").delete(), true); o.stopWatching(); f.createNewFile();
            for (String s : new String[] { "100 a", "20 a", "2 a", "8 a", "40 a", "80 b", "200 b", "8000 null" }) eq(got.poll(3, TimeUnit.SECONDS), s);
            eq(got.poll(100, TimeUnit.MILLISECONDS), null);
            try (java.nio.file.WatchService w = java.nio.file.FileSystems.getDefault().newWatchService()) {
                d.toPath().register(w, java.nio.file.StandardWatchEventKinds.ENTRY_CREATE, java.nio.file.StandardWatchEventKinds.ENTRY_DELETE); eq(w.poll(), null);
                new Thread(() -> { try { Thread.sleep(50); f.delete(); new File(d, "c").mkdir(); } catch (Exception e) { } }).start();
                String s = ""; for (int i = 0; i < 9 && s.length() < 30; i++) { java.nio.file.WatchKey k = w.poll(1, TimeUnit.SECONDS); if (k == null) continue; for (java.nio.file.WatchEvent<?> e : k.pollEvents()) s += e.kind() + " " + e.context() + ";"; k.reset(); }
                eq(s, "ENTRY_DELETE a;ENTRY_CREATE c;");
            }
            wipe(d);
        });
        test("all characters of a kind", () -> {
            // whoever formats a number asks for two such sets first. They say the same as what is known of each character alone
            for (String k : new String[]{"digit", "S", "L", "Cn"}) {
                int m = android.icu.lang.UCharacter.getPropertyValueEnum(android.icu.lang.UProperty.GENERAL_CATEGORY_MASK, k), n = 0;
                android.icu.text.UnicodeSet u = new android.icu.text.UnicodeSet("[:" + k + ":]"), not = new android.icu.text.UnicodeSet("[:^" + k + ":]").freeze();
                for (int c = 0; c <= 0x10ffff; c++) { boolean is = (1 << android.icu.lang.UCharacter.getType(c) & m) != 0; if (is) n++; if (u.contains(c) != is) eq(k + " " + Integer.toHexString(c), is); }
                eq(u.size(), n); eq(new android.icu.text.UnicodeSet(u).complement(), not); eq(u.add("ab").add(0x10ffff).contains(0x10ffff) && u.contains("ab"), true);
            }
            // between letters and a number there is a space, behind a sign there is none
            android.icu.text.NumberFormat f = android.icu.text.NumberFormat.getCurrencyInstance(android.icu.util.ULocale.US); eq(f.format(5), "$5.00"); f.setCurrency(android.icu.util.Currency.getInstance("CHF")); eq(f.format(5), "CHF\u00a05.00");
        });
        test("databases sort words as a language does", () -> {
            deleteDatabase("word.db"); SQLiteDatabase d = openOrCreateDatabase("word.db", 0, null); d.setLocale(Locale.US);
            d.execSQL("CREATE TABLE k(w TEXT)"); d.execSQL("CREATE INDEX i ON k(w COLLATE LOCALIZED)");
            for (String w : "ж 中 zebra Öl _x łódź β apfel ö 10 Äpfel ά 2 lodz Zoo å ol ё z".split(" ")) d.execSQL("INSERT INTO k VALUES(?)", new Object[] { w });
            java.util.function.Function<String, String> by = c -> DatabaseUtils.stringForQuery(d, "SELECT group_concat(w, ' ') FROM (SELECT w FROM k ORDER BY w COLLATE " + c + ")", null);
            eq(by.apply("UNICODE"), "_x 10 2 å apfel Äpfel lodz łódź ö ol Öl z zebra Zoo ά β ё ж 中"); eq(by.apply("LOCALIZED"), "_x 10 2 å apfel Äpfel łódź lodz ö Öl ol z zebra Zoo ά β ё ж 中");
            // for one of the two accents and capitals make another word, for the other they do not: such words stay as they came
            eq(DatabaseUtils.longForQuery(d, "SELECT ('Müller' = 'muller' COLLATE LOCALIZED) + 2 * ('Müller' = 'muller' COLLATE UNICODE) + 4 * (count(*) = 1) FROM k WHERE w = 'APFEL' COLLATE LOCALIZED AND w LIKE 'a%'", null), 5L);
            d.setLocale(new Locale("sv", "SE")); eq(by.apply("LOCALIZED"), "_x 10 2 apfel łódź lodz ol z zebra Zoo å Äpfel ö Öl ά β ё ж 中");
            d.close(); deleteDatabase("word.db");
        });
        test("mmap", () -> {
            File f = new File(getCacheDir(), "m");
            try (RandomAccessFile r = new RandomAccessFile(f, "rw")) {
                r.setLength(1 << 20);
                MappedByteBuffer m = r.getChannel().map(FileChannel.MapMode.READ_WRITE, 0, 1 << 20);
                m.order(ByteOrder.LITTLE_ENDIAN).putInt(4096, 0x12345678); m.force();
                r.seek(4096); eq(r.read(), 0x78);
                ByteBuffer z = ByteBuffer.allocateDirect(8); r.getChannel().read(z, 4096); z.flip(); eq(z.order(ByteOrder.LITTLE_ENDIAN).getInt(), 0x12345678);
            }
            f.delete();
        });
        test("sqlite", () -> {
            deleteDatabase("t.db");
            Db h = new Db(this, 1);
            SQLiteDatabase d = h.getWritableDatabase();
            d.beginTransaction();
            for (int i = 0; i < 500; i++) { ContentValues c = new ContentValues(); c.put("name", "name " + i); c.put("v", i * 1.5); c.put("b", new byte[] { (byte) i, 2, 3 }); eq(d.insertOrThrow("t", null, c), i + 1L); }
            d.setTransactionSuccessful(); d.endTransaction();
            // (the whole text has to fit, as in ICU)
            eq(DatabaseUtils.longForQuery(d, "SELECT count(*) FROM t WHERE name REGEXP ?", new String[] { "name [0-9]7" }), 9L); eq(DatabaseUtils.longForQuery(d, "SELECT 'name 7' REGEXP 'name'", null), 0L); eq(DatabaseUtils.longForQuery(d, "SELECT (NULL REGEXP 'x') IS NULL", null), 1L);
            try { DatabaseUtils.longForQuery(d, "SELECT 'a' REGEXP '('", null); eq(1, 2); } catch (SQLiteException e) { }
            try (Cursor c = d.query("t", new String[] { "id", "name", "v", "b" }, "v > ? AND name LIKE ?", new String[] { "700", "name 4%" }, null, null, "id DESC", "3")) { eq(c.getCount(), 3); c.moveToFirst(); eq(c.getString(1), "name 499"); eq(c.getDouble(2), 748.5); eq(c.getBlob(3)[0], (byte) 499); eq(c.getType(3), Cursor.FIELD_TYPE_BLOB); }
            eq(d.delete("t", "id <= 10", null), 10); ContentValues u = new ContentValues(); u.put("v", 0); eq(d.update("t", u, "id > 490", null), 10);
            try { u.put("name", "name 20"); d.insertOrThrow("t", null, u); eq(1, 2); } catch (SQLiteConstraintException e) { eq(e.getMessage().contains("UNIQUE"), true); }
            try { d.rawQuery("SELECT nope FROM t", null).moveToFirst(); eq(1, 2); } catch (SQLiteException e) { eq(e.getMessage().contains("no such column"), true); }
            // what is wrong is said at once, also to whoever is writing just now, and nobody waits for himself
            long at = android.os.SystemClock.elapsedRealtime(); d.beginTransaction();
            for (String q : new String[] { "CREATE TABLE t(id INTEGER)", "INSERT INTO missing VALUES(1)" }) try { d.execSQL(q); eq(1, 2); } catch (SQLiteException e) { eq(e.getMessage().contains("already exists") || e.getMessage().contains("no such table"), true); }
            d.endTransaction(); at = android.os.SystemClock.elapsedRealtime() - at; if (at > 1000) eq(at, "at once");
            d.execSQL("INSERT INTO f(body) VALUES('birds fly high'),('fish swim')");
            eq(DatabaseUtils.longForQuery(d, "SELECT count(*) FROM f WHERE f MATCH 'fly'", null), 1L);
            h.close();
            Db.ups = 0; h = new Db(this, 2); eq(DatabaseUtils.stringForQuery(h.getReadableDatabase(), "SELECT extra FROM t LIMIT 1", null), "x"); eq(Db.ups, 1); h.close();
        });
        test("cursor windows", () -> {
            SQLiteDatabase d = openOrCreateDatabase("big.db", MODE_ENABLE_WRITE_AHEAD_LOGGING, null);
            d.execSQL("CREATE TABLE IF NOT EXISTS b(i INTEGER, s TEXT)"); d.delete("b", null, null);
            char[] x = new char[2000]; Arrays.fill(x, 'q'); String s = new String(x);
            d.beginTransaction(); SQLiteStatement st = d.compileStatement("INSERT INTO b VALUES(?,?)"); for (int i = 0; i < 2500; i++) { st.bindLong(1, i); st.bindString(2, s + i); st.executeInsert(); } d.setTransactionSuccessful(); d.endTransaction();
            try (Cursor c = d.rawQuery("SELECT i, s FROM b ORDER BY i", null)) { eq(c.getCount(), 2500); long sum = 0; while (c.moveToNext()) { sum += c.getInt(0); if (c.getInt(0) == 2400) eq(c.getString(1), s + 2400); } eq(sum, 2500L * 2499 / 2); c.moveToPosition(3); eq(c.getInt(0), 3); }
            d.close(); deleteDatabase("big.db");
        });
        test("two connections", () -> {
            File f = new File(getCacheDir(), "two.db"); f.delete();
            SQLiteDatabase a = SQLiteDatabase.openOrCreateDatabase(f, null), b = SQLiteDatabase.openOrCreateDatabase(f, null);
            a.execSQL("CREATE TABLE t(x)");
            CountDownLatch go = new CountDownLatch(1); AtomicReference<Throwable> err = new AtomicReference<>();
            Thread t = new Thread(() -> { try { go.await(); for (int i = 0; i < 50; i++) b.execSQL("INSERT INTO t VALUES(1)"); } catch (Throwable e) { err.set(e); } }); t.start();
            a.beginTransaction(); a.execSQL("INSERT INTO t VALUES(2)"); go.countDown(); Thread.sleep(60); a.execSQL("INSERT INTO t VALUES(3)"); a.setTransactionSuccessful(); a.endTransaction();
            t.join(); if (err.get() != null) throw new Exception(err.get());
            eq(DatabaseUtils.longForQuery(a, "SELECT count(*) FROM t", null), 52L); a.close(); b.close();
        });
        test("preferences", () -> {
            SharedPreferences p = getSharedPreferences("p", 0); p.edit().clear().putString("a", "é😀").putInt("b", 7).putStringSet("c", new HashSet<>(Arrays.asList("x", "y"))).commit();
            eq(new String(all(new FileInputStream(new File(getDataDir(), "shared_prefs/p.xml"))), "UTF-8").contains("name=\"b\" value=\"7\""), true); eq(p.getString("a", ""), "é😀");
        });
        test("crypto", () -> {
            eq(hex(MessageDigest.getInstance("SHA-256").digest("abc".getBytes())), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
            javax.crypto.Cipher c = javax.crypto.Cipher.getInstance("AES/CBC/PKCS5Padding");
            javax.crypto.spec.SecretKeySpec k = new javax.crypto.spec.SecretKeySpec(new byte[16], "AES");
            c.init(1, k, new javax.crypto.spec.IvParameterSpec(new byte[16])); byte[] e = c.doFinal("hello world, how are you?".getBytes());
            c.init(2, k, new javax.crypto.spec.IvParameterSpec(new byte[16])); eq(new String(c.doFinal(e)), "hello world, how are you?");
            javax.crypto.Mac m = javax.crypto.Mac.getInstance("HmacSHA256"); m.init(new javax.crypto.spec.SecretKeySpec("key".getBytes(), "x")); eq(hex(m.doFinal("The quick brown fox jumps over the lazy dog".getBytes())).substring(0, 16), "f7bc83f430538424");
        });
        test("zip", () -> {
            ByteArrayOutputStream o = new ByteArrayOutputStream();
            try (java.util.zip.ZipOutputStream z = new java.util.zip.ZipOutputStream(o)) { for (int i = 0; i < 20; i++) { z.putNextEntry(new java.util.zip.ZipEntry("f" + i)); z.write(new byte[5000 + i]); z.closeEntry(); } }
            int n = 0; try (java.util.zip.ZipInputStream z = new java.util.zip.ZipInputStream(new ByteArrayInputStream(o.toByteArray()))) { while (z.getNextEntry() != null) { eq(all(z).length, 5000 + n); n++; } } eq(n, 20);
            // what an archive and its entries say about themselves
            File f = new File(getCacheDir(), "word.zip"); java.util.zip.ZipEntry e = new java.util.zip.ZipEntry("this"); e.setComment("split"); e.setExtra(new byte[] { 1, 90, 2, 0, 7, 8 });
            try (java.util.zip.ZipOutputStream z = new java.util.zip.ZipOutputStream(new FileOutputStream(f))) { z.setComment("all \u00e9"); z.putNextEntry(e); z.write(5); z.putNextEntry(new java.util.zip.ZipEntry("one")); z.closeEntry(); }
            try (java.util.zip.ZipFile z = new java.util.zip.ZipFile(f)) { eq(z.getComment(), "all \u00e9"); eq(z.getEntry("this").getComment(), "split"); eq(Arrays.toString(z.getEntry("this").getExtra()), "[1, 90, 2, 0, 7, 8]"); eq(z.getEntry("one").getComment(), null); eq(z.getEntry("one").getExtra(), null); } f.delete();
        });
        // Compose asks this way whether a touch belongs to something with round corners
        test("a point in a shape", () -> {
            android.graphics.Path p = new android.graphics.Path(), q = new android.graphics.Path(), r = new android.graphics.Path();
            p.addRoundRect(0, 780, 720, 1280, new float[] { 56, 56, 56, 56, 0, 0, 0, 0 }, android.graphics.Path.Direction.CW);
            float[][] in = { { 654, 1222 }, { 360.5f, 800.25f }, { 1, 1279 } }, out = { { 2, 782 }, { 718, 783 }, { 360, 700 }, { 730, 1000 } };
            for (float[][] l : new float[][][] { in, out }) for (float[] c : l) { q.reset(); q.addRect(c[0] - .005f, c[1] - .005f, c[0] + .005f, c[1] + .005f, android.graphics.Path.Direction.CW); eq(r.op(p, q, android.graphics.Path.Op.INTERSECT), true); eq(r.isEmpty(), l == out); }
        });
        test("text", () -> {
            eq(String.format(new Locale("id", "ID"), "%,.2f", 1234567.891), "1.234.567,89");
            eq(new java.text.SimpleDateFormat("yyyy-MM-dd'T'HH:mm:ssZ", Locale.US) {{ setTimeZone(TimeZone.getTimeZone("Asia/Jakarta")); }}.format(new Date(0)), "1970-01-01T07:00:00+0700");
            eq("a1b22c333".replaceAll("(\\d+)", "<$1>"), "a<1>b<22>c<333>");
            eq(new java.math.BigInteger("123456789012345678901234567890").pow(3).mod(java.math.BigInteger.valueOf(97)).intValue(), new java.math.BigDecimal("123456789012345678901234567890").toBigInteger().pow(3).mod(java.math.BigInteger.valueOf(97)).intValue());
            eq(java.time.LocalDate.of(2026, 12, 24).plusDays(10).getDayOfWeek().toString(), "SUNDAY");
        });
        test("threads", () -> {
            ExecutorService x = Executors.newFixedThreadPool(8); AtomicInteger n = new AtomicInteger(); int[] plain = { 0 }; List<Future<Integer>> l = new ArrayList<>();
            for (int i = 0; i < 200; i++) { int k = i; l.add(x.submit(() -> { n.incrementAndGet(); synchronized (plain) { plain[0]++; } if (k % 20 == 0) Thread.sleep(2); return k; })); }
            int s = 0; for (Future<Integer> f : l) s += f.get(); eq(s, 19900); eq(n.get(), 200); eq(plain[0], 200); x.shutdown(); eq(x.awaitTermination(1, TimeUnit.SECONDS), true);
        });
        test("fair locks", () -> {
            // whoever gives a lock back only to take it again at once must let others in, also if somebody else was woken a moment ago. How long that takes is up to the computer:
            // what counts is how often the lock goes round past somebody who waits for it (some twenty times are the quarter of a millisecond that whoever wakes a thread goes on for)
            for (boolean posts : new boolean[] { false, true }) {
                Object o = new Object(); ReentrantLock l = new ReentrantLock(); Semaphore m = new Semaphore(1); AtomicBoolean end = new AtomicBoolean(); int[] n = new int[3], past = new int[3]; AtomicIntegerArray had = new AtomicIntegerArray(3);
                android.os.HandlerThread q = new android.os.HandlerThread("posts"); q.start(); android.os.Handler h = new android.os.Handler(q.getLooper());
                java.util.function.IntConsumer work = k -> { had.incrementAndGet(k); for (int i = 0; i < 20000; i++) n[k] += i; if (posts && !h.hasMessages(1)) h.sendEmptyMessage(1); };
                // (they give up in the end, or this would never be over where nobody else gets in)
                java.util.function.IntPredicate go = k -> !end.get() && had.get(k) < 200_000;
                Thread[] t = { new Thread(() -> { while (go.test(0)) synchronized (o) { work.accept(0); } }), new Thread(() -> { while (go.test(1)) { l.lock(); try { work.accept(1); } finally { l.unlock(); } } }),
                    new Thread(() -> { while (go.test(2)) { m.acquireUninterruptibly(); work.accept(2); m.release(); } }) };
                for (Thread x : t) x.start();
                Thread.sleep(20);
                for (int i = 0; i < 60; i++) {
                    int k = i % 3, was = had.get(k);
                    if (k == 0) synchronized (o) { past[k] += had.get(k) - was; } else if (k == 1) { l.lock(); past[k] += had.get(k) - was; l.unlock(); } else { m.acquireUninterruptibly(); past[k] += had.get(k) - was; m.release(); }
                }
                end.set(true); for (Thread x : t) x.join(); q.quit();
                for (int k = 0; k < 3; k++) if (past[k] > 2000) throw new AssertionError(new String[] { "a monitor", "a lock", "a semaphore" }[k] + (posts ? " of those who post" : "") + " went " + past[k] + " times past who waited for it");
            }
        });
        test("video", () -> {
            // ten pictures of 64 x 48 to buffers; the sum is that of ffmpeg's pictures
            MediaCodec c = MediaCodec.createDecoderByType("video/avc"); c.configure(MediaFormat.createVideoFormat("video/avc", 64, 48), null, null, 0); c.start();
            MessageDigest d = MessageDigest.getInstance("MD5"); MediaCodec.BufferInfo i = new MediaCodec.BufferInfo(); int in = 0, at = 0; long last = -1; int n = 0;
            while (true) {
                int k = in <= SIZES.length ? c.dequeueInputBuffer(1000) : -1;
                if (k >= 0 && in == SIZES.length) { c.queueInputBuffer(k, 0, 0, 0, MediaCodec.BUFFER_FLAG_END_OF_STREAM); in++; }
                else if (k >= 0) { c.getInputBuffer(k).put(CLIP, at, SIZES[in]); c.queueInputBuffer(k, 0, SIZES[in], TIMES[in] * 40000, 0); at += SIZES[in++]; }
                int o = c.dequeueOutputBuffer(i, 1000);
                if (o < 0) continue;
                if (i.size > 0) { eq(i.presentationTimeUs, last < 0 ? 0L : last + 40000); last = i.presentationTimeUs; byte[] b = new byte[i.size]; c.getOutputBuffer(o).get(b); d.update(b); n++; }
                c.releaseOutputBuffer(o, false);
                if ((i.flags & MediaCodec.BUFFER_FLAG_END_OF_STREAM) != 0) break;
            }
            eq(n, 10); eq(hex(d.digest()), "3d07695278e88f1ad9bd79ccecf64bfc"); eq(c.getOutputFormat().getInteger("width"), 64); c.release();
        });
        test("video surfaces", () -> {
            // off-screen EGL gives a place for pictures until the real surface is there
            android.opengl.EGLDisplay e = EGL14.eglGetDisplay(0); int[] v = new int[2]; eq(EGL14.eglInitialize(e, v, 0, v, 1), true);
            android.opengl.EGLConfig[] f = new android.opengl.EGLConfig[1]; int[] num = new int[1], tex = new int[1];
            EGL14.eglChooseConfig(e, new int[] { EGL14.EGL_RENDERABLE_TYPE, 4, EGL14.EGL_SURFACE_TYPE, EGL14.EGL_WINDOW_BIT, EGL14.EGL_NONE }, 0, f, 0, 1, num, 0); eq(num[0], 1);
            EGL14.eglChooseConfig(e, new int[] { EGL14.EGL_RENDERABLE_TYPE, 4, EGL14.EGL_SURFACE_TYPE, EGL14.EGL_PBUFFER_BIT, EGL14.EGL_NONE }, 0, f, 0, 1, num, 0); eq(num[0], 1);
            android.opengl.EGLContext x = EGL14.eglCreateContext(e, f[0], EGL14.EGL_NO_CONTEXT, new int[] { 0x3098, 2, EGL14.EGL_NONE }, 0); android.opengl.EGLSurface p = EGL14.eglCreatePbufferSurface(e, f[0], new int[] { EGL14.EGL_WIDTH, 1, EGL14.EGL_HEIGHT, 1, EGL14.EGL_NONE }, 0);
            eq(EGL14.eglMakeCurrent(e, p, p, x), true); android.opengl.GLES20.glGenTextures(1, tex, 0);
            android.os.HandlerThread h = new android.os.HandlerThread("t"); h.start(); AtomicInteger one = new AtomicInteger(), two = new AtomicInteger();
            android.graphics.SurfaceTexture a = new android.graphics.SurfaceTexture(tex[0]), b = new android.graphics.SurfaceTexture(false);
            a.setOnFrameAvailableListener(q -> one.incrementAndGet(), new android.os.Handler(h.getLooper())); b.setOnFrameAvailableListener(q -> two.incrementAndGet(), new android.os.Handler(h.getLooper()));
            MediaCodec c = MediaCodec.createByCodecName(new MediaCodecList(MediaCodecList.ALL_CODECS).findDecoderForFormat(MediaFormat.createVideoFormat("video/avc", 64, 48)));
            c.configure(MediaFormat.createVideoFormat("video/avc", 64, 48), new android.view.Surface(a), null, 0); c.start();
            MediaCodec.BufferInfo i = new MediaCodec.BufferInfo(); int in = 0, at = 0, n = 0;
            while (n < 6) {
                int k = in < SIZES.length ? c.dequeueInputBuffer(1000) : -1;
                if (k >= 0) { c.getInputBuffer(k).put(CLIP, at, SIZES[in]); c.queueInputBuffer(k, 0, SIZES[in], TIMES[in] * 40000, 0); at += SIZES[in++]; }
                int o = c.dequeueOutputBuffer(i, 1000);
                if (o < 0) continue;
                if (n == 3) c.setOutputSurface(new android.view.Surface(b));
                c.releaseOutputBuffer(o, true); n++; Thread.sleep(4);
            }
            for (int t = 0; t < 100 && one.get() + two.get() < 6; t++) Thread.sleep(5);
            eq(one.get(), 3); eq(two.get(), 3); c.release(); a.release(); b.release(); EGL14.eglMakeCurrent(e, EGL14.EGL_NO_SURFACE, EGL14.EGL_NO_SURFACE, EGL14.EGL_NO_CONTEXT); h.quit();
        });
        Loops.run(this);
        Gl.run(this);
        test("sound", () -> {
            int r = 44100, min = android.media.AudioTrack.getMinBufferSize(r, 12, 2); if (min <= 0) throw new AssertionError("buffer of " + min);
            android.media.AudioTrack a = new android.media.AudioTrack(3, r, 12, 2, min, 1); eq(a.getState(), 1); a.play();
            short[] b = new short[r / 5 * 2]; long t = System.nanoTime(); int at = 0; while (at < b.length) { int n = a.write(b, at, b.length - at); if (n <= 0) throw new AssertionError("write: " + n); at += n; }
            while (a.getPlaybackHeadPosition() < r / 5 && System.nanoTime() - t < 2000000000L) Thread.sleep(5);
            t = (System.nanoTime() - t) / 1000000; eq(a.getPlaybackHeadPosition(), r / 5); if (t < 170 || t > 700) throw new AssertionError("200 ms of sound took " + t + " ms"); a.stop(); a.release();
        });
        test("signature", () -> { android.content.pm.PackageInfo i = getPackageManager().getPackageInfo(getPackageName(), android.content.pm.PackageManager.GET_SIGNATURES); eq(hex(MessageDigest.getInstance("SHA-256").digest(i.signatures[0].toByteArray())), prop("debug.sig")); });
        String port = prop("debug.port");
        if (port.isEmpty()) return;
        String base = "http://10.0.2.2:" + port;
        test("http get", () -> { HttpURLConnection c = (HttpURLConnection) new URL(base + "/hello").openConnection(); eq(c.getResponseCode(), 200); eq(new String(all(c.getInputStream())), "hail from server"); });
        test("http post", () -> { HttpURLConnection c = (HttpURLConnection) new URL(base + "/echo").openConnection(); c.setDoOutput(true); byte[] b = new byte[100000]; new Random(1).nextBytes(b); c.getOutputStream().write(b); eq(Arrays.equals(all(c.getInputStream()), b), true); });
        test("http 2 MB x 4", () -> { ExecutorService x = Executors.newFixedThreadPool(4); List<Future<Integer>> l = new ArrayList<>(); for (int i = 0; i < 4; i++) l.add(x.submit(() -> all(new URL(base + "/big").openStream()).length)); for (Future<Integer> f : l) eq(f.get(), 2 << 20); x.shutdown(); });
        test("downloads", () -> {
            android.app.DownloadManager m = getSystemService(android.app.DownloadManager.class); File f = new File("/sdcard/Download/test.bin"); f.delete();
            long[] got = { -1 }; CountDownLatch l = new CountDownLatch(1); BroadcastReceiver r = new BroadcastReceiver() { public void onReceive(Context c, Intent i) { got[0] = i.getLongExtra(android.app.DownloadManager.EXTRA_DOWNLOAD_ID, -1); l.countDown(); } };
            registerReceiver(r, new IntentFilter(android.app.DownloadManager.ACTION_DOWNLOAD_COMPLETE));
            long id = m.enqueue(new android.app.DownloadManager.Request(android.net.Uri.parse(base + "/big")).setTitle("Test").setMimeType("application/octet-stream").addRequestHeader("X-Instrument", "1").setDestinationInExternalPublicDir("Download", "test.bin"));
            eq(l.await(8, TimeUnit.SECONDS), true); eq(got[0], id); unregisterReceiver(r); eq(f.length(), 2L << 20);
            try (Cursor c = m.query(new android.app.DownloadManager.Query().setFilterById(id).setFilterByStatus(android.app.DownloadManager.STATUS_SUCCESSFUL))) { eq(c.moveToFirst(), true); eq(c.getString(c.getColumnIndexOrThrow("title")), "Test"); eq(c.getLong(c.getColumnIndexOrThrow("bytes_so_far")), 2L << 20); eq(c.getString(c.getColumnIndexOrThrow("local_uri")), "file:///storage/emulated/0/Download/test.bin"); }
            android.net.Uri u = m.getUriForDownloadedFile(id); eq(all(getContentResolver().openInputStream(u)).length, 2 << 20); eq(m.getMimeTypeForDownloadedFile(id), "application/octet-stream");
            eq(m.remove(id), 1); eq(f.exists(), false); try (Cursor c = m.query(new android.app.DownloadManager.Query().setFilterById(id))) { eq(c.getCount(), 0); }
            long bad = m.enqueue(new android.app.DownloadManager.Request(android.net.Uri.parse(base + "/not-there")).setDestinationInExternalFilesDir(this, null, "x")); int st = 0, why = 0;
            for (int i = 0; i < 100 && st != android.app.DownloadManager.STATUS_FAILED; i++) { Thread.sleep(50); try (Cursor c = m.query(new android.app.DownloadManager.Query().setFilterById(bad))) { c.moveToFirst(); st = c.getInt(c.getColumnIndexOrThrow("status")); why = c.getInt(c.getColumnIndexOrThrow("reason")); } }
            eq(st, android.app.DownloadManager.STATUS_FAILED); eq(why, 404); m.remove(bad);
        });
        test("refused", () -> { try { new Socket("127.0.0.1", 1); eq(1, 2); } catch (ConnectException e) { } });
        test("the computer is another one", () -> { for (String h : new String[] { "127.0.0.1", "localhost", "10.0.2.16" }) try { new Socket(h, Integer.parseInt(port)); eq(h, "nobody"); } catch (ConnectException e) { } try (Socket s = new Socket("10.0.2.2", Integer.parseInt(port))) { eq(s.getInetAddress().getHostAddress() + s.getLocalAddress().getHostAddress(), "10.0.2.210.0.2.16"); } });
        test("timeout", () -> { Socket s = new Socket("10.0.2.2", Integer.parseInt(port)); s.setSoTimeout(80); long t = System.nanoTime(); try { s.getInputStream().read(); eq(1, 2); } catch (SocketTimeoutException e) { } eq((System.nanoTime() - t) / 1000000 < 400, true); s.close(); });
        test("available", () -> {
            try (Socket s = new Socket("10.0.2.2", Integer.parseInt(port))) {
                InputStream i = s.getInputStream(); eq(i.available(), 0); s.getOutputStream().write("GET /hello HTTP/1.0\r\n\r\n".getBytes()); long end = System.currentTimeMillis() + 3000; while (i.available() == 0 && System.currentTimeMillis() < end) Thread.sleep(1);
                StringBuilder b = new StringBuilder(); while (System.currentTimeMillis() < end && !b.toString().endsWith("server")) { byte[] x = new byte[i.available()]; eq(i.read(x), x.length); b.append(new String(x)); if (x.length == 0) Thread.sleep(1); } eq(b.toString().endsWith("hail from server"), true); eq(i.available(), 0);
            }
            File f = new File(getCacheDir(), "left"); try (FileOutputStream o = new FileOutputStream(f)) { o.write(new byte[10]); } try (FileInputStream i = new FileInputStream(f)) { eq(i.available(), 10); i.read(new byte[4]); eq(i.available(), 6); } f.delete();
        });
        test("skip", () -> {
            // where nobody can seek, what is skipped is read
            android.os.ParcelFileDescriptor[] p = android.os.ParcelFileDescriptor.createPipe(); try (OutputStream o = new android.os.ParcelFileDescriptor.AutoCloseOutputStream(p[1])) { o.write("0123456789".getBytes()); }
            try (InputStream i = new android.os.ParcelFileDescriptor.AutoCloseInputStream(p[0])) { eq(i.skip(4), 4L); eq(i.read(), (int) '4'); eq(i.skip(0), 0L); eq(i.skip(-1), 0L); eq(i.skip(100), 5L); eq(i.read(), -1); }
            try (InputStream i = Runtime.getRuntime().exec(new String[] { "echo", "0123456789" }).getInputStream()) { eq(i.skip(4), 4L); eq(i.read(), (int) '4'); }
            // a stream of a known length skips to where it begins, also if that is 0
            p = android.os.ParcelFileDescriptor.createSocketPair(); try (OutputStream o = new android.os.ParcelFileDescriptor.AutoCloseOutputStream(p[1]); InputStream i = new android.content.res.AssetFileDescriptor(p[0], 0, 3).createInputStream()) { o.write("abc".getBytes()); eq(new String(all(i)), "abc"); }
            File f = new File(getCacheDir(), "skipped"); write(f, "0123456789");
            try (FileInputStream i = new FileInputStream(f)) { eq(i.skip(4), 4L); eq(i.read(), (int) '4'); eq(i.skip(-2), -2L); eq(i.read(), (int) '3'); try { i.skip(-5); eq(1, 2); } catch (IOException e) { eq(e.getMessage(), "Invalid argument"); } eq(i.skip(100), 100L); eq(i.read(), -1); } f.delete();
        });
        test("selector", () -> {
            Selector q = Selector.open(); SocketChannel c = SocketChannel.open(); c.configureBlocking(false); byte[] ask = "GET /hello HTTP/1.0\r\n\r\n".getBytes(); boolean now = c.connect(new InetSocketAddress("10.0.2.2", Integer.parseInt(port))); if (now) c.write(ByteBuffer.wrap(ask)); c.register(q, now ? SelectionKey.OP_READ : SelectionKey.OP_CONNECT);
            StringBuilder s = new StringBuilder(); long end = System.currentTimeMillis() + 3000;
            while (System.currentTimeMillis() < end && !s.toString().endsWith("server")) { q.select(500); for (Iterator<SelectionKey> i = q.selectedKeys().iterator(); i.hasNext();) { SelectionKey k = i.next(); i.remove(); if (k.isConnectable()) { c.finishConnect(); c.write(ByteBuffer.wrap(ask)); k.interestOps(SelectionKey.OP_READ); } else if (k.isReadable()) { ByteBuffer b = ByteBuffer.allocate(4096); int n = c.read(b); if (n < 0) end = 0; else s.append(new String(b.array(), 0, n)); } } }
            c.close(); q.close(); eq(s.substring(Math.max(0, s.length() - 16)), "hail from server");
            // what the system refuses is an IOException, which apps catch
            try (SocketChannel d = SocketChannel.open()) { d.connect(new InetSocketAddress("127.0.0.1", 1)); eq(1, 2); } catch (ConnectException e) { eq(e.getMessage(), "Connection refused"); }
            try (SocketChannel d = SocketChannel.open(new InetSocketAddress("10.0.2.2", Integer.parseInt(port)))) {
                d.configureBlocking(false); ByteBuffer b = ByteBuffer.allocate(10); eq(d.read(b), 0); d.configureBlocking(true);
                d.write(ByteBuffer.wrap("GET /cut HTTP/1.0\r\n\r\n".getBytes())); try { eq(d.read(b), -2); } catch (IOException e) { eq(e.getMessage(), "Connection reset by peer"); }
            }
        });
        test("datagrams through a channel", () -> {
            // to everybody: it depends on the network whether that leads anywhere, but nobody forbids it
            try (DatagramSocket d = new DatagramSocket()) { eq(d.getBroadcast(), true); d.send(new DatagramPacket(new byte[3], 3, InetAddress.getByName("255.255.255.255"), 7359)); } catch (IOException e) { eq(String.valueOf(e.getMessage()).contains("EACCES"), false); }
            try (MulticastSocket m = new MulticastSocket(0)) { m.joinGroup(InetAddress.getByName("239.255.255.250")); m.leaveGroup(InetAddress.getByName("239.255.255.250")); }
            InetSocketAddress to = new InetSocketAddress(InetAddress.getByName("10.0.2.2"), Integer.parseInt(port));
            try (java.nio.channels.DatagramChannel c = java.nio.channels.DatagramChannel.open(); java.nio.channels.Selector l = java.nio.channels.Selector.open()) {
                java.nio.ByteBuffer in = java.nio.ByteBuffer.allocate(64);
                eq(c.send(java.nio.ByteBuffer.wrap("ping".getBytes()), to), 4); eq(c.receive(in), to); eq(in.position() > 0, true);
                // now without waiting, connected, and in pieces
                c.configureBlocking(false); in.clear(); eq(c.receive(in) == null, true); c.register(l, java.nio.channels.SelectionKey.OP_READ); c.connect(to);
                eq(c.write(new java.nio.ByteBuffer[] { java.nio.ByteBuffer.wrap("pi".getBytes()), java.nio.ByteBuffer.wrap("ng".getBytes()) }), 4L); eq(l.select(2000), 1); eq(c.read(in) > 0, true); eq(c.read(in), 0);
            }
        });
        test("pieces, and nothing there", () -> {
            // a channel that does not wait says 0, however many buffers it is given, and leaves them alone
            java.nio.ByteBuffer[] v = { java.nio.ByteBuffer.allocate(3), java.nio.ByteBuffer.allocate(5) };
            java.nio.channels.Pipe p = java.nio.channels.Pipe.open(); p.source().configureBlocking(false); eq(p.source().read(v), 0L); eq(v[0].position() + v[1].position(), 0);
            p.sink().write(java.nio.ByteBuffer.wrap("halo".getBytes())); eq(p.source().read(v), 4L); eq(v[0].position() + " " + v[1].position(), "3 1"); eq(p.source().read(v), 0L); p.sink().close(); eq(p.source().read(v), -1L); p.source().close();
            for (java.nio.ByteBuffer b : v) b.clear();
            try (java.nio.channels.DatagramChannel c = java.nio.channels.DatagramChannel.open()) { c.connect(new InetSocketAddress("10.0.2.2", Integer.parseInt(port))); c.configureBlocking(false); eq(c.read(v), 0L); eq(v[0].position() + v[1].position(), 0); }
            try (ServerSocket l = new ServerSocket(0, 1, InetAddress.getByName("127.0.0.1")); java.nio.channels.SocketChannel c = java.nio.channels.SocketChannel.open(new InetSocketAddress("127.0.0.1", l.getLocalPort())); Socket o = l.accept()) {
                c.configureBlocking(false); eq(c.read(v), 0L); eq(v[0].position() + v[1].position(), 0);
                // more than fits: what has gone is counted, and then nothing goes
                java.nio.ByteBuffer[] w = { java.nio.ByteBuffer.allocate(1 << 20), java.nio.ByteBuffer.allocate(1 << 20) }; long all = 0; int none = 0;
                for (int i = 0; i < 400 && none == 0; i++) { w[0].clear(); w[1].clear(); long n = c.write(w); eq(n >= 0 && n <= 2 << 20 && n == w[0].position() + w[1].position(), true); all += n; if (n == 0) none++; }
                eq(none, 1); InputStream in = o.getInputStream(); byte[] b = new byte[65536]; long got = 0; while (got < all) { int n = in.read(b); if (n < 0) break; got += n; } eq(got, all);
            }
        });
        test("a datagram channel that is free again", () -> {
            InetSocketAddress far = new InetSocketAddress("10.0.2.2", Integer.parseInt(port));
            try (java.nio.channels.DatagramChannel c = java.nio.channels.DatagramChannel.open(); java.nio.channels.DatagramChannel a = java.nio.channels.DatagramChannel.open(); java.nio.channels.DatagramChannel b = java.nio.channels.DatagramChannel.open()) {
                a.send(ByteBuffer.wrap("ping".getBytes()), far); b.send(ByteBuffer.wrap("ping".getBytes()), far); InetSocketAddress to = new InetSocketAddress("127.0.0.1", b.socket().getLocalPort());
                c.connect(new InetSocketAddress("127.0.0.1", a.socket().getLocalPort())); c.disconnect(); eq(c.isConnected(), false);
                // somebody else can answer now
                eq(c.send(ByteBuffer.wrap("this".getBytes()), to), 4); c.configureBlocking(false); b.configureBlocking(false); SocketAddress who = heard(b, "this"); eq(b.send(ByteBuffer.wrap("one".getBytes()), who), 3); eq(heard(c, "one"), to);
                // and it can belong to another one
                c.connect(to); eq(c.write(ByteBuffer.wrap("last".getBytes())), 4); eq(heard(b, "last") != null, true);
            }
        });
        test("datagram", () -> { DatagramSocket s = new DatagramSocket(); s.setSoTimeout(1000); byte[] b = "ping".getBytes(); s.send(new DatagramPacket(b, 4, InetAddress.getByName("10.0.2.2"), Integer.parseInt(port))); DatagramPacket p = new DatagramPacket(new byte[100], 100); s.receive(p); eq(new String(p.getData(), 0, p.getLength()), "pong ping"); eq(p.getPort(), Integer.parseInt(port)); s.close(); });
        test("datagrams on the main thread", () -> {
            // nothing is sent and nobody waits when one is connected, so Android lets that pass there: its own questions to a name server sort the addresses in the answer that way. A connection is something else
            java.util.concurrent.FutureTask<Boolean> f = new java.util.concurrent.FutureTask<>(() -> {
                InetAddress here = InetAddress.getByAddress(new byte[] { 127, 0, 0, 1 }); FileDescriptor u = android.system.Os.socket(android.system.OsConstants.AF_INET, android.system.OsConstants.SOCK_DGRAM, 0);
                try { android.system.Os.connect(u, here, 9); eq(((InetSocketAddress) android.system.Os.getsockname(u)).getAddress(), here); } finally { android.system.Os.close(u); }
                FileDescriptor c = android.system.Os.socket(android.system.OsConstants.AF_INET, android.system.OsConstants.SOCK_STREAM, 0);
                try { android.system.Os.connect(c, here, 9); return false; } catch (android.os.NetworkOnMainThreadException e) { return true; } finally { android.system.Os.close(c); }
            });
            runOnUiThread(f); eq(f.get(), true);
        });
        test("questions to the name server", () -> {
            // a small one of our own: first it says something to somebody else, then what is not the whole answer, and that comes over a connection
            byte[] q = { 7, 9, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0, 9, 'l', 'o', 'c', 'a', 'l', 'h', 'o', 's', 't', 0, 0, 1, 0, 1 }, whole = Arrays.copyOf(q, 3000); whole[2] = (byte) 0x80; whole[2999] = 5;
            try (DatagramSocket u = new DatagramSocket(new InetSocketAddress("127.0.0.1", 0)); ServerSocket t = new ServerSocket(u.getLocalPort(), 5, InetAddress.getByName("127.0.0.1"))) {
                Throwable[] bad = new Throwable[1]; Thread w = new Thread(() -> { try {
                    u.setSoTimeout(5000); t.setSoTimeout(5000); DatagramPacket p = new DatagramPacket(new byte[99], 99); u.receive(p); eq(Arrays.equals(Arrays.copyOf(p.getData(), p.getLength()), q), true);
                    p.setData(new byte[20]); u.send(p); byte[] b = q.clone(); b[2] = (byte) 0x82; p.setData(b); u.send(p);
                    try (Socket s = t.accept()) { DataInputStream i = new DataInputStream(s.getInputStream()); b = new byte[i.readUnsignedShort()]; i.readFully(b); eq(Arrays.equals(b, q), true); DataOutputStream o = new DataOutputStream(s.getOutputStream()); o.writeShort(3000); o.write(whole, 0, 1000); o.flush(); Thread.sleep(20); o.write(whole, 1000, 2000); }
                } catch (Throwable e) { bad[0] = e; } }); w.start();
                java.lang.reflect.Method ask = Class.forName("tinydroid.Names").getDeclaredMethod("ask", List.class, byte[].class, int.class); ask.setAccessible(true);
                eq(Arrays.equals((byte[]) ask.invoke(null, Arrays.asList(new InetSocketAddress("127.0.0.1", u.getLocalPort())), q, 1), whole), true); w.join(); if (bad[0] != null) throw new Exception(bad[0]);
            }
            // the one of this computer, if it says anything: an answer to this question or an error, once, and nothing after somebody has lost interest
            android.net.DnsResolver r = android.net.DnsResolver.getInstance(); List<Object> got = Collections.synchronizedList(new ArrayList<>()); android.os.CancellationSignal no = new android.os.CancellationSignal();
            r.rawQuery(null, q, android.net.DnsResolver.FLAG_NO_RETRY, getMainExecutor(), no, new android.net.DnsResolver.Callback<byte[]>() { public void onAnswer(byte[] a, int c) { got.add(a); got.add(c); } public void onError(android.net.DnsResolver.DnsException e) { got.add(e); } });
            r.query(null, "localhost", android.net.DnsResolver.FLAG_EMPTY, getMainExecutor(), no, new android.net.DnsResolver.Callback<List<InetAddress>>() { public void onAnswer(List<InetAddress> a, int c) { got.add(a); } public void onError(android.net.DnsResolver.DnsException e) { got.add(e); } });
            for (int i = 0; i < 60 && got.size() < 3; i++) Thread.sleep(50); no.cancel(); int n = got.size(); Thread.sleep(100); eq(got.size(), n);
            for (Object o : got) if (o instanceof byte[]) { byte[] a = (byte[]) o; eq(a[0] + a[1], 16); eq(a[2] < 0, true); eq(got.contains(a[3] & 15), true); } else if (o instanceof Exception) eq(((Exception) o).getCause() instanceof android.system.ErrnoException || ((android.net.DnsResolver.DnsException) o).code == android.net.DnsResolver.ERROR_PARSE, true);
            android.util.Log.i("Suite", "the name server: " + got);
        });
        test("channels with several buffers at once", () -> {
            File f = new File(getFilesDir(), "many"); ByteBuffer[] in = new ByteBuffer[40], out = new ByteBuffer[40]; for (int i = 0; i < 40; i++) { in[i] = ByteBuffer.allocateDirect(i * 100); while (in[i].hasRemaining()) in[i].put((byte) (i * 7 + in[i].position())); in[i].flip(); out[i] = i % 2 == 0 ? ByteBuffer.allocate(i * 100) : ByteBuffer.allocateDirect(i * 100); }
            try (FileOutputStream o = new FileOutputStream(f); FileInputStream i = new FileInputStream(f)) { eq(o.getChannel().write(in), 78000L); eq(i.getChannel().read(out), 78000L); eq(i.getChannel().read(new ByteBuffer[] { ByteBuffer.allocate(5) }), -1L); }
            for (int i = 0; i < 40; i++) { in[i].flip(); out[i].flip(); eq(out[i], in[i]); in[i].rewind(); out[i].clear(); }
            java.nio.channels.Pipe p = java.nio.channels.Pipe.open(); eq(p.sink().write(in, 0, 20), 19000L); p.sink().close(); eq(p.source().read(out, 0, 30), 19000L); eq(p.source().read(out, 0, 30), -1L); eq(out[19].flip(), in[19].rewind()); f.delete();
        });
        test("datagrams within the device", () -> {
            InetAddress home = InetAddress.getByName("127.0.0.1");
            try (DatagramSocket s = new DatagramSocket(); DatagramSocket c = new DatagramSocket(null); DatagramSocket x = new DatagramSocket()) {
                eq(s.getLocalPort() > 1023 && s.getLocalPort() != x.getLocalPort(), true); c.setSoTimeout(3000); s.setSoTimeout(3000);
                Thread t = new Thread(() -> { try { for (int i = 0; i < 3; i++) { DatagramPacket p = new DatagramPacket(new byte[2000], 2000); s.receive(p); p.setData(("re " + p.getLength()).getBytes()); s.send(p); } } catch (IOException e) { } }); t.start(); Thread.sleep(20);
                c.connect(home, s.getLocalPort());
                for (int n : new int[] { 1, 5, 1400 }) { c.send(new DatagramPacket(new byte[n], n)); x.send(new DatagramPacket(new byte[1], 1, home, c.getLocalPort())); DatagramPacket p = new DatagramPacket(new byte[100], 100); c.receive(p); eq(new String(p.getData(), 0, p.getLength()), "re " + n); eq(p.getPort(), s.getLocalPort()); }
                t.join(); x.send(new DatagramPacket(new byte[0], 0, home, s.getLocalPort())); DatagramPacket e0 = new DatagramPacket(new byte[9], 9); s.receive(e0); eq(e0.getLength() + e0.getPort(), x.getLocalPort());
                try { new DatagramSocket(s.getLocalPort()); eq(1, 2); } catch (BindException e) { }
                try { x.setSoTimeout(50); x.receive(new DatagramPacket(new byte[9], 9)); eq(1, 2); } catch (SocketTimeoutException e) { }
            }
            try (MulticastSocket a = new MulticastSocket(5353); MulticastSocket b = new MulticastSocket(5353)) { eq(a.getLocalPort() + b.getLocalPort(), 10706); eq(a.getInterface().isAnyLocalAddress(), true); }
            java.nio.channels.Selector q = java.nio.channels.Selector.open();
            try (java.nio.channels.DatagramChannel a = java.nio.channels.DatagramChannel.open(); DatagramSocket b = new DatagramSocket()) {
                a.socket().bind(new InetSocketAddress(0)); a.configureBlocking(false); a.register(q, java.nio.channels.SelectionKey.OP_READ); eq(q.select(20), 0);
                b.send(new DatagramPacket(new byte[7], 7, InetAddress.getByName("10.0.2.16"), a.socket().getLocalPort())); eq(q.select(3000), 1);
                ByteBuffer g = ByteBuffer.allocate(99); eq(((InetSocketAddress) a.receive(g)).getPort(), b.getLocalPort()); eq(g.position(), 7);
                q.close(); a.configureBlocking(true); b.connect(new InetSocketAddress("127.0.0.1", a.socket().getLocalPort())); SocketAddress to = b.getLocalSocketAddress();
                a.connect(to); g.clear(); g.put(new byte[] { 1, 2, 3 }).flip(); eq(a.write(new ByteBuffer[] { g, ByteBuffer.wrap(new byte[4]) }), 7L); DatagramPacket p = new DatagramPacket(new byte[9], 9); b.setSoTimeout(3000); b.receive(p); eq(p.getLength() + p.getData()[2], 10);
                b.send(new DatagramPacket(new byte[6], 6)); g.clear(); eq(a.read(g), 6); a.disconnect(); a.configureBlocking(false); eq(a.receive(g), null); eq(a.isConnected(), false);
            }
        });
        // the computer reads its files for each of them, into memory that has been packed since the last time (TINYDROID_STEPS)
        test("lookup, now and then", () -> {
            java.lang.reflect.Method forget = java.net.InetAddress.class.getMethod("clearDnsCache"); int bad = 0;
            // places in the program's heap that are as big as what a file is read into, each between two that stay
            Class<?> u = Class.forName("sun.misc.Unsafe"); java.lang.reflect.Field f = u.getDeclaredField("theUnsafe"); f.setAccessible(true); Object un = f.get(null);
            java.lang.reflect.Method take = u.getMethod("allocateMemory", long.class), give = u.getMethod("freeMemory", long.class); long[] at = new long[1200];
            for (int i = 0; i < at.length; i++) at[i] = (long) take.invoke(un, 4088L);
            for (int i = 0; i < at.length; i += 2) give.invoke(un, at[i]);
            // it is packed while somebody works
            boolean[] end = { false }; Thread w = new Thread(() -> { Object[] some = new Object[64]; for (int i = 0; !end[0]; i++) { some[i & 63] = new byte[900]; if ((i & 1023) == 0) Thread.yield(); } }); w.start();
            for (int i = 0; i < 20; i++) { Thread.sleep(90); forget.invoke(null); try { java.net.InetAddress.getAllByName("localhost"); } catch (java.net.UnknownHostException e) { bad++; } }
            end[0] = true; w.join(); for (int i = 1; i < at.length; i += 2) give.invoke(un, at[i]); eq(bad, 0);
        });
        test("lookup", () -> { eq(InetAddress.getByName("localhost").getHostAddress(), "127.0.0.1"); try { InetAddress.getByName("not.there.invalid"); eq(1, 2); } catch (UnknownHostException e) { } });
    }
}
