package id.tinydroid.audio;

import android.app.Activity;
import android.media.AudioFormat;
import android.media.AudioTrack;
import android.os.Bundle;
import android.util.Log;
import android.widget.Button;

public class Pulse extends Activity {
    private Button play;
    private AudioTrack track;

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        play = new Button(this);
        play.setOnClickListener(v -> begin());
        setContentView(play);
        begin();
    }

    private void begin() {
        play.setEnabled(false);
        play.setText("PCM 48 kHz");
        play.postDelayed(() -> burst(96), 300);
    }

    // Different low-level signals on both channels make swaps and truncation visible in the WAV.
    private void burst(int frames) {
        if (isDestroyed()) return;
        short[] data = new short[frames * 2];
        for (int i = 0; i < frames; i++) {
            data[i * 2] = (short) ((i & 16) == 0 ? 8 : -8);
            data[i * 2 + 1] = (short) ((i & 32) == 0 ? -4 : 4);
        }
        AudioFormat format = new AudioFormat.Builder().setSampleRate(48000)
                .setChannelMask(AudioFormat.CHANNEL_OUT_STEREO).setEncoding(AudioFormat.ENCODING_PCM_16BIT).build();
        track = new AudioTrack.Builder().setAudioFormat(format).setTransferMode(AudioTrack.MODE_STATIC)
                .setBufferSizeInBytes(data.length * 2).build();
        if (track.write(data, 0, data.length) != data.length) throw new AssertionError("short write");
        track.play();
        play.postDelayed(() -> {
            if (track == null) return;
            int head = track.getPlaybackHeadPosition();
            if (head != frames) throw new AssertionError("played " + head + " of " + frames);
            track.release();
            track = null;
            Log.i("Pulse", "played " + head);
            if (frames == 96) burst(48000);
            else {
                play.setText("96 + 48000 frames OK");
                play.setEnabled(true);
            }
        }, frames / 48 + 300);
    }

    @Override protected void onDestroy() {
        if (track != null) { track.release(); track = null; }
        super.onDestroy();
    }
}
