package tinydroid;

import android.content.Context;
import android.content.res.ColorStateList;
import android.graphics.*;
import android.graphics.drawable.*;
import android.os.Handler;
import android.view.*;
import android.widget.*;
import java.util.*;

import static tinydroid.Sys.tr;

/**
 * A layer over the app in front, in which somebody says what the keys do there: one has to see a game to say where a finger goes. The app goes on below it and keeps the focus. The keys come here
 * meanwhile (core/src/keymap.rs), and a click is a place for the key that was pressed.
 */
final class KeyEditor {
    private static KeyEditor now;
    /** Ctrl+Shift+F9: it opens, or it is done. Called by the runtime. */
    static void toggle(String s) {
        Quick.shut();
        if (now != null) now.done();
        else if (Pm.get().home()) Sys.host("toast 5000 " + tr("Open a game first, then press Ctrl+Shift+F9."));
        // (an app that has just begun may have nothing yet above which it could lie)
        else if (Wm.get().focus == null) soon(100);
        else now = new KeyEditor();
    }
    static void shut() { if (now != null) now.done(); }
    /** A key, while it is open. Called by the runtime. */
    static void pressed(String k) { if (now != null) now.key(Integer.parseInt(k)); }
    /** As soon as the app has a window; it is asked so many times */
    static void soon(int times) { new Handler(Boot.looper).postDelayed(() -> { if (now != null) return; if (Wm.get().focus != null) toggle(""); else if (times > 1) soon(times - 1); }, 200); }

    private final Context c = new ContextThemeWrapper(Boot.thread.getApplication(), android.R.style.Theme_DeviceDefault_Light);
    private final WindowManager w = c.getSystemService(WindowManager.class);
    private final Keymap map = new Keymap(Pm.get().app.packageName);
    private final FrameLayout all = new FrameLayout(c);
    private final LinearLayout bar = new LinearLayout(c), buttons = new LinearLayout(c);
    private final TextView hint = new TextView(c);
    private final Paint p = new Paint(Paint.ANTI_ALIAS_FLAG);
    /** What comes next: a key, the place that it touches, that of a stick, a key that is to be another one, which one that is, the answer to a question */
    private static final int KEY = 0, PLACE = 1, STICK = 2, FROM = 3, TO = 4, ANSWER = 5;
    private int step, key, turn;
    /** The keys of a stick: up, left, down, right */
    private int[] four;
    /** Where the finger came down that clicks or drags here, and where it is */
    private float x0, y0, x, y;
    private boolean drags;
    private int dp(float v) { return Math.round(v * c.getResources().getDisplayMetrics().density); }

    private final View board = new View(c) {
        @Override public boolean onTouchEvent(MotionEvent e) {
            int a = e.getActionMasked();
            x = e.getX(); y = e.getY();
            if (a == MotionEvent.ACTION_DOWN) { x0 = x; y0 = y; }
            drags = a == MotionEvent.ACTION_DOWN || a == MotionEvent.ACTION_MOVE;
            if (a == MotionEvent.ACTION_UP) clicked();
            invalidate();
            return true;
        }
        @Override protected void onDraw(Canvas g) {
            g.drawColor(0x66000000);
            for (Keymap.Entry e : map.all) show(g, e);
            if (drags && (step == PLACE || step == STICK)) show(g, made());
        }
    };

    private KeyEditor() {
        Sys.host("keys edit");
        // whoever writes text in the app goes on with that afterwards
        Misc.Ime.away(true);
        all.addView(board, new FrameLayout.LayoutParams(-1, -1));
        GradientDrawable g = new GradientDrawable(); g.setColor(Color.WHITE); g.setCornerRadius(dp(14));
        bar.setOrientation(LinearLayout.VERTICAL); bar.setBackground(g); bar.setElevation(dp(6)); bar.setPadding(dp(8), dp(12), dp(8), dp(4));
        // what lies below it is not meant by a click on it
        bar.setClickable(true);
        hint.setTextSize(15); hint.setTextColor(Browse.INK); hint.setMinLines(2); hint.setPadding(dp(10), 0, dp(10), dp(2));
        LinearLayout.LayoutParams e = new LinearLayout.LayoutParams(-2, -2); e.gravity = Gravity.END;
        // (as wide as that for every text, so that the buttons stay where they are)
        bar.addView(hint, new LinearLayout.LayoutParams(dp(310), -2)); bar.addView(buttons, e);
        FrameLayout.LayoutParams l = new FrameLayout.LayoutParams(-2, -2, Gravity.TOP | Gravity.CENTER_HORIZONTAL); l.topMargin = dp(32); l.bottomMargin = dp(12);
        all.addView(bar, l);
        begin();
        WindowManager.LayoutParams a = new WindowManager.LayoutParams(-1, -1, WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY, WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN | WindowManager.LayoutParams.FLAG_LAYOUT_NO_LIMITS | WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE, PixelFormat.TRANSLUCENT);
        a.setTitle("KeyEditor");
        w.addView(all, a);
    }
    private void done() {
        now = null;
        w.removeView(all);
        Misc.Ime.away(false);
        Sys.host("keys");
    }

