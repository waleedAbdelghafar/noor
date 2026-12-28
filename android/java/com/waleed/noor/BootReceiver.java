package com.waleed.noor;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;

/**
 * After a reboot, a clock/timezone change or an app update the alarms can be gone or
 * shifted, so put them back from the stored plan.
 */
public class BootReceiver extends BroadcastReceiver {
    @Override
    public void onReceive(Context ctx, Intent intent) {
        String action = intent != null ? intent.getAction() : null;
        if (action == null) return;
        boolean relevant = Intent.ACTION_BOOT_COMPLETED.equals(action)
                || Intent.ACTION_MY_PACKAGE_REPLACED.equals(action)
                || Intent.ACTION_TIME_CHANGED.equals(action)
                || Intent.ACTION_TIMEZONE_CHANGED.equals(action);
        if (!relevant) return;
        android.util.Log.i("NoorAdhan", "reschedule after " + action);
        AdhanScheduler.rescheduleFromPrefs(ctx);
        SalawatScheduler.scheduleExactlyOne(ctx);
    }
}
