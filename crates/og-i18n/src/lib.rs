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
    format_duration, format_locales, format_time, is_pseudo_locale, pseudo_text, pseudo_text_for,
};
pub use locale::{Direction, direction_of_locale, negotiate};
pub use localization::{Authored, Localization};
pub use message::{Arg, Message, MessageError};
pub use plural::{PluralCategory, format_ordinal, ordinal_category, plural_category};
pub use segmenter::SegmenterRegistry;
pub use table::{
    Catalog, LocaleTable, MissingKey, StringTable, base_table, check_tables, merge_locales,
};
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

    #[test]
    fn bcp47_pt_pt_vs_pt_br_plurals_and_exact_zero_and_select_numbers() {
        let msg = Message::parse("{n, plural, one {one item} other {other items}}").unwrap();
        let mut args = BTreeMap::new();
        args.insert("n".into(), Arg::Num(0.0));
        // CLDR: pt-PT has n=0 -> other; pt-BR (pt) has n=0 -> one.
        assert_eq!(msg.format("pt-PT", &args), "other items");
        assert_eq!(msg.format("pt-BR", &args), "one item");

        // Exact =0 must not match 0.0001 (before decimal rounding).
        let exact = Message::parse("{n, plural, =0 {none} other {some}}").unwrap();
        args.insert("n".into(), Arg::Num(0.0));
        assert_eq!(exact.format("en", &args), "none");
        args.insert("n".into(), Arg::Num(0.0001));
        assert_eq!(exact.format("en", &args), "some");

        // Select matches unformatted numeric keys (no thousands comma).
        let sel = Message::parse("{code, select, 1000 {thousand} other {other}}").unwrap();
        let mut sargs = BTreeMap::new();
        sargs.insert("code".into(), Arg::Num(1000.0));
        assert_eq!(sel.format("en", &sargs), "thousand");

        // Unified ar-XB pseudo-text adds RTL isolate U+2067..U+2069.
        let rtl = pseudo_text_for("Play", "ar-XB");
        assert!(rtl.starts_with('\u{2067}') && rtl.ends_with('\u{2069}'));
    }

    #[test]
    fn segmenter_registry_is_instance_owned_and_drops_cleanly() {
        let reg1 = SegmenterRegistry::new();
        let reg2 = SegmenterRegistry::new();
        // Encode a minimal valid tag-0 Char16Trie payload (empty trie = 2 bytes of zero).
        let dummy_trie = [0u8, 0, 0];
        reg1.install_dictionary("cjdict", &dummy_trie).unwrap();
        assert!(reg1.has_dictionary("cjdict"));
        assert!(!reg2.has_dictionary("cjdict"));
        let w = reg1.word();
        let segs: Vec<usize> = w.as_borrowed().segment_str("hello world").collect();
        assert!(!segs.is_empty());
        reg1.clear();
        assert!(!reg1.has_dictionary("cjdict"));
    }
}
