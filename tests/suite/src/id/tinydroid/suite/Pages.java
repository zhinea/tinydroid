package id.tinydroid.suite;

import android.app.ActivityManager;
import android.app.Service;
import android.content.*;
import android.graphics.PixelFormat;
import android.media.*;
import android.os.*;
import android.view.Surface;
import java.nio.ByteOrder;
import java.util.ArrayList;
import java.util.Locale;
import java.util.concurrent.*;

/** Services of which an app has several at once, each in a process of its own, as a browser has them for its pages. */
public abstract class Pages extends Service {
    public static class One extends Pages { }
    public static class Two extends Pages { }
    /** One of which there are as many as somebody has names for */
    public static class Many extends Pages { @Override public boolean onUnbind(Intent i) { return true; } @Override public void onRebind(Intent i) { again++; } }
    static volatile int again;
    /** The only one of its kind. It tells which process it is in. */
    public static class Alone extends Service {
        @Override public IBinder onBind(Intent i) {
            return new Binder() {
                @Override protected boolean onTransact(int code, Parcel in, Parcel out, int flags) {
                    int me = android.os.Process.myPid(); out.writeInt(me);
                    try { out.writeString(new String(java.nio.file.Files.readAllBytes(java.nio.file.Paths.get("/proc/" + me + "/cmdline"))).trim()); } catch (java.io.IOException e) { throw new IllegalStateException(e); }
                    return true;
                }
            };
        }
    }
    static { System.loadLibrary("pages"); }
    /** What is there once in a process: how many services were made in it, and how often this was called, with the number of the process as a thread of the library sees it. */
    static int made; static native int count(); static native int keys(boolean hold); static native int variable(int to); static native long room(); static native boolean there(long at); static native boolean paint(Surface s, int color); static native int kill(int pid, int sig);
    /** The same name, but not the same class over there */
    static class Word implements Parcelable {
        final String w; Word(String w) { this.w = w; }
        @Override public int describeContents() { return 0; }
        @Override public void writeToParcel(Parcel p, int flags) { p.writeString(w); }
        public static final Creator<Word> CREATOR = new Creator<Word>() { @Override public Word createFromParcel(Parcel p) { return new Word(p.readString()); } @Override public Word[] newArray(int n) { return new Word[n]; } };
    }
    static String name(Context c) { for (ActivityManager.RunningAppProcessInfo i : ((ActivityManager) c.getSystemService(ACTIVITY_SERVICE)).getRunningAppProcesses()) if (i.pid == android.os.Process.myPid()) return i.processName; return null; }

    private final ArrayList<Integer> order = new ArrayList<>(); private ParcelFileDescriptor kept;
    @Override public void onCreate() { made++; }
    @Override public IBinder onBind(Intent i) {
        String on = Thread.currentThread() == getMainLooper().getThread() ? "main" : "?";
        return new Binder() {
            @Override protected boolean onTransact(int code, Parcel in, Parcel out, int flags) throws RemoteException {
                switch (code) {
                    case 1:
                        out.writeInt(android.os.Process.myPid()); out.writeInt(count()); out.writeInt(made); out.writeInt(System.identityHashCode(Pages.class)); out.writeString(name(Pages.this) + " " + on + " " + (getMainLooper() == Looper.getMainLooper()) + " " + (getApplication() == getApplicationContext()));
                        out.writeString(((Word) i.getParcelableExtra("word")).w); return true;
                    case 2: throw new IllegalStateException("not now");
                    case 3: order.add(in.readInt()); return true;
                    case 4: out.writeList(order); return true;
                    case 5: { IBinder b = in.readStrongBinder(); Parcel p = Parcel.obtain(), q = Parcel.obtain(); p.writeInt(in.readInt() * 2); b.transact(1, p, q, 0); out.writeInt(q.readInt()); return true; }
                    case 6: kept = in.readFileDescriptor(); try { new java.io.FileOutputStream(kept.getFileDescriptor()).write(in.readString().getBytes()); } catch (java.io.IOException e) { throw new IllegalStateException(e); } return true;
                    case 7: android.os.Process.killProcess(android.os.Process.myPid()); return true;
                    case 8: new Thread(() -> { throw new IllegalStateException("falls"); }).start(); SystemClock.sleep(5000); return true;
                    case 9: System.exit(3); return true;
                    case 10: out.writeInt(keys(true)); return true;
                    case 11: out.writeLong(room()); return true;
                    case 12: out.writeInt(variable(in.readInt())); return true;
                    // what a browser does with the threads that Android has for work on the side
                    case 14: { ThreadPoolExecutor e = (ThreadPoolExecutor) AsyncTask.THREAD_POOL_EXECUTOR; out.writeInt(e.isShutdown() ? 1 : 0); try { out.writeInt(e.submit(android.os.Process::myPid).get()); } catch (Exception x) { throw new IllegalStateException(x); } e.shutdown(); return true; }
                    case 15: out.writeInt(again); return true;
                    case 13: { Surface s = Surface.CREATOR.createFromParcel(in); out.writeInt(!s.isValid() ? 0 : paint(s, in.readInt()) ? 1 : 2); s.release(); return true; }
                }
                return false;
            }
        };
    }

