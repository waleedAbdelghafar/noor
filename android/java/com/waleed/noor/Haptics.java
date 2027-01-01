package com.waleed.noor;

import android.content.Context;
import android.os.Build;
import android.os.VibrationEffect;
import android.os.Vibrator;
import android.os.VibratorManager;

/** Short haptic feedback for the tasbih counter and the adhkar cards. */
public final class Haptics {
    private Haptics() {}

    public static void vibrate(Context ctx, long ms) {
        // اللوج قبل أي فحص: المحاكي ساعات ماعندهوش هزاز، وبرضه عايزين نعرف
        // إن التطبيق ندّه بالفعل
        android.util.Log.i("NoorHaptics", "vibrate " + ms);
        try {
            Vibrator v;
            if (Build.VERSION.SDK_INT >= 31) {
                VibratorManager vm =
                        (VibratorManager) ctx.getSystemService(Context.VIBRATOR_MANAGER_SERVICE);
                v = vm == null ? null : vm.getDefaultVibrator();
            } else {
                v = (Vibrator) ctx.getSystemService(Context.VIBRATOR_SERVICE);
            }
            if (v == null || !v.hasVibrator()) return;
            if (Build.VERSION.SDK_INT >= 26) {
                v.vibrate(VibrationEffect.createOneShot(ms, VibrationEffect.DEFAULT_AMPLITUDE));
            } else {
                v.vibrate(ms);
            }
        } catch (Throwable ignored) {
        }
    }
}