    /** Every change is kept at once, because the app may end at any moment. Whoever changes a map wants it to count. */
    private void save() { map.on = true; map.write(); }

    // ---- what is asked, one thing after the other ----
    private void begin() { step = KEY; say(map.all.isEmpty() ? tr("Press a key or a gamepad button.") : tr("Press a key or a gamepad button, or click a circle to delete it.")); }
    private void say(String s) {
        buttons.removeAllViews();
        button(tr("Stick"), this::stick);
        button(tr("Another key"), () -> { if (step == PLACE) other(key); else { step = FROM; say(tr("Press the key that is to be another one.")); } });
        // what lies below the bar can be clicked when it is at the other edge
        button("↕", () -> { FrameLayout.LayoutParams l = (FrameLayout.LayoutParams) bar.getLayoutParams(); l.gravity ^= Gravity.TOP ^ Gravity.BOTTOM; bar.setLayoutParams(l); });
        button(tr("Done"), this::done);
        hint.setText(s); board.invalidate();
    }
    private void ask(String s, String yes, Runnable r) {
        step = ANSWER;
        buttons.removeAllViews();
        button(tr("Cancel"), this::begin);
        button(yes, () -> { r.run(); begin(); });
        hint.setText(s); board.invalidate();
    }
    private void button(String s, Runnable r) {
        TextView t = new TextView(c);
        t.setText(s); t.setTextSize(s.length() == 1 ? 20 : 14); t.setTextColor(Browse.BLUE); t.setTypeface(Typeface.create("sans-serif-medium", 0)); t.setPadding(dp(10), dp(10), dp(10), dp(10));
        t.setBackground(new RippleDrawable(ColorStateList.valueOf(0x1f1f57c3), null, new ColorDrawable(-1)));
        t.setOnClickListener(v -> r.run());
        buttons.addView(t);
    }
    private void key(int k) {
        // Esc goes back one step, and is done if there is none
        if (k == KeyEvent.KEYCODE_BACK) { if (step == KEY) done(); else begin(); return; }
        if (step == KEY || step == PLACE) { key = k; step = PLACE; say(tr("{0}: click the place that it touches, or drag for a swipe.", Keymap.name(k))); }
        else if (step == STICK) { four[turn++ % 4] = k; sticks(); }
        else if (step == FROM) other(k);
        else if (step == TO && !Keymap.pad(k) && k != key) add(new Keymap.Entry("key", new int[] { key, k }));
    }
    private void other(int k) { key = k; step = TO; say(tr("{0}: press the key that the app gets instead.", Keymap.name(k))); }
    private void stick() {
        boolean arrows = step == PLACE && key >= KeyEvent.KEYCODE_DPAD_UP && key <= KeyEvent.KEYCODE_DPAD_RIGHT;
        four = arrows ? new int[] { KeyEvent.KEYCODE_DPAD_UP, KeyEvent.KEYCODE_DPAD_LEFT, KeyEvent.KEYCODE_DPAD_DOWN, KeyEvent.KEYCODE_DPAD_RIGHT } : new int[] { KeyEvent.KEYCODE_W, KeyEvent.KEYCODE_A, KeyEvent.KEYCODE_S, KeyEvent.KEYCODE_D };
        if (step == PLACE && key >= 812 && key < 820) {
            int up = key < 816 ? 812 : 816;
            four = new int[] { up, up + 2, up + 1, up + 3 };
        }
        turn = 0; step = STICK; sticks();
    }
    private void sticks() { say(tr("{0}: click the center of the stick, or drag from there to its edge. For other keys, press the ones for up, left, down and right.", new Keymap.Entry("stick", four).name())); }
    /** What a click or a drag says: a place, a swipe or a stick */
    private Keymap.Entry made() {
        float w = board.getWidth(), h = board.getHeight(), far = (float) Math.hypot(x - x0, y - y0);
        boolean click = far < dp(12);
        if (step == STICK) return new Keymap.Entry("stick", four.clone(), x0 / w, y0 / h, click ? 0.15f : far / Math.min(w, h));
        return click ? new Keymap.Entry("tap", new int[] { key }, x0 / w, y0 / h) : new Keymap.Entry("swipe", new int[] { key }, x0 / w, y0 / h, x / w, y / h);
    }
    private void clicked() {
        if (step == PLACE || step == STICK) { add(made()); return; }
        if (step != KEY) return;
        // what is small may lie within a big one, and of two at the same place one sees the last
        Keymap.Entry hit = null;
        for (Keymap.Entry e : map.all) if (box(e).contains(x0, y0) && (hit == null || box(e).width() <= box(hit).width())) hit = e;
        if (hit == null) return;
        Keymap.Entry e = hit;
        ask(tr("Delete {0}?", e.name()), tr("Delete"), () -> { map.all.remove(e); save(); });
    }
    /** A key does one thing only. */
    private void add(Keymap.Entry n) {
        ArrayList<Keymap.Entry> old = new ArrayList<>();
        for (Keymap.Entry e : map.all) if (e.meets(n) != 0) old.add(e);
        Runnable r = () -> { map.all.removeAll(old); map.all.add(n); save(); };
        if (old.isEmpty()) { r.run(); begin(); } else ask(tr("{0} is used already. Replace it?", Keymap.name(old.get(0).meets(n))), tr("Replace"), r);
    }

