package com.waleed.noor;

import android.app.Activity;
import android.content.Context;
import android.content.Intent;
import android.net.Uri;
import android.os.Build;
import android.os.PowerManager;
import android.provider.Settings;

/**
 * الأذونات اللي من غيرها الأذان والتذكير مش بيوصلوا:
 * - إشعارات (أندرويد ١٣+): من غيرها الإشعار مش بيظهر خالص.
 * - منبهات دقيقة (أندرويد ١٢+): من غيرها النظام بيأجل المنبه.
 * - استثناء البطارية: عشان النظام ما ينوّمش التطبيق ويأجل التذكير.
 */
public final class Permissions {
    public static final int REQ_NOTIF = 4317;

    private Permissions() {}

    /** هل الإشعارات مسموحة؟ */
    public static boolean notifGranted(Context ctx) {
        try {
            if (Build.VERSION.SDK_INT < 33) {
                android.app.NotificationManager nm = (android.app.NotificationManager)
                        ctx.getSystemService(Context.NOTIFICATION_SERVICE);
                return nm == null || nm.areNotificationsEnabled();
            }
            return ctx.checkSelfPermission("android.permission.POST_NOTIFICATIONS")
                    == android.content.pm.PackageManager.PERMISSION_GRANTED;
        } catch (Throwable t) {
            return true;
        }
    }

    /** بيطلب إذن الإشعارات لو ناقص. يرجّع اللي كان قبل الطلب. */
    public static boolean ensureNotifications(Activity act) {
        boolean ok = notifGranted(act);
        if (ok) return true;
        try {
            if (Build.VERSION.SDK_INT >= 33) {
                act.requestPermissions(new String[] {"android.permission.POST_NOTIFICATIONS"}, REQ_NOTIF);
            } else {
                Intent i = new Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS);
                i.putExtra(Settings.EXTRA_APP_PACKAGE, act.getPackageName());
                act.startActivity(i);
            }
        } catch (Throwable ignored) {
        }
        return false;
    }

    /** هل النظام بيسمح بمنبهات دقيقة؟ */
    public static boolean exactGranted(Context ctx) {
        try {
            if (Build.VERSION.SDK_INT < 31) return true;
            android.app.AlarmManager am =
                    (android.app.AlarmManager) ctx.getSystemService(Context.ALARM_SERVICE);
            return am != null && am.canScheduleExactAlarms();
        } catch (Throwable t) {
            return true;
        }
    }

    /** بيفتح صفحة السماح بالمنبهات الدقيقة لو ناقصة. */
    public static boolean ensureExactAlarms(Activity act) {
        boolean ok = exactGranted(act);
        if (ok) return true;
        try {
            if (Build.VERSION.SDK_INT >= 31) {
                Intent i = new Intent(Settings.ACTION_REQUEST_SCHEDULE_EXACT_ALARM);
                i.setData(Uri.parse("package:" + act.getPackageName()));
                act.startActivity(i);
            }
        } catch (Throwable ignored) {
        }
        return false;
    }

    /** هل التطبيق مستثنى من تحسين البطارية؟ */
    public static boolean batteryExempt(Context ctx) {
        try {
            PowerManager pm = (PowerManager) ctx.getSystemService(Context.POWER_SERVICE);
            return pm != null && pm.isIgnoringBatteryOptimizations(ctx.getPackageName());
        } catch (Throwable t) {
            return true;
        }
    }

    /** بيطلب استثناء البطارية (النظام بيسأل المستخدم). */
    public static boolean askBattery(Activity act) {
        if (batteryExempt(act)) return true;
        try {
            Intent i = new Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS);
            i.setData(Uri.parse("package:" + act.getPackageName()));
            act.startActivity(i);
        } catch (Throwable ignored) {
        }
        return false;
    }
}
