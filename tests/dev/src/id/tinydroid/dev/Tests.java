package id.tinydroid.dev;

import android.app.*;
import android.content.Intent;
import android.os.*;
import android.view.*;
import android.view.accessibility.AccessibilityNodeInfo;
import java.util.List;

/** Tests of this app, with the words of AndroidJUnitRunner: what Gradle and Android Studio read from `am instrument -r`. */
public final class Tests extends Instrumentation {
    interface Body { void run() throws Throwable; }
    private int n, bad;
    private Main m;
    private String only;
    @Override public void onCreate(Bundle b) { super.onCreate(b); only = b.getString("class", ""); start(); }
    private void test(String name, Body t) {
        if (!only.isEmpty() && !only.endsWith("#" + name)) return;
        Bundle b = new Bundle();
        b.putString("class", "id.tinydroid.dev.Tests"); b.putInt("current", ++n); b.putString("id", "AndroidJUnitRunner"); b.putInt("numtests", 6); b.putString("test", name);
        b.putString(REPORT_KEY_STREAMRESULT, n == 1 ? "\nid.tinydroid.dev.Tests:" : "");
        sendStatus(1, b);
        try { t.run(); b.putString(REPORT_KEY_STREAMRESULT, "."); sendStatus(0, b); } catch (Throwable e) { bad++; String s = android.util.Log.getStackTraceString(e); b.putString("stack", s); b.putString(REPORT_KEY_STREAMRESULT, "\nError in " + name + ":\n" + s); sendStatus(-2, b); }
    }
    private static void eq(Object a, Object b) { if (!String.valueOf(a).equals(String.valueOf(b))) throw new AssertionError("expected:<" + b + "> but was:<" + a + ">"); }
    private static void until(java.util.function.BooleanSupplier f) { for (int i = 0; i < 600 && !f.getAsBoolean(); i++) SystemClock.sleep(100); eq(f.getAsBoolean(), true); }
    private static Intent another() { return new Intent().setClassName("id.tinydroid.rel", "id.tinydroid.dev.Main").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK); }
    @Override public void onStart() {
        long t0 = SystemClock.uptimeMillis();
        // (those with another app only by name. First as a tool asks that drives it: without a screen of its own)
        if (only.endsWith("#alone")) test("alone", () -> getTargetContext().startActivity(another()));
        m = (Main) startActivitySync(new Intent(getTargetContext(), Main.class).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
        waitForIdleSync();
        UiAutomation u = getUiAutomation();
        test("tap", () -> { long t = SystemClock.uptimeMillis(); for (int a = 0; a < 2; a++) { MotionEvent e = MotionEvent.obtain(t, SystemClock.uptimeMillis(), a, 200, 200, 0); e.setSource(InputDevice.SOURCE_TOUCHSCREEN); eq(u.injectInputEvent(e, true), true); } waitForIdleSync(); eq(m.count.getText(), "pressed 1"); });
        test("tree", () -> { AccessibilityNodeInfo r = null; for (int i = 0; i < 20 && r == null; i++) { r = u.getRootInActiveWindow(); if (r == null) SystemClock.sleep(100); } List<AccessibilityNodeInfo> l = r.findAccessibilityNodeInfosByText("Press"); eq(l.isEmpty(), false); eq(l.get(0).performAction(AccessibilityNodeInfo.ACTION_CLICK), true); });
        test("keys", () -> { runOnMainSync(() -> m.field.requestFocus()); sendStringSync("ab"); waitForIdleSync(); eq(m.field.getText(), "ab"); });
        test("shell", () -> { try (java.io.InputStream i = new ParcelFileDescriptor.AutoCloseInputStream(u.executeShellCommand("input tap 200 200"))) { while (i.read() >= 0) { } } waitForIdleSync(); if (!m.count.getText().toString().startsWith("pressed ")) eq(1, 2); });
        test("picture", () -> eq(u.takeScreenshot() != null, true));
        // (what a test that fails looks like)
        test("wrong", () -> eq("one", "two"));
        if (only.endsWith("#away")) test("away", () -> { m.moveTaskToBack(true); getTargetContext().startActivity(another()); });
        if (only.endsWith("#another")) test("another", () -> {
            until(() -> m.hasWindowFocus());
            m.startActivityForResult(another(), 7); until(() -> m.answer == Activity.RESULT_CANCELED); eq(m.hasWindowFocus(), true);
            // the app itself, on its way out
            runOnMainSync(() -> { m.finish(); getTargetContext().startActivity(another()); });
        });
        // (until somebody outside presses the button)
        if (only.endsWith("#waits")) test("waits", () -> until(() -> m.count.getText().equals("pressed 1")));
        Bundle b = new Bundle();
        b.putString(REPORT_KEY_STREAMRESULT, "\n\nTime: " + (SystemClock.uptimeMillis() - t0) / 1000f + "\n" + (bad == 0 ? "\nOK (" + n + " tests)\n" : "\nFAILURES!!!\nTests run: " + n + ",  Failures: " + bad + "\n"));
        finish(Activity.RESULT_OK, b);
    }
}