    private static class Link implements ServiceConnection {
        final LinkedBlockingQueue<String> log = new LinkedBlockingQueue<>(); final Class<?> c; volatile IBinder b;
        Link(Context x, Class<?> c, String word) { this.c = c; Suite.eq(x.bindService(new Intent(x, c).putExtra("word", new Word(word)), this, BIND_AUTO_CREATE), true); }
        Link(Context x, String inst, String word) { this(x, inst, word, null); }
        Link(Context x, String inst, String word, String action) { c = Many.class; Suite.eq(x.bindIsolatedService(new Intent(x, c).setAction(action).putExtra("word", new Word(word)), BIND_AUTO_CREATE, inst, x.getMainExecutor(), this), true); }
        @Override public void onServiceConnected(ComponentName n, IBinder x) { Suite.eq(n.getClassName(), c.getName()); b = x; log.add("+" + (Looper.myLooper() == Looper.getMainLooper())); }
        @Override public void onServiceDisconnected(ComponentName n) { log.add("-"); }
        void hears(String... w) throws Exception { for (String x : w) Suite.eq(log.poll(10, TimeUnit.SECONDS), x); }
        Parcel ask(int code, Object... a) throws RemoteException {
            Parcel p = Parcel.obtain(), q = Parcel.obtain();
            for (Object o : a) if (o instanceof Integer) p.writeInt((int) o); else if (o instanceof IBinder) p.writeStrongBinder((IBinder) o); else if (o instanceof ParcelFileDescriptor) p.writeFileDescriptor(((ParcelFileDescriptor) o).getFileDescriptor()); else if (o instanceof Surface) ((Surface) o).writeToParcel(p, 0); else p.writeString((String) o);
            Suite.eq(b.transact(code, p, q, code == 3 ? IBinder.FLAG_ONEWAY : 0), true); return q;
        }
        /** Everything about its process; the answer is its number. */
        int facts(Context x, String proc, String word) throws RemoteException {
            Parcel p = ask(1); int pid = p.readInt();
            Suite.eq(p.readInt(), pid * 100 + 1); Suite.eq(p.readInt(), 1); Suite.eq(p.readInt() == System.identityHashCode(Pages.class), false); Suite.eq(p.readString(), x.getPackageName() + proc + " main true true"); Suite.eq(p.readString(), word);
            return pid;
        }
    }

