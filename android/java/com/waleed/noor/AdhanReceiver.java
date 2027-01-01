package com.waleed.noor;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.ContentResolver;
import android.content.Context;
import android.content.Intent;
import android.content.res.AssetFileDescriptor;
import android.media.AudioAttributes;
import android.media.MediaPlayer;
import android.net.Uri;
import android.os.Build;
import android.os.PowerManager;

/**
 * Fired by the alarm: start the adhan service, then keep the remaining alarms scheduled.
 *
 * «اقتربت صلاة …» بيشتغل من الرسبفر نفسه (صوت + إشعار) بمفتاح واحد في الإعدادات،
 * من غير خدمة في الخلفية.
 */
public class AdhanReceiver extends BroadcastReceiver {
    public static final String ACTION_SALAWAT = "com.waleed.noor.SALAWAT";

    /** المشغّل بتاع «اقتربت صلاة» — لازم يفضل عايش لحد ما المقطع يخلص */
    private static MediaPlayer approachPlayer;
    private static PowerManager.WakeLock approachLock;

    @Override
    public void onReceive(Context ctx, Intent intent) {
        // نسخة قديمة (5d95f81) كانت بتحط التذكير جوه جدول الأذان نفسه: منبّه بلا action
        // وبـrequest code = الدقيقة/٦٠. دي منبّهات مابنقدرش نلغيها بالهوية الحالية،
        // وأي واحدة فيها بتفضل ترن. بنتجاهلها هنا عشان تموت في صمت.
        String kind = intent != null ? intent.getStringExtra("kind") : null;
        android.util.Log.i("NoorAdhan", "alarm fired kind=" + kind + " label="
                + (intent != null ? intent.getStringExtra("label") : null)
                + " action=" + (intent != null ? intent.getAction() : null));

        // «اقتربت صلاة …»: صوت + إشعار، الاتنين على نفس المفتاح
        if ("approach".equals(kind)) {
            String voice = intent != null ? intent.getStringExtra("voice") : null;
            String label = intent != null ? intent.getStringExtra("label") : null;
            int lead = intent != null ? intent.getIntExtra("lead", 5) : 5;
            playApproach(ctx, voice);
            postApproachNotification(ctx, label, lead);
            AdhanScheduler.rescheduleFromPrefs(ctx);
            return;
        }
        // الأذان جه: نشيل إشعار «اقتربت صلاة» بتاع نفس الصلاة
        cancelApproachNotification(ctx);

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
     * يشغّل مقطع «اقتربت صلاة …» على قناة المنبه من غير خدمة ولا إشعار.
     * المنبّه بيصحّي الجهاز، والـwake lock بيمنع النوم لحد ما المقطع (٣ ثواني) يخلص.
     */
    private static void playApproach(Context ctx, String voice) {
        if (voice == null || voice.isEmpty()) voice = "approach_asr";
        try {
            stopApproach();
            int id = ctx.getResources().getIdentifier(voice, "raw", ctx.getPackageName());
            if (id == 0) id = ctx.getResources().getIdentifier("approach_asr", "raw", ctx.getPackageName());
            if (id == 0) {
                android.util.Log.e("NoorAdhan", "approach clip missing: " + voice);
                return;
            }
            PowerManager pm = (PowerManager) ctx.getSystemService(Context.POWER_SERVICE);
            if (pm != null) {
                approachLock = pm.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "noor:approach");
                approachLock.acquire(60 * 1000L);
            }
            AssetFileDescriptor afd = ctx.getResources().openRawResourceFd(id);
            AudioAttributes attrs = new AudioAttributes.Builder()
                    .setUsage(AudioAttributes.USAGE_ALARM)
                    .setContentType(AudioAttributes.CONTENT_TYPE_SPEECH)
                    .build();
            final MediaPlayer p = new MediaPlayer();
            approachPlayer = p;
            p.setAudioAttributes(attrs);
            p.setDataSource(afd.getFileDescriptor(), afd.getStartOffset(), afd.getLength());
            afd.close();
            p.setOnCompletionListener(mp -> stopApproach());
            p.setOnErrorListener((mp, what, extra) -> { stopApproach(); return true; });
            p.prepare();
            p.start();
            android.util.Log.i("NoorAdhan", "approach playing voice=" + voice + " res=" + id
                    + " duration=" + p.getDuration());
        } catch (Exception e) {
            android.util.Log.e("NoorAdhan", "approach play failed voice=" + voice + " " + e);
            stopApproach();
        }
    }

