package com.waleed.noor;

import android.app.Activity;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.net.Uri;
import android.os.Build;
import android.provider.Settings;
import android.util.Log;

import org.json.JSONObject;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.security.MessageDigest;

/**
 * التحديث الذاتي.
 *
 * check() بيقرا ملف صغير (version.json) بيتنشر مع كل نسخة على نفس صفحة الويب، وفيه رقم
 * النسخة والاسم ورابط الأبك وحجمه وبصمة sha256. لو رقم النسخة أحدث من اللي شغال، بيرجّع
 * JSON للنسخة الجديدة؛ غير كده بيرجّع فاضي (يعني مفيش إزعاج).
 *
 * startDownload() بينزّل في ثريد منفصل وبيحدّث النسبة، وRust بيقرا الحالة من status().
 * بعد التنزيل بيتأكد من الحجم والبصمة قبل ما يعتبره جاهز.
 *
 * التثبيت بيعدي على شاشة أندرويد نفسها — مفيش تثبيت صامت، ده قرار النظام مش التطبيق.
 */
public final class Updater {
    /** ملف النسخة: بيتنشر مع كل إصدار على GitHub Pages. */
    public static final String MANIFEST =
            "https://waleedabdelghafar.github.io/noor/version.json";
    private static final String PREFS = "noor";
    private static final String KEY_SKIP = "skip_update_code";
    private static final String KEY_LAST = "last_update_check";

    // حالة التنزيل — Rust بيقراها كل شوية من ثريد تاني
    private static volatile String state = "idle"; // idle | downloading | ready | error
    private static volatile int pct = 0;
    private static volatile String message = "";
    private static Thread worker;

    private Updater() {}

