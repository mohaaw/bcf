//! UI localization (Sprint P1): English and Arabic string tables with
//! English fallback. The language choice persists in the appearance
//! settings (`Appearance.lang`). Arabic text is natural Modern Standard
//! Arabic; firmware terms (BIOS, NVRAM, UEFI, ME, Hex…) stay in Latin,
//! as repair technicians write them. Rendering uses the vendored
//! Noto Naskh Arabic font (OFL, see assets/fonts/OFL.txt), registered
//! as a fallback face in `install_theme`, so Arabic glyphs never show
//! as tofu boxes. Full right-to-left layout is not forced on every
//! screen (egui positions stay logical); Arabic text itself is shaped
//! by egui's text layout and reads correctly in the migrated chrome.

use crate::ui_kit::{LANG_AR, LANG_EN};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Language {
    En,
    Ar,
}

impl Language {
    pub fn from_code(code: u8) -> Self {
        if code == LANG_AR {
            Language::Ar
        } else {
            Language::En
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Language::En => LANG_EN,
            Language::Ar => LANG_AR,
        }
    }

    pub fn parse(text: &str) -> Option<Language> {
        match text.trim().to_ascii_lowercase().as_str() {
            "en" | "english" | "eng" => Some(Language::En),
            "ar" | "arabic" | "ara" | "عربي" | "العربية" => Some(Language::Ar),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Language::En => "English",
            Language::Ar => "العربية",
        }
    }

    pub fn is_rtl(self) -> bool {
        matches!(self, Language::Ar)
    }
}

fn english(key: &str) -> Option<&'static str> {
    Some(match key {
        // Tabs
        "tab.home" => "Home",
        "tab.open" => "Open",
        "tab.overview" => "Overview",
        "tab.regions" => "Regions",
        "tab.volumes" => "Volumes",
        "tab.strings" => "Strings",
        "tab.hex" => "Hex view",
        "tab.compare" => "Compare",
        "tab.fix" => "Fix",
        "tab.create" => "Create",
        "tab.stock" => "Stock builder",
        "tab.downloads" => "Downloads",
        "tab.tools" => "Tools",
        "tab.devices" => "Devices",
        "tab.learn" => "Learn",
        "tab.about" => "About",
        // Navigation groups
        "nav.start" => "Start",
        "nav.understand" => "Understand",
        "nav.build" => "Build & repair",
        "nav.reference" => "Reference",
        "nav.tip" => "Show me a tip",
        // Top bar
        "top.title" => "BIOS Creator and Fixer",
        "top.subtitle" => "Open-source · free · Windows · macOS · Linux",
        "top.settings" => "Settings",
        "top.search" => "Search or jump",
        "top.no_image" => "No image open",
        "top.dark_mode" => "Dark mode",
        "top.light_mode" => "Light mode",
        "top.undo" => "Undo",
        "top.redo" => "Redo",
        // Settings
        "settings.title" => "Settings",
        "settings.language" => "Language",
        "settings.theme" => "Theme",
        "settings.dark" => "Dark",
        "settings.light" => "Light",
        "settings.system" => "System",
        "settings.system_note" => "System follows your manual Dark/Light choice in this version (egui exposes no OS theme signal yet).",
        "settings.accent" => "Accent colour",
        "settings.accent_default" => "Default",
        "settings.accent_custom" => "Custom (#RRGGBB)",
        "settings.accent_apply" => "Apply",
        "settings.animations" => "Animations and transitions",
        "settings.density" => "Control density",
        "settings.density_comfortable" => "Comfortable",
        "settings.density_compact" => "Compact",
        "settings.sidebar" => "Collapse sidebar (icons only)",
        "settings.text_size" => "Text and control size",
        "settings.updates" => "Updates",
        "settings.shortcuts" => "Keyboard shortcuts",
        "settings.shortcuts_note" => "Click Rebind, then press the new combination. Esc cancels.",
        "settings.rebind" => "Rebind",
        "settings.reset_binds" => "Reset shortcuts to defaults",
        "settings.user_data" => "Your own reference data",
        // Home
        "home.heading" => "What do you want to do?",
        "home.sub" => "Pick a job below. Every change is written to a new file; the file you opened is never modified.",
        "home.session" => "Workspace session",
        "home.save_workspace" => "Save workspace…",
        "home.load_workspace" => "Load workspace…",
        // About
        "about.heading" => "About BCF",
        // Status / toast templates
        "status.open_first" => "Open a firmware image first.",
        "status.nothing_undo" => "Nothing to undo yet.",
        "status.nothing_redo" => "Nothing to redo.",
        "status.undid" => "Undid",
        "status.redid" => "Redid",
        // OS-pill / update notes (mirrors updater.rs strings)
        "update.platform_note" => "Automatic install works on the portable Windows .exe and the Linux AppImage. Other installs get a download link — BCF never runs an installer for you.",
        "update.windows_note" => "Automatic install downloads the portable .exe, verifies its SHA-256, swaps it in, and restarts BCF. Nothing runs with admin rights.",
        "update.linux_note" => "Automatic install downloads the AppImage, verifies its SHA-256, and replaces the .AppImage file you launched from.",
        "update.macos_note" => "macOS installs are notify-only: open the release page and drag the new BCF.app into Applications yourself.",
        _ => return None,
    })
}

