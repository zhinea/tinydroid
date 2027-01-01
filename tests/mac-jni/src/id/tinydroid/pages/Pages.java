package id.tinydroid.pages;

import android.app.Activity;
import android.os.Bundle;
import android.util.Log;
import android.widget.TextView;
import java.nio.ByteBuffer;

public class Pages extends Activity {
    static { System.loadLibrary("pages"); }
    private static native String probe(int[] pair);
    private static native void fill(ByteBuffer buffer);

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        int[] pair = {40, 2};
        String result = probe(pair);
        if (!"Android 11 JNI".equals(result) || pair[0] != 42) throw new AssertionError(result + " / " + pair[0]);
        ByteBuffer b = ByteBuffer.allocateDirect(525);
        b.put(0, (byte)40);
        System.gc();
        fill(b);
        if (b.get(524) != 42) throw new AssertionError("direct buffer");
        TextView view = new TextView(this);
        view.setTextSize(24);
        view.setPadding(32, 48, 32, 48);
        view.setText(result + " result=" + pair[0]);
        setContentView(view);
    }

    @Override protected void onResume() {
        super.onResume();
        Log.i("Pages", "JNI result verified");
    }
}
