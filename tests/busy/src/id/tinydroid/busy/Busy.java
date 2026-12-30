package id.tinydroid.busy;
import android.app.Activity;
import android.content.Context;
import android.database.Cursor;
import android.database.sqlite.*;
import android.graphics.*;
import android.os.*;
import android.util.Log;
import android.view.*;
import java.io.ByteArrayOutputStream;
import java.util.*;
import java.util.concurrent.locks.ReentrantLock;
import java.util.regex.*;
import java.util.zip.*;
/**
 * The main thread has some work for each beat of the screen, ten other threads always have work, and one with little priority now and then has a lock that main wants.
 * How long does main wait, and how far do the others get? Extras: "work" ms of work for each beat, "photo" 1: one of the ten decodes a big picture, "quiet" 1: without
 * the ten, "seconds" how long. tests/perf/busy.sh prints what is said here.
 */
public class Busy extends Activity implements Choreographer.FrameCallback {
    static final int N = 10, ALL = -1, NONE = -2;
    static final String[] NAMES = { "count", "objects", "arraycopy", "string", "regex", "inflater", "garbage", "sqlite", "photo", "random" };
    static volatile int turn = NONE; static volatile boolean over; static volatile int sink;
    /** Work done, what a piece of it takes a thread that is alone, and when it got on last and how long it did not at most */
    static final long[] done = new long[N], pieces = new long[N], alone = new long[N], last = new long[N], still = new long[N];
    /** The one that makes garbage counts the rest of its time apart. */
    static long filler;
    final Object lock = new Object(); final ReentrantLock other = new ReentrantLock();
    static final int MOST = 1 << 14;
    final long[] late = new long[MOST], sync = new long[MOST], park = new long[MOST], work = new long[MOST], gap = new long[MOST]; int n, gaps;
    int ms = 4, secs = 12; boolean photo, quiet; long every, expect, drawn, began, unit; boolean on; View box; byte[] jpeg; volatile int held;
    int extra(String k, int d) { String s = getIntent().getStringExtra(k); return s == null ? d : Integer.parseInt(s); }
    @Override protected void onCreate(Bundle b) {
        super.onCreate(b); ms = extra("work", 4); secs = extra("seconds", 12); photo = extra("photo", 0) != 0; quiet = extra("quiet", 0) != 0;
        box = new View(this) { final Paint p = new Paint(); int k;
            @Override protected void onDraw(Canvas c) { long t = System.nanoTime(); if (on && drawn != 0 && gaps < MOST) gap[gaps++] = t - drawn; drawn = t; p.setColor(0xff000000 | k * 0x030507); c.drawRect(k++ % 200, 20, k % 200 + 40, 60, p); } };
        setContentView(box, new ViewGroup.LayoutParams(300, 100));
        every = (long) (1e9 / getWindowManager().getDefaultDisplay().getRefreshRate());
        new Thread(this::direct, "director").start();
    }
    /** Pure Java, always the same */
    static int spin(int n) { int x = 1; for (int i = 0; i < n; i++) x = x * 31 + (x >>> 7) ^ i; return x; }
    static void nap(long ms) { try { Thread.sleep(ms); } catch (InterruptedException e) { } }
    /** First all of them until their code is translated, then each one alone, then what is measured. */
    void direct() {
        if (photo) { Bitmap b = Bitmap.createBitmap(2000, 1500, Bitmap.Config.RGB_565); Canvas c = new Canvas(b); Paint p = new Paint(1); Random r = new Random(1); for (int i = 0; i < 400; i++) { p.setColor(0xff000000 | r.nextInt()); c.drawCircle(r.nextInt(2000), r.nextInt(1500), 40 + r.nextInt(200), p); } ByteArrayOutputStream o = new ByteArrayOutputStream(); b.compress(Bitmap.CompressFormat.JPEG, 90, o); jpeg = o.toByteArray(); b.recycle(); }
        unit = 1; for (int i = 0; i < 5; i++) { long t = System.nanoTime(); sink += spin(2000000); unit = Math.max(1, 2000000L * 1000000 / (System.nanoTime() - t)); } // rounds in a ms
        if (!quiet) {
            for (int i = 0; i < N; i++) { final int k = i; Thread t = new Thread(() -> toil(k), NAMES[i]); t.setPriority(5); t.start(); }
            turn = ALL; nap(3000);
            for (int i = 0; i < N; i++) { turn = NONE; nap(60); done[i] = pieces[i] = 0; turn = i; nap(200); turn = NONE; nap(60); alone[i] = done[i] / Math.max(1, pieces[i]); }
        }
        new Thread(this::holder, "holder").start();
        for (int i = 0; i < N; i++) { pieces[i] = still[i] = 0; } filler = 0; turn = ALL; nap(500);
        runOnUiThread(() -> { on = true; drawn = expect = 0; box.invalidate(); Choreographer.getInstance().postFrameCallback(this); });
        for (int i = 0; i < N; i++) { pieces[i] = still[i] = 0; last[i] = System.nanoTime(); } filler = 0; held = 0; began = System.nanoTime(); nap(secs * 1000L);
        long t = System.nanoTime(); on = false; over = true; long[] p = pieces.clone(), s = still.clone(); for (int i = 0; i < N; i++) s[i] = Math.max(s[i], t - last[i]); long f = filler; held--;
        nap(100); tell((t - began) / 1e9, p, s, f);
    }
    @Override public void doFrame(long at) {
        long t = System.nanoTime(); if (!on) return;
        // the time that is given here moves with a main thread that is late: what counts is the beat after the one that was asked at
        if (expect != 0 && n < MOST) late[n] = Math.max(0, t - expect);
        Choreographer.getInstance().postFrameCallback(this); box.invalidate();
        long q = System.nanoTime(), e = expect; expect = at + ((q - at) / every + 1) * every;
        long a = System.nanoTime(); synchronized (lock) { sink++; } long b = System.nanoTime(); other.lock(); sink++; other.unlock(); long c = System.nanoTime();
        sink += spin((int) (unit * ms)); long d = System.nanoTime();
        if (e != 0 && n < MOST) { sync[n] = b - a; park[n] = c - b; work[n] = d - c; n++; }
    }
    /** Nice 10. Now and then it has one of the locks for a ms of work. */
    void holder() {
        android.os.Process.setThreadPriority(10); Random r = new Random(2);
        while (!over) { nap(4 + r.nextInt(12)); if ((held++ & 1) == 0) synchronized (lock) { sink += spin((int) unit); } else { other.lock(); try { sink += spin((int) unit); } finally { other.unlock(); } } }
    }
    void toil(int k) {
        android.os.Process.setThreadPriority(0);
        Random r = new Random(k); byte[] src = new byte[1 << 18], dst = new byte[1 << 18]; for (int i = 0; i < src.length; i++) src[i] = (byte) (i * i >> 7 ^ r.nextInt(8));
        byte[] packed = new byte[1 << 18]; Deflater d = new Deflater(6); d.setInput(src); d.finish(); int len = d.deflate(packed); d.end();
        Pattern pat = Pattern.compile("(\\w+)@(\\w+)\\.(com|org)"); StringBuilder sb = new StringBuilder(); for (int i = 0; i < 60; i++) sb.append("word ").append(i * 7919).append(i % 9 == 0 ? " a" + i + "@mail.example, " : " and again "); String text = sb.toString();
        SQLiteDatabase db = null; if (k == 7) { db = SQLiteDatabase.create(null); db.execSQL("create table t (i integer primary key, a int, s text)"); db.beginTransaction(); for (int i = 0; i < 2000; i++) db.execSQL("insert into t values (?, ?, ?)", new Object[] { i, i * 7919 % 2003, "row " + i }); db.setTransactionSuccessful(); db.endTransaction(); }
        Object[] keep = new Object[64]; long made = 0, first = 0; HashMap<Integer, Integer> map = new HashMap<>();
        while (!over) {
            if (turn != ALL && turn != k) { nap(2); first = 0; continue; }
            long t = System.nanoTime(); boolean fill = false;
            switch (k) {
                case 0: sink += spin(20000); break;
                case 1: map.clear(); for (int i = 0; i < 300; i++) map.put(i * 31, i); int x = 0; for (int v : map.values()) x += v; sink += x; break;
                case 2: for (int i = 0; i < 40; i++) System.arraycopy(src, i, dst, 0, 1 << 16); for (int i = 0; i < 1000; i++) System.arraycopy(src, i, dst, i, 40); break;
                case 3: for (int i = 0; i < 100; i++) { String s = text.substring(i, i + 50) + i; sink += s.indexOf("9") + s.replace('a', 'b').toUpperCase(Locale.ROOT).hashCode(); } break;
                case 4: Matcher m = pat.matcher(text); while (m.find()) sink += m.group(2).length(); break;
                case 5: Inflater z = new Inflater(); z.setInput(packed, 0, len); try { while (!z.finished()) sink += z.inflate(dst, 0, 1 << 15); } catch (DataFormatException e) { throw new RuntimeException(e); } z.end(); break;
                // 40 MB in a second if it gets there, and it is busy all the same
                case 6: if (first == 0) { first = t; made = 0; } if (turn == ALL && made > (t - first) / 25) { sink += spin(20000); fill = true; } else { for (int i = 0; i < 32; i++) { byte[] o = new byte[2000]; if (i % 8 == 0) keep[r.nextInt(64)] = o; } made += 32 * 2016; } break;
                case 7: Cursor c = db.rawQuery("select s, a from t where a > ? order by s limit 40", new String[] { "" + r.nextInt(1900) }); while (c.moveToNext()) sink += c.getString(0).length(); c.close(); db.execSQL("update t set a = a + 1 where i = " + r.nextInt(2000)); break;
                case 8: if (photo) { BitmapFactory.Options o = new BitmapFactory.Options(); o.inSampleSize = 2; Bitmap b = BitmapFactory.decodeByteArray(jpeg, 0, jpeg.length, o); sink += b.getWidth(); b.recycle(); } else { CRC32 h = new CRC32(); for (int i = 0; i < 8; i++) h.update(src, i << 13, 1 << 13); sink += (int) h.getValue(); } break;
                case 9: int[] a = new int[2000]; for (int i = 0; i < a.length; i++) a[i] = i * 7919 % 2003; Arrays.sort(a); sink += a[7]; break;
            }
            long e = System.nanoTime(); still[k] = Math.max(still[k], e - last[k]); last[k] = e; done[k] += e - t; if (fill) filler++; else pieces[k]++;
        }
        if (db != null) db.close();
    }
    static String row(String what, long[] v, int n) { long[] a = Arrays.copyOf(v, n); Arrays.sort(a); return n == 0 ? what + ": -" : String.format(Locale.ROOT, "%-28s p50 %6.2f  p95 %6.2f  p99 %6.2f  worst %6.2f ms  (%d)", what, a[n / 2] / 1e6, a[(int) (n * .95)] / 1e6, a[(int) (n * .99)] / 1e6, a[n - 1] / 1e6, n); }
    void tell(double s, long[] p, long[] st, long f) {
        int n = this.n, g = gaps; Log.i("busy", row("doFrame late", late, n)); Log.i("busy", row("wait for synchronized", sync, n)); Log.i("busy", row("wait for ReentrantLock", park, n));
        Log.i("busy", row("work of " + ms + " ms done in", work, n)); Log.i("busy", row("time between pictures", gap, g));
        StringBuilder b = new StringBuilder(); double all = 0; long worst = 0; for (int i = 0; i < N && !quiet; i++) { double x = (p[i] * alone[i] + (i == 6 ? f * alone[0] : 0)) / 1e9 / s * 100; all += x; worst = Math.max(worst, st[i]); b.append(String.format(Locale.ROOT, ", %s %.1f (%d ms)", NAMES[i], x, st[i] / 1000000)); }
        Log.i("busy", String.format(Locale.ROOT, "pictures a second %.1f; useful work: main %.1f%%, holder %.1f%%, the others %.1f%%, together %.1f%%; longest silence %d ms; garbage %.0f MB a second; lock held %d times", g / s, n * ms / 10. / s, held / 10. / s, all, (n * ms + held) / 10. / s + all, worst / 1000000, p[6] * 32 * 2016 / 1e6 / s, held));
        if (!quiet) Log.i("busy", "each thread, % of a processor of use (longest silence): " + b.substring(2) + (photo ? String.format(Locale.ROOT, "; one photo %.0f ms", alone[8] / 1e6) : ""));
        Log.i("busy", "done"); Log.i("Test", "done, busy");
    }
}
