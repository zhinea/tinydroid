package id.tinydroid.suite;

import android.app.*;
import android.content.*;
import android.content.pm.*;
import android.database.Cursor;
import android.database.MatrixCursor;
import android.graphics.*;
import android.hardware.biometrics.BiometricPrompt;
import android.hardware.display.*;
import android.media.Image;
import android.media.ImageReader;
import android.net.Uri;
import android.os.*;
import android.util.Log;
import android.view.*;
import android.widget.*;
import java.nio.ByteBuffer;
import java.util.*;
import java.util.concurrent.*;

/** Questions to the system whose answers only show in what an app does with them. */
class Answers {
    static void eq(Object a, Object b) { Suite.eq(a, b); }

    /** Takes what somebody types into the search box of another activity (res/xml/finder.xml) */
    public static class Finder extends Activity {
        static final BlockingQueue<Intent> got = new LinkedBlockingQueue<>();
        @Override protected void onCreate(Bundle b) { super.onCreate(b); got.add(getIntent()); finish(); }
    }
    /** What it suggests: words that begin like the text */
    public static class Hints extends ContentProvider {
        @Override public boolean onCreate() { return true; }
        @Override public Cursor query(Uri u, String[] p, String s, String[] a, String o) {
            MatrixCursor c = new MatrixCursor(new String[] { "_id", SearchManager.SUGGEST_COLUMN_TEXT_1, SearchManager.SUGGEST_COLUMN_QUERY }); int n = 0;
            for (String w : new String[] { "apple", "apricot", "pear" }) if (w.startsWith(u.getLastPathSegment())) c.addRow(new Object[] { n++, w, w });
            return c;
        }
        @Override public String getType(Uri u) { return SearchManager.SUGGEST_MIME_TYPE; }
        @Override public Uri insert(Uri u, ContentValues v) { return null; }
        @Override public int delete(Uri u, String s, String[] a) { return 0; }
        @Override public int update(Uri u, ContentValues v, String s, String[] a) { return 0; }
    }
    /** Stays until somebody else ends it. "then": what it opens before anybody has seen it */
    public static class Stays extends Activity { static volatile Stays me; @Override protected void onCreate(Bundle b) { super.onCreate(b); me = this; Intent i = getIntent().getParcelableExtra("then"); if (i != null) startActivityForResult(i, 5); } }
    /** Keeps something and has all of it forgotten: tests/away.sh */
    public static class Forgets extends Activity {
        @Override protected void onCreate(Bundle b) {
            super.onCreate(b);
            java.io.File f = new java.io.File(getFilesDir(), "note");
            // (the system ends whoever asks for this, so what there is to say comes first)
            try { Log.i("Forgets", "forgets: " + (f.createNewFile() ? "new" : "old")); if (!getSystemService(ActivityManager.class).clearApplicationUserData() || f.exists()) Log.i("Forgets", "forgets: not a thing"); } catch (java.io.IOException e) { Log.i("Forgets", "forgets: " + e); }
        }
    }

    /** Its job waits longer than somebody stays here. */
    public static class Waits extends Activity {
        @Override protected void onCreate(Bundle b) {
            super.onCreate(b);
            android.app.job.JobScheduler j = getSystemService(android.app.job.JobScheduler.class);
            boolean there = j.getPendingJob(31) != null;
            PersistableBundle e = new PersistableBundle(); e.putLong("at", System.currentTimeMillis());
            if (!there) j.schedule(new android.app.job.JobInfo.Builder(31, new ComponentName(this, Later.class)).setMinimumLatency(8000).setExtras(e).build());
            Log.i("Waits", "waits: " + (there ? "still" : "new"));
        }
    }
    public static class Later extends android.app.job.JobService {
        @Override public boolean onStartJob(android.app.job.JobParameters p) { Log.i("Waits", "waits: begins after " + (System.currentTimeMillis() - p.getExtras().getLong("at"))); return false; }
        @Override public boolean onStopJob(android.app.job.JobParameters p) { return false; }
    }

