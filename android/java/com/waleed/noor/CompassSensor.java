package com.waleed.noor;

import android.app.Activity;
import android.content.Context;
import android.hardware.Sensor;
import android.hardware.SensorEvent;
import android.hardware.SensorEventListener;
import android.hardware.SensorManager;

/**
 * Direction of the phone, for the Qibla screen. Runs only while that screen is open.
 * Uses the rotation vector when the phone has it, otherwise accelerometer + magnetometer.
 */
public final class CompassSensor {
    private static SensorManager mgr;
    private static SensorEventListener listener;
    private static volatile float azimuth = -1f;
    private static volatile int accuracy = SensorManager.SENSOR_STATUS_UNRELIABLE;
    private static boolean running = false;
    /** آخر نبضة من الشاشة — لو وقفت، الحساس بيقفل لوحده. */
    private static volatile long lastBeat = 0L;
    private static final long LEASE_MS = 3000L;
    private static android.os.Handler watch;
    private static Runnable watchTask;
    private static android.app.Application.ActivityLifecycleCallbacks lifecycle;

    private static final float[] rot = new float[9];
    private static final float[] orient = new float[3];
    private static float[] grav;
    private static float[] mag;

    private CompassSensor() {}

    public static boolean hasCompass(Context ctx) {
        SensorManager m = (SensorManager) ctx.getSystemService(Context.SENSOR_SERVICE);
        if (m == null) return false;
        if (m.getDefaultSensor(Sensor.TYPE_ROTATION_VECTOR) != null) return true;
        return m.getDefaultSensor(Sensor.TYPE_ACCELEROMETER) != null
                && m.getDefaultSensor(Sensor.TYPE_MAGNETIC_FIELD) != null;
    }

    public static synchronized void start(Activity act) {
        if (running) return;
        mgr = (SensorManager) act.getSystemService(Context.SENSOR_SERVICE);
        if (mgr == null) return;
        azimuth = -1f;
        accuracy = SensorManager.SENSOR_STATUS_UNRELIABLE;

        listener = new SensorEventListener() {
            @Override
            public void onSensorChanged(SensorEvent e) {
                if (e.sensor.getType() == Sensor.TYPE_ROTATION_VECTOR) {
                    SensorManager.getRotationMatrixFromVector(rot, e.values);
                    SensorManager.getOrientation(rot, orient);
                    azimuth = (float) ((Math.toDegrees(orient[0]) + 360.0) % 360.0);
                } else if (e.sensor.getType() == Sensor.TYPE_ACCELEROMETER) {
                    grav = e.values.clone();
                    computeFromRaw();
                } else if (e.sensor.getType() == Sensor.TYPE_MAGNETIC_FIELD) {
                    mag = e.values.clone();
                    computeFromRaw();
                }
            }

            @Override
            public void onAccuracyChanged(Sensor s, int a) {
                accuracy = a;
            }
        };

        Sensor rv = mgr.getDefaultSensor(Sensor.TYPE_ROTATION_VECTOR);
        if (rv != null) {
            mgr.registerListener(listener, rv, SensorManager.SENSOR_DELAY_UI);
        } else {
            Sensor a = mgr.getDefaultSensor(Sensor.TYPE_ACCELEROMETER);
            Sensor m = mgr.getDefaultSensor(Sensor.TYPE_MAGNETIC_FIELD);
            if (a != null) mgr.registerListener(listener, a, SensorManager.SENSOR_DELAY_UI);
            if (m != null) mgr.registerListener(listener, m, SensorManager.SENSOR_DELAY_UI);
        }
        running = true;
        beat();
        startWatch();
        watchLifecycle(act);
    }

    /** الشاشة لسه مفتوحة: جدّد الإجازة بتاعة الحساس. */
    public static void beat() {
        lastBeat = android.os.SystemClock.elapsedRealtime();
    }

    private static void startWatch() {
        stopWatch();
        final android.os.Handler h = new android.os.Handler(android.os.Looper.getMainLooper());
        Runnable r = new Runnable() {
            @Override
            public void run() {
                if (!running) return;
                if (android.os.SystemClock.elapsedRealtime() - lastBeat > LEASE_MS) {
                    // مفيش نبض: الشاشة اتقفلت أو التطبيق راح للخلفية
                    stop();
                    return;
                }
                h.postDelayed(this, 1000);
            }
        };
        watch = h;
        watchTask = r;
        h.postDelayed(r, 1000);
    }

    /** لو التطبيق راح للخلفية أو الشاشة اتقفلت: نفصل الحساس فورًا. */
    private static void watchLifecycle(final Activity act) {
        try {
            android.app.Application app = act.getApplication();
            if (app == null) return;
            if (lifecycle != null) {
                app.unregisterActivityLifecycleCallbacks(lifecycle);
                lifecycle = null;
            }
            lifecycle = new android.app.Application.ActivityLifecycleCallbacks() {
                @Override public void onActivityCreated(Activity a, android.os.Bundle b) {}
                @Override public void onActivityStarted(Activity a) {}
                @Override public void onActivityResumed(Activity a) {}
                @Override public void onActivityPaused(Activity a) { if (a == act) stop(); }
                @Override public void onActivityStopped(Activity a) { if (a == act) stop(); }
                @Override public void onActivitySaveInstanceState(Activity a, android.os.Bundle b) {}
                @Override public void onActivityDestroyed(Activity a) { if (a == act) stop(); }
            };
            app.registerActivityLifecycleCallbacks(lifecycle);
        } catch (Throwable ignored) {}
    }

    private static void stopWatch() {
        if (watch != null && watchTask != null) {
            try { watch.removeCallbacks(watchTask); } catch (Throwable ignored) {}
        }
        watch = null;
        watchTask = null;
    }

    private static void computeFromRaw() {
        if (grav == null || mag == null) return;
        if (!SensorManager.getRotationMatrix(rot, null, grav, mag)) return;
        SensorManager.getOrientation(rot, orient);
        azimuth = (float) ((Math.toDegrees(orient[0]) + 360.0) % 360.0);
    }

    public static synchronized void stop() {
        stopWatch();
        if (mgr != null && listener != null) {
            try { mgr.unregisterListener(listener); } catch (Throwable ignored) {}
        }
        listener = null;
        mgr = null;
        running = false;
        azimuth = -1f;
    }

    public static float azimuth() { return azimuth; }
    public static int accuracy() { return accuracy; }
}
