package com.waleed.noor;

/**
 * النشاط الرئيسي: نفس NativeActivity بس مع معالجة زرار الرجوع.
 *
 * الافتراضي إن زرار الرجوع بيقفل التطبيق. هنا بنبلّغ راست عشان يرجع خطوة لورا
 * (يقفل الشاشة المفتوحة، أو يرجع للرئيسية)، ولو النداء فشل لأي سبب بنسيب
 * السلوك الافتراضي.
 */
public class NoorActivity extends android.app.NativeActivity {
    /** بتنفّذها راست في `src/lib.rs`. */
    public static native void nativeBack();

    @Override
    public void onBackPressed() {
        try {
            nativeBack();
        } catch (Throwable t) {
            super.onBackPressed();
        }
    }
}