    /** إشعار «اقتربت صلاة …» — نفس شكل إشعار التذكير: قناة صامتة، بلا أزرار. */
    private static void postApproachNotification(Context ctx, String label, int lead) {
        try {
            NotificationManager nm =
                    (NotificationManager) ctx.getSystemService(Context.NOTIFICATION_SERVICE);
            if (nm == null) return;
            String channel = "approach";
            if (Build.VERSION.SDK_INT >= 26) {
                NotificationChannel ch = new NotificationChannel(channel, "اقتربت صلاة",
                        NotificationManager.IMPORTANCE_DEFAULT);
                ch.setSound(null, null);
                ch.enableVibration(false);
                ch.enableLights(false);
                ch.setShowBadge(false);
                nm.createNotificationChannel(ch);
            }
            Notification.Builder b = Build.VERSION.SDK_INT >= 26
                    ? new Notification.Builder(ctx, channel)
                    : new Notification.Builder(ctx);
            b.setContentTitle("اقتربت صلاة " + (label == null ? "" : label))
                    .setContentText("باقي " + arabicNumber(lead) + " دقايق")
                    .setSmallIcon(android.R.drawable.ic_lock_idle_alarm)
                    .setAutoCancel(true)
                    .setCategory(Notification.CATEGORY_REMINDER);
            Intent launch = ctx.getPackageManager().getLaunchIntentForPackage(ctx.getPackageName());
            if (launch != null) {
                launch.setFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_CLEAR_TOP);
                b.setContentIntent(PendingIntent.getActivity(ctx, 0, launch,
                        PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE));
            }
            nm.notify(5, b.build());
            android.util.Log.i("NoorAdhan", "approach notification posted label=" + label
                    + " lead=" + lead);
        } catch (Throwable t) {
            android.util.Log.w("NoorAdhan", "approach notification failed: " + t);
        }
    }

    private static void cancelApproachNotification(Context ctx) {
        try {
            NotificationManager nm =
                    (NotificationManager) ctx.getSystemService(Context.NOTIFICATION_SERVICE);
            if (nm != null) nm.cancel(5);
        } catch (Throwable ignored) {
        }
    }

    /** ٥ → «٥» بالأرقام العربية. */
    private static String arabicNumber(int n) {
        String s = Integer.toString(n);
        StringBuilder sb = new StringBuilder();
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            sb.append(c >= '0' && c <= '9' ? (char) ('\u0660' + (c - '0')) : c);
        }
        return sb.toString();
    }

    private static void stopApproach() {        if (approachPlayer != null) {
            try { approachPlayer.stop(); } catch (Exception ignored) {}
            try { approachPlayer.release(); } catch (Exception ignored) {}
            approachPlayer = null;
        }
        if (approachLock != null) {
            try { if (approachLock.isHeld()) approachLock.release(); } catch (Exception ignored) {}
            approachLock = null;
        }
    }

    /** إشعار بديل لو النظام منع تشغيل الخدمة من الخلفية (الأذان والتذكير بس). */
    private static void postFallback(Context ctx, Intent intent) {
        try {
            NotificationManager nm =
                    (NotificationManager) ctx.getSystemService(Context.NOTIFICATION_SERVICE);
            if (nm == null) return;
            String kind = intent != null ? intent.getStringExtra("kind") : null;
            boolean salawat = "salawat".equals(kind);
            boolean silent = intent != null && intent.getBooleanExtra("silent", false);
            String voice = intent != null ? intent.getStringExtra("voice") : null;
            if (voice == null || voice.isEmpty()) voice = "adhan_makkah";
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
            if (res == 0) res = ctx.getResources().getIdentifier("adhan_makkah", "raw", ctx.getPackageName());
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
