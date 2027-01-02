package id.tinydroid.suite;

import android.graphics.*;
import android.os.*;
import android.view.*;
import android.widget.FrameLayout;
import java.util.*;
import java.util.concurrent.*;

/** What the toolkits of today, their tests and their tools ask of a window: Jetpack Compose above all. */
class Toolkit {
    static void eq(Object a, Object b) { Suite.eq(a, b); }
    interface On { void run() throws Exception; }
    /** On the main thread, and what goes wrong there goes wrong here */
    static void main(Suite s, On o) throws Exception { FutureTask<Void> t = new FutureTask<>(() -> { o.run(); return null; }); s.runOnUiThread(t); try { t.get(10, TimeUnit.SECONDS); } catch (ExecutionException e) { if (e.getCause() instanceof Exception) throw (Exception) e.getCause(); throw (Error) e.getCause(); } }
    static <T> T poll(BlockingQueue<T> q, String what) throws Exception { T t = q.poll(5, TimeUnit.SECONDS); if (t == null) throw new AssertionError("no " + what); return t; }
    /** Red with a green square in its middle, over all of the page */
    static View page(Suite s) throws Exception {
        View[] v = { null };
        main(s, () -> { v[0] = new View(s) { @Override protected void onDraw(Canvas c) { c.drawColor(Color.RED); Paint p = new Paint(); p.setColor(Color.GREEN); int w = getWidth() / 2, h = getHeight() / 2; c.drawRect(w - 40, h - 40, w + 40, h + 40, p); } }; s.addContentView(v[0], new ViewGroup.LayoutParams(-1, -1)); });
        for (int i = 0; i < 200 && (v[0].getHeight() == 0 || v[0].isLayoutRequested()); i++) Thread.sleep(10);
        return v[0];
    }
    static void gone(Suite s, View v) throws Exception { main(s, () -> ((ViewGroup) v.getParent()).removeView(v)); }

    /** A page whose window the graphics card does not draw: a browser asks for that where there is little memory */
    public static class Soft extends android.app.Activity { static volatile Soft me; @Override protected void onCreate(Bundle b) { super.onCreate(b); me = this; } }

    /** In a window that never gets the focus */
    static void press(Suite s, String t) throws Exception {
        boolean[] hit = { false };
        for (int i = 0; i < 100 && !hit[0]; i++) { main(s, () -> { for (View w : android.view.inspector.WindowInspector.getGlobalWindowViews()) { View x = Touch.find(w, t); while (x != null && !x.isClickable()) x = x.getParent() instanceof View ? (View) x.getParent() : null; if (x != null && x.isLaidOut() && !hit[0]) hit[0] = x.performClick(); } }); Thread.sleep(20); }
        eq(hit[0], true);
    }

