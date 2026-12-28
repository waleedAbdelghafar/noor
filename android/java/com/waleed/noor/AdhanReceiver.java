package com.waleed.noor;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.os.Build;

/**
 * Fired by the alarm: start the adhan service, then keep the remaining alarms scheduled.
 *
 * If Android refuses to start the foreground service from the background, we still post the
 * reminder notification, so a salawat reminder is never lost silently.
 */
public class AdhanReceiver extends BroadcastReceiver {
    public static final String ACTION_SALAWAT = "com.waleed.noor.SALAWAT";
    @Override
    public void onReceive(Context ctx, Intent intent) {
        // نسخة قديمة (5d95f81) كانت بتحط التذكير جوه جدول الأذان نفسه: منبّه بلا action
        // وبـrequest code = الدقيقة/٦٠. دي منبّهات مابنقدرش نلغيها بالهوية الحالية،
        // وأي واحدة فيها بتفضل ترن. بنتجاهلها هنا عشان تموت في صمت.
        String kind = intent != null ? intent.getStringExtra("kind") : null;
        android.util.Log.i("NoorAdhan", "alarm fired kind=" + kind + " label="
                + (intent != null ? intent.getStringExtra("label") : null)
                + " action=" + (intent != null ? intent.getAction() : null));
        boolean salawatIntent = "salawat".equals(kind);
        boolean currentIdentity = intent != null && ACTION_SALAWAT.equals(intent.getAction());
        if (salawatIntent && !currentIdentity) {
            android.util.Log.i("NoorSalawat", "legacy salawat alarm ignored");
            return;
        }
        if (currentIdentity) {
            // التذكير بيتكرر بنفسه: نجدول اللي بعده على طول، وبعدها نشوف وقت الهدوء
            boolean quiet = SalawatScheduler.quiet(ctx);
            SalawatScheduler.scheduleExactlyOne(ctx);
            if (quiet) return;
        }
        Intent svc = new Intent(ctx, AdhanService.class);
        if (intent != null) {
            svc.putExtra("voice", intent.getStringExtra("voice"));
            svc.putExtra("label", intent.getStringExtra("label"));
            svc.putExtra("kind", intent.getStringExtra("kind"));
            svc.putExtra("silent", intent.getBooleanExtra("silent", false));
        }
        boolean started = false;
        try {
            if (Build.VERSION.SDK_INT >= 26) ctx.startForegroundService(svc);
            else ctx.startService(svc);
            started = true;
        } catch (Throwable ignored) {
            started = false;
        }
        android.util.Log.i("NoorAdhan", "foreground service started=" + started);
        if (!started) {
            postFallback(ctx, intent);
        }
        AdhanScheduler.rescheduleFromPrefs(ctx);
    }

    /** إشعار بديل لو النظام منع تشغيل الخدمة من الخلفية. */
    private static void postFallback(Context ctx, Intent intent) {
        try {
            NotificationManager nm =
                    (NotificationManager) ctx.getSystemService(Context.NOTIFICATION_SERVICE);
            if (nm == null) return;
            String kind = intent != null ? intent.getStringExtra("kind") : null;
            boolean salawat = "salawat".equals(kind);
            String channel = salawat ? AdhanService.CHANNEL_SALAWAT : AdhanService.CHANNEL_ID;
            if (Build.VERSION.SDK_INT >= 26) {
                NotificationChannel ch = new NotificationChannel(channel,
                        salawat ? "الصلاة على النبي ﷺ" : "الأذان",
                        salawat ? NotificationManager.IMPORTANCE_DEFAULT
                                : NotificationManager.IMPORTANCE_HIGH);
                ch.setSound(null, null);
                nm.createNotificationChannel(ch);
            }
            Notification.Builder b = Build.VERSION.SDK_INT >= 26
                    ? new Notification.Builder(ctx, channel)
                    : new Notification.Builder(ctx);
            String label = intent != null ? intent.getStringExtra("label") : null;
            b.setContentTitle(salawat
                            ? "اللهم صل وسلم وبارك على نبينا محمد ﷺ"
                            : (label != null && !label.isEmpty() ? "الأذان — " + label : "الأذان"))
                    .setContentText("نور")
                    .setSmallIcon(android.R.drawable.ic_lock_idle_alarm)
                    .setAutoCancel(true)
                    .setCategory(salawat ? Notification.CATEGORY_REMINDER : Notification.CATEGORY_ALARM);
            Intent launch = ctx.getPackageManager().getLaunchIntentForPackage(ctx.getPackageName());
            if (launch != null) {
                launch.setFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_CLEAR_TOP);
                b.setContentIntent(PendingIntent.getActivity(ctx, 0, launch,
                        PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE));
            }
            nm.notify(salawat ? 3 : 4, b.build());
        } catch (Throwable ignored) {
        }
    }
}
