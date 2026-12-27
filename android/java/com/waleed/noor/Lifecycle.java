package com.waleed.noor;

import android.app.Activity;
import android.app.Application;
import android.os.Bundle;

/**
 * التطبيق في الواجهة ولا في الخلفية؟ البطارية كانت بتتصرف على شغل بيحصل
 * والتطبيق مش ظاهر أصلاً (مؤقت التحديث والبوصلة)، فلازم نعرف الحالة دي.
 */
public final class Lifecycle {
    private static volatile boolean foreground = false;
    private static Application.ActivityLifecycleCallbacks cb;

    private Lifecycle() {}

    public static boolean foreground() {
        return foreground;
    }

    public static synchronized void register(Activity act) {
        if (cb != null) {
            foreground = true;
            return;
        }
        Application app = act.getApplication();
        if (app == null) {
            foreground = true;
            return;
        }
        foreground = true;
        cb = new Application.ActivityLifecycleCallbacks() {
            @Override public void onActivityCreated(Activity a, Bundle b) {}
            @Override public void onActivityStarted(Activity a) {}
            @Override public void onActivityResumed(Activity a) { foreground = true; }
            @Override public void onActivityPaused(Activity a) { foreground = false; }
            @Override public void onActivityStopped(Activity a) { foreground = false; }
            @Override public void onActivitySaveInstanceState(Activity a, Bundle b) {}
            @Override public void onActivityDestroyed(Activity a) { foreground = false; }
        };
        try {
            app.registerActivityLifecycleCallbacks(cb);
        } catch (Throwable ignored) {
        }
    }
}
