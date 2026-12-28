package com.waleed.noor;

import android.app.AlarmManager;
import android.app.PendingIntent;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.os.Build;

import java.util.Calendar;
import java.util.Date;

/**
 * كل حاجة عن تذكير الصلاة على النبي في مكان واحد: الإعدادات، المنبّه، وقت الهدوء،
 * والقنوات. قبل كده كانت متفرّقة بين AdhanScheduler وAdhanReceiver وBootReceiver،
 * وده اللي خلّى منبّه قديم يفضل شغال جنب الجديد.
 *
 * <p>القواعد اللي لازم تفضل في الدماغ:
 * <ul>
 *   <li>منبّه واحد بس. أي جدولة بتبدأ بمسح كل المنبّهات المعروفة الأول.</li>
 *   <li>الوقت دايمًا على مضاعفات الفاصل من نص ليل اليوم بتوقيت الموبايل،
 *       مش "من دلوقتي" — عشان ما يزحشش.</li>
 *   <li>أهمية قناة الإشعار مابتتغيّرش في مكانها، فأي تغيير في الأهمية
 *       معناه معرّف قناة جديد + مسح القديم.</li>
 *   <li>setExactAndAllowWhileIdle ممكن تتأخر في وضع Doze، فالتأخير مش دليل
 *       إن الجدولة غلط.</li>
 * </ul>
 */
public final class SalawatScheduler {
    /** الـrequest code الحالي. */
    private static final int REQ_CURRENT = 1001;
    /**
     * نسخ قديمة استخدمت أرقام تانية. بنمسحها كلها عشان مايفضلش منبّه شبح
     * بيرن جنب المنبّه الجديد.
     */
    private static final int[] REQ_LEGACY = {1000, 1002, 1003, 1004, 1005, 1006, 1007, 1008, 1009, 1010};

    private static final String TAG = "NoorSalawat";
    private static final String KEY_ON = "salawat_on";
    private static final String KEY_MIN = "salawat_interval";
    private static final String KEY_SOUND = "salawat_sound";
    private static final String KEY_FROM = "salawat_quiet_from";
    private static final String KEY_TO = "salawat_quiet_to";

    private SalawatScheduler() {}

    // ---------------- الإعدادات ----------------

    /** بيحفظ اللي المستخدم اختاره، وبعدين يخلّي في الدنيا منبّه واحد بس. */
    public static void saveSettings(Context ctx, boolean on, int intervalMin, boolean sound,
                                    int quietFrom, int quietTo) {
        prefs(ctx).edit()
                .putBoolean(KEY_ON, on)
                .putInt(KEY_MIN, intervalMin)
                .putBoolean(KEY_SOUND, sound)
                .putInt(KEY_FROM, quietFrom)
                .putInt(KEY_TO, quietTo)
                .apply();
        if (on) {
            scheduleExactlyOne(ctx);
        } else {
            cancelAll(ctx);
        }
    }

    public static boolean enabled(Context ctx) {
        return prefs(ctx).getBoolean(KEY_ON, false);
    }

    public static int intervalMinutes(Context ctx) {
        int m = prefs(ctx).getInt(KEY_MIN, 15);
        return m < 1 ? 15 : m;
    }

    public static boolean quiet(Context ctx) {
        int from = prefs(ctx).getInt(KEY_FROM, 0) % (24 * 60);
        int to = prefs(ctx).getInt(KEY_TO, 5 * 60) % (24 * 60);
        if (from == to) return false;
        Calendar c = Calendar.getInstance();
        int mins = c.get(Calendar.HOUR_OF_DAY) * 60 + c.get(Calendar.MINUTE);
        return from < to ? (mins >= from && mins < to) : (mins >= from || mins < to);
    }

    // ---------------- الجدولة ----------------

    /** يمسح كل منبّهات التذكير المعروفة. بيرجّع عدد اللي اتلغى. */
    public static int cancelAll(Context ctx) {
        AlarmManager am = (AlarmManager) ctx.getSystemService(Context.ALARM_SERVICE);
        if (am == null) return 0;
        int cancelled = 0;
        int[] codes = new int[REQ_LEGACY.length + 1];
        codes[0] = REQ_CURRENT;
        System.arraycopy(REQ_LEGACY, 0, codes, 1, REQ_LEGACY.length);
        for (int code : codes) {
            PendingIntent pi = pending(ctx, code, PendingIntent.FLAG_NO_CREATE);
            if (pi == null) continue;
            try {
                am.cancel(pi);
                cancelled++;
                android.util.Log.i(TAG, "cancelled req=" + code);
            } catch (Throwable ignored) {
            }
            try { pi.cancel(); } catch (Throwable ignored) {}
        }
        return cancelled;
    }