fn arabic(key: &str) -> Option<&'static str> {
    Some(match key {
        "tab.home" => "الرئيسية",
        "tab.open" => "فتح ملف",
        "tab.overview" => "نظرة عامة",
        "tab.regions" => "المناطق",
        "tab.volumes" => "مجلدات UEFI",
        "tab.strings" => "النصوص",
        "tab.hex" => "عرض Hex",
        "tab.compare" => "مقارنة",
        "tab.fix" => "إصلاح",
        "tab.create" => "إنشاء",
        "tab.stock" => "استخراج الأصلي",
        "tab.downloads" => "التنزيلات",
        "tab.tools" => "الأدوات",
        "tab.devices" => "الأجهزة والشرائح",
        "tab.learn" => "التعلم",
        "tab.about" => "حول البرنامج",
        "nav.start" => "البداية",
        "nav.understand" => "الفهم والفحص",
        "nav.build" => "البناء والإصلاح",
        "nav.reference" => "المرجع",
        "nav.tip" => "أرني نصيحة",
        "top.title" => "منشئ ومُصلح BIOS",
        "top.subtitle" => "مفتوح المصدر · مجاني · Windows · macOS · Linux",
        "top.settings" => "الإعدادات",
        "top.search" => "بحث أو انتقال",
        "top.no_image" => "لا يوجد ملف مفتوح",
        "top.dark_mode" => "الوضع الداكن",
        "top.light_mode" => "الوضع الفاتح",
        "top.undo" => "تراجع",
        "top.redo" => "إعادة",
        "settings.title" => "الإعدادات",
        "settings.language" => "اللغة",
        "settings.theme" => "المظهر",
        "settings.dark" => "داكن",
        "settings.light" => "فاتح",
        "settings.system" => "النظام",
        "settings.system_note" => "يتبع «النظام» اختيارك اليدوي الداكن/الفاتح حالياً (لا يوفّر egui إشارة موضوع نظام التشغيل بعد).",
        "settings.accent" => "لون التمييز",
        "settings.accent_default" => "الافتراضي",
        "settings.accent_custom" => "مخصص (#RRGGBB)",
        "settings.accent_apply" => "تطبيق",
        "settings.animations" => "الحركات والانتقالات",
        "settings.density" => "كثافة عناصر التحكم",
        "settings.density_comfortable" => "مريحة",
        "settings.density_compact" => "مدمجة",
        "settings.sidebar" => "طيّ الشريط الجانبي (أيقونات فقط)",
        "settings.text_size" => "حجم النص وعناصر التحكم",
        "settings.updates" => "التحديثات",
        "settings.shortcuts" => "اختصارات لوحة المفاتيح",
        "settings.shortcuts_note" => "انقر «إعادة تعيين الاختصار» ثم اضغط المجموعة الجديدة. Esc للإلغاء.",
        "settings.rebind" => "إعادة التعيين",
        "settings.reset_binds" => "إعادة الاختصارات إلى الافتراضي",
        "settings.user_data" => "بياناتك المرجعية الخاصة",
        "home.heading" => "ماذا تريد أن تفعل؟",
        "home.sub" => "اختر مهمة بالأسفل. كل تغيير يُكتب في ملف جديد؛ الملف الذي فتحته لا يُعدَّل أبداً.",
        "home.session" => "جلسة العمل",
        "home.save_workspace" => "حفظ مساحة العمل…",
        "home.load_workspace" => "تحميل مساحة العمل…",
        "about.heading" => "حول BCF",
        "status.open_first" => "افتح صورة برنامج ثابت أولاً.",
        "status.nothing_undo" => "لا يوجد ما يمكن التراجع عنه بعد.",
        "status.nothing_redo" => "لا يوجد ما يمكن إعادته.",
        "status.undid" => "تم التراجع عن",
        "status.redid" => "تمت إعادة",
        "update.platform_note" => "يعمل التثبيت التلقائي مع ملف .exe المحمول على Windows وAppImage على Linux. عمليات التثبيت الأخرى تحصل على رابط تنزيل — BCF لا يشغّل أي مثبّت نيابة عنك.",
        "update.windows_note" => "ينزّل التثبيت التلقائي ملف .exe المحمول، ويتحقق من SHA-256، ويستبدله، ثم يعيد تشغيل BCF. لا شيء يعمل بصلاحيات مسؤول.",
        "update.linux_note" => "ينزّل التثبيت التلقائي AppImage، ويتحقق من SHA-256، ويستبدل ملف .AppImage الذي شغّلتَه.",
        "update.macos_note" => "تثبيتات macOS للإشعار فقط: افتح صفحة الإصدار واسحب BCF.app الجديد إلى مجلد التطبيقات بنفسك.",
        _ => return None,
    })
}

