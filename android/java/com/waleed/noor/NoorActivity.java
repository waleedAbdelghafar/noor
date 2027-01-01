package com.waleed.noor;

import android.os.Build;
import android.os.Bundle;
import android.util.Log;
import android.view.KeyEvent;

/**
 * النشاط الرئيسي: نفس NativeActivity بس مع معالجة زرار الرجوع.
 *
 * على أندرويد ١٣+ النظام بيستخدم OnBackInvokedDispatcher، و NativeActivity
 * بيسجّل كولباك بيقفل النشاط على طول — عشان كده بنسجّل كولباك بدرجة أعلى
 * (OVERLAY) عشان الرجوع يوصل لراست الأول. وعلى الإصدارات الأقدم بنمسك
 * زرار الرجوع في dispatchKeyEvent.
 */
public class NoorActivity extends android.app.NativeActivity {
    private static final String TAG = "NoorBack";

    /** بتنفّذها راست في `src/lib.rs`. */
    public static native void nativeBack();

    /** كولباك الرجوع على أندرويد ١٣+ (بنحفظه Object عشان مايتحمّلش على الأقدم). */
    private Object backCallback;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        if (Build.VERSION.SDK_INT >= 33) {
            try {
                android.window.OnBackInvokedCallback cb =
                        new android.window.OnBackInvokedCallback() {
                            @Override
                            public void onBackInvoked() {
                                handleBack();
                            }
                        };
                backCallback = cb;
                getOnBackInvokedDispatcher()
                        .registerOnBackInvokedCallback(
                                android.window.OnBackInvokedDispatcher.PRIORITY_OVERLAY, cb);
            } catch (Throwable t) {
                Log.w(TAG, "could not register the back callback", t);
            }
        }
    }

    @Override
    protected void onDestroy() {
        if (Build.VERSION.SDK_INT >= 33 && backCallback != null) {
            try {
                getOnBackInvokedDispatcher()
                        .unregisterOnBackInvokedCallback(
                                (android.window.OnBackInvokedCallback) backCallback);
            } catch (Throwable ignored) {
            }
        }
        super.onDestroy();
    }

    @Override
    public boolean dispatchKeyEvent(KeyEvent event) {
        if (event.getKeyCode() == KeyEvent.KEYCODE_BACK) {
            if (event.getAction() == KeyEvent.ACTION_UP) {
                handleBack();
            }
            return true;
        }
        return super.dispatchKeyEvent(event);
    }

    @Override
    public void onBackPressed() {
        handleBack();
    }

    /** خطوة لورا في التطبيق؛ ولو راست مش جاهزة بنقفل زي الافتراضي. */
    private void handleBack() {
        try {
            Log.i(TAG, "back");
            nativeBack();
        } catch (Throwable t) {
            Log.w(TAG, "native back failed", t);
            finish();
        }
    }
}
