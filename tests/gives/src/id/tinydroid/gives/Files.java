package id.tinydroid.gives;

import android.content.*;
import android.database.*;
import android.net.Uri;
import android.os.ParcelFileDescriptor;
import android.provider.OpenableColumns;
import java.io.*;

/** Files that lie where only their app can read them. Their contents are their names. "row" is none: it can only be asked for. "slow" takes its time. */
public class Files extends ContentProvider {
    /** The same for everybody, also without a permission for a single file */
    public static class Open extends Files { }
    static Uri uri(String name) { return Uri.parse("content://id.tinydroid.gives.files/" + name); }
    @Override public boolean onCreate() { return true; }
    @Override public String getType(Uri u) { return "text/plain"; }
    @Override public Cursor query(Uri u, String[] p, String s, String[] a, String o) { MatrixCursor c = new MatrixCursor(new String[] { OpenableColumns.DISPLAY_NAME }); c.addRow(new Object[] { u.getLastPathSegment() + ".txt" }); return c; }
    @Override public ParcelFileDescriptor openFile(Uri u, String mode) throws FileNotFoundException {
        String n = u.getLastPathSegment();
        if (n.equals("row")) throw new FileNotFoundException("no file");
        if (n.equals("slow")) android.os.SystemClock.sleep(2500);
        File f = new File(getContext().getFilesDir(), n);
        try (FileOutputStream o = new FileOutputStream(f)) { o.write(n.getBytes()); } catch (IOException e) { throw new FileNotFoundException(e.toString()); }
        return ParcelFileDescriptor.open(f, ParcelFileDescriptor.MODE_READ_ONLY);
    }
    @Override public Uri insert(Uri u, ContentValues v) { return null; }
    @Override public int update(Uri u, ContentValues v, String s, String[] a) { return 0; }
    @Override public int delete(Uri u, String s, String[] a) { return 0; }
}
