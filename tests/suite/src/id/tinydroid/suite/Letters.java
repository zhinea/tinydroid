package id.tinydroid.suite;

import android.app.Activity;
import android.graphics.*;
import android.text.*;
import android.widget.*;
import java.util.*;
import static id.tinydroid.suite.Suite.eq;

/** Texts in many scripts: which glyphs stand where, where lines end, where the caret goes. */
public class Letters {
    static final int[] WORDS = { android.R.string.copy, android.R.string.cancel, android.R.string.selectAll };
    /** The first sentence of the Universal Declaration of Human Rights */
    static final String[][] TEXTS = {
        {"de", "Alle Menschen sind frei und gleich an Würde und Rechten geboren."},
        {"fr", "Tous les êtres humains naissent libres et égaux en dignité et en droits."},
        {"pl", "Wszyscy ludzie rodzą się wolni i równi pod względem swej godności i swych praw."},
        {"ru", "Все люди рождаются свободными и равными в своём достоинстве и правах."},
        {"tr", "Bütün insanlar hür, haysiyet ve haklar bakımından eşit doğarlar. fi İı"},
        {"vi", "Tất cả mọi người sinh ra đều được tự do và bình đẳng về nhân phẩm và quyền."},
        {"el", "Όλοι οι άνθρωποι γεννιούνται ελεύθεροι και ίσοι στην αξιοπρέπεια και τα δικαιώματα."},
        {"ar", "يولد جميع الناس أحرارًا متساوين في الكرامة والحقوق (المادة 1) سنة 1948."},
        {"he", "כל בני האדם נולדו בני חורין ושווים בערכם ובזכויותיהם (סעיף 1). בְּרֵאשִׁית"},
        {"fa", "تمام افراد بشر آزاد به دنیا می‌آیند و از لحاظ حیثیت و حقوق با هم برابرند."},
        {"ur", "تمام انسان آزاد اور حقوق و عزت کے اعتبار سے برابر پیدا ہوئے ہیں۔"},
        {"hi", "सभी मनुष्यों को गौरव और अधिकारों के मामले में जन्मजात स्वतन्त्रता और समानता प्राप्त है।"},
        {"bn", "সমস্ত মানুষ স্বাধীনভাবে সমান মর্যাদা এবং অধিকার নিয়ে জন্মগ্রহণ করে।"},
        {"ta", "மனிதப் பிறிவியினர் சகலரும் சுதந்திரமாகவே பிறக்கின்றனர்; அவர்கள் கௌரவத்திலும் சமமானவர்கள்."},
        {"te", "ప్రతిపత్తిస్వత్వముల విషయమున మానవులెల్లరును జన్మతః స్వతంత్రులును సమానులును నగుదురు."},
        {"ml", "മനുഷ്യരെല്ലാവരും തുല്യാവകാശങ്ങളോടും അന്തസ്സോടും സ്വാതന്ത്ര്യത്തോടുംകൂടി ജനിച്ചിട്ടുള്ളവരാണ്."},
        {"th", "มนุษย์ทั้งหลายเกิดมามีอิสระและเสมอภาคกันในเกียรติศักดิ์และสิทธิต่างมีเหตุผลและมโนธรรม"},
        {"lo", "ມະນຸດທຸກຄົນເກີດມາມີສິດເສລີພາບແລະສະເໝີໜ້າກັນໃນທາງກຽດຕິສັກແລະທາງສິດດ້ວຍ"},
        {"km", "មនុស្សទាំងអស់កើតមកមានសេរីភាពនិងភាពស្មើៗគ្នាក្នុងសិទ្ធិនិងសេចក្ដីថ្លៃថ្នូរ"},
        {"my", "လူတိုင်းသည် တူညီ လွတ်လပ်သော ဂုဏ်သိက္ခာဖြင့် လည်းကောင်း၊ တူညီလွတ်လပ်သော အခွင့်အရေးများဖြင့် လည်းကောင်း"},
        {"ja", "すべての人間は、生まれながらにして自由であり、かつ、尊厳と権利とについて平等である。直骨"},
        {"zh-Hans", "人人生而自由，在尊严和权利上一律平等。他们赋有理性和良心。直骨"},
        {"zh-Hant", "人人生而自由，在尊嚴和權利上一律平等。他們賦有理性和良心。直骨"},
        {"ko", "모든 인간은 태어날 때부터 자유로우며 그 존엄과 권리에 있어 동등하다. 한글 直骨"},
        {"am", "የሰው ልጅ ሁሉ ሲወለድ ነጻና በክብርና በመብትም እኩልነት ያለው ነው።"},
        {"bo", "འགྲོ་བ་མིའི་རིགས་རྒྱུད་ཡོངས་ལ་སྐྱེས་ཙམ་ཉིད་ནས་ཆེ་མཐོངས་དང༌།"},
        {"en", "👨‍👩‍👧‍👦 👍🏽 🇮🇩🇩🇪 1️⃣ ❤️ ☎ mixed with عربي and עברית 😀 한 e\u0301"} };
    /** --prop debug.page=<size of the letters>: a page with all of them, to look at */
    static void page(Activity a, float size, int from) {
        LinearLayout l = new LinearLayout(a); l.setOrientation(LinearLayout.VERTICAL); l.setBackgroundColor(-1); l.setPadding(16, 60, 16, 0);
        for (int i = from; i < TEXTS.length; i++) {
            TextView v = new TextView(a); v.setTextLocale(Locale.forLanguageTag(TEXTS[i][0])); v.setTextSize(size); v.setTextColor(0xff000000); v.setText(TEXTS[i][1]); v.setPadding(0, 0, 0, 8);
            l.addView(v, -1, -2);
        }
        String w = ""; for (int i : WORDS) w += a.getString(i) + " "; EditText e = new EditText(a); e.setText(w + android.text.format.Formatter.formatFileSize(a, 12345678) + " " + android.text.format.DateUtils.getRelativeTimeSpanString(System.currentTimeMillis() - 7200000)); l.addView(e, 0);
        a.setContentView(l);
    }
    static Paint paint(String lang) { TextPaint p = new TextPaint(); p.setTextSize(40); p.setTextLocale(Locale.forLanguageTag(lang)); return p; }
    /** Where the letters of a text have ink, as a picture of a line */
    static boolean same(Paint p, String a, Paint q, String b) {
        Bitmap x = Bitmap.createBitmap(400, 100, Bitmap.Config.ARGB_8888), y = Bitmap.createBitmap(400, 100, Bitmap.Config.ARGB_8888);
        new Canvas(x).drawText(a, 20, 60, p); new Canvas(y).drawText(b, 20, 60, q);
        return x.sameAs(y);
    }
    static StaticLayout layout(String lang, String t, int w) { return StaticLayout.Builder.obtain(t, 0, t.length(), (TextPaint) paint(lang), w).build(); }
    /** Fonts for other scripts are those of the computer: what has none is not looked at. */
    static void all(Suite s) {
        s.test("letters: Arabic and Hebrew", () -> {
            Paint p = paint("ar");
            // both directions in one line: the first letter says what the paragraph is
            StaticLayout l = layout("en", "abc \u05d0\u05d1\u05d2 12 \u05d3 def", 2000);
            eq(l.getParagraphDirection(0), 1); eq(l.isRtlCharAt(5), true); eq(l.isRtlCharAt(8), false);
            if (!(l.getPrimaryHorizontal(5) > l.getPrimaryHorizontal(6) && l.getPrimaryHorizontal(4) < l.getPrimaryHorizontal(14))) throw new AssertionError("Hebrew runs to the right");
            l = layout("en", "\u05d0\u05d1 (abc) \u05d2", 2000);
            eq(l.getParagraphDirection(0), -1);
            if (!(l.getPrimaryHorizontal(0) > l.getPrimaryHorizontal(4) && l.getPrimaryHorizontal(5) < l.getPrimaryHorizontal(6))) throw new AssertionError("order in a line from right to left");
            if (!p.hasGlyph("\u0633")) return;
            // letters change with their neighbours, also when the text is drawn in two parts
            String t = "\u0633\u0644\u0645\u0647";
            float apart = 0; for (int i = 0; i < 4; i++) apart += p.measureText(t, i, i + 1);
            float whole = p.getRunAdvance(t, 0, 4, 0, 4, true, 4), two = p.getRunAdvance(t, 0, 2, 0, 4, true, 2) + p.getRunAdvance(t, 2, 4, 0, 4, true, 4);
            if (apart == whole || Math.abs(two - whole) > 2) throw new AssertionError(apart + " " + whole + " " + two);
            // also in a very long line
            float[] few = new float[14], all = new float[69999]; p.getTextWidths(t + " " + t + " " + t, few); p.getTextWidths(String.join(" ", Collections.nCopies(14000, t)), all);
            for (int i = 5; i < 9; i++) if (Math.abs(all[all.length - 14 + i] - few[i]) > 0.5f) throw new AssertionError("letter " + i + ": " + all[all.length - 14 + i] + " " + few[i]);
            // lam and alef are one glyph, and the caret goes through its middle. (The font of Windows has two that fit into each other)
            float[] w = new float[2]; p.getTextWidths("\u0644\u0627", w); if (!SEGOE) eq(w[1], 0f);
            float half = p.getRunAdvance("\u0644\u0627", 0, 2, 0, 2, true, 1); if (w[1] == 0f && (half < w[0] * 0.4f || half > w[0] * 0.6f)) throw new AssertionError("in the middle of " + w[0] + ": " + half);
            // a sign over a letter takes no room
            eq(p.measureText("\u0628\u064e"), p.measureText("\u0628"));
        });
        s.test("letters: scripts of India", () -> {
            Paint p = paint("hi");
            if (!p.hasGlyph("\u0915")) return;
            // the vowel i stands before its letter, and both are one for the caret
            float[] w = new float[3]; p.getTextWidths("\u0915\u093f\u0915", w);
            eq(w[1], 0f); if (!(w[0] > w[2])) throw new AssertionError(w[0] + " " + w[2]);
            eq(p.getTextRunCursor("\u0915\u093f\u0915", 0, 3, false, 0, 0), 2);
            // two letters with the sign between them that takes the vowel away are one glyph
            float k = p.measureText("\u0915\u094d\u0937"); if (!(k < p.measureText("\u0915") + p.measureText("\u0937") - 2)) throw new AssertionError("ksha: " + k);
            p = paint("ta");
            // the vowel o is written around its letter
            if (p.hasGlyph("\u0b95")) { w = new float[2]; p.getTextWidths("\u0b95\u0bca", w); if (!(w[0] > p.measureText("\u0b95") * 1.5f && w[1] == 0)) throw new AssertionError(w[0] + " " + w[1]); }
        });
        s.test("letters: lines without spaces", () -> {
            String[][] words = { {"th", "\u0e21\u0e19\u0e38\u0e29\u0e22\u0e4c", "\u0e17\u0e31\u0e49\u0e07\u0e2b\u0e25\u0e32\u0e22", "\u0e40\u0e01\u0e34\u0e14", "\u0e21\u0e32"}, {"km", "\u1798\u1793\u17bb\u179f\u17d2\u179f", "\u1791\u17b6\u17c6\u1784\u17a2\u179f\u17cb", "\u1780\u17be\u178f"}, {"lo", "\u0ea1\u0eb0\u0e99\u0eb8\u0e94", "\u0e97\u0eb8\u0e81", "\u0e84\u0ebb\u0e99"} };
            for (String[] x : words) {
                String t = String.join("", Arrays.copyOfRange(x, 1, x.length)); Set<Integer> ends = new TreeSet<>(); int at = 0;
                for (int i = 1; i < x.length; i++) ends.add(at += x[i].length());
                Paint p = paint(x[0]); if (!p.hasGlyph(x[1].substring(0, 1))) continue;
                int wide = 0; for (int i = 1; i < x.length; i++) wide = Math.max(wide, (int) Math.ceil(p.measureText(x[i])) + 1);
                StaticLayout l = layout(x[0], t, wide);
                if (l.getLineCount() < 2) throw new AssertionError(x[0] + " has one line");
                for (int i = 0; i < l.getLineCount(); i++) if (!ends.contains(l.getLineEnd(i))) throw new AssertionError(x[0] + ": a line ends at " + l.getLineEnd(i) + ", words at " + ends);
            }
        });
        s.test("letters: Chinese, Japanese, Korean", () -> {
            Paint p = paint("ko");
            // three parts of a syllable are the syllable
            if (p.hasGlyph("\ud55c")) { eq(p.measureText("\u1112\u1161\u11ab"), p.measureText("\ud55c")); eq(same(p, "\u1112\u1161\u11ab", p, "\ud55c"), true); }
            // a comma does not begin a line
            StaticLayout l = layout("ja", "\u3042\u3042\u3042\u3001\u3042", 121); for (int i = 1; i < l.getLineCount(); i++) if (l.getLineStart(i) == 3) throw new AssertionError("a line begins with a comma");
        });
        s.test("letters: Latin with signs, pictures of several characters", () -> {
            Paint p = paint("en");
            eq(p.measureText("e\u0301"), p.measureText("\u00e9")); eq(same(p, "a\u0302\u0301", p, "\u1ea5"), true);
            // Turkish keeps the dot of its i beside an f
            if (same(p, "fi", p, "f\u200ci")) throw new AssertionError("fi is two glyphs"); eq(same(paint("tr"), "fi", p, "f\u200ci"), true);
            if (!p.hasGlyph("\ud83d\udc4d")) return;
            // other fonts of the computer have faces in black and white, and as wide as they like
            eq(p.measureText("\ud83d\ude00"), p.measureText("\ud83d\udc4d"));
            StringBuilder no = new StringBuilder();
            for (String e : new String[] {"\ud83d\udc4d\ud83c\udffd", "\ud83c\uddee\ud83c\udde9", "\ud83d\udc68\u200d\ud83d\udc69\u200d\ud83d\udc67", "1\ufe0f\u20e3"}) {
                if (!p.hasGlyph(e)) { no.append(' ').append(Integer.toHexString(e.codePointAt(0))); continue; }
                int at = p.getTextRunCursor(e + "a", 0, e.length() + 1, false, 0, 0); if (at != e.length()) throw new AssertionError(Integer.toHexString(e.codePointAt(0)) + " ends at " + at);
                // also between letters from right to left
                float w = p.measureText("\ud83d\udc4d"); eq(p.measureText("\u05d0" + e) - p.measureText("\u05d0"), p.measureText(e));
            }
            // (the font of Windows has no flags, and puts a family together from several pictures)
            if (no.length() > 0) android.util.Log.i("Suite", "no picture of its own:" + no); if (no.length() > 0 && !(SEGOE && no.toString().equals(" 1f1ee 1f468"))) throw new AssertionError("no picture of its own:" + no);
        });
        s.test("letters: typing with an input method", () -> {
            Class<?> c = Class.forName("tinydroid.Wm"); java.lang.reflect.Method half = c.getDeclaredMethod("compose", String.class), type = c.getDeclaredMethod("type", String.class); half.setAccessible(true); type.setAccessible(true);
            EditText[] e = new EditText[1]; android.widget.PopupWindow[] w = new android.widget.PopupWindow[1];
            Say on = r -> { java.util.concurrent.CountDownLatch l = new java.util.concurrent.CountDownLatch(1); Throwable[] t = new Throwable[1]; s.runOnUiThread(() -> { try { r.run(); } catch (Throwable x) { t[0] = x; } finally { l.countDown(); } }); l.await(); if (t[0] != null) throw new AssertionError(t[0]); Thread.sleep(60); };
            on.now(() -> { e[0] = new EditText(s); e[0].setText("ab"); e[0].setSelection(1); w[0] = new android.widget.PopupWindow(e[0], 500, 200, true); w[0].showAtLocation(s.getWindow().getDecorView(), 0, 50, 300); });
            Thread.sleep(200); on.now(() -> { e[0].requestFocus(); });
            try {
                // what is worked on stands in the field, underlined, and what comes out of it takes its place
                on.now(() -> half.invoke(null, "\u306b\u307b")); on.now(() -> { eq(e[0].getText().toString(), "a\u306b\u307bb"); eq(android.view.inputmethod.BaseInputConnection.getComposingSpanStart(e[0].getText()), 1); eq(android.view.inputmethod.BaseInputConnection.getComposingSpanEnd(e[0].getText()), 3); });
                on.now(() -> half.invoke(null, "\u65e5\u672c")); on.now(() -> type.invoke(null, "\u65e5\u672c")); on.now(() -> { eq(e[0].getText().toString(), "a\u65e5\u672cb"); eq(android.view.inputmethod.BaseInputConnection.getComposingSpanStart(e[0].getText()), -1); eq(e[0].getSelectionStart(), 3); });
                // and it can be given up
                on.now(() -> half.invoke(null, "x")); on.now(() -> half.invoke(null, "")); on.now(() -> eq(e[0].getText().toString(), "a\u65e5\u672cb"));
                // a letter with its sign, a picture beyond 16 bits
                on.now(() -> type.invoke(null, "\u00e9\ud83d\ude00")); on.now(() -> eq(e[0].getText().toString(), "a\u65e5\u672c\u00e9\ud83d\ude00b"));
                // A paste coming from the host replaces the selection and updates the real Android clipboard.
                java.lang.reflect.Method paste = c.getDeclaredMethod("paste", String.class); paste.setAccessible(true);
                android.content.ClipboardManager clipboard = s.getSystemService(android.content.ClipboardManager.class);
                String pasted = "first\nsecond \u00e9\ud83d\ude00";
                on.now(() -> e[0].selectAll());
                on.now(() -> paste.invoke(null, pasted));
                on.now(() -> { eq(e[0].getText().toString(), pasted); eq(clipboard.getPrimaryClip().getItemAt(0).getText().toString(), pasted); clipboard.clearPrimaryClip(); });
            } finally { on.now(() -> w[0].dismiss()); }
        });
        s.test("letters: from right to left", () -> {
            LinearLayout l = new LinearLayout(s); l.setLayoutDirection(android.view.View.LAYOUT_DIRECTION_RTL); l.setPaddingRelative(10, 0, 30, 0);
            TextView a = new TextView(s), b = new TextView(s); a.setText("a"); b.setText("b"); a.setCompoundDrawablePadding(0);
            LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(50, 20); p.setMarginStart(5); l.addView(a, p); l.addView(b, new LinearLayout.LayoutParams(60, 20));
            l.measure(android.view.View.MeasureSpec.makeMeasureSpec(300, 0x40000000), 0); l.layout(0, 0, 300, 20);
            eq(a.getRight() + " " + a.getLeft() + " " + b.getRight(), "285 235 235"); eq(l.getPaddingLeft(), 30); eq(android.view.Gravity.getAbsoluteGravity(android.view.Gravity.START, 1), android.view.Gravity.RIGHT);
            // an arrow points the other way
            android.graphics.drawable.Drawable d = s.getDrawable(s.getResources().getIdentifier("ic_ab_back_material", "drawable", "android")).mutate(); eq(d.isAutoMirrored(), true);
            Bitmap x = Bitmap.createBitmap(48, 48, Bitmap.Config.ARGB_8888), y = Bitmap.createBitmap(48, 48, Bitmap.Config.ARGB_8888); d.setBounds(0, 0, 48, 48); d.setTint(0xff000000);
            d.setLayoutDirection(0); d.draw(new Canvas(x)); d.setLayoutDirection(1); d.draw(new Canvas(y)); int off = 0; if (x.sameAs(y)) throw new AssertionError("not mirrored");
            for (int i = 0; i < 48 * 48; i++) if (Math.abs((x.getPixel(i % 48, i / 48) >>> 24) - (y.getPixel(47 - i % 48, i / 48) >>> 24)) > 40) off++; if (off > 20) throw new AssertionError(off + " points differ");
        });
        s.test("letters: a question that needs more than two lines", () -> {
            android.app.AlertDialog[] d = { null }; java.util.concurrent.FutureTask<Object> f = new java.util.concurrent.FutureTask<>(() -> Class.forName("tinydroid.Browse").getMethod("show", android.app.AlertDialog.Builder.class).invoke(null,
                new android.app.AlertDialog.Builder(s) { @Override public android.app.AlertDialog create() { return d[0] = super.create(); } }.setTitle("Allow an app with a rather long name to move these 12345 items to trash?").setPositiveButton("Allow", null)));
            s.runOnUiThread(f); f.get(); TextView t = d[0].findViewById(s.getResources().getIdentifier("alertTitle", "id", "android"));
            try { Phonebook.until(s, () -> t.getHeight() > 0); int n = t.getLineCount(); eq(n > 2, true); eq(t.getLayout().getEllipsisCount(n - 1), 0); } finally { s.runOnUiThread(d[0]::dismiss); }
        });
        s.test("letters: the device in another place", () -> {
            Class<?> c = Class.forName("tinydroid.Prefs");
            java.util.function.BiConsumer<String, String> set = (what, v) -> { java.util.concurrent.CountDownLatch l = new java.util.concurrent.CountDownLatch(1); s.runOnUiThread(() -> { try { c.getMethod(what, String.class).invoke(null, v); } catch (Exception e) { throw new RuntimeException(e); } finally { l.countDown(); } }); try { l.await(); } catch (InterruptedException e) { } };
            List<String> told = Collections.synchronizedList(new ArrayList<>());
            android.content.ComponentCallbacks k = new android.content.ComponentCallbacks() {
                public void onConfigurationChanged(android.content.res.Configuration n) { told.add("app " + n.getLocales().toLanguageTags() + " " + n.getLayoutDirection()); }
                public void onLowMemory() { }
            };
            android.content.BroadcastReceiver r = new android.content.BroadcastReceiver() { public void onReceive(android.content.Context x, android.content.Intent i) { told.add(i.getAction().replace("android.intent.action.", "")); } };
            android.content.IntentFilter f = new android.content.IntentFilter("android.intent.action.LOCALE_CHANGED"); f.addAction("android.intent.action.TIMEZONE_CHANGED"); f.addAction("android.intent.action.TIME_SET");
            s.getApplication().registerComponentCallbacks(k); s.registerReceiver(r, f); heard.clear();
            Locale was = Locale.getDefault(); TimeZone zone = TimeZone.getDefault();
            // some computers say how they count the hours (Windows does), and then no language changes it
            String hours = android.provider.Settings.System.getString(s.getContentResolver(), "time_12_24"); boolean said = hours != null && !hours.isEmpty(), day = "24".equals(hours);
            try {
                set.accept("languages", "ar-EG,de-DE");
                wait(told, "app ar-EG,de-DE 1"); wait(told, "LOCALE_CHANGED"); wait(heard, "android.intent.action.LOCALE_CHANGED");
                eq(Locale.getDefault(), new Locale("ar", "EG")); eq(android.os.LocaleList.getDefault().size(), 2);
                eq(s.getResources().getConfiguration().getLayoutDirection(), 1); for (int i = 0; i < 100 && s.getWindow().getDecorView().getLayoutDirection() != 1; i++) Thread.sleep(20); eq(s.getWindow().getDecorView().getLayoutDirection(), 1);
                eq(android.text.format.DateFormat.is24HourFormat(s), day); eq(android.provider.Settings.System.getString(s.getContentResolver(), "system_locales"), "ar-EG,de-DE");
                set.accept("languages", "de-AT"); wait(told, "app de-AT 0");
                // (the app hears of it before its activities do)
                for (int i = 0; i < 100 && !s.getResources().getConfiguration().locale.equals(new Locale("de", "AT")); i++) Thread.sleep(20);
                eq(android.text.format.DateFormat.is24HourFormat(s), !said || day); eq(Calendar.getInstance().getFirstDayOfWeek(), Calendar.MONDAY);
                set.accept("zone", "Asia/Kathmandu"); wait(told, "TIMEZONE_CHANGED"); wait(heard, "android.intent.action.TIMEZONE_CHANGED"); eq(TimeZone.getDefault().getID(), "Asia/Kathmandu"); eq(TimeZone.getDefault().getRawOffset(), 20700000);
                // the clock of a database is on the same wall
                try (android.database.sqlite.SQLiteDatabase d = android.database.sqlite.SQLiteDatabase.create(null); android.database.Cursor q = d.rawQuery("select datetime(1600000000, 'unixepoch', 'localtime')", null)) { q.moveToFirst(); String at = q.getString(0); if (!at.equals("2020-09-13 18:11:40")) { q.requery(); q.moveToFirst(); throw new AssertionError("the clock of a database says " + at + " in " + Suite.prop("persist.sys.timezone") + ", and then " + q.getString(0)); } }
                // what the device says itself is in its language from then on, and in English for the log
                Class<?> h = Class.forName("tinydroid.Sys"); java.lang.reflect.Method tr = h.getMethod("tr", String.class, Object[].class), en = h.getDeclaredMethod("en", String.class, Object[].class); en.setAccessible(true); String n = "Allow {0} to delete {1} {1|item|items}?";
                set.accept("languages", "id-ID"); wait(told, "app id-ID 0"); eq(tr.invoke(null, "Cancel", new Object[0]), "Batal"); eq(tr.invoke(null, n, new Object[] { "Suite", 1 }), "Izinkan Suite untuk menghapus 1 item?"); eq(tr.invoke(null, n, new Object[] { "Suite", 2 }), "Izinkan Suite untuk menghapus 2 item?"); eq(en.invoke(null, n, new Object[] { "Suite", 2 }), "Allow Suite to delete 2 items?"); eq(tr.invoke(null, "no such text", new Object[0]), "no such text");
                set.accept("languages", "en-GB"); wait(told, "app en-GB 0"); eq(tr.invoke(null, "Cancel", new Object[0]), "Cancel"); eq(tr.invoke(null, n, new Object[] { "Suite", 1 }), "Allow Suite to delete 1 item?"); eq(tr.invoke(null, n, new Object[] { "Suite", 0 }), "Allow Suite to delete 0 items?");
            } finally { set.accept("zone", ""); set.accept("languages", ""); s.getApplication().unregisterComponentCallbacks(k); s.unregisterReceiver(r); }
            for (int i = 0; i < 100 && !Locale.getDefault().equals(was); i++) Thread.sleep(20);
            eq(Locale.getDefault(), was); eq(TimeZone.getDefault().getID(), zone.getID());
        });
    }
    /** The self-check on Windows says that the fonts may be those of Windows. */
    private static final boolean SEGOE = Suite.prop("debug.fonts").equals("windows");
    interface Say { void now(Suite.T r) throws Exception; }
    static final List<String> heard = Collections.synchronizedList(new ArrayList<>());
    /** From the manifest: the app would hear of it if it did not run, too. */
    public static class Moved extends android.content.BroadcastReceiver { @Override public void onReceive(android.content.Context c, android.content.Intent i) { heard.add(i.getAction()); } }
    private static void wait(List<String> l, String what) throws Exception { for (int i = 0; i < 100; i++) { if (l.contains(what)) return; Thread.sleep(20); } throw new AssertionError("no " + what + ": " + l); }
}
