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

/** Plays the adhan on the alarm stream, from a foreground service so it survives the app being closed. */
public class AdhanService extends Service {
    public static final String CHANNEL_ID = "adhan";
    public static final String CHANNEL_SALAWAT = "salawat";
    private MediaPlayer player;
    private PowerManager.WakeLock lock;

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        String voice = intent != null ? intent.getStringExtra("voice") : null;
        String label = intent != null ? intent.getStringExtra("label") : null;
        String kind = intent != null ? intent.getStringExtra("kind") : null;
        if (kind == null || kind.isEmpty()) kind = "adhan";
        if (voice == null || voice.isEmpty()) voice = "adhan_1";
        startForeground(1, buildNotification(label, kind));
        PowerManager pm = (PowerManager) getSystemService(Context.POWER_SERVICE);
        if (pm != null) {
            lock = pm.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "noor:adhan");
            lock.acquire(15 * 60 * 1000L);
        }
        play(voice);
        return START_NOT_STICKY;
    }

    private Notification buildNotification(String label, String kind) {
        NotificationManager nm = (NotificationManager) getSystemService(Context.NOTIFICATION_SERVICE);
        boolean salawat = "salawat".equals(kind);
        String channel = salawat ? CHANNEL_SALAWAT : CHANNEL_ID;
        if (Build.VERSION.SDK_INT >= 26 && nm != null) {
            NotificationChannel ch = new NotificationChannel(channel,
                    salawat ? "الصلاة على النبي ﷺ" : "الأذان", NotificationManager.IMPORTANCE_HIGH);
            ch.setSound(null, null);
            ch.enableVibration(false);
            ch.setShowBadge(false);
            nm.createNotificationChannel(ch);
        }
        PendingIntent open = null;
        Intent launch = getPackageManager().getLaunchIntentForPackage(getPackageName());
        if (launch != null) {
            launch.setFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_CLEAR_TOP);
            open = PendingIntent.getActivity(this, 0, launch,
                    PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE);
        }
        Notification.Builder b = Build.VERSION.SDK_INT >= 26
                ? new Notification.Builder(this, channel)
                : new Notification.Builder(this);
        b.setContentTitle(salawat
                        ? "الصلاة على النبي ﷺ"
                        : (label != null && !label.isEmpty() ? "الأذان — " + label : "الأذان"))
                .setContentText("نور")
                .setSmallIcon(android.R.drawable.ic_lock_idle_alarm)
                .setOngoing(true)
                .setCategory(Notification.CATEGORY_ALARM);
        if (open != null) b.setContentIntent(open);
        return b.build();
    }

    private void play(String voice) {
        try {
            int id = getResources().getIdentifier(voice, "raw", getPackageName());
            if (id == 0) id = getResources().getIdentifier("adhan_1", "raw", getPackageName());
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
        } catch (Exception e) {
            stopSelf();
        }
    }

    @Override
    public void onDestroy() {
        if (player != null) {
            try { player.stop(); } catch (Exception ignored) {}
            player.release();
            player = null;
        }
        if (lock != null && lock.isHeld()) lock.release();
        super.onDestroy();
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }
}
