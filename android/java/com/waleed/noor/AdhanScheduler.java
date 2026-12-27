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


    /**
     * بيمسح الجدول المحفوظ. بيتنادى عند الترقية: نسخة قديمة كانت بتحفظ التذكير
     * جوه نفس الجدول، وكل ضربة كانت بتعيد تسليحه من الملف ده.
     */
    public static void clearStoredPlan(Context ctx) {
        ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
                .edit().putString(KEY_PLAN, "[]").apply();
        android.util.Log.i("NoorSalawat", "stored plan cleared");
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
