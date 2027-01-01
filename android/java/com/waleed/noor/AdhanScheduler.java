package com.waleed.noor;

import android.app.AlarmManager;
import android.app.PendingIntent;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.os.Build;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.TimeZone;

/**
 * Schedules adhan alarms. Rust calls sync() whenever the prayer times or the
 * adhan settings change, with a JSON array of {"at": millis, "voice": "...", "label": "..."}.
 *
 * <p>الجدول بيتخزن مع المنطقة الزمنية اللي اتحسب بيها. لما الموبايل يغيّر منطقته
 * (أو التوقيت الصيفي يبدأ/يخلص) بنزحزح كل الأوقات بنفس فرق الساعات ونعيد التسليح،
 * بدل ما الأذان يفضل بيرن على التوقيت القديم.
 */
public final class AdhanScheduler {
    public static final String PREFS = "noor";
    public static final String KEY_PLAN = "adhan_plan";
    /** دقايق فرق المنطقة الزمنية وقت ما الجدول اتحسب. */
    public static final String KEY_OFFSET = "adhan_plan_offset";
    /** مرة واحدة بس: تنضيف منبهات التذكير القديمة اللي كانت متخزنة جوه جدول الأذان. */
    private static final String KEY_LEGACY_CLEARED = "legacy_plan_cleared";
    /** مرة واحدة بس: مسح المنبهات اليتيمة اللي سابتها النسخ القديمة. */
    private static final String KEY_SWEPT = "alarm_sweep_done_520";

    private AdhanScheduler() {}

