package id.tinydroid.home;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.Context;
import android.content.Intent;
import android.graphics.*;
import android.graphics.drawable.*;
import android.os.*;
import android.view.*;
import android.widget.*;
import java.util.*;
import tinydroid.Apps;
import tinydroid.Sys;

import static tinydroid.Sys.tr;

/** The home screen: Android 16 dark Material You style. */
public class Home extends Activity {
    static final int BATAS = 50;
    final Handler h = new Handler(Looper.getMainLooper());
    final List<Apps.App> apps = new ArrayList<>();
    final Map<String, Bitmap> icons = new HashMap<>();
    int waiting, seen;
    Grid grid;
    TextView clock, date, used;
    Gauge gauge;
    int dp(float v) { return Math.round(v * getResources().getDisplayMetrics().density); }

    TextView text(float sp, int color, String font) {
        TextView t = new TextView(this);
        t.setTextSize(sp);
        t.setTextColor(color);
        t.setTypeface(Typeface.create(font, 0));
        t.setIncludeFontPadding(false);
        return t;
    }

    @Override protected void onCreate(Bundle b) {
        super.onCreate(b);
        getWindow().getDecorView().setSystemUiVisibility(
            View.SYSTEM_UI_FLAG_LAYOUT_STABLE | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN
        );
        LinearLayout root = new LinearLayout(this);
        boolean lies = getResources().getConfiguration().orientation == android.content.res.Configuration.ORIENTATION_LANDSCAPE;
        root.setOrientation(lies ? LinearLayout.HORIZONTAL : LinearLayout.VERTICAL);
        root.setBackground(new Aurora());

        LinearLayout top = new LinearLayout(this);
        top.setOrientation(LinearLayout.VERTICAL);
        top.setPadding(dp(26), dp(64), dp(26), 0);
        clock = text(70, 0xfff5f8ff, "sans-serif-light");
        date = text(15.5f, 0xffc6d6f5, "sans-serif-medium");
        top.addView(clock);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(-2, -2);
        lp.topMargin = dp(8);
        top.addView(date, lp);
        root.addView(top, lies ? new LinearLayout.LayoutParams(dp(250), -1) : new LinearLayout.LayoutParams(-1, dp(238)));

        LinearLayout sheet = new LinearLayout(this);
        sheet.setOrientation(LinearLayout.VERTICAL);
        GradientDrawable g = new GradientDrawable();
        g.setColor(0xe6151a27);
        g.setStroke(dp(1), 0x26a8c7fa);
        float r = dp(30);
        g.setCornerRadii(lies
            ? new float[] { r, r, 0, 0, 0, 0, r, r }
            : new float[] { r, r, r, r, 0, 0, 0, 0 });
        sheet.setBackground(g);
        sheet.setPadding(dp(14), dp(lies ? 32 : 20), dp(14), 0);

        // Subtle drag handle pill on top of the sheet
        if (!lies) {
            View pill = new View(this);
            GradientDrawable pg = new GradientDrawable();
            pg.setColor(0x38ffffff);
            pg.setCornerRadius(dp(99));
            pill.setBackground(pg);
            LinearLayout.LayoutParams pl = new LinearLayout.LayoutParams(dp(42), dp(4));
            pl.gravity = Gravity.CENTER_HORIZONTAL;
            pl.bottomMargin = dp(16);
            sheet.addView(pill, pl);
        }

        LinearLayout row = new LinearLayout(this);
        row.setGravity(Gravity.BOTTOM);
        row.setPadding(dp(12), 0, dp(12), 0);
        used = text(24, 0xffa8c7fa, "sans-serif-medium");
        TextView of = text(13, 0xff94a3bf, "sans-serif");
        of.setText(tr("RAM of the whole system, limit {0} MB", BATAS));
        row.addView(used);
        LinearLayout.LayoutParams ol = new LinearLayout.LayoutParams(0, -2, 1);
        ol.setMarginStart(dp(10));
        ol.bottomMargin = dp(3);
        row.addView(of, ol);
        sheet.addView(row);

        gauge = new Gauge(this);
        LinearLayout.LayoutParams gl = new LinearLayout.LayoutParams(-1, dp(7));
        gl.setMargins(dp(12), dp(10), dp(12), dp(14));
        sheet.addView(gauge, gl);

        grid = new Grid(this);
        sheet.addView(grid, new LinearLayout.LayoutParams(-1, 0, 1));
        root.addView(sheet, lies ? new LinearLayout.LayoutParams(0, -1, 1) : new LinearLayout.LayoutParams(-1, 0, 1));
        setContentView(root);
        reload();
    }

