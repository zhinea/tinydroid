package tinydroid;

import android.os.SystemProperties;
import android.util.Log;
import java.io.*;
import java.net.*;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.time.Instant;
import java.util.List;
import java.util.UUID;
import org.json.*;

/**
 * Statistics, when somebody has turned them on in Settings: from then on it reports to PostHog once a day how well Tinydroid ran, what has crashed, and what kind of computer this is. All that is sent
 * is in `message`, and docs/privacy.md says it in words.
 * Only the packages of this project know where to send it. Any other Tinydroid sends nothing and says nothing about it.
 */
public final class Stats {
    /** What is sent, in words, and how to turn it off */
    public static final String PAGE = "https://github.com/zhinea/tinydroid/blob/main/docs/privacy.md";
    /**
     * From the host (host/src/tally.rs), which writes only while they are on. The first line: the most memory in KiB, pictures, for how many ns they followed each other, crashes. The second one, with tabs: the
     * system, GB of memory, the processor, its threads, its kind, the graphics card. Then for each crash: the day, how often, the version of Tinydroid, the app, its version, the kind, the place, the graphics card.
     */
    private static final File TALLY = new File("/data/system/tally");
    /** Where to, the key for it, the version of Tinydroid, the system that it runs on */
    private static String[] to() { return SystemProperties.get("tinydroid.stats", "").split(" "); }
    /** Could this Tinydroid send any? */
    public static boolean can() { return to().length == 4; }
    private static boolean online() { return can() && SystemProperties.get("tinydroid.net", "").equals("true"); }
    public static boolean on() { return Prefs.stats().length() > 1; }
    /** Whoever turns them off is forgotten here, and gets another number if they are ever turned on again. */
    public static void on(boolean yes) {
        if (!yes || !on()) Prefs.stats(yes ? UUID.randomUUID().toString() : "0");
        Prefs.told(yes);
        if (!yes) TALLY.delete();
    }
    /** The home screen is there: what was counted since the last time goes out, once a day. */
    public static void send() {
        String day = Long.toString(System.currentTimeMillis() / 86400000);
        if (!online() || !on() || !TALLY.exists() || Prefs.sent().equals(day)) return;
        new Thread(() -> { try { post(day); } catch (IOException | JSONException | RuntimeException e) { Log.i("Stats", "not sent: " + e); } }, "stats").start();
    }
    private static JSONObject message(String version, Instant now) throws IOException, JSONException {
        List<String> l = Files.readAllLines(TALLY.toPath(), StandardCharsets.UTF_8);
        String[] n = l.get(0).trim().split(" "), pc = l.size() > 1 ? l.get(1).split("\t", -1) : new String[0];
        long kb = Long.parseLong(n[0]), pictures = Long.parseLong(n[1]), ns = Long.parseLong(n[2]);
        JSONObject p = new JSONObject().put("ram_mb", (kb + 512) / 1024).put("crashes", Long.parseLong(n[3]));
        if (ns > 0) p.put("fps", Math.round(pictures * 1e9 / ns));
        JSONArray all = new JSONArray().put(event("day", Prefs.stats(), now, version, p, pc, pc.length == 6 ? pc[5] : ""));
        // a crash does not carry the ID of the device but one of its own, and of its time nothing but the day
        for (int i = 2; i < l.size(); i++) {
            String[] c = l.get(i).split("\t", -1);
            if (c.length == 8) all.put(event("crash", UUID.randomUUID().toString(), Instant.ofEpochSecond(Long.parseLong(c[0]) * 86400 + 43200), c[2],
                new JSONObject().put("app", c[3]).put("app_version", c[4]).put("kind", c[5]).put("at", c[6]).put("times", Long.parseLong(c[1])), pc, c[7]));
        }
        return new JSONObject().put("created_at", now.toString()).put("batch", all);
    }
    private static JSONObject event(String name, String who, Instant when, String version, JSONObject p, String[] pc, String gpu) throws JSONException {
        // (PostHog keeps the address that a message names, and that of the sender only if there is none)
        p.put("version", version).put("system", to()[3]).put("$ip", "0.0.0.0").put("$geoip_disable", true);
        if (pc.length == 6) p.put("os", pc[0]).put("pc_ram_gb", Long.parseLong(pc[1])).put("cpu", pc[2]).put("threads", Long.parseLong(pc[3])).put("arch", pc[4]);
        if (!gpu.isEmpty()) p.put("gpu", gpu);
        // a number for this event, made of its time and of chance (UUID version 7)
        UUID r = UUID.randomUUID(), u = new UUID(when.toEpochMilli() << 16 | 0x7000 | r.getMostSignificantBits() & 0xfff, r.getLeastSignificantBits());
        return new JSONObject().put("event", name).put("uuid", u.toString()).put("distinct_id", who).put("timestamp", when.toString()).put("options", new JSONObject().put("process_person_profile", false)).put("properties", p);
    }
    private static void post(String day) throws IOException, JSONException {
        String[] to = to();
        Instant now = Instant.now();
        String m = message(to[2], now).toString();
        byte[] b = m.getBytes(StandardCharsets.UTF_8);
        HttpURLConnection c = (HttpURLConnection) new URL(to[0] + "/i/v1/analytics/events").openConnection();
        try {
            c.setConnectTimeout(20000); c.setReadTimeout(20000);
            c.setDoOutput(true); c.setFixedLengthStreamingMode(b.length);
            // (without a User-Agent the library would write one that tells more)
            String[] h = { "Authorization", "Bearer " + to[1], "Content-Type", "application/json", "User-Agent", "tinydroid/" + to[2], "PostHog-Sdk-Info", "tinydroid/" + to[2], "PostHog-Request-Id", UUID.randomUUID().toString(), "PostHog-Attempt", "1", "PostHog-Request-Timestamp", now.toString() };
            for (int i = 0; i < h.length; i += 2) c.setRequestProperty(h[i], h[i + 1]);
            try (OutputStream o = c.getOutputStream()) { o.write(b); }
            int r = c.getResponseCode();
            Log.i("Stats", "answer " + r + " to " + m);
            // what is wrong today is wrong for the whole day; if only the server is busy, the next home screen tries again
            if (r == 408 || r == 429 || r >= 500) return;
            Prefs.sent(day);
            if (r == 200) TALLY.delete();
        } finally { c.disconnect(); }
    }
}
