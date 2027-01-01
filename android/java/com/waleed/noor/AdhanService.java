package com.waleed.noor;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.content.res.AssetFileDescriptor;
import android.media.AudioAttributes;
import android.media.MediaPlayer;
import android.os.Build;
import android.os.IBinder;
import android.os.PowerManager;

/**
 * Plays the adhan (or the salawat reminder) on the alarm stream, from a
 * foreground service so it survives the app being closed.
 */
public class AdhanService extends Service {
    public static final String CHANNEL_ID = "adhan";
    public static final String CHANNEL_SALAWAT = "salawat2";
    public static final String CHANNEL_SALAWAT_SILENT = "salawat_silent2";
    public static final String ACTION_STOP = "com.waleed.noor.STOP";
    /** True while an adhan is being played, so the salawat reminder stays quiet. */
    public static volatile boolean ADHAN_PLAYING = false;

    private MediaPlayer player;
    private PowerManager.WakeLock lock;

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        if (intent != null && ACTION_STOP.equals(intent.getAction())) {
            stopForeground(true);
            stopSelf();
            return START_NOT_STICKY;
        }
        String voice = intent != null ? intent.getStringExtra("voice") : null;
        String label = intent != null ? intent.getStringExtra("label") : null;
        String kind = intent != null ? intent.getStringExtra("kind") : null;
        boolean silent = intent != null && intent.getBooleanExtra("silent", false);
        if (kind == null || kind.isEmpty()) kind = "adhan";
        if (voice == null || voice.isEmpty()) voice = "adhan_makkah";
        boolean salawat = "salawat".equals(kind);
        android.util.Log.i("NoorAdhan", "service start kind=" + kind + " voice=" + voice
                + " silent=" + silent + " salawat=" + salawat);

        // never talk over an adhan
        if (salawat && ADHAN_PLAYING) {
            stopSelf();
            return START_NOT_STICKY;
        }

        if (salawat && silent) {
            // a quiet reminder: notification only, no sound, no foreground service left behind
            startForeground(1, buildNotification(label, kind, true));
            notifySilently(label);
            stopForeground(true);
            stopSelf();
            return START_NOT_STICKY;
        }

