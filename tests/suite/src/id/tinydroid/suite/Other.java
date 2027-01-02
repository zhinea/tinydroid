package id.tinydroid.suite;

import android.os.Binder;
import android.os.Bundle;
import android.os.Parcel;
import android.os.ParcelFileDescriptor;
import android.os.SystemClock;
import java.io.*;
import java.lang.invoke.*;
import java.net.*;
import java.util.*;
import java.util.concurrent.TimeUnit;
import org.xml.sax.*;
import org.xml.sax.ext.DefaultHandler2;

/** Smaller parts that apps stumble over when they are missing. */
class Other {
    static void eq(Object a, Object b) { Suite.eq(a, b); }
    static void eq(String[] a, Object none, String... b) { Suite.eq(Arrays.toString(a), Arrays.toString(b)); }
    /** Runs a program: exit code, output, complaints */
    @java.lang.annotation.Retention(java.lang.annotation.RetentionPolicy.RUNTIME) @interface Title { String value(); }
    static void berjudul(int a, @Title("name") String b, @Title("large") long c) { }
    /** Annotations inside of others, all of the same shape: one in an array, and one by itself */
    @java.lang.annotation.Retention(java.lang.annotation.RetentionPolicy.RUNTIME) @interface Titles { Title[] value(); Title last(); }
    static class Titled {
        @Titles(value = @Title("a"), last = @Title("b")) void a() { }
        @Titles(value = @Title("c"), last = @Title("d")) void c() { }
        @Titles(value = @Title("e"), last = @Title("f")) void e() { }
        @Titles(value = @Title("g"), last = @Title("h")) void g() { }
    }
    static String[] run(String... a) throws Exception { Process p = Runtime.getRuntime().exec(a); p.getOutputStream().close(); String o = new String(Suite.all(p.getInputStream())), e = new String(Suite.all(p.getErrorStream())); return new String[] { "" + p.waitFor(), o, e }; }
    /** Two that take the same intent, and say who they are */
    public static class One extends android.app.Activity { int me() { return 11; } @Override protected void onCreate(android.os.Bundle b) { super.onCreate(b); setResult(me() + getIntent().getIntExtra("n", 0)); finish(); } }
    public static class Two extends One { @Override int me() { return 12; } }
    static class Handled { int n; static long all = 7; static String text = "old"; @Override public String toString() { return "own"; } MethodHandle above() throws Exception { return MethodHandles.lookup().findSpecial(Object.class, "toString", MethodType.methodType(String.class), Handled.class); } }
    interface Greeter { String name(); default String greet(String s, int n) { return s + " " + name() + " " + n; } }
    interface Of { MethodHandle of(Object h, String name) throws Exception; }
    /** Whoever calls a handle may get anything thrown at him */
    interface Any { void run() throws Throwable; }
    static void any(Suite s, String name, Any a) { s.test(name, () -> { try { a.run(); } catch (Exception | Error e) { throw e; } catch (Throwable e) { throw new AssertionError(e); } }); }
    static void all(Suite s) {
        s.test("method handles", () -> { java.lang.reflect.Constructor<?> c = Class.forName("id.tinydroid.suite.Handles").getDeclaredConstructor(); c.setAccessible(true); ((Runnable) c.newInstance()).run(); });
        s.test("mail, clock and calendar", () -> {
            // every phone has an app for these, and many an app falls if nobody takes them: a link to a mail address in Compose does
            for (android.content.Intent i : new android.content.Intent[] { new android.content.Intent("android.intent.action.VIEW", android.net.Uri.parse("mailto:a@example.test")), new android.content.Intent("android.intent.action.SENDTO", android.net.Uri.parse("mailto:")), new android.content.Intent(android.provider.AlarmClock.ACTION_SET_TIMER), new android.content.Intent("android.intent.action.INSERT", android.provider.CalendarContract.Events.CONTENT_URI) }) s.startActivity(i);
            try { s.startActivity(new android.content.Intent("com.example.NOT_THERE")); Suite.eq(1, 2); } catch (android.content.ActivityNotFoundException e) { }
        });
        s.test("who has signed the platform", () -> {
            android.content.pm.PackageManager p = s.getPackageManager();
            for (android.content.pm.Signature x : p.getPackageInfo("android", android.content.pm.PackageManager.GET_SIGNING_CERTIFICATES).signingInfo.getApkContentsSigners()) Suite.cert(x.toByteArray()).verify(Suite.cert(x.toByteArray()).getPublicKey());
            // a permission that nobody has made is a sign that some app is not there
            Suite.eq(p.getPermissionInfo("android.permission.CAMERA", 0).packageName, "android");
            for (String n : new String[] { "com.example.other.PERMISSION", "android.permission.POST_NOTIFICATIONS" }) try { p.getPermissionInfo(n, 0); throw new AssertionError(n); } catch (android.content.pm.PackageManager.NameNotFoundException e) { }
        });
        s.test("which of two activities", () -> {
            android.content.pm.PackageManager p = s.getPackageManager(); android.content.Intent i = new android.content.Intent("id.tinydroid.suite.PICK").putExtra("n", 100), one = new android.content.Intent("id.tinydroid.suite.SURE").putExtra("n", 100);
            eq(p.queryIntentActivities(i, 0).size(), 2); eq(p.resolveActivity(i, 0).activityInfo.packageName, "android"); eq(one.resolveActivity(p).getClassName(), Two.class.getName());
            // one comes first
            Phonebook.Request.got.clear(); s.startActivity(new android.content.Intent(s, Phonebook.Request.class).putExtra("i", one)); eq(Phonebook.Request.got.poll(8, java.util.concurrent.TimeUnit.SECONDS), "9 112"); Phonebook.until(s, s::hasWindowFocus);
            // both are as good: somebody has to say so, and whoever has asked hears from the one that was chosen
            s.startActivity(new android.content.Intent(s, Phonebook.Request.class).putExtra("i", i)); Touch.tap(s, "The two"); eq(Phonebook.Request.got.poll(8, java.util.concurrent.TimeUnit.SECONDS), "9 112"); Phonebook.until(s, s::hasWindowFocus);
            s.startActivity(new android.content.Intent(s, Phonebook.Request.class).putExtra("i", i)); Touch.tap(s, "The one"); eq(Phonebook.Request.got.poll(8, java.util.concurrent.TimeUnit.SECONDS), "9 111"); Phonebook.until(s, s::hasWindowFocus);
            // or nobody
            s.startActivity(new android.content.Intent(s, Phonebook.Request.class).putExtra("i", i)); Phonebook.until(s, () -> Touch.windows().stream().anyMatch(v -> v.hasWindowFocus() && v.getContext().getPackageName().equals("android") || v.hasWindowFocus() && String.valueOf(v.getContext()).contains("Share"))); new android.app.Instrumentation().sendKeyDownUpSync(android.view.KeyEvent.KEYCODE_BACK); eq(Phonebook.Request.got.poll(8, java.util.concurrent.TimeUnit.SECONDS), "9 0"); Phonebook.until(s, s::hasWindowFocus);
        });
        s.test("what is installed, the home screen and the downloads", () -> {
            android.content.pm.PackageManager p = s.getPackageManager();
            // whoever lists what is installed makes a File of each of these
            for (android.content.pm.ApplicationInfo a : p.getInstalledApplications(0)) for (String x : new String[] { a.sourceDir, a.publicSourceDir, a.nativeLibraryDir, a.dataDir, a.processName }) if (x == null) throw new AssertionError(a.packageName + " has something missing");
            eq(new File(p.getApplicationInfo("android", 0).sourceDir).exists(), true);
            android.content.pm.ResolveInfo h = p.resolveActivity(new android.content.Intent("android.intent.action.MAIN").addCategory("android.intent.category.HOME"), android.content.pm.PackageManager.MATCH_DEFAULT_ONLY); eq(h.activityInfo.packageName, "id.tinydroid.home");
            s.startActivity(new android.content.Intent(android.app.DownloadManager.ACTION_VIEW_DOWNLOADS)); Phonebook.until(s, () -> Touch.windows().stream().anyMatch(v -> v.hasWindowFocus() && Touch.see(v).contains("Downloads")));
            new android.app.Instrumentation().sendKeyDownUpSync(android.view.KeyEvent.KEYCODE_BACK); Phonebook.until(s, s::hasWindowFocus);
        });
        s.test("notifications", () -> {
            android.app.NotificationManager n = s.getSystemService(android.app.NotificationManager.class); n.createNotificationChannel(new android.app.NotificationChannel("other", "Other", android.app.NotificationManager.IMPORTANCE_LOW)); n.cancelAll();
            java.util.function.Function<String, android.app.Notification.Builder> of = t -> new android.app.Notification.Builder(s, "other").setSmallIcon(android.R.drawable.ic_dialog_info).setContentTitle(t);
            n.notify(5, of.apply("a").build()); n.notify("tag", 5, of.apply("b").build()); n.notify(5, of.apply("c").build()); n.notify(6, new android.app.Notification.Builder(s, "nobody").setSmallIcon(android.R.drawable.ic_dialog_info).build());
            android.service.notification.StatusBarNotification[] l = n.getActiveNotifications(); eq(l.length, 2); eq(l[0].getNotification().extras.getString("android.title"), "c"); eq(l[1].getTag(), "tag");
            n.cancel(5); eq(n.getActiveNotifications().length, 1); n.cancelAll(); eq(n.getActiveNotifications().length, 0);
            n.notify(7, of.apply("d").setTimeoutAfter(50).build()); eq(n.getActiveNotifications().length, 1); Phonebook.until(s, () -> n.getActiveNotifications().length == 0);
        });
        s.test("the task, and who starts", () -> {
            android.app.ActivityManager m = s.getSystemService(android.app.ActivityManager.class); eq(m.getAppTasks().size(), 1); eq(m.getAppTasks().get(0).getTaskInfo().baseActivity.getPackageName(), s.getPackageName());
            android.content.pm.LauncherApps a = s.getSystemService(android.content.pm.LauncherApps.class); List<android.content.pm.LauncherActivityInfo> l = a.getActivityList(s.getPackageName(), android.os.Process.myUserHandle()); eq(l.get(0).getComponentName(), s.getPackageManager().getLaunchIntentForPackage(s.getPackageName()).getComponent());
        });
        s.test("printing", () -> {
            android.print.PrintManager p = s.getSystemService(android.print.PrintManager.class); String[] saw = { "" }; File d = new File("/sdcard/Download/suite print.pdf"); d.delete();
            android.print.PrintDocumentAdapter a = new android.print.PrintDocumentAdapter() {
                android.print.PrintAttributes how;
                @Override public void onStart() { saw[0] += "start "; }
                @Override public void onLayout(android.print.PrintAttributes was, android.print.PrintAttributes n, android.os.CancellationSignal c, LayoutResultCallback r, Bundle b) { how = n; saw[0] += n.getMediaSize().getId() + " "; r.onLayoutFinished(new android.print.PrintDocumentInfo.Builder("suite print").setPageCount(1).build(), true); }
                @Override public void onWrite(android.print.PageRange[] g, ParcelFileDescriptor f, android.os.CancellationSignal c, WriteResultCallback r) {
                    android.print.pdf.PrintedPdfDocument x = new android.print.pdf.PrintedPdfDocument(s, how); android.graphics.pdf.PdfDocument.Page q = x.startPage(0); q.getCanvas().drawText("Suite", 50, 60, new android.graphics.Paint()); x.finishPage(q);
                    try { x.writeTo(new FileOutputStream(f.getFileDescriptor())); } catch (IOException e) { r.onWriteFailed("" + e); return; } saw[0] += "write "; r.onWriteFinished(g);
                }
                @Override public void onFinish() { saw[0] += "finish"; }
            };
            android.print.PrintJob[] j = { null, null }; s.runOnUiThread(() -> j[0] = p.print("Suite", a, null)); Touch.tap(s, "Save as PDF"); Phonebook.until(s, () -> saw[0].endsWith("finish")); eq(saw[0], "start ISO_A4 write finish"); eq(j[0].isCompleted(), true); eq(j[0].getInfo().getLabel(), "Suite");
            try (FileInputStream f = new FileInputStream(d)) { eq(new String(Suite.all(f), 0, 5), "%PDF-"); } d.delete(); Phonebook.until(s, s::hasWindowFocus);
            // and nobody wants it after all
            saw[0] = ""; s.runOnUiThread(() -> j[1] = p.print("Suite", a, null)); Touch.tap(s, "Cancel"); Phonebook.until(s, () -> j[1] != null && j[1].isCancelled()); eq(d.exists(), false); eq(p.getPrintJobs().size(), 2); Phonebook.until(s, s::hasWindowFocus);
        });
        s.test("services that a phone always has", () -> {
            for (String n : new String[] { "crossprofileapps", "file_integrity", "blob_store", "ipsec", "slice", "restrictions", "print", "hardware_properties" }) if (s.getSystemService(n) == null) throw new AssertionError("no " + n);
            android.content.pm.CrossProfileApps c = s.getSystemService(android.content.pm.CrossProfileApps.class); eq(c.getTargetUserProfiles().size(), 0); eq(c.canInteractAcrossProfiles(), false); eq(s.getSystemService(android.os.UserManager.class).isManagedProfile(), false);
            eq(Arrays.toString(s.getPackageManager().currentToCanonicalPackageNames(new String[] { "a.b", "c" })), "[a.b, c]");
            eq(Arrays.toString(s.getSystemService(android.os.Vibrator.class).areEffectsSupported(0, 1)), "[2, 2]"); eq(s.getSystemService(android.os.Vibrator.class).arePrimitivesSupported(1, 2, 3).length, 3);
            eq(s.getSystemService(android.content.RestrictionsManager.class).getApplicationRestrictions().isEmpty(), true);
        });
        // every picture that a theme names is there, also in the themes of the first phones
        s.test("old themes", () -> {
            Throwable[] bad = { null }; java.util.concurrent.CountDownLatch l = new java.util.concurrent.CountDownLatch(1);
            s.runOnUiThread(() -> { try { for (int t : new int[] { android.R.style.Theme, android.R.style.Theme_Light, android.R.style.Theme_Holo, android.R.style.Theme_Holo_Light, android.R.style.Theme_Material }) {
                android.view.ContextThemeWrapper c = new android.view.ContextThemeWrapper(s, t); new android.widget.CheckBox(c); new android.widget.RadioButton(c); new android.widget.Switch(c); new android.widget.Spinner(c); new android.widget.EditText(c); new android.widget.SeekBar(c); new android.widget.RatingBar(c); new android.widget.NumberPicker(c); new android.widget.SearchView(c); new android.widget.QuickContactBadge(c); new android.widget.AutoCompleteTextView(c); new android.widget.ToggleButton(c); new android.widget.DatePicker(c); new android.widget.CalendarView(c);
            } } catch (Throwable e) { bad[0] = e; } l.countDown(); });
            l.await(); if (bad[0] != null) throw new AssertionError(bad[0]);
        });
        // (those of our own classes are in src28)
        any(s, "method handles of the platform", () -> {
            MethodHandles.Lookup l = MethodHandles.lookup();
            MethodHandle cat = l.findVirtual(String.class, "concat", MethodType.methodType(String.class, String.class)), max = l.findStatic(Math.class, "max", MethodType.methodType(long.class, long.class, long.class));
            eq((String) cat.invokeExact("a", "b"), "ab"); eq((Object) cat.invoke((Object) "c", (Object) "d"), "cd"); eq((long) max.invokeExact(3L, 1L << 40), 1L << 40); eq((double) max.invoke(3, (short) 4), 4.0); eq(max.invokeWithArguments(5L, 6L), 6L);
            try { Object o = max.invokeExact(3L, 4L); eq(o, "nothing"); } catch (WrongMethodTypeException e) { }
            try { Object o = max.invoke("x", 4L); eq(o, "nothing"); } catch (ClassCastException | WrongMethodTypeException e) { }
            try { max.invoke(1L); eq(1, 2); } catch (WrongMethodTypeException e) { }
            try { l.findStatic(Integer.class, "parseInt", MethodType.methodType(int.class, String.class)).invoke("no"); eq(1, 2); } catch (NumberFormatException e) { }
            // fields, constructors, a method of the class above
            Handled h = new Handled(); l.findSetter(Handled.class, "n", int.class).invokeExact(h, 41); eq((int) l.findGetter(Handled.class, "n", int.class).invokeExact(h), 41); eq((long) l.findStaticGetter(Handled.class, "all", long.class).invokeExact(), 7L);
            eq(((StringBuilder) l.findConstructor(StringBuilder.class, MethodType.methodType(void.class, String.class)).invokeExact("xy")).reverse().toString(), "yx");
            eq(h.toString(), "own"); eq(((String) h.above().invoke(h)).startsWith("id.tinydroid.suite.Other$Handled@"), true);
            // the ones that change others
            eq((String) cat.bindTo("1").invokeExact("2"), "12"); eq((String) MethodHandles.insertArguments(cat, 1, "z").invoke("y"), "yz"); eq((String) MethodHandles.filterReturnValue(cat, l.findVirtual(String.class, "toUpperCase", MethodType.methodType(String.class))).invokeExact("a", "b"), "AB");
            eq((String) MethodHandles.dropArguments(cat, 1, int.class, double.class).invokeExact("a", 9, 2.5, "b"), "ab"); eq((String) MethodHandles.permuteArguments(cat, cat.type(), 1, 0).invokeExact("a", "b"), "ba");
            eq((String) MethodHandles.guardWithTest(l.findVirtual(String.class, "isEmpty", MethodType.methodType(boolean.class)).asType(MethodType.methodType(boolean.class, String.class)), cat, MethodHandles.dropArguments(cat.bindTo("full "), 1, String.class)).invoke("q", "r"), "full q");
            MethodHandle f = l.findStatic(String.class, "format", MethodType.methodType(String.class, String.class, Object[].class)); eq((String) f.invoke("%s-%d", "a", 5), "a-5"); eq((String) f.asSpreader(Object[].class, 1).invoke("%s", new Object[] { new Object[] { "k" } }), "k"); eq((Object) f.invokeWithArguments("%s%s", new Object[] { 1, 2 }), "12");
            eq((String) MethodHandles.catchException(l.findVirtual(String.class, "substring", MethodType.methodType(String.class, int.class)), StringIndexOutOfBoundsException.class, MethodHandles.dropArguments(MethodHandles.constant(String.class, "short"), 0, StringIndexOutOfBoundsException.class)).invoke("ab", 5), "short");
            eq((byte) MethodHandles.arrayElementGetter(byte[].class).invokeExact(new byte[] { 1, -2 }, 1), (byte) -2);
            // what a handle stands for
            MethodHandleInfo i = l.revealDirect(cat); eq(i.getName(), "concat"); eq(i.getReferenceKind(), MethodHandleInfo.REF_invokeVirtual); eq(i.reflectAs(java.lang.reflect.Method.class, l), String.class.getMethod("concat", String.class));
            // a default method behind a Proxy
            Greeter g = (Greeter) java.lang.reflect.Proxy.newProxyInstance(s.getClassLoader(), new Class<?>[] { Greeter.class }, (p, m, a) -> { if (!m.isDefault()) return "somebody"; java.lang.reflect.Constructor<MethodHandles.Lookup> c = MethodHandles.Lookup.class.getDeclaredConstructor(Class.class, int.class); c.setAccessible(true); return c.newInstance(Greeter.class, -1).unreflectSpecial(m, Greeter.class).bindTo(p).invokeWithArguments(a); });
            eq(g.greet("hello", 2), "hello somebody 2");
        });
        any(s, "variable handles behind method handles", () -> {
            // (they are there, but not in the libraries that this is compiled with: they answer through handles of their methods)
            Class<?> v = Class.forName("java.lang.invoke.VarHandle"), k = Class.forName("java.lang.invoke.VarHandle$AccessMode"); java.lang.reflect.Method of = v.getMethod("toMethodHandle", k), by = k.getMethod("valueFromMethodName", String.class); MethodHandles.Lookup l = MethodHandles.lookup();
            Object n = MethodHandles.Lookup.class.getMethod("findVarHandle", Class.class, String.class, Class.class).invoke(l, Handled.class, "n", int.class), t = MethodHandles.Lookup.class.getMethod("findStaticVarHandle", Class.class, String.class, Class.class).invoke(l, Handled.class, "text", String.class);
            Object e = MethodHandles.class.getMethod("arrayElementVarHandle", Class.class).invoke(null, long[].class), o = MethodHandles.class.getMethod("byteArrayViewVarHandle", Class.class, java.nio.ByteOrder.class).invoke(null, int[].class, java.nio.ByteOrder.BIG_ENDIAN);
            Of f = (h, name) -> (MethodHandle) of.invoke(h, by.invoke(null, name)); Handled h = new Handled();
            f.of(n, "set").invoke(h, 5); eq((int) f.of(n, "getVolatile").invoke(h), 5); eq((boolean) f.of(n, "compareAndSet").invoke(h, 4, 6), false); eq((boolean) f.of(n, "compareAndSet").invoke(h, 5, 6), true); eq((int) f.of(n, "getAndAdd").invoke(h, 10), 6); eq((int) f.of(n, "getAndBitwiseXor").invoke(h, 1), 16); eq(h.n, 17);
            eq((Object) f.of(t, "compareAndExchange").invoke("other", "new"), "old"); eq((Object) f.of(t, "getAndSet").invoke("new"), "old"); eq(Handled.text, "new"); Handled.text = "old";
            long[] a = { 1, 2 }; eq((long) f.of(e, "getAndAdd").invoke(a, 1, 1L << 33), 2L); eq(a[1], (1L << 33) + 2); try { f.of(e, "get").invoke(a, 2); eq(1, 2); } catch (ArrayIndexOutOfBoundsException x) { }
            byte[] b = new byte[8]; f.of(o, "set").invoke(b, 1, 0x01020304); eq(b[1] + " " + b[4], "1 4"); eq((int) f.of(o, "getAndAdd").invoke(b, 4, 1), 0x04000000); eq(b[7], (byte) 1);
            try { f.of(n, "set").invoke(null, 5); eq(1, 2); } catch (NullPointerException x) { }
        });
        s.test("exec", () -> {
            eq(run("getprop", "ro.build.version.sdk")[1], "30\n"); eq(run("/system/bin/sh", "-c", "echo a b; echo c >&2; exit 3"), null, "3", "a b\n", "c\n"); eq(run("/system/bin/sh", "-c", "echo a > /dev/stderr; echo b > /dev/stdout"), null, "0", "b\n", "a\n");
            for (String[] c : new String[][] { { "su" }, { "/system/xbin/su", "-c", "id" }, { "not-there" }, { "/system/bin/not-there" } }) try { run(c); eq(1, 2); } catch (IOException e) { eq(e.getMessage().contains("error=2, No such file or directory"), true); }
            eq(run("which", "su"), null, "1", "", ""); eq(run("id", "-u")[1], android.os.Process.myUid() + "\n");
            // both ways at once, more than a pipe holds
            byte[] d = new byte[300_000]; new Random(9).nextBytes(d); Process p = new ProcessBuilder("cat").start(); Thread t = new Thread(() -> { try (OutputStream o = p.getOutputStream()) { o.write(d); } catch (IOException e) { } }); t.start(); eq(Arrays.equals(Suite.all(p.getInputStream()), d), true); eq(p.waitFor(), 0);
            // on the main thread, waiting for something that asks the package manager
            String[] r = { null }; java.util.concurrent.CountDownLatch l = new java.util.concurrent.CountDownLatch(1); s.runOnUiThread(() -> { try { r[0] = run("pm", "path", s.getPackageName())[1]; } catch (Exception e) { r[0] = "" + e; } l.countDown(); }); eq(l.await(5, TimeUnit.SECONDS), true); eq(r[0], "package:" + s.getPackageCodePath() + "\n");
            ProcessBuilder b = new ProcessBuilder("sh", "-c", "echo $ONE; pwd; ls nothing"); b.environment().put("ONE", "two three"); b.directory(s.getCacheDir()).redirectErrorStream(true); Process q = b.start(); eq(new String(Suite.all(q.getInputStream())).startsWith("two three\n" + s.getCacheDir().getPath() + "\nls: nothing"), true); eq(q.waitFor(), 1);
            Process z = new ProcessBuilder("sleep", "100").start(); try { z.exitValue(); eq(1, 2); } catch (IllegalThreadStateException e) { } eq(z.waitFor(20, TimeUnit.MILLISECONDS), false); z.destroy(); eq(z.waitFor(), 143); eq(z.isAlive(), false);
            File f = new File(s.getCacheDir(), "x.sh"); Suite.write(f, "#!/system/bin/sh\necho script $1\n"); eq(run(f.getPath(), "one")[1], "script one\n"); File g = new File(s.getCacheDir(), "out"); eq(new ProcessBuilder("echo", "to a file").redirectOutput(g).start().waitFor(), 0); eq(new String(java.nio.file.Files.readAllBytes(g.toPath())), "to a file\n");
            // the end of such a program closes nothing of ours: neither its file a second time nor whatever has got the number since
            for (int i = 0; i < 20; i++) { Process y = new ProcessBuilder("echo", "" + i).redirectOutput(g).start(); eq(y.getInputStream().read(), -1); try (java.io.FileInputStream h = new java.io.FileInputStream(f)) { eq(y.waitFor(), 0); Thread.sleep(5); eq(h.read(), (int) '#'); } } f.delete(); g.delete();
            eq(run("pm", "grant", s.getPackageName(), "android.permission.BODY_SENSORS")[0], "255"); eq(run("settings", "get", "global", "device_provisioned")[1], "1\n");
        });
        s.test("providers of security", () -> {
            // made only when somebody asks, and still in the order of a phone: the rules of the app come first
            java.security.Provider[] l = java.security.Security.getProviders(); String o = ""; for (java.security.Provider p : l) o += p.getName() + " ";
            eq(o, "AndroidNSSP AndroidOpenSSL CertPathProvider AndroidKeyStoreBCWorkaround BC HarmonyJSSE AndroidKeyStore ");
            eq(java.security.MessageDigest.getInstance("SHA-256").getProvider().getName(), "AndroidOpenSSL"); eq(javax.net.ssl.TrustManagerFactory.getInstance("PKIX").getProvider().getName(), "AndroidNSSP");
            java.security.Provider mine = new java.security.Provider("Suite", 1, "") { }; eq(java.security.Security.insertProviderAt(mine, 1), 1); eq(java.security.Security.getProviders()[1].getName(), "AndroidNSSP");
            java.security.Security.removeProvider("Suite"); eq(java.security.Security.getProviders().length, l.length); eq(java.security.Security.getProvider("AndroidNSSP").getName(), "AndroidNSSP");
        });
        // the table of these grows several times, and beyond 65536 places; some go, and others take their places
        s.test("interned strings", () -> {
            String[] keep = new String[52_000]; for (int i = 0; i < keep.length; i++) { keep[i] = ("word" + i * 7).intern(); if (i % 3 == 0) ("gone" + i).intern(); }
            System.gc(); for (int i = 0; i < 9000; i++) ("later" + i).intern(); System.gc();
            for (int i = 0; i < keep.length; i++) { String o = new String("word" + i * 7); if (o.intern() != keep[i] || o == keep[i]) throw new AssertionError(i + " is another one"); }
            eq(new String("onDestroy").intern() == "onDestroy", true); long n = System.nanoTime(); String u = "\u5b57" + n; eq(u.intern() == u && ("\u5b57" + n).intern() == u, true);
        });
        s.test("names of countries", () -> {
            Locale id = new Locale("id", "ID"), en = Locale.ENGLISH;
            eq(new Locale("", "US").getDisplayCountry(en), "United States"); eq(new Locale("", "NL").getDisplayCountry(id), "Belanda"); eq(new Locale("", "JP").getDisplayCountry(id), "Jepang"); eq(new Locale("de", "CH").getDisplayCountry(en), "Switzerland");
            eq(Locale.JAPANESE.getDisplayLanguage(id), "Jepang"); eq(new Locale("ar").getDisplayLanguage(en), "Arabic"); eq(id.getDisplayLanguage(id), "Indonesia"); eq(id.getDisplayName(en), "Indonesian (Indonesia)");
            eq(Locale.getISOCountries().length, 249); eq(new Locale("", "BR").getISO3Country(), "BRA"); eq(Locale.getISOLanguages().length, 596); eq(id.getISO3Language(), "ind"); eq(Currency.getInstance(new Locale("", "SE")).getCurrencyCode(), "SEK"); eq(Currency.getInstance(id).getCurrencyCode(), "IDR");
            Set<String> n = new HashSet<>(); for (String c : Locale.getISOCountries()) n.add(new Locale("", c).getDisplayCountry(id)); eq(n.size(), 249);
        });
        s.test("sax", () -> {
            StringBuilder o = new StringBuilder();
            DefaultHandler2 h = new DefaultHandler2() {
                @Override public void startElement(String u, String l, String q, Attributes a) { o.append('<').append(u).append('|').append(l).append('|').append(q); for (int i = 0; i < a.getLength(); i++) o.append(' ').append(a.getQName(i)).append('=').append(a.getValue(i)); if (a.getIndex("not there") != -1) o.append('!'); if (l.equals("svg") && !"24".equals(a.getValue("wide"))) o.append('!'); }
                @Override public void endElement(String u, String l, String q) { o.append('/').append(q); }
                @Override public void characters(char[] c, int s, int n) { o.append(c, s, n); }
                @Override public void startCDATA() { o.append('['); }
                @Override public void comment(char[] c, int s, int n) { o.append('(').append(c, s, n).append(')'); }
            };
            String x = "<?xml version='1.0' encoding='utf-8'?>\n<!DOCTYPE svg [<!ENTITY me \"myself\">]><svg xmlns='http://x' wide='24'>\n<g a=\"1 &lt; 2\"/>é😀 &me;<![CDATA[<&>]]><!--c--></svg>";
            XMLReader r = javax.xml.parsers.SAXParserFactory.newInstance().newSAXParser().getXMLReader(); r.setContentHandler(h); r.setProperty("http://xml.org/sax/properties/lexical-handler", h); r.setFeature("http://xml.org/sax/features/namespaces", true);
            r.parse(new InputSource(new ByteArrayInputStream(x.getBytes("UTF-8"))));
            String w = "<http://x|svg|svg wide=24\n<http://x|g|g a=1 < 2/gé😀 myself[<&>(c)/svg"; eq(o.toString(), w);
            o.setLength(0); android.util.Xml.parse(new StringReader(x), h); eq(o.toString().replace("[", "").replace("(c)", ""), w.replace("[", "").replace("(c)", ""));
            try { android.util.Xml.parse("<a><b></a>", h); eq(1, 2); } catch (SAXParseException e) { eq(e.getMessage().contains("mismatched tag"), true); eq(e.getLineNumber(), 1); }
            try { android.util.Xml.parse("<a/>", new DefaultHandler2() { @Override public void startElement(String u, String l, String q, Attributes a) throws SAXException { throw new SAXException("enough"); } }); eq(1, 2); } catch (SAXException e) { eq(e.getMessage(), "enough"); }
        });
        s.test("forms of logcat", () -> {
            // these answer and end, they do not wait for more lines
            for (String o : new String[] { "-P", "-S", "-p" }) eq(run("logcat", o, "4321")[0], "0");
            // (lines are kept from the first time that somebody asks for them)
            run("logcat", "-d"); android.util.Log.i("Bentuk", "one"); int u = android.os.Process.myUid();
            for (String[] w : new String[][] { { "epoch,uid", " *[0-9]{10}\\.[0-9]{3} " + u + " +4321 +[0-9]+ I Bentuk  : one" }, { "brief uid", "I/Bentuk  \\(" + u + ": 4321\\): one" }, { "year,usec,zone", "20[0-9]{2}-[0-9]{2}-[0-9]{2} [0-9:]{8}\\.[0-9]{6} [+-][0-9]{4} +4321 .*: one" } }) {
                String[] r = run("logcat", "-d", "-v", w[0], "-s", "Bentuk"); String[] l = r[1].split("\n"); eq(l[l.length - 1].matches(w[1]) ? "" : l[l.length - 1], "");
            }
        });
        s.test("what is written at a parameter", () -> {
            java.lang.reflect.Parameter[] p = Other.class.getDeclaredMethod("berjudul", int.class, String.class, long.class).getParameters();
            eq(p[0].getAnnotation(Title.class), null); eq(p[1].getAnnotation(Title.class).value(), "name"); eq(p[1].isAnnotationPresent(Title.class), true); eq(p[2].getAnnotation(Title.class).value(), "large"); eq(p[2].getAnnotation(Deprecated.class), null); eq(p[1].getAnnotations().length, 1); eq(p[1].getType(), String.class);
        });
        s.test("annotations inside of others", () -> {
            StringBuilder b = new StringBuilder();
            for (String n : new String[] { "a", "c", "e", "g" }) { Titles t = Titled.class.getDeclaredMethod(n).getAnnotation(Titles.class); b.append(t.value()[0].value()).append(t.last().value()); }
            eq(b.toString(), "abcdefgh");
        });
        s.test("addresses", () -> {
            InetAddress a = InetAddress.getByName("2001:db8::1:0:5"); eq(a.getHostAddress(), "2001:db8::1:0:5"); eq(a.toString(), "/2001:db8::1:0:5"); eq(a.getHostName(), "2001:db8::1:0:5"); eq(new InetSocketAddress(a, 80).toString(), "2001:db8::1:0:5/2001:db8::1:0:5:80"); eq(Inet6Address.getByAddress(null, new byte[] { (byte) 0xfe, (byte) 0x80, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1 }, 1).getHostAddress(), "fe80::1%lo");
            eq(InetAddress.getByAddress(new byte[] { 127, 0, 0, 1 }).getHostName(), "localhost"); eq(InetAddress.getByAddress(new byte[] { 10, 0, 2, 99 }).getHostName(), "10.0.2.99"); eq(InetAddress.getByName("::1").getCanonicalHostName(), "ip6-localhost");
            try { InetAddress.getByName("not-there.invalid"); eq(1, 2); } catch (UnknownHostException e) { eq(e.getMessage(), "Unable to resolve host \"not-there.invalid\": No address associated with hostname"); }
        });
        s.test("network interfaces", () -> {
            List<String> l = new ArrayList<>(); for (NetworkInterface i : Collections.list(NetworkInterface.getNetworkInterfaces())) { l.add(i.getName()); eq(i.isUp(), true); eq(Collections.list(i.getInetAddresses()).isEmpty(), false); }
            Collections.sort(l); eq(l, Arrays.asList("lo", "wlan0")); eq(NetworkInterface.getByName("lo").isLoopback(), true); eq(NetworkInterface.getByInetAddress(InetAddress.getByName("127.0.0.1")).getName(), "lo"); eq(NetworkInterface.getByName("wlan0").getMTU(), 1500);
        });
        s.test("ends of connections", () -> {
            // the other side has to notice that a connection was closed, however that is done (tests/server.py says what it saw)
            String at = Suite.prop("debug.port"); if (at.isEmpty()) return; String me = "" + System.nanoTime(); int port; try { port = Integer.parseInt(new String(Suite.all(new URL("http://10.0.2.2:" + at + "/end").openStream()))); } catch (NumberFormatException e) { return; }
            java.util.function.Function<String, String> end = n -> { try (Socket q = new Socket("10.0.2.2", port)) { q.getOutputStream().write(("end " + me + n).getBytes()); return new String(Suite.all(q.getInputStream())); } catch (IOException e) { return "" + e; } };
            Socket a = new Socket("10.0.2.2", port); a.getOutputStream().write((me + "a").getBytes()); eq(a.getInputStream().read(), (int) '!'); a.close(); eq(end.apply("a"), "ended ");
            // while somebody waits for more of it
            Socket b = new Socket("10.0.2.2", port); b.getOutputStream().write((me + "b").getBytes()); eq(b.getInputStream().read(), (int) '!'); String[] r = { null };
            Thread t = new Thread(() -> { try { r[0] = "" + b.getInputStream().read(); } catch (IOException e) { r[0] = e.getMessage(); } }); t.start(); Thread.sleep(50); b.close(); t.join(3000); eq(r[0], "Socket closed"); eq(end.apply("b"), "ended ");
            java.nio.channels.SocketChannel c = java.nio.channels.SocketChannel.open(new InetSocketAddress("10.0.2.2", port)); c.write(java.nio.ByteBuffer.wrap((me + "c").getBytes())); eq(c.read(java.nio.ByteBuffer.allocate(9)), 1); c.close(); eq(end.apply("c"), "ended ");
            // how large its buffers are, and what else was set
            try (java.nio.channels.SocketChannel h = java.nio.channels.SocketChannel.open()) { eq(h.getOption(java.net.StandardSocketOptions.SO_RCVBUF) >= 4096 && h.getOption(java.net.StandardSocketOptions.SO_SNDBUF) >= 4096, true); eq(h.getOption(java.net.StandardSocketOptions.SO_LINGER), -1); eq(h.getOption(java.net.StandardSocketOptions.TCP_NODELAY), false);
                h.setOption(java.net.StandardSocketOptions.TCP_NODELAY, true).setOption(java.net.StandardSocketOptions.SO_RCVBUF, 50000).setOption(java.net.StandardSocketOptions.SO_LINGER, 3); eq(h.getOption(java.net.StandardSocketOptions.TCP_NODELAY), true); eq(h.getOption(java.net.StandardSocketOptions.SO_RCVBUF), 50000); eq(h.socket().getReceiveBufferSize(), 50000); eq(h.getOption(java.net.StandardSocketOptions.SO_LINGER), 3); }
            // it lives as long as it has another name
            Socket d = new Socket("10.0.2.2", port); d.getOutputStream().write((me + "d").getBytes()); eq(d.getInputStream().read(), (int) '!'); ParcelFileDescriptor m = ParcelFileDescriptor.fromSocket(d), p = m.dup(); m.close(); d.close();
            android.system.Os.write(p.getFileDescriptor(), "more".getBytes(), 0, 4); p.close(); eq(end.apply("d"), "ended more");
        });
        s.test("servers in the app", () -> {
            InetAddress here = InetAddress.getLoopbackAddress();
            // as players do it that keep what they play: a little web server for themselves
            try (ServerSocket l = new ServerSocket(0, 8, here)) {
                int port = l.getLocalPort(); eq(port > 1023, true); eq(l.getInetAddress(), here); try { new ServerSocket(port, 8, here).close(); eq(1, 2); } catch (BindException e) { }
                byte[] d = new byte[3_000_000]; new Random(4).nextBytes(d); String[] who = { null };
                Thread t = new Thread(() -> { try { for (int i = 0; i < 2; i++) try (Socket c = l.accept()) { who[0] = c.getInetAddress().isLoopbackAddress() + " " + (c.getPort() > 1023) + " " + (c.getLocalPort() == port); BufferedReader r = new BufferedReader(new InputStreamReader(c.getInputStream())); String q = r.readLine(); while (!r.readLine().isEmpty()) { } OutputStream o = c.getOutputStream(); o.write(("HTTP/1.1 200 OK\r\nContent-Length: " + d.length + "\r\nConnection: close\r\nX-Q: " + q + "\r\n\r\n").getBytes()); o.write(d); } } catch (IOException e) { who[0] = "" + e; } }); t.start();
                for (int i = 0; i < 2; i++) { HttpURLConnection h = (HttpURLConnection) new URL("http://127.0.0.1:" + port + "/song?" + i).openConnection(); eq(Arrays.equals(Suite.all(h.getInputStream()), d), true); eq(h.getHeaderField("X-Q"), "GET /song?" + i + " HTTP/1.1"); h.disconnect(); }
                t.join(3000); eq(who[0], "true true true");
                l.setSoTimeout(60); try { l.accept(); eq(1, 2); } catch (SocketTimeoutException e) { }
                // somebody waits, and it is closed
                l.setSoTimeout(0); String[] r = { null }; Thread w = new Thread(() -> { try { l.accept(); } catch (IOException e) { r[0] = e.getMessage(); } }); w.start(); Thread.sleep(50); l.close(); w.join(3000); eq(r[0], "Socket closed");
                try { new Socket(here, port); eq(1, 2); } catch (ConnectException e) { }
            }
            // the same with channels
            java.nio.channels.Selector q = java.nio.channels.Selector.open(); java.nio.channels.ServerSocketChannel l = java.nio.channels.ServerSocketChannel.open(); l.bind(new InetSocketAddress(here, 0)); int port = ((InetSocketAddress) l.getLocalAddress()).getPort(); l.configureBlocking(false); eq(l.accept(), null); l.register(q, java.nio.channels.SelectionKey.OP_ACCEPT); eq(q.selectNow(), 0);
            java.nio.channels.SocketChannel c = java.nio.channels.SocketChannel.open(new InetSocketAddress(here, port)); eq(q.select(3000), 1); q.selectedKeys().clear(); java.nio.channels.SocketChannel a = l.accept(); eq(((InetSocketAddress) a.getRemoteAddress()).getPort(), ((InetSocketAddress) c.getLocalAddress()).getPort()); eq(((InetSocketAddress) c.getRemoteAddress()).getPort(), port);
            a.configureBlocking(false); java.nio.ByteBuffer b = java.nio.ByteBuffer.allocate(10); eq(a.read(b), 0); a.register(q, java.nio.channels.SelectionKey.OP_READ); c.write(java.nio.ByteBuffer.wrap("halo".getBytes())); eq(q.select(3000), 1); q.selectedKeys().clear(); eq(a.read(b), 4);
            c.close(); eq(q.select(3000), 1); eq(a.read(b), -1); a.close(); l.close(); q.close();
        });
        s.test("what waits at a channel, woken", () -> {
            Thread me = Thread.currentThread(); java.nio.channels.Selector q = java.nio.channels.Selector.open();
            for (Runnable r : new Runnable[] { q::wakeup, q::wakeup, me::interrupt }) {
                Thread t = new Thread(() -> { SystemClock.sleep(60); r.run(); }); long at = SystemClock.uptimeMillis(); t.start(); eq(q.select(5000), 0); t.join(); long ms = SystemClock.uptimeMillis() - at; if (ms < 50 || ms > 3000) throw new AssertionError("woken after " + ms + " ms");
            }
            eq(Thread.interrupted(), true);
            // one that comes too early counts for the next question, and several count as one
            q.wakeup(); q.wakeup(); long at = SystemClock.uptimeMillis(); eq(q.select(5000), 0); long early = SystemClock.uptimeMillis() - at; eq(q.select(60), 0); long all = SystemClock.uptimeMillis() - at; eq(early < 3000 && all - early >= 55, true); q.close();
            // a channel ends when the thread that waits there is interrupted, and whoever waits hears when somebody else ends it
            for (int k = 0; k < 4; k++) for (boolean end : new boolean[] { false, true }) {
                java.nio.channels.ServerSocketChannel l = java.nio.channels.ServerSocketChannel.open(); l.bind(new InetSocketAddress(InetAddress.getLoopbackAddress(), 0)); String[] got = { "still waits" }; java.nio.ByteBuffer b = java.nio.ByteBuffer.allocate(9);
                java.nio.channels.Channel c = k == 0 ? java.nio.channels.Pipe.open().source() : k == 1 ? java.nio.channels.SocketChannel.open(l.getLocalAddress()) : k == 2 ? l : java.nio.channels.DatagramChannel.open().bind(new InetSocketAddress(0));
                Thread t = new Thread(() -> { try { if (c instanceof java.nio.channels.DatagramChannel) ((java.nio.channels.DatagramChannel) c).receive(b); else if (c == l) l.accept(); else ((java.nio.channels.ReadableByteChannel) c).read(b); got[0] = "nothing"; } catch (Throwable e) { got[0] = e.getClass().getSimpleName(); } });
                t.start(); SystemClock.sleep(50); if (end) c.close(); else t.interrupt(); t.join(3000); eq(k + " " + got[0] + " " + c.isOpen(), k + (end ? " AsynchronousCloseException" : " ClosedByInterruptException") + " false"); l.close();
            }
        });
        s.test("live objects in parcels", () -> {
            // a bundle is read when the parcel that it came with is long gone, and its places are taken by others
            Bundle b = new Bundle(); Binder x = new Binder(), y = new Binder(); b.putBinder("x", x); b.putBinder("y", y); Parcel p = Parcel.obtain(); p.writeBundle(b); p.setDataPosition(0); Bundle c = p.readBundle(); p.recycle();
            Parcel q = Parcel.obtain(); for (int i = 0; i < 9; i++) q.writeStrongBinder(new Binder()); eq(c.getBinder("x") == x, true); eq(c.getBinder("y") == y, true);
            try { q.marshall(); eq(1, 2); } catch (RuntimeException e) { } q.recycle();
        });
        s.test("copies", () -> {
            File a = new File(s.getCacheDir(), "a"), b = new File(s.getCacheDir(), "b"); byte[] d = new byte[700_001]; new Random(3).nextBytes(d); try (FileOutputStream o = new FileOutputStream(a)) { o.write(d); }
            Object n = Class.forName("android.os.FileUtils").getMethod("copy", File.class, File.class).invoke(null, a, b); eq(n, 700_001L); eq(Arrays.equals(java.nio.file.Files.readAllBytes(b.toPath()), d), true);
            ParcelFileDescriptor[] p = ParcelFileDescriptor.createPipe(); new Thread(() -> { try (OutputStream o = new ParcelFileDescriptor.AutoCloseOutputStream(p[1])) { o.write(d, 0, 50_000); Thread.sleep(5); o.write(d, 50_000, 50_000); } catch (Exception e) { } }).start();
            try (InputStream i = new ParcelFileDescriptor.AutoCloseInputStream(p[0]); FileOutputStream o = new FileOutputStream(b)) { n = Class.forName("android.os.FileUtils").getMethod("copy", InputStream.class, OutputStream.class).invoke(null, i, o); } eq(n, 100_000L); eq(b.length(), 100_000L); a.delete(); b.delete();
        });
        s.test("class names with slashes", () -> {
            // native code asks like this; nobody else needs the first of these classes, so it is not there yet
            ClassLoader l = s.getClassLoader(); eq(l.loadClass("java/util/zip/CheckedOutputStream").getName(), "java.util.zip.CheckedOutputStream"); eq(l.loadClass("java/lang/String"), String.class); eq(l.loadClass("id/tinydroid/suite/Suite"), Suite.class);
            for (String n : new String[] { "java/util/NobodyHasThis", "java.util.NobodyHasThis" }) try { l.loadClass(n); eq(1, 2); } catch (ClassNotFoundException e) { }
            try { Class.forName("java/lang/String"); eq(1, 2); } catch (ClassNotFoundException e) { }
        });
        // both of these ended an app that was only shown its songs
        s.test("other scripts in Latin letters", () -> {
            android.icu.text.Transliterator t = android.icu.text.Transliterator.getInstance("Any-Latin; Latin-ASCII"); eq(t.transliterate("\u041f\u0440\u0438\u0432\u0435\u0442 \u00e9 \u3072\u3089\u304c\u306a"), "Privet e hiragana");
        });
        s.test("a window's number", () -> {
            Object[] r = { null, null }; java.util.concurrent.CountDownLatch l = new java.util.concurrent.CountDownLatch(1); android.view.View v = s.getWindow().getDecorView();
            s.runOnUiThread(() -> { r[0] = v.getWindowId(); r[1] = new android.view.View(s).getWindowId(); l.countDown(); }); l.await(); android.view.WindowId w = (android.view.WindowId) r[0];
            eq(w != null && w.equals(v.getWindowId()), true); eq(r[1], null); eq(w.isFocused(), v.hasWindowFocus());
        });
    }
}
