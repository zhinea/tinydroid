package id.tinydroid.gives;

import android.app.Activity;
import android.content.*;
import android.net.Uri;
import android.os.Bundle;
import android.util.Log;
import java.io.*;
import java.util.*;

/** The other app: says what has arrived, and what it can read of it. */
public class Takes extends Activity {
    private String read(Uri u) {
        if (!"content".equals(u.getScheme())) return u.toString();
        try (BufferedReader r = new BufferedReader(new InputStreamReader(getContentResolver().openInputStream(u)))) { return "file " + r.readLine(); } catch (IOException | RuntimeException e) { return "unreadable " + u.getLastPathSegment(); }
    }
    @Override protected void onCreate(Bundle b) {
        super.onCreate(b);
        Intent i = getIntent(); List<String> l = new ArrayList<>(); Object s = i.getExtras() == null ? null : i.getExtras().get(Intent.EXTRA_STREAM);
        if (i.getData() != null) l.add("data: " + read(i.getData()));
        if (s != null) for (Object o : s instanceof List ? (List<?>) s : Arrays.asList(s)) l.add("stream: " + read((Uri) o));
        if (i.getClipData() != null) for (int k = 0; k < i.getClipData().getItemCount(); k++) l.add("clip: " + read(i.getClipData().getItemAt(k).getUri()));
        if (i.hasExtra(Intent.EXTRA_TEXT)) l.add("text: " + i.getStringExtra(Intent.EXTRA_TEXT));
        Log.i("takes", getPackageName() + " " + String.join(", ", l) + ".");
    }
}
