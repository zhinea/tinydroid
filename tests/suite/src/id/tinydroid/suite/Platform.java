package id.tinydroid.suite;

import android.app.job.*;
import android.content.*;
import android.content.pm.*;
import android.os.health.SystemHealthManager;
import android.system.*;
import java.io.*;
import java.nio.file.*;
import java.util.*;

/** What apps read about the system and about themselves. */
class Platform {
    public static class Work extends JobService { @Override public boolean onStartJob(JobParameters p) { return false; } @Override public boolean onStopJob(JobParameters p) { return false; } }
    /** The first round wants another one, the second takes its pieces of work. */
    public static class Active extends JobService {
        static final java.util.concurrent.LinkedBlockingQueue<String> said = new java.util.concurrent.LinkedBlockingQueue<>();
        @Override public boolean onStartJob(JobParameters p) {
            said.add("start " + p.getJobId() + " " + p.getExtras().getString("k") + (p.getTriggeredContentUris() == null ? "" : " " + p.getTriggeredContentUris()[0]));
            new Thread(() -> { if (p.getJobId() == 22) for (JobWorkItem w; (w = p.dequeueWork()) != null; ) { said.add("work " + w.getIntent().getAction()); p.completeWork(w); } else jobFinished(p, false); }).start();
            return true;
        }
        @Override public boolean onStopJob(JobParameters p) { said.add("stop"); return false; }
    }
    public static class Front extends android.app.Service {
        static final java.util.concurrent.LinkedBlockingQueue<String> said = new java.util.concurrent.LinkedBlockingQueue<>();
        @Override public android.os.IBinder onBind(Intent i) { return null; }
        @Override public int onStartCommand(Intent i, int f, int id) { startForeground(9, new android.app.Notification.Builder(this, "front").setSmallIcon(android.R.drawable.ic_dialog_info).build(), 2); said.add(getForegroundServiceType() + " " + getSystemService(android.app.NotificationManager.class).getActiveNotifications().length); return START_NOT_STICKY; }
    }
    static void eq(Object a, Object b) { Suite.eq(a, b); }
    static class Tua {
        static volatile int gone; final int[] x = { 7 };
        int work() { int[] y = x; for (int i = 0; i < 3; i++) { System.gc(); System.runFinalization(); } return y[0] + gone; }
        @Override protected void finalize() { gone += 10; }
    }
    static class End { static volatile int gone; @Override protected void finalize() { gone++; } }
    static void one() { new End(); }
    interface One { void run(int k) throws Exception; }
    /** So many threads do this at the same time; what goes wrong in one of them is wrong. */
    static void many(int n, One r) throws Exception {
        Throwable[] x = { null }; Thread[] t = new Thread[n];
        for (int i = 0; i < n; i++) { int k = i; t[i] = new Thread(() -> { try { r.run(k); } catch (Throwable e) { x[0] = e; } }); t[i].start(); }
        for (Thread i : t) i.join();
        if (x[0] != null) throw new AssertionError(x[0]);
    }
    static String read(String f) throws IOException { try (InputStream i = new FileInputStream(f)) { return new String(Suite.all(i)); } }
    static void all(Suite s) {
        s.test("default HTTP user agent", () -> {
            String agent = System.getProperty("http.agent");
            eq(agent, "Dalvik/" + System.getProperty("java.vm.version") + " (Linux; U; Android " + android.os.Build.VERSION.RELEASE
                    + "; " + android.os.Build.MODEL + " Build/" + android.os.Build.ID + ")");
            try { System.setProperty("http.agent", "example"); eq(System.getProperty("http.agent"), "example"); }
            finally { System.setProperty("http.agent", agent); }
        });
        s.test("package info", () -> {
            PackageInfo p = s.getPackageManager().getPackageInfo(s.getPackageName(), PackageManager.GET_ACTIVITIES | PackageManager.GET_PERMISSIONS);
            // the browser of the computer is there for whoever looks for one first, as AppAuth does
            android.content.Intent web = new android.content.Intent(android.content.Intent.ACTION_VIEW, android.net.Uri.fromParts("http", "", null)).addCategory(android.content.Intent.CATEGORY_BROWSABLE);
            java.util.List<android.content.pm.ResolveInfo> l = s.getPackageManager().queryIntentActivities(web, android.content.pm.PackageManager.GET_RESOLVED_FILTER | android.content.pm.PackageManager.MATCH_ALL); eq(l.size(), 1);
            eq(l.get(0).filter.hasAction("android.intent.action.VIEW") && l.get(0).filter.hasCategory("android.intent.category.BROWSABLE") && l.get(0).filter.hasDataScheme("https") && l.get(0).filter.hasDataScheme("http") && l.get(0).filter.countDataAuthorities() == 0, true);
            eq(s.getPackageManager().getPackageInfo(l.get(0).activityInfo.packageName, android.content.pm.PackageManager.GET_SIGNATURES).signatures.length, 1);
            eq(p.activities[0].name, Suite.class.getName()); eq(p.activities.length, 30); eq(Arrays.asList(p.requestedPermissions).contains("android.permission.INTERNET"), true);
        });
        s.test("names of resources, and the number of the device", () -> {
            android.content.res.Resources r = s.getResources(); String p = s.getPackageName(); int k = R.drawable.mark;
            // the plugin for notifications of Flutter passes on what its app has written in Dart
            eq(r.getIdentifier("@drawable/mark", "drawable", p), k); eq(r.getIdentifier("@" + p + ":drawable/mark", null, null), k); eq(r.getIdentifier("drawable/mark", null, p), k); eq(r.getIdentifier("mark", "drawable", p), k);
            eq(r.getIdentifier("@@drawable/mark", "drawable", p), 0); eq(r.getIdentifier("@drawable/none", "drawable", p), 0);
            try { android.os.Build.getSerial(); throw new AssertionError("it has a number"); } catch (SecurityException e) { }
        });
        s.test("the older name of the folder of an app", () -> {
            File f = new File(s.getFilesDir(), "two name"), g = new File("/data/data/" + s.getPackageName() + "/files/two name");
            Suite.write(g, "one"); eq(read(f.getPath()), "one"); eq(f.length(), g.length()); eq(Arrays.asList(g.getParentFile().list()).contains("two name"), true);
            eq(new File(s.getApplicationInfo().dataDir).exists() && new File("/data/data/" + s.getPackageName()).isDirectory(), true); eq(f.renameTo(new File(g.getPath() + " again")), true); eq(g.exists(), false); eq(new File(f.getPath() + " again").delete(), true); eq(new File("/data/database").exists(), false);
        });
        s.test("which window a view is in", () -> {
            android.view.WindowId[] w = new android.view.WindowId[3]; boolean[] f = { false };
            java.util.concurrent.CountDownLatch l = new java.util.concurrent.CountDownLatch(1);
            s.runOnUiThread(() -> { android.view.View v = s.getWindow().getDecorView(); w[0] = v.getWindowId(); w[1] = ((android.view.ViewGroup) v).getChildAt(0).getWindowId(); w[2] = new android.view.View(s).getWindowId(); f[0] = w[0] != null && w[0].isFocused() == v.hasWindowFocus(); l.countDown(); });
            l.await(); eq(w[0] != null, true); eq(w[0].equals(w[1]), true); eq(w[2], null); eq(f[0], true);
        });
        s.test("each service is there once", () -> {
            // four threads ask for it at the same time, and nobody has asked before. (Each of them gets a wrapper of its own, which knows what is behind it: Remote.java)
            java.lang.reflect.Method g = Class.forName("android.os.ServiceManager").getMethod("getService", String.class);
            String[] n = { "servicediscovery", "tethering", "usagestats", "telecom", "isms", "thermalservice", "media_router", "country_detector", "textservices", "trust", "consumer_ir", "search", "dropbox", "restrictions", "color_display" };
            Object[][] got = new Object[4][n.length]; java.util.concurrent.CyclicBarrier b = new java.util.concurrent.CyclicBarrier(got.length);
            many(got.length, k -> { for (int i = 0; i < n.length; i++) { b.await(5, java.util.concurrent.TimeUnit.SECONDS); got[k][i] = g.invoke(null, n[i]); } });
            for (int i = 0; i < n.length; i++) for (Object[] o : got) if (!Objects.equals(o[i], got[0][i])) throw new AssertionError(n[i] + " is there twice");
        });
        s.test("services for many at once", () -> {
            long end = android.os.SystemClock.uptimeMillis() + 800; ContentResolver r = s.getContentResolver();
            many(6, k -> {
                android.net.Uri u = android.net.Uri.parse("content://id.tinydroid.suite.busy/" + k); String a = "id.tinydroid.suite.BUSY" + k; Intent to = new Intent(a).setPackage(s.getPackageName());
                for (int i = k * 1000000; android.os.SystemClock.uptimeMillis() < end; i++) {
                    int[] n = { 0 }; android.database.ContentObserver o = new android.database.ContentObserver(null) { @Override public void onChange(boolean self) { n[0]++; } };
                    r.registerContentObserver(u, false, o); r.notifyChange(u, null); r.unregisterContentObserver(o); r.notifyChange(u, null); eq(n[0], 1);
                    BroadcastReceiver b = new BroadcastReceiver() { @Override public void onReceive(Context c, Intent j) { } }; s.registerReceiver(b, new IntentFilter(a)); s.unregisterReceiver(b);
                    android.app.PendingIntent p = android.app.PendingIntent.getBroadcast(s, i, to, 0); eq(android.app.PendingIntent.getBroadcast(s, i, to, android.app.PendingIntent.FLAG_NO_CREATE), p);
                    p.cancel(); eq(android.app.PendingIntent.getBroadcast(s, i, to, android.app.PendingIntent.FLAG_NO_CREATE), null);
                }
            });
        });
        s.test("a wallpaper that is not there", () -> {
            android.app.WallpaperManager w = android.app.WallpaperManager.getInstance(s); eq(w.getDesiredMinimumWidth() >= 720 && w.getDesiredMinimumHeight() >= 1280, true); eq(w.isWallpaperSupported(), true);
            try (android.database.Cursor c = s.getContentResolver().query(android.provider.MediaStore.Images.Thumbnails.EXTERNAL_CONTENT_URI, new String[] { "_data" }, "kind = 1 AND image_id = ?", new String[] { "5" }, null)) { eq(c.getCount(), 0); }
            try (android.database.Cursor c = s.getContentResolver().query(android.provider.MediaStore.Audio.Playlists.EXTERNAL_CONTENT_URI, null, "name != ''", null, "name")) { eq(c.getCount(), 0); }
        });
        s.test("the last one with a finalizer", () -> {
            // made while somebody has the list of all of them, and nobody makes another one after that
            java.lang.reflect.Field f = Class.forName("java.lang.ref.FinalizerReference").getDeclaredField("LIST_LOCK"); f.setAccessible(true); Object l = f.get(null);
            synchronized (l) { one(); }
            for (int i = 0; i < 40 && End.gone == 0; i++) { System.gc(); System.runFinalization(); Thread.sleep(20); } eq(End.gone, 1);
        });
        s.test("class not found", () -> {
            ClassLoader l = new ClassLoader(s.getClassLoader()) {
                @Override protected Class<?> findClass(String n) throws ClassNotFoundException { if (n.equals("a.B")) throw new IllegalStateException("damaged"); throw new ClassNotFoundException(n); }
            };
            for (String n : new String[] { "a.B", "a.C" }) try { Class.forName(n, false, l); eq(1, 2); } catch (ClassNotFoundException e) { eq(e.getMessage(), n); eq(e.getCause().getClass(), n.equals("a.B") ? IllegalStateException.class : ClassNotFoundException.class); }
            eq(Class.forName(Suite.class.getName(), false, l), Suite.class);
        });
        s.test("proc", () -> {
            String[] f = read("/proc/self/stat").trim().split(" "); eq(f.length, 52); eq(f[0], "" + android.os.Process.myPid());
            String m = read("/proc/self/smaps"); eq(m.contains("\nKernelPageSize:        4 kB\n"), true); eq(m.contains("\nVmFlags: "), true);
            // the main thread's stack is where stat says
            long at = Long.parseLong(f[27]); boolean in = false;
            for (String l : read("/proc/self/maps").split("\n")) { String[] r = l.split(" ")[0].split("-"); if (Long.parseLong(r[0], 16) <= at && at < Long.parseLong(r[1], 16)) in = true; }
            eq(in ? "" : f[27] + read("/proc/self/maps"), "");
            // the folders, too: how many processors there are is often counted there
            eq(new File("/sys/devices/system/cpu").listFiles((d, n) -> n.matches("cpu[0-9]+")).length, Runtime.getRuntime().availableProcessors()); eq(new File("/proc").isDirectory() && Arrays.asList(new File("/proc").list()).contains(f[0]), true); eq(new File("/proc/self/fd").list().length > 2, true);
            eq(new File("/proc/self/task").listFiles().length > 3, true); eq(new File("/system/bin/sh").canExecute() && new File("/system/bin/ls").isFile(), true); for (String n : new String[] { "/system/bin/su", "/dev/not-there", "/proc/not-there", "/sys/devices/system/cpu/cpu99" }) eq(new File(n).exists(), false);
            try (java.nio.file.DirectoryStream<java.nio.file.Path> l = Files.newDirectoryStream(Paths.get("/proc/self"))) { int n = 0; for (java.nio.file.Path p : l) n++; eq(n > 8, true); }
        });
        s.test("where the app lies", () -> {
            String f = s.getPackageCodePath(); eq(f, "/data/app/id.tinydroid.suite-1/base.apk"); eq(s.getApplicationInfo().nativeLibraryDir, "/data/app/id.tinydroid.suite-1/lib/arm64"); File d = new File(f).getParentFile();
            eq(new HashSet<>(Arrays.asList(d.list())).containsAll(Arrays.asList("base.apk", "lib")), true); eq(d.isDirectory(), true);
            try (java.util.zip.ZipFile z = new java.util.zip.ZipFile(f)) { eq(z.getEntry("AndroidManifest.xml") != null, true); eq(new File(f).length() > 1000, true); } eq(new File(f).getCanonicalPath(), f);
            boolean mapped = false; for (String l : read("/proc/self/maps").split("\n")) if (l.endsWith(" " + f) && l.contains(" r--p ")) mapped = true; eq(mapped, true);
        });
        s.test("jobs", () -> {
            JobScheduler j = s.getSystemService(JobScheduler.class); j.cancelAll(); eq(j.getAllPendingJobs().size(), 0);
            eq(j.schedule(new JobInfo.Builder(7, new ComponentName(s, Work.class)).setMinimumLatency(60_000).build()), JobScheduler.RESULT_SUCCESS);
            try { j.schedule(new JobInfo.Builder(9, new ComponentName(s, "x.Nothing")).setMinimumLatency(1).build()); eq(1, 2); } catch (IllegalArgumentException e) { }
            eq(j.getPendingJob(7).getMinLatencyMillis(), 60_000L); eq(j.getPendingJob(8), null); eq(j.getAllPendingJobs().size(), 1); j.cancel(7); eq(j.getAllPendingJobs().size(), 0);
        });
        s.test("jobs run", () -> {
            JobScheduler j = s.getSystemService(JobScheduler.class); ComponentName g = new ComponentName(s, Active.class);
            android.os.PersistableBundle b = new android.os.PersistableBundle(); b.putString("k", "v");
            j.schedule(new JobInfo.Builder(21, g).setOverrideDeadline(0).setExtras(b).build());
            eq(Active.said.poll(5, java.util.concurrent.TimeUnit.SECONDS), "start 21 v");
            j.enqueue(new JobInfo.Builder(22, g).setOverrideDeadline(0).build(), new JobWorkItem(new Intent("one"))); j.enqueue(new JobInfo.Builder(22, g).setOverrideDeadline(0).build(), new JobWorkItem(new Intent("two")));
            eq(Active.said.poll(5, java.util.concurrent.TimeUnit.SECONDS), "start 22 null"); eq(Active.said.poll(5, java.util.concurrent.TimeUnit.SECONDS), "work one"); eq(Active.said.poll(5, java.util.concurrent.TimeUnit.SECONDS), "work two");
            for (int k = 0; k < 100 && !j.getAllPendingJobs().isEmpty(); k++) Thread.sleep(20);
            eq(j.getAllPendingJobs().size(), 0);
        });
        s.test("a job when something changes", () -> {
            JobScheduler j = s.getSystemService(JobScheduler.class); android.net.Uri u = android.net.Uri.parse("content://id.tinydroid.suite.changing/content");
            j.schedule(new JobInfo.Builder(23, new ComponentName(s, Active.class)).addTriggerContentUri(new JobInfo.TriggerContentUri(u, JobInfo.TriggerContentUri.FLAG_NOTIFY_FOR_DESCENDANTS)).setTriggerContentUpdateDelay(1).setTriggerContentMaxDelay(1).build());
            eq(Active.said.poll(300, java.util.concurrent.TimeUnit.MILLISECONDS), null); s.getContentResolver().notifyChange(android.net.Uri.withAppendedPath(u, "7"), null);
            eq(Active.said.poll(5, java.util.concurrent.TimeUnit.SECONDS), "start 23 null " + u + "/7");
            // and one that has a moment to wait does not wait for others
            long t = android.os.SystemClock.elapsedRealtime(); j.schedule(new JobInfo.Builder(24, new ComponentName(s, Active.class)).setMinimumLatency(200).build()); eq(Active.said.poll(5, java.util.concurrent.TimeUnit.SECONDS), "start 24 null"); t = android.os.SystemClock.elapsedRealtime() - t; if (t < 200 || t >= 4000) throw new AssertionError(t + " ms");
        });
        s.test("a service in the foreground", () -> {
            android.app.NotificationManager n = s.getSystemService(android.app.NotificationManager.class); n.createNotificationChannel(new android.app.NotificationChannel("front", "Front", 2)); n.cancelAll();
            s.startForegroundService(new Intent(s, Front.class)); eq(Front.said.poll(5, java.util.concurrent.TimeUnit.SECONDS), "2 1");
            // the app cannot take its notification away as long as it runs
            n.cancel(9); n.cancelAll(); eq(n.getActiveNotifications().length, 1); s.stopService(new Intent(s, Front.class)); Phonebook.until(s, () -> n.getActiveNotifications().length == 0);
        });
        s.test("whose files", () -> {
            // DexFile puts code only into a folder that is its own
            for (File f : new File[] { s.getFilesDir(), s.getCacheDir(), s.getDir("dex", 0) }) { eq(Os.stat(f.getPath()).st_uid, Os.getuid()); eq(Files.getAttribute(f.toPath(), "unix:uid"), Os.getuid()); }
        });
        s.test("a wifi without a name", () -> {
            android.net.wifi.WifiManager w = s.getApplicationContext().getSystemService(android.net.wifi.WifiManager.class);
            eq(w.isWifiEnabled(), true); eq(w.getConnectionInfo().getSSID(), "<unknown ssid>"); eq(w.getScanResults().size(), 0);
        });
        s.test("downloads in the cache stay", () -> {
            // more than there is room for in memory (tests/suite.sh gives it 64 MB): one long file, and many that are not
            File d = new File(s.getCacheDir(), "downloads"); d.mkdirs(); byte[] b = new byte[1 << 20];
            for (int k = 0; k < 7; k++) try (FileOutputStream o = new FileOutputStream(new File(d, "f" + k))) { b[0] = (byte) k; for (int i = 0; i < (k == 0 ? 40 : 14); i++) o.write(b); }
            for (int k = 0; k < 7; k++) { File f = new File(d, "f" + k); eq(f.length(), (k == 0 ? 40L : 14L) << 20); try (FileInputStream i = new FileInputStream(f)) { eq(i.read(), k); } eq(f.renameTo(new File(d, "g" + k)), true); eq(new File(d, "g" + k).delete(), true); }
        });
        s.test("replace a file that is open", () -> {
            File a = new File(s.getCacheDir(), "fresh.tmp"), f = new File(s.getCacheDir(), "old"); long t = System.nanoTime();
            Files.write(f.toPath(), "0".getBytes());
            for (int k = 1; k < 13; k++) {
                Files.write(a.toPath(), ("" + k).getBytes());
                if (k % 2 == 0) try (FileInputStream i = new FileInputStream(f)) { Files.move(a.toPath(), f.toPath(), StandardCopyOption.ATOMIC_MOVE); } else eq(a.renameTo(f), true);
                eq(read(f.getPath()), "" + k);
            }
            // whoever stops everybody for half a second each time does not get away with it
            t = (System.nanoTime() - t) / 1_000_000; if (t > 4500) eq(t, "less than 4500 ms");
        });
        s.test("encodings older than Unicode", () -> {
            for (String[] x : new String[][] { { "Cp850", "Gr\u00f6\u00dfe \u00bd \u2591", "477294e16520ab20b0" },
                { "windows-1252", "\u201ckutip\u201d \u2013 \u20ac", "936b757469709420962080" },
                { "windows-1251", "\u041f\u0440\u0438\u0432\u0435\u0442", "cff0e8e2e5f2" },
                { "KOI8-R", "\u041f\u0440\u0438\u0432\u0435\u0442", "f0d2c9d7c5d4" },
                { "ISO-8859-2", "Za\u017c\u00f3\u0142\u0107", "5a61bff3b3e6" },
                { "ISO-8859-15", "10 \u20ac", "313020a4" },
                { "windows-1256", "\u0645\u0631\u062d\u0628\u0627", "e3d1cdc8c7" },
                { "TIS-620", "\u0e2a\u0e27\u0e31\u0e2a\u0e14\u0e35", "cac7d1cab4d5" },
                { "Shift_JIS", "\u65e5\u672c\u8a9e\u30c6\u30b9\u30c8\u3001\uff71\uff72\uff73 A", "93fa967b8cea8365835883678141b1b2b32041" },
                { "EUC-JP", "\u65e5\u672c\u8a9e\u30c6\u30b9\u30c8\u3001\uff71 A", "c6fccbdcb8eca5c6a5b9a5c8a1a28eb12041" },
                { "ISO-2022-JP", "\u4ef6\u540d: \u65e5\u672c\u8a9e ok", "1b2442376f4c3e1b28423a201b2442467c4b5c386c1b2842206f6b" },
                { "GBK", "\u4f60\u597d\uff0c\u4e16\u754c A", "c4e3bac3a3accac0bde72041" },
                { "Big5", "\u4f60\u597d\uff0c\u4e16\u754c A", "a741a66ea141a540acc92041" },
                { "EUC-KR", "\uc548\ub155\ud558\uc138\uc694 A", "bec8b3e7c7cfbcbcbfe42041" },
                { "GB18030", "\u4f60\u597d \ud83d\ude00 \u00e9 ok", "c4e3bac3209439fc3620a8a6206f6b" } }) {
                StringBuilder h = new StringBuilder(); for (byte b : x[1].getBytes(x[0])) h.append(String.format("%02x", b)); eq(x[0] + h, x[0] + x[2]);
                byte[] raw = new byte[x[2].length() / 2]; for (int i = 0; i < raw.length; i++) raw[i] = (byte) Integer.parseInt(x[2].substring(i * 2, i * 2 + 2), 16);
                eq(new String(raw, x[0]), x[1]);
                // in pieces, as from a network
                java.io.Reader r = new InputStreamReader(new FilterInputStream(new ByteArrayInputStream(raw)) { public int read(byte[] b, int o, int n) throws IOException { return super.read(b, o, Math.min(n, 1)); } }, x[0]);
                StringBuilder t = new StringBuilder(); for (int c; (c = r.read()) >= 0; ) t.append((char) c); eq(t.toString(), x[1]);
            }
            eq(java.nio.charset.Charset.forName("cp850").name(), "IBM850"); eq(java.nio.charset.Charset.forName("sjis").name(), "Shift_JIS"); eq(java.nio.charset.Charset.isSupported("other-there"), false);
            eq(new String("\u4f60a".getBytes("KOI8-R"), "KOI8-R"), "?a"); eq(new String(new byte[] { (byte) 0xc1, '!', (byte) 0xff, 'b' }, "EUC-KR"), "\ufffd!\ufffdb");
            // a byte that means nothing does not take its neighbours with it
            byte[] odd = { 'a', (byte) 0xff, 'b', (byte) 0xe4, (byte) 0xbd, 'c', (byte) 0xe0, (byte) 0x80, 'd', (byte) 0xe4 };
            BufferedReader q = new BufferedReader(new InputStreamReader(new ByteArrayInputStream(odd), "UTF-8")); eq(q.readLine(), "a\ufffdb\ufffdc\ufffd\ufffdd\ufffd"); eq(new String(odd, "UTF-8"), "a\ufffdb\ufffdc\ufffd\ufffdd\ufffd");
            try { java.nio.charset.StandardCharsets.UTF_8.newDecoder().decode(java.nio.ByteBuffer.wrap(odd)); eq("no error", ""); } catch (java.nio.charset.MalformedInputException e) { eq(e.getInputLength(), 1); } eq(java.nio.charset.Charset.availableCharsets().containsKey("windows-1251"), true);
        });
        // a phone asks ICU, to which capitals, "-" and "_" are all the same in such a name
        s.test("encodings whose names are written in another way", () -> {
            for (String[] x : new String[][] { { "EUC_JP", "EUC-JP" }, { "SHIFT-JIS", "Shift_JIS" }, { "windows1251", "windows-1251" }, { "koi8_r", "KOI8-R" }, { "iso8859-15", "ISO-8859-15" }, { "UTF_8", "UTF-8" } }) eq(java.nio.charset.Charset.forName(x[0]).name(), x[1]);
            eq(new String(new byte[] { (byte) 0xa4, (byte) 0xa2 }, "EUC_JP"), "\u3042"); eq(java.nio.charset.Charset.isSupported("EUC_JPN"), false);
        });
        s.test("generated file stat across opens", () -> {
            for (String path : new String[] { "/proc/uptime", "/sys/devices/system/cpu/online" }) {
                StructStat a = Os.stat(path);
                FileDescriptor fd = Os.open(path, OsConstants.O_RDONLY, 0);
                try {
                    FileDescriptor other = Os.open(path, OsConstants.O_RDONLY, 0);
                    try {
                        StructStat b = Os.fstat(fd);
                        eq(b.st_dev, a.st_dev); eq(b.st_ino, a.st_ino); eq(b.st_mode, a.st_mode); eq(b.st_size, a.st_size);
                        eq(Os.fstat(other).st_ino, b.st_ino);
                        eq(Os.read(fd, new byte[1], 0, 1), 1);
                    } finally { Os.close(other); }
                } finally { Os.close(fd); }
            }
        });
        s.test("directory stat by path and descriptor", () -> {
            for (String path : new String[] { s.getFilesDir().getPath(), "/system", "/dev", "/dev/pts", "/proc", "/sys" }) {
                StructStat a = Os.stat(path);
                FileDescriptor fd = Os.open(path, OsConstants.O_RDONLY, 0);
                FileDescriptor copy;
                try {
                    StructStat b = Os.fstat(fd);
                    eq(OsConstants.S_ISDIR(b.st_mode), true);
                    eq(b.st_dev, a.st_dev); eq(b.st_ino, a.st_ino); eq(b.st_mode, a.st_mode); eq(b.st_nlink, a.st_nlink);
                    copy = Os.dup(fd);
                } finally { Os.close(fd); }
                try { eq(Os.fstat(copy).st_ino, a.st_ino); } finally { Os.close(copy); }
            }
        });
        s.test("an open file by its number", () -> {
            File f = new File(s.getCacheDir(), "number.txt"); Files.write(f.toPath(), "notes".getBytes());
            try (android.os.ParcelFileDescriptor d = android.os.ParcelFileDescriptor.open(f, android.os.ParcelFileDescriptor.MODE_READ_ONLY)) {
                File g = new File("/proc/self/fd/" + d.getFd());
                eq(g.canRead(), true); eq(g.length(), 5L); eq(g.getCanonicalPath(), f.getCanonicalPath()); eq(Os.readlink(g.getPath()), f.getCanonicalPath());
                eq(new String(Files.readAllBytes(g.toPath())), "notes"); try (FileInputStream i = new FileInputStream(g)) { eq(i.read(), (int) 'n'); }
            }
            eq(new File("/proc/self/fd/9999").exists(), false);
            eq(new String(Files.readAllBytes(Paths.get("/proc/mounts"))).contains(" /storage/emulated "), true); eq(new String(Files.readAllBytes(Paths.get("/proc/self/mountinfo"))).contains(" /data "), true);
            // what is a link says so; the program is one too, and Dart copies garbage when it is not
            eq(Class.forName("android.os.SELinux").getMethod("getContext").invoke(null).toString().startsWith("u:r:untrusted_app:s0:c"), true);
            // the core library asks for which version of Android the app was made
            Class<?> r = Class.forName("dalvik.system.VMRuntime"); eq(r.getMethod("getTargetSdkVersion").invoke(r.getMethod("getRuntime").invoke(null)), s.getApplicationInfo().targetSdkVersion);
            eq((Os.lstat("/proc/self/exe").st_mode & OsConstants.S_IFMT) == OsConstants.S_IFLNK, true); eq(Os.readlink("/proc/self/exe"), "/system/bin/app_process64"); eq(Files.isSymbolicLink(java.nio.file.Paths.get("/proc/self/exe")), true); eq(new File("/proc/self/exe").exists(), true);
            eq(Os.sysconf(OsConstants._SC_PAGESIZE), 4096L); eq(Os.sysconf(OsConstants._SC_CLK_TCK), 100L); eq(Os.sysconf(OsConstants._SC_NPROCESSORS_CONF), (long) Runtime.getRuntime().availableProcessors());
        });
        s.test("physical memory in pages and bytes", () -> {
            android.app.ActivityManager.MemoryInfo m = new android.app.ActivityManager.MemoryInfo();
            s.getSystemService(android.app.ActivityManager.class).getMemoryInfo(m);
            long pages = Os.sysconf(OsConstants._SC_PHYS_PAGES), free = Os.sysconf(OsConstants._SC_AVPHYS_PAGES);
            eq(pages * Os.sysconf(OsConstants._SC_PAGESIZE), m.totalMem);
            eq(free >= 0 && free <= pages, true);
        });
        s.test("what lies in an open folder, by its number", () -> {
            File d = new File(s.getCacheDir(), "open"), c = new File(d, "child"); Suite.wipe(d); d.mkdir(); Suite.write(c, "notes"); Os.symlink("child", d + "/link");
            File[] f = { d, c, new File("/proc"), new File("/system") }; android.os.ParcelFileDescriptor[] p = new android.os.ParcelFileDescriptor[4]; String[] n = new String[4];
            for (int i = 0; i < 4; i++) { p[i] = android.os.ParcelFileDescriptor.open(f[i], android.os.ParcelFileDescriptor.MODE_READ_ONLY); n[i] = "/proc/self/fd/" + p[i].getFd(); }
            Os.close(Os.open(n[0] + "/child", OsConstants.O_RDONLY | OsConstants.O_NOFOLLOW, 0));
            for (String w : new String[] { n[0] + "/child", n[0] + "/link", n[0] + "/../open/./child", "/dev/fd/" + p[0].getFd() + "/child", "/proc/" + android.os.Process.myPid() + "/fd/" + p[0].getFd() + "/child" }) { eq(read(w), "notes"); eq(new String(Files.readAllBytes(Paths.get(w))), "notes"); }
            eq(read(n[2] + "/version"), read("/proc/version"));
            // a link where none is wanted, what is no folder, what is not there, and a number that nobody has
            for (Object[] k : new Object[][] { { n[0] + "/link", OsConstants.ELOOP }, { n[1] + "/child", OsConstants.ENOTDIR }, { n[0] + "/none", OsConstants.ENOENT }, { "/proc/self/fd/9999/child", OsConstants.ENOENT } }) try { Os.open((String) k[0], OsConstants.O_RDONLY | OsConstants.O_NOFOLLOW, 0); eq(k[0], "refused"); } catch (ErrnoException e) { eq(e.errno, k[1]); }
            // what nobody may do by the name he may not do this way either
            int[] no = new int[2]; for (int i = 0; i < 2; i++) try { Os.mkdir((i == 0 ? "/system" : n[3]) + "/new", 0700); } catch (ErrnoException e) { no[i] = e.errno; } eq(no[0] != 0, true); eq(no[1], no[0]);
            eq(new TreeSet<>(Arrays.asList(new File(n[0]).list())).toString(), "[child, link]"); eq(Os.readlink(n[0] + "/link"), "child"); eq(Files.isSymbolicLink(Paths.get(n[0], "link")), true); eq(Os.stat(n[0] + "/child").st_ino, Os.stat(c.getPath()).st_ino);
            eq(new File(n[0], "link").getCanonicalPath(), c.getCanonicalPath()); eq(Paths.get(n[0]).toRealPath().toString(), d.getCanonicalPath()); eq(Paths.get(n[0], "child").toRealPath().toString(), c.getCanonicalPath());
            // (the value of a variable is no path)
            Os.setenv("SUITE_N", n[0] + "/child", true); eq(Os.getenv("SUITE_N"), n[0] + "/child"); Os.unsetenv("SUITE_N");
            p[1].close(); Suite.wipe(d); eq(new File(n[0], "child").exists(), false); for (android.os.ParcelFileDescriptor x : p) x.close();
        });
        s.test("files that are made, moved and removed by the number of their folder", () -> {
            File d = new File(s.getCacheDir(), "open"); Suite.wipe(d); d.mkdir();
            try (android.os.ParcelFileDescriptor p = android.os.ParcelFileDescriptor.open(d, android.os.ParcelFileDescriptor.MODE_READ_ONLY)) {
                String n = "/proc/self/fd/" + p.getFd(); File g = new File(n, "a/new");
                // the number with a slash is still not the folder itself
                try { Os.remove(n + "/"); } catch (ErrnoException e) { } eq(d.exists(), true);
                Os.mkdir(n + "/a", 0700); Files.createDirectory(Paths.get(n, "b")); eq(new File(n, "c").mkdir(), true); eq(g.createNewFile(), true); eq(g.setLastModified(1_000_000_000_000L), true); eq(new File(d, "a/new").lastModified(), 1_000_000_000_000L); Suite.write(new File(n, "b/more"), "notes");
                Os.chmod(n + "/a/new", 0400); Os.chmod(d + "/b/more", 0400); eq(Os.stat(d + "/a/new").st_mode, Os.stat(d + "/b/more").st_mode); eq(Os.access(n + "/a/new", OsConstants.R_OK), true); eq(new File(n, "a/new").canWrite(), new File(d, "b/more").canWrite()); Os.mkfifo(n + "/pipe", 0600); eq(OsConstants.S_ISFIFO(Os.stat(d + "/pipe").st_mode), true); Os.remove(n + "/pipe"); eq(new String(Os.getxattr(n + "/a", "security.selinux")), new String(Os.getxattr(d + "/a", "security.selinux")));
                Os.rename(n + "/a/new", n + "/a/old"); Files.move(Paths.get(n, "b", "more"), Paths.get(n, "a", "more")); Files.delete(Paths.get(n, "b")); Os.remove(n + "/c"); Os.symlink("a/more", n + "/one"); Files.createSymbolicLink(Paths.get(n, "two"), Paths.get("one"));
                eq(new TreeSet<>(Arrays.asList(d.list())).toString(), "[a, one, two]"); eq(new TreeSet<>(Arrays.asList(new File(d, "a").list())).toString(), "[more, old]"); eq(read(d + "/two"), "notes");
            }
            Suite.wipe(d);
        });
        s.test("installer", () -> {
            PackageInstaller q = s.getPackageManager().getPackageInstaller(); eq(q.getMySessions().size(), 0); eq(s.getPackageManager().canRequestPackageInstalls(), true);
            java.util.concurrent.LinkedBlockingQueue<Intent> got = new java.util.concurrent.LinkedBlockingQueue<>();
            BroadcastReceiver r = new BroadcastReceiver() { @Override public void onReceive(Context c, Intent i) { got.add(i); } };
            s.registerReceiver(r, new IntentFilter("id.tinydroid.suite.INSTALL"));
            android.content.IntentSender to = android.app.PendingIntent.getBroadcast(s, 1, new Intent("id.tinydroid.suite.INSTALL"), 0).getIntentSender();
            for (int k = 0; k < 2; k++) {
                int id = q.createSession(new PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL));
                try (PackageInstaller.Session x = q.openSession(id)) {
                    // half of an app is none; a whole one asks the user
                    byte[] a = Files.readAllBytes(Paths.get(s.getPackageCodePath()));
                    try (OutputStream o = x.openWrite("base.apk", 0, a.length)) { o.write(a, 0, k == 0 ? a.length / 2 : a.length); x.fsync(o); }
                    eq(x.getNames()[0], "base.apk"); x.commit(to);
                }
                Intent i = got.poll(8, java.util.concurrent.TimeUnit.SECONDS);
                eq(i.getIntExtra(PackageInstaller.EXTRA_STATUS, 99), k == 0 ? PackageInstaller.STATUS_FAILURE_INVALID : PackageInstaller.STATUS_PENDING_USER_ACTION); eq(i.getIntExtra(PackageInstaller.EXTRA_SESSION_ID, 0), id);
                if (k == 1) { eq(((Intent) i.getParcelableExtra(Intent.EXTRA_INTENT)).resolveActivity(s.getPackageManager()) != null, true); eq(q.getSessionInfo(id).getAppPackageName(), s.getPackageName()); q.abandonSession(id); }
                eq(q.getMySessions().size(), 0);
            }
            // somebody says yes: only then it is there, and the system knows who has brought it. It goes in the same way
            byte[] a; try (InputStream i = s.getResources().openRawResource(R.raw.signed_v1)) { a = Suite.all(i); }
            File f = new File(s.getCacheDir(), "small.apk"); Files.write(f.toPath(), a); String n = s.getPackageManager().getPackageArchiveInfo(f.getPath(), 0).packageName; f.delete();
            for (String say : new String[] { "Cancel", "Install" }) {
                int id = q.createSession(new PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL));
                try (PackageInstaller.Session x = q.openSession(id)) { try (OutputStream o = x.openWrite("base.apk", 0, a.length)) { o.write(a); x.fsync(o); } x.commit(to); }
                Intent i = got.poll(8, java.util.concurrent.TimeUnit.SECONDS); eq(i.getIntExtra(PackageInstaller.EXTRA_STATUS, 99), PackageInstaller.STATUS_PENDING_USER_ACTION); eq(Other.run("pm", "list", "packages", n)[1], "");
                s.startActivity(i.getParcelableExtra(Intent.EXTRA_INTENT)); Touch.tap(s, say); i = got.poll(8, java.util.concurrent.TimeUnit.SECONDS);
                eq(i.getIntExtra(PackageInstaller.EXTRA_STATUS, 99), say.equals("Cancel") ? PackageInstaller.STATUS_FAILURE_ABORTED : PackageInstaller.STATUS_SUCCESS); eq(i.getStringExtra(PackageInstaller.EXTRA_PACKAGE_NAME), n); Phonebook.until(s, s::hasWindowFocus);
            }
            eq(Other.run("pm", "list", "packages", "-i", n)[1], "package:" + n + "  installer=" + s.getPackageName() + "\n");
            for (String say : new String[] { "Cancel", "Uninstall" }) {
                q.uninstall(n, to); Intent i = got.poll(8, java.util.concurrent.TimeUnit.SECONDS); eq(i.getIntExtra(PackageInstaller.EXTRA_STATUS, 99), PackageInstaller.STATUS_PENDING_USER_ACTION);
                s.startActivity(i.getParcelableExtra(Intent.EXTRA_INTENT)); Touch.tap(s, say); eq(got.poll(8, java.util.concurrent.TimeUnit.SECONDS).getIntExtra(PackageInstaller.EXTRA_STATUS, 99), say.equals("Cancel") ? PackageInstaller.STATUS_FAILURE_ABORTED : PackageInstaller.STATUS_SUCCESS); Phonebook.until(s, s::hasWindowFocus);
            }
            eq(Other.run("pm", "list", "packages", n)[1], "");
            s.unregisterReceiver(r);
        });
        s.test("signed archives", () -> {
            File f = new File(s.getFilesDir(), "archive.jar"); Files.copy(Paths.get(s.getPackageCodePath()), f.toPath(), StandardCopyOption.REPLACE_EXISTING);
            try (java.util.jar.JarFile j = new java.util.jar.JarFile(f, true)) { java.util.jar.JarEntry e = j.getJarEntry("AndroidManifest.xml"); Suite.all(j.getInputStream(e)); eq(e.getCodeSigners().length, 1); }
            f.delete();
        });
        s.test("upper and lower case", () -> {
            Locale tr = new Locale("tr"); String a = "finished small 1";
            eq("Straße ﬁn é".toUpperCase(Locale.ROOT), "STRASSE FIN É"); eq("ΟΔΟΣ Σ".toLowerCase(Locale.ROOT), "οδος σ"); eq("title i".toUpperCase(tr), "TİTLE İ"); eq("TITLE Iİ".toLowerCase(tr), "tıtle ıi"); eq("ABC".toLowerCase(Locale.ENGLISH), "abc");
            eq(a.toLowerCase(Locale.ROOT) == a, true); eq("x\ud800y".toUpperCase(Locale.ROOT), "X\ud800Y"); eq("ώρα".toUpperCase(new Locale("el")), "ΩΡΑ");
        });
        s.test("symbolic links", () -> {
            File d = new File(s.getFilesDir(), "pautan"), a = new File(d, "a"), l = new File(d, "l"), in = new File(d, "inside"); d.mkdirs(); try (FileOutputStream o = new FileOutputStream(a)) { o.write(new byte[5]); }
            android.system.Os.symlink("a", l.getPath()); android.system.Os.symlink(d.getPath(), in.getPath());
            eq(l.length(), 5L); eq(l.isFile(), true); eq(l.getCanonicalPath(), a.getCanonicalPath()); eq(new File(in, "a").length(), 5L); eq(in.isDirectory(), true); eq(in.list().length, 3);
            eq(android.system.Os.readlink(l.getPath()), "a"); eq(android.system.OsConstants.S_ISLNK(android.system.Os.lstat(l.getPath()).st_mode), true); eq(java.nio.file.Files.isSymbolicLink(l.toPath()), true);
            File m = new File(d, "m"); java.nio.file.Files.createSymbolicLink(m.toPath(), java.nio.file.Paths.get("l")); eq(java.nio.file.Files.readSymbolicLink(m.toPath()).toString(), "l"); eq(m.length(), 5L);
            try { android.system.Os.symlink("a", l.getPath()); eq("there twice", ""); } catch (android.system.ErrnoException e) { eq(e.errno, android.system.OsConstants.EEXIST); }
            eq(d.delete(), false); eq(m.delete() && l.delete() && in.delete(), true); eq(a.length(), 5L); eq(a.delete() && d.delete(), true);
        });
        s.test("who may do what with a file", () -> {
            File d = new File(s.getFilesDir(), "hak"), a = new File(d, "a"), b = new File(d, "b"), c = new File(s.getCacheDir(), "code"); String p = a.getPath(); d.mkdirs(); for (File f : new File[] { a, b, c }) f.delete();
            try (FileOutputStream o = new FileOutputStream(a)) { o.write(new byte[5]); }
            Os.chmod(p, 0640); if ((Os.stat(p).st_mode & 0777) != 0640) return; // Windows and the browser do not know
            eq(a.setExecutable(true), true); eq(Os.stat(p).st_mode & 0777, 0740); a.setExecutable(true, false); eq(Os.stat(p).st_mode & 0777, 0751);
            eq(a.setReadOnly(), true); eq(Os.stat(p).st_mode & 0777, 0551); eq(a.canWrite(), false); eq(a.canRead(), true); try { new FileOutputStream(a).close(); eq("written", ""); } catch (FileNotFoundException e) { eq(e.getMessage().contains("EACCES"), true); } eq(a.length(), 5L);
            FileDescriptor f = Os.open(p, OsConstants.O_RDONLY, 0); Os.fchmod(f, 0600); eq(Os.fstat(f).st_mode & 0777, 0600); Os.close(f); eq(a.canWrite(), true);
            Files.setPosixFilePermissions(a.toPath(), java.nio.file.attribute.PosixFilePermissions.fromString("rwxr-x---")); eq(Os.stat(p).st_mode & 0777, 0750); eq(Files.getPosixFilePermissions(a.toPath()).size(), 5);
            // what an app makes is for itself only
            eq(b.createNewFile(), true); eq(Os.stat(b.getPath()).st_mode & 0777, 0600); eq(Os.stat(d.getPath()).st_mode & 0777, 0700);
            // nobody may write to a file with code from before its first byte on, as Android wants it; so much does not stay in memory
            byte[] m = new byte[1 << 20]; try (FileOutputStream o = new FileOutputStream(c)) { eq(c.setReadOnly(), true); for (int i = 0; i < 34; i++) o.write(m); } eq(c.length(), 34L << 20); eq(c.canWrite(), false);
            eq(a.delete() && b.delete() && c.delete() && d.delete(), true);
        });
        s.test("a local socket with a path", () -> {
            String p = s.getFilesDir() + "/mail"; java.io.FileDescriptor f = android.system.Os.socket(android.system.OsConstants.AF_UNIX, android.system.OsConstants.SOCK_STREAM, 0); new File(p).delete();
            android.net.LocalSocket b = new android.net.LocalSocket(); b.bind(new android.net.LocalSocketAddress(p, android.net.LocalSocketAddress.Namespace.FILESYSTEM));
            android.net.LocalServerSocket o = new android.net.LocalServerSocket(b.getFileDescriptor()); eq(android.system.OsConstants.S_ISSOCK(android.system.Os.stat(p).st_mode), true);
            android.net.LocalSocket c = new android.net.LocalSocket(); c.connect(new android.net.LocalSocketAddress(p, android.net.LocalSocketAddress.Namespace.FILESYSTEM));
            android.net.LocalSocket x = o.accept(); c.getOutputStream().write(42); eq(x.getInputStream().read(), 42); x.close(); c.close(); o.close(); b.close(); android.system.Os.close(f); eq(new File(p).delete(), true);
        });
        s.test("what draws web pages has a version", () -> {
            android.content.pm.PackageInfo p = android.webkit.WebView.getCurrentWebViewPackage(); int n = Integer.parseInt(p.versionName.split("\\.")[0]); eq(n > 80, true); eq(p.packageName, "com.android.webview");
            eq(android.webkit.WebSettings.getDefaultUserAgent(s).contains("Chrome/" + p.versionName + " "), true); eq(p.getLongVersionCode() > 100000, true);
            // AndroidX WebKit asks for this before it makes a page
            try {
                android.content.pm.PackageInfo q = (android.content.pm.PackageInfo) Class.forName("android.webkit.WebViewFactory").getMethod("getLoadedPackageInfo").invoke(null);
                eq(q != null, true); eq(q.packageName, p.packageName); eq(q.versionName, p.versionName); eq(q.getLongVersionCode(), p.getLongVersionCode());
            } catch (ReflectiveOperationException e) { eq(e.toString(), ""); }
        });
        s.test("local connections", () -> {
            FileDescriptor a = new FileDescriptor(), b = new FileDescriptor(); Os.socketpair(OsConstants.AF_UNIX, OsConstants.SOCK_STREAM, 0, a, b); byte[] r = new byte[8];
            eq(Os.write(a, "hai".getBytes(), 0, 3), 3); Os.shutdown(a, OsConstants.SHUT_WR); eq(Os.read(b, r, 0, 8), 3); eq(Os.read(b, r, 0, 8), 0);
            // the other direction is still open
            eq(Os.write(b, r, 0, 2), 2); eq(Os.read(a, r, 0, 8), 2);
            try { Os.write(a, r, 0, 1); eq(1, 2); } catch (ErrnoException e) { eq(e.errno, OsConstants.EPIPE); }
            Os.close(a); try { Os.write(b, r, 0, 1); eq(1, 2); } catch (ErrnoException e) { eq(e.errno, OsConstants.EPIPE); } Os.close(b);
        });
        s.test("an object at work", () -> {
            // it stays until its method has ended, even if nobody else knows it any more
            eq(new Tua().work(), 7); int[] n = { 0 }; for (int i = 0; i < 40; i++) { java.util.concurrent.Executors.newSingleThreadExecutor().execute(() -> { synchronized (n) { n[0]++; } }); if (i % 8 == 0) System.gc(); }
            for (int i = 0; i < 200; i++) { synchronized (n) { if (n[0] == 40) break; } Thread.sleep(10); } eq(n[0], 40);
        });
        s.test("nobody fills in forms", () -> {
            android.view.autofill.AutofillManager m = s.getSystemService(android.view.autofill.AutofillManager.class);
            eq(m.isAutofillSupported(), false); eq(m.isEnabled(), false); eq(m.hasEnabledAutofillServices(), false); eq(m.getAvailableFieldClassificationAlgorithms().size(), 0); eq(m.getAutofillServiceComponentName(), null);
            // a line with text in it that comes to sight asks for the service, and has to come to sight although there is none
            java.util.concurrent.CompletableFuture<Boolean> f = new java.util.concurrent.CompletableFuture<>();
            s.runOnUiThread(() -> {
                android.widget.EditText e = new android.widget.EditText(s); e.setText("name"); s.addContentView(e, new android.view.ViewGroup.LayoutParams(-1, -2));
                e.postDelayed(() -> { try { eq(e.isLaidOut(), true); eq(e.isFocused(), false); e.setVisibility(android.view.View.INVISIBLE); e.setVisibility(android.view.View.VISIBLE); ((android.view.ViewGroup) e.getParent()).removeView(e); f.complete(true); } catch (Throwable t) { f.completeExceptionally(t); } }, 100);
            });
            eq(f.get(9, java.util.concurrent.TimeUnit.SECONDS), true);
            eq(s.getSystemService(android.hardware.ConsumerIrManager.class).hasIrEmitter(), false);
        });
        s.test("health statistics", () -> { eq(s.getSystemService(SystemHealthManager.class).takeMyUidSnapshot() != null, true); });
    }
}