    // ---- what one sees of the map ----
    /** Where an entry is. Keys that are other keys have no place: they stand at the left edge, one below the other. */
    private RectF box(Keymap.Entry e) {
        float w = board.getWidth(), h = board.getHeight(), r = dp(20);
        if (e.is("key")) {
            int n = 0, rows = Math.max(1, (int) (h * 0.65f / dp(42)));
            for (Keymap.Entry o : map.all) { if (o == e) break; if (o.is("key")) n++; }
            float l = dp(8) + n / rows * dp(124), t = h * 0.3f + n % rows * dp(42);
            return new RectF(l, t, l + dp(116), t + dp(34));
        }
        if (e.is("stick")) r = Math.max(r, e.at[2] * Math.min(w, h));
        return new RectF(e.at[0] * w - r, e.at[1] * h - r, e.at[0] * w + r, e.at[1] * h + r);
    }
    private void show(Canvas g, Keymap.Entry e) {
        RectF b = box(e);
        float cx = b.centerX(), cy = b.centerY(), r = b.width() / 2;
        if (e.is("key")) { shape(g, Browse.BLUE, () -> g.drawRoundRect(b, dp(17), dp(17), p)); word(g, cx, cy, e.name(), b.width() - dp(16)); return; }
        if (e.is("stick")) {
            shape(g, 0x401f57c3, () -> g.drawCircle(cx, cy, r, p));
            float[] dx = { 0, -r, 0, r }, dy = { -r, 0, r, 0 };
            for (int i = 0; i < 4; i++) circle(g, cx + dx[i], cy + dy[i], Keymap.name(e.keys[i]));
            return;
        }
        if (e.is("swipe")) {
            float ex = e.at[2] * board.getWidth(), ey = e.at[3] * board.getHeight(), a = dp(14), t = (float) Math.atan2(ey - cy, ex - cx);
            p.setStyle(Paint.Style.STROKE); p.setStrokeWidth(dp(4)); p.setStrokeCap(Paint.Cap.ROUND); p.setColor(-1);
            g.drawLine(cx, cy, ex, ey, p);
            for (float s : new float[] { 2.6f, -2.6f }) g.drawLine(ex, ey, ex + a * (float) Math.cos(t + s), ey + a * (float) Math.sin(t + s), p);
        }
        circle(g, cx, cy, Keymap.name(e.keys[0]));
    }
    private void circle(Canvas g, float x, float y, String s) { shape(g, Browse.BLUE, () -> g.drawCircle(x, y, dp(20), p)); word(g, x, y, s, dp(32)); }
    /** Filled, with a white edge */
    private void shape(Canvas g, int color, Runnable r) {
        p.setStyle(Paint.Style.FILL); p.setColor(color); r.run();
        p.setStyle(Paint.Style.STROKE); p.setStrokeWidth(dp(2)); p.setColor(-1); r.run();
    }
    /** A name that is too long for its place gets smaller. (An arrow is small to begin with.) */
    private void word(Canvas g, float x, float y, String s, float room) {
        p.setStyle(Paint.Style.FILL); p.setTypeface(Typeface.create("sans-serif-medium", 0)); p.setTextAlign(Paint.Align.CENTER); p.setTextSize(dp(s.length() == 1 && s.charAt(0) > 0x2000 ? 26 : 16));
        float n = p.measureText(s);
        if (n > room) p.setTextSize(p.getTextSize() * room / n);
        g.drawText(s, x, y - (p.ascent() + p.descent()) / 2, p);
    }
}
