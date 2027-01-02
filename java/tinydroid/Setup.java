package tinydroid;

import android.app.Activity;
import android.content.Intent;
import android.content.res.ColorStateList;
import android.graphics.*;
import android.graphics.drawable.*;
import android.os.Bundle;
import android.view.*;
import android.widget.*;
import java.util.*;

import static tinydroid.Sys.tr;

/**
 * What can be chosen: full screen, the network, how many pictures a second, whether games may take what they want, and more. A screen of the system, so that it opens above any app.
 */
public final class Setup extends Activity {
    static final String PAGE = "tinydroid.Setup";
    /** From the panel (Quick): the app in front stays as it is, and Back leads to it again. */
    static void open(String s) {
        Atm m = Atm.get();
        Atm.Act t = m.top();
        if (t != null && !m.going() && !own(t.info.name)) m.start(new Intent().setClassName("android", PAGE), null, t.token, -1);
    }
    /** This page, or one that it leads to: they lie above an app and are no part of it. */
    static boolean own(String cls) { return cls.equals(PAGE) || cls.equals(Place.PAGE) || cls.equals(KeyPage.PAGE); }

    private final List<Runnable> marks = new ArrayList<>();
    private int dp(float v) { return Math.round(v * getResources().getDisplayMetrics().density); }
    private TextView text(String s, float sp, int color, String font) { TextView t = new TextView(this); t.setText(s); t.setTextSize(sp); t.setTextColor(color); t.setTextAlignment(View.TEXT_ALIGNMENT_VIEW_START); t.setTypeface(Typeface.create(font, 0)); return t; }

