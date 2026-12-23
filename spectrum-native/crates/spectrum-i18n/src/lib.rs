//! The UI's languages: English (Australia), Traditional Chinese (Taiwan) and Traditional Chinese
//! (Hong Kong).
//!
//! Every string the UI shows lives here, in one module per area of the app (`ui`, `shell`,
//! `settings`, …). Each area has its own key enum and one table file per locale (`en_au.rs`,
//! `zh_tw.rs`, and an optional `zh_hk.rs` for Hong Kong overrides), so sessions translating
//! different areas never edit the same file. Views never branch on the locale: they look a key up
//! (`key.text(locale)`, or `spectrum_ui::tr(cx, key)`) and fill a template's `{name}` placeholders
//! with [`Message::fill`].
//!
//! `GLOSSARY.md` beside this crate holds the Traditional Chinese terms and style rules every area
//! follows.

use serde::{Deserialize, Serialize};
use std::fmt::{Display, Write as _};

/// Declares an area's key enum and wires it to the area's `en_au`, `zh_tw` and optional `zh_hk`
/// table modules (`en_au::text(key) -> &'static str`, exhaustive; `zh_tw::text(key)` and
/// `zh_hk::text(key) -> Option<&'static str>`, `None` falling back via [`Locale::fallback`]). It
/// also gives the area its coverage, placeholder and style tests, so a new area is checked without
/// being listed anywhere.
macro_rules! area {
    (zh_hk; $(#[$meta:meta])* $vis:vis enum $name:ident { $($(#[$vmeta:meta])* $variant:ident),* $(,)? }) => {
        area!(@impl Some(zh_hk::text), $(#[$meta])* $vis enum $name { $($(#[$vmeta])* $variant,)* });
    };
    ($(#[$meta:meta])* $vis:vis enum $name:ident { $($(#[$vmeta:meta])* $variant:ident),* $(,)? }) => {
        area!(@impl None, $(#[$meta])* $vis enum $name { $($(#[$vmeta])* $variant,)* });
    };
    (@impl Some($hk:path), $(#[$meta:meta])* $vis:vis enum $name:ident { $($(#[$vmeta:meta])* $variant:ident),* $(,)? }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        $vis enum $name { $($(#[$vmeta])* $variant,)* }

        impl $crate::Message for $name {
            const ALL: &'static [Self] = &[$(Self::$variant,)*];

            fn entry(self, locale: $crate::Locale) -> Option<&'static str> {
                match locale {
                    $crate::Locale::EnAu => Some(en_au::text(self)),
                    $crate::Locale::ZhTw => zh_tw::text(self),
                    $crate::Locale::ZhHk => $hk(self),
                    $crate::Locale::ZhCn => zh_cn::text(self),
                }
            }
        }

        area!(@tests $name);
    };
    (@impl None, $(#[$meta:meta])* $vis:vis enum $name:ident { $($(#[$vmeta:meta])* $variant:ident),* $(,)? }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        $vis enum $name { $($(#[$vmeta])* $variant,)* }

        impl $crate::Message for $name {
            const ALL: &'static [Self] = &[$(Self::$variant,)*];

            fn entry(self, locale: $crate::Locale) -> Option<&'static str> {
                match locale {
                    $crate::Locale::EnAu => Some(en_au::text(self)),
                    $crate::Locale::ZhTw => zh_tw::text(self),
                    $crate::Locale::ZhHk => None,
                    $crate::Locale::ZhCn => zh_cn::text(self),
                }
            }
        }

        area!(@tests $name);
    };
    (@tests $name:ident) => {
        #[cfg(test)]
        mod area_tests {
            #[test]
            fn every_key_has_text_in_every_locale() {
                $crate::checks::coverage(<super::$name as $crate::Message>::ALL);
            }

            #[test]
            fn translations_keep_the_placeholders() {
                $crate::checks::placeholders(<super::$name as $crate::Message>::ALL);
            }

            /// content-01, from the 3.1 audit.
            #[test]
            fn simplified_chinese_uses_mainland_words() {
                $crate::checks::mainland_words(<super::$name as $crate::Message>::ALL);
            }

            /// content-03, from the 3.1 audit.
            #[test]
            fn hong_kong_uses_its_own_words() {
                $crate::checks::hong_kong_words(<super::$name as $crate::Message>::ALL);
            }

            #[test]
            fn zh_follows_the_glossary_style() {
                $crate::checks::zh_style(<super::$name as $crate::Message>::ALL);
            }
        }
    };
}
pub(crate) use area;

mod system;

pub mod agents;
pub mod diagram;
pub mod editor;
pub mod notices;
pub mod pdf;
pub mod research;
pub mod settings;
pub mod setup;
pub mod shell;
pub mod ui;

pub use system::system_languages;

/// The language picked in Settings, as `settings.json` keeps it (`uiLanguage`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum UiLanguage {
    /// The system's: the first language in its list that Spectrum has.
    #[default]
    #[serde(rename = "auto")]
    Auto,
    #[serde(rename = "en-AU")]
    EnAu,
    #[serde(rename = "zh-TW")]
    ZhTw,
    #[serde(rename = "zh-HK")]
    ZhHk,
    #[serde(rename = "zh-CN")]
    ZhCn,
}

impl UiLanguage {
    pub const ALL: [UiLanguage; 5] = [
        UiLanguage::Auto,
        UiLanguage::EnAu,
        UiLanguage::ZhTw,
        UiLanguage::ZhHk,
        UiLanguage::ZhCn,
    ];

    /// The locale this choice shows: Auto asks `system` for the system's languages (BCP 47 tags,
    /// most preferred first; [`system_languages`] in the app) only when it is the choice.
    pub fn resolve(self, system: impl FnOnce() -> Vec<String>) -> Locale {
        match self {
            UiLanguage::Auto => Locale::from_system(&system()),
            UiLanguage::EnAu => Locale::EnAu,
            UiLanguage::ZhTw => Locale::ZhTw,
            UiLanguage::ZhHk => Locale::ZhHk,
            UiLanguage::ZhCn => Locale::ZhCn,
        }
    }
}

/// A language the UI is shown in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Locale {
    #[default]
    EnAu,
    ZhTw,
    ZhHk,
    ZhCn,
}

impl Locale {
    pub const ALL: [Locale; 4] = [Locale::EnAu, Locale::ZhTw, Locale::ZhHk, Locale::ZhCn];

    /// Where a key this locale's table leaves out is looked up next. A regional variant (zh-HK
    /// over zh-TW) supplies only the strings that differ.
    pub fn fallback(self) -> Option<Locale> {
        match self {
            Locale::EnAu => None,
            Locale::ZhTw | Locale::ZhCn => Some(Locale::EnAu),
            Locale::ZhHk => Some(Locale::ZhTw),
        }
    }

    /// The BCP 47 tag: `en-AU`, `zh-TW`, `zh-HK`, `zh-CN`.
    pub fn tag(self) -> &'static str {
        match self {
            Locale::EnAu => "en-AU",
            Locale::ZhTw => "zh-TW",
            Locale::ZhHk => "zh-HK",
            Locale::ZhCn => "zh-CN",
        }
    }

    /// The language's own name, the same in every locale (the Settings choice a reader of that
    /// language looks for).
    pub fn native_name(self) -> &'static str {
        match self {
            Locale::EnAu => "English (Australia)",
            Locale::ZhTw => "繁體中文（台灣）",
            Locale::ZhHk => "繁體中文（香港）",
            Locale::ZhCn => "简体中文",
        }
    }

    /// What a file name carries for this locale, as the snapshots do: `""` for en-AU, `"-zh-tw"`,
    /// `"-zh-hk"`, `"-zh-cn"`.
    pub fn file_suffix(self) -> &'static str {
        match self {
            Locale::EnAu => "",
            Locale::ZhTw => "-zh-tw",
            Locale::ZhHk => "-zh-hk",
            Locale::ZhCn => "-zh-cn",
        }
    }

    /// A tag Spectrum has a locale for (`zh-TW`, `zh_Hant_HK`, `zh-CN`, `en`, `EN-au`), `None`
    /// for one it hasn't (e.g. French).
    pub fn from_tag(tag: &str) -> Option<Locale> {
        let lower = tag.trim().to_ascii_lowercase().replace('_', "-");
        let mut parts = lower.split('-');
        let language = parts.next()?;
        let rest: Vec<&str> = parts.collect();
        let has = |sub: &str| rest.contains(&sub);
        match language {
            "en" => Some(Locale::EnAu),
            // Hong Kong / Macau Traditional Chinese and Cantonese
            "zh" if !has("hans") && ["hk", "mo"].iter().any(|r| has(r)) => Some(Locale::ZhHk),
            "yue" if !has("hans") => Some(Locale::ZhHk),
            // Taiwan or generic Traditional script
            "zh" if has("hant") || (!has("hans") && has("tw")) => Some(Locale::ZhTw),
            // Simplified Chinese (zh-CN, zh-SG, zh-Hans*, bare zh)
            "zh" => Some(Locale::ZhCn),
            _ => None,
        }
    }

    /// Auto's locale: the first of the system's languages (most preferred first) that Spectrum has,
    /// else en-AU.
    pub fn from_system(tags: &[String]) -> Locale {
        tags.iter()
            .find_map(|t| Locale::from_tag(t))
            .unwrap_or(Locale::EnAu)
    }
}

/// An area's key: one variant per string, its words kept in each locale's table.
pub trait Message: Copy + std::fmt::Debug + 'static {
    /// Every key of the area, in declaration order.
    const ALL: &'static [Self];

    /// The entry in `locale`'s own table; `None` leaves it to [`Locale::fallback`].
    fn entry(self, locale: Locale) -> Option<&'static str>;

    /// The words in `locale`, from its own table or the nearest fallback's.
    fn text(self, locale: Locale) -> &'static str {
        let mut at = Some(locale);
        while let Some(l) = at {
            if let Some(text) = self.entry(l).filter(|t| !t.is_empty()) {
                return text;
            }
            at = l.fallback();
        }
        ""
    }

    /// A template's words with each `{name}` replaced by its value in `args`.
    fn fill(self, locale: Locale, args: &[(&str, &dyn Display)]) -> String {
        fill(self.text(locale), args)
    }
}

