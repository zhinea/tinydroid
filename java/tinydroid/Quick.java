package tinydroid;

import android.content.Context;
import android.content.res.ColorStateList;
import android.graphics.*;
import android.graphics.drawable.*;
import android.os.SystemProperties;
import android.view.*;
import android.widget.*;
import java.util.*;

import static tinydroid.Sys.tr;

/**
 * What one wants to change without leaving the app: a panel above the button with the three dots, which is the same one in every window and in the browser. A window and not an activity: what lies
 * below goes on, as it does below the notifications (Shade). Everything else is in the settings, and the last line leads there.
 */
final class Quick {
    private static Quick now;
    private static final int FILE = 0, FULL = 1, TURN = 2, NET = 3, METER = 4, KEYS = 5, SHOT = 6;
    private final Context c = new ContextThemeWrapper(Boot.thread.getApplication(), android.R.style.Theme_DeviceDefault_Light);
    private final WindowManager w = c.getSystemService(WindowManager.class);
    private final List<Runnable> marks = new ArrayList<>();
    private final FrameLayout all = new FrameLayout(c) {
        @Override public boolean dispatchKeyEvent(KeyEvent e) { if (e.getKeyCode() == KeyEvent.KEYCODE_BACK) { if (e.getAction() == KeyEvent.ACTION_UP) shut(); return true; } return super.dispatchKeyEvent(e); }
    };
    /**
     * How many pixels a dp has here. The panel is as big as the bar below it and not as the picture, which can fill a monitor; and it is as sharp as the monitor, although the device may have
     * fewer pixels. So it is laid out in pixels of the monitor and then made smaller (`small`) to fit into the picture, and whoever shows the picture draws it once more without that (Sys.sharp).
     */
    private final float k, small;
    private int dp(float v) { return Math.round(v * k); }

    /** The button, from the host: it opens, or it is done. */
    static void toggle(String s) {
        if (now != null) { shut(); return; }
        // (an app that has just begun may have nothing yet above which it could lie)
        if (Wm.get().focus == null || Atm.get().going()) return;
        KeyEditor.shut();
        Shade.shut();
        now = new Quick(s);
    }
    /** The picture has another size now: what is open is made again, as big as it was for whoever looks at it. */
    static void spread(String s) {
        Quick q = now;
        if (q == null) return;
        now = new Quick(s);
        q.w.removeView(q.all);
    }
    static void shut() { Quick q = now; now = null; if (q != null) q.w.removeView(q.all); }

