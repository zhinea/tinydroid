package tinydroid;

import android.media.AudioRecord;
import java.nio.ByteBuffer;

/** AudioRecord asks about the app that is running, whatever package name it was given. */
final class Recording {
    static native boolean available();
    static native void revoke();
    static boolean allowed() {
        Pm p = Pm.get();
        String name = android.Manifest.permission.RECORD_AUDIO;
        return p.app != null && p.app.requestedPermissions.contains(name) && p.perm(name, p.app.packageName) == 0;
    }

    static android.os.PersistableBundle native_getMetrics(AudioRecord r) { return new android.os.PersistableBundle(); }
    private static native int run(AudioRecord r);
    private static native int read(AudioRecord r, byte[] data, int offset, int size, boolean block, int run);
    /** A direct buffer is filled from its beginning. Its position and limit stay where the app left them. */
    static int native_read_in_direct_buffer(AudioRecord r, Object buffer, int size, boolean block) {
        ByteBuffer b = (ByteBuffer)buffer;
        if (!b.isDirect() || b.isReadOnly()) return 0;
        b = b.duplicate();
        b.clear();
        size = Math.min(size, b.capacity());
        byte[] part = new byte[Math.min(size, 8192)];
        // A stop and a new start between pieces end this read too.
        int id = run(r), done = 0;
        while (done < size) {
            int n = Math.min(part.length, size - done);
            int got = read(r, part, 0, n, block, id);
            if (got <= 0) return done > 0 ? done : got;
            b.put(part, 0, got);
            done += got;
            if (got < n) break;
        }
        return done;
    }
}
