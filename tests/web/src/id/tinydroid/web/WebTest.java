package id.tinydroid.web;

import android.app.Activity;
import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.Color;
import android.net.Uri;
import android.os.*;
import android.util.Log;
import android.view.*;
import android.webkit.*;
import android.widget.*;
import java.io.*;
import java.util.*;
import java.util.concurrent.*;

/** Everything that apps expect from a WebView, tried from inside of one. The steps run on a thread of their own and wait for what the page says. */
public class WebTest extends Activity {
    WebView w; FrameLayout root; String base;
    final LinkedBlockingQueue<String> said = new LinkedBlockingQueue<>();
    boolean stop; WebResourceResponse own; boolean dialogs = true;
    public static String prop(String k) { try { return (String) Class.forName("android.os.SystemProperties").getMethod("get", String.class, String.class).invoke(null, k, ""); } catch (ReflectiveOperationException e) { return ""; } }
    interface T { void run() throws Exception; }
    int failed;
    void test(String n, T t) {
        if (!prop("debug.only").isEmpty() && !Arrays.asList(prop("debug.only").split(",")).contains(n)) return;
        said.clear();
        String r;
        try { t.run(); r = "ok"; } catch (Throwable e) { StringWriter s = new StringWriter(); e.printStackTrace(new PrintWriter(s)); r = "FAILED " + s; failed++; }
        Log.i("Test", n + ": " + r);
    }
    static void eq(Object a, Object b) { if (!Objects.equals(a, b)) throw new AssertionError(a + " instead of " + b); }
    static void is(boolean b, String why) { if (!b) throw new AssertionError(why); }
    void ui(Runnable r) { runOnUiThread(r); }
    /** Wait until the page says something that begins like this. */
    String until(String k) throws Exception { return until(k, 12); }
    String until(String k, long most) throws Exception { long e = System.nanoTime() + most * 1_000_000_000L; ArrayList<String> l = new ArrayList<>(); while (true) { String s = said.poll(Math.max(1, e - System.nanoTime()), TimeUnit.NANOSECONDS); if (s == null) throw new AssertionError(k + " never came, but " + l); if (s.startsWith(k)) return s; l.add(s); } }
    String js(String j) throws Exception { return on(w, j); }
    /** What the page answers before long: keys take a way of their own through the engine, and a script may overtake them. */
    void soon(String j, String r) throws Exception { String s = js(j); for (int i = 0; i < 100 && !s.equals(r); i++) { Thread.sleep(50); s = js(j); } eq(s, r); }
    String on(WebView w, String j) throws Exception { ArrayBlockingQueue<String> q = new ArrayBlockingQueue<>(1); ui(() -> w.evaluateJavascript(j, r -> q.add(r == null ? "NULL" : r))); String r = q.poll(12, TimeUnit.SECONDS); if (r == null) throw new AssertionError("no answer to " + j); return r; }
    <V> V get(Callable<V> c) throws Exception { FutureTask<V> f = new FutureTask<>(c); ui(f); return f.get(12, TimeUnit.SECONDS); }
    void say(String s) { said.add(s); if (!prop("debug.say").isEmpty()) Log.i("Test", "  " + s); }

