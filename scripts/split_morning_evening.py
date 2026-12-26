#!/usr/bin/env python3
"""Split the Hisnul Muslim chapter «أذكار الصباح والمساء» into two chapters.

Source: rn0x/hisn_almuslim_json (Hisnul Muslim, Shaykh Sa'id b. Ali b. Wahf
al-Qahtani). The book keeps morning and evening adhkar as one chapter, where
the wording of a few adhkar differs («أصبحنا» / «أمسينا»). This script builds
two chapters and rewrites ONLY those adhkar; every other dhikr is copied
byte-for-byte from the source, and the four adhkar the source marks as
morning-only or evening-only go to that chapter alone.

Run: python3 scripts/split_morning_evening.py
"""
import json

PATH = "data/adhkar.json"
SRC_TITLE = "أذكار الصباح والمساء"

# index in the source chapter -> evening wording (morning keeps the source text)
EVENING = {
    3: "أمسينا وأمسى الملك لله ، والحمد لله، لا إله إلا الله وحده لا شريك له، له الملك وله الحمد وهو على كل شيء قدير، ربِّ أسألك خير ما في هذه الليلة وخير ما بعدها  وأعوذ بك من شر ما في هذه الليلة وشر ما بعدها ربِّ أعوذ بك من الكسل وسوء الكبر، ربَّ أعوذ بك من عذابٍ في النار وعذاب في القبر",
    4: "اللهم بك أمسينا وبك أصبحنا  وبك نحيا وبك نموت وإليك المصير",
    6: "اللهم إني أمسيت  أشهدك وأشهد حملة عرشك ، وملائكتك وجميع خلقك ، أنك أنت الله لا إله إلا أنت وحدك لا شريك لك ، وأن محمداً عبدك ورسولك ( أربع مرات )",
    7: "اللهم ما أمسى بي من نعمة أو بأحد من خلقك فمنك وحدك لا شريك لك ، فلك الحمد ولك الشكر",
    15: "أمسينا وأمسى الملك لله رب العالمين  ، اللهم إني أسألك خير هذه الليلة  : فتحها، ونصرها ،ونورها ،وبركتها، وهداها، وأعوذ بك من شر ما فيها وشر ما بعدها",
    16: "أمسينا على فطرة الإسلام وعلى كلمة الإخلاص، وعلى دين نبيَّنا محمد صلى الله عليه وسلم وعلى ملَّة أبينا إبراهيم حنيفاً مسلماً وما كان من المشركين",
}
# index -> morning wording, where the source sentence carries both wordings
MORNING = {
    4: "اللهم بك أصبحنا وبك أمسينا  وبك نحيا وبك نموت وإليك النشور",
}
MORNING_ONLY = {19, 20, 21}
EVENING_ONLY = {23}


def main():
    data = json.load(open(PATH, encoding="utf-8"))
    chapters = data if isinstance(data, list) else data["chapters"]
    idx = next(i for i, c in enumerate(chapters) if c["title"] == SRC_TITLE)
    src = chapters[idx]["items"]

    morning, evening = [], []
    for i, it in enumerate(src):
        text, count = it["text"], it.get("count", 1)
        if i in MORNING_ONLY:
            morning.append({"text": MORNING.get(i, text), "count": count})
        elif i in EVENING_ONLY:
            evening.append({"text": EVENING.get(i, text), "count": count})
        else:
            morning.append({"text": MORNING.get(i, text), "count": count})
            evening.append({"text": EVENING.get(i, text), "count": count})

    chapters[idx:idx + 1] = [
        {"title": "أذكار الصباح", "featured": True, "items": morning},
        {"title": "أذكار المساء", "featured": True, "items": evening},
    ]
    json.dump(data, open(PATH, "w", encoding="utf-8"), ensure_ascii=False, indent=1)
    print("morning items:", len(morning), "evening items:", len(evening), "chapters:", len(chapters))


if __name__ == "__main__":
    main()