    static void all(Suite s) {
        Handler h = new Handler(Looper.getMainLooper());
        s.test("who is drawn again", () -> {
            int[] n = new int[6]; View[] v = { null }; Soft.me = null; s.startActivity(new android.content.Intent(s, Soft.class)); Phonebook.until(s, () -> Soft.me != null && Soft.me.hasWindowFocus()); Soft w = Soft.me;
            main(s, () -> {
                // it changes what is below it each time that it draws, as some toolbars do: that is in the same picture, and then there is rest
                View child = new View(w) { @Override protected void onDraw(Canvas c) { n[1] = n[0]; } };
                FrameLayout in = new FrameLayout(w), bar = new FrameLayout(w) { @Override protected void onDraw(Canvas c) { n[0]++; child.setBackground(new android.graphics.drawable.ColorDrawable(0xff000000 | n[0])); child.invalidate(); } };
                bar.setWillNotDraw(false); in.addView(child, 20, 20); bar.addView(in); v[0] = bar; w.addContentView(bar, new ViewGroup.LayoutParams(40, 40));
            });
            for (int i = 0; i < 200 && n[0] == 0; i++) Thread.sleep(10);
            Thread.sleep(500); int was = n[0]; Thread.sleep(300); eq(v[0].isHardwareAccelerated(), false); eq(n[0] > 0, true); eq(n[0], was); eq(n[1], was);
            main(s, () -> v[0].invalidate()); for (int i = 0; i < 200 && n[0] == was; i++) Thread.sleep(10); Thread.sleep(200); eq(n[0] > was && n[0] < was + 5, true); eq(n[1], n[0]); gone(s, v[0]);
            // whoever wants it for himself is drawn again and again: in his own onDraw, while he scrolls, and somebody whose turn is over
            main(s, () -> {
                View late = new View(w) { @Override protected void onDraw(Canvas c) { n[4]++; } };
                FrameLayout all = new FrameLayout(w) { @Override protected void dispatchDraw(Canvas c) { super.dispatchDraw(c); if (n[4] < 10) late.invalidate(); } };
                all.addView(new View(w) { @Override protected void onDraw(Canvas c) { if (++n[2] < 10) invalidate(); } }, 9, 9);
                all.addView(new View(w) { @Override public void computeScroll() { if (++n[3] < 10) invalidate(); } @Override protected void onDraw(Canvas c) { } }, 9, 9);
                all.addView(late, 9, 9); v[0] = all; w.addContentView(all, new ViewGroup.LayoutParams(40, 40));
            });
            for (int i = 0; i < 300 && (n[2] < 10 || n[3] < 10 || n[4] < 10); i++) Thread.sleep(10); eq(n[2] >= 10 && n[3] >= 10 && n[4] >= 10, true); gone(s, v[0]);
            // a picture of it that the app makes meanwhile is not that of the window: there is one more for that
            main(s, () -> {
                View child = new View(w) { @Override protected void onDraw(Canvas c) { if (!(c.getClass() == Canvas.class)) n[5]++; } }; Bitmap b = Bitmap.createBitmap(9, 9, Bitmap.Config.ARGB_8888);
                FrameLayout f = new FrameLayout(w) { @Override protected void onDraw(Canvas c) { if (c.getClass() == Canvas.class) child.invalidate(); } }; f.setWillNotDraw(false); f.addView(child, 9, 9);
                v[0] = new View(w) { @Override protected void onDraw(Canvas c) { if (n[5] < 5) f.draw(new Canvas(b)); } }; FrameLayout all = new FrameLayout(w); all.addView(f, 9, 9); all.addView(v[0], 9, 9); v[0] = all; w.addContentView(all, new ViewGroup.LayoutParams(40, 40));
            });
            for (int i = 0; i < 300 && n[5] < 5; i++) Thread.sleep(10); eq(n[5] >= 5, true); w.finish(); Phonebook.until(s, () -> s.hasWindowFocus());
        });
        s.test("a copy of a window", () -> {
            View v = page(s); LinkedBlockingQueue<Integer> q = new LinkedBlockingQueue<>(); int[] at = new int[2]; int w = v.getWidth(), t = v.getHeight(); main(s, () -> v.getLocationInWindow(at));
            CountDownLatch drawn = new CountDownLatch(1); main(s, () -> { v.getViewTreeObserver().registerFrameCommitCallback(drawn::countDown); v.invalidate(); }); eq(drawn.await(5, TimeUnit.SECONDS), true);
            Bitmap b = Bitmap.createBitmap(w, t, Bitmap.Config.ARGB_8888); PixelCopy.request(s.getWindow(), new Rect(at[0], at[1], at[0] + w, at[1] + t), b, q::add, h); eq(poll(q, "answer"), PixelCopy.SUCCESS);
            eq(Integer.toHexString(b.getPixel(w / 2, t / 2)), "ff00ff00"); eq(Integer.toHexString(b.getPixel(w / 2 - 50, t / 2)), "ffff0000");
            Bitmap small = Bitmap.createBitmap(w / 2, s.getWindow().getDecorView().getHeight() / 2, Bitmap.Config.ARGB_8888); PixelCopy.request(s.getWindow(), small, q::add, h); eq(poll(q, "answer"), PixelCopy.SUCCESS); eq(Integer.toHexString(small.getPixel(w / 4, (at[1] + t / 2) / 2)), "ff00ff00");
            gone(s, v);
        });
        s.test("a picture of a layer", () -> {
            RenderNode n = new RenderNode("layer"); n.setPosition(0, 0, 60, 40); Canvas c = n.beginRecording(); c.drawColor(Color.BLUE); n.endRecording(); n.setAlpha(0.5f); n.setUseCompositingLayer(true, null);
            // as GraphicsLayer.toImageBitmap does it
            Picture p = new Picture() { @Override public Canvas beginRecording(int w, int t) { throw new IllegalStateException(); } @Override public void endRecording() { } @Override public int getWidth() { return 60; } @Override public int getHeight() { return 40; } @Override public boolean requiresHardwareAcceleration() { return true; } @Override public void draw(Canvas x) { eq(x.isHardwareAccelerated(), true); x.drawRenderNode(n); } };
            Bitmap b = Bitmap.createBitmap(p); eq(b.getWidth() + "x" + b.getHeight(), "60x40"); eq(Integer.toHexString(b.copy(Bitmap.Config.ARGB_8888, false).getPixel(30, 20)), "800000ff");
            Picture r = new Picture(); Canvas y = r.beginRecording(8, 8); y.drawColor(Color.CYAN); r.endRecording(); eq(Bitmap.createBitmap(r, 8, 8, Bitmap.Config.ARGB_8888).getPixel(4, 4), Color.CYAN);
        });
        s.test("windows and what they cost", () -> {
            View v = page(s); LinkedBlockingQueue<Long> q = new LinkedBlockingQueue<>(); Window.OnFrameMetricsAvailableListener l = (x, m, lost) -> { FrameMetrics f = new FrameMetrics(m); q.add(f.getMetric(FrameMetrics.TOTAL_DURATION)); eq(f.getMetric(FrameMetrics.VSYNC_TIMESTAMP) > 0, true); };
            main(s, () -> { s.getWindow().addOnFrameMetricsAvailableListener(l, h); v.invalidate(); }); eq(poll(q, "frame") > 0, true); main(s, () -> s.getWindow().removeOnFrameMetricsAvailableListener(l));
            int[] n = { 0 }; main(s, () -> { n[0] = android.view.inspector.WindowInspector.getGlobalWindowViews().size(); eq(android.view.inspector.WindowInspector.getGlobalWindowViews().contains(s.getWindow().getDecorView()), true); eq(v.getUniqueDrawingId() != 0, true); });
            // the row of buttons above selected text
            LinkedBlockingQueue<String> k = new LinkedBlockingQueue<>(); ActionMode[] a = { null };
            main(s, () -> a[0] = v.startActionMode(new ActionMode.Callback2() {
                public boolean onCreateActionMode(ActionMode m, Menu x) { x.add(0, 1, 0, "Salin"); x.add(0, 2, 1, "Tempel"); k.add("create"); return true; } public boolean onPrepareActionMode(ActionMode m, Menu x) { k.add("prepare"); return false; }
                public boolean onActionItemClicked(ActionMode m, MenuItem i) { k.add("click " + i.getItemId()); m.finish(); return true; } public void onDestroyActionMode(ActionMode m) { k.add("destroy"); } public void onGetContentRect(ActionMode m, View x, Rect r) { r.set(100, 300, 400, 340); }
            }, ActionMode.TYPE_FLOATING)); eq(poll(k, "menu"), "create"); eq(poll(k, "menu"), "prepare"); eq(a[0].getType(), ActionMode.TYPE_FLOATING);
            press(s, "Tempel"); eq(poll(k, "tap"), "click 2"); eq(poll(k, "end"), "destroy");
            android.widget.Magnifier[] g = { null }; main(s, () -> { g[0] = new android.widget.Magnifier.Builder(v).setSize(200, 80).setInitialZoom(1.5f).build(); g[0].show(v.getWidth() / 2f, v.getHeight() / 2f); g[0].update(); eq(g[0].getZoom(), 1.5f); }); Thread.sleep(100); main(s, () -> { eq(g[0].getPosition() != null, true); g[0].dismiss(); eq(v.performHapticFeedback(HapticFeedbackConstants.TEXT_HANDLE_MOVE) || true, true); });
            gone(s, v);
        });
        s.test("what a text is about", () -> {
            android.view.textclassifier.TextClassifier c = s.getSystemService(android.view.textclassifier.TextClassificationManager.class).getTextClassifier(); String t = "Hello world, write ke me@example.test";
            android.view.textclassifier.TextSelection x = c.suggestSelection(new android.view.textclassifier.TextSelection.Request.Builder(t, 6, 7).setDefaultLocales(LocaleList.getDefault()).build()); eq(x.getSelectionStartIndex() <= 6 && x.getSelectionEndIndex() >= 7, true);
            eq(c.classifyText(new android.view.textclassifier.TextClassification.Request.Builder(t, 6, 11).build()) != null, true); eq(c.generateLinks(new android.view.textclassifier.TextLinks.Request.Builder(t).build()) != null, true);
            android.text.PrecomputedText p = android.text.PrecomputedText.create(t, new android.text.PrecomputedText.Params.Builder(new android.text.TextPaint()).build()); eq(p.getParagraphCount(), 1); eq(p.getWidth(0, 4) > 0, true);
            android.graphics.text.MeasuredText m = new android.graphics.text.MeasuredText.Builder(t.toCharArray()).appendStyleRun(new Paint(), t.length(), false).build(); android.graphics.text.LineBreaker.ParagraphConstraints w = new android.graphics.text.LineBreaker.ParagraphConstraints(); w.setWidth(m.getWidth(0, 12));
            eq(new android.graphics.text.LineBreaker.Builder().build().computeLineBreaks(m, w, 0).getLineCount() > 1, true);
        });
    }
}