    /** `how`: so many pixels of the monitor are an inch there, and so many are as wide as one of the device (Machine.quick) */
    private Quick(String how) {
        String[] h = how.split(" ");
        int inch = Integer.parseInt(h[0]);
        float zoom = inch > 0 ? Float.parseFloat(h[1]) : 1;
        int[] d = Sys.display();
        int edge = Math.round(8 * (inch > 0 ? inch / zoom : c.getResources().getDisplayMetrics().densityDpi) / 160);
        small = 1 / zoom;
        for (int i = 0; i < 2; i++) d[i] = Math.round((d[i] - 2 * edge) * zoom);
        // (in a small window there is less room than it wants)
        k = Math.min((inch > 0 ? inch : c.getResources().getDisplayMetrics().densityDpi) / 160f, d[0] / 280f);
        boolean lies = d[0] > d[1] && d[0] >= dp(340);
        all.setBackgroundColor(0x66000000);
        all.setOnClickListener(v -> shut());
        // (the keys go from one thing to the next, and not to what lies behind all of them)
        all.setFocusable(false);
        LinearLayout l = new LinearLayout(c);
        l.setOrientation(LinearLayout.VERTICAL); l.setPadding(dp(6), dp(8), dp(6), dp(6));

        LinkedHashMap<Integer, String> what = new LinkedHashMap<>();
        what.put(FILE, tr("Open APK")); what.put(FULL, tr("Full screen")); what.put(TURN, tr("Rotate screen"));
        // (only a window of its own can keep the apps off the network)
        if (SystemProperties.get("tinydroid.window", "").equals("net")) what.put(NET, tr("Network"));
        what.put(METER, tr("Show FPS")); what.put(KEYS, tr("Keys for games")); what.put(SHOT, tr("Screenshot"));
        LinearLayout r = null;
        int n = 0, many = lies ? what.size() : 3;
        for (Map.Entry<Integer, String> e : what.entrySet()) {
            if (n++ % many == 0) { r = new LinearLayout(c); l.addView(r, new LinearLayout.LayoutParams(-1, -2)); }
            r.addView(tile(e.getKey(), e.getValue()), new LinearLayout.LayoutParams(0, -2, 1));
        }
        for (; n % many != 0; n++) r.addView(new Space(c), new LinearLayout.LayoutParams(0, 1, 1));

        head(l, tr("Frames per second (FPS)"));
        r = strip(l);
        for (int f : Prefs.FPS) part(r, f == 0 ? tr("Dynamic") : "" + f, f == 0 ? 1.7f : 1, () -> Prefs.fps() == f, () -> Prefs.fps(f));
        head(l, tr("Game mode"));
        r = strip(l);
        String[] game = { tr("Automatic"), tr("On"), tr("Off") };
        for (int i = 0; i < game.length; i++) { String g = Prefs.GAME[i]; part(r, game[i], 1, () -> Prefs.game().equals(g), () -> Prefs.game(g)); }

        TextView t = text(tr("Settings"), 14, Browse.BLUE, "sans-serif-medium");
        t.setGravity(Gravity.CENTER); t.setMinHeight(dp(36)); t.setBackground(press(0, dp(18)));
        t.setOnClickListener(v -> { shut(); Setup.open(""); });
        LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(-1, -2); p.topMargin = dp(6);
        l.addView(t, p);

        // what does not fit can be pulled up
        ScrollView s = new ScrollView(c) {
            // (the room is that of the monitor, and it gets smaller towards the corner where the button is)
            @Override protected void onMeasure(int x, int y) { super.onMeasure(x, MeasureSpec.makeMeasureSpec(d[1], MeasureSpec.AT_MOST)); }
            @Override protected void onSizeChanged(int x, int y, int ox, int oy) { super.onSizeChanged(x, y, ox, oy); setPivotX(x); setPivotY(y); }
        };
        s.setScaleX(small); s.setScaleY(small);
        s.setBackground(Browse.round(Color.WHITE, dp(18))); s.setClipToOutline(true);
        s.setClickable(true);
        s.addView(l);
        // the button is at the lower right, in every language
        FrameLayout.LayoutParams a = new FrameLayout.LayoutParams(Math.min(d[0], dp(lies ? 340 : 280)), -2, Gravity.BOTTOM | Gravity.RIGHT);
        a.setMargins(edge, edge, edge, edge);
        all.addView(s, a);
        Sys.sharp(zoom != 1 ? s : null);
        WindowManager.LayoutParams o = new WindowManager.LayoutParams(-1, -1, WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY, WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN | WindowManager.LayoutParams.FLAG_LAYOUT_NO_LIMITS | WindowManager.LayoutParams.FLAG_HARDWARE_ACCELERATED, PixelFormat.TRANSLUCENT);
        o.setTitle("Quick");
        w.addView(all, o);
    }

    private TextView text(String s, float sp, int color, String font) { TextView t = new TextView(c); t.setText(s); t.setTextSize(android.util.TypedValue.COMPLEX_UNIT_PX, sp * k * c.getResources().getConfiguration().fontScale); t.setTextColor(color); t.setTypeface(Typeface.create(font, 0)); return t; }
    private static Drawable press(int color, float r) { return new RippleDrawable(ColorStateList.valueOf(0x331f57c3), color == 0 ? null : Browse.round(color, r), Browse.round(-1, r)); }
    private void head(LinearLayout l, String s) { TextView t = text(s, 12, Browse.SOFT, "sans-serif-medium"); t.setTextAlignment(View.TEXT_ALIGNMENT_VIEW_START); t.setPadding(dp(10), dp(8), dp(10), dp(4)); l.addView(t); }
    private LinearLayout strip(LinearLayout l) {
        LinearLayout r = new LinearLayout(c);
        r.setBackground(Browse.round(Browse.LIGHT, dp(15)));
        LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(-1, dp(30)); p.setMargins(dp(6), 0, dp(6), 0);
        l.addView(r, p);
        return r;
    }
    private interface Is { boolean on(); }
    /** One of several */
    private void part(LinearLayout r, String s, float wide, Is is, Runnable set) {
        TextView t = text(s, 12, Browse.INK, "sans-serif-medium");
        t.setGravity(Gravity.CENTER); t.setSingleLine();
        mark(() -> { boolean on = is.on(); t.setSelected(on); t.setTextColor(on ? Color.WHITE : Browse.INK); t.setBackground(press(on ? Browse.BLUE : 0, dp(15))); });
        t.setOnClickListener(v -> { set.run(); for (Runnable q : marks) q.run(); });
        r.addView(t, new LinearLayout.LayoutParams(0, -1, wide));
    }
    private void mark(Runnable r) { marks.add(r); r.run(); }