    private static SharedPreferences sp(Context ctx) {
        return ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE);
    }

    public static long lastCheck(Context ctx) {
        try {
            return sp(ctx).getLong(KEY_LAST, 0L);
        } catch (Throwable t) {
            return 0L;
        }
    }

    public static void setLastCheck(Context ctx, long when) {
        try {
            sp(ctx).edit().putLong(KEY_LAST, when).apply();
        } catch (Throwable ignored) {
        }
    }

    /** المستخدم قال «بعدين» للنسخة دي. */
    public static void skip(Context ctx, int code) {
        try {
            sp(ctx).edit().putInt(KEY_SKIP, code).apply();
        } catch (Throwable ignored) {
        }
    }

    private static int skipped(Context ctx) {
        try {
            return sp(ctx).getInt(KEY_SKIP, 0);
        } catch (Throwable t) {
            return 0;
        }
    }

    /** أثر للتشخيص: ملف صغير جوه مجلد التطبيق. */
    private static void trace(Context ctx, String line) {
        try {
            File dir = ctx.getExternalFilesDir(null);
            if (dir == null) dir = ctx.getFilesDir();
            File f = new File(dir, "update-check.txt");
            FileOutputStream fos = new FileOutputStream(f, true);
            fos.write((line + "\n").getBytes("UTF-8"));
            fos.close();
        } catch (Throwable ignored) {
        }
    }

    /**
     * بيقرا version.json. يرجّع JSON للنسخة الأحدث أو "" لو إحنا على آخر نسخة
     * (أو لو المستخدم قال «بعدين» للنسخة دي). بيتنادى من ثريد منفصل.
     */
    public static String check(Context ctx, int currentCode) {
        HttpURLConnection c = null;
        try {
            URL u = new URL(MANIFEST + "?t=" + System.currentTimeMillis());
            c = (HttpURLConnection) u.openConnection();
            c.setConnectTimeout(8000);
            c.setReadTimeout(8000);
            c.setRequestProperty("User-Agent", "noor-app");
            c.setRequestProperty("Cache-Control", "no-cache");
            int http = c.getResponseCode();
            trace(ctx, "http " + http + " current=" + currentCode);
            if (http != 200) return "";
            InputStream in = c.getInputStream();
            // نجمع البايتات الأول وبعدين نفكّها مرة واحدة: فك كل قطعة لوحدها
            // كان بيخرّب أي حرف عربي واقع على حدود القطعة (ملاحظات النسخة عربية)
            ByteArrayOutputStream body = new ByteArrayOutputStream();
            byte[] buf = new byte[8192];
            int n;
            while ((n = in.read(buf)) > 0) body.write(buf, 0, n);
            in.close();
            JSONObject o = new JSONObject(new String(body.toByteArray(), "UTF-8"));
            int code = o.optInt("version_code", 0);
            String name = o.optString("version_name", "");
            String url = o.optString("apk_url", "");
            long size = o.optLong("size", 0L);
            String sha = o.optString("sha256", "");
            trace(ctx, "manifest code=" + code + " name=" + name);
            if (code <= currentCode || url.isEmpty()) return "";
            if (sha.length() != 64) {
                trace(ctx, "manifest without a sha256, ignored");
                return "";
            }
            if (skipped(ctx) >= code) return "";
            JSONObject out = new JSONObject();
            out.put("code", code);
            out.put("name", name);
            out.put("url", url);
            out.put("size", size);
            out.put("sha", sha);
            return out.toString();
        } catch (Throwable t) {
            trace(ctx, "check failed " + t);
            Log.w("NoorUpdate", "check failed", t);
            return "";
        } finally {
            if (c != null) c.disconnect();
        }
    }

    /** يبدأ التنزيل في ثريد منفصل. الحالة بتتقرا من status(). */
    public static void startDownload(final Activity act, final String url, final long size,
                                     final String sha) {
        if (worker != null && worker.isAlive()) return;
        state = "downloading";
        pct = 0;
        message = "";
        worker = new Thread(new Runnable() {
            @Override
            public void run() {
                HttpURLConnection c = null;
                try {
                    File dir = new File(act.getCacheDir(), "update");
                    if (!dir.exists() && !dir.mkdirs()) throw new Exception("cache");
                    File part = new File(dir, "noor.apk.part");
                    File out = new File(dir, "noor.apk");
                    c = (HttpURLConnection) new URL(url).openConnection();
                    c.setConnectTimeout(15000);
                    c.setReadTimeout(60000);
                    c.setRequestProperty("User-Agent", "noor-app");
                    if (c.getResponseCode() != 200) throw new Exception("http " + c.getResponseCode());
                    long total = c.getContentLength() > 0 ? c.getContentLength() : size;
                    InputStream in = c.getInputStream();
                    FileOutputStream fos = new FileOutputStream(part);
                    MessageDigest md = MessageDigest.getInstance("SHA-256");
                    byte[] buf = new byte[32768];
                    long done = 0;
                    int n;
                    while ((n = in.read(buf)) > 0) {
                        fos.write(buf, 0, n);
                        md.update(buf, 0, n);
                        done += n;
                        if (total > 0) {
                            int p = (int) (done * 100 / total);
                            pct = Math.max(0, Math.min(99, p));
                        }
                    }
                    fos.close();
                    in.close();
                    c.disconnect();
                    // التحقق: الحجم والبصمة قبل ما نستخدم الملف
                    if (size > 0 && part.length() != size) throw new Exception("size");
                    // البصمة إجبارية: ملف نسخة من غير sha مرفوض، مش مقبول بالحجم بس
                    if (sha == null || sha.length() != 64) throw new Exception("no sha256");
                    if (!hex(md.digest()).equalsIgnoreCase(sha)) throw new Exception("sha");
                    if (out.exists() && !out.delete()) throw new Exception("old");
                    if (!part.renameTo(out)) throw new Exception("rename");
                    pct = 100;
                    state = "ready";
                } catch (Throwable t) {
                    message = String.valueOf(t.getMessage());
                    state = "error";
                    Log.w("NoorUpdate", "download failed", t);
                    if (c != null) c.disconnect();
                }
            }
        });
        worker.start();
    }

    private static String hex(byte[] b) {
        StringBuilder sb = new StringBuilder();
        for (byte x : b) {
            String h = Integer.toHexString(x & 0xff);
            if (h.length() == 1) sb.append('0');
            sb.append(h);
        }
        return sb.toString();
    }

    /** حالة التنزيل: {"state":..,"pct":..,"msg":..} */
    public static String status() {
        try {
            JSONObject o = new JSONObject();
            o.put("state", state);
            o.put("pct", pct);
            o.put("msg", message);
            return o.toString();
        } catch (Throwable t) {
            return "{\"state\":\"idle\",\"pct\":0,\"msg\":\"\"}";
        }
    }

    /** بعد ما التنزيل يخلص: يفتح شاشة التثبيت، أو صفحة السماح لو الإذن ناقص. */
    public static String installReady(Activity act) {
        try {
            File out = new File(new File(act.getCacheDir(), "update"), "noor.apk");
            if (!out.exists()) return "missing";
            if (Build.VERSION.SDK_INT >= 26 && !act.getPackageManager().canRequestPackageInstalls()) {
                openPermission(act);
                return "permission";
            }
            Uri apk = Uri.parse("content://" + ApkProvider.AUTHORITY + "/noor.apk");
            Intent i = new Intent(Intent.ACTION_VIEW);
            i.setDataAndType(apk, "application/vnd.android.package-archive");
            i.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION | Intent.FLAG_ACTIVITY_NEW_TASK);
            act.startActivity(i);
            return "install";
        } catch (Throwable t) {
            Log.w("NoorUpdate", "install failed", t);
            return "error";
        }
    }

    /** صفحة «تثبيت تطبيقات من مصدر غير معروف» الخاصة بالتطبيق. */
    public static void openPermission(Activity act) {
        try {
            Intent i = new Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES);
            i.setData(Uri.parse("package:" + act.getPackageName()));
            act.startActivity(i);
        } catch (Throwable ignored) {
        }
    }
}