    static void all(Suite s) {
        s.test("services with a process of their own", () -> {
            Locale was = Locale.getDefault(); Looper main = Looper.getMainLooper(); Thread.UncaughtExceptionHandler falls = Thread.getDefaultUncaughtExceptionHandler(); int me = android.os.Process.myPid();
            Locale.setDefault(new Locale("nl", "BE"));
            try {
                Suite.eq(count(), me * 100 + 1);
                Link a = new Link(s, One.class, "one"), b = new Link(s, Two.class, "two"); a.hears("+true"); b.hears("+true");
                int pa = a.facts(s, ":page1", "one"), pb = b.facts(s, ":page2", "two"); Suite.eq(pa != pb && pa != me && pb != me, true);
                // the code of an app that has such services looks where it is: its others have their own processes, too
                Link c = new Link(s, Alone.class, ""); c.hears("+true"); Parcel q = c.ask(1); int pc = q.readInt(); Suite.eq(pc != me && pc != pa && pc != pb, true); Suite.eq(q.readString(), s.getPackageName() + ":alone"); s.unbindService(c);
                // here nothing has changed by that
                Suite.eq(count(), me * 100 + 2); Suite.eq(made, 0); Suite.eq(android.os.Process.myPid(), me); Suite.eq(name(s), s.getPackageName()); Suite.eq(Looper.getMainLooper() == main, true); Suite.eq(Thread.getDefaultUncaughtExceptionHandler() == falls, true); Suite.eq(Locale.getDefault(), new Locale("nl", "BE"));
                Suite.eq(a.ask(10).readInt(), 90); Suite.eq(b.ask(10).readInt(), 90); Suite.eq(keys(false), 90);
                // variables: each process begins with those of the app, and what one sets the others do not see
                Suite.eq(variable(1), 0); Suite.eq(a.ask(12, 2).readInt(), 0); Suite.eq(b.ask(12, 3).readInt(), 0); Suite.eq(a.ask(12, 4).readInt(), 2); Suite.eq(variable(0), 1); Suite.eq(b.ask(12, 0).readInt(), 3); Suite.eq(a.ask(12, 0).readInt(), 4); Suite.eq(System.getenv("PAGES"), null);
                Parcel p = a.ask(2); try { p.readException(); Suite.eq(1, 2); } catch (IllegalStateException e) { Suite.eq(e.getMessage(), "not now"); }
                ArrayList<Integer> all = new ArrayList<>(); for (int i = 0; i < 200; i++) { all.add(i); a.ask(3, i); } long until = SystemClock.uptimeMillis() + 5000; ArrayList<Integer> got; do { got = a.ask(4).readArrayList(null); } while (got.size() < 200 && SystemClock.uptimeMillis() < until); Suite.eq(got, all);
                // a thread that waits answers itself what it is asked meanwhile: it may have a lock that this takes
                Thread self = Thread.currentThread(); Object lock = new Object();
                Binder back = new Binder() { @Override protected boolean onTransact(int code, Parcel in, Parcel out, int flags) { synchronized (lock) { out.writeInt(in.readInt() + (Thread.currentThread() == self ? 1 : 1000)); return true; } } };
                synchronized (lock) { Suite.eq(a.ask(5, back, 20).readInt(), 41); }
                // a file that goes over, and that ends with the process
                ParcelFileDescriptor[] io = ParcelFileDescriptor.createPipe(); a.ask(6, io[1], "hail"); io[1].close(); java.io.InputStream in = new ParcelFileDescriptor.AutoCloseInputStream(io[0]); byte[] h = new byte[9]; Suite.eq(in.read(h), 4); Suite.eq(new String(h, 0, 4), "hail");
                // threads for work on the side: each process has its own, and one that ends them ends nobody else's
                for (Link l : new Link[] { a, b }) { q = l.ask(14); Suite.eq(q.readInt(), 0); Suite.eq(q.readInt(), l == a ? pa : pb); } Suite.eq(((ThreadPoolExecutor) AsyncTask.THREAD_POOL_EXECUTOR).isShutdown(), false);
                // a window of the app into which the other process draws; one that was given back is none over there, either
                ImageReader r = ImageReader.newInstance(8, 8, PixelFormat.RGBA_8888, 2); Surface w = r.getSurface(); Suite.eq(b.ask(13, w, 0xff336699).readInt(), 1);
                try (Image i = r.acquireNextImage()) { Suite.eq(i.getPlanes()[0].getBuffer().order(ByteOrder.LITTLE_ENDIAN).getInt(0), 0xff336699); } Suite.eq(w.isValid(), true); r.close(); w.release(); Suite.eq(b.ask(13, w, 0).readInt(), 0);
                CountDownLatch dead = new CountDownLatch(1); IBinder old = a.b; old.linkToDeath(dead::countDown, 0);
                long room = a.ask(11).readLong(); Suite.eq(there(room), true);
                try { a.ask(7); Suite.eq(1, 2); } catch (DeadObjectException e) { }
                Suite.eq(dead.await(5, TimeUnit.SECONDS), true); for (int i = 0; i < 500 && there(room); i++) SystemClock.sleep(10); Suite.eq(there(room), false); Suite.eq(in.read(h), -1); Suite.eq(old.isBinderAlive(), false); in.close();
                // whoever sends it a signal once more hears that it is not there, and gets none for that
                Suite.eq(kill(pa, 15), -1); Suite.eq(kill(pb, 0), 0); Suite.eq(kill(me, 0), 0); Suite.eq(kill(android.os.Process.myTid(), 0), 0);
                // it is still wanted, so it begins again, and the other one has not heard anything
                a.hears("-", "+true"); Suite.eq(a.facts(s, ":page1", "one") != pa, true); Suite.eq(b.log.isEmpty(), true);
                try { b.ask(8); Suite.eq(1, 2); } catch (DeadObjectException e) { } b.hears("-", "+true"); Suite.eq(b.ask(1).readInt() != pb, true);
                Thread hook = new Thread(() -> made = 100); Runtime.getRuntime().addShutdownHook(hook); try { b.ask(9); Suite.eq(1, 2); } catch (DeadObjectException e) { } b.hears("-", "+true"); Suite.eq(Runtime.getRuntime().removeShutdownHook(hook), true); Suite.eq(made, 0);
                s.unbindService(a); s.unbindService(b);
            } finally { Locale.setDefault(was); }
        });
        s.test("instances of one service, each in a process of its own", () -> {
            String proc = ":many:" + Many.class.getName() + ":"; int me = android.os.Process.myPid();
            Link a = new Link(s, "0", "one"), b = new Link(s, "1", "two"); a.hears("+true"); b.hears("+true");
            int pa = a.facts(s, proc + "0", "one"), pb = b.facts(s, proc + "1", "two"); Suite.eq(pa != pb && pa != me && pb != me, true);
            // the same name is the same one
            Link c = new Link(s, "0", "one"); c.hears("+true"); Suite.eq(c.ask(1).readInt(), pa);
            // whoever lets go and comes back at once is told to it, while another one keeps it there
            Link d = new Link(s, "1", "two", "other"); d.hears("+true"); s.unbindService(b); b = new Link(s, "1", "two"); b.hears("+true"); for (int i = 0; i < 300 && d.ask(15).readInt() == 0; i++) SystemClock.sleep(10); Suite.eq(d.ask(15).readInt(), 1); s.unbindService(d);
            // it is there as long as somebody wants it, and its process ends with it; the others do not hear of that
            s.unbindService(a); SystemClock.sleep(300); Suite.eq(c.ask(1).readInt(), pa); s.unbindService(c);
            for (int i = 0; i < 500 && kill(pa, 0) == 0; i++) SystemClock.sleep(10); Suite.eq(kill(pa, 0), -1); Suite.eq(b.ask(1).readInt(), pb); Suite.eq(b.log.isEmpty(), true);
            // one that falls begins again under its name
            try { b.ask(7); Suite.eq(1, 2); } catch (DeadObjectException e) { } b.hears("-", "+true"); Suite.eq(b.facts(s, proc + "1", "two") != pb, true); s.unbindService(b);
            for (String[] x : new String[][] { { One.class.getName(), "0" }, { Many.class.getName(), "no/name" } }) try { s.bindIsolatedService(new Intent().setClassName(s, x[0]), BIND_AUTO_CREATE, x[1], s.getMainExecutor(), b); Suite.eq(1, 2); } catch (IllegalArgumentException e) { }
        });
    }
}
