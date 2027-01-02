package id.tinydroid.queries;

import android.app.*;
import android.app.usage.StorageStatsManager;
import android.content.*;
import android.content.pm.*;
import android.os.Bundle;
import android.os.Process;
import android.os.storage.StorageManager;
import android.util.Log;
import java.security.MessageDigest;
import java.util.*;
import java.util.stream.Collectors;

/** Says which of the other apps of queries.sh this one sees. Everybody who is asked has to say the same. */
public class Queries extends Activity {
    static final String OTHERS = "id.tinydroid.other.";
    interface Ask { boolean seen() throws Exception; }
    /** (not there: an exception for some, null or a number for others) */
    private static boolean is(Ask a) throws Exception { try { return a.seen(); } catch (PackageManager.NameNotFoundException | IllegalArgumentException e) { return false; } }

    private void look(String p) throws Exception {
        PackageManager m = getPackageManager();
        LauncherApps l = getSystemService(LauncherApps.class);
        ComponentName page = new ComponentName(p, Queries.class.getName());
        Intent main = new Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER);
        byte[] cert = MessageDigest.getInstance("SHA-256").digest(m.getPackageInfo(getPackageName(), PackageManager.GET_SIGNING_CERTIFICATES).signingInfo.getApkContentsSigners()[0].toByteArray());
        Map<String, Ask> q = new LinkedHashMap<>();
        q.put("getPackageInfo", () -> m.getPackageInfo(p, 0) != null);
        q.put("getApplicationInfo", () -> m.getApplicationInfo(p, 0) != null);
        q.put("getPackageUid", () -> m.getPackageUid(p, 0) >= 0);
        q.put("getPackageGids", () -> m.getPackageGids(p) != null);
        q.put("getInstalledPackages", () -> { for (PackageInfo i : m.getInstalledPackages(0)) if (i.packageName.equals(p)) return true; return false; });
        q.put("getInstalledApplications", () -> { for (ApplicationInfo i : m.getInstalledApplications(0)) if (i.packageName.equals(p)) return true; return false; });
        q.put("getPackagesHoldingPermissions", () -> { for (PackageInfo i : m.getPackagesHoldingPermissions(new String[] { "android.permission.PACKAGE_USAGE_STATS", "android.permission.INTERNET" }, 0)) if (i.packageName.equals(p)) return true; return false; });
        q.put("queryIntentActivities", () -> { for (ResolveInfo i : m.queryIntentActivities(main, 0)) if (i.activityInfo.packageName.equals(p)) return true; return false; });
        q.put("resolveActivity", () -> m.resolveActivity(new Intent(main).setPackage(p), 0) != null);
        q.put("resolveActivity by name", () -> m.resolveActivity(new Intent().setComponent(page), 0) != null);
        q.put("getLaunchIntentForPackage", () -> m.getLaunchIntentForPackage(p) != null);
        q.put("getActivityInfo", () -> m.getActivityInfo(page, 0) != null);
        q.put("checkSignatures", () -> m.checkSignatures(getPackageName(), p) != PackageManager.SIGNATURE_UNKNOWN_PACKAGE);
        q.put("hasSigningCertificate", () -> m.hasSigningCertificate(p, cert, PackageManager.CERT_INPUT_SHA256));
        q.put("checkPermission", () -> m.checkPermission("android.permission.INTERNET", p) == PackageManager.PERMISSION_GRANTED);
        q.put("getInstallerPackageName", () -> { m.getInstallerPackageName(p); return true; });
        q.put("getInstallSourceInfo", () -> m.getInstallSourceInfo(p) != null);
        q.put("getApplicationEnabledSetting", () -> { m.getApplicationEnabledSetting(p); return true; });
        q.put("getComponentEnabledSetting", () -> { m.getComponentEnabledSetting(page); return true; });
        q.put("getResourcesForApplication", () -> m.getResourcesForApplication(p) != null);
        q.put("LauncherApps.getActivityList", () -> !l.getActivityList(p, Process.myUserHandle()).isEmpty());
        q.put("LauncherApps.isPackageEnabled", () -> l.isPackageEnabled(p, Process.myUserHandle()));
        q.put("LauncherApps.getApplicationInfo", () -> l.getApplicationInfo(p, 0, Process.myUserHandle()) != null);
        List<String> yes = new ArrayList<>(), no = new ArrayList<>();
        for (Map.Entry<String, Ask> e : q.entrySet()) (is(e.getValue()) ? yes : no).add(e.getKey());
        // (they are asked twice: the second time some of them know the answer already)
        for (Map.Entry<String, Ask> e : q.entrySet()) if (is(e.getValue()) != yes.contains(e.getKey())) no.add(e.getKey() + " (then)");
        // (this one says how big it is instead)
        if (is(() -> getSystemService(StorageStatsManager.class).queryStatsForPackage(StorageManager.UUID_DEFAULT, p, Process.myUserHandle()) != null) != no.isEmpty()) say("knows how big " + p + " is: " + no.isEmpty());
        if (no.isEmpty()) { String f = m.getInstallerPackageName(p); seen.add(p.substring(OTHERS.length()) + ":" + m.getPackageInfo(p, 0).versionCode + (f == null ? "" : "<" + f.substring(f.lastIndexOf('.') + 1))); }
        else if (!yes.isEmpty()) say("DISAGREE about " + p + ": seen by " + yes + ", not by " + no);
    }
    private final List<String> seen = new ArrayList<>();
    private void say(String s) { Log.i("queries", getPackageName().substring("id.tinydroid.ask.".length()) + " " + s); }
    private void look() {
        seen.clear();
        try { for (String p : new String[] { "plain", "opens", "holds", "hides", "late" }) look(OTHERS + p); } catch (Exception e) { throw new RuntimeException(e); }
        say("sees [" + String.join(" ", seen) + "]");
    }
    @Override protected void onCreate(Bundle b) {
        super.onCreate(b);
        IntentFilter f = new IntentFilter(Intent.ACTION_PACKAGE_ADDED);
        f.addAction(Intent.ACTION_PACKAGE_REPLACED); f.addAction(Intent.ACTION_PACKAGE_REMOVED); f.addAction(Intent.ACTION_PACKAGE_FULLY_REMOVED); f.addDataScheme("package");
        registerReceiver(new BroadcastReceiver() { @Override public void onReceive(Context c, Intent i) { say("hears " + i.getAction().replaceAll(".*PACKAGE_", "")); } }, f);
        look();
    }
    private static String name(ResolveInfo r) { return r == null ? "nobody" : r.activityInfo.packageName.replace(OTHERS, "") + "/" + r.activityInfo.name.replaceAll(".*\\.", ""); }
    private void find(Intent i) { say("finds " + getPackageManager().queryIntentActivities(i, 0).stream().map(Queries::name).sorted().collect(Collectors.joining(" ")) + ", best " + name(getPackageManager().resolveActivity(i, PackageManager.MATCH_DEFAULT_ONLY))); }
    /** queries.sh wants to know once more, or who takes something, or that another one opens, or goes */
    @Override protected void onNewIntent(Intent i) {
        String open = i.getStringExtra("open"), away = i.getStringExtra("away"), find = i.getStringExtra("find"), start = i.getStringExtra("start"), meta = i.getStringExtra("meta");
        if (meta != null) {
            PackageManager m = getPackageManager();
            boolean feat = false; String val = null, aval = null;
            for (PackageInfo p : m.getInstalledPackages(PackageManager.GET_CONFIGURATIONS | PackageManager.GET_META_DATA | PackageManager.GET_SIGNING_CERTIFICATES)) {
                if (!p.packageName.equals(meta)) continue;
                if (p.reqFeatures != null) for (FeatureInfo f : p.reqFeatures) if ("id.tinydroid.plugin".equals(f.name)) feat = true;
                if (p.applicationInfo != null && p.applicationInfo.metaData != null) val = p.applicationInfo.metaData.getString("id.tinydroid.plugin.name");
            }
            for (ApplicationInfo a : m.getInstalledApplications(PackageManager.GET_META_DATA))
                if (a.packageName.equals(meta) && a.metaData != null) aval = a.metaData.getString("id.tinydroid.plugin.name");
            say("meta " + meta + " feat=" + feat + " val=" + val + " aval=" + aval);
            return;
        }
        try {
            if (find != null) { find(Intent.parseUri(find, 0)); return; }
            if (start != null) { startActivity(Intent.parseUri(start, 0)); return; }
        } catch (ActivityNotFoundException e) { say("finds nobody to open it"); return; } catch (java.net.URISyntaxException e) { throw new RuntimeException(e); }
        if (open != null) startActivity(new Intent().setClassName(open, Queries.class.getName()).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
        else if (away != null) {
            registerReceiver(new BroadcastReceiver() { @Override public void onReceive(Context c, Intent r) { say("uninstalls " + away + ": " + r.getIntExtra(PackageInstaller.EXTRA_STATUS, 99)); } }, new IntentFilter(away));
            getPackageManager().getPackageInstaller().uninstall(away, PendingIntent.getBroadcast(this, 0, new Intent(away), 0).getIntentSender());
        } else look();
    }
}
