package id.tinydroid.dev;

import android.app.Activity;
import android.content.Intent;
import android.graphics.Color;
import android.os.Bundle;
import android.util.Log;
import android.view.*;
import android.widget.*;
import java.io.*;
import java.net.*;

/** An app as somebody writes it: a button, a field, and what tests/adb.py asks for (`--es do ...`). What comes of it is in the log. */
public class Main extends Activity {
    static void say(String s) { Log.i("Dev", s); }
    TextView count;
    EditText field;
    int n, answer = 1;
    @Override protected void onActivityResult(int q, int r, Intent i) { answer = r; }
    @Override protected void onCreate(Bundle b) {
        super.onCreate(b);
        LinearLayout l = new LinearLayout(this);
        l.setOrientation(LinearLayout.VERTICAL);
        Button k = new Button(this);
        k.setText("Press"); k.setOnClickListener(v -> { count.setText("pressed " + ++n); say("pressed " + n); });
        count = new TextView(this); count.setText("pressed 0");
        field = new EditText(this);
        l.addView(k, new LinearLayout.LayoutParams(-1, 300)); l.addView(count); l.addView(field);
        setContentView(l);
        say("open " + getPackageName());
        onNewIntent(getIntent());
    }
    @Override protected void onNewIntent(Intent i) {
        String what = i.getStringExtra("do");
        if (what != null) new Thread(() -> { try { act(what, i); } catch (Throwable e) { say(what + ": " + e); } }).start();
    }
    private static byte[] all(InputStream i) throws IOException { ByteArrayOutputStream o = new ByteArrayOutputStream(); byte[] b = new byte[65536]; for (int n; (n = i.read(b)) > 0; ) o.write(b, 0, n); return o.toByteArray(); }
    private static String sum(byte[] b) throws Exception { return String.format("%d %032x", b.length, new java.math.BigInteger(1, java.security.MessageDigest.getInstance("MD5").digest(b))); }
    private void act(String what, Intent i) throws Exception {
        int port = i.getIntExtra("port", 0);
        String host = i.hasExtra("host") ? i.getStringExtra("host") : "127.0.0.1";
        switch (what) {
            // what a bundler or a debugger of Flutter is for: everything that comes in goes back
            case "serve": {
                ServerSocket s = new ServerSocket(port);
                say("serves " + s.getLocalPort());
                echo(() -> { Socket c = s.accept(); return new Closeable[] { c, c.getInputStream(), c.getOutputStream() }; });
                break;
            }
            case "local": {
                android.net.LocalServerSocket s = new android.net.LocalServerSocket(i.getStringExtra("name"));
                say("serves " + i.getStringExtra("name"));
                echo(() -> { android.net.LocalSocket c = s.accept(); return new Closeable[] { c, c.getInputStream(), c.getOutputStream() }; });
                break;
            }
            // a page of a server, as long as it is
            case "get": { HttpURLConnection h = (HttpURLConnection) new URL(i.getStringExtra("url")).openConnection(); h.setConnectTimeout(5000); say("got " + i.getStringExtra("tag") + ' ' + sum(all(h.getInputStream()))); break; }
            // so many bytes there and back
            case "send": {
                byte[] b = new byte[i.getIntExtra("n", 100)];
                new java.util.Random(7).nextBytes(b);
                try (Socket c = new Socket(host, port)) {
                    new Thread(() -> { try { c.getOutputStream().write(b); } catch (IOException e) { say("send: " + e); } }).start();
                    byte[] r = new byte[b.length]; int n = 0;
                    for (int k; n < r.length && (k = c.getInputStream().read(r, n, r.length - n)) > 0; ) n += k;
                    say("back " + i.getStringExtra("tag") + ' ' + (java.util.Arrays.equals(r, b) ? "the same" : "something else, " + n));
                }
                break;
            }
            case "udp": {
                try (DatagramSocket c = new DatagramSocket()) {
                    c.setSoTimeout(2000); c.connect(InetAddress.getByName(host), port);
                    c.send(new DatagramPacket("ping".getBytes(), 4)); DatagramPacket p = new DatagramPacket(new byte[99], 99); c.receive(p);
                    say("udp " + new String(p.getData(), 0, p.getLength()) + " from " + p.getAddress().getHostAddress());
                }
                break;
            }
            // a page where nothing moves, and that shows a finger as long as it is there
            case "still": runOnUiThread(() -> {
                View v = new View(this); v.setBackgroundColor(Color.WHITE); setContentView(v); say("still");
                v.setOnTouchListener((w, e) -> { w.setBackgroundColor(e.getAction() == MotionEvent.ACTION_DOWN ? Color.BLUE : Color.WHITE); return true; });
            }); break;
            case "ask": runOnUiThread(() -> requestPermissions(new String[] { "android.permission.READ_CONTACTS" }, 1)); break;
            case "bring": {
                android.content.pm.PackageInstaller p = getPackageManager().getPackageInstaller();
                android.content.pm.PackageInstaller.Session s = p.openSession(p.createSession(new android.content.pm.PackageInstaller.SessionParams(1)));
                try (InputStream in = new FileInputStream(i.getStringExtra("file")); OutputStream o = s.openWrite("a", 0, -1)) { byte[] b = new byte[65536]; for (int n; (n = in.read(b)) > 0; ) o.write(b, 0, n); s.fsync(o); }
                registerReceiver(new android.content.BroadcastReceiver() { public void onReceive(android.content.Context c, Intent r) {
                    int st = r.getIntExtra("android.content.pm.extra.STATUS", 9);
                    say("status " + st);
                    if (st == -1) startActivity(r.getParcelableExtra(Intent.EXTRA_INTENT));
                } }, new android.content.IntentFilter("dev.brought"));
                s.commit(android.app.PendingIntent.getBroadcast(this, 1, new Intent("dev.brought"), 0).getIntentSender());
                break;
            }
            case "installer": say("installer " + getPackageManager().getInstallerPackageName(getPackageName())); break;
            default: say(what + "?");
        }
    }
    @Override public void onRequestPermissionsResult(int r, String[] p, int[] g) { say("allowed " + (g.length > 0 && g[0] == 0)); }
    interface Next { Closeable[] come() throws IOException; }
    private static void echo(Next s) throws IOException {
        for (;;) {
            Closeable[] c = s.come();
            new Thread(() -> {
                try { byte[] b = new byte[65536]; for (int n; (n = ((InputStream) c[1]).read(b)) > 0; ) ((OutputStream) c[2]).write(b, 0, n); } catch (IOException e) { }
                try { c[0].close(); } catch (IOException e) { }
                say("over");
            }).start();
        }
    }

    /** What nobody may take a picture of, with a dialog above it that anybody may see */
    public static class Secret extends Activity {
        @Override protected void onCreate(Bundle b) {
            super.onCreate(b);
            getWindow().addFlags(WindowManager.LayoutParams.FLAG_SECURE);
            View v = new View(this); v.setBackgroundColor(Color.MAGENTA); setContentView(v);
            if (getIntent().getBooleanExtra("dialog", false)) {
                View d = new View(this); d.setBackgroundColor(Color.GREEN);
                android.app.Dialog q = new android.app.Dialog(this); q.requestWindowFeature(Window.FEATURE_NO_TITLE); q.setContentView(d, new ViewGroup.LayoutParams(300, 300)); q.show();
            }
        }
        @Override public void onBackPressed() { getWindow().clearFlags(WindowManager.LayoutParams.FLAG_SECURE); }
    }
}
