//! Bundled Quran text and adhkar, parsed at startup.

use serde::Deserialize;

#[derive(Deserialize, Clone)]
pub struct SurahMeta {
    pub n: u32,
    pub name: String,
    pub tname: String,
    pub ayahs: u32,
    pub makki: bool,
}

pub struct Quran {
    pub surahs: Vec<SurahMeta>,
    pub ayahs: Vec<Vec<String>>,
}

impl Quran {
    pub fn load() -> Self {
        let text = include_str!("../data/quran.txt");
        let mut ayahs: Vec<Vec<String>> = vec![Vec::new(); 114];
        for line in text.lines() {
            let mut parts = line.splitn(3, '|');
            let s: usize = match parts.next().and_then(|v| v.parse().ok()) {
                Some(v) => v,
                None => continue,
            };
            let _a = parts.next();
            let body = parts.next().unwrap_or("");
            if s >= 1 && s <= 114 {
                ayahs[s - 1].push(body.to_string());
            }
        }
        let surahs: Vec<SurahMeta> =
            serde_json::from_str(include_str!("../data/surahs.json")).unwrap_or_default();
        Quran { surahs, ayahs }
    }

    pub fn ayah_count(&self, surah: u32) -> usize {
        self.ayahs
            .get(surah.saturating_sub(1) as usize)
            .map(|v| v.len())
            .unwrap_or(0)
    }
}

#[derive(Deserialize, Clone)]
pub struct AdhkarItem {
    pub text: String,
    pub count: u32,
}

#[derive(Deserialize, Clone)]
pub struct AdhkarChapter {
    pub title: String,
    #[serde(default)]
    pub featured: bool,
    pub items: Vec<AdhkarItem>,
}

pub struct Adhkar {
    pub chapters: Vec<AdhkarChapter>,
}

impl Adhkar {
    pub fn load() -> Self {
        let chapters: Vec<AdhkarChapter> =
            serde_json::from_str(include_str!("../data/adhkar.json")).unwrap_or_default();
        Adhkar { chapters }
    }
}

#[derive(Deserialize, Clone)]
pub struct NameOfAllah {
    pub n: u32,
    pub name: String,
    pub meaning: String,
}

/// أسماء الله الحسنى — بتتفك مرة واحدة وتفضل في الذاكرة. قبل كده كانت
/// بتتفك من JSON مع كل تحديث لشاشة السبحة.
pub fn names_of_allah() -> &'static [NameOfAllah] {
    static CACHE: std::sync::OnceLock<Vec<NameOfAllah>> = std::sync::OnceLock::new();
    CACHE.get_or_init(|| {
        serde_json::from_str(include_str!("../data/names.json")).unwrap_or_default()
    })
}

#[derive(Deserialize, Clone)]
pub struct Hadith {
    pub n: u32,
    pub text: String,
}

/// الأربعون النووية — نفس الفكرة: فك واحد بس.
pub fn nawawi() -> &'static [Hadith] {
    static CACHE: std::sync::OnceLock<Vec<Hadith>> = std::sync::OnceLock::new();
    CACHE.get_or_init(|| {
        serde_json::from_str(include_str!("../data/nawawi.json")).unwrap_or_default()
    })
}
