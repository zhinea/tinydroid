package id.tinydroid.tv;

import android.app.*;
import android.content.pm.PackageManager;
import android.content.res.Configuration;
import android.os.Bundle;
import android.util.Log;
import android.widget.*;

/** Says what it is told about the device, and which of its buttons has the focus. */
public class Phone extends Activity {
    @Override protected void onCreate(Bundle b) {
        super.onCreate(b);
        LinearLayout l = new LinearLayout(this);
        l.setOrientation(LinearLayout.VERTICAL);
        for (String s : new String[] { "one", "two" }) {
            Button x = new Button(this);
            x.setText(s);
            x.setOnFocusChangeListener((v, on) -> { if (on) Log.i("tv", "focus: " + s); });
            x.setOnClickListener(v -> Log.i("tv", "pressed: " + s));
            l.addView(x);
        }
        setContentView(l);
        Configuration c = getResources().getConfiguration();
        PackageManager p = getPackageManager();
        StringBuilder f = new StringBuilder();
        for (String s : new String[] { PackageManager.FEATURE_LEANBACK, PackageManager.FEATURE_TELEVISION, PackageManager.FEATURE_TOUCHSCREEN, PackageManager.FEATURE_FAKETOUCH }) f.append(p.hasSystemFeature(s) ? 1 : 0);
        Log.i("tv", "page: " + getClass().getSimpleName() + " mode " + getSystemService(UiModeManager.class).getCurrentModeType() + " " + (c.uiMode & Configuration.UI_MODE_TYPE_MASK) + " touch " + c.touchscreen + " keys " + c.navigation + " features " + f + " width " + c.screenWidthDp + " of " + getPackageName());
    }
}