    @Override protected void onCreate(Bundle b) {
        super.onCreate(b);
        Browse.clear(this);
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(Color.WHITE);
        TextView title = text(tr("Settings"), 20, Color.WHITE, "sans-serif-medium");
        title.setGravity(Gravity.CENTER_VERTICAL); title.setBackgroundColor(Browse.DEEP); title.setPadding(dp(20), dp(24), dp(20), 0);
        root.addView(title, new LinearLayout.LayoutParams(-1, dp(80)));
        LinearLayout l = new LinearLayout(this);
        l.setOrientation(LinearLayout.VERTICAL);
        l.setPadding(0, dp(8), 0, dp(24));
        ScrollView s = new ScrollView(this);
        // (with a keyboard it can have the focus before any line has it, and need not be grey for that)
        s.setDefaultFocusHighlightEnabled(false);
        s.addView(l);
        root.addView(s, new LinearLayout.LayoutParams(-1, 0, 1));

        // what the host says about its window: "" if it has none of its own, "net" if apps may use the network there
        String window = android.os.SystemProperties.get("tinydroid.window", "");
        section(l, tr("Window"));
        row(l, tr("Full screen"), tr("The picture fills the whole monitor.") + (window.isEmpty() ? "" : " " + tr("Key: {0}", Prefs.key("F11", "Control+Command+F"))), false, null, () -> Sys.host("window full"));
        row(l, tr("Rotate screen"), tr("Turns the device on its side and back, if the app allows it.") + (window.isEmpty() ? "" : " " + tr("Key: {0}", Prefs.key("Ctrl+R", "Command+R"))), false, null, () -> Wm.user(""));
        if (window.equals("net")) {
            section(l, tr("Network"));
            row(l, tr("Apps may use the network"), tr("Turn this off and no app reaches the internet. Applies from the next app you open."), false, Prefs::net, () -> Prefs.net(!Prefs.net()));
        }
        section(l, tr("Frames per second (FPS)"));
        String[] what = { tr("Only draws when something has changed, in step with the monitor (about 60). Uses the least power."), tr("Less smooth, easiest on the CPU."), tr("Right for most monitors."), tr("For monitors with 90 Hz or more."), tr("For monitors with 120 Hz or more. Uses the most power.") };
        for (int i = 0; i < Prefs.FPS.length; i++) {
            int n = Prefs.FPS[i];
            row(l, n == 0 ? tr("Dynamic") : n + " FPS", what[i], true, () -> Prefs.fps() == n, () -> Prefs.fps(n));
        }
        l.addView(new Track(), new LinearLayout.LayoutParams(-1, dp(64)));
        TextView t = text(tr("This is how movement looks with the choice above. If an app can't keep up with it, the number is divided evenly, such as 120 to 60, so that nothing stutters. Games are not divided: every frame is shown as soon as it is ready, and Unity games that usually stop at 60 go up to 90 or 120, too. If a game runs too fast, choose 60."), 13, 0xff5b6b8a, "sans-serif");
        t.setPadding(dp(20), 0, dp(20), dp(8));
        l.addView(t);
        section(l, tr("Game mode"));
        String[] game = { tr("Automatic"), tr("On"), tr("Off") }, why = { tr("Turns on by itself when a game is opened."), tr("For all apps, not only games."), tr("Games use as little RAM as other apps.") };
        for (int i = 0; i < Prefs.GAME.length; i++) { String n = Prefs.GAME[i]; row(l, game[i], why[i], true, () -> Prefs.game().equals(n), () -> Prefs.game(n)); }
        t = text(tr("In game mode RAM has no limit, and there are 60 frames per second unless something else is chosen above. All of this ends when the game is closed."), 13, 0xff5b6b8a, "sans-serif");
        t.setPadding(dp(20), 0, dp(20), dp(8));
        l.addView(t);
        row(l, tr("Keys for games"), tr("What the keys of the keyboard touch in a game, for each app."), false, null, () -> startActivity(new Intent().setClassName("android", KeyPage.PAGE)));
        section(l, tr("Processor"));
        row(l, tr("Several cores at once"), tr("Apps that have a lot to compute use up to four cores and are done sooner. Turn this off if an app has problems with it. Applies from the next app you open."), false, Prefs::many, () -> Prefs.many(!Prefs.many()));
        section(l, tr("Game graphics (OpenGL)"));
        String[] gl = { tr("Automatic"), tr("Graphics card"), tr("Processor") }, for_ = { tr("The graphics card for games, the processor for other apps."), tr("For all apps. The driver alone can use hundreds of MB of RAM."), tr("Uses the least RAM. Choose this if a game looks wrong.") };
        for (int i = 0; i < Prefs.GL.length; i++) { String n = Prefs.GL[i]; row(l, gl[i], for_[i], true, () -> Prefs.gl().equals(n), () -> Prefs.gl(n)); }
        // (only a Mac has two of them, and there nothing goes straight into the window)
        if (!android.os.SystemProperties.get("tinydroid.drivers", "").isEmpty()) {
            section(l, tr("Driver of the graphics card"));
            String[] card = { "ANGLE (Metal)", "OpenGL (Apple)" }, when = { tr("Usually needs less RAM."), tr("Choose this if a game looks wrong or doesn't start.") };
            for (int i = 0; i < card.length; i++) { String n = Prefs.CARD[i]; row(l, card[i], when[i], true, () -> Prefs.driver().equals(n), () -> Prefs.driver(n)); }
        } else row(l, tr("Straight to the window"), tr("What the graphics card draws is shown without being copied first, which is faster. Turn this off if a game stays blank or flickers."), false, Prefs::straight, () -> Prefs.straight(!Prefs.straight()));
        t = text(tr("Applies from the next app you open."), 13, 0xff5b6b8a, "sans-serif");
        t.setPadding(dp(20), 0, dp(20), dp(8));
        l.addView(t);
        section(l, tr("Web pages"));
        String[] web = { tr("Automatic"), tr("Hidden ones, too"), tr("Off") }, when = { tr("Chrome or Chromium of this computer runs without a window, and only while a web page can be seen in an app."), tr("Also for apps that load pages in the background. Uses more RAM."), tr("Apps only get a button that opens the page in the computer's browser.") };
        for (int i = 0; i < Prefs.WEB.length; i++) { String n = Prefs.WEB[i]; row(l, web[i], when[i], true, () -> Prefs.web().equals(n), () -> Prefs.web(n)); }
        t = text(tr("The number in the status bar does not include the RAM of this browser. It is shown separately, such as 38 MB + web 140 MB."), 13, 0xff5b6b8a, "sans-serif");
        t.setPadding(dp(20), 0, dp(20), dp(8));
        l.addView(t);
        section(l, tr("Device"));
        row(l, tr("Language and time"), tr("Language, region, time zone and clock. Until you choose something, they are the same as on this computer."), false, null, () -> startActivity(new Intent().setClassName("android", Place.PAGE)));
        section(l, tr("Status bar"));
        row(l, tr("Show FPS"), tr("How many frames were really shown in the last second."), false, Prefs::meter, () -> Prefs.meter(!Prefs.meter()));
        if (Stats.can()) {
            section(l, tr("Statistics"));
            row(l, tr("Send statistics"), tr("Once a day: how well Tinydroid ran, which apps crashed, and what kind of computer it runs on."), false, Stats::on, () -> Stats.on(!Stats.on()));
            cur.addView(more(this, 20));
        }
        // a device in a browser has no disk
        long[] w = Prefs.written();
        if (w[0] + w[1] > 0) {
            section(l, "SSD");
            row(l, tr("Cache in RAM"), tr("Temporary videos and pictures of apps are not written to the SSD. Applies from the next app you open."), false, () -> !Prefs.safe(), () -> Prefs.safe(!Prefs.safe()));
            TextView n = text(tr("Since Tinydroid was opened: {0} written to the SSD, {1} kept in RAM.", size(w[0]), size(w[1])), 13, 0xff5b6b8a, "sans-serif");
            n.setPadding(dp(20), 0, dp(20), dp(8));
            l.addView(n);
        }
        setContentView(root);
    }
    /** The page about that, for the browser of this computer. Whoever opens it has not answered the notice, which is still there when they come back. `side`: how far from the edges it stands */
    public static TextView more(Activity a, int side) {
        float k = a.getResources().getDisplayMetrics().density;
        TextView t = new TextView(a);
        t.setText(tr("What is sent, and how to turn it off")); t.setTextSize(15); t.setTextColor(Browse.BLUE); t.setPaintFlags(t.getPaintFlags() | Paint.UNDERLINE_TEXT_FLAG);
        t.setGravity(Gravity.CENTER_VERTICAL); t.setTextAlignment(View.TEXT_ALIGNMENT_VIEW_START); t.setMinHeight(Math.round(48 * k)); t.setPadding(Math.round(side * k), 0, Math.round(side * k), 0);
        t.setBackground(new RippleDrawable(android.content.res.ColorStateList.valueOf(0x1f1f57c3), null, new ColorDrawable(-1)));
        t.setOnClickListener(v -> Sys.host("url " + Stats.PAGE));
        return t;
    }
    private static String size(long n) { return String.format(Locale.getDefault(), n < 10 << 20 ? "%.1f MB" : "%.0f MB", n / 1048576f); }
    /** Material 3 style: a label, then one rounded card holding the rows below it. */
    private LinearLayout cur;
    private void section(LinearLayout l, String s) {
        TextView t = text(s, 14, Browse.BLUE, "sans-serif-medium"); t.setPadding(dp(28), dp(20), dp(28), dp(8)); l.addView(t);
        GradientDrawable g = new GradientDrawable(); g.setColor(Browse.LIGHT); g.setCornerRadius(dp(24));
        cur = new LinearLayout(this); cur.setOrientation(LinearLayout.VERTICAL); cur.setBackground(g); cur.setPadding(0, dp(6), 0, dp(6));
        LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(-1, -2); p.setMargins(dp(12), 0, dp(12), 0);
        l.addView(cur, p);
    }
    private interface Is { boolean on(); }
    /** A line to tap: a circle for one of several, a square for on and off. */
    private void row(LinearLayout l, String name, String about, boolean one, Is is, Runnable set) {
        LinearLayout r = new LinearLayout(this);
        r.setGravity(Gravity.CENTER_VERTICAL); r.setPadding(dp(20), dp(10), dp(20), dp(10));
        r.setBackground(new RippleDrawable(ColorStateList.valueOf(0x1f1f57c3), null, new ColorDrawable(-1)));
        LinearLayout c = new LinearLayout(this);
        c.setOrientation(LinearLayout.VERTICAL);
        c.addView(text(name, 16, Browse.INK, "sans-serif"));
        c.addView(text(about, 13, 0xff5b6b8a, "sans-serif"));
        r.addView(c, new LinearLayout.LayoutParams(0, -2, 1));
        View m = new View(this) {
            final Paint p = new Paint(1);
            @Override protected void onDraw(Canvas g) {
                float x = getWidth() / 2f, y = getHeight() / 2f, k = dp(9), w = dp(2);
                boolean on = is.on();
                p.setColor(on ? Browse.BLUE : 0xff8a99b5);
                p.setStyle(on && !one ? Paint.Style.FILL : Paint.Style.STROKE); p.setStrokeWidth(w);
                if (one) g.drawCircle(x, y, k, p); else g.drawRoundRect(x - k, y - k, x + k, y + k, dp(3), dp(3), p);
                p.setStyle(Paint.Style.FILL);
                if (on && one) g.drawCircle(x, y, k * .55f, p);
                if (on && !one) { p.setColor(-1); p.setStyle(Paint.Style.STROKE); g.drawLines(new float[] { x - k * .5f, y, x - k * .1f, y + k * .4f, x - k * .1f, y + k * .4f, x + k * .55f, y - k * .4f }, p); }
            }
        };
        // a line that leads somewhere has nothing to mark
        if (is != null) { marks.add(m::invalidate); r.addView(m, new LinearLayout.LayoutParams(dp(40), dp(40))); }
        r.setContentDescription(name);
        r.setOnClickListener(v -> { set.run(); for (Runnable q : marks) q.run(); });
        (cur != null ? cur : l).addView(r);
    }