/// `template` with each `{name}` that `args` names replaced by its value. Braces that name no
/// argument (LaTeX's `{document}`) stay as they are.
pub fn fill(template: &str, args: &[(&str, &dyn Display)]) -> String {
    let mut out = String::with_capacity(template.len() + 16);
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let named = after.find('}').and_then(|close| {
            let name = &after[..close];
            args.iter()
                .find(|(n, _)| *n == name)
                .map(|(_, value)| (close, *value))
        });
        if let Some((close, value)) = named {
            let _ = write!(out, "{value}");
            rest = &after[close + 1..];
        } else {
            out.push('{');
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

/// The `{name}` placeholders in `text`, sorted (names are ASCII letters, digits and `_`).
pub fn placeholders(text: &str) -> Vec<&str> {
    let mut names = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        let after = &rest[open + 1..];
        match after.find(['}', '{']) {
            Some(close) if after.as_bytes()[close] == b'}' => {
                let name = &after[..close];
                if !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                {
                    names.push(name);
                }
                rest = &after[close + 1..];
            }
            _ => rest = after,
        }
    }
    names.sort_unstable();
    names
}

/// The checks every area's tests run (generated by `area!`).
#[cfg(test)]
pub(crate) mod checks {
    use super::{Locale, Message};

    pub(crate) fn coverage<K: Message>(keys: &[K]) {
        assert!(!keys.is_empty(), "an area with no keys");
        for &key in keys {
            assert!(
                key.entry(Locale::EnAu)
                    .is_some_and(|t| !t.trim().is_empty()),
                "{key:?} has no en-AU words"
            );
            for locale in Locale::ALL {
                if let Some(own) = key.entry(locale) {
                    assert!(
                        !own.trim().is_empty(),
                        "{key:?} is empty in {}: leave it out to fall back instead",
                        locale.tag()
                    );
                }
                assert!(
                    !key.text(locale).trim().is_empty(),
                    "{key:?} has no words in {}",
                    locale.tag()
                );
            }
        }
    }

    pub(crate) fn placeholders<K: Message>(keys: &[K]) {
        for &key in keys {
            let english = super::placeholders(key.text(Locale::EnAu));
            for locale in Locale::ALL {
                if let Some(own) = key.entry(locale) {
                    assert_eq!(
                        super::placeholders(own),
                        english,
                        "{key:?}'s placeholders in {} differ from en-AU's",
                        locale.tag()
                    );
                }
            }
        }
    }

    fn is_cjk(c: char) -> bool {
        matches!(c, '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}' | '\u{f900}'..='\u{faff}')
    }

    /// Taiwan's words for computing, written in simplified characters, and what the first
    /// conversion made of some (線上 as 在线, 設定中 as 设居中).
    pub(crate) fn taiwan_word_in_mainland(text: &str) -> Option<&'static str> {
        const TAIWAN: [&str; 36] = [
            "连线",
            "透过",
            "原始档",
            "建置",
            "设置档",
            "函式",
            "讯号",
            "类比",
            "磁碟",
            "二进位",
            "影像",
            "指导教授",
            "网路",
            "伺服器",
            "萤幕",
            "资料夹",
            "存取",
            "解除安装",
            "帐单",
            "晶片",
            "座标",
            "乱数",
            "运算式",
            "演算法",
            "转接器",
            "配接器",
            "核准",
            "巨集",
            "滑鼠",
            "档名",
            "内建",
            "方程序",
            "保存格",
            "在在线",
            "设居中",
            "投视频",
        ];
        TAIWAN.into_iter().find(|w| text.contains(w))
    }

    pub(crate) fn mainland_words<K: Message>(keys: &[K]) {
        let found: Vec<String> = keys
            .iter()
            .filter_map(|&key| {
                let text = key.entry(Locale::ZhCn)?;
                let word = taiwan_word_in_mainland(text)?;
                Some(format!("{key:?} ({word})"))
            })
            .collect();
        assert!(found.is_empty(), "{} strings: {found:?}", found.len());
    }

    /// The Taiwan word in `text` that GLOSSARY.md's table for Hong Kong replaces.
    pub(crate) fn taiwan_word_in_hong_kong(text: &str) -> Option<&'static str> {
        const TAIWAN: [&str; 16] = [
            "專案",
            "軟體",
            "網路",
            "字型",
            "螢幕",
            "內建",
            "帳號",
            "線上",
            "相容",
            "快速鍵",
            "規則運算式",
            "總和檢查碼",
            "垃圾桶",
            "縮到最小",
            "復原",
            "本機",
        ];
        // on a line, not online
        let text = ["曲線上", "格線上", "在線上"]
            .iter()
            .fold(text.to_owned(), |t, on_a_line| t.replace(on_a_line, ""));
        TAIWAN.into_iter().find(|w| text.contains(w))
    }

    /// No Taiwan word reaches a Hong Kong reader, from its own table or through the fallback.
    pub(crate) fn hong_kong_words<K: Message>(keys: &[K]) {
        let found: Vec<String> = keys
            .iter()
            .filter_map(|&key| {
                let word = taiwan_word_in_hong_kong(key.text(Locale::ZhHk))?;
                Some(format!("{key:?} ({word})"))
            })
            .collect();
        assert!(
            found.is_empty(),
            "{} strings need an entry in zh_hk.rs: {found:?}",
            found.len()
        );
    }

    /// GLOSSARY.md's rules a test can see: full-width punctuation next to Chinese, no space between
    /// two Chinese characters, one space between Chinese and Latin letters, digits or a placeholder.
    pub(crate) fn zh_style<K: Message>(keys: &[K]) {
        for &key in keys {
            for locale in [Locale::ZhTw, Locale::ZhHk, Locale::ZhCn] {
                let Some(text) = key.entry(locale) else {
                    continue;
                };
                let chars: Vec<char> = text.chars().collect();
                for (i, pair) in chars.windows(2).enumerate() {
                    let (a, b) = (pair[0], pair[1]);
                    let half_width = |c: char| ",;:!?()".contains(c);
                    let latin = |c: char| c.is_ascii_alphanumeric() || c == '{' || c == '}';
                    assert!(
                        !((is_cjk(a) && half_width(b)) || (half_width(a) && is_cjk(b))),
                        "{key:?} ({}): use full-width punctuation next to Chinese in {text:?}",
                        locale.tag()
                    );
                    assert!(
                        !((is_cjk(a) && latin(b)) || (latin(a) && is_cjk(b))),
                        "{key:?} ({}): put a space between Chinese and Latin in {text:?}",
                        locale.tag()
                    );
                    if b == ' '
                        && let Some(&c) = chars.get(i + 2)
                    {
                        assert!(
                            !(is_cjk(a) && is_cjk(c)),
                            "{key:?} ({}): no space between Chinese characters in {text:?}",
                            locale.tag()
                        );
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_takes_the_first_language_spectrum_has() {
        let tags = |list: &[&str]| list.iter().map(|t| (*t).to_owned()).collect::<Vec<_>>();
        for (list, want) in [
            (&["zh-Hant-TW", "en-AU"][..], Locale::ZhTw),
            (&["zh-TW"], Locale::ZhTw),
            (&["zh-HK"], Locale::ZhHk),
            (&["zh-Hant-HK"], Locale::ZhHk),
            (&["zh-Hant-MO"], Locale::ZhHk),
            (&["zh_Hant"], Locale::ZhTw),
            (&["yue-Hant-HK"], Locale::ZhHk),
            (&["en-AU", "zh-Hant-TW"], Locale::EnAu),
            (&["fr-FR", "zh-Hant-TW"], Locale::ZhTw),
            (&["fr-FR", "zh-Hant-HK"], Locale::ZhHk),
            (&["zh-Hans-CN", "en-GB"], Locale::ZhCn),
            (&["zh-Hans-HK"], Locale::ZhCn),
            (&["zh-CN"], Locale::ZhCn),
            (&["zh-SG"], Locale::ZhCn),
            (&["zh"], Locale::ZhCn),
            (&["ja-JP"], Locale::EnAu),
            (&[], Locale::EnAu),
        ] {
            assert_eq!(Locale::from_system(&tags(list)), want, "{list:?}");
        }
        assert_eq!(
            UiLanguage::EnAu.resolve(|| unreachable!("asked the system")),
            Locale::EnAu
        );
        assert_eq!(UiLanguage::Auto.resolve(|| tags(&["zh-TW"])), Locale::ZhTw);
        assert_eq!(UiLanguage::Auto.resolve(|| tags(&["zh-HK"])), Locale::ZhHk);
        assert_eq!(UiLanguage::Auto.resolve(|| tags(&["zh-CN"])), Locale::ZhCn);
    }

    #[cfg(any(target_os = "macos", windows))]
    #[test]
    fn the_system_names_its_languages() {
        let tags = system_languages();
        assert!(
            !tags.is_empty() && tags.iter().all(|t| !t.is_empty()),
            "{tags:?}"
        );
    }

    #[test]
    fn the_setting_reads_and_writes_its_tags() {
        for (lang, json) in [
            (UiLanguage::Auto, "\"auto\""),
            (UiLanguage::EnAu, "\"en-AU\""),
            (UiLanguage::ZhTw, "\"zh-TW\""),
            (UiLanguage::ZhHk, "\"zh-HK\""),
            (UiLanguage::ZhCn, "\"zh-CN\""),
        ] {
            assert_eq!(serde_json::to_string(&lang).unwrap(), json);
            assert_eq!(serde_json::from_str::<UiLanguage>(json).unwrap(), lang);
        }
        assert!(serde_json::from_str::<UiLanguage>("\"fr\"").is_err());
        for locale in Locale::ALL {
            assert_eq!(Locale::from_tag(locale.tag()), Some(locale));
        }
    }

    #[test]
    fn every_locale_falls_back_to_en_au() {
        for locale in Locale::ALL {
            let mut at = locale;
            for _ in 0..Locale::ALL.len() {
                match at.fallback() {
                    Some(next) => at = next,
                    None => break,
                }
            }
            assert_eq!(at, Locale::EnAu, "{locale:?} never reaches en-AU");
        }
    }

    /// A table that breaks each rule once, to see the checks catch it.
    #[derive(Debug, Clone, Copy)]
    enum Bad {
        Placeholder,
        HalfWidth,
        NoSpace,
        SpaceInside,
    }

    impl Message for Bad {
        const ALL: &'static [Self] = &[];
        fn entry(self, locale: Locale) -> Option<&'static str> {
            match (self, locale) {
                (Bad::Placeholder, Locale::EnAu) => Some("Back to {name}"),
                (Bad::Placeholder, Locale::ZhTw) => Some("回到「{folder}」"),
                (_, Locale::EnAu) => Some("Fine"),
                (Bad::HalfWidth, Locale::ZhTw) => Some("錯誤: 再試一次"),
                (Bad::NoSpace, Locale::ZhTw) => Some("結束Spectrum"),
                (Bad::SpaceInside, Locale::ZhTw) => Some("檔案 名稱"),
                (_, Locale::ZhHk | Locale::ZhCn) => None,
            }
        }
    }

    #[test]
    fn the_checks_catch_a_broken_entry() {
        let breaks =
            |key: Bad, check: fn(&[Bad])| std::panic::catch_unwind(move || check(&[key])).is_err();
        assert!(breaks(Bad::Placeholder, checks::placeholders));
        assert!(breaks(Bad::HalfWidth, checks::zh_style));
        assert!(breaks(Bad::NoSpace, checks::zh_style));
        assert!(breaks(Bad::SpaceInside, checks::zh_style));
        assert!(!breaks(Bad::Placeholder, checks::zh_style));
        assert!(!breaks(Bad::NoSpace, checks::placeholders));
    }

    #[test]
    fn fill_names_each_placeholder_and_leaves_other_braces() {
        assert_eq!(
            fill("{active} of {total}", &[("active", &3), ("total", &"12")]),
            "3 of 12"
        );
        assert_eq!(
            fill("Add \\begin{document} to {name}", &[("name", &"main.tex")]),
            "Add \\begin{document} to main.tex"
        );
        assert_eq!(fill("{ {x", &[("x", &1)]), "{ {x");
        assert_eq!(placeholders("{b} and {a}, not {} or { c }"), ["a", "b"]);
    }
}