    static <T extends View> T find(View v, Class<T> c) { if (c.isInstance(v)) return c.cast(v); if (v instanceof ViewGroup) for (int i = 0; i < ((ViewGroup) v).getChildCount(); i++) { T x = find(((ViewGroup) v).getChildAt(i), c); if (x != null) return x; } return null; }
    /** Waits for a picture that has these colours in this line, at these places */
    static void colours(ImageReader r, int y, int[] at, int... want) throws Exception {
        String last = "no picture";
        for (int i = 0; i < 500; i++, Thread.sleep(10)) try (Image g = r.acquireLatestImage()) {
            if (g == null) continue;
            Image.Plane p = g.getPlanes()[0]; ByteBuffer b = p.getBuffer(); int[] c = new int[at.length];
            for (int k = 0; k < c.length; k++) { int o = y * p.getRowStride() + at[k] * 4; c[k] = Color.argb(b.get(o + 3) & 255, b.get(o) & 255, b.get(o + 1) & 255, b.get(o + 2) & 255); }
            if (Arrays.equals(c, want)) return;
            last = ""; for (int x : c) last += Integer.toHexString(x) + " ";
        }
        throw new AssertionError(last);
    }

    static void all(Suite s) {
        s.test("a search box and who answers it", () -> {
            SearchManager m = s.getSystemService(SearchManager.class); ComponentName to = new ComponentName(s, Finder.class); Finder.got.clear();
            // it says so itself, another one names it, and one that does neither has none
            eq(m.getSearchableInfo(to).getSearchActivity(), to); eq(m.getSearchableInfo(new ComponentName(s, Stays.class)), null);
            SearchableInfo i = m.getSearchableInfo(s.getComponentName()); eq(i.getSearchActivity(), to); eq(s.getString(i.getHintId()), "What to look for"); eq(i.getSuggestAuthority(), "id.tinydroid.suite.hints");
            // the box of Android: what one types brings suggestions, and Enter brings it to that activity
            Phonebook.until(s, () -> s.hasWindowFocus() && Touch.windows().size() == 1); s.runOnUiThread(s::onSearchRequested);
            SearchView[] v = { null }; Phonebook.until(s, () -> { for (View w : Touch.windows()) if (find(w, SearchView.class) != null) v[0] = find(w, SearchView.class); return v[0] != null && v[0].hasWindowFocus(); });
            s.runOnUiThread(() -> v[0].setQuery("ap", false)); Phonebook.until(s, () -> v[0].getSuggestionsAdapter() != null && v[0].getSuggestionsAdapter().getCount() == 2);
            s.runOnUiThread(() -> v[0].setQuery("apple", true)); Intent g = Finder.got.poll(10, TimeUnit.SECONDS); eq(g.getAction() + " " + g.getStringExtra(SearchManager.QUERY), Intent.ACTION_SEARCH + " apple");
            Phonebook.until(s, () -> s.hasWindowFocus() && Touch.windows().size() == 1);
        });
        s.test("a display that an app makes for itself", () -> {
            DisplayManager m = s.getSystemService(DisplayManager.class); int before = m.getDisplays().length; ImageReader r = ImageReader.newInstance(120, 80, PixelFormat.RGBA_8888, 3);
            VirtualDisplay d = m.createVirtualDisplay("pane", 120, 80, 160, r.getSurface(), 0); Display v = d.getDisplay(); int id = v.getDisplayId(); Point size = new Point(); v.getRealSize(size);
            eq(id != 0 && m.getDisplay(id) != null && m.getDisplays().length == before + 1, true); eq(v.getName() + " " + size.x + " " + size.y + " " + v.getState(), "pane 120 80 " + Display.STATE_ON);
            eq(v.getFlags() & (Display.FLAG_PRIVATE | Display.FLAG_PRESENTATION), Display.FLAG_PRIVATE);
            Presentation[] w = { null }; View[] k = { null }; PopupWindow[] p = { null };
            try {
                s.runOnUiThread(() -> {
                    Presentation q = w[0] = new Presentation(s, v); FrameLayout f = new FrameLayout(q.getContext()); f.setBackgroundColor(0xff336699);
                    k[0] = new View(q.getContext()); k[0].setBackgroundColor(0xffcc3300); f.addView(k[0], new FrameLayout.LayoutParams(40, -1));
                    // one that has a surface of its own, below the window
                    SurfaceView u = new SurfaceView(q.getContext()); f.addView(u, new FrameLayout.LayoutParams(30, 20, Gravity.TOP | Gravity.RIGHT));
                    u.getHolder().addCallback(new SurfaceHolder.Callback() { @Override public void surfaceCreated(SurfaceHolder h) { } @Override public void surfaceDestroyed(SurfaceHolder h) { } @Override public void surfaceChanged(SurfaceHolder h, int e, int x, int y) { Canvas c = h.lockCanvas(); c.drawColor(0xff8800ff); h.unlockCanvasAndPost(c); } });
                    q.setContentView(f); q.getWindow().setType(WindowManager.LayoutParams.TYPE_PRIVATE_PRESENTATION); q.show();
                });
                colours(r, 10, new int[] { 10, 60, 100 }, 0xffcc3300, 0xff336699, 0xff8800ff); eq(s.hasWindowFocus() && !w[0].getWindow().getDecorView().hasWindowFocus(), true);
                // what changes comes, too, and a window above the first one
                s.runOnUiThread(() -> { k[0].setBackgroundColor(0xff00aa00); View x = new View(k[0].getContext()); x.setBackgroundColor(0xffffcc00); p[0] = new PopupWindow(x, 30, 20); p[0].showAtLocation(k[0], Gravity.TOP | Gravity.LEFT, 50, 40); });
                colours(r, 50, new int[] { 10, 45, 60, 100 }, 0xff00aa00, 0xff336699, 0xffffcc00, 0xff336699);
                s.runOnUiThread(() -> p[0].dismiss()); colours(r, 50, new int[] { 10, 60 }, 0xff00aa00, 0xff336699);
                // it goes, and what was on it goes with it
                d.release(); Phonebook.until(s, () -> !w[0].isShowing()); eq(m.getDisplay(id) == null && m.getDisplays().length == before, true);
            } finally { d.release(); r.close(); }
            // nobody can have what is on the screen in this way
            Gallery.fails(SecurityException.class, "screen sharing", () -> m.createVirtualDisplay("all", 120, 80, 160, null, DisplayManager.VIRTUAL_DISPLAY_FLAG_AUTO_MIRROR));
        });
        s.test("no is an answer, too", () -> {
            BlockingQueue<Object> got = new LinkedBlockingQueue<>();
            new BiometricPrompt.Builder(s).setTitle("x").setNegativeButton("no", Runnable::run, (d, w) -> { }).build().authenticate(new CancellationSignal(), Runnable::run, new BiometricPrompt.AuthenticationCallback() { @Override public void onAuthenticationError(int code, CharSequence text) { got.add(code); } });
            eq(got.poll(5, TimeUnit.SECONDS), BiometricPrompt.BIOMETRIC_ERROR_HW_NOT_PRESENT);
            s.getSystemService(android.net.wifi.WifiManager.class).startLocalOnlyHotspot(new android.net.wifi.WifiManager.LocalOnlyHotspotCallback() { @Override public void onFailed(int why) { got.add("hotspot " + why); } }, new Handler(Looper.getMainLooper())); eq(got.poll(5, TimeUnit.SECONDS), "hotspot 2");
            s.getSystemService(KeyguardManager.class).requestDismissKeyguard(s, new KeyguardManager.KeyguardDismissCallback() { @Override public void onDismissError() { got.add("no lock"); } }); eq(got.poll(5, TimeUnit.SECONDS), "no lock");
            eq(s.getSystemService(android.media.midi.MidiManager.class).getDevices().length, 0); eq(s.getSystemService(BatteryManager.class).computeChargeTimeRemaining(), -1L);
            eq(s.getSystemService(android.telephony.CarrierConfigManager.class).getConfig() != null, true); eq(android.telephony.SmsManager.getDefault().getCarrierConfigValues().getInt(android.telephony.SmsManager.MMS_CONFIG_MAX_MESSAGE_SIZE), 307200);
        });
        s.test("what a package is asked", () -> {
            PackageManager p = s.getPackageManager(); String me = s.getPackageName(); byte[] c = p.getPackageInfo(me, PackageManager.GET_SIGNING_CERTIFICATES).signingInfo.getApkContentsSigners()[0].toByteArray(), h = java.security.MessageDigest.getInstance("SHA-256").digest(c);
            for (boolean uid : new boolean[] { false, true }) for (int raw = 0; raw < 2; raw++) for (int bad = 0; bad < 2; bad++) {
                byte[] x = raw == 1 ? c : h; if (bad == 1) { x = x.clone(); x[x.length - 1] ^= 1; } int t = raw == 1 ? PackageManager.CERT_INPUT_RAW_X509 : PackageManager.CERT_INPUT_SHA256;
                eq(uid ? p.hasSigningCertificate(android.os.Process.myUid(), x, t) : p.hasSigningCertificate(me, x, t), bad == 0);
            }
            eq(p.hasSigningCertificate("nobody.at.all", h, PackageManager.CERT_INPUT_SHA256), false); eq(p.getPackageInfo(new VersionedPackage(me, -1), 0).packageName, me);
            eq(Arrays.toString(p.getPackageGids(me)), "[3003]"); Gallery.fails(PackageManager.NameNotFoundException.class, null, () -> p.getPackageGids("nobody.at.all"));
            String net = "android.permission.INTERNET", none = "id.tinydroid.suite.NONE"; List<PackageInfo> l = p.getPackagesHoldingPermissions(new String[] { none, net }, 0); PackageInfo i = null; for (PackageInfo x : l) if (x.packageName.equals(me)) i = x;
            eq(Arrays.toString(i.requestedPermissions), "[" + net + "]"); eq(p.getPackagesHoldingPermissions(new String[] { none }, 0).stream().anyMatch(x -> x.packageName.equals(me)), false);
        });
        s.test("who ends another activity, and the page of an app", () -> {
            Stays.me = null; s.runOnUiThread(() -> s.startActivityForResult(new Intent(s, Stays.class), 91)); Phonebook.until(s, () -> Stays.me != null && Stays.me.hasWindowFocus());
            s.runOnUiThread(() -> s.finishActivity(90)); Thread.sleep(100); eq(Stays.me.isFinishing(), false);
            s.runOnUiThread(() -> s.finishActivity(91)); Phonebook.until(s, () -> Stays.me.isDestroyed() && s.hasWindowFocus() && Touch.windows().size() == 1);
            // an activity cleared away from above whoever waits for it answers cancelled, it does not leave him waiting
            Suite.results.clear(); Stays.me = null; s.runOnUiThread(() -> s.startActivityForResult(new Intent(s, Stays.class), 92)); Phonebook.until(s, () -> Stays.me != null && Stays.me.hasWindowFocus());
            s.runOnUiThread(() -> s.startActivity(new Intent(s, Suite.class).addFlags(Intent.FLAG_ACTIVITY_CLEAR_TOP | Intent.FLAG_ACTIVITY_SINGLE_TOP)));
            eq(Suite.results.poll(5, TimeUnit.SECONDS), "92 0"); Phonebook.until(s, () -> Stays.me.isDestroyed() && s.hasWindowFocus() && Touch.windows().size() == 1);
            s.getSystemService(LauncherApps.class).startAppDetailsActivity(s.getComponentName(), android.os.Process.myUserHandle(), null, null);
            Activity[] a = { null }; Phonebook.until(s, () -> { for (View v : Touch.windows()) { TextView t = v.hasWindowFocus() ? find(v, TextView.class) : null; for (Context c = t == null ? null : t.getContext(); c instanceof ContextWrapper; c = ((ContextWrapper) c).getBaseContext()) if (c instanceof Activity && c != s) a[0] = (Activity) c; } return a[0] != null; });
            s.runOnUiThread(() -> a[0].finish()); Phonebook.until(s, () -> s.hasWindowFocus() && Touch.windows().size() == 1);
        });
        s.test("an activity without a place in the history", () -> {
            // the manifest of the first one says it, and the intent for the second one
            for (boolean flag : new boolean[] { false, true }) {
                Suite.results.clear(); Stays.me = null; Phonebook.Screen.now = null; java.util.concurrent.Callable<Activity> c = () -> flag ? Stays.me : Phonebook.Screen.now;
                s.runOnUiThread(() -> s.startActivityForResult(new Intent(s, flag ? Stays.class : Phonebook.Screen.class).addFlags(flag ? Intent.FLAG_ACTIVITY_NO_HISTORY : 0), 93)); Phonebook.until(s, () -> c.call() != null && c.call().hasWindowFocus());
                // another intent for it does not change what it is, and one that can be seen through does not hide it
                Activity p = c.call(); s.runOnUiThread(() -> { p.startActivity(new Intent(p, p.getClass()).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP)); p.startActivityForResult(new Intent(p, Restart.Top.class), 5); }); Phonebook.until(s, () -> !p.hasWindowFocus() && Touch.windows().size() == 3); Thread.sleep(300); eq(p.isFinishing() || p.isDestroyed(), false);
                s.runOnUiThread(() -> p.finishActivity(5)); Phonebook.until(s, () -> p.hasWindowFocus() && Touch.windows().size() == 2);
                // behind the next one it ends. Whoever waits for it hears that when he is in front again, and not before
                s.runOnUiThread(() -> p.startActivity(new Intent(p, Stays.class))); Phonebook.until(s, () -> Stays.me != null && Stays.me != p && Stays.me.hasWindowFocus()); for (int i = 0; i < 100 && !p.isDestroyed(); i++) Thread.sleep(20); eq(p.isDestroyed() + " " + p.isFinishing() + " " + Suite.results.peek(), "true true null");
                s.runOnUiThread(() -> { if (flag) Stays.me.startActivity(new Intent(s, Suite.class).addFlags(Intent.FLAG_ACTIVITY_CLEAR_TOP | Intent.FLAG_ACTIVITY_SINGLE_TOP).putExtra("again", 1)); else Stays.me.finish(); });
                eq(Suite.results.poll(5, TimeUnit.SECONDS), "93 0"); if (flag) eq(Suite.results.poll(5, TimeUnit.SECONDS), "again"); Phonebook.until(s, () -> s.hasWindowFocus() && Touch.windows().size() == 1);
            }
            // one that began without that wish stays, whatever a later intent says
            Stays.me = null; s.runOnUiThread(() -> s.startActivity(new Intent(s, Stays.class))); Phonebook.until(s, () -> Stays.me != null && Stays.me.hasWindowFocus());
            Stays o = Stays.me; s.runOnUiThread(() -> { o.startActivity(new Intent(o, Stays.class).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP | Intent.FLAG_ACTIVITY_NO_HISTORY)); o.startActivity(new Intent(o, Stays.class)); }); Phonebook.until(s, () -> Stays.me != o && Stays.me.hasWindowFocus()); Thread.sleep(300); eq(o.isDestroyed(), false);
            s.runOnUiThread(() -> Stays.me.finish()); Phonebook.until(s, () -> o.hasWindowFocus()); s.runOnUiThread(() -> o.finish()); Phonebook.until(s, () -> s.hasWindowFocus() && Touch.windows().size() == 1);
            // one page opens another before it has come to rest itself: what is above it then is not behind it
            Intent then = new Intent(s, Stays.class).addFlags(Intent.FLAG_ACTIVITY_NO_HISTORY).putExtra("then", new Intent(s, Restart.Top.class)); s.runOnUiThread(() -> s.startActivityForResult(new Intent(s, Stays.class).putExtra("then", then), 94)); Phonebook.until(s, () -> Touch.windows().size() == 4); Thread.sleep(300); Stays q = Stays.me; eq(q.isDestroyed(), false);
            s.runOnUiThread(() -> q.finishActivity(5)); Phonebook.until(s, () -> q.hasWindowFocus()); s.runOnUiThread(() -> { q.finish(); s.finishActivity(94); }); Phonebook.until(s, () -> s.hasWindowFocus() && Touch.windows().size() == 1);
        });
    }
}
