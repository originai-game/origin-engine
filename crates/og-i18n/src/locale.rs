//! Locale tags: negotiation of a requested locale against the tables a game
//! has, and the writing direction of a locale.

use icu_locale_core::Locale;

/// The writing direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Ltr,
    Rtl,
}

impl Direction {
    pub fn as_str(self) -> &'static str {
        match self {
            Direction::Ltr => "ltr",
            Direction::Rtl => "rtl",
        }
    }
}

fn parse_locale(tag: &str) -> Option<Locale> {
    let trimmed = tag.trim();
    if trimmed.is_empty() {
        return None;
    }
    let normalized = if trimmed.contains('_') {
        std::borrow::Cow::Owned(trimmed.replace('_', "-"))
    } else {
        std::borrow::Cow::Borrowed(trimmed)
    };
    normalized.parse::<Locale>().ok()
}

/// `zh_CN` and `ZH-cn` as `zh-CN`; the language lowercased, a region
/// uppercased, a script titlecased. Parses valid BCP-47 tags via
/// `icu_locale_core::Locale`, with deterministic fallback for custom/pseudo tags.
pub fn canonical(tag: &str) -> String {
    let trimmed = tag.trim();
    if trimmed.eq_ignore_ascii_case("pseudo") {
        return "pseudo".to_string();
    }
    if let Some(loc) = parse_locale(trimmed) {
        return loc.to_string();
    }
    trimmed
        .split(['-', '_'])
        .filter(|p| !p.is_empty())
        .enumerate()
        .map(|(k, p)| {
            if k == 0 {
                p.to_ascii_lowercase()
            } else if p.len() == 4 && p.is_ascii() {
                let mut s = p.to_ascii_lowercase();
                s[..1].make_ascii_uppercase();
                s
            } else {
                p.to_ascii_uppercase()
            }
        })
        .collect::<Vec<_>>()
        .join("-")
}

/// The primary language subtag.
pub fn language(tag: &str) -> String {
    if let Some(loc) = parse_locale(tag) {
        return loc.id.language.as_str().to_string();
    }
    canonical(tag).split('-').next().unwrap_or("").to_string()
}

/// The script a Chinese tag implies: Hant for TW, HK, MO, Hant; else Hans.
pub(crate) fn chinese_script(tag: &str) -> &'static str {
    if let Some(loc) = parse_locale(tag) {
        if let Some(s) = loc.id.script {
            if s.as_str() == "Hant" {
                return "Hant";
            }
            if s.as_str() == "Hans" {
                return "Hans";
            }
        }
        if let Some(r) = loc.id.region
            && matches!(r.as_str(), "TW" | "HK" | "MO")
        {
            return "Hant";
        }
        return "Hans";
    }
    let t = canonical(tag);
    if ["-Hant", "-TW", "-HK", "-MO"].iter().any(|s| t.contains(s)) {
        "Hant"
    } else {
        "Hans"
    }
}

fn effective_script(tag: &str) -> Option<String> {
    let loc = parse_locale(tag)?;
    if let Some(s) = loc.id.script {
        return Some(s.as_str().to_string());
    }
    if loc.id.language.as_str() == "zh" {
        return Some(chinese_script(tag).to_string());
    }
    None
}

/// The best of `available` for `requested` (in order of preference): an
/// exact tag, then matching language + script (Chinese by script: zh-TW takes
/// zh-Hant or zh-TW, zh-CN and zh-SG take zh-Hans or zh-CN), then bare language,
/// then first same-language match, then `None`.
pub fn negotiate<'a>(requested: &[&str], available: &'a [String]) -> Option<&'a str> {
    for r in requested {
        let rc = canonical(r);
        if let Some(a) = available.iter().find(|a| canonical(a) == rc) {
            return Some(a);
        }
        let lang = language(&rc);
        let same: Vec<&String> = available.iter().filter(|a| language(a) == lang).collect();
        if same.is_empty() {
            continue;
        }
        if let Some(want_script) = effective_script(&rc)
            && let Some(a) = same
                .iter()
                .find(|a| effective_script(a).as_deref() == Some(want_script.as_str()))
        {
            return Some(a);
        }
        // The bare language first, then the first listed.
        return Some(
            same.iter()
                .find(|a| canonical(a) == lang)
                .unwrap_or(&same[0]),
        );
    }
    None
}

/// The direction of a locale's script: explicit BCP-47 script subtag first
/// (e.g. `sr-Latn` is LTR, `uz-Arab` is RTL), then language defaults (Arabic,
/// Hebrew, Persian, Urdu, Pashto, Sindhi, Yiddish, Dhivehi, Uyghur, Sorani
/// Kurdish, Kashmiri).
pub fn direction_of_locale(tag: &str) -> Direction {
    if let Some(loc) = parse_locale(tag)
        && let Some(script) = loc.id.script
    {
        return match script.as_str() {
            "Arab" | "Hebr" | "Syrc" | "Thaa" | "Nkoo" | "Adlm" | "Samr" | "Mand" | "Mend"
            | "Rohg" | "Yezi" => Direction::Rtl,
            _ => Direction::Ltr,
        };
    }
    match language(tag).as_str() {
        "ar" | "he" | "iw" | "fa" | "ur" | "ps" | "sd" | "yi" | "dv" | "ug" | "ckb" | "ks" => {
            Direction::Rtl
        }
        _ => Direction::Ltr,
    }
}