/// Look up `key` for `lang`, falling back to English, then to the key
/// itself (so a missing translation is visible, never blank).
pub fn t(lang: Language, key: &'static str) -> &'static str {
    match lang {
        Language::Ar => arabic(key).or_else(|| english(key)).unwrap_or(key),
        Language::En => english(key).unwrap_or(key),
    }
}

/// The tab label for `tab_index` in `lang` (index order matches
/// Tab::ALL in main.rs: Home, Open, Overview, Regions, Volumes,
/// Strings, Hex, Compare, Fix, Create, Stock, Downloads, Tools,
/// Devices, Learn, About).
pub fn tab_label(lang: Language, tab_index: usize) -> &'static str {
    let key = match tab_index {
        0 => "tab.home",
        1 => "tab.open",
        2 => "tab.overview",
        3 => "tab.regions",
        4 => "tab.volumes",
        5 => "tab.strings",
        6 => "tab.hex",
        7 => "tab.compare",
        8 => "tab.fix",
        9 => "tab.create",
        10 => "tab.stock",
        11 => "tab.downloads",
        12 => "tab.tools",
        13 => "tab.devices",
        14 => "tab.learn",
        _ => "tab.about",
    };
    t(lang, key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_parse_and_code_round_trip() {
        assert_eq!(Language::parse("en"), Some(Language::En));
        assert_eq!(Language::parse("AR"), Some(Language::Ar));
        assert_eq!(Language::parse("Arabic"), Some(Language::Ar));
        assert_eq!(Language::parse("fr"), None);
        for lang in [Language::En, Language::Ar] {
            assert_eq!(Language::from_code(lang.code()), lang);
        }
        assert_eq!(Language::from_code(99), Language::En);
        assert!(Language::Ar.is_rtl());
        assert!(!Language::En.is_rtl());
    }

    #[test]
    fn lookup_falls_back_to_english_then_key() {
        assert_eq!(t(Language::En, "tab.home"), "Home");
        assert_eq!(t(Language::Ar, "tab.home"), "الرئيسية");
        // Every migrated key has an English entry.
        for key in [
            "tab.compare",
            "top.settings",
            "settings.language",
            "home.heading",
        ] {
            assert_ne!(t(Language::En, key), key, "missing English for {key}");
            assert_ne!(t(Language::Ar, key), key, "missing fallback for {key}");
        }
        // Unknown keys come back as-is (visible, not blank).
        assert_eq!(t(Language::Ar, "no.such.key"), "no.such.key");
    }

    #[test]
    fn tab_labels_cover_all_sixteen_tabs() {
        for i in 0..16 {
            assert_ne!(
                tab_label(Language::En, i),
                "tab.about",
                "index {i} fell through"
            );
            assert!(!tab_label(Language::Ar, i).is_empty());
        }
        assert_eq!(tab_label(Language::En, 0), "Home");
        assert_eq!(tab_label(Language::En, 99), "About");
    }

    #[test]
    fn settings_compat_persisted_language() {
        // Appearance persistence compat: lang lines old/new.
        let a = crate::ui_kit::Appearance {
            lang: LANG_AR,
            ..Default::default()
        };
        let text = crate::ui_kit::format_appearance(&a);
        assert!(text.contains("lang=ar"));
        assert_eq!(crate::ui_kit::parse_appearance(&text).lang, LANG_AR);
        assert_eq!(
            crate::ui_kit::parse_appearance("theme=dark\n").lang,
            LANG_EN
        );
        assert_eq!(
            Language::from_code(crate::ui_kit::parse_appearance(&text).lang),
            Language::Ar
        );
    }
}
