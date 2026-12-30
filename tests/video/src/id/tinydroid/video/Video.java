package id.tinydroid.video;
import android.app.Activity;
import android.content.Context;
import android.graphics.*;
import android.os.*;
import android.util.Log;
import android.view.*;
import android.widget.*;
import java.util.*;
/** Feeds with videos, as apps for short videos have them. What is seen best plays with its sound, the one after it is made ready,
 *  all others are closed. The clips are made by tests/perf/video.sh. Extras: "scene" 0: a list of cards, 1: pages as high as the screen; "way" exo, surface
 *  (the same into a SurfaceView), simple (MediaPlayer); "clip": only those whose names begin with one of its letters; "load": a photo between two cards, and so many
 *  MB of Java objects as big apps have them, half of them never needed again (Load) */
public class Video extends Activity {
    static final Handler main = new Handler(Looper.getMainLooper());
    static boolean surface; boolean simple, pages; List<String> clips = new ArrayList<>(); final Stat all = new Stat(); final Map<String, Stat> each = new TreeMap<>();
    final Map<Integer, Cell> cells = new HashMap<>(); int now = -1; boolean front;
    /** When a picture has to leave so that it is seen at the beat of the screen that is nearest: VideoFrameReleaseHelper of ExoPlayer */
    static volatile long beat, every;
    static long beat(long ns) { if (every == 0) return ns; long k = Math.floorDiv(ns - beat + every / 2, every); return beat + k * every - every * 8 / 10; }
    final Choreographer.FrameCallback sample = new Choreographer.FrameCallback() { public void doFrame(long t) { beat = t; Choreographer.getInstance().postFrameCallbackDelayed(this, 500); } };
    int mb; Load load;
    static void say(String s) { Log.i("Video", s); }
    String extra(String k, String d) { String s = getIntent().getStringExtra(k); return s == null ? d : s; }
    @Override protected void onCreate(Bundle b) {
        super.onCreate(b);
        String how = extra("way", "exo"); simple = how.equals("simple"); surface = how.equals("surface"); pages = extra("scene", "0").equals("1");
        try { for (String s : getAssets().list("")) if (s.endsWith(".mp4") && (extra("clip", "").isEmpty() || extra("clip", "").indexOf(s.charAt(0)) >= 0)) clips.add(s); } catch (java.io.IOException e) { }
        getWindow().setStatusBarColor(0xff000000); every = (long) (1e9 / getWindowManager().getDefaultDisplay().getRefreshRate()); Choreographer.getInstance().postFrameCallback(sample);
        mb = Integer.parseInt(extra("load", "0")); if (mb > 0) load = new Load(mb);
        if (pages) setContentView(new Pager(this)); else { ListView l = new ListView(this); l.setBackgroundColor(0xfff0f2f5); l.setDividerHeight(16); l.setAdapter(new Cards()); l.setOnScrollListener(new AbsListView.OnScrollListener() { public void onScrollStateChanged(AbsListView v, int s) { } public void onScroll(AbsListView v, int a, int n, int t) { pick(v); } }); setContentView(l); }
        main.postDelayed(new Runnable() { public void run() { look(); main.postDelayed(this, 700); } }, 1500);
        main.postDelayed(new Runnable() { public void run() { report("so far"); main.postDelayed(this, 10000); } }, 10000);
    }
    /** Something else is in front, and the surfaces are gone meanwhile. */
    public static class Above extends Activity { @Override protected void onCreate(Bundle b) { super.onCreate(b); View v = new View(this); v.setBackgroundColor(0xff305080); setContentView(v); } }
    @Override public boolean onKeyDown(int k, KeyEvent e) { if (k != KeyEvent.KEYCODE_MENU) return super.onKeyDown(k, e); startActivity(new android.content.Intent(this, Above.class)); return true; }
    @Override protected void onStart() { super.onStart(); front = true; int n = now; now = -1; if (n >= 0) choose(n); }
    @Override protected void onStop() { super.onStop(); front = false; for (Cell c : cells.values()) c.close(); report("stopped"); }
    void report(String s) { Stat t = new Stat(); t.add(all); for (Cell c : cells.values()) if (c.clip != null) { Stat q = c.clip.st; t.add(q); if (c.clip.ran != 0) { double d = (System.nanoTime() - c.clip.ran) / 1e9; t.ran++; t.secs += d; t.due += d * c.clip.fps; } } say(s + ": " + t); if (s.equals("stopped")) for (Map.Entry<String, Stat> e : each.entrySet()) say(e.getKey() + ": " + e.getValue()); }
    /** The card whose video is nearest to the middle */
    void pick(ViewGroup v) { int best = -1, far = Integer.MAX_VALUE; for (int i = 0; i < v.getChildCount(); i++) { View k = v.getChildAt(i); if (!(k.getTag() instanceof Cell)) continue; Cell c = (Cell) k.getTag(); int d = Math.abs((k.getTop() + k.getBottom()) / 2 - v.getHeight() / 2); if (d < far) { far = d; best = c.at; } } if (best >= 0) choose(best); }
    void choose(int n) {
        if (n == now) return;
        now = n; if (!front) return;
        for (Cell c : new ArrayList<>(cells.values())) { if (c.at == n) c.want(true); else if (c.at == n + 1) c.want(false); else c.close(); }
    }
    /** The number of a picture stands in its first line: a white field, eight bits, a red field. The lower left corner is blue. */
    void look() { Cell c = cells.get(now); if (c != null) c.look(); }
    static boolean like(int a, int b) { return Math.abs(Color.red(a) - Color.red(b)) < 70 && Math.abs(Color.green(a) - Color.green(b)) < 70 && Math.abs(Color.blue(a) - Color.blue(b)) < 70; }

