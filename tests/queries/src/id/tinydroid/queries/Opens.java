package id.tinydroid.queries;

import android.app.Activity;
import android.os.Bundle;
import android.util.Log;

/** What the others of queries.sh open: says that it is there, and for what. */
public class Opens extends Activity {
    @Override protected void onCreate(Bundle b) { super.onCreate(b); Log.i("queries", getPackageName().replaceAll(".*\\.", "") + " opens " + getIntent().getData()); }
}
