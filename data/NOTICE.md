# مصادر البيانات

## نص القرآن الكريم

- المصدر: مشروع تنزيل — https://tanzil.net
- الملف: `quran.txt` (الرسم العثماني) و`surahs.json` (بيانات السور)
- الترخيص: CC-BY 3.0 — النص محفوظ كما هو بدون تعديل، مع ذكر المصدر.
- شروط تنزيل: يُستخدم النص مع الإبقاء على حقوق المصدر، وبدون تعديل في النص.

## الأذكار

- المصدر: كتاب «حصن المسلم من أذكار الكتاب والسنة» — الشيخ سعيد بن علي بن وهف القحطاني.
- النص مأخوذ من نسخة إلكترونية منشورة للكتاب، وتمت إعادة تنسيقها فقط (تقسيم الأبواب، واستخراج عدد التكرار).
- حقوق الكتاب لمؤلفه وناشره.

## الخطوط

- Amiri وAmiri Quran — https://github.com/aliftype/amiri — رخصة SIL Open Font License 1.1.
- Tajawal — https://github.com/google/fonts/tree/main/ofl/tajawal — رخصة SIL Open Font License 1.1.

## المحافظات والمدن

- القائمة (المحافظات والمراكز والأحياء) من قائمة المستخدم نفسه، مرتبة حسب الأقاليم السبعة.
- الإحداثيات: GeoNames (https://www.geonames.org) رخصة CC-BY 4.0، وOpenStreetMap/Nominatim (https://www.openstreetmap.org) رخصة ODbL.
- ٨ مناطق (أحياء القاهرة الأربعة، جنوب وغرب بورسعيد، الطود، نصر النوبة) على مركز الحي/المنطقة تقريباً.

## أصوات الأذان

القايمة النهائية ثمانية مؤذنين بس، وكل صوت له ملف واحد في `android/res/raw`:

1. `adhan_minshawi` — «اذان نادر جدا … بصوت الشيخ محمد صديق المنشاوي» — archive.org item
   `20230209_20230209_1744` (https://archive.org/details/20230209_20230209_1744).
   No licence is declared on the item; community upload in the audio_islamic
   collection. Included on the app owner's decision.
   Cut: the spoken intro removed (starts at 0:12.95); 2:56 remains.
2. `adhan_sobhi` — «Islam Sobhi - Adhan» (إسلام صبحي), 2:53, taken byte-for-byte from
   the APK com.seef.azkarallah 2.3 that the app owner sent (res/raw/adhan.mp3,
   ID3 source: One Ummah, youtube.com/watch?v=hKPcNh7WHoM). It is not openly
   licensed; it is included because the app owner asked for it, for his own phone
   only — not for publishing or distribution.
3. `adhan_sohagy` — «محمد عبد الرؤف السوهاجى — إبتهال و آذان فجر … مسجد النور بالعباسية»
   — archive.org item `12-1-2016_797` (https://archive.org/details/12-1-2016_797),
   uploaded by أحمد نصار. No licence is declared on the item; community upload.
   Included on the app owner's decision.
   Cut: the item is an ibtihal followed by the adhan; the audio keeps the part after
   the longest pause (07:03.8 to the end); 8:34 remains. The cut point is
   approximate and can be moved.
4. `adhan_abdulbasit` — «Abdulbasit Abdusamad 1 - Egypt» (عبد الباسط عبد الصمد), 4:04,
   from the collection https://github.com/Kiwifu/adhan-mp3 (repo description:
   «Free for Islamic apps, prayer-time software, and personal use»; the repo has no
   licence file). Kept byte-for-byte as delivered: mono, 16 kHz, 16 kbps.
5. `adhan_makkah` — «Ali Ibn Ahmad Mala 1 - Al Haram Al Maki» (علي بن أحمد ملا — الحرم
   المكي), 4:06, same collection as above. Ordinary (non-Fajr) recording.
   Kept byte-for-byte: mono, 16 kHz, 16 kbps.
6. `adhan_madinah` — «Adhan Al Haram Al Madani - Al Madinah 1» (الحرم المدني — المدينة
   المنورة), 3:09, same collection. Kept byte-for-byte: mono, 16 kHz, 16 kbps.
7. `adhan_alafasy` — «Mishary Al Afasy - HQ» (مشاري راشد العفاسي), 2:34, same
   collection. Kept byte-for-byte: mono, 22 kHz, 32 kbps.
8. `adhan_naqshabandi` — «سيد النقشبندي», the app owner's own file (sent 1 Jan 2027).
   Converted to mono 64 kbps MP3; 2:16 remains.

Note: items 4-7 are hosted on GitHub without a stated licence; hosting does not
itself grant one. They are included on the app owner's decision, for his own app.

الأصوات القديمة اللي اتشالت من التطبيق (صباح فخري، مسجد الحسن الثاني، عاقب عزيز،
وأذان الحرم المكي القديم وأذان مشاري القديم) ملفاتها مابقتش مرفوعة مع التطبيق.

## أيقونات أزرار الأذكار

Material Icons (Google), رخصة Apache-2.0 — https://github.com/google/material-design-icons

الأيقونات المستخدمة: menu_book، wb_sunny، nights_stay، wb_twilight، self_improvement، mosque.
مساراتها محوّلة إلى أشكال داخل `ui/icons.slint`، بلون واحد من ألوان نور. لا يوجد أي رسم مأخوذ من التطبيق الأصلي.
## الأربعون النووية

- المصدر: fawazahmed0/hadith-api، طبعة `ara-nawawi` — https://github.com/fawazahmed0/hadith-api
- الترخيص: The Unlicense (ملك عام).
- النص محفوظ كما هو من المصدر (٤٢ حديثًا)، بدون تعديل.

## أسماء الله الحسنى

- المصدر: rn0x/Names_Of_Allah_Json — https://github.com/rn0x/Names_Of_Allah_Json
- الترخيص: MIT.
- الأسماء ومعانيها كما هي من الملف الأصلي.