    final class Cell extends FrameLayout implements TextureView.SurfaceTextureListener, SurfaceHolder.Callback {
        int at = -1; Clip clip; Surface s; TextureView tv; SurfaceView sv; final TextView text; long last = -1; float ratio = 1;
        Cell(Context c) {
            super(c); setTag(this); setBackgroundColor(0xff101418);
            if (surface) { sv = new SurfaceView(c); sv.getHolder().addCallback(this); addView(sv, -1, -1); } else { tv = new TextureView(c); tv.setSurfaceTextureListener(this); addView(tv, -1, -1); }
            text = new TextView(c); text.setTextColor(-1); text.setPadding(20, 20, 20, 20); addView(text, new LayoutParams(-1, -2, Gravity.BOTTOM));
        }
        @Override protected void onMeasure(int w, int h) { if (!pages) h = MeasureSpec.makeMeasureSpec((int) (MeasureSpec.getSize(w) * Math.min(ratio, 1.25f)), MeasureSpec.EXACTLY); super.onMeasure(w, h); }
        void bind(int n) { if (at == n) return; close(); if (at >= 0) cells.remove(at); at = n; cells.put(n, this); String s = clips.get(n % clips.size()); String[] p = s.split("[-.]"); ratio = Float.parseFloat(p[2]) / Float.parseFloat(p[1]); text.setText(n + ": " + s + "\nSomebody and others like this"); if (now >= 0 && n == now) want(true); else if (n == now + 1) want(false); requestLayout(); }
        void want(boolean play) {
            if (!front) return;
            if (clip == null) try { String n = clips.get(at % clips.size()); clip = simple ? new Clip.Simple(n, getAssets().openFd(n)) : new Clip.Exo(n, getAssets().openFd(n)); last = -1; if (s != null) clip.surface(s); } catch (java.io.IOException e) { say("FATAL " + e); return; }
            if (play != (clip.ran != 0)) clip.play(play);
        }
        void close() { if (clip == null) return; clip.close(); Stat t = clip.st; all.add(t); if (t.ran != 0 || t.errors != 0) each.computeIfAbsent(clip.name, k -> new Stat()).add(t); clip = null; }
        void have(Surface n) { s = n; if (clip != null) clip.surface(n); }
        @Override public void onSurfaceTextureAvailable(SurfaceTexture t, int w, int h) { have(new Surface(t)); }
        @Override public void onSurfaceTextureSizeChanged(SurfaceTexture t, int w, int h) { }
        @Override public boolean onSurfaceTextureDestroyed(SurfaceTexture t) { Surface o = s; have(null); if (o != null) o.release(); return true; }
        @Override public void onSurfaceTextureUpdated(SurfaceTexture t) { if (clip instanceof Clip.Exo) { long us = ((Clip.Exo) clip).updated(t.getTimestamp()); if (us >= 0) last = us; } else if (clip != null) ((Clip.Simple) clip).updated(); }
        @Override public void surfaceCreated(SurfaceHolder h) { have(h.getSurface()); }
        @Override public void surfaceChanged(SurfaceHolder h, int f, int w, int hh) { }
        @Override public void surfaceDestroyed(SurfaceHolder h) { have(null); }
        final Bitmap b = Bitmap.createBitmap(100, 100, Bitmap.Config.ARGB_8888);
        void look() {
            if (clip == null || clip.ran == 0 || !clip.shown || tv == null || !tv.isAvailable()) return;
            tv.getBitmap(b); long heard = clip.heard(); Stat t = clip.st; t.looks++; int n = 0; boolean ok = like(b.getPixel(5, 2), -1) && like(b.getPixel(95, 2), 0xffff0000) && like(b.getPixel(5, 97), 0xff0000ff);
            for (int k = 0; k < 8; k++) { int p = b.getPixel(15 + 10 * k, 2); if (like(p, -1)) n |= 1 << k; else if (!like(p, 0xff000000)) ok = false; }
            if (!ok) { t.wrong++; say("WRONG picture of " + clip.name + ": corners " + Integer.toHexString(b.getPixel(5, 2)) + " " + Integer.toHexString(b.getPixel(95, 2)) + " " + Integer.toHexString(b.getPixel(5, 97)) + ", number " + n); return; }
            // the clips are shorter than 256 pictures; near the end of a round the number means the other round
            long len = Long.parseLong(clip.name.split("[-.]")[4]); double pic = n * 1000. / clip.fps, d = pic - (heard / 1000. % len); if (d > len / 2.) d -= len; if (d < -len / 2.) d += len;
            t.apart.add((float) Math.abs(d));
        }
    }
    final class Cards extends BaseAdapter {
        @Override public int getCount() { return 100000; }
        @Override public Object getItem(int i) { return i; }
        @Override public long getItemId(int i) { return i; }
        @Override public int getViewTypeCount() { return 2; }
        @Override public int getItemViewType(int i) { return mb > 0 ? i % 2 : 0; }
        @Override public View getView(int i, View v, ViewGroup p) {
            if (getItemViewType(i) == 1) { ImageView k = v == null ? new ImageView(Video.this) : (ImageView) v; k.setAdjustViewBounds(true); k.setImageBitmap(Load.photo(i)); return k; }
            Cell c = v == null ? new Cell(Video.this) : (Cell) v; c.bind(mb > 0 ? i / 2 : i); return c;
        }
    }
    /** One page after the other: the one that is seen and its two neighbours */
    final class Pager extends FrameLayout {
        final Scroller sc = new Scroller(getContext(), new android.view.animation.DecelerateInterpolator()); final Cell[] three = new Cell[3]; int page; float y0, was; VelocityTracker vt; int from;
        Pager(Context c) { super(c); setBackgroundColor(0xff000000); for (int i = 0; i < 3; i++) { three[i] = new Cell(c); addView(three[i], -1, -1); three[i].bind(i); } choose(0); }
        @Override protected void onLayout(boolean ch, int l, int t, int r, int b) { for (Cell c : three) c.layout(0, c.at * getHeight(), getWidth(), (c.at + 1) * getHeight()); }
        void settle(int p) {
            p = Math.max(0, p); page = p; int a = Math.max(0, p - 1);
            for (Cell c : three) if (c.at < a || c.at > a + 2) for (int n = a; n <= a + 2; n++) { boolean has = false; for (Cell o : three) has |= o.at == n; if (!has) { c.bind(n); c.layout(0, n * getHeight(), getWidth(), (n + 1) * getHeight()); break; } }
            choose(p); sc.startScroll(0, getScrollY(), 0, p * getHeight() - getScrollY(), 250); invalidate();
        }
        @Override public void computeScroll() { if (sc.computeScrollOffset()) { scrollTo(0, sc.getCurrY()); postInvalidateOnAnimation(); } }
        @Override public boolean onTouchEvent(MotionEvent e) {
            if (e.getAction() == 0) { vt = VelocityTracker.obtain(); y0 = e.getY(); sc.abortAnimation(); from = getScrollY(); }
            if (vt == null) return false;
            vt.addMovement(e);
            if (e.getAction() == 2) scrollTo(0, Math.max(0, from + (int) (y0 - e.getY())));
            if (e.getAction() == 1 || e.getAction() == 3) { vt.computeCurrentVelocity(1000); float v = vt.getYVelocity(); vt.recycle(); vt = null; int p = page; if (v < -300 || y0 - e.getY() > getHeight() / 2) p++; else if (v > 300 || e.getY() - y0 > getHeight() / 2) p--; settle(p); }
            return true;
        }
    }
}
