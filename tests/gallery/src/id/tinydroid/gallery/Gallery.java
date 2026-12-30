package id.tinydroid.gallery;

import android.app.Activity;
import android.content.ContentUris;
import android.database.Cursor;
import android.net.Uri;
import android.os.*;
import android.provider.MediaStore;
import android.util.Log;
import java.io.*;

/** What a gallery asks the media store, and how long it waits for that: see tests/perf/gallery.sh. Everything on the main thread, as in the worst app. */
public class Gallery extends Activity {
    static final Uri FILES = MediaStore.Files.getContentUri("external");
    static final String[] GRID = { "_id", "_display_name", "mime_type", "date_added", "date_modified", "datetaken", "width", "height", "orientation", "duration", "bucket_id", "bucket_display_name", "_size" };
    int ask(String what, String[] cols, String sel, String sort) {
        long t = System.nanoTime(); int n = 0;
        try (Cursor c = getContentResolver().query(FILES, cols, sel, null, sort)) { while (c.moveToNext()) { c.getLong(0); c.getString(1); n++; } }
        Log.i("gallery", what + ": " + (System.nanoTime() - t) / 10000 / 100.0 + " ms, " + n + " row");
        return n;
    }
    @Override protected void onCreate(Bundle b) {
        super.onCreate(b);
        if (getApplicationInfo().targetSdkVersion < 29) { new Thread(this::old).start(); return; }
        Handler h = new Handler();
        String kind = "media_type IN (1,3)";
        h.postDelayed(() -> {
            ask("first", GRID, kind, "date_modified DESC");
            ask("second", GRID, kind, "date_modified DESC");
            ask("third", GRID, kind, "date_modified DESC");
            for (int i = 0; i < 3; i++) {
                File f = new File("/sdcard/Pictures/fresh-" + System.nanoTime() + ".jpg");
                try (InputStream in = new FileInputStream("/sdcard/DCIM/0/0.jpg"); OutputStream o = new FileOutputStream(f)) { byte[] x = new byte[65536]; int n; while ((n = in.read(x)) > 0) o.write(x, 0, n); } catch (IOException e) { Log.e("gallery", "", e); }
                ask("after one new file", GRID, kind, "date_modified DESC");
            }
            ask("one album", GRID, kind + " AND bucket_id=" + "/storage/emulated/0/dcim/0".hashCode(), "date_modified DESC");
            Bundle x = new Bundle(); x.putString("android:query-arg-sql-selection", kind); x.putString("android:query-arg-sql-sort-order", "date_modified DESC"); x.putInt("android:query-arg-limit", 60);
            long t = System.nanoTime(); try (Cursor c = getContentResolver().query(FILES, GRID, x, null)) { Log.i("gallery", "one page (60): " + (System.nanoTime() - t) / 10000 / 100.0 + " ms, " + c.getCount() + " row"); }
            Log.i("gallery", "done");
        }, 3000);
    }