    /**
     * منبّه واحد بس، على أقرب مضاعف للفاصل من نص الليل.
     * بيتنادى من الإعدادات، ومن كل ضربة، وبعد إعادة التشغيل.
     */
    public static void scheduleExactlyOne(Context ctx) {
        cancelAll(ctx);
        if (!enabled(ctx)) {
            android.util.Log.i(TAG, "off: nothing scheduled");
            return;
        }
        AlarmManager am = (AlarmManager) ctx.getSystemService(Context.ALARM_SERVICE);
        if (am == null) return;
        int interval = intervalMinutes(ctx);
        long now = System.currentTimeMillis();
        long at = nextSlot(now, interval);
        long after = nextSlot(at, interval);
        android.util.Log.i(TAG, "interval=" + interval + "min next=" + at + " (" + new Date(at)
                + ") next2=" + after + " (" + new Date(after) + ")");
        PendingIntent pi = pending(ctx, REQ_CURRENT, PendingIntent.FLAG_UPDATE_CURRENT);
        try {
            if (Build.VERSION.SDK_INT >= 31 && !am.canScheduleExactAlarms()) {
                am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, pi);
            } else {
                am.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, pi);
            }
        } catch (SecurityException se) {
            try {
                am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, pi);
            } catch (Throwable ignored) {
            }
        } catch (Throwable ignored) {
        }
    }

    /** أول ضربة جاية على مضاعفات الفاصل محسوبة من نص ليل اليوم (بتوقيت الموبايل). */
    static long nextSlot(long nowMs, int intervalMin) {
        Calendar c = Calendar.getInstance();
        c.setTimeInMillis(nowMs);
        c.set(Calendar.HOUR_OF_DAY, 0);
        c.set(Calendar.MINUTE, 0);
        c.set(Calendar.SECOND, 0);
        c.set(Calendar.MILLISECOND, 0);
        long midnight = c.getTimeInMillis();
        long step = intervalMin * 60000L;
        long slots = (nowMs - midnight) / step + 1;
        return midnight + slots * step;
    }

    // ---------------- الترقية والقنوات ----------------

    /**
     * أول فتح بعد تحديث: نلغي كل منبّه قديم، ونعيد الظبط من الإعدادات المحفوظة،
     * ونمسح قنوات الإشعار القديمة اللي كانت بتنوّر الشاشة.
     */
    public static void resetAfterUpdate(Context ctx) {
        int cancelled = cancelAll(ctx);
        // منبّهات التذكير اللي كانت متخزّنة جوه جدول الأذان في النسخ القديمة —
        // مرة واحدة بس، عشان التحديثات بعد كده ما تمسحش جدول الأذان
        AdhanScheduler.clearStoredPlanOnce(ctx);
        android.util.Log.i(TAG, "reset: cancelled=" + cancelled + " interval="
                + intervalMinutes(ctx) + "min on=" + enabled(ctx));
        dropOldChannels(ctx);
        if (enabled(ctx)) scheduleExactlyOne(ctx);
    }

    /** قنوات النسخة القديمة (كانت بأهمية عالية وبتنوّر الشاشة). */
    public static void dropOldChannels(Context ctx) {
        if (Build.VERSION.SDK_INT < 26) return;
        android.app.NotificationManager nm = (android.app.NotificationManager)
                ctx.getSystemService(Context.NOTIFICATION_SERVICE);
        if (nm == null) return;
        for (String old : new String[] {"salawat", "salawat_silent"}) {
            try { nm.deleteNotificationChannel(old); } catch (Throwable ignored) {}
        }
        android.util.Log.i(TAG, "old channels deleted");
    }

    // ---------------- داخلي ----------------

    private static SharedPreferences prefs(Context ctx) {
        return ctx.getSharedPreferences(AdhanScheduler.PREFS, Context.MODE_PRIVATE);
    }

    private static PendingIntent pending(Context ctx, int req, int flags) {
        Intent i = new Intent(ctx, AdhanReceiver.class);
        i.setAction(AdhanReceiver.ACTION_SALAWAT);
        i.putExtra("kind", "salawat");
        i.putExtra("voice", "adhan_salawat");
        i.putExtra("label", "الصلاة على النبي");
        i.putExtra("silent", !prefs(ctx).getBoolean(KEY_SOUND, true));
        return PendingIntent.getBroadcast(ctx, req, i,
                flags | PendingIntent.FLAG_IMMUTABLE);
    }
}
