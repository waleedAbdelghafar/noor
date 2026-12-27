package com.waleed.noor;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;

/** After a reboot the alarms are gone, so put them back. */
public class BootReceiver extends BroadcastReceiver {
    @Override
    public void onReceive(Context ctx, Intent intent) {
        if (intent != null && Intent.ACTION_BOOT_COMPLETED.equals(intent.getAction())) {
            AdhanScheduler.rescheduleFromPrefs(ctx);
        SalawatScheduler.scheduleExactlyOne(ctx);
        }
    }
}
