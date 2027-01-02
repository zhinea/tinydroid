package tinydroid;

import android.content.Intent;
import android.content.IntentFilter;
import android.content.pm.*;
import android.content.res.*;
import android.graphics.*;
import android.graphics.drawable.*;
import android.util.DisplayMetrics;
import java.io.*;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

import static tinydroid.Sys.tr;

/**
 * What is installed. An APK is opened once, when it is first seen; from then on
 * a few hundred bytes of text and one small picture answer for it, however big
 * the app is.
 */
public final class Apps {
    public static final class App {
        public String file, pkg, label, main, version;
        /** The page that it has for televisions, empty if there is none; on one of them `main` is this one */
        String tv = "";
        private void pick() { if (Boot.tv() && !tv.isEmpty()) main = tv; }
        public int code, target, icon, theme;
        public long size, time;
        public boolean home, system;
        /** Is its name in the language of the device? It may have been looked into when that was another one. */
        public boolean named;
        /** Memory in KiB the app used when it was last left, 0 if unknown. */
        public int ram() { try { return Integer.parseInt(read(new File(DIR, key(file) + ".ram")).trim()); } catch (Exception e) { return 0; } }
        public Bitmap icon() { return BitmapFactory.decodeFile(known(file, ".png").getPath()); }
        public boolean saved() { return state(pkg).exists(); }
    }
    static final File DIR = new File("/data/system/apps");
    /** Counts what comes and goes, for a home screen that is there meanwhile */
    public static int turn;
    /** Apps that come with the system were looked into when the image was made. */
    static final File BUILTIN = new File("/system/etc/apps");
    static File known(String file, String ext) { File f = new File(DIR, key(file) + ext); return f.exists() || !file.startsWith("/system/") ? f : new File(BUILTIN, key(file) + ext); }
    static final int ICON = 56;
    static String key(String file) { return file.substring(1).replace('/', '-'); }
    static File state(String pkg) { return new File("/data/system/state", pkg); }

