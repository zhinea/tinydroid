package id.tinydroid.suite;

import android.content.res.AssetFileDescriptor;
import android.media.*;
import android.net.Uri;
import android.os.*;
import java.io.*;
import java.util.*;
import java.util.concurrent.*;

/** Sound: files of every kind that tools/sound/gen.sh has made, heard by all the ways that apps have. */
class Sound {
    static void eq(Object a, Object b) { Suite.eq(a, b); }
    static final int[] FILES = { R.raw.mp3_stereo, R.raw.mp3_mono, R.raw.ogg_stereo, R.raw.wav_stereo, R.raw.wav_mono, R.raw.flac_stereo, R.raw.opus_stereo };
    /** About as much as expected */
    static void near(long a, long b, long d) { if (Math.abs(a - b) > d) throw new AssertionError("got " + a + ", want " + b + " or " + d + " more or less"); }

    /** The tone of each channel in the middle of some samples, in Hz to the next ten: how often it crosses zero */
    static String tones(byte[] pcm, int ch, int rate) {
        java.nio.ShortBuffer b = java.nio.ByteBuffer.wrap(pcm).order(java.nio.ByteOrder.LITTLE_ENDIAN).asShortBuffer(); int n = b.remaining() / ch, from = n / 4, to = n * 3 / 4; StringBuilder o = new StringBuilder();
        for (int c = 0; c < ch; c++) { int k = 0, first = -1, last = 0; for (int i = from; i < to; i++) if (b.get(i * ch + c) < 0 && b.get((i + 1) * ch + c) >= 0) { if (first < 0) first = i; else k++; last = i; } o.append(c > 0 ? " " : "").append(last == first ? 0 : Math.round(k * (float) rate / (last - first) / 10) * 10); }
        return o.toString();
    }
    static native int pictureNdk(int fd, long off, long len);
    static native int ndk(int fd, long off, long len);
    static void all(Suite s) {
        s.test("SoundPool", () -> {
            SoundPool p = new SoundPool.Builder().setMaxStreams(2).build();
            BlockingQueue<Integer> l = new LinkedBlockingQueue<>(); int[] id = new int[FILES.length];
            for (int i = 0; i < id.length; i++) { id[i] = p.load(s, FILES[i], 1); eq(id[i], i + 1); }
            // whoever begins to listen only now still hears of it, also when loading took a while; two are read at the same time, so any of them may be the first
            Thread.sleep(400); p.setOnLoadCompleteListener((q, i, st) -> l.add(st == 0 ? i : -i));
            Set<Integer> want = new HashSet<>(), got = new HashSet<>(); for (int i : id) { want.add(i); got.add(l.poll(5, TimeUnit.SECONDS)); } eq(got, want);
            int a = p.play(id[0], 1, 1, 1, -1, 1), b = p.play(id[2], 0.5f, 1, 2, 0, 1.5f); eq(a > 0 && b > a, true);
            // no room for what matters less; what matters more takes the place of the least
            eq(p.play(id[3], 1, 1, 0, 0, 1), 0); int c = p.play(id[4], 1, 1, 3, 0, 1); eq(c > b, true); eq(p.play(id[4], 1, 1, 2, 0, 1) > c, true);
            p.setVolume(c, 0.2f, 0.3f); p.setRate(c, 2); p.pause(c); p.resume(c); p.autoPause(); p.autoResume(); p.stop(c); eq(p.unload(id[1]), true); eq(p.unload(id[1]), false); eq(p.play(id[1], 1, 1, 1, 0, 1), 0); p.release();
        });
        s.test("music", () -> {
            int[] ms = { 500, 1000, 500, 500, 1000, 500, 500 };
            for (int i = 0; i < FILES.length; i++) {
                MediaPlayer p = new MediaPlayer(); try (AssetFileDescriptor f = s.getResources().openRawResourceFd(FILES[i])) { p.setDataSource(f.getFileDescriptor(), f.getStartOffset(), f.getLength()); } p.prepare(); near(p.getDuration(), ms[i], 60);
                CountDownLatch done = new CountDownLatch(1); p.setOnCompletionListener(x -> done.countDown()); p.seekTo(ms[i] - 200); long t = System.nanoTime(); p.start(); eq(done.await(5, TimeUnit.SECONDS), true); near((System.nanoTime() - t) / 1000000, 260, 200); eq(p.isPlaying(), false); near(p.getCurrentPosition(), ms[i], 60); p.release();
            }
            // again and again, and what is not sound at all
            MediaPlayer p = MediaPlayer.create(s, R.raw.ogg_stereo); p.setLooping(true); p.start(); Thread.sleep(1300); eq(p.isPlaying(), true); eq(p.getCurrentPosition() < 510, true); p.stop(); p.release();
            File f = new File(s.getCacheDir(), "other.mp3"); Suite.write(f, "this is no music, only some words that are long enough"); MediaPlayer q = new MediaPlayer(); q.setDataSource(f.getPath()); try { q.prepare(); eq(1, 2); } catch (IOException e) { } q.release(); f.delete();
        });
        s.test("sound codecs", () -> {
            // the MP3 file taken apart by hand: 44100 Hz, two channels, 64 kbit/s, 208 or 209 bytes a frame; the first one is only a note
            byte[] d; try (InputStream i = s.getResources().openRawResource(R.raw.mp3_stereo)) { d = Suite.all(i); }
            MediaCodec c = MediaCodec.createDecoderByType("audio/mpeg"); eq(c.getName().startsWith("OMX."), true); c.configure(MediaFormat.createAudioFormat("audio/mpeg", 44100, 2), null, null, 0); c.start();
            ByteArrayOutputStream o = new ByteArrayOutputStream(); MediaCodec.BufferInfo b = new MediaCodec.BufferInfo(); int at = 0, frames = 0; boolean in = true; MediaFormat f = null;
            for (long end = System.nanoTime() + 5_000_000_000L; System.nanoTime() < end; ) {
                if (in) { int i = c.dequeueInputBuffer(10000); if (i >= 0) { int n = at < d.length ? 208 + (d[at + 2] >> 1 & 1) : 0; if (n > 0) { c.getInputBuffer(i).put(d, at, n); at += n; } c.queueInputBuffer(i, 0, n, frames++ * 26122L, n > 0 ? 0 : MediaCodec.BUFFER_FLAG_END_OF_STREAM); in = n > 0; } }
                int i = c.dequeueOutputBuffer(b, 10000); if (i == MediaCodec.INFO_OUTPUT_FORMAT_CHANGED) f = c.getOutputFormat(); if (i < 0) continue;
                byte[] x = new byte[b.size]; c.getOutputBuffer(i).get(x); o.write(x); c.releaseOutputBuffer(i, false); if ((b.flags & MediaCodec.BUFFER_FLAG_END_OF_STREAM) != 0) break;
            }
            eq(f.getInteger(MediaFormat.KEY_SAMPLE_RATE) + " " + f.getInteger(MediaFormat.KEY_CHANNEL_COUNT), "44100 2"); eq(o.size(), (frames - 1) * 1152 * 4); eq(tones(o.toByteArray(), 2, 44100), "440 880"); c.release();
            // whoever jumps before he has taken what came out hears of the format all the same, and before the first sound
            MediaCodec e = MediaCodec.createDecoderByType("audio/mpeg"); e.configure(MediaFormat.createAudioFormat("audio/mpeg", 44100, 2), null, null, 0); e.start();
            for (int k = 0; k < 2; k++) {
                for (int j = 0, p = 0; j < 4; j++) { int i = e.dequeueInputBuffer(1000000), n = 208 + (d[p + 2] >> 1 & 1); e.getInputBuffer(i).put(d, p, n); e.queueInputBuffer(i, 0, n, j * 26122L, 0); p += n; }
                Thread.sleep(100); if (k == 0) e.flush();
            }
            eq(e.dequeueOutputBuffer(b, 1000000), MediaCodec.INFO_OUTPUT_FORMAT_CHANGED); eq(e.getOutputFormat().getInteger(MediaFormat.KEY_SAMPLE_RATE), 44100); eq(e.dequeueOutputBuffer(b, 1000000) >= 0, true); e.release();
            Set<String> l = new TreeSet<>(); for (MediaCodecInfo i : new MediaCodecList(MediaCodecList.REGULAR_CODECS).getCodecInfos()) l.addAll(Arrays.asList(i.getSupportedTypes())); for (String t : new String[] { "audio/mp4a-latm", "audio/mpeg", "audio/raw", "audio/vorbis", "audio/flac", "audio/opus", "video/avc", "video/x-vnd.on2.vp9" }) eq(l.contains(t), true);
            eq(new MediaCodecList(MediaCodecList.REGULAR_CODECS).findDecoderForFormat(MediaFormat.createAudioFormat("audio/mp4a-latm", 48000, 2)) != null, true);
        });
        s.test("extractor", () -> {
            String[] mime = { "audio/mpeg", "audio/mpeg", "audio/vorbis", "audio/raw", "audio/raw", "audio/flac", "audio/opus" }, tone = { "440 880", "1000", "440 880", "440 880", "1000", "440 880", "440 880" }; int[] rate = { 44100, 22050, 44100, 11025, 8000, 44100, 48000 }, ms = { 500, 1000, 500, 500, 1000, 500, 500 };
            for (int k = 0; k < FILES.length; k++) {
                MediaExtractor e = new MediaExtractor(); try (AssetFileDescriptor a = s.getResources().openRawResourceFd(FILES[k])) { e.setDataSource(a.getFileDescriptor(), a.getStartOffset(), a.getLength()); }
                eq(e.getTrackCount(), 1); MediaFormat f = e.getTrackFormat(0); eq(f.getString(MediaFormat.KEY_MIME), mime[k]); eq(f.getInteger(MediaFormat.KEY_SAMPLE_RATE), rate[k]); near(f.getLong(MediaFormat.KEY_DURATION) / 1000, ms[k], 60); int ch = f.getInteger(MediaFormat.KEY_CHANNEL_COUNT); e.selectTrack(0);
                MediaCodec c = MediaCodec.createDecoderByType(mime[k]); c.configure(f, null, null, 0); c.start(); ByteArrayOutputStream o = new ByteArrayOutputStream(); MediaCodec.BufferInfo b = new MediaCodec.BufferInfo(); boolean in = true; long last = -1;
                for (long end = System.nanoTime() + 5_000_000_000L; System.nanoTime() < end; ) {
                    if (in) { int i = c.dequeueInputBuffer(10000); if (i >= 0) { int n = e.readSampleData(c.getInputBuffer(i), 0); if (n >= 0) { eq(e.getSampleTime() >= last, true); last = e.getSampleTime(); eq(e.getSampleSize(), (long) n); c.queueInputBuffer(i, 0, n, last, 0); e.advance(); } else { c.queueInputBuffer(i, 0, 0, 0, MediaCodec.BUFFER_FLAG_END_OF_STREAM); in = false; } } }
                    int i = c.dequeueOutputBuffer(b, 10000); if (i < 0) continue; byte[] x = new byte[b.size]; c.getOutputBuffer(i).get(x); o.write(x); c.releaseOutputBuffer(i, false); if ((b.flags & MediaCodec.BUFFER_FLAG_END_OF_STREAM) != 0) break;
                }
                c.release(); near(o.size() / 2 / ch * 1000L / rate[k], ms[k], 80); eq(tones(o.toByteArray(), ch, rate[k]), tone[k]); e.seekTo(ms[k] * 500L, MediaExtractor.SEEK_TO_CLOSEST_SYNC); near(e.getSampleTime() / 1000, ms[k] / 2, 80); e.release();
            }
        });
        s.test("extractor, MP4", () -> {
            // both tracks at once, each into its own decoder, in the order in which they come
            MediaExtractor e = new MediaExtractor(); e.setDataSource(s, Uri.parse("android.resource://" + s.getPackageName() + "/" + R.raw.mp4_stereo), null); eq(e.getTrackCount(), 2);
            MediaCodec[] c = new MediaCodec[2]; ByteArrayOutputStream pcm = new ByteArrayOutputStream(); int[] got = new int[2]; int sound = -1; MediaCodec.BufferInfo b = new MediaCodec.BufferInfo(); boolean[] end = new boolean[2]; boolean in = true;
            for (int k = 0; k < 2; k++) { MediaFormat f = e.getTrackFormat(k); String m = f.getString(MediaFormat.KEY_MIME); if (m.startsWith("audio/")) { sound = k; eq(m, "audio/mp4a-latm"); } else { eq(m, "video/avc"); eq(f.getInteger(MediaFormat.KEY_WIDTH), 64); } near(f.getLong(MediaFormat.KEY_DURATION) / 1000, 1000, 60); e.selectTrack(k); c[k] = MediaCodec.createDecoderByType(m); c[k].configure(f, null, null, 0); c[k].start(); }
            for (long till = System.nanoTime() + 5_000_000_000L; System.nanoTime() < till && !(end[0] && end[1]); ) {
                int t = e.getSampleTrackIndex();
                if (t >= 0) { int i = c[t].dequeueInputBuffer(1000); if (i >= 0) { c[t].queueInputBuffer(i, 0, e.readSampleData(c[t].getInputBuffer(i), 0), e.getSampleTime(), 0); e.advance(); } }
                else if (in) { in = false; for (MediaCodec x : c) { int i; while ((i = x.dequeueInputBuffer(1000)) < 0 && System.nanoTime() < till) { int o = x.dequeueOutputBuffer(b, 0); if (o >= 0) { int k = x == c[0] ? 0 : 1; if (b.size > 0) { got[k]++; if (k == sound) { byte[] y = new byte[b.size]; x.getOutputBuffer(o).get(y); pcm.write(y); } } x.releaseOutputBuffer(o, false); } } x.queueInputBuffer(i, 0, 0, 0, MediaCodec.BUFFER_FLAG_END_OF_STREAM); } }
                for (int k = 0; k < 2; k++) { int o = c[k].dequeueOutputBuffer(b, 1000); if (o < 0) continue; if (b.size > 0) { got[k]++; if (k == sound) { byte[] y = new byte[b.size]; c[k].getOutputBuffer(o).get(y); pcm.write(y); } } c[k].releaseOutputBuffer(o, false); if ((b.flags & MediaCodec.BUFFER_FLAG_END_OF_STREAM) != 0) end[k] = true; }
            }
            eq(got[1 - sound], 10); eq(tones(pcm.toByteArray(), 2, 44100), "440 880"); near(pcm.size() / 4 * 1000L / 44100, 1000, 80); for (MediaCodec x : c) x.release();
            e.seekTo(700000, MediaExtractor.SEEK_TO_PREVIOUS_SYNC); e.unselectTrack(sound); eq(e.getSampleTime(), 500000L); eq(e.getSampleFlags(), MediaExtractor.SAMPLE_FLAG_SYNC); e.release();
            MediaPlayer p = MediaPlayer.create(s, R.raw.mp4_stereo); near(p.getDuration(), 1000, 60); eq(p.getVideoWidth(), 64); p.release();
            MediaMetadataRetriever r = new MediaMetadataRetriever(); try (AssetFileDescriptor a = s.getResources().openRawResourceFd(R.raw.mp3_mono)) { r.setDataSource(a.getFileDescriptor(), a.getStartOffset(), a.getLength()); } near(Long.parseLong(r.extractMetadata(MediaMetadataRetriever.METADATA_KEY_DURATION)), 1000, 60); eq(r.extractMetadata(MediaMetadataRetriever.METADATA_KEY_HAS_AUDIO), "yes"); eq(r.extractMetadata(MediaMetadataRetriever.METADATA_KEY_TITLE), null);
            // the same with a tag in front: a title in UTF-16, an artist in Latin letters and a picture
            ByteArrayOutputStream o = new ByteArrayOutputStream(); o.write(new byte[] { 'I', 'D', '3', 3, 0, 0, 0, 0, 0, 66, 'T', 'I', 'T', '2', 0, 0, 0, 11, 0, 0, 1, -1, -2, 'S', 0, 'o', 0, 'n', 0, 'g', 0, 'T', 'P', 'E', '1', 0, 0, 0, 6, 0, 0, 0, 'C', 'h', 'o', 'i', 'r', 'A', 'P', 'I', 'C', 0, 0, 0, 16, 0, 0, 0, 'i', 'm', 'a', 'g', 'e', '/', 'x', 0, 3, 0, 1, 2, 3, 4, 5, 0, 0, 0 });
            try (InputStream i = s.getResources().openRawResource(R.raw.mp3_mono)) { o.write(Suite.all(i)); } File f = new File(s.getCacheDir(), "tag.mp3"); try (FileOutputStream w = new FileOutputStream(f)) { w.write(o.toByteArray()); }
            r.setDataSource(f.getPath()); eq(r.extractMetadata(MediaMetadataRetriever.METADATA_KEY_TITLE), "Song"); eq(r.extractMetadata(MediaMetadataRetriever.METADATA_KEY_ARTIST), "Choir"); eq(Arrays.toString(r.getEmbeddedPicture()), "[1, 2, 3, 4, 5]"); near(Long.parseLong(r.extractMetadata(MediaMetadataRetriever.METADATA_KEY_DURATION)), 1000, 60);
            r.setDataSource(s, Uri.parse("android.resource://" + s.getPackageName() + "/" + R.raw.mp4_stereo)); eq(r.extractMetadata(MediaMetadataRetriever.METADATA_KEY_VIDEO_WIDTH) + "x" + r.extractMetadata(MediaMetadataRetriever.METADATA_KEY_VIDEO_HEIGHT), "64x48"); r.release(); f.delete();
        });
        s.test("codec, buffers that the app keeps", () -> {
            // somebody makes a clip ready and does not play it yet: the decoder waits, and what the app has stays what it is. Then everything comes, in order
            MediaExtractor e = new MediaExtractor(); e.setDataSource(s, Uri.parse("android.resource://" + s.getPackageName() + "/" + R.raw.mp4_stereo), null); int k = e.getTrackFormat(0).getString(MediaFormat.KEY_MIME).startsWith("audio/") ? 0 : 1; e.selectTrack(k);
            android.os.HandlerThread t = new android.os.HandlerThread("codec-test"); t.start(); List<Integer> have = new ArrayList<>(); List<MediaCodec.BufferInfo> info = new ArrayList<>(); boolean[] keep = { true, false }; long[] times = { -1, 0 }; ByteArrayOutputStream pcm = new ByteArrayOutputStream(); String[] bad = { null };
            MediaCodec c = MediaCodec.createDecoderByType("audio/mp4a-latm"); Object lock = new Object();
            java.util.function.BiConsumer<Integer, MediaCodec.BufferInfo> take = (i, b) -> { java.nio.ByteBuffer d = c.getOutputBuffer(i); if (b.size > 0) { if (d == null) { bad[0] = "buffer " + i + " is gone"; return; } byte[] y = new byte[b.size]; d.get(y); pcm.write(y, 0, y.length); if (b.presentationTimeUs < times[0]) bad[0] = "at " + b.presentationTimeUs; times[0] = b.presentationTimeUs; } c.releaseOutputBuffer(i, false); if ((b.flags & MediaCodec.BUFFER_FLAG_END_OF_STREAM) != 0) synchronized (lock) { keep[1] = true; lock.notifyAll(); } };
            c.setCallback(new MediaCodec.Callback() {
                public void onInputBufferAvailable(MediaCodec m, int i) { if (times[1] == 1) return; int n = e.readSampleData(m.getInputBuffer(i), 0); if (n < 0) times[1] = 1; m.queueInputBuffer(i, 0, Math.max(n, 0), Math.max(0, e.getSampleTime()), n < 0 ? MediaCodec.BUFFER_FLAG_END_OF_STREAM : 0); e.advance(); }
                public void onOutputBufferAvailable(MediaCodec m, int i, MediaCodec.BufferInfo b) { synchronized (lock) { if (keep[0]) { have.add(i); info.add(b); return; } } take.accept(i, b); }
                public void onError(MediaCodec m, MediaCodec.CodecException x) { bad[0] = "" + x; } public void onOutputFormatChanged(MediaCodec m, MediaFormat f) { } }, new android.os.Handler(t.getLooper()));
            c.configure(e.getTrackFormat(k), null, null, 0); c.start(); Thread.sleep(300); int n; synchronized (lock) { n = have.size(); } Thread.sleep(100); synchronized (lock) { eq(have.size(), n); eq(n >= 2 && n < 32, true); eq(new HashSet<>(have).size(), n); }
            new android.os.Handler(t.getLooper()).post(() -> { synchronized (lock) { keep[0] = false; } for (int i = 0; i < have.size(); i++) take.accept(have.get(i), info.get(i)); });
            synchronized (lock) { long till = System.nanoTime() + 5_000_000_000L; while (!keep[1] && System.nanoTime() < till) lock.wait(100); } eq(bad[0], null); eq(keep[1], true); eq(tones(pcm.toByteArray(), 2, 44100), "440 880"); near(pcm.size() / 4 * 1000L / 44100, 1000, 80); c.release(); t.quit(); e.release();
        });
        s.test("codec, xHE-AAC", () -> {
            // apps send it to Android 9 and later without asking. Whoever cannot decode it says nothing for as long as it takes, and the film goes on
            MediaFormat f = MediaFormat.createAudioFormat("audio/mp4a-latm", 44100, 2); f.setByteBuffer("csd-0", java.nio.ByteBuffer.wrap(new byte[] { (byte) 0xf9, 0x48, 0x44, 0x62, 0 }));
            MediaCodec c = MediaCodec.createDecoderByType("audio/mp4a-latm"); c.configure(f, null, null, 0); c.start(); MediaCodec.BufferInfo b = new MediaCodec.BufferInfo(); int in = 0, out = 0; long last = -1;
            for (long till = System.nanoTime() + 3_000_000_000L; System.nanoTime() < till && (b.flags & MediaCodec.BUFFER_FLAG_END_OF_STREAM) == 0; ) {
                int i = in > 20 ? -1 : c.dequeueInputBuffer(0); if (i >= 0) { c.getInputBuffer(i).put(new byte[] { 1, 2, 3 }); c.queueInputBuffer(i, 0, in < 20 ? 3 : 0, in * 2048 * 1000000L / 44100, in < 20 ? 0 : MediaCodec.BUFFER_FLAG_END_OF_STREAM); in++; }
                int o = c.dequeueOutputBuffer(b, 10000); if (o >= 0) { if (b.size > 0) { eq(b.presentationTimeUs > last, true); last = b.presentationTimeUs; out += b.size; } c.releaseOutputBuffer(o, false); }
            }
            eq(b.flags & MediaCodec.BUFFER_FLAG_END_OF_STREAM, MediaCodec.BUFFER_FLAG_END_OF_STREAM); near(out / 4, 20 * 2048, 3 * 2048); eq(c.getOutputFormat().getInteger("sample-rate"), 44100); c.release();
        });
        s.test("video that is shown turned", () -> {
            // an app that draws with OpenGL learns from the matrix how the camera was held; places are counted from the lower left corner
            for (int turn = 0; turn < 360; turn += 90) {
                MediaExtractor e = new MediaExtractor(); e.setDataSource(s, Uri.parse("android.resource://" + s.getPackageName() + "/" + R.raw.mp4_stereo), null); int k = e.getTrackFormat(0).getString(MediaFormat.KEY_MIME).startsWith("audio/") ? 1 : 0; e.selectTrack(k);
                android.graphics.SurfaceTexture st = new android.graphics.SurfaceTexture(false); android.view.Surface to = new android.view.Surface(st); MediaFormat f = e.getTrackFormat(k); f.setInteger(MediaFormat.KEY_ROTATION, turn); MediaCodec c = MediaCodec.createDecoderByType("video/avc"); c.configure(f, to, null, 0); c.start(); MediaCodec.BufferInfo b = new MediaCodec.BufferInfo();
                for (long till = System.nanoTime() + 3_000_000_000L; System.nanoTime() < till; ) { int i = c.dequeueInputBuffer(0); if (i >= 0) { int n = e.readSampleData(c.getInputBuffer(i), 0); if (n >= 0) c.queueInputBuffer(i, 0, n, e.getSampleTime(), 0); else c.queueInputBuffer(i, 0, 0, 0, MediaCodec.BUFFER_FLAG_END_OF_STREAM); e.advance(); } int o = c.dequeueOutputBuffer(b, 10000); if (o >= 0) { c.releaseOutputBuffer(o, true); break; } }
                float[] m = new float[16]; st.getTransformMatrix(m); StringBuilder r = new StringBuilder(); for (float[] p : new float[][] { { 0, 1 }, { 1, 1 }, { 0, 0 } }) r.append((int) (m[0] * p[0] + m[4] * p[1] + m[12])).append((int) (m[1] * p[0] + m[5] * p[1] + m[13])).append(' ');
                // the upper left, upper right and lower left corner of what one sees
                eq(r.toString(), new String[] { "00 10 01 ", "01 00 11 ", "11 01 10 ", "10 11 00 " }[turn / 90]); c.release(); to.release(); st.release(); e.release();
            }
        });
        s.test("Matroska", () -> {
            // the same pictures as in the MP4 files; the second one was written as it came, so its clusters do not say how long they are
            for (int[] clip : new int[][] { { R.raw.mkv_video, R.raw.mp4_video }, { R.raw.mkv_live, R.raw.hevc_video } }) {
                MediaExtractor[] e = { new MediaExtractor(), new MediaExtractor() }; java.nio.ByteBuffer[] b = { java.nio.ByteBuffer.allocate(1 << 16), java.nio.ByteBuffer.allocate(1 << 16) };
                for (int i = 0; i < 2; i++) { try (AssetFileDescriptor a = s.getResources().openRawResourceFd(clip[i])) { e[i].setDataSource(a.getFileDescriptor(), a.getStartOffset(), a.getLength()); } e[i].selectTrack(0); }
                MediaFormat f = e[0].getTrackFormat(0), g = e[1].getTrackFormat(0);
                eq(f.getString("mime"), g.getString("mime")); eq(f.getInteger("width") + "x" + f.getInteger("height"), "80x48"); eq(f.getByteBuffer("csd-0"), g.getByteBuffer("csd-0"));
                if (clip[0] == R.raw.mkv_video) { eq(e[0].getTrackCount(), 2); MediaFormat o = e[0].getTrackFormat(1); eq(o.getString("mime"), "audio/opus"); eq(o.getInteger("sample-rate"), 48000); eq(new String(o.getByteBuffer("csd-0").array(), 0, 8), "OpusHead"); eq(Math.abs(f.getLong("durationUs") - 3000000) < 100000, true); }
                int n = 0; long lead = e[1].getSampleTime() - e[0].getSampleTime();
                for (; e[1].getSampleTime() >= 0; n++) { for (int i = 0; i < 2; i++) { b[i].clear(); e[i].readSampleData(b[i], 0); } eq(b[0], b[1]); eq(Math.abs(e[1].getSampleTime() - e[0].getSampleTime() - lead) <= 1000, true); eq(e[0].getSampleFlags(), e[1].getSampleFlags()); eq(e[0].advance(), e[1].advance()); }
                eq(n, 30); eq(e[0].getSampleTime(), -1L);
                for (int mode = 0; mode < 3; mode++) for (long at : new long[] { 1700000, 1300000, 0, 999000, 5000000 }) { for (MediaExtractor x : e) x.seekTo(at, mode); eq(mode + " " + at + " " + (e[0].getSampleTime() < 0 ? -1 : Math.round(e[0].getSampleTime() / 1e5)), mode + " " + at + " " + (e[1].getSampleTime() < 0 ? -1 : Math.round(e[1].getSampleTime() / 1e5))); }
                for (MediaExtractor x : e) x.release();
                MediaMetadataRetriever r = new MediaMetadataRetriever(); try (AssetFileDescriptor a = s.getResources().openRawResourceFd(clip[0])) { r.setDataSource(a.getFileDescriptor(), a.getStartOffset(), a.getLength()); }
                eq(r.extractMetadata(MediaMetadataRetriever.METADATA_KEY_MIMETYPE), "video/x-matroska"); android.graphics.Bitmap p = r.getFrameAtTime(1700000, MediaMetadataRetriever.OPTION_CLOSEST); eq(p != null, true);
                eq(p.getWidth() * p.getHeight(), 80 * 48); r.release();
            }
        });
        s.test("Matroska in MediaPlayer", () -> {
            // {file, length in ms, width, height, is there sound}
            for (int[] f : new int[][] { { R.raw.mkv_video, 3000, 80, 48, 1 }, { R.raw.mkv_live, 3000, 80, 48, 0 }, { R.raw.mkv_aac, 523, 0, 0, 1 }, { R.raw.mkv_vorbis, 500, 0, 0, 1 } }) {
                BlockingQueue<String> l = new LinkedBlockingQueue<>(); MediaPlayer p = new MediaPlayer(); android.graphics.SurfaceTexture st = new android.graphics.SurfaceTexture(false); android.view.Surface to = new android.view.Surface(st);
                p.setOnCompletionListener(x -> l.add("end")); p.setOnErrorListener((x, w, y) -> l.add("error " + w + " " + y)); p.setOnInfoListener((x, w, y) -> w != MediaPlayer.MEDIA_INFO_VIDEO_RENDERING_START || l.add("picture"));
                try (AssetFileDescriptor a = s.getResources().openRawResourceFd(f[0])) { p.setDataSource(a.getFileDescriptor(), a.getStartOffset(), a.getLength()); } p.setSurface(to); p.prepare();
                near(p.getDuration(), f[1], 60); eq(p.getVideoWidth() + "x" + p.getVideoHeight(), f[2] + "x" + f[3]); StringBuilder t = new StringBuilder(); for (MediaPlayer.TrackInfo i : p.getTrackInfo()) t.append(i.getTrackType()); eq(t.toString(), (f[2] > 0 ? "1" : "") + (f[4] > 0 ? "2" : ""));
                p.seekTo(f[1] - 300); long at = System.nanoTime(); p.start(); if (f[2] > 0) eq(l.poll(5, TimeUnit.SECONDS), "picture"); eq(l.poll(5, TimeUnit.SECONDS), "end"); near((System.nanoTime() - at) / 1000000, 360, 250); eq(p.isPlaying(), false); near(p.getCurrentPosition(), f[1], 60);
                // from the beginning once more, then again and again, and after a stop
                p.setLooping(true); p.start(); Thread.sleep(200); near(p.getCurrentPosition(), 200, 150); eq(p.isPlaying(), true); p.seekTo(f[1] - 100); Thread.sleep(300); eq(p.isPlaying(), true); eq(p.getCurrentPosition() < 400, true);
                p.stop(); p.prepare(); p.start(); Thread.sleep(100); eq(p.isPlaying(), true); eq(l.poll(), null); p.release(); to.release(); st.release();
            }
        });
        s.test("Matroska from the net", () -> {
            // the second half comes only when the player has said that it waits, or never
            byte[] d; try (InputStream i = s.getResources().openRawResource(R.raw.mkv_video)) { d = Suite.all(i); } int part = 3700;
            for (boolean whole : new boolean[] { true, false }) try (java.net.ServerSocket at = new java.net.ServerSocket(0, 5, java.net.InetAddress.getByName("127.0.0.1"))) {
                CountDownLatch more = new CountDownLatch(1);
                Thread t = new Thread(() -> { try { for (int k = 0; ; k++) try (java.net.Socket c = at.accept()) {
                    BufferedReader r = new BufferedReader(new InputStreamReader(c.getInputStream())); while (!r.readLine().isEmpty()) { } OutputStream o = c.getOutputStream();
                    if (k > 0) { o.write("HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".getBytes()); continue; }
                    o.write(("HTTP/1.1 200 OK\r\nContent-Length: " + d.length + "\r\nConnection: close\r\n\r\n").getBytes()); o.write(d, 0, part); o.flush(); more.await(9, TimeUnit.SECONDS); if (whole) o.write(d, part, d.length - part);
                } } catch (IOException | InterruptedException e) { } }); t.start();
                BlockingQueue<String> l = new LinkedBlockingQueue<>(); MediaPlayer p = new MediaPlayer(); p.setOnCompletionListener(x -> l.add("end")); p.setOnErrorListener((x, w, y) -> l.add("error " + w + " " + y));
                p.setOnInfoListener((x, w, y) -> { if (w == MediaPlayer.MEDIA_INFO_BUFFERING_START) { l.add("waits"); more.countDown(); } else if (w == MediaPlayer.MEDIA_INFO_BUFFERING_END) l.add("goes on"); return true; });
                p.setDataSource("http://127.0.0.1:" + at.getLocalPort() + "/film.mkv"); p.prepare(); near(p.getDuration(), 3000, 60); p.start(); eq(l.poll(6, TimeUnit.SECONDS), "waits");
                if (whole) { eq(l.poll(6, TimeUnit.SECONDS), "goes on"); eq(l.poll(6, TimeUnit.SECONDS), "end"); near(p.getCurrentPosition(), 3000, 60); } else eq(l.poll(6, TimeUnit.SECONDS), "error 1 -1004"); p.release();
            }
        });
        s.test("films with something wrong in them", () -> {
            // a file that is damaged is refused with an IOException, or gives what can be read of it; the app never falls, and nothing goes on for ever
            java.io.File f = new java.io.File(s.getCacheDir(), "damaged.film"); java.util.Random r = new java.util.Random(5); int opened = 0; java.nio.ByteBuffer b = java.nio.ByteBuffer.allocate(1 << 16);
            for (int res : new int[] { R.raw.mkv_video, R.raw.mkv_live, R.raw.mp4_video, R.raw.hevc_video }) {
                byte[] good; try (java.io.InputStream i = s.getResources().openRawResource(res)) { good = Suite.all(i); }
                for (int k = 0; k < 400; k++) {
                    // most of what matters is at the beginning
                    byte[] d = k % 8 == 7 ? java.util.Arrays.copyOf(good, 1 + r.nextInt(good.length)) : good.clone(); StringBuilder what = new StringBuilder(res + " " + k + ":"); long t = SystemClock.uptimeMillis();
                    for (int n = 1 + r.nextInt(3); n > 0; n--) { int at = r.nextInt(r.nextInt(3) == 0 ? d.length : Math.min(d.length, 700)); d[at] = new byte[] { 0, 1, -1, 127, -128, (byte) r.nextInt(), (byte) (d[at] ^ 1 << r.nextInt(8)) }[r.nextInt(7)]; what.append(" " + at + "=" + d[at]); }
                    try (java.io.FileOutputStream o = new java.io.FileOutputStream(f)) { o.write(d); }
                    MediaExtractor e = new MediaExtractor();
                    try {
                        e.setDataSource(f.getPath()); opened++;
                        for (int i = 0; i < e.getTrackCount(); i++) { e.getTrackFormat(i); e.selectTrack(i); }
                        for (int again = 0; again < 2; again++) { int n = 0; while (e.getSampleTime() >= 0 && n++ < 500) { long z = e.getSampleSize(); if (z < 0) throw new Exception("a size of " + z); b.clear(); if (z <= b.capacity()) e.readSampleData(b, 0); e.advance(); } e.seekTo(1500000, again); }
                        if (k % 4 == 0) { MediaMetadataRetriever m = new MediaMetadataRetriever(); boolean ok = true; try { m.setDataSource(f.getPath()); } catch (RuntimeException x) { ok = false; } if (ok) m.getFrameAtTime(1000000, k % 8 == 0 ? MediaMetadataRetriever.OPTION_CLOSEST : MediaMetadataRetriever.OPTION_CLOSEST_SYNC); m.release(); }
                        if (k % 20 == 0) { MediaPlayer p = new MediaPlayer(); try { p.setDataSource(f.getPath()); p.prepare(); p.seekTo(1500); p.start(); Thread.sleep(50); } catch (java.io.IOException x) { } finally { p.release(); } }
                    } catch (java.io.IOException x) { } catch (Throwable x) { throw new Exception(what.toString(), x); } finally { e.release(); }
                    t = SystemClock.uptimeMillis() - t; if (t > 3000) throw new Exception(what + " took " + t + " ms");
                }
            }
            eq(opened > 100, true);
            // one picture that says it has two gigabytes: a player comes to an end or says that something is wrong
            byte[] d; try (java.io.InputStream i = s.getResources().openRawResource(R.raw.mp4_video)) { d = Suite.all(i); }
            int at = new String(d, "ISO-8859-1").indexOf("stsz") + 16 + 2 * 4; d[at] = 127; d[at + 1] = d[at + 2] = -1; try (java.io.FileOutputStream o = new java.io.FileOutputStream(f)) { o.write(d); }
            CountDownLatch end = new CountDownLatch(1); MediaPlayer p = new MediaPlayer(); p.setOnCompletionListener(x -> end.countDown()); p.setOnErrorListener((x, w, y) -> { end.countDown(); return true; });
            try { p.setDataSource(f.getPath()); p.prepare(); p.start(); eq(end.await(8, TimeUnit.SECONDS), true); } catch (java.io.IOException x) { } finally { p.release(); }
            f.delete();
        });
        s.test("pictures out of a video", () -> {
            // 80x48, held turned by 90 degrees, ten a second; what is left in the file is black, the other half is 7 lighter with each one; a sync sample every second
            for (int clip : new int[] { R.raw.mp4_video, R.raw.hevc_video }) {
            MediaMetadataRetriever r = new MediaMetadataRetriever(); try (AssetFileDescriptor a = s.getResources().openRawResourceFd(clip)) { r.setDataSource(a.getFileDescriptor(), a.getStartOffset(), a.getLength()); }
            eq(r.extractMetadata(MediaMetadataRetriever.METADATA_KEY_VIDEO_FRAME_COUNT), "30");
            java.util.function.Function<android.graphics.Bitmap, Integer> which = b -> { eq(b.getWidth() + "x" + b.getHeight(), "48x80"); eq((b.getPixel(24, 10) & 255) < 8, true); return Math.round((b.getPixel(24, 70) & 255) / 255f * 219 / 7); };
            long[][] w = { { 1700000, MediaMetadataRetriever.OPTION_PREVIOUS_SYNC, 10 }, { 1300000, MediaMetadataRetriever.OPTION_NEXT_SYNC, 20 }, { 1700000, MediaMetadataRetriever.OPTION_CLOSEST_SYNC, 20 }, { 1700000, MediaMetadataRetriever.OPTION_CLOSEST, 17 }, { 1740000, MediaMetadataRetriever.OPTION_CLOSEST, 17 }, { 0, MediaMetadataRetriever.OPTION_CLOSEST, 0 }, { 900000, MediaMetadataRetriever.OPTION_PREVIOUS_SYNC, 0 }, { 99000000, MediaMetadataRetriever.OPTION_CLOSEST, 29 } };
            for (long[] k : w) eq(k[0] + ": " + which.apply(r.getFrameAtTime(k[0], (int) k[1])), k[0] + ": " + k[2]);
            eq(r.getFrameAtTime() != null, true);
            if (Build.VERSION.SDK_INT >= 28) { eq(which.apply(r.getFrameAtIndex(13)), 13); List<android.graphics.Bitmap> l = r.getFramesAtIndex(8, 4); eq(l.size(), 4); for (int i = 0; i < 4; i++) eq(which.apply(l.get(i)), 8 + i); }
            if (Build.VERSION.SDK_INT >= 27) { android.graphics.Bitmap b = r.getScaledFrameAtTime(0, 0, 24, 24); eq(b.getWidth() + "x" + b.getHeight(), "14x24"); }
            r.release();
            }
        });
        s.test("H.265", () -> {
            // the same clip in H.265: said to be there, found by its name, 30 pictures in their order; the first is read before a surface is asked for
            MediaCodecInfo info = null; for (MediaCodecInfo i : new MediaCodecList(MediaCodecList.REGULAR_CODECS).getCodecInfos()) if (Arrays.asList(i.getSupportedTypes()).contains("video/hevc")) info = i;
            MediaCodecInfo.CodecCapabilities p = info.getCapabilitiesForType("video/hevc"); eq(p.profileLevels.length + " " + p.profileLevels[0].profile, "1 " + MediaCodecInfo.CodecProfileLevel.HEVCProfileMain);
            eq(p.getVideoCapabilities().areSizeAndRateSupported(1080, 1920, 60), true); eq(p.getVideoCapabilities().isSizeSupported(3840, 2160), false);
            MediaExtractor e = new MediaExtractor(); e.setDataSource(s, Uri.parse("android.resource://" + s.getPackageName() + "/" + R.raw.hevc_video), null); MediaFormat f = e.getTrackFormat(0); eq(f.getString(MediaFormat.KEY_MIME) + " " + f.getInteger(MediaFormat.KEY_WIDTH) + " " + f.getInteger(MediaFormat.KEY_ROTATION), "video/hevc 80 90"); e.selectTrack(0);
            eq(new MediaCodecList(MediaCodecList.REGULAR_CODECS).findDecoderForFormat(MediaFormat.createVideoFormat("video/hevc", 1080, 1920)), info.getName());
            MediaCodec c = MediaCodec.createByCodecName(info.getName()); c.configure(f, null, null, 0); c.start(); MediaCodec.BufferInfo b = new MediaCodec.BufferInfo(); StringBuilder o = new StringBuilder(), w = new StringBuilder(); boolean in = true;
            for (long till = System.nanoTime() + 5_000_000_000L; System.nanoTime() < till; ) {
                int i = in ? c.dequeueInputBuffer(1000) : -1; if (i >= 0) { int n = e.readSampleData(c.getInputBuffer(i), 0); in = n >= 0; c.queueInputBuffer(i, 0, Math.max(n, 0), Math.max(e.getSampleTime(), 0), in ? 0 : MediaCodec.BUFFER_FLAG_END_OF_STREAM); e.advance(); }
                int k = c.dequeueOutputBuffer(b, 1000); if (k < 0) continue;
                if (b.size > 0) { java.nio.ByteBuffer y = c.getOutputBuffer(k); int light = Math.max(y.get(20 * 80 + 10) & 255, y.get(20 * 80 + 70) & 255); o.append(b.presentationTimeUs / 100000).append(':').append(Math.round((light - 16) / 7f)).append(' '); }
                c.releaseOutputBuffer(k, false); if ((b.flags & MediaCodec.BUFFER_FLAG_END_OF_STREAM) != 0) break;
            }
            for (int i = 0; i < 30; i++) w.append(i).append(':').append(i).append(' '); eq(o.toString(), w.toString()); c.release(); e.release();
            // ten bits for a sample: an app has to hear that this does not work, and then it takes its own decoder
            MediaCodec t = MediaCodec.createDecoderByType("video/hevc"); MediaFormat m = MediaFormat.createVideoFormat("video/hevc", 64, 48); m.setByteBuffer("csd-0", java.nio.ByteBuffer.wrap(android.util.Base64.decode("AAAAAUABDAH//wIgAAADAJAAAAMAAAMAHpWYCQAAAAFCAQECIAAAAwCQAAADAAADAB6gIIMTZZWaryvAWgIAAAMAAgAAAwAUEAAAAAFEAcFz0Yk=", 0))); boolean no = false;
            try { t.configure(m, null, null, 0); t.start(); } catch (IllegalStateException x) { no = true; } eq(no, true); t.release();
        });
        s.test("VP9", () -> {
            // a solid frame in three packets, all 86/156/103: one key frame and two inter frames
            MediaCodecInfo info = null; for (MediaCodecInfo i : new MediaCodecList(MediaCodecList.REGULAR_CODECS).getCodecInfos()) if (Arrays.asList(i.getSupportedTypes()).contains("video/x-vnd.on2.vp9")) info = i;
            eq(info != null, true);
            MediaCodecInfo.CodecCapabilities p = info.getCapabilitiesForType("video/x-vnd.on2.vp9"); eq(p.profileLevels.length + " " + p.profileLevels[0].profile, "1 " + MediaCodecInfo.CodecProfileLevel.VP9Profile0);
            eq(new MediaCodecList(MediaCodecList.REGULAR_CODECS).findDecoderForFormat(MediaFormat.createVideoFormat("video/x-vnd.on2.vp9", 1920, 1080)), info.getName());
            byte[][] packets = { { (byte) 130, 73, (byte) 131, 66, 0, 3, (byte) 240, 3, (byte) 246, 0, 56, 36, 28, 24, 0, 0, 0, 32, 0, 0, 120, (byte) 185, (byte) 255, (byte) 255, (byte) 251, (byte) 250, 32, 6, 63, (byte) 255, (byte) 255, (byte) 252, 24, (byte) 225, (byte) 195, (byte) 255, (byte) 255, (byte) 254, (byte) 220, 80, 102, 107, 16, (byte) 144, 0 }, { (byte) 134, 0, 64, (byte) 146, (byte) 156, 0, 64, 0, 0, 2, 0, 0, 84, 112 } };
            MediaCodec c = MediaCodec.createDecoderByType("video/x-vnd.on2.vp9"); c.configure(MediaFormat.createVideoFormat("video/x-vnd.on2.vp9", 64, 64), null, null, 0); c.start();
            MediaCodec.BufferInfo b = new MediaCodec.BufferInfo(); StringBuilder o = new StringBuilder(); int sent = 0, got = 0; boolean eos = false;
            for (long till = System.nanoTime() + 5_000_000_000L; System.nanoTime() < till && got < 3; ) {
                int i = c.dequeueInputBuffer(1000);
                if (i >= 0) {
                    if (sent < 3) { byte[] d = packets[Math.min(sent, 1)]; c.getInputBuffer(i).put(d); c.queueInputBuffer(i, 0, d.length, sent++ * 100000L, 0); }
                    else if (!eos) { eos = true; c.queueInputBuffer(i, 0, 0, 0, MediaCodec.BUFFER_FLAG_END_OF_STREAM); }
                }
                int k = c.dequeueOutputBuffer(b, 1000);
                if (k >= 0) {
                    if (b.size > 0) { java.nio.ByteBuffer y = c.getOutputBuffer(k); o.append(y.get(0) & 255).append('/').append(y.get(4096) & 255).append('/').append(y.get(4096 + 1024) & 255).append(' '); got++; }
                    c.releaseOutputBuffer(k, false);
                }
            }
            eq(o.toString(), "86/156/103 86/156/103 86/156/103 ");
            eq(c.getOutputFormat().getInteger(MediaFormat.KEY_WIDTH) + "x" + c.getOutputFormat().getInteger(MediaFormat.KEY_HEIGHT), "64x64");
            c.release();
        });
        s.test("a codec that is flushed while somebody waits for it", () -> {
            MediaCodec c = MediaCodec.createDecoderByType("video/avc"); c.configure(MediaFormat.createVideoFormat("video/avc", 64, 48), null, null, 0); c.start();
            Throwable[] bad = new Throwable[2]; boolean[] end = new boolean[1]; Thread[] t = new Thread[2];
            for (int k = 0; k < 2; k++) { int n = k; t[k] = new Thread(() -> { MediaCodec.BufferInfo b = new MediaCodec.BufferInfo(); try { while (!end[0]) if (n == 0) c.dequeueOutputBuffer(b, 500); else c.dequeueInputBuffer(500); } catch (Throwable e) { bad[n] = e; } }); t[k].start(); }
            for (int i = 0; i < 100; i++) { c.flush(); if (i % 10 == 0) Thread.sleep(1); }
            end[0] = true; for (Thread x : t) x.join();
            int[] got = { 7 }; Thread w = new Thread(() -> got[0] = c.dequeueOutputBuffer(new MediaCodec.BufferInfo(), -1)); w.start(); Thread.sleep(20); c.flush(); w.join(2000); eq(got[0], MediaCodec.INFO_TRY_AGAIN_LATER);
            // as VLC does it: a mark, a flush, and then it waits until the other thread, which waits without an end, has seen the mark
            Object lock = new Object(); boolean[] mark = new boolean[2]; int[] seen = { 0 };
            Thread v = new Thread(() -> { while (true) { synchronized (lock) { if (mark[1]) return; if (mark[0]) { mark[0] = false; seen[0]++; lock.notifyAll(); } } c.dequeueOutputBuffer(new MediaCodec.BufferInfo(), -1); } }); v.start();
            for (int i = 0; i < 60; i++) { if (i % 3 == 0) Thread.sleep(1); synchronized (lock) { mark[0] = true; c.flush(); long till = System.nanoTime() + 1000000000L; while (mark[0] && System.nanoTime() < till) lock.wait(100); } if (seen[0] <= i) break; }
            eq(seen[0], 60); synchronized (lock) { mark[1] = true; } c.flush(); v.join(2000); eq(v.isAlive(), false);
            c.release(); eq(bad[0], null); eq(bad[1], null);
        });
        if (Sound.class.getClassLoader().getResource("lib/arm64-v8a/libmedia_test.so") != null) s.test("AImageReader", () -> { System.loadLibrary("media_test"); try (AssetFileDescriptor a = s.getResources().openRawResourceFd(R.raw.mp4_video)) { eq(pictureNdk(a.getParcelFileDescriptor().getFd(), a.getStartOffset(), a.getLength()), 0); } });
        if (Sound.class.getClassLoader().getResource("lib/arm64-v8a/libmedia_test.so") != null) s.test("AMediaCodec", () -> {
            System.loadLibrary("media_test"); try (AssetFileDescriptor a = s.getResources().openRawResourceFd(R.raw.mp4_video); AssetFileDescriptor h = s.getResources().openRawResourceFd(R.raw.hevc_video)) { eq(ndk(h.getParcelFileDescriptor().getFd(), h.getStartOffset(), h.getLength()), 0); eq(ndk(a.getParcelFileDescriptor().getFd(), a.getStartOffset(), a.getLength()), 0); }
        });
        s.test("music in the media store", () -> {
            File d = new File(Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_MUSIC), "test"); d.mkdirs(); android.content.ContentResolver c = s.getContentResolver();
            String[] n = { "a.m4a", "b.ogg" }; int[] id = { R.raw.m4a_titles, R.raw.ogg_titles };
            for (int i = 0; i < 2; i++) try (InputStream in = s.getResources().openRawResource(id[i]); FileOutputStream o = new FileOutputStream(new File(d, n[i]))) { o.write(Suite.all(in)); }
            Uri u = android.provider.MediaStore.Audio.Media.EXTERNAL_CONTENT_URI; long[] of = new long[2]; Uri[] at = new Uri[2];
            try (android.database.Cursor q = c.query(u, new String[] { "_id", "title", "artist", "album", "track", "year", "album_id", "duration" }, "_data LIKE ?", new String[] { d + "/%" }, "_display_name")) {
                eq(q.getCount(), 2);
                for (int i = 0; q.moveToNext(); i++) { eq(q.getString(1) + "|" + q.getString(2) + "|" + q.getString(3) + "|" + q.getInt(4) + "|" + q.getInt(5), "Hujan é|Langit|Awan|" + (i == 0 ? 3 : 2003) + "|2021"); of[i] = q.getLong(6); near(q.getLong(7), 400, 60); at[i] = android.content.ContentUris.withAppendedId(u, q.getLong(0)); }
            }
            eq(of[0], of[1]);
            try (InputStream i = c.openInputStream(android.content.ContentUris.withAppendedId(Uri.parse("content://media/external/audio/albumart"), of[0]))) { eq(android.graphics.BitmapFactory.decodeStream(i).getWidth(), 32); }
            if (Build.VERSION.SDK_INT >= 29) { eq(c.loadThumbnail(at[0], new android.util.Size(16, 16), null) != null, true); try { c.loadThumbnail(at[1], new android.util.Size(16, 16), null); eq(1, 2); } catch (IOException e) { } }
            File v = new File(d, "c.mp4"); try (InputStream in = s.getResources().openRawResource(R.raw.mp4_video); FileOutputStream o = new FileOutputStream(v)) { o.write(Suite.all(in)); }
            if (Build.VERSION.SDK_INT >= 29) { android.graphics.Bitmap b = android.media.ThumbnailUtils.createVideoThumbnail(v, new android.util.Size(48, 80), null); eq(b.getWidth() + "x" + b.getHeight(), "48x80"); }
            for (File f : d.listFiles()) f.delete(); d.delete();
        });
        s.test("the sounds of the device", () -> {
            // an app that lists them takes the first one without a look: there is one of each kind, it has a name, and it can be opened and played
            for (int t : new int[] { RingtoneManager.TYPE_RINGTONE, RingtoneManager.TYPE_NOTIFICATION, RingtoneManager.TYPE_ALARM }) {
                RingtoneManager m = new RingtoneManager(s); m.setType(t); android.database.Cursor c = m.getCursor();
                eq(c.getCount(), 1); eq(c.moveToFirst(), true); String name = c.getString(RingtoneManager.TITLE_COLUMN_INDEX); eq(name, t == RingtoneManager.TYPE_RINGTONE ? "Ringtone" : t == RingtoneManager.TYPE_NOTIFICATION ? "Notification sound" : "Alarm sound"); eq(c.getString(RingtoneManager.URI_COLUMN_INDEX).startsWith("content://media/internal/audio/media"), true);
                Uri u = m.getRingtoneUri(0); eq(u != null, true); eq(m.getRingtonePosition(u), 0); eq(RingtoneManager.getActualDefaultRingtoneUri(s, t).getPath(), u.getPath()); eq(RingtoneManager.getRingtone(s, u).getTitle(s), name);
                eq(s.getContentResolver().getType(u), "audio/x-wav"); MediaPlayer p = MediaPlayer.create(s, u); eq(p.getDuration() > 500, true); p.release();
                try (android.database.Cursor d = s.getContentResolver().query(u, new String[] { "_data", "duration", "_size" }, null, null, null)) { eq(d.moveToFirst(), true); eq(new File(d.getString(0)).length(), d.getLong(2)); eq(d.getLong(1) > 500, true); }
            }
            Uri none = Uri.parse("content://media/internal/audio/media/77"); try (InputStream i = s.getContentResolver().openInputStream(none)) { throw new AssertionError("opened"); } catch (FileNotFoundException e) { }
            eq(s.getContentResolver().delete(Uri.parse("content://media/internal/audio/media/1"), null, null), 0);
        });
        s.test("ringtone and vibrator", () -> {
            Uri u = RingtoneManager.getDefaultUri(RingtoneManager.TYPE_NOTIFICATION); Ringtone r = RingtoneManager.getRingtone(s, u); r.setStreamType(AudioManager.STREAM_NOTIFICATION); r.play(); Thread.sleep(50); eq(r.isPlaying(), true); r.stop(); eq(r.isPlaying(), false); eq(r.getTitle(s) != null, true);
            MediaPlayer p = MediaPlayer.create(s, RingtoneManager.getDefaultUri(RingtoneManager.TYPE_ALARM)); eq(p != null, true); eq(p.getDuration() > 0, true); p.release();
            Vibrator v = (Vibrator) s.getSystemService(android.content.Context.VIBRATOR_SERVICE); v.vibrate(20); v.vibrate(VibrationEffect.createOneShot(20, VibrationEffect.DEFAULT_AMPLITUDE)); v.vibrate(new long[] { 0, 10, 10, 10 }, -1); v.cancel(); v.hasAmplitudeControl(); v.hasVibrator();
        });
        s.test("equalizer", () -> {
            AudioTrack t = new AudioTrack(AudioManager.STREAM_MUSIC, 48000, AudioFormat.CHANNEL_OUT_STEREO, AudioFormat.ENCODING_PCM_16BIT, 48000, AudioTrack.MODE_STREAM);
            android.media.audiofx.Equalizer e = new android.media.audiofx.Equalizer(0, t.getAudioSessionId()); eq(e.getNumberOfBands(), (short) 5); eq(Arrays.toString(e.getBandLevelRange()), "[-1500, 1500]"); eq(e.getCenterFreq((short) 2), 910000); eq(e.getBand(1000000), (short) 2); eq(Arrays.toString(e.getBandFreqRange((short) 0)), "[30000, 120000]");
            eq(e.getNumberOfPresets(), (short) 10); eq(e.getPresetName((short) 9), "Rock"); e.usePreset((short) 9); eq(e.getCurrentPreset(), (short) 9); eq(e.getBandLevel((short) 0), (short) 500); e.setBandLevel((short) 0, (short) -300); eq(e.getBandLevel((short) 0), (short) -300); eq(e.getProperties().numBands, (short) 5);
            try { e.setBandLevel((short) 7, (short) 0); eq(1, 2); } catch (IllegalArgumentException x) { } eq(e.setEnabled(true), 0); eq(e.getEnabled(), true); eq(e.hasControl(), true); eq(e.getDescriptor().type, android.media.audiofx.AudioEffect.EFFECT_TYPE_EQUALIZER);
            if (android.os.Build.VERSION.SDK_INT >= 28) {
                android.media.audiofx.DynamicsProcessing.Config.Builder k = new android.media.audiofx.DynamicsProcessing.Config.Builder(0, 2, false, 0, false, 0, true, 3, true);
                android.media.audiofx.DynamicsProcessing.Eq q = new android.media.audiofx.DynamicsProcessing.Eq(true, true, 3); for (int i = 0; i < 3; i++) q.setBand(i, new android.media.audiofx.DynamicsProcessing.EqBand(true, 100f * (i + 1), i));
                android.media.audiofx.DynamicsProcessing d = new android.media.audiofx.DynamicsProcessing(0, t.getAudioSessionId(), k.setPostEqAllChannelsTo(q).build()); eq(d.getChannelCount(), 2); eq(d.setEnabled(true), 0);
                eq(d.getPostEqByChannelIndex(1).getBandCount(), 3); eq(d.getPostEqBandByChannelIndex(0, 2).getCutoffFrequency(), 300f); d.setPostEqBandAllChannelsTo(1, new android.media.audiofx.DynamicsProcessing.EqBand(true, 200f, -4.5f)); eq(d.getPostEqBandByChannelIndex(1, 1).getGain(), -4.5f);
                d.setInputGainAllChannelsTo(-3f); eq(d.getInputGainByChannelIndex(0), -3f); eq(d.getLimiterByChannelIndex(0).isInUse(), true); eq(d.getConfig().isPostEqInUse(), true); d.release();
            }
            android.media.audiofx.BassBoost b = new android.media.audiofx.BassBoost(0, t.getAudioSessionId()); eq(b.getStrengthSupported(), true); b.setStrength((short) 700); eq(b.getRoundedStrength(), (short) 700); b.setEnabled(true); android.media.audiofx.LoudnessEnhancer l = new android.media.audiofx.LoudnessEnhancer(t.getAudioSessionId()); l.setTargetGain(600); eq(l.getTargetGain(), 600f); l.setEnabled(true);
            t.play(); t.write(new short[9600], 0, 9600); Thread.sleep(60); eq(t.getPlaybackHeadPosition() > 0, true); e.release(); b.release(); l.release(); t.release(); eq(android.media.audiofx.AudioEffect.queryEffects().length >= 3, true);
            eq(((AudioManager) s.getSystemService(android.content.Context.AUDIO_SERVICE)).getParameters("what"), "");
        });
        s.test("tones", () -> { ToneGenerator g = new ToneGenerator(AudioManager.STREAM_MUSIC, 80); eq(g.startTone(ToneGenerator.TONE_DTMF_5, 100), true); eq(g.startTone(ToneGenerator.TONE_PROP_BEEP), true);
            // without a time it goes on until somebody ends it
            AudioManager m = s.getSystemService(AudioManager.class); eq(g.startTone(ToneGenerator.TONE_DTMF_5), true); android.os.SystemClock.sleep(300); eq(m.isMusicActive(), true); g.stopTone(); eq(m.isMusicActive(), false); g.release(); });
    }
}