    @Override protected void onResume() { super.onResume(); h.post(tick); h.post(meter); }
    @Override protected void onPause() { super.onPause(); h.removeCallbacks(tick); h.removeCallbacks(meter); }
    @Override public void onBackPressed() { }

    final Runnable tick = new Runnable() { public void run() {
        Date d = new Date();
        clock.setText(android.text.format.DateFormat.getTimeFormat(Home.this).format(d).replaceAll("[^\\p{Nd}:.]+", ""));
        Locale l = getResources().getConfiguration().getLocales().get(0);
        date.setText(new java.text.SimpleDateFormat(android.text.format.DateFormat.getBestDateTimePattern(l, "EEEEdMMMMy"), l).format(d));
        h.postDelayed(this, 60_000 - System.currentTimeMillis() % 60_000 + 20);
    } };

    final Runnable meter = new Runnable() { int last = -1; public void run() {
        if (seen != Apps.turn && waiting == 0) reload();
        long[] m = Sys.memory();
        int mb = Math.round((m[1] != 0 ? m[1] : m[0]) / 1024f);
        if (mb != last) { last = mb; used.setText(mb + " MB"); gauge.set(mb / (float) BATAS); }
        h.postDelayed(this, 2000);
    } };

    void reload() {
        apps.clear();
        seen = Apps.turn;
        for (Apps.App a : Apps.list()) if (!a.home && !a.main.isEmpty()) apps.add(a);
        for (String[] x : new String[][] { { "/berkas", "Berkas", tr("Files") }, { "/setelan", "Atur", tr("Settings") } }) {
            Apps.App f = new Apps.App();
            f.file = x[0]; f.pkg = getPackageName(); f.main = "id.tinydroid.home." + x[1]; f.label = x[2]; f.version = "";
            apps.add(f);
        }
        apps.sort((x, y) -> x.label.compareToIgnoreCase(y.label));
        final List<String> w = Apps.fresh();
        waiting = w.size();
        grid.fill();
        if (w.isEmpty()) { names(); return; }
        new Thread(() -> {
            Apps.App a = Apps.add(w.get(0));
            h.post(a == null && new java.io.File(w.get(0)).exists()
                ? () -> { Toast.makeText(this, tr("This APK can't be read"), 1).show(); waiting = 0; grid.fill(); }
                : this::reload);
        }, "installer").start();
    }

    private static String asked;
    void names() {
        final List<String> l = new ArrayList<>();
        for (Apps.App a : apps) if (!own(a) && !a.named) l.add(a.file);
        if (l.isEmpty() || Apps.tongues().equals(asked)) return;
        asked = Apps.tongues();
        new Thread(() -> { for (String f : l) Apps.add(f); h.post(this::reload); }, "names").start();
    }