    static String read(File f) throws IOException {
        try (FileInputStream i = new FileInputStream(f)) { byte[] b = new byte[(int) f.length()]; int n = 0, k; while (n < b.length && (k = i.read(b, n, b.length - n)) > 0) n += k; return new String(b, 0, n, "UTF-8"); }
    }
    static void write(File f, byte[] b) {
        f.getParentFile().mkdirs();
        // somebody may read it meanwhile, or this process may end: it is there completely, or as it was. (Windows does not replace a file that somebody has open)
        File n = new File(f.getPath() + "." + android.os.Process.myTid() + "~");
        try { try (FileOutputStream o = new FileOutputStream(n)) { o.write(b); } if (!n.renameTo(f)) try (FileOutputStream o = new FileOutputStream(f)) { o.write(b); } } catch (IOException e) { android.util.Log.w("tinydroid", "write " + f, e); } finally { n.delete(); }
    }
    /** APK files and folders of those that belong together, whether anything is known about them or not. */
    static List<File> files() {
        ArrayList<File> l = new ArrayList<>();
        for (String d : new String[] { "/system/app", "/data/app" }) { File[] f = new File(d).listFiles(); if (f != null) for (File x : f) if (x.getName().toLowerCase(java.util.Locale.ROOT).endsWith(".apk") || !x.getName().startsWith(".") && new File(x, "base.apk").exists()) l.add(x); }
        return l;
    }
    /** Is this file there for this run only? */
    static boolean lent(File f) { return Arrays.asList(android.os.SystemProperties.get("tinydroid.lent").split("/")).contains(f.getName()); }
    /** The languages of the device, in which an app was asked for its name */
    public static String tongues() { return android.os.SystemProperties.get("tinydroid.locales"); }
    /** Can the program replace itself with a newer one? It says so (host/src/update.rs), and listens only while the home screen runs. */
    public static boolean updates() { return !android.os.SystemProperties.get("tinydroid.update").isEmpty() && Pm.get().app.packageName.equals("id.tinydroid.home"); }
    /** Above so many MB memory is packed (--budget). Never 0, because the home screen divides by it. */
    public static int budget() { return Math.max(1, android.os.SystemProperties.getInt("tinydroid.budget", 50)); }
    static App load(File f) {
        try {
            String[] s = read(known(f.getPath(), ".txt")).split("\n", -1);
            App a = new App();
            long size = Bundles.size(f.getPath());
            if (!s[0].equals("3 " + size)) return null;
            a.file = f.getPath(); a.pkg = s[1]; a.label = s[2]; a.main = s[3]; a.version = s[4]; a.tv = s[6]; a.pick();
            String[] n = s[5].split(" ");
            a.code = Integer.parseInt(n[0]); a.target = Integer.parseInt(n[1]); a.icon = Integer.parseInt(n[2]); a.theme = Integer.parseInt(n[3]); a.home = n[4].equals("1");
            a.size = size; a.time = f.lastModified(); a.system = a.file.startsWith("/system/"); a.named = a.system || n.length > 5 && n[5].equals(tongues());
            return a;
        } catch (Exception e) { return null; }
    }
    /** Apps that are known already. */
    public static List<App> list() { ArrayList<App> l = new ArrayList<>(); for (File f : files()) { App a = load(f); if (a != null) l.add(a); } return l; }
    /** Files nobody has looked into yet. A name without a file (a link that leads nowhere) is none: somebody would try it again and again. */
    public static List<String> fresh() {
        ArrayList<String> l = new ArrayList<>();
        for (File f : files()) if (load(f) == null && f.exists()) l.add(f.getPath());
        String[] n = Bundles.IN.list();
        if (n != null) for (String s : n) { String f = Bundles.IN + "/" + s; if (!s.startsWith(".") && Bundles.named(s) && !Bundles.tried.contains(f)) l.add(f.equals(Bundles.wanted) ? 0 : l.size(), f); }
        return l;
    }
    /** Files lent for this run (--app) are known from the start: look into them once, before the first app can ask for one by name. */
    static void lent() { if (!android.os.SystemProperties.get("tinydroid.lent").isEmpty()) for (String f : fresh()) if (f.startsWith("/data/app/") && !f.equals(Bundles.wanted) && lent(new File(f))) add(f); }
    static App find(String pkg) { for (App a : list()) if (a.pkg.equals(pkg)) return a; return null; }

