#![og::part(ui)]

/// How a number is written.
pub enum Notation {
    /// Every digit, grouped by thousands (12,840,000).
    grouped,
    /// CLDR compact notation in the active locale (12K, 1.2万), then scientific beyond 10^15. Explicit separators retain custom K/M/B/T notation.
    compact,
    /// Shortened as idle games do: K, M, B, T, then aa, ab, … az, ba … (1.25ab), never running out.
    letters,
    /// Mantissa and exponent past 9,999 (1.28e7).
    scientific,
    /// As scientific with the exponent a multiple of three (12.8e6).
    engineering,
}

/// How og.ui.formatNumber and the counters write a number.
#[og::desc]
pub struct NumberFormatDesc {
    /// The notation.
    pub notation: Notation,
    /// Fixed digits after the point; null uses whole grouped numbers, CLDR compact precision, or three significant digits for extended notations.
    pub decimals: Option<u32>,
    /// The value is value × 10^exponent: numbers past 1e308 (an idle game's 1.5e420 is value 1.5, exponent 420).
    pub exponent: i32,
    /// A + before positive values.
    pub sign: bool,
    /// Text before it ($).
    pub prefix: String,
    /// Text after it ( XP, %).
    pub suffix: String,
    /// Explicit custom thousands separator; null follows the active locale.
    pub group: Option<String>,
    /// Explicit custom decimal point; null follows the active locale.
    pub point: Option<String>,
}

/// A number written in a notation: grouped, compact, idle letters, scientific or engineering, with a sign, prefix and suffix and the locale's separators, and past 1e308 through its exponent. Deterministic: the same text on every host.
#[og::host(false)]
pub fn formatNumber(
    /// The number (times 10^format.exponent).
    value: f64,
    /// How to write it.
    format: NumberFormatDesc,
) -> String {
}