        startForeground(1, buildNotification(label, kind, false));
        if (!salawat) ADHAN_PLAYING = true;
        PowerManager pm = (PowerManager) getSystemService(Context.POWER_SERVICE);
        if (pm != null) {
            lock = pm.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "noor:adhan");
            lock.acquire(15 * 60 * 1000L);
        }
        play(voice);
        return START_NOT_STICKY;
    }

    private void notifySilently(String label) {
        NotificationManager nm = (NotificationManager) getSystemService(Context.NOTIFICATION_SERVICE);
        if (nm == null) return;
        ensureChannel(nm, CHANNEL_SALAWAT_SILENT, "الصلاة على النبي ﷺ (بدون صوت)");
        Notification.Builder b = Build.VERSION.SDK_INT >= 26
                ? new Notification.Builder(this, CHANNEL_SALAWAT_SILENT)
                : new Notification.Builder(this);
        b.setContentTitle("اللهم صل وسلم وبارك على نبينا محمد ﷺ")
                .setContentText("تذكير بالصلاة على النبي")
                .setSmallIcon(android.R.drawable.ic_lock_idle_alarm)
                .setAutoCancel(true);
        PendingIntent open = openApp();
        if (open != null) b.setContentIntent(open);
        nm.notify(2, b.build());
    }

    private void ensureChannel(NotificationManager nm, String id, String name) {
        if (Build.VERSION.SDK_INT < 26) return;
        boolean salawat = id.startsWith("salawat");
        // الأذان لازم يصحّي، أما التذكير فلا: أهمية DEFAULT = مفيش هيدز-أب
        // ومفيش إضاءة شاشة، والصوت بيجي من المشغّل نفسه.
        int importance = salawat
                ? NotificationManager.IMPORTANCE_DEFAULT
                : NotificationManager.IMPORTANCE_HIGH;
        NotificationChannel ch = new NotificationChannel(id, name, importance);
        ch.setSound(null, null);
        ch.enableVibration(false);
        ch.setShowBadge(false);
        if (salawat) {
            ch.enableLights(false);
            ch.setBypassDnd(false);
        }
        nm.createNotificationChannel(ch);
    }

    private PendingIntent openApp() {
        Intent launch = getPackageManager().getLaunchIntentForPackage(getPackageName());
        if (launch == null) return null;
        launch.setFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_CLEAR_TOP);
        return PendingIntent.getActivity(this, 0, launch,
                PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE);
    }

    private Notification buildNotification(String label, String kind, boolean silent) {
        NotificationManager nm = (NotificationManager) getSystemService(Context.NOTIFICATION_SERVICE);
        boolean salawat = "salawat".equals(kind);
        String channel = salawat ? CHANNEL_SALAWAT : CHANNEL_ID;
        if (nm != null) {
            if (salawat) SalawatScheduler.dropOldChannels(this);
            ensureChannel(nm, channel, salawat ? "الصلاة على النبي ﷺ" : "الأذان");
        }
        Notification.Builder b = Build.VERSION.SDK_INT >= 26
                ? new Notification.Builder(this, channel)
                : new Notification.Builder(this);
        b.setContentTitle(salawat
                        ? "اللهم صل وسلم وبارك على نبينا محمد ﷺ"
                        : (label != null && !label.isEmpty() ? "الأذان — " + label : "الأذان"))
                .setContentText("نور")
                .setSmallIcon(android.R.drawable.ic_lock_idle_alarm)
                .setOngoing(!silent)
                .setCategory(salawat ? Notification.CATEGORY_REMINDER : Notification.CATEGORY_ALARM);
        PendingIntent open = openApp();
        if (open != null) b.setContentIntent(open);
        Intent stop = new Intent(this, AdhanService.class).setAction(ACTION_STOP);
        PendingIntent stopPi = PendingIntent.getService(this, 99, stop,
                PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE);
        b.addAction(new Notification.Action.Builder(null, "إيقاف", stopPi).build());
        // سحب الإشعار كمان بيوقف الصوت
        b.setDeleteIntent(stopPi);
        return b.build();
    }

    private void play(String voice) {
        // صوت واحد بس في المرة: لو فيه صوت شغال من تجربة قبل كده بنقفله الأول،
        // وإلا كان بيفضل شغال للأبد من غير أي طريقة لإيقافه.
        stopPlayer();
        try {
            int id = getResources().getIdentifier(voice, "raw", getPackageName());
            if (id == 0) id = getResources().getIdentifier("adhan_makkah", "raw", getPackageName());
            AssetFileDescriptor afd = getResources().openRawResourceFd(id);
            AudioAttributes attrs = new AudioAttributes.Builder()
                    .setUsage(AudioAttributes.USAGE_ALARM)
                    .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION)
                    .build();
            player = new MediaPlayer();
            player.setAudioAttributes(attrs);
            player.setDataSource(afd.getFileDescriptor(), afd.getStartOffset(), afd.getLength());
            afd.close();
            player.setOnCompletionListener(mp -> stopSelf());
            player.setOnErrorListener((mp, what, extra) -> { stopSelf(); return true; });
            player.prepare();
            player.start();
            android.util.Log.i("NoorAdhan", "playing voice=" + voice + " res=" + id
                    + " duration=" + player.getDuration());
        } catch (Exception e) {
            android.util.Log.e("NoorAdhan", "play failed voice=" + voice + " " + e);
            stopSelf();
        }
    }

    /** يوقف المشغّل الحالي ويسيبه فاضي. */
    private void stopPlayer() {
        if (player == null) return;
        try { player.stop(); } catch (Exception ignored) {}
        try { player.release(); } catch (Exception ignored) {}
        player = null;
    }

    @Override
    public void onDestroy() {
        android.util.Log.i("NoorAdhan", "service destroy");
        ADHAN_PLAYING = false;
        stopPlayer();
        stopForeground(true);
        if (lock != null && lock.isHeld()) lock.release();
        super.onDestroy();
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }
}