    class Client extends WebViewClient {
        public void onPageStarted(WebView v, String u, Bitmap b) { say("started " + u); }
        public void onPageFinished(WebView v, String u) { say("finished " + u + " " + CookieManager.getInstance().getCookie(u)); }
        public void doUpdateVisitedHistory(WebView v, String u, boolean r) { say("visited " + u); }
        public boolean shouldOverrideUrlLoading(WebView v, WebResourceRequest r) { say("override " + r.getUrl() + " " + r.isForMainFrame() + " " + r.isRedirect()); return stop || !r.getUrl().getScheme().startsWith("http"); }
        public void onReceivedError(WebView v, WebResourceRequest r, WebResourceError e) { say("error " + e.getErrorCode() + " " + r.getUrl()); }
        public void onReceivedHttpError(WebView v, WebResourceRequest r, WebResourceResponse e) { say("status " + e.getStatusCode() + " " + r.getUrl()); }
    }
    class Glass extends WebChromeClient {
        public void onProgressChanged(WebView v, int p) { say("progress " + p); }
        public void onReceivedTitle(WebView v, String t) { say("title " + t); }
        public boolean onConsoleMessage(ConsoleMessage m) { say("console " + m.messageLevel() + " " + m.message()); return true; }
        public boolean onJsAlert(WebView v, String u, String m, JsResult r) { say("alert " + m); if (!dialogs) return false; r.confirm(); return true; }
        public boolean onJsConfirm(WebView v, String u, String m, JsResult r) { say("confirm " + m); r.cancel(); return true; }
        public boolean onJsPrompt(WebView v, String u, String m, String d, JsPromptResult r) { say("prompt " + m + " " + d); r.confirm("answer"); return true; }
        public boolean onCreateWindow(WebView v, boolean d, boolean g, Message m) { say("window"); WebView n = new WebView(WebTest.this); n.setWebViewClient(new WebViewClient() { public boolean shouldOverrideUrlLoading(WebView v, WebResourceRequest r) { return false; } public void onPageFinished(WebView v, String u) { say("second " + u); } }); root.addView(n, 300, 300); ((WebView.WebViewTransport) m.obj).setWebView(n); m.sendToTarget(); root.setTag(n); return true; }
        public boolean onShowFileChooser(WebView v, ValueCallback<Uri[]> r, FileChooserParams p) { say("chooser " + p.getMode()); File f = new File(getFilesDir(), "send.txt"); try (FileOutputStream o = new FileOutputStream(f)) { o.write("content of a file".getBytes()); } catch (IOException e) { } r.onReceiveValue(new Uri[] { Uri.fromFile(f) }); return true; }
    }
    /** What the page can call */
    class Bridge {
        @JavascriptInterface public String join(String a, int b, double c, boolean d) { return a + "/" + b + "/" + c + "/" + d; }
        @JavascriptInterface public int add(int a, int b) { return a + b; }
        @JavascriptInterface public String empty(String s) { return s; }
        @JavascriptInterface public void report(String s) { say("report " + s + " " + (Looper.myLooper() == Looper.getMainLooper() ? "main" : Thread.currentThread().getName())); }
        @JavascriptInterface public String old() throws Exception { return get(() -> w.getTitle()); }
        @JavascriptInterface public void damaged() { throw new IllegalStateException("deliberate"); }
        public String secret() { return "not allowed"; }
    }
    public void onCreate(Bundle b) {
        super.onCreate(b);
        base = "http://127.0.0.1:" + prop("debug.port");
        root = new FrameLayout(this);
        root.setFitsSystemWindows(true);
        root.setBackgroundColor(Color.WHITE);
        setContentView(root);
        w = new WebView(this);
        w.getSettings().setJavaScriptEnabled(true);
        w.setWebViewClient(new Client());
        w.setWebChromeClient(new Glass());
        w.setDownloadListener((u, a, d, m, n) -> say("download " + u + " " + d + " " + m + " " + n));
        w.addJavascriptInterface(new Bridge(), "bridge");
        if (prop("debug.show").equals("1")) { root.addView(w, -1, -1); w.loadUrl(prop("debug.url").isEmpty() ? base + "/" : prop("debug.url")); return; }
        // a page that is a part of something longer, and something above it
        if (prop("debug.show").equals("3")) {
            float d = getResources().getDisplayMetrics().density;
            LinearLayout l = new LinearLayout(this); l.setOrientation(1);
            Button q = new Button(this); q.setText("Dialog"); q.setOnClickListener(x -> new android.app.AlertDialog.Builder(this).setTitle("Above the page").setMessage("The page can still be seen behind it.").setPositiveButton("Close", null).show());
            l.addView(q, -1, (int) (56 * d)); l.addView(w, -1, (int) (300 * d));
            for (int i = 0; i < 12; i++) { TextView t = new TextView(this); t.setText("Row " + i); t.setTextSize(24); l.addView(t, -1, (int) (56 * d)); }
            ScrollView v = new ScrollView(this); v.addView(l); root.addView(v, -1, -1); w.loadUrl(base + "/"); return;
        }
        new Thread(this::all, "test").start();
    }
    static final String HTML = "<!doctype html><meta charset=utf-8><meta name=viewport content='width=device-width'><title>One</title><h1 id=j>Hello \u00e9</h1><a id=l href='/other'>other</a><a id=f href='app123://authorize?x=1'>app</a><script>document.cookie='sid=9; path=/';window.origin=location.origin</script>";
    void all() {
        // a view that nobody sees starts nothing, and still answers
        test("quiet", () -> { ui(() -> { w.loadUrl("https://not.example/"); }); eq(js("1+1"), "null"); is(get(() -> w.getSettings().getUserAgentString()).contains("; wv) AppleWebKit/"), "agent"); CookieManager.getInstance().setCookie("https://shop.example/a/b", "x=1; path=/; secure"); eq(CookieManager.getInstance().getCookie("https://shop.example/c"), "x=1"); eq(CookieManager.getInstance().getCookie("http://shop.example/c"), null); });
        ui(() -> root.addView(w, -1, -1));
        test("base", () -> {
            ui(() -> w.loadDataWithBaseURL("https://signin.example/one/a.html", HTML, "text/html", "utf-8", null));
            // (the browser has to start for the first page, and on a computer that has not started it since it was switched on that took from 1 to more than 12 seconds)
            eq(until("started https://signin", 50), "started https://signin.example/one/a.html"); eq(until("title"), "title One"); eq(until("finished"), "finished https://signin.example/one/a.html sid=9"); eq(js("window.origin"), "\"https://signin.example\"");
            eq(get(() -> w.getUrl()), "https://signin.example/one/a.html"); eq(get(() -> w.getTitle()), "One"); eq(get(() -> w.canGoBack()), false); eq(get(() -> w.getProgress()), 100);
        });
        test("values", () -> { eq(js("1+1"), "2"); eq(js("'a\"<b>\\n\u00e9'"), "\"a\\\"\\u003Cb>\\n\u00e9\""); eq(js("({a:[1,2.5,null,true],b:{c:'d/e'}})"), "{\"a\":[1,2.5,null,true],\"b\":{\"c\":\"d/e\"}}"); eq(js("undefined"), "null"); eq(js("null"), "null"); eq(js("wrong("), "null"); eq(js("(function(){return 'x'})()"), "\"x\""); ui(() -> w.loadUrl("javascript:window.q=5%2B1")); eq(js("window.q"), "6"); });
        test("bridge", () -> { eq(js("bridge.join('a',2,1.5,true)"), "\"a/2/1.5/true\""); eq(js("bridge.add(40,2)+1"), "43"); eq(js("bridge.empty(null)===null"), "true"); eq(js("typeof bridge.secret"), "\"undefined\""); eq(js("(()=>{try{bridge.damaged();return 'no'}catch(e){return 'yes'}})()"), "\"yes\""); js("bridge.report('hello')"); eq(until("report"), "report hello JavaBridge"); eq(js("bridge.old()"), "\"One\""); });
        // to a page a call is no different from any other function: it does not lose the focus over it, and hears nothing about that
        test("bridge and focus", () -> {
            js("document.body.insertAdjacentHTML('beforeend','<input id=fokus>');fokus.focus();window.log=[];for(const e of [window,fokus])for(const t of ['focus','blur','focusin','focusout'])e.addEventListener(t,()=>log.push((e===window?'window ':'field ')+t));for(let i=0;i<3;i++)bridge.add(i,1)"); Thread.sleep(300); eq(js("log.join()"), "\"\"");
            // what really happens it still hears
            js("fokus.blur()"); Thread.sleep(50); eq(js("log.join()"), "\"field blur,field focusout,window focusout\""); js("fokus.remove()");
        });
        test("dialogs", () -> { js("setTimeout(()=>{alert('one')},0)"); eq(until("alert"), "alert one"); eq(js("confirm('ya?')"), "false"); eq(js("prompt('user?','x')"), "\"answer\""); js("console.log('record',7);console.error('wrong')"); eq(until("console"), "console LOG record 7"); eq(until("console"), "console ERROR wrong"); });
        test("override", () -> {
            stop = true; js("document.getElementById('l').click()"); eq(until("override"), "override https://signin.example/other true false"); eq(get(() -> w.getUrl()), "https://signin.example/one/a.html"); stop = false;
            js("document.getElementById('f').click()"); eq(until("override"), "override app123://authorize?x=1 true false");
            js("location.href='intent://open#Intent;scheme=shop;end'"); eq(until("override"), "override intent://open#Intent;scheme=shop;end true false"); eq(js("document.title"), "\"One\"");
        });
        test("server", () -> { ui(() -> w.loadUrl(base + "/")); eq(until("finished"), "finished " + base + "/ session=abc123"); is(js("document.cookie").equals("\"\""), "HttpOnly"); });
        test("form", () -> {
            // as a person does it: tap the field, type, tap the button
            tap("user"); type("budi"); tap("password"); Thread.sleep(400); type("secret"); soon("user.value+'|'+password.value", "\"budi|secret\"");
            // an input method: what it works on stands in the field, and the result takes its place
            tap("user"); js("user.value='';told='';for(let n of ['start','update','end'])user.addEventListener('composition'+n,e=>told+=n[0]);1"); half(true, "\u306b", "\u306b\u307b"); soon("user.value", "\"\u306b\u307b\""); half(false, "\u65e5\u672c"); soon("user.value+told.replace(/u+/g,'u')", "\"\u65e5\u672csue\""); js("user.value='budi';1"); tap("send"); until("started"); until("finished"); eq(js("document.getElementById('h').textContent"), "\"Hello budi, password of 6 letters\"");
            is(CookieManager.getInstance().getCookie(base).contains("signin=ya"), "cookie"); eq(js("document.getElementById('c').textContent"), "\"session=abc123\"");
        });
        test("back", () -> { eq(get(() -> w.canGoBack()), true); ui(() -> w.goBack()); eq(until("finished").startsWith("finished " + base + "/ "), true); eq(js("document.title"), "\"Signin\""); eq(get(() -> w.canGoForward()), true); eq(get(() -> w.copyBackForwardList().getSize()) >= 3, true); });
        test("leave", () -> { js("document.getElementById('app').click()"); eq(until("override"), "override " + base + "/signout true false"); eq(until("override"), "override app123://authorize?code=42 true true"); eq(js("document.title"), "\"Signin\""); });
        test("redirect", () -> { ui(() -> w.loadUrl(base + "/moved")); eq(until("override"), "override " + base + "/two true true"); String f = until("finished"); is(f.contains("via=1"), f); });
        test("scroll", () -> { is(get(() -> w.canScrollVertically(1)), "down"); is(!get(() -> w.canScrollVertically(-1)), "up"); drag(w.getWidth() / 2, w.getHeight() * 3 / 4, w.getHeight() / 4); for (int i = 0; i < 50 && get(() -> w.getScrollY()) <= 100; i++) Thread.sleep(60); int y = get(() -> w.getScrollY()); is(y > 100, "scrolled to " + y); is(js("Math.round(scrollY)").length() > 2, "page"); });
        // a browser on a desk goes back when somebody swipes to the right, a WebView never does
        test("swipe sideways", () -> { String u = js("location.href"); eq(get(() -> w.canGoBack()), true); drag(w.getWidth() / 5, w.getWidth() * 9 / 10, w.getHeight() / 2, w.getHeight() / 2); Thread.sleep(700); eq(js("location.href"), u); drag(w.getWidth() * 9 / 10, w.getWidth() / 5, w.getHeight() / 2, w.getHeight() / 2); Thread.sleep(700); eq(js("location.href"), u); });
        // keys can be fingers, several at once: each lifts for itself
        test("several fingers", () -> {
            js("window.log=[];for(const n of ['start','move','end','cancel'])addEventListener('touch'+n,e=>{log.push(n+' '+e.touches.length);e.preventDefault()},{passive:false})"); painted();
            long t = SystemClock.uptimeMillis();
            hand(t, 0, 0, 0); hand(t, 5 | 1 << 8, 0, 0, 1); hand(t, 6, 0, 0, 1); hand(t, 2, 40, 1); hand(t, 1, 40, 1); soon("log.join()", "\"start 1,start 2,end 1,move 1,end 0\"");
        });
        test("headers", () -> { ui(() -> { w.getSettings().setUserAgentString(w.getSettings().getUserAgentString() + " Example"); w.loadUrl(base + "/header", Collections.singletonMap("X-Tinydroid", "ya")); }); until("finished"); String s = js("document.getElementById('k').textContent"); is(s.startsWith("\"ya|Mozilla/5.0 (Linux; Android 11; Tinydroid") && s.endsWith(" Example\""), s); eq(js("navigator.userAgent.endsWith('Example')+' '+devicePixelRatio+' '+innerWidth+' '+('ontouchstart' in window)"), "\"true 2 360 true\""); });
        test("post", () -> { ui(() -> w.postUrl(base + "/signin", "user=ani&password=ab".getBytes())); until("finished"); eq(js("document.getElementById('h').textContent"), "\"Hello ani, password of 2 letters\""); });
        test("status", () -> { ui(() -> w.loadUrl(base + "/gone")); eq(until("status"), "status 404 " + base + "/gone"); until("finished"); });
        test("error", () -> { ui(() -> w.loadUrl("http://127.0.0.1:9/")); is(until("error").matches("error -\\d+ http://127.0.0.1:9/"), "error"); eq(until("finished").startsWith("finished http://127.0.0.1:9/"), true); });
        test("download", () -> { ui(() -> w.loadUrl(base + "/download")); eq(until("download"), "download " + base + "/download attachment; filename=\"a.zip\" application/zip 3"); });
        test("data", () -> { ui(() -> w.loadData("<title>Data</title><b>a%20b</b>", "text/html", null)); until("finished"); eq(js("document.body.textContent"), "\"a b\""); ui(() -> w.loadDataWithBaseURL(null, "<title>Zero</title>100% \u00e9", "text/html", "utf-8", null)); until("finished"); eq(js("document.body.textContent"), "\"100% \u00e9\""); eq(get(() -> w.getUrl()), "about:blank"); });
        test("how wide", () -> {
            // as wide as the view unless the app wants pages to say it themselves; then those that say nothing are as wide as on a desk
            String p = "<p id=p>wide</p>", v = "<meta name=viewport content='width=500'>"; int d = Math.round(w.getWidth() / w.getResources().getDisplayMetrics().density); boolean was = get(() -> w.getSettings().getUseWideViewPort());
            String[] h = { p, v + p, p, v + p }, want = { "" + d, "" + d, "980", "500" };
            for (int i = 0; i < 4; i++) { int k = i; ui(() -> { w.getSettings().setUseWideViewPort(k > 1); w.loadDataWithBaseURL(null, h[k], "text/html", "utf-8", null); }); until("finished"); eq(js("document.documentElement.clientWidth"), want[i]); }
            ui(() -> { w.getSettings().setUseWideViewPort(false); w.getSettings().setDefaultFontSize(20); }); eq(js("getComputedStyle(p).fontSize"), "\"20px\""); ui(() -> { w.getSettings().setDefaultFontSize(16); w.getSettings().setUseWideViewPort(was); });
        });
        test("what it lies on", () -> {
            int[] c = { 0xff203040, 0, 0x80000000 }, want = { 0xff203040, 0xff806040, 0xff403020 };
            android.graphics.drawable.Drawable was = root.getBackground();
            for (int i = 0; i < 3; i++) {
                int k = i; ui(() -> { root.setBackgroundColor(0xff806040); w.setBackgroundColor(c[k]); w.loadDataWithBaseURL(null, "<p>base</p>", "text/html", "utf-8", null); }); until("finished");
                int[] got = { 0 };
                for (int t = 0; t < 40; t++) { ui(() -> { Bitmap b = Bitmap.createBitmap(w.getWidth(), w.getHeight(), Bitmap.Config.ARGB_8888); w.draw(new android.graphics.Canvas(b)); got[0] = b.getPixel(w.getWidth() / 2, w.getHeight() / 2); }); boolean ok = true; for (int s = 0; s < 24; s += 8) ok &= Math.abs((got[0] >> s & 255) - (want[k] >> s & 255)) < 6; if (ok) { got[0] = want[k]; break; } Thread.sleep(50); }
                eq(Integer.toHexString(got[0]), Integer.toHexString(want[k]));
            }
            ui(() -> { root.setBackground(was); w.setBackgroundColor(-1); });
        });
        test("assets", () -> { ui(() -> w.loadUrl("file:///android_asset/page.html")); until("finished file:///android_asset/page.html"); eq(js("window.fromAssets+getComputedStyle(document.getElementById('j')).color"), "\"7rgb(1, 2, 3)\""); ui(() -> w.loadDataWithBaseURL("file:///android_asset/", "<title>B</title><script src=a.js></script>", "text/html", "utf-8", null)); until("title B"); until("finished"); eq(js("window.fromAssets"), "7"); });
        test("intercept", () -> {
            ui(() -> { w.setWebViewClient(new Client() { public WebResourceResponse shouldInterceptRequest(WebView v, WebResourceRequest r) { if (!"/api".equals(r.getUrl().getPath())) return null; say("asked " + (Looper.myLooper() == Looper.getMainLooper())); return new WebResourceResponse("application/json", "utf-8", new ByteArrayInputStream("{\"a\":2}".getBytes())); } }); w.loadUrl(base + "/two"); });
            until("finished"); js("fetch('/api').then(r=>r.json()).then(j=>console.log('api',j.a))"); eq(until("asked"), "asked false"); eq(until("console"), "console LOG api 2"); ui(() -> w.setWebViewClient(new Client()));
        });
        test("channel", () -> {
            // one end stays here, the page gets the other, and answers through it
            ui(() -> w.loadUrl(base + "/")); until("finished");
            js("window.onmessage=e=>{const p=e.ports[0];console.log('got',e.data,e.ports.length);p.onmessage=m=>{if(m.data=='finished')console.log('closing');p.postMessage('reply '+m.data)};p.postMessage('ready')}");
            WebMessagePort[] p = get(() -> w.createWebMessageChannel());
            class Listener extends WebMessagePort.WebMessageCallback { final String n; Listener(String n) { this.n = n; } public void onMessage(WebMessagePort q, WebMessage m) { say(n + " " + m.getData() + " " + (Looper.myLooper() == Looper.getMainLooper())); } }
            ui(() -> { p[0].setWebMessageCallback(new Listener("port")); w.postWebMessage(new WebMessage("hello \u00e9\"\n", new WebMessagePort[] { p[1] }), Uri.parse(base)); });
            eq(until("console"), "console LOG got hello \u00e9\"\n 1"); eq(until("port"), "port ready true"); ui(() -> { p[0].postMessage(new WebMessage("one")); p[0].postMessage(new WebMessage("two")); }); eq(until("port"), "port reply one true"); eq(until("port"), "port reply two true");
            try { p[1].postMessage(new WebMessage("x")); throw new AssertionError("a port that was given away"); } catch (IllegalStateException e) { }
            // not for a page from elsewhere; and both ends may stay in the app
            ui(() -> { w.postWebMessage(new WebMessage("foreign"), Uri.parse("https://foreign.example")); w.postWebMessage(new WebMessage("all"), Uri.EMPTY); }); js("1"); js("window.onmessage=e=>console.log('plain',e.data)"); ui(() -> { w.postWebMessage(new WebMessage("foreign"), Uri.parse("https://foreign.example")); w.postWebMessage(new WebMessage("all"), Uri.EMPTY); }); eq(until("console LOG plain"), "console LOG plain all");
            WebMessagePort[] q = get(() -> w.createWebMessageChannel()); q[0].postMessage(new WebMessage("start")); q[1].setWebMessageCallback(new Listener("here")); eq(until("here"), "here start true"); q[0].close(); ui(() -> p[0].close());
        });
        test("androidx", () -> {
            // what the library androidx.webkit does: objects whose methods are called by name
            java.lang.reflect.InvocationHandler f = (java.lang.reflect.InvocationHandler) Class.forName("org.chromium.support_lib_glue.SupportLibReflectionUtil", false, WebView.getWebViewClassLoader()).getMethod("createWebViewProviderFactory").invoke(null);
            Factory factory = as(Factory.class, f); is(Arrays.asList(factory.getSupportedFeatures()).contains("WEB_MESSAGE_LISTENER"), "features"); Provider y = as(Provider.class, get(() -> factory.createWebView(w)));
            class Listener implements org.chromium.support_lib_boundary.WebMessageListenerBoundaryInterface {
                public void onPostMessage(WebView v, java.lang.reflect.InvocationHandler m, Uri from, boolean top, java.lang.reflect.InvocationHandler back) { Note p = as(Note.class, m); Reply b = as(Reply.class, back); say("note " + p.getData() + " " + p.getPorts().length + " " + from + " " + top + " " + (Looper.myLooper() == Looper.getMainLooper()) + " " + b.getOrCreatePeer(() -> p.getData())); b.postMessage("reply " + p.getData()); }
                public String[] getSupportedFeatures() { return new String[0]; }
            }
            Listener d = new Listener(); java.lang.reflect.InvocationHandler h = (o, m, a) -> m.invoke(d, a);
            java.lang.reflect.InvocationHandler[] s = new java.lang.reflect.InvocationHandler[2];
            get(() -> { y.addWebMessageListener("news", new String[] { base }, h); y.addWebMessageListener("foreign", new String[] { "https://*.example" }, h); s[0] = y.addDocumentStartJavaScript("window.start=[typeof news,document.documentElement]", new String[] { "*" }); s[1] = y.addDocumentStartJavaScript("window.other=1", new String[] { "https://other.example" }); return 0; });
            ui(() -> w.loadUrl(base + "/")); until("finished"); eq(js("[start[0],start[1]===null,typeof other,typeof foreign,Object.keys(window).filter(k=>/^m[0-9a-f]{32}$/.test(k)).length].join()"), "\"object,true,undefined,undefined,0\"");
            js("news.onmessage=e=>console.log('answer',e.data);news.postMessage('hello \\u00e9 \"x\"')"); eq(until("note"), "note hello \u00e9 \"x\" 0 " + base + " true true hello \u00e9 \"x\""); eq(until("console"), "console LOG answer reply hello \u00e9 \"x\""); js("news.postMessage('again')"); eq(until("note"), "note again 0 " + base + " true true hello \u00e9 \"x\"");
            // a frame inside the page has one of its own, and so has the next page, which the page itself goes to
            js("(()=>{const f=document.createElement('iframe');f.src='/two';f.onload=()=>f.contentWindow.news.postMessage('inside');document.body.append(f)})()"); eq(until("note"), "note inside 0 " + base + " false true inside"); js("location.href='/header'"); until("started"); until("finished"); js("news.postMessage('fresh')"); eq(until("note"), "note fresh 0 " + base + " true true fresh");
            get(() -> { y.removeWebMessageListener("news"); as(Stop.class, s[0]).remove(); return 0; }); ui(() -> w.loadUrl(base + "/two")); until("finished"); eq(js("[typeof news,typeof start].join()"), "\"undefined,undefined\""); is(get(() -> y.getWebViewClient() == w.getWebViewClient()), "client");
        });
        test("window", () -> { js("window.open('/two')"); until("override"); until("finished"); eq(js("document.title"), "\"Two\""); ui(() -> { w.getSettings().setSupportMultipleWindows(true); w.loadUrl(base + "/"); }); until("finished"); js("window.open('/two')"); until("window"); eq(until("second"), "second " + base + "/two"); ui(() -> { WebView n = (WebView) root.getTag(); root.removeView(n); n.destroy(); w.getSettings().setSupportMultipleWindows(false); }); });
        test("painted while a window comes and goes", () -> {
            // each colour is painted once, and nothing after it: a picture that gets lost here is not made up for by the next one
            stop = true;
            Bitmap b = Bitmap.createBitmap(w.getWidth(), w.getHeight(), Bitmap.Config.ARGB_8888);
            for (int i = 0; i < 12; i++) {
                int blue = i % 2 == 0 ? 240 : 80, p = 0;
                js("window.open('/two')"); js("document.body.innerHTML='';document.body.style.background='rgb(10,20," + blue + ")'");
                for (int k = 0; k < 40 && !(Math.abs(Color.blue(p) - blue) < 30 && Color.red(p) < 40); k++) { Thread.sleep(50); get(() -> { w.draw(new android.graphics.Canvas(b)); return 0; }); p = b.getPixel(300, 700); }
                is(Math.abs(Color.blue(p) - blue) < 30 && Color.red(p) < 40, "window " + i + ": " + Integer.toHexString(p));
            }
            stop = false;
        });
        test("chooser", () -> { js("document.body.innerHTML='<input type=file id=b style=\"position:fixed;left:0;top:0;width:200px;height:60px\">';document.getElementById('b').onchange=async e=>console.log('file',e.target.files[0].name,await e.target.files[0].text())"); tap("b"); until("chooser"); eq(until("console"), "console LOG file send.txt content of a file"); });
        test("picture", () -> { js("document.body.style.background='rgb(10,200,30)';document.body.innerHTML=''"); Bitmap b = Bitmap.createBitmap(w.getWidth(), w.getHeight(), Bitmap.Config.ARGB_8888); int p = 0; for (int k = 0; k < 200 && !(Color.green(p) > 185 && Color.red(p) < 30); k++) { Thread.sleep(100); get(() -> { w.draw(new android.graphics.Canvas(b)); return 0; }); p = b.getPixel(300, 700); } is(Color.green(p) > 185 && Color.red(p) < 30, Integer.toHexString(p)); });
        test("the last of many pictures", () -> {
            // the browser leaves out what comes after three that nobody has seen, and here nobody looks for a while
            js("(()=>{let n=0;const f=()=>{document.body.style.background=n<20?'rgb('+n*10+',0,0)':'rgb(10,30,200)';if(n++<20)requestAnimationFrame(f)};requestAnimationFrame(f)})()");
            ui(() -> SystemClock.sleep(700));
            Bitmap b = Bitmap.createBitmap(w.getWidth(), w.getHeight(), Bitmap.Config.ARGB_8888); int p = 0;
            for (int k = 0; k < 60 && !(Color.blue(p) > 185 && Color.red(p) < 40); k++) { Thread.sleep(50); get(() -> { w.draw(new android.graphics.Canvas(b)); return 0; }); p = b.getPixel(300, 700); }
            is(Color.blue(p) > 185 && Color.red(p) < 40, "color " + Integer.toHexString(p));
        });
        test("pictures of two pages", () -> {
            // one never rests, the other one is painted anew only when it gets smaller: that picture waits for its bitmap here while more of the first one arrive
            js("(()=>{let n=0;const f=()=>{document.body.style.background='rgb('+(n++%200)+',0,0)';if(!globalThis.enough)requestAnimationFrame(f)};f()})()");
            WebView[] x = new WebView[1];
            for (int i = 0; i < 5; i++) {
                int size = 600 - 60 * i;
                ui(() -> { if (x[0] == null) { x[0] = new WebView(this); x[0].loadData("<body style='background:rgb(0,0,200)'>", "text/html", null); root.addView(x[0], new FrameLayout.LayoutParams(size, size)); } else x[0].setLayoutParams(new FrameLayout.LayoutParams(size, size)); });
                Thread.sleep(i == 0 ? 1000 : 40);
                ui(() -> SystemClock.sleep(400));
                // (as long as there is nothing of this size it shows what it had before)
                int p = 0; long until = 0;
                for (int k = 0; k < 200 && (until == 0 || System.nanoTime() < until); k++) {
                    Thread.sleep(50); p = get(() -> { Bitmap b = Bitmap.createBitmap(8, 8, Bitmap.Config.ARGB_8888); android.graphics.Canvas g = new android.graphics.Canvas(b); g.translate(-100, -100); x[0].draw(g); return b.getPixel(4, 4); });
                    if (until == 0 && Color.blue(p) > 150) until = System.nanoTime() + 300_000_000L;
                }
                is(Color.blue(p) > 150 && Color.red(p) < 50, "color " + Integer.toHexString(p) + " at " + size);
            }
            ui(() -> { root.removeView(x[0]); x[0].destroy(); }); js("enough=true");
        });
        test("cookies", () -> { CookieManager m = CookieManager.getInstance(); m.setCookie(base, "from=app; path=/"); js("1"); eq(js("document.cookie.includes('from=app')"), "true"); m.removeAllCookies(r -> say("removed " + r)); eq(m.getCookie(base), null); eq(until("removed"), "removed true"); for (int i = 0; i < 40 && !js("document.cookie").equals("\"\""); i++) Thread.sleep(50); eq(js("document.cookie"), "\"\""); m.setCookie(base, "lasting=1; path=/; max-age=999"); m.flush(); });
        test("as high as its page", () -> {
            // in something that scrolls it is measured without a limit, whatever its layout says
            WebView[] x = new WebView[1]; android.widget.ScrollView[] r = new android.widget.ScrollView[1];
            ui(() -> { r[0] = new android.widget.ScrollView(this); x[0] = new WebView(this); x[0].getSettings().setJavaScriptEnabled(true); r[0].addView(x[0], new FrameLayout.LayoutParams(-1, -1)); root.addView(r[0]); x[0].loadData("<body style='margin:0'><div style='height:2000px'>high</div>", "text/html", null); });
            int want = Math.round(2000 * getResources().getDisplayMetrics().density);
            for (int k = 0; k < 100 && Math.abs(get(() -> x[0].getHeight()) - want) > 2; k++) Thread.sleep(50);
            is(Math.abs(get(() -> x[0].getHeight()) - want) <= 2, "height " + get(() -> x[0].getHeight()) + " of " + want);
            // the end of a long one is there, too: only a piece of it is painted
            ui(() -> x[0].loadData("<!doctype html><body style='margin:0'><div style='height:9000px;background:rgb(200,0,0)'></div><div id=b onclick='document.title=\"hit\"' style='height:1000px;background:rgb(0,0,200)'></div>", "text/html", null));
            int high = want * 5;
            for (int k = 0; k < 100 && Math.abs(get(() -> x[0].getHeight()) - high) > 2; k++) Thread.sleep(50);
            ui(() -> r[0].scrollTo(0, high));
            int[] c = new int[1];
            for (int k = 0; k < 100 && Color.blue(c[0]) < 150; k++) { Thread.sleep(50); ui(() -> { Bitmap b = Bitmap.createBitmap(8, 8, Bitmap.Config.ARGB_8888); android.graphics.Canvas g = new android.graphics.Canvas(b); g.translate(-100, -(high - 100)); x[0].draw(g); c[0] = b.getPixel(4, 4); }); }
            is(Color.blue(c[0]) > 150 && Color.red(c[0]) < 50, "color " + Integer.toHexString(c[0]));
            ui(() -> { long t = SystemClock.uptimeMillis(); for (int k = 0; k < 2; k++) { MotionEvent e = MotionEvent.obtain(t, t + k * 40, k, 100, high - 100, 0); x[0].onTouchEvent(e); e.recycle(); } });
            for (int k = 0; k < 100 && !"hit".equals(get(() -> x[0].getTitle())); k++) Thread.sleep(50);
            eq(get(() -> x[0].getTitle()), "hit");
            ui(() -> { r[0].scrollTo(0, 0); x[0].loadData("<body style='margin:0'><div style='height:2000px'>high</div>", "text/html", null); });
            for (int k = 0; k < 100 && Math.abs(get(() -> x[0].getHeight()) - want) > 2; k++) Thread.sleep(50);
            // and it is as wide as the view, not as pages for big screens are, unless the app wants that
            eq(on(x[0], "innerWidth+' '+document.body.clientWidth"), "\"360 360\"");
            ui(() -> x[0].loadData("<!doctype html><body style='margin:0'><div style='height:300px'>low</div>", "text/html", null));
            int less = want * 300 / 2000;
            for (int k = 0; k < 100 && Math.abs(get(() -> x[0].getHeight()) - less) > 2; k++) Thread.sleep(50);
            is(Math.abs(get(() -> x[0].getHeight()) - less) <= 2, "height " + get(() -> x[0].getHeight()) + " of " + less);
            ui(() -> { x[0].getSettings().setUseWideViewPort(true); x[0].reload(); });
            for (int k = 0; k < 100 && !on(x[0], "innerWidth").equals("980"); k++) Thread.sleep(50);
            eq(on(x[0], "innerWidth"), "980");
            ui(() -> { root.removeView(r[0]); x[0].destroy(); });
        });
        // how one makes something to print, or a picture: nobody ever sees the view
        test("a page in no window", () -> {
            WebView x = get(() -> { WebView n = new WebView(this); n.setWebViewClient(new Client()); n.getSettings().setJavaScriptEnabled(true); n.loadDataWithBaseURL(null, "<p id=a>to be printed</p>", "text/html", "UTF-8", null); return n; });
            until("finished "); eq(on(x, "document.getElementById('a').textContent"), "\"to be printed\""); eq(get(() -> x.createPrintDocumentAdapter("x")) != null, true); get(() -> { x.destroy(); return 0; });
        });
        test("gone", () -> { ui(() -> { root.removeView(w); w.destroy(); }); Thread.sleep(300); });
        Log.i("Test", "done, " + failed + " failed");
    }
    interface Factory { java.lang.reflect.InvocationHandler createWebView(WebView w); String[] getSupportedFeatures(); }
    interface Provider { void addWebMessageListener(String name, String[] from, java.lang.reflect.InvocationHandler to); void removeWebMessageListener(String name); java.lang.reflect.InvocationHandler addDocumentStartJavaScript(String s, String[] from); WebViewClient getWebViewClient(); }
    interface Note { String getData(); java.lang.reflect.InvocationHandler[] getPorts(); }
    interface Reply { void postMessage(String s); Object getOrCreatePeer(Callable<Object> c); }
    interface Stop { void remove(); }
    static <X> X as(Class<X> c, java.lang.reflect.InvocationHandler h) { return c.cast(java.lang.reflect.Proxy.newProxyInstance(WebTest.class.getClassLoader(), new Class<?>[] { c }, h)); }
    android.view.inputmethod.InputConnection link;
    void half(boolean more, String... l) throws Exception { ui(() -> { if (link == null) link = w.onCreateInputConnection(new android.view.inputmethod.EditorInfo()); for (String s : l) if (more) link.setComposingText(s, 1); else link.commitText(s, 1); }); Thread.sleep(300); js("1"); }
    void type(String s) throws Exception { for (int i = 0; i < 60 && !get(() -> w.onCheckIsTextEditor()); i++) Thread.sleep(50); ui(() -> { android.view.inputmethod.EditorInfo e = new android.view.inputmethod.EditorInfo(); android.view.inputmethod.InputConnection c = w.onCreateInputConnection(e); if (c == null) return; say("field " + e.inputType); c.commitText(s, 1); }); until("field"); js("1"); }
    /** The engine does not take fingers for a page that nobody can have seen yet. */
    void painted() throws Exception { for (int i = 0; i < 100 && !js("performance.getEntriesByType('paint').length>0").equals("true"); i++) Thread.sleep(50); Thread.sleep(50); }
    void tap(String id) throws Exception {
        painted();
        String[] r = js("(()=>{const r=document.getElementById('" + id + "').getBoundingClientRect();return Math.round(r.x+r.width/2)+' '+Math.round(r.y+r.height/2)})()").replace("\"", "").split(" ");
        float d = getResources().getDisplayMetrics().density, x = Integer.parseInt(r[0]) * d, y = Integer.parseInt(r[1]) * d;
        long t = SystemClock.uptimeMillis();
        for (int a : new int[] { 0, 1 }) { get(() -> { MotionEvent e = MotionEvent.obtain(t, SystemClock.uptimeMillis(), a, x, y, 0); w.dispatchTouchEvent(e); e.recycle(); return 0; }); Thread.sleep(60); }
        js("1");
    }
    /** What these fingers do, each at a place of its own, so far below it */
    void hand(long t, int action, float far, int... ids) throws Exception {
        MotionEvent.PointerProperties[] p = new MotionEvent.PointerProperties[ids.length]; MotionEvent.PointerCoords[] c = new MotionEvent.PointerCoords[ids.length];
        for (int i = 0; i < ids.length; i++) { p[i] = new MotionEvent.PointerProperties(); p[i].id = ids[i]; c[i] = new MotionEvent.PointerCoords(); c[i].x = 100 + 200 * ids[i]; c[i].y = 300 + far; }
        get(() -> { MotionEvent e = MotionEvent.obtain(t, SystemClock.uptimeMillis(), action, ids.length, p, c, 0, 0, 1, 1, 0, 0, InputDevice.SOURCE_TOUCHSCREEN, 0); w.dispatchTouchEvent(e); e.recycle(); return 0; }); Thread.sleep(60);
    }
    void drag(float x, float from, float to) throws Exception { drag(x, x, from, to); }
    void drag(float x0, float x1, float from, float to) throws Exception {
        painted();
        long t = SystemClock.uptimeMillis();
        for (int i = 0; i <= 12; i++) { float x = x0 + (x1 - x0) * i / 12, y = from + (to - from) * i / 12; int a = i == 0 ? 0 : i == 12 ? 1 : 2; get(() -> { MotionEvent e = MotionEvent.obtain(t, SystemClock.uptimeMillis(), a, x, y, 0); w.dispatchTouchEvent(e); e.recycle(); return 0; }); Thread.sleep(16); }
    }
}
