package com.waleed.noor;

import android.app.AlarmManager;
import android.app.PendingIntent;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.os.Build;

import org.json.JSONArray;
import org.json.JSONObject;

/**
 * Schedules adhan alarms. Rust calls sync() whenever the prayer times or the
 * adhan settings change, with a JSON array of {"at": millis, "voice": "...", "label": "..."}.
 */
public final class AdhanScheduler {
    public static final String PREFS = "noor";
    public static final String KEY_PLAN = "adhan_plan";

    private AdhanScheduler() {}

    public static void sync(Context ctx, String json) {
        SharedPreferences sp = ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE);
        sp.edit().putString(KEY_PLAN, json).apply();
        scheduleAll(ctx, json);
    }

    public static void scheduleAll(Context ctx, String json) {
        AlarmManager am = (AlarmManager) ctx.getSystemService(Context.ALARM_SERVICE);
        if (am == null) return;
        long now = System.currentTimeMillis();
        try {
            JSONArray arr = new JSONArray(json == null ? "[]" : json);
            for (int i = 0; i < arr.length(); i++) {
                JSONObject o = arr.getJSONObject(i);
                long at = o.optLong("at", 0);
                if (at <= now + 2000) continue;
                Intent intent = new Intent(ctx, AdhanReceiver.class);
                intent.putExtra("voice", o.optString("voice", "adhan_1"));
                intent.putExtra("label", o.optString("label", ""));
                intent.putExtra("kind", o.optString("kind", "adhan"));
                intent.putExtra("silent", o.optBoolean("silent", false));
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
    }


    // ---------------- تذكير الصلاة على النبي ----------------
    private static final int SALAWAT_REQ = 1001;
    private static final String KEY_SAL_ON = "salawat_on";
    private static final String KEY_SAL_MIN = "salawat_interval";
    private static final String KEY_SAL_SOUND = "salawat_sound";
    private static final String KEY_SAL_FROM = "salawat_quiet_from";
    private static final String KEY_SAL_TO = "salawat_quiet_to";

    /**
     * يظبط تذكير الصلاة على النبي كمنبّه دقيق متكرر كل الفاصل اللي اختاره المستخدم.
     * كل مرة بيضرب، AdhanReceiver بيجدول اللي بعده على مضاعفات الفاصل من نص الليل،
     * فالتوقيت مابيزحشش ومايحتاجش التطبيق يكون مفتوح.
     */
    public static void syncSalawat(Context ctx, boolean on, int intervalMin, boolean sound,
                                   int quietFrom, int quietTo) {
        SharedPreferences sp = ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE);
        sp.edit()
                .putBoolean(KEY_SAL_ON, on)
                .putInt(KEY_SAL_MIN, intervalMin)
                .putBoolean(KEY_SAL_SOUND, sound)
                .putInt(KEY_SAL_FROM, quietFrom)
                .putInt(KEY_SAL_TO, quietTo)
                .apply();
        AlarmManager am = (AlarmManager) ctx.getSystemService(Context.ALARM_SERVICE);
        if (am != null) {
            try { am.cancel(salawatPi(ctx)); } catch (Throwable ignored) {}
        }
        if (on) scheduleNextSalawat(ctx);
    }

    private static PendingIntent salawatPi(Context ctx) {
        SharedPreferences sp = ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE);
        boolean sound = sp.getBoolean(KEY_SAL_SOUND, true);
        Intent i = new Intent(ctx, AdhanReceiver.class);
        i.setAction(AdhanReceiver.ACTION_SALAWAT);
        i.putExtra("kind", "salawat");
        i.putExtra("voice", "adhan_salawat");
        i.putExtra("label", "الصلاة على النبي");
        i.putExtra("silent", !sound);
        return PendingIntent.getBroadcast(ctx, SALAWAT_REQ, i,
                PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE);
    }

    /** يجدول الضربة الجاية — بيتنادى من الإعدادات، ومن كل ضربة، ومن بعد إعادة التشغيل. */
    public static void scheduleNextSalawat(Context ctx) {
        SharedPreferences sp = ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE);
        if (!sp.getBoolean(KEY_SAL_ON, false)) return;
        int interval = sp.getInt(KEY_SAL_MIN, 15);
        if (interval < 1) interval = 15;
        AlarmManager am = (AlarmManager) ctx.getSystemService(Context.ALARM_SERVICE);
        if (am == null) return;
        long at = nextSlot(System.currentTimeMillis(), interval);
        long after = nextSlot(at, interval);
        // سطر في اللوج يثبت الفاصل اللي اشتغل فعلاً والضربتين الجايين على الساعة
        android.util.Log.i("NoorSalawat", "interval=" + interval + "min next=" + at
                + " (" + new java.util.Date(at) + ") next2=" + after
                + " (" + new java.util.Date(after) + ")");
        PendingIntent pi = salawatPi(ctx);
        try {
            if (Build.VERSION.SDK_INT >= 31 && !am.canScheduleExactAlarms()) {
                am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, pi);
            } else {
                am.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, pi);
            }
        } catch (SecurityException se) {
            try { am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, pi); } catch (Throwable ignored) {}
        } catch (Throwable ignored) {
        }
    }

    /** يمسح قنوات التذكير القديمة اللي كانت بتنوّر الشاشة (بتتنادى عند الفتح بعد تحديث). */
    public static void dropOldChannels(Context ctx) {
        if (Build.VERSION.SDK_INT < 26) return;
        android.app.NotificationManager nm = (android.app.NotificationManager)
                ctx.getSystemService(Context.NOTIFICATION_SERVICE);
        if (nm == null) return;
        for (String old : new String[] {"salawat", "salawat_silent"}) {
            try { nm.deleteNotificationChannel(old); } catch (Throwable ignored) {}
        }
        android.util.Log.i("NoorSalawat", "old channels deleted");
    }

    /**
     * أول فتح بعد تحديث (أو تغيير الفاصل): نلغي أي منبّه متبقّي من النسخة القديمة
     * ونعيد الظبط من الإعدادات المحفوظة. من غير ده، منبّه اتظبط على ٥ دقايق
     * قبل التحديث بيفضل شغال زي ما هو.
     */
    public static void resetSalawat(Context ctx) {
        AlarmManager am = (AlarmManager) ctx.getSystemService(Context.ALARM_SERVICE);
        if (am != null) {
            try { am.cancel(salawatPi(ctx)); } catch (Throwable ignored) {}
        }
        SharedPreferences sp = ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE);
        android.util.Log.i("NoorSalawat", "reset: interval=" + sp.getInt(KEY_SAL_MIN, 15)
                + "min on=" + sp.getBoolean(KEY_SAL_ON, false));
        if (sp.getBoolean(KEY_SAL_ON, false)) scheduleNextSalawat(ctx);
    }

    /** أول دقيقة جاية على مضاعفات الفاصل محسوبة من نص الليل. */
    static long nextSlot(long nowMs, int intervalMin) {
        java.util.Calendar c = java.util.Calendar.getInstance();
        c.setTimeInMillis(nowMs);
        c.set(java.util.Calendar.HOUR_OF_DAY, 0);
        c.set(java.util.Calendar.MINUTE, 0);
        c.set(java.util.Calendar.SECOND, 0);
        c.set(java.util.Calendar.MILLISECOND, 0);
        long midnight = c.getTimeInMillis();
        long step = intervalMin * 60000L;
        long slots = (nowMs - midnight) / step + 1;
        return midnight + slots * step;
    }

    /** هل إحنا في وقت الهدوء؟ */
    public static boolean salawatQuiet(Context ctx) {
        SharedPreferences sp = ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE);
        int from = sp.getInt(KEY_SAL_FROM, 0) % (24 * 60);
        int to = sp.getInt(KEY_SAL_TO, 5 * 60) % (24 * 60);
        if (from == to) return false;
        java.util.Calendar c = java.util.Calendar.getInstance();
        int mins = c.get(java.util.Calendar.HOUR_OF_DAY) * 60 + c.get(java.util.Calendar.MINUTE);
        return from < to ? (mins >= from && mins < to) : (mins >= from || mins < to);
    }

    public static void rescheduleFromPrefs(Context ctx) {
        String json = ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
                .getString(KEY_PLAN, "[]");
        scheduleAll(ctx, json);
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
