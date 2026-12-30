package id.tinydroid.window;

import android.app.Activity;
import android.content.pm.ActivityInfo;
import android.content.res.Configuration;
import android.graphics.*;
import android.os.Bundle;
import android.util.Log;
import android.view.*;

/** Says how big it is each time that it draws itself, and how often it was made. A tap on the upper third: held in any way, the middle: upright, the lower third: lying. */
public class Main extends Activity {
    static int made;
    @Override protected void onCreate(Bundle b) {
        super.onCreate(b);
        made++;
        setContentView(new View(this) {
            final Paint p = new Paint();
            @Override protected void onDraw(Canvas c) {
                c.drawColor(0xff203040);
                p.setStyle(Paint.Style.STROKE);
                p.setColor(-1);
                // lines of one pixel: one sees at once whether the picture was scaled
                for (int i = 4; i < Math.min(getWidth(), getHeight()) / 2; i += 40) c.drawRect(i, i, getWidth() - i, getHeight() - i, p);
                Configuration f = getResources().getConfiguration();
                Point s = new Point();
                getWindowManager().getDefaultDisplay().getRealSize(s);
                Log.i("Window", s.x + "x" + s.y + " " + f.densityDpi + (f.orientation == Configuration.ORIENTATION_LANDSCAPE ? " lies" : " stands") + ", made " + made);
            }
            @Override public boolean onTouchEvent(MotionEvent e) {
                if (e.getAction() != MotionEvent.ACTION_DOWN) return true;
                int k = (int) (e.getY() * 3 / getHeight());
                setRequestedOrientation(k == 0 ? ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED : k == 1 ? ActivityInfo.SCREEN_ORIENTATION_PORTRAIT : ActivityInfo.SCREEN_ORIENTATION_LANDSCAPE);
                return true;
            }
        });
    }
}
