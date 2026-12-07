//! Property-based hostile-input tests for `og-i18n`:
//! Arbitrary ICU message strings, non-finite/extreme numeric arguments, extreme
//! timestamps, and arbitrary locale tags must never panic or explode output size.

use og_i18n::{
    Arg, DateStyle, Message, TimeStyle, format_compact, format_currency, format_date,
    format_decimal, format_duration, format_time, negotiate, ordinal_category, plural_category,
};
use proptest::prelude::*;
use std::collections::BTreeMap;

fn hostile_f64() -> impl Strategy<Value = f64> {
    prop_oneof![
        Just(f64::NAN),
        Just(f64::INFINITY),
        Just(f64::NEG_INFINITY),
        Just(0.0),
        Just(-0.0),
        Just(f64::MAX),
        Just(f64::MIN),
        Just(1e20),
        Just(-1e20),
        any::<f64>(),
    ]
}

fn arb_string(max_len: usize) -> impl Strategy<Value = String> {
    prop::collection::vec(any::<char>(), 0..max_len).prop_map(|v| v.into_iter().collect())
}

proptest! {
    #![proptest_config(ProptestConfig {
        failure_persistence: None,
        cases: 256,
        ..ProptestConfig::default()
    })]

    #[test]
    fn icu_message_parse_and_format_never_panic_on_hostile_inputs(
        src in arb_string(160),
        locale in arb_string(24),
        n in hostile_f64(),
        s in arb_string(32),
    ) {
        if let Ok(msg) = Message::parse(&src) {
            let mut args = BTreeMap::new();
            args.insert("n".to_string(), Arg::Num(n));
            args.insert("x".to_string(), Arg::Str(s));
            let formatted = msg.format(&locale, &args);
            prop_assert!(formatted.len() < 1_000_000);
        }
    }

    #[test]
    fn number_date_time_duration_and_plurals_never_panic_on_extreme_values(
        v in hostile_f64(),
        offset in any::<i32>(),
        decimals in prop::option::of(any::<u8>()),
        locale in arb_string(24),
        currency in arb_string(8),
    ) {
        let _ = format_decimal(v, decimals, true, &locale);
        let _ = format_compact(v, &locale);
        let _ = format_currency(v, &currency, &locale);
        for ds in [DateStyle::Short, DateStyle::Medium, DateStyle::Long] {
            let out = format_date(v, offset, ds, &locale);
            prop_assert!(out.len() < 1024);
        }
        for ts in [TimeStyle::Short, TimeStyle::Medium] {
            let out = format_time(v, offset, ts, &locale);
            prop_assert!(out.len() < 1024);
        }
        let dur = format_duration(v, &locale);
        prop_assert!(dur.len() < 1024);
        let _ = plural_category(&locale, v);
        let _ = ordinal_category(&locale, v);
        let avail = vec!["en".to_string(), "zh-Hans".to_string(), "ar-SA".to_string()];
        let _ = negotiate(&[locale.as_str()], &avail);
    }
}