    /** Something that moves all the time at the same speed: whoever looks at it sees the difference. */
    private class Track extends View implements Choreographer.FrameCallback {
        final Paint p = new Paint(1);
        long at;
        Track() { super(Setup.this); }
        @Override protected void onAttachedToWindow() { super.onAttachedToWindow(); Choreographer.getInstance().postFrameCallback(this); }
        @Override protected void onDetachedFromWindow() { super.onDetachedFromWindow(); Choreographer.getInstance().removeFrameCallback(this); }
        @Override protected void onWindowVisibilityChanged(int v) { super.onWindowVisibilityChanged(v); Choreographer.getInstance().removeFrameCallback(this); if (v == VISIBLE) Choreographer.getInstance().postFrameCallback(this); }
        @Override public void doFrame(long t) { at = t; invalidate(); if (getWindowVisibility() == VISIBLE) Choreographer.getInstance().postFrameCallback(this); }
        @Override protected void onDraw(Canvas c) {
            float l = dp(20), w = getWidth() - 2 * l, y = getHeight() / 2f, r = dp(11), way = w - 2 * r;
            p.setColor(0xffe4edfc); c.drawRoundRect(l, y - r, l + w, y + r, r, r, p);
            // there and back in four seconds
            float k = at / 1000000 % 4000 / 2000f, x = l + r + way * (k < 1 ? k : 2 - k);
            p.setColor(Browse.BLUE); c.drawCircle(x, y, r, p);
        }
    }
}
