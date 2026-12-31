package tinydroid;

import android.view.*;
import java.io.*;
import java.util.*;

import static tinydroid.Sys.tr;

/** What the keys of the computer do in an app: a file for each app, with a line for each key. core/src/keymap.rs says what the lines mean, and goes by them. */
final class Keymap {
    private static final File DIR = new File("/data/system/keys");
    private static final List<String> DOES = Arrays.asList("tap", "swipe", "stick", "key");
    /** How many keys and how many numbers for its place each of them has */
    private static final int[] KEYS = { 1, 1, 4, 2 }, PLACES = { 2, 4, 3, 0 };

    /** One line. Of the two keys of "key" the second one is what the app gets; those of a stick are up, left, down and right. */
    static final class Entry {
        final String does; final int[] keys; final float[] at;
        Entry(String does, int[] keys, float... at) { this.does = does; this.keys = keys; this.at = at; for (int i = 0; i < at.length; i++) at[i] = Math.max(0, Math.min(1, at[i])); }
        /** null: nobody understands it, and the core does not either */
        static Entry of(String l) {
            String[] w = l.trim().split("\\s+");
            int d = DOES.indexOf(w[0]);
            if (d < 0 || w.length < 1 + KEYS[d] + PLACES[d]) return null;
            int[] k = new int[KEYS[d]]; float[] p = new float[PLACES[d]];
            try {
                for (int i = 0; i < k.length; i++) { k[i] = Integer.parseInt(w[1 + i]); if (k[i] < 1 || k[i] > 999) return null; }
                for (int i = 0; i < p.length; i++) { p[i] = Float.parseFloat(w[1 + k.length + i]); if (!(p[i] >= 0 && p[i] <= 1)) return null; }
            } catch (NumberFormatException e) { return null; }
            Entry e = new Entry(w[0], k, p);
            for (int x : e.pressed()) if (x == KeyEvent.KEYCODE_HOME || x == KeyEvent.KEYCODE_BACK) return null;
            return e;
        }
        boolean is(String what) { return does.equals(what); }
        /** Those that somebody presses for it */
        int[] pressed() { return is("key") ? new int[] { keys[0] } : keys; }
        /** The first of its keys that this one has, too; 0: none */
        int meets(Entry e) { for (int k : pressed()) for (int o : e.pressed()) if (k == o) return k; return 0; }
        String name() { StringBuilder b = new StringBuilder(); for (int k : keys) b.append(b.length() == 0 ? "" : is("key") ? " → " : " ").append(Keymap.name(k)); return b.toString(); }
        @Override public String toString() { StringBuilder b = new StringBuilder(does); for (int k : keys) b.append(' ').append(k); for (float p : at) b.append(String.format(Locale.ROOT, " %.4f", p)); return b.toString(); }
    }

    final String pkg;
    /** Does it count? One that is off is kept. */
    boolean on = true;
    final ArrayList<Entry> all = new ArrayList<>();
    Keymap(String pkg) {
        this.pkg = pkg;
        File f = new File(DIR, pkg);
        if (f.exists()) try { for (String l : Apps.read(f).split("\n")) { Entry e = Entry.of(l); if (e != null) all.add(e); else if (l.trim().equals("off")) on = false; } } catch (IOException e) { }
    }
    /** One without any keys is none. */
    void write() {
        StringBuilder b = new StringBuilder(on ? "" : "off\n");
        for (Entry e : all) b.append(e).append('\n');
        if (all.isEmpty()) new File(DIR, pkg).delete(); else Apps.write(new File(DIR, pkg), b.toString().getBytes());
    }
    static void delete(String pkg) { new File(DIR, pkg).delete(); }
    /** The apps that have one (a name with ~ is a file that was not finished) */
    static List<String> apps() { ArrayList<String> r = new ArrayList<>(); String[] l = DIR.list(); if (l != null) for (String s : l) if (!s.endsWith("~")) r.add(s); return r; }

    /** What stands on a key */
    static String name(int k) {
        switch (k) {
            case KeyEvent.KEYCODE_DPAD_UP: return "↑"; case KeyEvent.KEYCODE_DPAD_DOWN: return "↓"; case KeyEvent.KEYCODE_DPAD_LEFT: return "←"; case KeyEvent.KEYCODE_DPAD_RIGHT: return "→";
            case KeyEvent.KEYCODE_SPACE: return tr("Space"); case KeyEvent.KEYCODE_DEL: return "Backspace"; case KeyEvent.KEYCODE_FORWARD_DEL: return "Delete";
            case KeyEvent.KEYCODE_MOVE_HOME: return "Home"; case KeyEvent.KEYCODE_MOVE_END: return "End";
        }
        char c = KeyCharacterMap.load(KeyCharacterMap.VIRTUAL_KEYBOARD).getDisplayLabel(k);
        if (c > ' ') return String.valueOf(c);
        String s = KeyEvent.keyCodeToString(k).replace("KEYCODE_", "").replace('_', ' ');
        return s.charAt(0) + s.substring(1).toLowerCase(Locale.ROOT);
    }
}