    void open(Apps.App a) {
        startActivity(new Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER).setClassName(a.pkg, a.main));
    }
    static boolean own(Apps.App a) { return a.file.equals("/berkas") || a.file.equals("/setelan"); }

    void menu(Apps.App a) {
        if (own(a)) { open(a); return; }
        final List<String> l = new ArrayList<>();
        l.add(tr("Open"));
        l.add(tr("Clear data"));
        if (!a.system) l.add(tr("Uninstall"));
        new AlertDialog.Builder(this).setTitle(a.label + " " + a.version).setItems(l.toArray(new String[0]), (d, i) -> {
            if (i == 0) open(a);
            else if (i == 1) { Apps.clear(a); Toast.makeText(this, tr("Cleared the data of {0}", a.label), 0).show(); }
            else { Apps.remove(a); reload(); }
        }).show();
    }

    class Grid extends ScrollView {
        final Cells c;
        Grid(Context x) {
            super(x);
            setVerticalScrollBarEnabled(false);
            c = new Cells(x);
            addView(c, new FrameLayout.LayoutParams(-1, -2));
        }
        void fill() { c.requestLayout(); c.invalidate(); }
    }

    class Cells extends View {
        final Paint p = new Paint(3), t = new Paint(1), s = new Paint(1);
        final RectF dst = new RectF();
        final int H = dp(104);
        int down = -1;
        final Runnable hold = new Runnable() {
            public void run() {
                if (down >= 0 && down < apps.size()) { int k = down; down = -1; invalidate(); menu(apps.get(k)); }
            }
        };

        Cells(Context x) {
            super(x);
            t.setTextSize(dp(12.5f));
            t.setColor(0xffe9eef9);
            t.setTextAlign(Paint.Align.CENTER);
            s.setTextSize(dp(11));
            s.setColor(0xff93a4c4);
            s.setTextAlign(Paint.Align.CENTER);
            setContentDescription(tr("Apps"));
        }

        private boolean back() { return getLayoutDirection() == LAYOUT_DIRECTION_RTL; }
        int count() { return apps.size() + waiting + 1; }
        @Override protected void onMeasure(int w, int hh) {
            setMeasuredDimension(MeasureSpec.getSize(w), (count() + 3) / 4 * H + dp(12));
        }

        @Override protected void onDraw(Canvas c) {
            int w = getWidth() / 4, i56 = dp(58);
            for (int i = 0; i < count(); i++) {
                int x = (back() ? 3 - i % 4 : i % 4) * w, y = i / 4 * H, cx = x + w / 2, top = y + dp(8);
                dst.set(cx - i56 / 2f, top, cx + i56 / 2f, top + i56);
                if (i == down) {
                    p.setColor(0x1effffff);
                    c.drawRoundRect(x + dp(3), y + dp(2), x + w - dp(3), y + H - dp(4), dp(18), dp(18), p);
                }
                String n, m = "";
                if (i < apps.size()) {
                    Apps.App a = apps.get(i);
                    n = a.label;
                    int r = a.ram();
                    if (r > 0) m = Math.round(r / 1024f) + " MB";
                    if (own(a)) {
                        if (a.file.equals("/berkas")) files(c); else knobs(c);
                        c.drawText(n, cx, top + i56 + dp(18), t);
                        continue;
                    }
                    Bitmap b = icons.get(a.pkg);
                    if (b == null) { b = a.icon(); if (b != null) icons.put(a.pkg, b); }
                    p.setColor(0xff000000);
                    if (b != null) c.drawBitmap(b, null, dst, p);
                    else { p.setColor(0xff232d42); c.drawRoundRect(dst, dp(18), dp(18), p); }
                } else {
                    boolean add = i == count() - 1;
                    n = add ? tr("Open APK") : tr("Installing");
                    p.setColor(add ? 0xff1f3359 : 0xff232d42);
                    c.drawRoundRect(dst, dp(18), dp(18), p);
                    p.setColor(0xffa8c7fa);
                    float q = dp(2.4f) / 2f, k = dp(11), cy = top + i56 / 2f;
                    if (add) {
                        c.drawRoundRect(cx - k, cy - q, cx + k, cy + q, q, q, p);
                        c.drawRoundRect(cx - q, cy - k, cx + q, cy + k, q, q, p);
                    } else {
                        for (int j = -1; j <= 1; j++) c.drawCircle(cx + j * dp(10), cy, dp(3), p);
                    }
                }
                c.drawText(fit(n, w - dp(6)), cx, top + i56 + dp(18), t);
                if (!m.isEmpty()) c.drawText(m, cx, top + i56 + dp(32), s);
            }
        }

        void files(Canvas c) {
            float x = dst.left, y = dst.top, z = dst.width();
            p.setColor(0xff1f2e4d); c.drawRoundRect(dst, dp(18), dp(18), p);
            p.setColor(0xffa8c7fa); c.drawRoundRect(x + z * .22f, y + z * .27f, x + z * .52f, y + z * .50f, z * .06f, z * .06f, p);
            p.setColor(0xffdce9ff); c.drawRoundRect(x + z * .22f, y + z * .36f, x + z * .78f, y + z * .72f, z * .07f, z * .07f, p);
        }

        void knobs(Canvas c) {
            float x = dst.left, y = dst.top, z = dst.width(), hh = z * .036f;
            p.setColor(0xff232d42); c.drawRoundRect(dst, dp(18), dp(18), p);
            float[] at = { .62f, .38f, .55f };
            for (int i = 0; i < 3; i++) {
                float v = y + z * (.30f + .20f * i), k = x + z * at[i];
                p.setColor(0xff6082ba); c.drawRoundRect(x + z * .22f, v - hh, x + z * .78f, v + hh, hh, hh, p);
                p.setColor(0xffdbe8ff); c.drawCircle(k, v, z * .078f, p);
            }
        }

        String fit(String n, float w) {
            if (t.measureText(n) <= w) return n;
            int k = t.breakText(n, true, w - t.measureText("…"), null);
            return n.substring(0, k).trim() + "…";
        }

        @Override public boolean onTouchEvent(MotionEvent e) {
            int i = (int) (e.getY() / H) * 4 + Math.min(3, (int) ((back() ? getWidth() - 1 - e.getX() : e.getX()) * 4 / getWidth()));
            switch (e.getAction()) {
                case MotionEvent.ACTION_DOWN:
                    down = i < count() ? i : -1;
                    h.postDelayed(hold, ViewConfiguration.getLongPressTimeout());
                    invalidate();
                    return true;
                case MotionEvent.ACTION_UP:
                    h.removeCallbacks(hold);
                    if (down == i && i >= 0) {
                        if (i < apps.size()) open(apps.get(i));
                        else if (i == count() - 1) Sys.host("pick");
                    }
                    down = -1;
                    invalidate();
                    return true;
                case MotionEvent.ACTION_CANCEL:
                    h.removeCallbacks(hold);
                    down = -1;
                    invalidate();
                    return true;
            }
            return true;
        }
    }

    static class Gauge extends View {
        final Paint p = new Paint(1);
        float v;
        Gauge(Context c) { super(c); }
        void set(float x) { v = Math.min(1, x); invalidate(); }
        @Override protected void onDraw(Canvas c) {
            float w = getWidth(), h = getHeight(), r = h / 2;
            if (getLayoutDirection() == LAYOUT_DIRECTION_RTL) c.scale(-1, 1, w / 2, 0);
            p.setColor(0xff252f45); c.drawRoundRect(0, 0, w, h, r, r, p);
            p.setColor(0xffa8c7fa); c.drawRoundRect(0, 0, Math.max(h, w * v), h, r, r, p);
        }
    }

    /** Android 16 / Material You dark aurora gradient backdrop. */
    static class Aurora extends Drawable {
        final Paint p = new Paint(1);
        @Override public void draw(Canvas c) {
            int w = getBounds().width(), h = getBounds().height();
            p.setShader(new LinearGradient(0, 0, w * 0.4f, h,
                new int[] { 0xff141c33, 0xff0c101d, 0xff090b12 },
                new float[] { 0f, 0.55f, 1f }, Shader.TileMode.CLAMP));
            c.drawRect(0, 0, w, h, p);

            p.setShader(new RadialGradient(w * 0.18f, h * 0.10f, Math.max(w, h) * 0.48f,
                new int[] { 0x664f7cff, 0x004f7cff }, null, Shader.TileMode.CLAMP));
            c.drawRect(0, 0, w, h, p);

            p.setShader(new RadialGradient(w * 0.88f, h * 0.24f, Math.max(w, h) * 0.42f,
                new int[] { 0x559b72ff, 0x009b72ff }, null, Shader.TileMode.CLAMP));
            c.drawRect(0, 0, w, h, p);

            p.setShader(null);
        }
        @Override public void setAlpha(int a) { }
        @Override public void setColorFilter(ColorFilter f) { }
        @Override public int getOpacity() { return PixelFormat.OPAQUE; }
    }
}