    // ---- the same code as an app for Android 9: what nobody has ever promised, and many did ----
    static final Uri IM = MediaStore.Images.Media.EXTERNAL_CONTENT_URI;
    interface Try { Object run() throws Exception; }
    void is(String what, Object want, Try t) { Object r; try { r = t.run(); } catch (Exception e) { r = Log.getStackTraceString(e); } Log.i("gallery", "old: " + what + (String.valueOf(want).equals(String.valueOf(r)) ? ": ok" : ": FAILED, " + r)); }
    String rows(Uri u, String[] cols, String sel, String[] args, String sort) { StringBuilder s = new StringBuilder(); try (Cursor c = getContentResolver().query(u, cols, sel, args, sort)) { while (c.moveToNext()) { s.append(s.length() > 0 ? "|" : ""); for (int i = 0; i < c.getColumnCount(); i++) s.append(i > 0 ? "," : "").append(c.getString(i)); } } return s.toString(); }
    static void write(String p) throws IOException { new File(p).getParentFile().mkdirs(); try (FileOutputStream o = new FileOutputStream(p)) { o.write(1); } }
    void old() {
        String in = "_data LIKE '/storage/emulated/0/Test%'";
        is("files", 3, () -> { write("/sdcard/TestA/1.jpg"); write("/sdcard/TestA/2.jpg"); write("/sdcard/TestB/3.jpg"); return rows(IM, new String[] { "_id" }, in, null, null).split("\\|").length; });
        is("limit in the order", "1.jpg|2.jpg", () -> rows(IM, new String[] { "_display_name" }, in, null, "_display_name ASC LIMIT 2"));
        is("limit in the address", "1.jpg", () -> rows(IM.buildUpon().appendQueryParameter("limit", "1").build(), new String[] { "_display_name" }, in, null, "_display_name"));
        is("group by in the selection", "TestA,2|TestB,1", () -> rows(IM, new String[] { "bucket_display_name", "COUNT(*) AS n" }, in + ") GROUP BY (bucket_id", null, "bucket_display_name"));
        is("group by with 1", "TestA,image/jpeg|TestB,image/jpeg", () -> rows(IM, new String[] { "bucket_display_name", "mime_type" }, in + ") GROUP BY 1,(2", null, "MAX(datetaken) DESC, bucket_display_name"));
        is("distinct in the first column", "TestA|TestB", () -> rows(IM, new String[] { "DISTINCT bucket_display_name" }, in, null, "bucket_display_name"));
        is("a path of its own", "/storage/emulated/0/TestC/x.jpg,title,1", () -> { write("/sdcard/TestC/x.jpg"); android.content.ContentValues v = new android.content.ContentValues(); v.put("_data", "/sdcard/TestC/x.jpg"); v.put("title", "title"); v.put("mime_type", "image/jpeg"); Uri u = getContentResolver().insert(IM, v); return rows(u, new String[] { "_data", "title", "_size" }, null, null, null); });
        is("the same name in small letters", 1, () -> { write("/sdcard/TestC/Large.JPG"); android.content.ContentValues v = new android.content.ContentValues(); v.put("_data", "/sdcard/TestC/large.jpg"); try (InputStream f = getContentResolver().openInputStream(getContentResolver().insert(IM, v))) { return f.read(); } });
        is("a path elsewhere", null, () -> { android.content.ContentValues v = new android.content.ContentValues(); v.put("_data", "/data/x.jpg"); return getContentResolver().insert(IM, v); });
        android.graphics.Bitmap b = android.graphics.Bitmap.createBitmap(60, 40, android.graphics.Bitmap.Config.ARGB_8888);
        is("insertImage", "60,40,Pictures/", () -> { Uri u = Uri.parse(MediaStore.Images.Media.insertImage(getContentResolver(), b, "picture", "text")); String r = rows(u, new String[] { "width", "height", "relative_path" }, null, null, null); String id = u.getLastPathSegment();
            is("a small picture by its number", "1", () -> rows(MediaStore.Images.Thumbnails.EXTERNAL_CONTENT_URI, new String[] { "kind" }, "image_id=?", new String[] { id }, null));
            is("getThumbnail", true, () -> MediaStore.Images.Thumbnails.getThumbnail(getContentResolver(), Long.parseLong(id), 1, null).getWidth() > 0);
            is("rename by path", "/storage/emulated/0/TestC/y.jpg", () -> { String p = rows(u, new String[] { "_data" }, null, null, null); new File(p).renameTo(new File("/sdcard/TestC/y.jpg")); android.content.ContentValues v = new android.content.ContentValues(); v.put("_data", "/sdcard/TestC/y.jpg"); getContentResolver().update(u, v, null, null); return rows(u, new String[] { "_data" }, null, null, null); });
            is("delete by path, then the row", 0, () -> { new File("/sdcard/TestC/y.jpg").delete(); return getContentResolver().delete(u, null, null); }); return r; });
        is("delete by path in the selection", 1, () -> getContentResolver().delete(IM, "_data=?", new String[] { "/storage/emulated/0/TestA/1.jpg" }));
        Log.i("gallery", "done");
    }
}
