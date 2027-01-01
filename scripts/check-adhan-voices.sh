#!/bin/sh
# يتشغّل جوه المحاكي: بيشغّل كل صوت أذان من نفس مسار الخدمة اللي الأذان الحقيقي
# وزرار «تجربة» بيمشوا فيه (AdhanService)، ويسجّل لكل صوت إن المشغّل فتح الملف
# وقرأ مدته. أي صوت مااشتغلش، السكربت بيرجع بكود غير صفر.
set -u
PKG=com.waleed.noor
VOICES="adhan_minshawi adhan_sobhi adhan_sohagy adhan_abdulbasit adhan_makkah adhan_madinah adhan_alafasy adhan_naqshabandi"
mkdir -p shots
FAIL=0
COUNT=0
for v in $VOICES; do
    COUNT=$((COUNT + 1))
    adb logcat -c >/dev/null 2>&1 || true
    adb shell am start-foreground-service -n "$PKG/.AdhanService" --es voice "$v" --es label "اختبار الصوت" >/dev/null 2>&1 \
        || adb shell am startservice -n "$PKG/.AdhanService" --es voice "$v" --es label "اختبار الصوت" >/dev/null 2>&1 || true
    sleep 4
    adb logcat -d -s NoorAdhan > "shots/50f-voice-$v.txt" 2>/dev/null || true
    if grep -q "playing voice=$v" "shots/50f-voice-$v.txt"; then
        echo "PLAY OK   $v  $(grep -o 'duration=[0-9]*' "shots/50f-voice-$v.txt" | head -1)"
    else
        echo "PLAY FAIL $v"
        cat "shots/50f-voice-$v.txt"
        FAIL=$((FAIL + 1))
    fi
    adb shell am startservice -a "$PKG.STOP" -n "$PKG/.AdhanService" >/dev/null 2>&1 || true
    sleep 2
done
echo "ADHAN VOICE CHECK: $((COUNT - FAIL))/$COUNT voices played through AdhanService"
[ "$FAIL" -eq 0 ]
