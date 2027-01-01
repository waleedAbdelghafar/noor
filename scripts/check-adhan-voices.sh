#!/bin/sh
# يتشغّل جوه المحاكي وشاشة اختيار المؤذن مفتوحة: بيدوس «تجربة» على كل صوت،
# ويسجّل اللوج بتاع AdhanService لكل واحد. ده نفس المسار اللي الأذان الحقيقي
# بيمشي فيه (AdhanScheduler.preview → AdhanService.play → MediaPlayer).
#
# الإحداثيات من لقطة 1080x2400: أول زرار «تجربة» عند y=1029، وكل صف بعده
# بـ147 بكسل (صف ٥٦ نقطة × 2.625).
set -u
BTN_X=132
FIRST_Y=1029
STEP_Y=147
VOICES="adhan_minshawi adhan_sobhi adhan_sohagy adhan_abdulbasit adhan_makkah adhan_madinah adhan_alafasy adhan_naqshabandi"
mkdir -p shots
FAIL=0
COUNT=0
i=0
for v in $VOICES; do
    COUNT=$((COUNT + 1))
    y=$((FIRST_Y + i * STEP_Y))
    adb logcat -c >/dev/null 2>&1 || true
    adb shell input tap "$BTN_X" "$y"
    sleep 4
    adb logcat -d -s NoorAdhan > "shots/50f-voice-$v.txt" 2>/dev/null || true
    if grep -q "playing voice=$v" "shots/50f-voice-$v.txt"; then
        echo "PLAY OK   $v  $(grep -o 'res=[0-9]* duration=[0-9]*' "shots/50f-voice-$v.txt" | head -1)"
    else
        echo "PLAY FAIL $v"
        cat "shots/50f-voice-$v.txt"
        FAIL=$((FAIL + 1))
    fi
    if [ "$i" -eq 0 ]; then adb exec-out screencap -p > shots/50g-voice-playing.png; fi
    # نفس الزرار بقى «إيقاف» — بنقفله قبل اللي بعده
    adb shell input tap "$BTN_X" "$y"
    sleep 2
    i=$((i + 1))
done
echo "ADHAN VOICE CHECK: $((COUNT - FAIL))/$COUNT voices played through AdhanService"
[ "$FAIL" -eq 0 ]