    public static void sync(Context ctx, String json) {
        SharedPreferences sp = ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE);
        // نلغي المنبهات القديمة الأول بنفس هويتها اللي اتسجلت بيها (نفس requestCode)،
        // وإلا لو المدينة أو الطريقة أو التوقيت اتغيّر، القديم يفضل مسلّح ويضرب
        // في وقته القديم — والأذان والتنبيه الجداد يتسلحوا معاه.
        boolean fresh = sp.getAll().isEmpty();
        cancelAll(ctx, sp.getString(KEY_PLAN, "[]"));
        // تثبيت جديد مافيش عليه منبهات قديمة، فمش محتاج المسح (وبيتفادى أي تأخير أول تشغيل)
        if (fresh) sp.edit().putBoolean(KEY_SWEPT, true).apply();
        else sweepStaleAlarmsOnce(ctx);
        sp.edit()
                .putString(KEY_PLAN, json)
                .putInt(KEY_OFFSET, currentOffsetMinutes())
                .apply();
        scheduleAll(ctx, json);
    }

    /** يلغي كل منبهات جدول معيّن، أذان وتنبيه اقتراب، بنفس الهوية اللي اتسلحوا بيها. */
    public static int cancelAll(Context ctx, String json) {
        AlarmManager am = (AlarmManager) ctx.getSystemService(Context.ALARM_SERVICE);
        if (am == null) return 0;
        int cancelled = 0;
        int seen = 0;
        try {
            JSONArray arr = new JSONArray(json == null ? "[]" : json);
            for (int i = 0; i < arr.length(); i++) {
                JSONObject o = arr.getJSONObject(i);
                long at = o.optLong("at", 0);
                if (at <= 0) continue;
                seen++;
                int requestCode = (int) ((at / 60000L) & 0x7fffffff);
                Intent intent = new Intent(ctx, AdhanReceiver.class);
                intent.putExtra("kind", o.optString("kind", "adhan"));
                PendingIntent pi = PendingIntent.getBroadcast(
                        ctx, requestCode, intent,
                        PendingIntent.FLAG_NO_CREATE | PendingIntent.FLAG_IMMUTABLE);
                if (pi == null) continue;
                am.cancel(pi);
                pi.cancel();
                cancelled++;
            }
        } catch (Exception ignored) {
        }
        android.util.Log.i("NoorAdhan", "old plan cancelled entries=" + seen
                + " cancelled=" + cancelled);
        return cancelled;
    }

    public static void scheduleAll(Context ctx, String json) {
        AlarmManager am = (AlarmManager) ctx.getSystemService(Context.ALARM_SERVICE);
        if (am == null) return;
        long now = System.currentTimeMillis();
        int armed = 0;
        try {
            JSONArray arr = new JSONArray(json == null ? "[]" : json);
            for (int i = 0; i < arr.length(); i++) {
                JSONObject o = arr.getJSONObject(i);
                long at = o.optLong("at", 0);
                if (at <= now + 2000) continue;
                armed++;
                Intent intent = new Intent(ctx, AdhanReceiver.class);
                intent.putExtra("voice", o.optString("voice", "adhan_makkah"));
                intent.putExtra("label", o.optString("label", ""));
                intent.putExtra("kind", o.optString("kind", "adhan"));
                intent.putExtra("silent", o.optBoolean("silent", false));
                intent.putExtra("lead", o.optInt("lead", 5));
                int requestCode = (int) ((at / 60000L) & 0x7fffffff);
                PendingIntent pi = PendingIntent.getBroadcast(
                        ctx, requestCode, intent,
                        PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE);
                try {
                    if (Build.VERSION.SDK_INT >= 31 && !am.canScheduleExactAlarms()) {
                        am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, pi);
                    } else {
                        am.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, pi);
                    }
                } catch (SecurityException se) {
                    am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, pi);
                }
            }
        } catch (Exception ignored) {
        }
        android.util.Log.i("NoorAdhan", "plan armed alarms=" + armed);
    }

    /**
     * مرة واحدة عند الترقية: نسخة قديمة كانت بتحفظ التذكير جوه نفس الجدول، وكل ضربة
     * كانت بتعيد تسليحه من الملف ده. بنمسحه مرة واحدة بس — بعد كده الجدول بيتحفظ
     * عادي وما بيتمسحش مع التحديثات، وإلا الأذان بيقف لحد ما المستخدم يفتح التطبيق.
     */
    public static void clearStoredPlanOnce(Context ctx) {
        SharedPreferences sp = ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE);
        if (sp.getBoolean(KEY_LEGACY_CLEARED, false)) return;
        sp.edit().putString(KEY_PLAN, "[]").putBoolean(KEY_LEGACY_CLEARED, true).apply();
        android.util.Log.i("NoorSalawat", "legacy stored plan cleared (once)");
    }

    /** يعيد تسليح الجدول المحفوظ، ويصلّح أوقاته لو المنطقة الزمنية اتغيرت. */
    public static void rescheduleFromPrefs(Context ctx) {
        SharedPreferences sp = ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE);
        // نلغي المسلّح بالأوقات المخزنة الأول، وإلا كل إعادة تسليح (بوت/تغيير وقت/منطقة)
        // تضيف طاقم منبهات جديد فوق القديم — وده اللي كان بيخلي الأذان يضرب مرتين.
        cancelAll(ctx, sp.getString(KEY_PLAN, "[]"));
        String json = shiftedPlan(ctx, sp);
        scheduleAll(ctx, json);
    }

    /**
     * مرة واحدة عند الترقية: النسخ القديمة كانت بتعيد التسليح من غير ما تلغي القديم،
     * فممكن يكون على الموبايل منبهات يتيمة مش موجودة في الجدول المحفوظ. بنمسح كل
     * دقيقة في الـ٣١ يوم الجايين (هوية المنبه = دقيقته)، وبعدها الجدول الجديد بيتسلح.
     */
    public static void sweepStaleAlarmsOnce(Context ctx) {
        SharedPreferences sp = ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE);
        if (sp.getBoolean(KEY_SWEPT, false)) return;
        AlarmManager am = (AlarmManager) ctx.getSystemService(Context.ALARM_SERVICE);
        if (am == null) return;
        long minute = System.currentTimeMillis() / 60000L;
        int scanned = 0;
        int cancelled = 0;
        for (long m = minute; m < minute + 31L * 24L * 60L; m++) {
            int requestCode = (int) (m & 0x7fffffff);
            Intent intent = new Intent(ctx, AdhanReceiver.class);
            PendingIntent pi = PendingIntent.getBroadcast(
                    ctx, requestCode, intent,
                    PendingIntent.FLAG_NO_CREATE | PendingIntent.FLAG_IMMUTABLE);
            scanned++;
            if (pi == null) continue;
            am.cancel(pi);
            pi.cancel();
            cancelled++;
        }
        sp.edit().putBoolean(KEY_SWEPT, true).apply();
        android.util.Log.i("NoorAdhan", "stale alarm sweep done minutes=" + scanned
                + " orphans_cancelled=" + cancelled);
    }

    /** يزحزح كل أوقات الجدول بفرق المنطقة الزمنية، ويرجّع الجدول الصح. */
    private static String shiftedPlan(Context ctx, SharedPreferences sp) {
        String json = sp.getString(KEY_PLAN, "[]");
        int stored = sp.getInt(KEY_OFFSET, Integer.MIN_VALUE);
        int now = currentOffsetMinutes();
        if (stored == Integer.MIN_VALUE) {
            sp.edit().putInt(KEY_OFFSET, now).apply();
            return json;
        }
        long delta = ((long) now - (long) stored) * 60000L;
        if (delta == 0) return json;
        try {
            JSONArray arr = new JSONArray(json == null ? "[]" : json);
            for (int i = 0; i < arr.length(); i++) {
                JSONObject o = arr.getJSONObject(i);
                o.put("at", o.optLong("at", 0) + delta);
            }
            String shifted = arr.toString();
            sp.edit().putString(KEY_PLAN, shifted).putInt(KEY_OFFSET, now).apply();
            android.util.Log.i("NoorSalawat",
                    "plan shifted by " + (delta / 60000L) + " min for the new timezone");
            return shifted;
        } catch (Exception e) {
            return json;
        }
    }

    private static int currentOffsetMinutes() {
        return TimeZone.getDefault().getOffset(System.currentTimeMillis()) / 60000;
    }

    /** Play a voice right now (used by the settings preview). */
    public static void preview(Context ctx, String voice) {
        Intent svc = new Intent(ctx, AdhanService.class);
        svc.putExtra("voice", voice);
        svc.putExtra("label", "تجربة");
        if (Build.VERSION.SDK_INT >= 26) ctx.startForegroundService(svc);
        else ctx.startService(svc);
    }

    /** Stop whatever is playing right now (a preview or a real adhan). */
    public static void stop(Context ctx) {
        Intent svc = new Intent(ctx, AdhanService.class).setAction(AdhanService.ACTION_STOP);
        try {
            ctx.startService(svc);
        } catch (Exception ignored) {
        }
    }
}
