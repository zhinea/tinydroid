package id.tinydroid.connect;

import android.app.Activity;
import android.content.SharedPreferences;
import android.net.ConnectivityManager;
import android.os.Bundle;
import android.util.Log;
import android.widget.TextView;
import java.io.BufferedReader;
import java.io.InputStreamReader;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.ByteBuffer;
import javax.net.ssl.SSLContext;
import javax.net.ssl.SSLEngine;

public class Connect extends Activity {
    @Override public void onCreate(Bundle state) {
        super.onCreate(state);
        TextView text = new TextView(this);
        text.setText("Connecting");
        setContentView(text);
        new Thread(() -> {
            try {
                int version = getPackageManager().getPackageInfo(getPackageName(), 0).versionCode;
                SharedPreferences prefs = getSharedPreferences("test", MODE_PRIVATE);
                int count = prefs.getInt("count", 0) + 1;
                boolean online = getSystemService(ConnectivityManager.class).getActiveNetwork() != null;
                // Conscrypt writes its first flight into a direct buffer even without a server.
                SSLEngine engine = SSLContext.getDefault().createSSLEngine("localhost", 443);
                engine.setUseClientMode(true);
                engine.beginHandshake();
                ByteBuffer out = ByteBuffer.allocateDirect(engine.getSession().getPacketBufferSize());
                if (engine.wrap(ByteBuffer.allocate(0), out).bytesProduced() == 0) throw new AssertionError("TLS");
                int port = getIntent().getIntExtra("port", 0);
                String url = "http://10.0.2.2:" + port + "/probe";
                if (online) {
                    check(url);
                    check("http://127.0.0.1:18640/probe");
                    String https = getIntent().getStringExtra("https");
                    if (https != null) check(https);
                } else {
                    try { check(url); throw new AssertionError("network still reachable"); }
                    catch (java.io.IOException expected) { }
                }
                if (!prefs.edit().putInt("count", count).commit()) throw new AssertionError("commit");
                String result = "verified version=" + version + " count=" + count + " online=" + online;
                runOnUiThread(() -> text.setText(result));
                Log.i("ConnectTest", result);
            } catch (Throwable e) { Log.e("ConnectTest", "failed", e); }
        }).start();
    }
    private void check(String url) throws Exception {
        HttpURLConnection c = (HttpURLConnection)new URL(url).openConnection();
        c.setConnectTimeout(5000);
        c.setReadTimeout(5000);
        try {
            if (c.getResponseCode() != 200) throw new AssertionError("HTTP " + c.getResponseCode());
            try (BufferedReader r = new BufferedReader(new InputStreamReader(c.getInputStream()))) {
                String line = r.readLine();
                if (line == null || (url.startsWith("http:") && !"connected".equals(line))) throw new AssertionError("response");
            }
        } finally { c.disconnect(); }
    }
}
