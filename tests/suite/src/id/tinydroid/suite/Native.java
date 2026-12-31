package id.tinydroid.suite;

import dalvik.annotation.optimization.CriticalNative;

/** Native code, if this suite was built with some. */
class Native {
    static native int signal(); static native int fontlist(); static native int write(); static native int network();
    static native void here();
    static native int world();
    static native void count(int n);
    static native int stop(int us);
    static native int address(int fd); static native int read(int fd); static native int map(int fd, int off, int n); static native int entrust(int fd);
    static native long releaser(int what);
    static native int socket(int port);
    static native int busy();
    static native int talk(boolean on);
    static native int trap();
    static native int middle();
    static native int open();
    static native int inherit();
    static native int gate();
    static native int named(String dir);
    static native int pautan(String dir);
    static native int mail(int what);
    static native int followup(int[] a, int[] b, int n);
    static native int followupEnd(int[] a);
    static native int keep(); static native int givenBack(long queue); static native int lockAssets(android.content.res.AssetManager m);
    static native long grows(String path, long was);
    /** From where to where a file is mapped, and which part of it */
    static String mapped(java.io.File f) throws Exception {
        java.util.TreeSet<String> t = new java.util.TreeSet<>();
        for (String l : java.nio.file.Files.readAllLines(java.nio.file.Paths.get("/proc/self/maps"))) if (l.endsWith("/" + f.getName())) { String[] p = l.split(" +"); t.add(p[0] + " " + p[2]); }
        return t.toString();
    }
    @CriticalNative static native long bare(int a, long b, float c, double d, int e, long f, int g, int h, int i, int j, long k);
    @CriticalNative static native double third(double x);
    static native int register(); static native boolean describe(Runnable r); static native int letters();
    static native String string(int how, byte[] b, String charset);
    static native int itself(int[] large, int[] small);
    /** A part of an open file, or a whole one by its name, played by OpenSL ES: 0, or which step went wrong */
    static native int song(int fd, long off, long len, String path, int ms);
    static native int frame();
    static void all(Suite s) {
        if (Native.class.getClassLoader().getResource("lib/arm64-v8a/libnative.so") == null) return;
        System.loadLibrary("native");
        for (int k = 0; k < 3; k++) s.test("signals " + k, () -> {
            java.util.concurrent.SynchronousQueue<String> q = new java.util.concurrent.SynchronousQueue<>();
            String[] got = new String[1];
            Thread t = new Thread(() -> { here(); try { got[0] = q.take(); } catch (InterruptedException e) { } });
            t.start(); Thread.sleep(20);
            Suite.eq(signal(), 15);
            q.put("mail"); t.join(); Suite.eq(got[0], "mail");
        });
        s.test("signals in the middle", () -> Suite.eq(middle(), 8));
        s.test("the world stops, and goes on", () -> { for (int k = 0; k < 2; k++) Suite.eq(world(), 0); });
        s.test("a signal on the way back to Java", () -> {
            java.util.concurrent.SynchronousQueue<String> q = new java.util.concurrent.SynchronousQueue<>(); int bad = 0;
            Thread t = new Thread(() -> { try { do count(150000); while (!q.take().equals("end")); } catch (InterruptedException e) { } }); stop(-1); t.start();
            for (int i = 0; i < 150 && bad == 0; i++) { bad = stop(i % 30 * 40); q.put(i == 149 || bad != 0 ? "end" : "again"); }
            t.join(); Suite.eq(bad, 0);
        });
        s.test("files that are opened while signals come", () -> { s.getFilesDir(); Suite.eq(open(), 4); });
        s.test("locks with priority inheritance", () -> { for (int k = 0; k < 2; k++) Suite.eq(inherit(), 7); });
        s.test("a futex with a second word", () -> { for (int k = 0; k < 3; k++) Suite.eq(gate(), 4); });
        s.test("local sockets with a path in native code", () -> Suite.eq(named(s.getFilesDir().getPath()), 13));
        s.test("symbolic links in native code", () -> { new java.io.File(s.getFilesDir(), "tali").mkdirs(); for (int k = 0; k < 2; k++) Suite.eq(pautan(s.getFilesDir() + "/tali"), 11); });
        s.test("a pipe wakes somebody on another processor", () -> {
            mail(0); String late = ""; long t = System.nanoTime();
            // this thread is never at rest, so nobody looks around for others who might have something to do
            while (mail(2) < 0 && System.nanoTime() - t < 40000000000L);
            // (that takes seconds without the translator)
            Suite.eq(mail(2), 0);
            for (int k = 1; k <= 40 && late.isEmpty(); k++) {
                t = System.nanoTime(); while (System.nanoTime() - t < 1500000);
                t = System.nanoTime(); mail(1); while (mail(2) < k && System.nanoTime() - t < 1000000000);
                if (mail(2) < k) late = k + " not there after a second";
            }
            Suite.eq(mail(3), 0); Suite.eq(late, "");
        });
        s.test("threads from both sides", () -> {
            int[] bad = { 0 }; Thread w = new Thread(() -> bad[0] = busy()); long t = System.nanoTime(); w.start();
            for (int i = 0; i < 60; i++) { Thread x = new Thread(Native::here); x.start(); x.join(); }
            w.join(); Suite.eq(bad[0], 0); t = (System.nanoTime() - t) / 1000000; Suite.eq(t < 2500 ? "" : t + " ms", "");
        });
        s.test("the list of fonts for native code", () -> Suite.eq(fontlist(), 0));
        s.test("names asked for one network", () -> Suite.eq(network(), 0));
        s.test("code that is written while it runs", () -> Suite.eq(write(), 0));
        s.test("native threads that call Java", () -> {
            int[] bad = { -1 }; Thread w = new Thread(() -> bad[0] = talk(true)); w.start(); Thread.sleep(5);
            // each of these is the first one in its place: they all stay until the end
            Object[] some = new Object[64]; Thread[] all = new Thread[80]; java.util.concurrent.CountDownLatch end = new java.util.concurrent.CountDownLatch(1);
            for (int i = 0; i < all.length; i++) {
                all[i] = new Thread(() -> { here(); try { end.await(); } catch (InterruptedException e) { } }); all[i].start();
                for (int k = 0; k < 2000; k++) some[k & 63] = new byte[900];
                Thread.yield();
            }
            talk(false); w.join(); end.countDown(); for (Thread x : all) x.join(); Suite.eq(bad[0], 0);
        });
        s.test("an array that is written after it was given back", () -> {
            int[] a = new int[4], b = { 1, 2, 3, 4 }; Suite.eq(followup(a, b, 4), 7);
            Suite.eq(java.util.Arrays.toString(a) + java.util.Arrays.toString(b), "[7, 102, 102, 103][1, 2, 3, 9]");
            int[] c = new int[2]; Suite.eq(followupEnd(c), 0); Suite.eq(java.util.Arrays.toString(c), "[1, 2]");
        });
        s.test("native methods without environment and class", () -> {
            Suite.eq(bare(1, 2, 3.5f, 4.25, 5, 6, 7, 8, 9, 10, 11), 1234567891011L);
            Suite.eq(register(), 0); for (int k = 0; k < 2; k++) Suite.eq((long) third(27), 9L);
        });
        // the frame of a proxy stands in no file
        s.test("a large array comes as itself", () -> { int[] a = new int[100000], b = new int[4]; for (int k = 0; k < 2; k++) { a[0] = 0; Suite.eq(itself(a, b), 4); Suite.eq(a[0] + a[99999] + b[0], 3); System.gc(); } });
        s.test("a string whose constructor native code calls itself", () -> {
            for (int k = 0; k < 5; k++) Suite.eq(string(k, new byte[] { 'h', (byte) 0xc3, (byte) 0xa9, '!' }, "UTF-8"), "h\u00e9!");
            // what goes wrong in there is an exception for whoever called
            try { string(0, new byte[1], "none"); Suite.eq("no exception", ""); } catch (Exception e) { Suite.eq(e.getClass().getSimpleName(), "UnsupportedEncodingException"); }
        });
        s.test("letters beyond ASCII in the C library", () -> Suite.eq(Integer.toHexString(letters()), "1ffff"));
        s.test("native code describes what came out of a proxy", () -> Suite.eq(describe((Runnable) java.lang.reflect.Proxy.newProxyInstance(Native.class.getClassLoader(), new Class<?>[] { Runnable.class }, (p, m, a) -> { throw new IllegalStateException("this one is described"); })), true));
        s.test("a mapped file that grows, moves and is emptied", () -> {
            java.io.File f = new java.io.File(s.getCacheDir(), "grows.db"); long at = grows(f.getPath(), 0); Suite.eq(at > 0, true);
            Suite.eq(mapped(f), String.format("[%x-%x 00001000, %x-%x 00005000]", at + 0x1000, at + 0x4000, at + 0x5000, at + 0x10000));
            // the first time that a library is loaded, those that it needs are looked for among all that is mapped
            System.loadLibrary("keep"); Suite.eq(keep(), 7);
            Suite.eq(grows("", at), 0L); Suite.eq(mapped(f), "[]"); f.delete();
        });
        s.test("a worker posts a frame to another thread", () -> { System.loadLibrary("keep"); Suite.eq(frame(), 1); });
        s.test("a library that needs only libandroid", () -> { System.loadLibrary("keep"); Suite.eq(keep(), 7); });
        s.test("native code takes the lock of the assets itself", () -> { System.loadLibrary("keep"); for (int k = 0; k < 2; k++) { Suite.eq(lockAssets(s.getAssets()), 0); Suite.eq(s.getString(android.R.string.ok).isEmpty(), false); } });
        s.test("an event that native code reads after it has given it back", () -> {
            System.loadLibrary("keep");
            java.util.concurrent.LinkedBlockingQueue<Object> got = new java.util.concurrent.LinkedBlockingQueue<>();
            android.os.HandlerThread h = new android.os.HandlerThread("queue"); h.start();
            new android.os.Handler(h.getLooper()).post(() -> {
                try {
                    Class<?> k = android.view.InputQueue.class, f = Class.forName("android.view.InputQueue$FinishedInputEventCallback");
                    Object q = k.getConstructor().newInstance(), back = java.lang.reflect.Proxy.newProxyInstance(f.getClassLoader(), new Class<?>[] { f }, (p, m, a) -> { got.add(a[0] + " " + a[1]); return null; });
                    java.lang.reflect.Method send = k.getMethod("sendInputEvent", android.view.InputEvent.class, Object.class, boolean.class, f);
                    send.invoke(q, new android.view.KeyEvent(0, 29), "first", true, back); send.invoke(q, new android.view.KeyEvent(0, 30), "second", false, back);
                    got.add(givenBack((long) k.getMethod("getNativePtr").invoke(q)));
                } catch (Throwable e) { got.add(e); }
            });
            for (Object want : new Object[] { 129130, "first false", "second true" }) Suite.eq(got.poll(5, java.util.concurrent.TimeUnit.SECONDS), want);
            h.quitSafely();
        });
        s.test("programs of an app", () -> {
            String prog = s.getApplicationInfo().nativeLibraryDir + "/libprogram.so"; java.io.File here = s.getFilesDir();
            ProcessBuilder b = new ProcessBuilder(prog, "one two", "", "\u00e9").directory(here); b.environment().put("NAME", "test=1"); Process p = b.start();
            Suite.eq(new java.io.BufferedReader(new java.io.InputStreamReader(p.getInputStream())).readLine(), "4[one two][][\u00e9] " + here.getCanonicalPath() + " test=1 0"); Suite.eq(p.waitFor(), 42);
            Process q = new ProcessBuilder(prog, "copy").start(); byte[] d = new byte[300000]; new java.util.Random(5).nextBytes(d);
            Thread w = new Thread(() -> { try (java.io.OutputStream o = q.getOutputStream()) { o.write(d); } catch (java.io.IOException e) { } }); w.start();
            java.io.DataInputStream i = new java.io.DataInputStream(q.getInputStream()); byte[] g = new byte[d.length]; i.readFully(g); Suite.eq(i.read(), -1); int bad = 0; for (int k = 0; k < g.length; k++) if (g[k] != (d[k] ^ 1)) bad++; Suite.eq(bad, 0);
            Suite.eq(new java.io.BufferedReader(new java.io.InputStreamReader(q.getErrorStream())).readLine(), "300000"); Suite.eq(q.waitFor(), 0);
            Suite.eq(new ProcessBuilder(prog, "crash").start().waitFor(), 134);
            // nothing is lost, also not after a while, when the memory of the device begins to be packed
            int lost = 0; for (int k = 0; k < 120; k++) { Process e = new ProcessBuilder(prog, "a").start(); if (new java.io.BufferedReader(new java.io.InputStreamReader(e.getInputStream())).readLine() == null) lost++; e.waitFor(); } Suite.eq(lost, 0);
            Process t = new ProcessBuilder(prog, "sleep").start(); Suite.eq(t.getInputStream().read(), (int) 'x'); t.destroy(); Suite.eq(t.waitFor() > 128, true);
            Process h = Runtime.getRuntime().exec(new String[] { "sh", "-c", "echo halo | " + prog + " copy; " + prog + " a | wc -c" }); Suite.eq(new java.io.BufferedReader(new java.io.InputStreamReader(h.getInputStream())).readLine(), "i`mn\u000b16"); h.waitFor();
            // one that goes on and on, and nobody reads any more: it ends, too
            long now = android.os.SystemClock.uptimeMillis(); Process z = Runtime.getRuntime().exec(new String[] { "sh", "-c", "cat /dev/zero | " + prog + " copy | head -c 3 | wc -c" }); Suite.eq(new java.io.BufferedReader(new java.io.InputStreamReader(z.getInputStream())).readLine().trim(), "3"); Suite.eq(z.waitFor(), 0); Suite.eq(android.os.SystemClock.uptimeMillis() - now < 5000, true);
        });
        s.test("programs that start others", () -> {
            String d = s.getApplicationInfo().nativeLibraryDir; Process p = new ProcessBuilder(d + "/libprogram.so", "parent", d + "/libnative.so").directory(s.getFilesDir()).start();
            String l = new java.io.BufferedReader(new java.io.InputStreamReader(p.getInputStream())).readLine(); Suite.eq(p.waitFor(), 0); Suite.eq(l, "from the shell");
            // a script that is not for the shell
            java.io.File f = new java.io.File(s.getFilesDir(), "naskah"); try (java.io.FileOutputStream o = new java.io.FileOutputStream(f)) { o.write(("#!" + d + "/libprogram.so one\nexit 3\n").getBytes()); }
            Process q = new ProcessBuilder(f.getPath(), "two").start(); Suite.eq(new java.io.BufferedReader(new java.io.InputStreamReader(q.getInputStream())).readLine().startsWith("4[one][" + f.getPath() + "][two]"), true); Suite.eq(q.waitFor(), 42); f.delete();
        });
        s.test("programs that are their own child", () -> {
            Process p = new ProcessBuilder(s.getApplicationInfo().nativeLibraryDir + "/libprogram.so", "belah").directory(s.getFilesDir()).start(); byte[] b = new byte[300]; int n = 0, k; while ((k = p.getInputStream().read(b, n, 300 - n)) > 0) n += k;
            Suite.eq(p.waitFor(), 42); Suite.eq(new String(b, 0, n).startsWith("2[x] " + s.getFilesDir()), true);
        });
        s.test("a child that stays when its program has ended", () -> {
            java.io.File d = s.getFilesDir(), go = new java.io.File(d, "jalan"), f = new java.io.File(d, "tinggal"); go.delete(); f.delete();
            Suite.eq(new ProcessBuilder(s.getApplicationInfo().nativeLibraryDir + "/libprogram.so", "tinggal").directory(d).start().waitFor(), 4); Suite.eq(f.exists(), false); go.createNewFile();
            for (int i = 0; i < 500 && f.length() < 2; i++) Thread.sleep(10); Suite.eq(f.length(), 2L); go.delete(); f.delete();
        });
        s.test("programs of an app, and nobody listens", () -> {
            String prog = s.getApplicationInfo().nativeLibraryDir + "/libprogram.so";
            // the app does not want to know what goes wrong
            Process p = new ProcessBuilder(prog, "noise").start(); p.getErrorStream().close(); Suite.eq(new java.io.BufferedReader(new java.io.InputStreamReader(p.getInputStream())).readLine(), "ended"); Suite.eq(p.waitFor(java.util.concurrent.TimeUnit.SECONDS.toMillis(5), java.util.concurrent.TimeUnit.MILLISECONDS), true); Suite.eq(p.exitValue(), 7);
            // what it says and what it complains about in one: they stay in their order
            for (String[] a : new String[][] { { prog, "noise" }, { "sh", "-c", prog + " noise 2>&1" } }) { byte[] b = Suite.all(new ProcessBuilder(a).redirectErrorStream(a[0] == prog).start().getInputStream()); Suite.eq(b.length, 400005); Suite.eq(new String(b, 400000, 5), "ended"); }
            // a program that does not read: whoever writes to it has to wait, and what he has does not pile up
            Process q = new ProcessBuilder(prog, "sleep").start(); long[] n = { 0 }; Thread w = new Thread(() -> { byte[] b = new byte[16384]; try { java.io.OutputStream o = q.getOutputStream(); while (n[0] < 64 << 20) { o.write(b); o.flush(); n[0] += b.length; } } catch (java.io.IOException e) { } }); w.start();
            Suite.eq(q.getInputStream().read(), (int) 'x'); long was = -1; for (int i = 0; i < 100 && was != n[0]; i++) { was = n[0]; Thread.sleep(200); } q.destroy(); w.join(5000); Suite.eq(w.isAlive(), false); Suite.eq(was < 4 << 20 ? "" : was + " bytes", "");
        });
        s.test("servers that are programs, and programs that talk to servers", () -> {
            String prog = s.getApplicationInfo().nativeLibraryDir + "/libprogram.so"; java.io.File here = s.getFilesDir(); int port; try (java.net.ServerSocket l = new java.net.ServerSocket(0)) { port = l.getLocalPort(); }
            Process p = new ProcessBuilder(prog, "layan", "" + port).directory(here).start(); Suite.eq(p.getInputStream().read(), (int) 'x'); byte[] d = new byte[300000]; new java.util.Random(6).nextBytes(d);
            for (String at : new String[] { "127.0.0.1", "::1" }) try (java.net.Socket c = new java.net.Socket(java.net.InetAddress.getByName(at), port)) {
                Thread w = new Thread(() -> { try { c.getOutputStream().write(d); c.shutdownOutput(); } catch (java.io.IOException e) { } }); w.start();
                byte[] g = Suite.all(c.getInputStream()); int bad = 0; for (int k = 0; k < g.length; k++) if (g[k] != (d[k] ^ (at.equals("::1") ? 2 : 1))) bad++; Suite.eq(g.length + " " + bad, "300000 0");
            }
            // the port is taken, though not by the app; and another program finds it, too
            try { new java.net.ServerSocket(port); Suite.eq(1, 2); } catch (java.net.BindException e) { }
            Process q = new ProcessBuilder(prog, "hubung", "" + port, "abc").start(); Suite.eq(new String(Suite.all(q.getInputStream())), "c`a"); Suite.eq(q.waitFor(), 0);
            // a program talks to a server of the app
            try (java.net.ServerSocket l = new java.net.ServerSocket(0)) {
                Process r = new ProcessBuilder(prog, "hubung", "" + l.getLocalPort(), "halo").start();
                try (java.net.Socket c = l.accept()) { Suite.eq(c.getInetAddress().isLoopbackAddress(), true); Suite.eq(new String(Suite.all(c.getInputStream())), "halo"); c.getOutputStream().write("ya".getBytes()); }
                Suite.eq(new String(Suite.all(r.getInputStream())), "ya"); Suite.eq(r.waitFor(), 0);
            }
            // the local socket of the first one, which says something and ends at once: that arrives, and then the port is free
            try (android.net.LocalSocket c = new android.net.LocalSocket()) {
                c.connect(new android.net.LocalSocketAddress(new java.io.File(here, "layan.sock").getPath(), android.net.LocalSocketAddress.Namespace.FILESYSTEM));
                c.getOutputStream().write(new byte[50000]); c.shutdownOutput(); Suite.eq(Suite.all(c.getInputStream()).length, 50000);
            }
            Suite.eq(p.waitFor(), 5); try { new java.net.Socket("127.0.0.1", port); Suite.eq(1, 2); } catch (java.net.ConnectException e) { } new java.net.ServerSocket(port).close();
        });
        s.test("native hooks", () -> { for (int k = 0; k < 2; k++) Suite.eq(trap(), 12); });
        s.test("addresses where nothing is", () -> {
            for (int k = 0; k < 2; k++) try (android.os.ParcelFileDescriptor d = android.os.ParcelFileDescriptor.open(new java.io.File(s.getPackageCodePath()), android.os.ParcelFileDescriptor.MODE_READ_ONLY)) { Suite.eq(address(d.getFd()), 15); }
        });
        if (!Suite.prop("debug.port").isEmpty()) s.test("native sockets", () -> Suite.eq(socket(Integer.parseInt(Suite.prop("debug.port"))), 25));
        s.test("stress: memory that the app's own code frees", () -> {
            java.lang.reflect.Method m = Class.forName("libcore.util.NativeAllocationRegistry").getDeclaredMethod("applyFreeFunction", long.class, long.class); m.setAccessible(true);
            m.invoke(null, releaser(0), releaser(1)); m.invoke(null, releaser(0), releaser(1)); Suite.eq(releaser(2), 14L);
        });
        System.loadLibrary("song");
        s.test("OpenSL files", () -> {
            try (android.content.res.AssetFileDescriptor a = s.getResources().openRawResourceFd(R.raw.mp3_stereo)) { Suite.eq(song(a.getParcelFileDescriptor().getFd(), a.getStartOffset(), a.getLength(), null, 500), 0); }
            java.io.File f = new java.io.File(s.getCacheDir(), "song");
            try (java.io.InputStream i = s.getResources().openRawResource(R.raw.ogg_stereo); java.io.FileOutputStream o = new java.io.FileOutputStream(f)) { o.write(Suite.all(i)); }
            Suite.eq(song(-1, 0, 0, f.getPath(), 500), 0); f.delete();
        });
    }
}