    // ---- what apps take from each other ----
    static final class Door { App app; String name, label; }
    /** The filters for things that are sent or opened lie next to what else is known about an app, read when somebody shares. */
    private static void doors(String file, PackageParser.Package p) {
        android.os.Parcel q = android.os.Parcel.obtain();
        ArrayList<Object[]> l = new ArrayList<>();
        for (PackageParser.Activity x : p.activities) for (IntentFilter i : x.intents) if (x.info.enabled && i.hasCategory(Intent.CATEGORY_DEFAULT) && (i.hasAction(Intent.ACTION_SEND) || i.hasAction(Intent.ACTION_SEND_MULTIPLE) || i.hasAction(Intent.ACTION_EDIT) || i.hasAction(Intent.ACTION_VIEW) && (i.countDataSchemes() == 0 || i.hasDataScheme("content") || i.hasDataScheme("file")))) l.add(new Object[] { x, i });
        q.writeInt(l.size());
        for (Object[] o : l) { PackageParser.Activity x = (PackageParser.Activity) o[0]; q.writeString(x.info.name); q.writeString(x.info.nonLocalizedLabel == null ? "" : x.info.nonLocalizedLabel.toString()); ((IntentFilter) o[1]).writeToParcel(q, 0); }
        write(new File(DIR, key(file) + ".act"), q.marshall());
        q.recycle();
    }
    /** Components of other apps that take this; `name` is what the data is called. */
    static List<Door> doors(Intent i, String type, String name) {
        ArrayList<Door> l = new ArrayList<>();
        String act = String.valueOf(i.getAction());
        android.net.Uri u = act.startsWith(Intent.ACTION_SEND) ? null : android.net.Uri.parse("content://" + Store.DOCS + "/document/primary%3A" + android.net.Uri.encode(name));
        for (App a : list()) {
            if (a.home || a.pkg.equals(Pm.get().app.packageName)) continue;
            File f = new File(DIR, key(a.file) + ".act");
            android.os.Parcel p = android.os.Parcel.obtain();
            try {
                if (!f.exists()) doors(a.file, new PackageParser().parsePackage(new File(a.file), 0));
                byte[] b = java.nio.file.Files.readAllBytes(f.toPath());
                p.unmarshall(b, 0, b.length); p.setDataPosition(0);
                for (int n = p.readInt(); n > 0; n--) {
                    Door d = new Door(); d.app = a; d.name = p.readString(); d.label = p.readString();
                    if (d.label.isEmpty()) d.label = a.label;
                    IntentFilter x = IntentFilter.CREATOR.createFromParcel(p);
                    boolean twice = false;
                    for (Door o : l) twice |= o.app == a && o.name.equals(d.name);
                    if (!twice && x.match(act, type, u == null ? null : "content", u, null, "tinydroid") >= 0) l.add(d);
                }
            } catch (Exception e) { android.util.Log.w("tinydroid", "filters of " + a.pkg + ": " + e); } finally { p.recycle(); }
        }
        return l;
    }
    /** Have other people signed this APK than the app that is there, or can its signature not be checked? An update
     *  that is only signed the old way (v1), or whose signature does not cover what is in the file, may not take
     *  the place of an app and its data; it can still be installed once the old one is gone. */
    static boolean other(String file, App a) {
        if (a.system) return true;
        byte[][] t = Sys.certs(Bundles.base(a.file));
        if (t == null || t.length < 2) return true;
        for (String part : Bundles.parts(file)) {
            byte[][] s = verified(part);
            if (s == null || !Adb.same(s, t)) return true;
        }
        return false;
    }
    /** The certificates of the signing block (v2 or v3), once its signature has been shown to cover the file, in
     *  the shape Sys.certs gives: the scheme first, then the first certificate of every signer. Null when the
     *  signature cannot be checked, so that the certificates compared are the ones that were checked. The file
     *  is read once, in pieces, and only here, when an app would replace another one. */
    private static byte[][] verified(String file) {
        try (RandomAccessFile f = new RandomAccessFile(file, "r")) {
            long len = f.length();
            byte[] tail = new byte[(int) Math.min(len, 65557)];
            f.seek(len - tail.length); f.readFully(tail);
            int eocd = -1;
            for (int i = tail.length - 22; i >= 0; i--) if (u32(tail, i) == 0x06054b50 && i + 22 + u16(tail, i + 20) == tail.length) { eocd = i; break; }
            if (eocd < 0) return null;
            long cd = u32(tail, eocd + 16), cdSize = u32(tail, eocd + 12), eocdAt = len - tail.length + eocd;
            if (cd == 0xffffffffL || cdSize == 0xffffffffL || cd + cdSize != eocdAt || cd < 32) return null;
            byte[] foot = new byte[24]; f.seek(cd - 24); f.readFully(foot);
            if (!new String(foot, 8, 16, "UTF-8").equals("APK Sig Block 42")) return null;
            long blockSize = u64(foot, 0), blockAt = cd - blockSize - 8;
            if (blockSize < 24 || blockSize > 64 << 20 || blockAt < 0) return null;
            byte[] block = new byte[(int) blockSize + 8]; f.seek(blockAt); f.readFully(block);
            if (u64(block, 0) != blockSize) return null;
            byte[] value = null; int scheme = 0; java.util.HashSet<Integer> seen = new java.util.HashSet<>();
            for (int o = 8; o + 12 <= block.length - 24; ) {
                long n = u64(block, o); if (n < 4 || o + 8 + n > block.length - 24) return null;
                int id = (int) u32(block, o + 8);
                if (!seen.add(id)) return null;
                if (id == 0xf05368c0 || id == 0x7109871a && scheme == 0) { value = Arrays.copyOfRange(block, o + 12, (int) (o + 8 + n)); scheme = id == 0xf05368c0 ? 3 : 2; }
                o += 8 + n;
            }
            if (value == null) return null;
            // every signer: its signed data, the digests and certificates in it, and its signatures
            ArrayList<Object[]> signers = new ArrayList<>(); java.util.HashSet<String> digests = new java.util.HashSet<>();
            byte[] sequence = part(value, new int[] { 0 }); if (sequence == null) return null;
            for (byte[] signer : parts(sequence)) {
                int[] at = { 0 }; byte[] signed = part(signer, at); if (signed == null) return null;
                if (scheme == 3) at[0] += 8;
                byte[] signatures = part(signer, at); if (signatures == null) return null;
                byte[] publicKey = part(signer, at); if (publicKey == null) return null;
                int[] in = { 0 }; byte[] digestList = part(signed, in), certList = part(signed, in);
                if (digestList == null || certList == null) return null;
                ArrayList<byte[]> certs = parts(certList); if (certs.isEmpty()) return null;
                ArrayList<Object[]> sigs = new ArrayList<>();
                for (byte[] x : parts(signatures)) { int[] q = { 0 }; if (x.length < 4) return null; int alg = (int) u32(x, 0); byte[] sig = part(x, q = new int[] { 4 }); if (sig == null || name(alg) == null) continue; sigs.add(new Object[] { alg, sig }); digests.add(alg == 0x0102 || alg == 0x0104 || alg == 0x0202 ? "SHA-512" : "SHA-256"); }
                ArrayList<Object[]> want = new ArrayList<>();
                for (byte[] x : parts(digestList)) { if (x.length < 4) return null; byte[] d = part(x, new int[] { 4 }); if (d != null) want.add(new Object[] { (int) u32(x, 0), d }); }
                if (sigs.isEmpty()) return null;
                signers.add(new Object[] { signed, certs.get(0), sigs, want, publicKey });
            }
            if (signers.isEmpty()) return null;
            java.util.Map<String, byte[]> content = new java.util.HashMap<>();
            for (String d : digests) content.put(d, content(f, d, blockAt, cd, eocdAt, tail, eocd));
            ArrayList<byte[]> checked = new ArrayList<>(); checked.add(new byte[] { (byte) scheme });
            for (Object[] signer : signers) {
                java.security.PublicKey key = ((java.security.cert.X509Certificate) java.security.cert.CertificateFactory.getInstance("X.509").generateCertificate(new ByteArrayInputStream((byte[]) signer[1]))).getPublicKey();
                if (!Arrays.equals((byte[]) signer[4], key.getEncoded())) return null;
                boolean ok = false;
                for (Object[] sig : (ArrayList<Object[]>) signer[2]) {
                    int alg = (Integer) sig[0]; String digest = alg == 0x0102 || alg == 0x0104 || alg == 0x0202 ? "SHA-512" : "SHA-256";
                    boolean covers = false;
                    for (Object[] want : (ArrayList<Object[]>) signer[3]) covers |= (Integer) want[0] == alg && Arrays.equals((byte[]) want[1], content.get(digest));
                    if (!covers) continue;
                    java.security.Signature v = java.security.Signature.getInstance(name(alg));
                    if (alg == 0x0101 || alg == 0x0102) v.setParameter(new java.security.spec.PSSParameterSpec(digest, "MGF1", new java.security.spec.MGF1ParameterSpec(digest), digest.equals("SHA-512") ? 64 : 32, 1));
                    v.initVerify(key); v.update((byte[]) signer[0]);
                    try { ok |= v.verify((byte[]) sig[1]); } catch (java.security.SignatureException x) { }
                }
                if (!ok) return null;
                checked.add((byte[]) signer[1]);
            }
            return checked.toArray(new byte[0][]);
        } catch (Exception e) { android.util.Log.w("tinydroid", "signature of " + file + ": " + e); return null; }
    }
    private static String name(int alg) {
        switch (alg) {
            case 0x0101: case 0x0102: return "RSASSA-PSS";
            case 0x0103: return "SHA256withRSA"; case 0x0104: return "SHA512withRSA";
            case 0x0201: return "SHA256withECDSA"; case 0x0202: return "SHA512withECDSA";
            case 0x0301: return "SHA256withDSA";
            default: return null;
        }
    }
    /** The digest of an APK as the signing schemes define it: the parts before the signing block, the list of
     *  entries and its end, in chunks of 1 MiB. */
    private static byte[] content(RandomAccessFile f, String digest, long blockAt, long cd, long eocdAt, byte[] tail, int eocd) throws Exception {
        ArrayList<byte[]> chunks = new ArrayList<>(); byte[] buf = new byte[256 << 10];
        long[][] sections = { { 0, blockAt }, { cd, eocdAt } };
        for (long[] section : sections) for (long at = section[0]; at < section[1]; ) {
            long n = Math.min(1 << 20, section[1] - at);
            java.security.MessageDigest md = java.security.MessageDigest.getInstance(digest);
            md.update((byte) 0xa5); md.update(le32((int) n));
            f.seek(at);
            for (long left = n; left > 0; ) { int k = f.read(buf, 0, (int) Math.min(left, buf.length)); if (k < 0) throw new IOException("short file"); md.update(buf, 0, k); left -= k; }
            chunks.add(md.digest()); at += n;
        }
        byte[] end = Arrays.copyOfRange(tail, eocd, tail.length);
        System.arraycopy(le32((int) blockAt), 0, end, 16, 4);
        java.security.MessageDigest md = java.security.MessageDigest.getInstance(digest);
        md.update((byte) 0xa5); md.update(le32(end.length)); md.update(end); chunks.add(md.digest());
        md = java.security.MessageDigest.getInstance(digest);
        md.update((byte) 0x5a); md.update(le32(chunks.size()));
        for (byte[] c : chunks) md.update(c);
        return md.digest();
    }
    private static byte[] le32(int n) { return new byte[] { (byte) n, (byte) (n >> 8), (byte) (n >> 16), (byte) (n >> 24) }; }
    private static int u16(byte[] b, int o) { return b[o] & 255 | (b[o + 1] & 255) << 8; }
    private static long u32(byte[] b, int o) { return u16(b, o) | (long) u16(b, o + 2) << 16; }
    private static long u64(byte[] b, int o) { return u32(b, o) | u32(b, o + 4) << 32; }
    /** One length-prefixed piece, and where the next one begins */
    private static byte[] part(byte[] b, int[] at) {
        if (at[0] < 0 || at[0] + 4 > b.length) return null;
        long n = u32(b, at[0]); if (n > b.length - at[0] - 4) return null;
        byte[] r = Arrays.copyOfRange(b, at[0] + 4, (int) (at[0] + 4 + n)); at[0] += 4 + n; return r;
    }
    private static ArrayList<byte[]> parts(byte[] b) {
        ArrayList<byte[]> l = new ArrayList<>(); int[] at = { 0 };
        while (at[0] < b.length) { byte[] x = part(b, at); if (x == null) break; l.add(x); }
        return l;
    }
    /** An APK or a folder of them (`Bundles.order`) that was checked gets its place among the apps, that of an older version if there is one. `from`: the app that brought it */
    static App place(File apk, String pkg, String from) {
        App old = find(pkg);
        // who sees it hears that it has come. Another version is news for whoever has brought it, too, whether he sees it or not
        String by = from != null || old == null ? from : from(old);
        boolean brought = old != null && Pm.get().app != null && Pm.get().app.packageName.equals(by), saw = old != null && Pm.get().sees(old);
        boolean parts = apk.isDirectory();
        File to = new File(Bundles.IN, parts ? pkg : pkg + ".apk");
        to.getParentFile().mkdirs();
        if (old != null) { rm(state(pkg)); rm(new File("/data/app-lib/" + pkg)); forget(old); if (parts || !old.file.equals(to.getPath())) rm(new File(old.file)); }
        // one by one: Windows does not rename a folder as long as somebody reads one of the files in it
        if (parts) { rm(to); to.mkdirs(); for (String s : Bundles.parts(apk.getPath())) { File f = new File(s); if (!Store.move(f, new File(to, f.getName()))) { rm(to); return null; } } }
        else if (!Store.move(apk, to)) return null;
        to.setLastModified(System.currentTimeMillis());
        if (old != null && !old.file.equals(to.getPath())) moved(old.file, to.getPath());
        App a = add(to.getPath());
        if (a == null) { rm(to); return null; }
        if (from != null) write(new File(DIR, key(a.file) + ".from"), from.getBytes());
        turn++;
        Pm.get().changed(pkg);
        if (brought || Pm.get().sees(a)) Am.get().news(Intent.ACTION_PACKAGE_ADDED, pkg, old != null);
        if (brought || saw) Am.get().news(Intent.ACTION_PACKAGE_REPLACED, pkg, true);
        return a;
    }
    /** The app that has really brought this one, as long as it is there. Null for everything else: a file that somebody has opened from outside, adb, the system */
    static String from(App a) { File f = new File(DIR, key(a.file) + ".from"); try { String s = f.exists() ? read(f) : null; return s == null || s.equals(Pm.get().app.packageName) || find(s) != null ? s : null; } catch (IOException e) { return null; } }
    /**
     * A new file can be another version of an app that is there: it takes its place and keeps its data, if the same
     * people have signed it. Returns why it may not come in, else null. Files that were only lent for this run
     * (tinydroid some.apk) replace nothing.
     */
    static String arrive(String file) {
        File f = new File(file);
        if (!file.startsWith("/data/app/") || load(f) != null || lent(f)) return null;
        String pkg;
        try { pkg = new PackageParser().parsePackage(f, 0).packageName; } catch (PackageParser.PackageParserException e) { return null; }
        String why = Bundles.fits(file) ? null : tr("This app only has code for other processors, not for arm64-v8a.");
        for (App a : list()) if (why == null && a.pkg.equals(pkg) && !a.file.equals(file)) {
            if (other(file, a)) { why = tr("Its signature doesn't match the {0} that is already installed.", a.label); break; }
            rm(state(pkg)); rm(new File("/data/app-lib/" + pkg)); forget(a); moved(a.file, file);
            rm(new File(a.file));
            Pm.get().changed(pkg);
        }
        if (why == null) return null;
        rm(f);
        return tr("Not installed. {0}", why);
    }
    /** Name, icon and main activity of an APK, wherever it lies. */
    static Bitmap face(App a, PackageParser.Package p, String file) throws IOException {
        a.pkg = p.packageName; a.version = p.mVersionName == null ? "" : p.mVersionName; a.code = p.mVersionCode; a.target = p.applicationInfo.targetSdkVersion;
        PackageParser.Activity m = null, t = null;
        for (PackageParser.Activity x : p.activities) for (IntentFilter i : x.intents) if (i.hasAction(Intent.ACTION_MAIN)) {
            if (i.hasCategory(Intent.CATEGORY_HOME)) a.home = true;
            if (m == null && i.hasCategory(Intent.CATEGORY_LAUNCHER) && x.info.enabled) m = x;
            if (t == null && i.hasCategory(Intent.CATEGORY_LEANBACK_LAUNCHER) && x.info.enabled) t = x;
        }
        if (m == null && a.home) for (PackageParser.Activity x : p.activities) for (IntentFilter i : x.intents) if (m == null && i.hasCategory(Intent.CATEGORY_HOME)) m = x;
        int label = p.applicationInfo.labelRes; CharSequence name = p.applicationInfo.nonLocalizedLabel;
        a.icon = p.applicationInfo.icon; a.theme = p.applicationInfo.theme;
        if (m != null) a.main = m.info.name;
        // (one that is made for televisions only has its name and its picture there)
        if (t != null) { a.tv = t.info.name; if (m == null) m = t; }
        if (m != null) { if (m.info.labelRes != 0) label = m.info.labelRes; else if (m.info.nonLocalizedLabel != null) { name = m.info.nonLocalizedLabel; label = 0; } if (m.info.icon != 0) a.icon = m.info.icon; }
        int[] d = Sys.display();
        DisplayMetrics dm = new DisplayMetrics();
        dm.setToDefaults(); dm.densityDpi = d[2]; dm.density = dm.scaledDensity = d[2] / 160f; dm.widthPixels = d[0]; dm.heightPixels = d[1]; dm.xdpi = dm.ydpi = d[2];
        AssetManager.Builder q0 = new AssetManager.Builder().addApkAssets(ApkAssets.loadFromPath("/system/framework/framework-res.apk", ApkAssets.PROPERTY_SYSTEM));
        for (String s : Bundles.parts(file)) q0.addApkAssets(ApkAssets.loadFromPath(s));
        try (AssetManager am = q0.build()) {
            @SuppressWarnings("deprecation") Resources r = new Resources(am, dm, new Configuration(Boot.config()));
            if (label != 0) try { name = r.getText(label); } catch (Resources.NotFoundException e) { }
            a.label = name == null ? a.pkg : name.toString().replace('\n', ' ');
            int px = ICON * d[2] / 160;
            Bitmap b = Bitmap.createBitmap(px, px, Bitmap.Config.ARGB_8888);
            try {
                Drawable i = r.getDrawable(a.icon != 0 ? a.icon : android.R.drawable.sym_def_app_icon, null);
                Canvas c = new Canvas(b);
                if (i instanceof AdaptiveIconDrawable) {
                    // both layers reach 25 % beyond the visible square on every side
                    AdaptiveIconDrawable z = (AdaptiveIconDrawable) i;
                    Paint q = new Paint(1);
                    Bitmap k = Bitmap.createBitmap(px, px, Bitmap.Config.ARGB_8888);
                    Canvas kc = new Canvas(k);
                    for (Drawable y : new Drawable[] { z.getBackground(), z.getForeground() }) if (y != null) { y.setBounds(-px / 4, -px / 4, px + px / 4, px + px / 4); y.draw(kc); }
                    q.setShader(new BitmapShader(k, Shader.TileMode.CLAMP, Shader.TileMode.CLAMP));
                    c.drawRoundRect(0, 0, px, px, px * 0.27f, px * 0.27f, q);
                    k.recycle();
                } else { i.setBounds(0, 0, px, px); i.draw(c); }
            } catch (Throwable e) { android.util.Log.w("tinydroid", "icon of " + a.pkg + ": " + e); }
            return b;
        }
    }
    /** Look into an APK and remember what matters. */
    public static App add(String file) {
        try {
            if (Bundles.named(file)) return Bundles.arrived(file);
            String why = arrive(file);
            if (why != null) { Sys.host("toast 6000 " + why); return null; }
            File f = new File(file);
            PackageParser.Package p = new PackageParser().parsePackage(f, 0);
            App a = new App();
            a.file = file; a.main = ""; a.size = Bundles.size(file); a.time = f.lastModified();
            // (before its name: should that be another language by then, the app is asked once more)
            String in = tongues();
            Bitmap b = face(a, p, file);
            ByteArrayOutputStream o = new ByteArrayOutputStream();
            b.compress(Bitmap.CompressFormat.PNG, 100, o);
            b.recycle();
            write(new File(DIR, key(file) + ".png"), o.toByteArray());
            doors(file, p);
            write(new File(DIR, key(file) + ".txt"), ("3 " + a.size + "\n" + a.pkg + "\n" + a.label + "\n" + a.main + "\n" + a.version + "\n" + a.code + " " + a.target + " " + a.icon + " " + a.theme + " " + (a.home ? 1 : 0) + " " + in + "\n" + a.tv).getBytes("UTF-8"));
            a.pick();
            return a;
        } catch (Throwable e) {
            android.util.Log.e("tinydroid", "cannot install " + file, e);
            return null;
        }
    }
    static void rm(File f) {
        // what a link leads to stays
        try { if (android.system.OsConstants.S_ISLNK(android.system.Os.lstat(f.getPath()).st_mode)) { f.delete(); return; } } catch (android.system.ErrnoException e) { return; }
        File[] l = f.listFiles(); if (l != null) for (File x : l) rm(x); f.delete(); }
    /** Forget everything an app has stored, and what it has been allowed. */
    public static void clear(App a) { clear(a.pkg); }
    static void clear(String pkg) { for (File f : new File[] { new File("/data/user/0", pkg), new File("/data/user_de/0", pkg), state(pkg), new File(Pm.GRANTS, pkg), new File(Store.ROOT, "Android/data/" + pkg) }) rm(f); }
    /** A newer file has the place of this one from now on. Somebody may be on the way to the old one at this moment, and gets to the new one instead (`Boot.open`). */
    private static void moved(String from, String to) { write(new File(DIR, key(from) + ".now"), to.getBytes()); }
    static String now(String file) { try { return read(new File(DIR, key(file) + ".now")); } catch (IOException e) { return file; } }
    /** What is known about a file is not true any more. */
    static void forget(App a) { lost(a.file); }
    /** What is known about an app that is not there any more, or not as it was */
    static void lost(String file) { for (String e : new String[] { ".txt", ".png", ".ram", ".end", ".act", ".from", ".now" }) new File(DIR, key(file) + e).delete(); }
    public static void remove(App a) {
        boolean saw = Pm.get().sees(a), brought = Pm.get().app.packageName.equals(from(a));
        clear(a);
        rm(new File("/data/app-lib/" + a.pkg));
        forget(a);
        Accounts.gone(a.pkg);
        Sync.gone(a.pkg);
        Keymap.delete(a.pkg);
        rm(new File(a.file)); rm(new File(Bundles.OBB, a.pkg));
        turn++;
        Sys.host("removed " + a.file);
        Pm.get().changed(a.pkg);
        if (saw || brought) Am.get().news(Intent.ACTION_PACKAGE_REMOVED, a.pkg, false);
        if (saw) Am.get().news(Intent.ACTION_PACKAGE_FULLY_REMOVED, a.pkg, false);
    }
    static ActivityInfo info(App a) {
        ActivityInfo i = new ActivityInfo();
        ApplicationInfo p = i.applicationInfo = new ApplicationInfo();
        p.packageName = i.packageName = a.pkg; p.uid = Pm.UID + 1; p.targetSdkVersion = a.target; p.icon = i.icon = a.icon; p.theme = a.theme; p.processName = i.processName = a.pkg; p.nonLocalizedLabel = i.nonLocalizedLabel = a.label; p.enabled = i.enabled = i.exported = true; p.flags = ApplicationInfo.FLAG_INSTALLED | (a.system ? ApplicationInfo.FLAG_SYSTEM : 0) | ApplicationInfo.FLAG_HAS_CODE; Pm.place(p, Bundles.base(a.file));
        i.name = a.main;
        return i;
    }
}
