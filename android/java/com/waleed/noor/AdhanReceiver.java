package com.waleed.noor;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.os.Build;

/** Fired by the alarm: start the adhan service, then keep the remaining alarms scheduled. */
public class AdhanReceiver extends BroadcastReceiver {
    @Override
    public void onReceive(Context ctx, Intent intent) {
        Intent svc = new Intent(ctx, AdhanService.class);
        if (intent != null) {
            svc.putExtra("voice", intent.getStringExtra("voice"));
            svc.putExtra("label", intent.getStringExtra("label"));
            svc.putExtra("kind", intent.getStringExtra("kind"));
            svc.putExtra("silent", intent.getBooleanExtra("silent", false));
        }
        try {
            if (Build.VERSION.SDK_INT >= 26) ctx.startForegroundService(svc);
            else ctx.startService(svc);
        } catch (Exception ignored) {
        }
        AdhanScheduler.rescheduleFromPrefs(ctx);
    }
}
