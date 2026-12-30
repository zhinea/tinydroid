package id.tinydroid.slow;
import android.app.Activity;
import android.database.sqlite.SQLiteDatabase;
import android.os.Bundle;
import android.util.Log;
import android.view.*;
import java.io.*;
import java.nio.file.*;
import java.util.*;
/** Other threads open one new file after the other while the main thread has a little work for each beat of the screen: how long does it wait for its turn? tests/perf/slow.sh prints what is said here. */
public class Slow extends Activity implements Choreographer.FrameCallback {
    static final String[] NAMES = { "plain", "java", "nio", "sqlite", "native", "busy" };
    static native int openNative(String p);
    final long[] late = new long[1 << 13]; int n; long every, expect; volatile boolean on; volatile long opened; volatile int bad, sink;
    @Override protected void onCreate(Bundle b) {
        super.onCreate(b); System.loadLibrary("slow"); setContentView(new View(this));
        every = (long) (1e9 / getWindowManager().getDefaultDisplay().getRefreshRate());
        new Thread(this::direct, "director").start();
    }
    static void nap(long ms) { try { Thread.sleep(ms); } catch (InterruptedException e) { } }
    void open(int how, File f) throws IOException {
        switch (how) {
            case 1: try (FileOutputStream o = new FileOutputStream(f)) { o.write(1); } try (FileInputStream i = new FileInputStream(f)) { if (i.read() != 1) bad++; } break;
            case 2: Files.write(f.toPath(), new byte[1], StandardOpenOption.CREATE_NEW, StandardOpenOption.WRITE); if (Files.readAllBytes(f.toPath()).length != 1) bad++; break;
            case 3: try (SQLiteDatabase d = SQLiteDatabase.openOrCreateDatabase(f, null)) { if (!d.isOpen()) bad++; } break;
            case 4: if (openNative(f.getPath()) != 1) bad++; break;
        }
        opened++; if (how == 3) SQLiteDatabase.deleteDatabase(f); else f.delete();
    }
    void direct() {
        long ms = Long.parseLong(getIntent().getStringExtra("ms")); File d = getFilesDir();
        // twice slow, and it is known
        for (int i = 0; i < 6; i++) try { for (int k = 1; k < 5; k++) open(k, new File(d, "start")); } catch (IOException e) { bad++; }
        for (int s = 0; s < NAMES.length; s++) {
            int k = s; opened = 0; n = 0; on = true; List<Thread> l = new ArrayList<>();
            for (int t = 0; t < (s == 0 ? 0 : s == 5 ? 12 : 1); t++) { int me = t; Thread x = new Thread(() -> { try { for (int i = 0; on; i++) open(k == 5 ? 1 + me % 4 : k, new File(d, k + "-" + me + "-" + i)); } catch (IOException e) { Log.e("slow", "open", e); bad++; } }); x.start(); l.add(x); }
            nap(300); runOnUiThread(() -> { expect = 0; Choreographer.getInstance().postFrameCallback(this); });
            nap(ms); on = false; for (Thread x : l) try { x.join(); } catch (InterruptedException e) { } nap(50);
            long[] a = Arrays.copyOf(late, n); Arrays.sort(a);
            Log.i("slow", String.format(Locale.ROOT, "%-7s main waits: p50 %6.2f  p95 %6.2f  p99 %6.2f  worst %6.2f ms (%d ticks); %d files, %d wrong", NAMES[s], a[n / 2] / 1e6, a[(int) (n * .95)] / 1e6, a[(int) (n * .99)] / 1e6, a[n - 1] / 1e6, n, opened, bad));
        }
        Log.i("slow", "done"); Log.i("Suite", "done");
    }
    @Override public void doFrame(long at) {
        long t = System.nanoTime(); if (!on) return;
        if (expect != 0 && n < late.length) late[n++] = Math.max(0, t - expect);
        Choreographer.getInstance().postFrameCallback(this); int x = 0; for (int i = 0; i < 20000; i++) x = x * 31 + i; sink = x;
        long q = System.nanoTime(); expect = at + ((q - at) / every + 1) * every;
    }
}
