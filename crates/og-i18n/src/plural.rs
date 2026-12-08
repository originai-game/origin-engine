//! CLDR cardinal and ordinal categories from ICU's compiled data, shared
//! by message formatting and Yarn replacement markup on every host.

/// A plural category.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PluralCategory {
    Zero,
    One,
    Two,
    Few,
    Many,
    Other,
}

impl PluralCategory {
    pub fn keyword(self) -> &'static str {
        match self {
            PluralCategory::Zero => "zero",
            PluralCategory::One => "one",
            PluralCategory::Two => "two",
            PluralCategory::Few => "few",
            PluralCategory::Many => "many",
            PluralCategory::Other => "other",
        }
    }
}

/// The cardinal category of `n` in a BCP 47 locale (`en`, `pt-PT`, `ar`).
pub fn plural_category(locale: &str, n: f64) -> PluralCategory {
    category(locale, n, false)
}

/// The ordinal category used by localized selection messages, not a suffix.
pub fn ordinal_category(locale: &str, n: f64) -> PluralCategory {
    category(locale, n, true)
}

fn cached_rules(locale: &str, ordinal: bool) -> Option<std::sync::Arc<icu_plurals::PluralRules>> {
    use icu_plurals::PluralRules;
    use std::collections::BTreeMap;
    use std::sync::{Arc, OnceLock, RwLock};

    type RulesCache = BTreeMap<(String, bool), Option<Arc<PluralRules>>>;
    static CACHE: OnceLock<RwLock<RulesCache>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| RwLock::new(BTreeMap::new()));
    let tag = crate::locale::canonical(locale);
    let key = (tag.clone(), ordinal);
    if let Ok(guard) = cache.read()
        && let Some(found) = guard.get(&key)
    {
        return found.clone();
    }
    let parsed = tag
        .parse::<icu_locale_core::Locale>()
        .unwrap_or(icu_locale_core::locale!("und"));
    let built = if ordinal {
        PluralRules::try_new_ordinal(parsed.into())
            .ok()
            .map(Arc::new)
    } else {
        PluralRules::try_new_cardinal(parsed.into())
            .ok()
            .map(Arc::new)
    };
    if let Ok(mut guard) = cache.write() {
        guard.insert(key, built.clone());
    }
    built
}

fn category(locale: &str, n: f64, ordinal: bool) -> PluralCategory {
    use icu_plurals::{PluralCategory as Icu, PluralOperands};
    if !n.is_finite() {
        return PluralCategory::Other;
    }
    let abs = n.abs();
    let decimal = if abs.fract() == 0.0 && abs <= i64::MAX as f64 {
        fixed_decimal::Decimal::from(abs as i64)
    } else {
        let Ok(d) = abs.to_string().parse::<fixed_decimal::Decimal>() else {
            return PluralCategory::Other;
        };
        d
    };
    let operands = PluralOperands::from(&decimal);
    let Some(rules) = cached_rules(locale, ordinal) else {
        return PluralCategory::Other;
    };
    match rules.category_for(operands) {
        Icu::Zero => PluralCategory::Zero,
        Icu::One => PluralCategory::One,
        Icu::Two => PluralCategory::Two,
        Icu::Few => PluralCategory::Few,
        Icu::Many => PluralCategory::Many,
        _ => PluralCategory::Other,
    }
}

/// `n` as an ordinal in `locale` (a BCP-47 tag or primary subtag): `1st`,
/// `22nd`, `1er`/`2e`, `1.`, `1.º`, `第1`, `1번째`. CLDR's ordinal categories for
/// English (one 1, 21; two 2, 22; few 3, 23; other), the others by their
/// one written form. Integers; a fraction is cut toward zero.
pub fn format_ordinal(n: f64, locale: &str) -> String {
    if !n.is_finite() {
        return n.to_string();
    }
    let i = n.trunc() as i64;
    let a = i.unsigned_abs();
    let lang = crate::locale::language(locale);
    match lang.as_str() {
        "en" => {
            let suffix = match (a % 10, a % 100) {
                (1, x) if x != 11 => "st",
                (2, x) if x != 12 => "nd",
                (3, x) if x != 13 => "rd",
                _ => "th",
            };
            format!("{i}{suffix}")
        }
        "fr" => format!("{i}{}", if a == 1 { "er" } else { "e" }),
        "es" | "pt" | "it" | "gl" => format!("{i}.º"),
        "de" | "da" | "nb" | "no" | "fi" | "et" | "cs" | "sk" | "pl" | "tr" | "hu" => {
            format!("{i}.")
        }
        "nl" => format!("{i}e"),
        "sv" => {
            let suffix = match (a % 10, a % 100) {
                (1 | 2, x) if x != 11 && x != 12 => ":a",
                _ => ":e",
            };
            format!("{i}{suffix}")
        }
        "ru" | "uk" | "be" | "bg" => format!("{i}-й"),
        "ja" => format!("{i}番目"),
        "zh" => format!("第{i}"),
        "ko" => format!("{i}번째"),
        _ => format!("{i}."),
    }
}
