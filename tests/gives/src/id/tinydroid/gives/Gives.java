package id.tinydroid.gives;

import android.app.Activity;
import android.content.*;
import android.net.Uri;
import android.os.Bundle;
import java.util.*;

/** Gives something to one certain app, without a question who shall get it. away.sh says what. */
public class Gives extends Activity {
    static final String TO = "id.tinydroid.takes";
    private static Intent what(String how) {
        Intent send = new Intent(Intent.ACTION_SEND).setType("text/plain"), read = new Intent().addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
        switch (how) {
            case "package": return send.setPackage(TO).putExtra(Intent.EXTRA_STREAM, Files.uri("one")).putExtra(Intent.EXTRA_TEXT, "words");
            case "class": return send.setClassName(TO, Takes.class.getName()).putExtra(Intent.EXTRA_STREAM, Files.uri("one"));
            case "several": return send.setAction(Intent.ACTION_SEND_MULTIPLE).setPackage(TO).putParcelableArrayListExtra(Intent.EXTRA_STREAM, new ArrayList<>(Arrays.asList(Files.uri("one"), Files.uri("two"))));
            case "slow": return send.setPackage(TO).putExtra(Intent.EXTRA_STREAM, Files.uri("slow"));
            case "list": return read.setAction("id.tinydroid.TAKE").setClassName(TO, Takes.class.getName()).putParcelableArrayListExtra(Intent.EXTRA_STREAM, new ArrayList<>(Arrays.asList(Files.uri("one"), Files.uri("two"))));
            case "address": return send.setPackage(TO).putExtra(Intent.EXTRA_STREAM, Uri.parse("https://example.test/x"));
            case "text": return send.setPackage(TO).putExtra(Intent.EXTRA_TEXT, "words");
            case "view": return read.setAction(Intent.ACTION_VIEW).setPackage(TO).setDataAndType(Files.uri("one"), "text/plain");
            case "own": return read.setAction("id.tinydroid.TAKE").setPackage(TO).setDataAndType(Files.uri("one"), "text/plain");
            case "clip": read.setClipData(ClipData.newRawUri("", Files.uri("one"))); return read.setClassName(TO, Takes.class.getName()).setAction("id.tinydroid.TAKE");
            case "open": return new Intent("id.tinydroid.TAKE").setPackage(TO).setDataAndType(Uri.parse("content://id.tinydroid.gives.open/one"), "text/plain");
            case "both": return read.setAction(Intent.ACTION_VIEW).setClassName(TO, Takes.class.getName()).setData(Uri.parse("geo:1,2")).putExtra(Intent.EXTRA_STREAM, Files.uri("one"));
            case "row": return read.setAction("id.tinydroid.TAKE").setPackage(TO).setDataAndType(Files.uri("row"), "text/plain");
            case "private": return new Intent("id.tinydroid.TAKE").setPackage(TO).setDataAndType(Files.uri("one"), "text/plain");
            default: return new Intent(Intent.ACTION_VIEW, Uri.parse("geo:1,2")).setPackage(TO);
        }
    }
    @Override protected void onCreate(Bundle b) { super.onCreate(b); if (b == null && getIntent().hasExtra("how")) startActivity(what(getIntent().getStringExtra("how"))); }
}