    private boolean on(int i) { return i == NET && Prefs.net() || i == METER && Prefs.meter(); }
    private void act(int i) {
        // what stays on or off can be seen here; for anything else one wants to see the app again
        if (i == NET) { Prefs.net(!Prefs.net()); Sys.host("toast 3000 " + tr("Applies from the next app you open.")); }
        else if (i == METER) Prefs.meter(!Prefs.meter());
        else {
            shut();
            if (i == FILE) Sys.host("pick"); else if (i == SHOT) Sys.host("shot"); else if (i == FULL) Sys.host("window full"); else if (i == TURN) Wm.user(""); else KeyEditor.toggle("");
        }
        for (Runnable q : marks) q.run();
    }
    private View tile(int i, String name) {
        LinearLayout t = new LinearLayout(c);
        t.setOrientation(LinearLayout.VERTICAL); t.setGravity(Gravity.CENTER_HORIZONTAL); t.setPadding(dp(1), dp(6), dp(1), dp(6));
        t.setBackground(press(0, dp(12)));
        View m = new View(c) {
            final Paint p = new Paint(Paint.ANTI_ALIAS_FLAG);
            @Override protected void onDraw(Canvas g) {
                boolean on = on(i);
                float k = getWidth() / 48f;
                g.scale(k, k);
                p.setStyle(Paint.Style.FILL); p.setColor(on ? Browse.BLUE : Browse.LIGHT); g.drawCircle(24, 24, 24, p);
                p.setStyle(Paint.Style.STROKE); p.setStrokeWidth(2); p.setStrokeCap(Paint.Cap.ROUND); p.setStrokeJoin(Paint.Join.ROUND); p.setColor(on ? Color.WHITE : Browse.BLUE);
                g.translate(12, 12);
                picture(g, p, i, on);
            }
        };
        t.addView(m, new LinearLayout.LayoutParams(dp(36), dp(36)));
        TextView s = text(name, 12, Browse.INK, "sans-serif");
        s.setGravity(Gravity.CENTER_HORIZONTAL); s.setMaxLines(2); s.setPadding(0, dp(4), 0, 0);
        t.addView(s);
        t.setContentDescription(name);
        mark(() -> { t.setSelected(on(i)); m.invalidate(); });
        t.setOnClickListener(v -> act(i));
        return t;
    }
    /** In a square of 24 */
    private static void picture(Canvas g, Paint p, int i, boolean on) {
        Path a = new Path();
        if (i == FILE) {
            // a sheet with a corner folded, and a plus
            a.moveTo(14, 3); a.lineTo(6, 3); a.lineTo(6, 21); a.lineTo(18, 21); a.lineTo(18, 7); a.close(); a.moveTo(14, 3); a.lineTo(14, 7); a.lineTo(18, 7);
            a.moveTo(12, 11); a.lineTo(12, 17); a.moveTo(9, 14); a.lineTo(15, 14);
        } else if (i == FULL) {
            a.moveTo(4, 9); a.lineTo(4, 4); a.lineTo(9, 4); a.moveTo(15, 4); a.lineTo(20, 4); a.lineTo(20, 9); a.moveTo(20, 15); a.lineTo(20, 20); a.lineTo(15, 20); a.moveTo(9, 20); a.lineTo(4, 20); a.lineTo(4, 15);
        } else if (i == TURN) {
            // nearly all the way around, and the tip of an arrow
            a.addArc(4, 4, 20, 20, -30, -300); a.moveTo(20, 3.5f); a.lineTo(19, 8); a.lineTo(14.5f, 7);
        } else if (i == NET) {
            a.addCircle(12, 12, 8.5f, Path.Direction.CW); a.addOval(8.2f, 3.5f, 15.8f, 20.5f, Path.Direction.CW); a.moveTo(3.5f, 12); a.lineTo(20.5f, 12);
            if (!on) { a.moveTo(3.5f, 3.5f); a.lineTo(20.5f, 20.5f); }
        } else if (i == METER) {
            a.addArc(3.5f, 5, 20.5f, 22, 180, 180); a.moveTo(12, 13.5f); a.lineTo(16, 9.5f); a.moveTo(3.5f, 17); a.lineTo(20.5f, 17); a.moveTo(3.5f, 13.5f); a.lineTo(3.5f, 17); a.moveTo(20.5f, 13.5f); a.lineTo(20.5f, 17);
        } else if (i == SHOT) {
            // a camera: the body, the bump on top and the lens
            a.addRoundRect(3, 7, 21, 19, 2, 2, Path.Direction.CW);
            a.moveTo(8.5f, 7); a.lineTo(10, 4.5f); a.lineTo(14, 4.5f); a.lineTo(15.5f, 7);
            a.addCircle(12, 13, 3.5f, Path.Direction.CW);
        } else {
            a.addRoundRect(2.5f, 6, 21.5f, 18, 2.5f, 2.5f, Path.Direction.CW);
            for (float x : new float[] { 6.5f, 10.2f, 13.8f, 17.5f }) { a.moveTo(x, 10); a.lineTo(x + .01f, 10); }
            a.moveTo(8.5f, 14); a.lineTo(15.5f, 14);
        }
        g.drawPath(a, p);
    }
}
