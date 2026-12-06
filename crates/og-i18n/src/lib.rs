//! Localization for Origin Engine (`og.i18n`): native string tables, one
//! per locale, messages in a subset of ICU MessageFormat,
//! CLDR cardinal plural rules, locale negotiation, text direction and
//! segmentation (UAX #29 words and grapheme clusters).
//!
//! Cook consumes typed `file.strings` declarations and writes checked binary
//! locale fields, font references and ICU sources, not author configuration.
//!
//! Messages: `{name}` (an argument), `{n, number}`, `{n, plural, =0 {..}
//! one {..} few {..} many {..} other {..}}` with `#` for the number,
//! `{g, select, a {..} other {..}}`, `''` for a quote and `'{'` to escape;
//! `{n, number, compact}`, `{n, number, currency/EUR}`, `{d, date, short}`
//! and `{t, time}` write from the CLDR subset in `format`.

// Generated (scripts/cldr.ts), one record per line: rustfmt leaves it as written.
#[rustfmt::skip]
mod cldr;
mod cooked;
pub mod font_pack;
pub mod format;
pub mod hyphenation;
pub mod locale;
pub mod localization;
pub mod message;
pub mod plural;
pub mod segmenter;
pub mod spacing;
pub mod table;
pub mod text;

pub use cooked::{BundleFontPacks, BundleStrings};
pub use font_pack::FontPack;
pub use format::{
    DateStyle, TimeStyle, format_compact, format_currency, format_date, format_decimal,
    format_duration, format_locales, format_time, is_pseudo_locale, pseudo_text,
};
pub use locale::{Direction, direction_of_locale, negotiate};
pub use localization::{Authored, Localization};
pub use message::{Arg, Message, MessageError};
pub use plural::{PluralCategory, format_ordinal, plural_category};
pub use table::{Catalog, MissingKey, StringTable, base_table, check_tables, merge_locales};
pub use text::{
    WordKind, WordSegment, graphemes, is_bidi_control, is_rtl_char, needs_shaping,
    next_grapheme_byte, paragraph_direction, prev_grapheme_byte, takes_emphasis,
    word_per_character, word_segments,
};

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn locale_negotiation_handles_canonical_chinese_scripts_and_direction() {
        let available = vec![
            "en".to_string(),
            "zh-Hans".to_string(),
            "zh-Hant".to_string(),
            "ar-SA".to_string(),
        ];
        assert_eq!(negotiate(&["zh_TW"], &available), Some("zh-Hant"));
        assert_eq!(negotiate(&["zh-CN"], &available), Some("zh-Hans"));
        assert_eq!(negotiate(&["fr-FR", "en-GB"], &available), Some("en"));
        assert_eq!(negotiate(&["ja-JP"], &available), None);
        assert_eq!(direction_of_locale("ar-SA"), Direction::Rtl);
        assert_eq!(direction_of_locale("he"), Direction::Rtl);
        assert_eq!(direction_of_locale("en-US"), Direction::Ltr);
    }

    #[test]
    fn icu_message_formats_arguments_and_plurals_and_rejects_malformed() {
        let msg =
            Message::parse("Hello {name}, {n, plural, =0 {no coins} one {# coin} other {# coins}}")
                .expect("valid ICU message");
        let mut args = BTreeMap::new();
        args.insert("name".into(), Arg::Str("Ada".into()));
        args.insert("n".into(), Arg::Num(0.0));
        assert_eq!(msg.format("en", &args), "Hello Ada, no coins");
        args.insert("n".into(), Arg::Num(1.0));
        assert_eq!(msg.format("en", &args), "Hello Ada, 1 coin");
        args.insert("n".into(), Arg::Num(5.0));
        assert_eq!(msg.format("en", &args), "Hello Ada, 5 coins");

        assert!(Message::parse("unclosed {name").is_err());
    }
}
