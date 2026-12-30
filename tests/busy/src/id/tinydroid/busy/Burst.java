package id.tinydroid.busy;
import android.app.Activity;
import android.os.*;
import android.util.Log;
import android.view.*;
import android.widget.*;
import java.io.*;
import java.net.*;
import java.nio.*;
import java.util.*;
/**
 * A feed that scrolls while the network works, as on a slow laptop: the main thread moves a list and has more to do for each picture (12 ms together),
 * a native thread waits in epoll and deciphers packets (0.3 to 1 ms each, 450 a second), two others get half a ms of work for each packet and sleep on a futex
 * until then, and two threads of Java have 0.6 ms of work every 6 ms. Nobody computes for long, all of them together need what one processor has. Extras: "work"
 * ms of the main thread besides the list, "packets" how many a second, "seconds" how long, "port": the port of a server outside the app,
 * "await" 1: each picture needs something that the two native threads make, behind all that they have to do already. tests/perf/busy.sh prints what is said here.
 */
public class Burst extends Activity implements Choreographer.FrameCallback {
    static native int measure(); static native void start(int port); static native void done(); static native void await(); static native void results(long[] to);
    static final int PACKET = 4096, BURST = 5;
    static volatile int sink; static volatile boolean over; static int heard; static final StringBuilder text = new StringBuilder();
    /** From the thread of the network, every few packets */
    static void listen(int n) { heard++; text.setLength(0); for (int i = 0; i < 20; i++) text.append(n * i).append(','); sink += text.toString().hashCode(); }
    int extra(String k, int d) { String s = getIntent().getStringExtra(k); return s == null ? d : Integer.parseInt(s); }
    ListView list; boolean wait; long unit, every, last, work; int ms, secs, rate, n; boolean on; final long[] gap = new long[1 << 14]; final long[] java = new long[2];
    @Override protected void onCreate(Bundle b) {
        super.onCreate(b); System.loadLibrary("burst"); ms = extra("work", 11); secs = extra("seconds", 12); rate = extra("packets", 450); wait = extra("wait", 0) != 0;
        list = new ListView(this); setContentView(list);
        list.setAdapter(new BaseAdapter() {
            @Override public int getCount() { return 1000000; }
            @Override public Object getItem(int i) { return i; }
            @Override public long getItemId(int i) { return i; }
            @Override public View getView(int i, View v, ViewGroup p) { TextView t = v != null ? (TextView) v : new TextView(Burst.this); t.setPadding(16, 12, 16, 12); t.setText("Post " + i + ", written " + i % 60 + " minutes ago\nwith a second line " + i * 7919); return t; }
        });
        every = (long) (1e9 / getWindowManager().getDefaultDisplay().getRefreshRate());
        new Thread(this::direct, "director").start();
    }
    static void nap(long ms) { try { Thread.sleep(ms); } catch (InterruptedException e) { } }
    void direct() {
        try {
            nap(500); long best = Long.MAX_VALUE; for (int i = 0; i < 60; i++) { long t = System.nanoTime(); sink += Busy.spin(200000); best = Math.min(best, System.nanoTime() - t); } unit = 200000L * 1000000 / best;
            measure(); int k = measure(), port = extra("port", 0); Log.i("busy", "one ms: Java " + unit + " rounds, AES " + k * PACKET / 1024 + " KiB");
            if (port == 0) { ServerSocket s = new ServerSocket(0, 5, InetAddress.getByName("127.0.0.1")); port = s.getLocalPort(); new Thread(() -> serve(s), "server").start(); }
            start(port); for (int i = 0; i < 2; i++) { final int j = i; new Thread(() -> toil(j), "java" + i).start(); }
            runOnUiThread(() -> Choreographer.getInstance().postFrameCallback(this)); nap(3000);
            long[] a = new long[5], z = new long[5]; results(a); long ja = java[0] + java[1], began = System.nanoTime(); Log.i("busy", "start"); on = true;
            nap(secs * 1000L); on = false; results(z); double s = (System.nanoTime() - began) / 1e9; long jz = java[0] + java[1]; int g = n; Log.i("busy", "enough");
            over = true; done(); nap(100);
            // the beat waits for a picture that is late, so it comes just as much later: 2 ms are more than any clock is wrong
            int late = 0; for (int i = 0; i < g; i++) if (gap[i] > every + 2000000) late++;
            Log.i("busy", Busy.row("time between pictures", gap, g));
            Log.i("busy", String.format(Locale.ROOT, "late %d of %d pictures (%.1f%%), %.1f a second, longest %.1f ms, main thread %.1f ms; packets %.0f a second, longest wait %.1f ms; pool %.0f a second, mean %.2f ms, longest %.1f; Java %.0f a second",
                late, g, late * 100. / Math.max(1, g), g / s, Arrays.stream(gap, 0, g).max().orElse(0) / 1e6, work / 1e6 / Math.max(1, g), (z[0] - a[0]) / s, z[2] / 1e6, (z[1] - a[1]) / s, z[3] / 1e6, z[4] / 1e6, (jz - ja) / s));
        } catch (Exception e) { Log.e("busy", "failed", e); }
        Log.i("busy", "done"); Log.i("Test", "done, busy");
    }
    @Override public void doFrame(long at) {
        long t = System.nanoTime(); if (over) return;
        if (on && last != 0 && n < gap.length) gap[n++] = t - last; last = t;
        Choreographer.getInstance().postFrameCallback(this);
        if (wait) await(); list.scrollListBy(24); sink += Busy.spin((int) (unit * ms)); if (on) work += System.nanoTime() - t;
    }
    void toil(int k) { while (!over) { sink += Busy.spin((int) (unit * 6 / 10)); java[k]++; nap(5); } }
    /** Bursts of a few packets, each with the time when it left. What is late is sent all the same. */
    void serve(ServerSocket l) {
        try (Socket s = l.accept(); OutputStream o = s.getOutputStream()) {
            ByteBuffer b = ByteBuffer.allocate(PACKET * BURST).order(ByteOrder.LITTLE_ENDIAN); long next = System.nanoTime(), step = 1000000000L * BURST / rate;
            while (!over) { long now = System.nanoTime(); if (now < next) { nap(Math.max(1, (next - now) / 1000000)); continue; } next += step; for (int i = 0; i < BURST; i++) b.putLong(i * PACKET, now); o.write(b.array()); }
        } catch (IOException e) { }
    }
}
