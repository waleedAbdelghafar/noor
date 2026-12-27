package com.waleed.noor;

import android.app.Activity;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.net.Uri;
import android.os.Build;
import android.provider.Settings;
import android.util.Log;

import java.io.File;
import java.io.FileOutputStream;
import java.io.FileWriter;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.URL;

/**
 * Self update from GitHub releases.
 *
 * check() looks at the newest release and returns "tag|apk-url" when that tag is newer
 * than the running version, or "" when there is nothing new. The caller decides what to show;
 * nothing is downloaded or installed without the user tapping.
 *
 * Only the arm64 APK asset is used, which is what the phone needs.
 */
public final class Updater {
    private static final String API =
            "https://api.github.com/repos/waleedAbdelghafar/noor/releases/latest";
    private static final String PREFS = "noor";
    private static final String KEY_SKIP = "skip_update";

    private Updater() {}

    /** "1.2.3" → comparable number; anything unparsable counts as 0. */
    private static int[] ver(String v) {
        String s = v == null ? "" : v.trim();
        if (s.startsWith("v") || s.startsWith("V")) s = s.substring(1);
        String[] parts = s.split("[.-]");
        int[] out = new int[] {0, 0, 0};
        for (int i = 0; i < 3 && i < parts.length; i++) {
            try {
                out[i] = Integer.parseInt(parts[i].replaceAll("[^0-9]", ""));
            } catch (Throwable ignored) {
                out[i] = 0;
            }
        }
        return out;
    }

    private static int cmp(int[] a, int[] b) {
        for (int i = 0; i < 3; i++) {
            if (a[i] != b[i]) return a[i] < b[i] ? -1 : 1;
        }
        return 0;
    }

    /** أثر التشخيص: بيكتب في ملف جوه التطبيق عشان نتأكد إن الفحص اشتغل فعلاً. */
    private static void trace(Context ctx, String line) {
        try {
            File dir = ctx.getExternalFilesDir(null);
            if (dir == null) dir = ctx.getFilesDir();
            File f = new File(dir, "update-check.txt");
            FileWriter w = new FileWriter(f, true);
            w.write(line + "\n");
            w.close();
        } catch (Throwable ignored) {
        }
    }

    /** Runs on a background thread; returns "" or "tag|url". */
    public static String check(Context ctx, String current) {
        HttpURLConnection c = null;
        try {
            trace(ctx, "start current=" + current);
            Log.i("NoorUpdate", "check current=" + current);
            URL u = new URL(API);
            c = (HttpURLConnection) u.openConnection();
            c.setConnectTimeout(8000);
            c.setReadTimeout(8000);
            c.setRequestProperty("Accept", "application/vnd.github+json");
            c.setRequestProperty("User-Agent", "noor-app");
            int code = c.getResponseCode();
            trace(ctx, "http " + code);
            Log.i("NoorUpdate", "http " + code);
            if (code != 200) return "";
            StringBuilder sb = new StringBuilder();
            InputStream in = c.getInputStream();
            byte[] buf = new byte[8192];
            int n;
            while ((n = in.read(buf)) > 0) sb.append(new String(buf, 0, n, "UTF-8"));
            in.close();
            String body = sb.toString();

            String tag = field(body, "\"tag_name\"");
            trace(ctx, "tag=" + tag);
            Log.i("NoorUpdate", "tag=" + tag);
            if (tag.isEmpty()) return "";
            if (cmp(ver(tag), ver(current)) <= 0) return "";

            // أول ملف اسمه بينتهي بـ arm64.apk
            String apk = "";
            int i = 0;
            while (true) {
                int j = body.indexOf("\"browser_download_url\"", i);
                if (j < 0) break;
                int q1 = body.indexOf('"', body.indexOf(':', j) + 1);
                int q2 = body.indexOf('"', q1 + 1);
                if (q1 < 0 || q2 < 0) break;
                String link = body.substring(q1 + 1, q2);
                if (link.endsWith("arm64.apk")) {
                    apk = link;
                    break;
                }
                i = q2;
            }
            if (apk.isEmpty()) return "";

            SharedPreferences sp = ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE);
            if (sp.getString(KEY_SKIP, "").equals(tag)) return "";
            trace(ctx, "newer " + tag + " " + apk);
            Log.i("NoorUpdate", "newer: " + tag + " " + apk);
            return tag + "|" + apk;
        } catch (Throwable t) {
            trace(ctx, "failed " + t);
            Log.w("NoorUpdate", "failed", t);
            return "";
        } finally {
            if (c != null) c.disconnect();
        }
    }

    private static String field(String body, String key) {
        int i = body.indexOf(key);
        if (i < 0) return "";
        int q1 = body.indexOf('"', body.indexOf(':', i) + 1);
        int q2 = body.indexOf('"', q1 + 1);
        if (q1 < 0 || q2 < 0) return "";
        return body.substring(q1 + 1, q2);
    }

    /** تحميل الـAPK وتشغيل شاشة التثبيت. يرجّع رسالة قصيرة للحالة. */
    public static String install(Activity act, String url) {
        try {
            if (Build.VERSION.SDK_INT >= 26 && !act.getPackageManager().canRequestPackageInstalls()) {
                // لازم المستخدم يسمح بالتثبيت من التطبيق ده مرة واحدة
                Intent i = new Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES);
                i.setData(Uri.parse("package:" + act.getPackageName()));
                act.startActivity(i);
                return "settings";
            }
            File dir = new File(act.getCacheDir(), "update");
            if (!dir.exists()) dir.mkdirs();
            File out = new File(dir, "noor.apk");
            HttpURLConnection c = (HttpURLConnection) new URL(url).openConnection();
            c.setConnectTimeout(15000);
            c.setReadTimeout(60000);
            c.setRequestProperty("User-Agent", "noor-app");
            if (c.getResponseCode() != 200) return "download";
            InputStream in = c.getInputStream();
            FileOutputStream fos = new FileOutputStream(out);
            byte[] buf = new byte[16384];
            int n;
            while ((n = in.read(buf)) > 0) fos.write(buf, 0, n);
            fos.close();
            in.close();
            c.disconnect();

            Uri apk = Uri.parse("content://" + act.getPackageName() + ".files/noor.apk");
            Intent i = new Intent(Intent.ACTION_VIEW);
            i.setDataAndType(apk, "application/vnd.android.package-archive");
            i.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION | Intent.FLAG_ACTIVITY_NEW_TASK);
            act.startActivity(i);
            return "install";
        } catch (Throwable t) {
            return "error";
        }
    }

    /** يخزّن إن المستخدم قال «بعدين» للنسخة دي. */
    public static void skip(Context ctx, String tag) {
        ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
                .edit()
                .putString(KEY_SKIP, tag)
                .apply();
    }
}
