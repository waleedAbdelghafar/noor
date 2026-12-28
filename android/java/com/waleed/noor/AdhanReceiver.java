package com.waleed.noor;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.ContentResolver;
import android.content.Context;
import android.content.Intent;
import android.media.AudioAttributes;
import android.net.Uri;
import android.os.Build;

/**
 * Fired by the alarm: start the adhan service, then keep the remaining alarms scheduled.
 *
 * If Android refuses to start the foreground service from the background, we still post the
 * notification — and for the adhan that notification carries the muezzin's voice as its own
 * sound, on the alarm stream, so the adhan is heard even when the service is blocked.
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
        } catch (Throwable t) {
            started = false;
            android.util.Log.w("NoorAdhan", "foreground service refused: " + t);
        }
        android.util.Log.i("NoorAdhan", "foreground service started=" + started);
        if (!started) {
            postFallback(ctx, intent);
        }
        AdhanScheduler.rescheduleFromPrefs(ctx);
    }

    /**
     * إشعار بديل لو النظام منع تشغيل الخدمة من الخلفية.
     * الأذان هنا بيطلع صوت من الإشعار نفسه (قناة صوتها ملف الأذان على قناة المنبه)،
     * عشان مايفضلش الأذان ساكت من غير ما المستخدم يعرف ليه.
     */
    private static void postFallback(Context ctx, Intent intent) {
        try {
            NotificationManager nm =
                    (NotificationManager) ctx.getSystemService(Context.NOTIFICATION_SERVICE);
            if (nm == null) return;
            String kind = intent != null ? intent.getStringExtra("kind") : null;
            boolean salawat = "salawat".equals(kind);
            boolean silent = intent != null && intent.getBooleanExtra("silent", false);
            String voice = intent != null ? intent.getStringExtra("voice") : null;
            if (voice == null || voice.isEmpty()) voice = "adhan_1";
            String channel = channelFor(ctx, nm, salawat, silent, voice);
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
            android.util.Log.i("NoorAdhan", "fallback notification posted channel=" + channel
                    + " silent=" + silent);
        } catch (Throwable t) {
            android.util.Log.w("NoorAdhan", "fallback notification failed: " + t);
        }
    }

    /**
     * قناة الإشعار البديل. الأذان: صوت الملف على قناة المنبه + اهتزاز.
     * كل صوت له قناة باسمه، لأن صوت القناة ما بيتغيّرش بعد إنشائها.
     */
    private static String channelFor(Context ctx, NotificationManager nm,
                                     boolean salawat, boolean silent, String voice) {
        if (Build.VERSION.SDK_INT < 26) {
            return salawat ? AdhanService.CHANNEL_SALAWAT : AdhanService.CHANNEL_ID;
        }
        String id;
        int importance;
        if (salawat) {
            id = silent ? "salawat_fallback_silent" : "salawat_fallback_" + voice;
            importance = NotificationManager.IMPORTANCE_DEFAULT;
        } else {
            id = silent ? "adhan_fallback_silent" : "adhan_fallback_" + voice;
            importance = NotificationManager.IMPORTANCE_HIGH;
        }
        NotificationChannel ch = new NotificationChannel(id,
                salawat ? "الصلاة على النبي ﷺ (بديل)" : "الأذان (بديل)", importance);
        if (silent) {
            ch.setSound(null, null);
            ch.enableVibration(false);
        } else {
            int res = ctx.getResources().getIdentifier(voice, "raw", ctx.getPackageName());
            if (res == 0) res = ctx.getResources().getIdentifier("adhan_1", "raw", ctx.getPackageName());
            Uri sound = Uri.parse(ContentResolver.SCHEME_ANDROID_RESOURCE + "://"
                    + ctx.getPackageName() + "/" + res);
            AudioAttributes attrs = new AudioAttributes.Builder()
                    .setUsage(AudioAttributes.USAGE_ALARM)
                    .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION)
                    .build();
            ch.setSound(sound, attrs);
            ch.enableVibration(true);
            ch.setBypassDnd(true);
        }
        ch.setShowBadge(false);
        nm.createNotificationChannel(ch);
        return id;
    }
}
