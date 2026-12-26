//! Localization: one file.strings declaration per locale under content/, messages in a subset of ICU MessageFormat with CLDR plural rules, and the locale the host asks for. The active locale is the best loaded table for the request, else the base table; a key it lacks is read from its fallback table, then the base. It also sets the UI's font chain and direction.
//! Formatting writes from a CLDR subset built into the engine. A date or time is milliseconds since 1970-01-01 00:00 UTC that the game passes in: nothing reads a clock, so the same value gives the same text on every host and in a replay.
#![og::module(i18n, core(load, setLocale, locale, t, has, formatNumber))]

/// How much of a date to write (CLDR's styles; en shown).
pub enum DateStyle {
    /// `Nov 2, 2026`.
    medium,
    /// `11/2/26`.
    short,
    /// `November 2, 2026`.
    long,
    /// `Monday, November 2, 2026`.
    full,
    /// A calendar heading: `November 2026`, `2026年11月`.
    monthYear,
    /// The stand-alone month name: `November`.
    monthName,
    /// The weekday name: `Monday`.
    weekday,
    /// The abbreviated weekday: `Mon`.
    weekdayShort,
}

/// How much of a time of day to write (en shown).
pub enum TimeStyle {
    /// `3:05 PM`.
    short,
    /// `3:05:09 PM`, with seconds.
    medium,
}

/// How formatDate writes a moment.
#[og::desc]
pub struct DateFormat {
    /// How much of the date.
    pub style: DateStyle,
    /// Minutes ahead of UTC to show it in (a player's time zone, which the game passes in; 540 for Tokyo).
    pub offsetMinutes: i32,
}

/// How formatTime writes a moment.
#[og::desc]
pub struct TimeFormat {
    /// With or without seconds.
    pub style: TimeStyle,
    /// Minutes ahead of UTC to show it in.
    pub offsetMinutes: i32,
}

/// The localization state.
pub struct LocaleInfo {
    /// The locale the host or the game asked for (empty: none).
    pub requested: String,
    /// The table in use, empty until a table is loaded: in GameDesc.start it is, and is read when it is shown, not kept from there.
    pub active: String,
    /// `ltr` or `rtl`.
    pub direction: String,
    /// Every loaded table's locale.
    pub locales: List<String>,
    /// The UI's font chain, first first.
    pub fonts: List<String>,
    /// Changes when development asset refresh replaces the catalog's contents.
    pub generation: u32,
}

/// Load a cooked string table; the active locale is negotiated again. Every file.strings declaration of the project is in the bundle, imported or not, so the path may be computed (`base/strings/game.${locale}`).
///
/// A table's text draws with the font pack for its language: one the project installs (`og create --lang`, or a font-extension under content/fonts) or, for Chinese without one, the engine's chinese-simplified pack, which a TSX UI's bundle carries whole (index, word dictionary and face). A table's `fonts` names only the game's own faces.
#[og::returns(
    "Refused for a path that is not a cooked string table, or a font of its chain that is not cooked."
)]
pub fn load(
    /// The world.
    world: World,
    /// The table's canonical output ID, such as `base/strings/ja`.
    path: String,
) -> Result<LocaleInfo> {
}

/// Ask for a locale (a player's choice in settings); the active one is the best table for it.
#[og::aliases(
    "language, change language, locale, localisation, localization, Godot TranslationServer.set_locale"
)]
pub fn setLocale(
    /// The world.
    world: World,
    /// A BCP 47 tag: `ja`, `zh-CN`, `ar-EG`.
    locale: String,
) -> LocaleInfo {
}

/// The requested and active locales, the direction and the font chain.
pub fn locale(
    /// The world.
    world: World,
) -> LocaleInfo {
}

/// A key's message in the active locale, formatted with its arguments; a key no table has answers the key itself and logs one warning.
#[og::aliases(
    "translate, localised string, localized text, gettext, Godot tr, Unity LocalizedString, translation key"
)]
pub fn t(
    /// The world.
    world: World,
    /// The key, such as `menu.start`.
    key: String,
    /// The arguments: an object of strings and numbers, `{ count: 3, name: "Kai" }`.
    #[og::optional]
    args: WireValue,
) -> String {
}

/// Whether the active locale's own table has the key (not a fallback).
pub fn has(
    /// The world.
    world: World,
    /// The key.
    key: String,
) -> bool {
}

/// Decimal formatting from the engine's shared CLDR data; no host Intl dependency.
#[og::desc]
pub struct DecimalFormat {
    /// Exactly this many fractional digits (clamped to 20); null keeps up to three without trailing zeros.
    pub decimals: Option<u32>,
    /// Use the locale's digit grouping; null defaults to true.
    pub grouping: Option<bool>,
}

/// A decimal number using the active locale's grouping, separators, native digits and sign. pseudo/en-XA expands and brackets output; ar-XB also isolates it right-to-left. Pseudo requests remain active for formatting even when translations fall back to a real table.
pub fn formatNumber(
    /// The world (its active locale).
    world: World,
    /// The number.
    value: f64,
    /// Precision and grouping.
    #[og::optional]
    format: DecimalFormat,
) -> String {
}

/// A number written short in the active locale: `1.2K`, `12K`, `1.2M` (en), `1,2 Mio.` (de), `1.2万` (ja). Below the locale's first compact size (de compacts no thousands) the whole number, grouped.
pub fn formatCompact(
    /// The world (its active locale).
    world: World,
    /// The number.
    value: f64,
    /// Optional fixed fraction digits, clamped to 20; omitted uses compact precision.
    #[og::optional]
    decimals: u32,
) -> String {
}

/// An amount of money in the active locale: `$1,234.50` (en), `1.234,50 €` (de), `￥1,235` (ja), with the currency's own fraction digits (none for JPY and KRW). A code the subset lacks is written as itself.
pub fn formatCurrency(
    /// The world (its active locale).
    world: World,
    /// The amount, in the currency's whole units (dollars, not cents).
    amount: f64,
    /// An ISO 4217 code: `USD`, `EUR`, `JPY`.
    currency: String,
) -> String {
}

/// A date in the active locale, in the style asked for: `Nov 2, 2026` (en), `02.11.2026` (de).
pub fn formatDate(
    /// The world (its active locale).
    world: World,
    /// Milliseconds since 1970-01-01 00:00 UTC, as og.platform.now and PlatformResult.time; fractions of a second are dropped.
    timeMs: f64,
    /// The style and offset (medium, UTC).
    #[og::optional]
    format: DateFormat,
) -> String {
}

/// A time of day in the active locale: `3:05 PM` (en), `15:05` (de).
#[og::aliases("time of day format, 12 hour clock, 24 hour clock")]
pub fn formatTime(
    /// The world (its active locale).
    world: World,
    /// Milliseconds since 1970-01-01 00:00 UTC, as og.platform.now and PlatformResult.time; fractions of a second are dropped.
    timeMs: f64,
    /// The style and offset (short, UTC).
    #[og::optional]
    format: TimeFormat,
) -> String {
}

/// How a duration is displayed.
pub enum DurationStyle {
    /// Clock face: `1:02:03`, whole seconds rounded down.
    clock,
    /// Narrow largest-unit label: `2h`, `3m`, rounded up; under a minute, whole seconds.
    short,
    /// Stopwatch or lap time, truncated to hundredths: `1:05.42`.
    stopwatch,
}

/// A length of time in the locale's digits. Use `stopwatch` for lap times, `short` for cooldowns or the default clock for whole seconds.
#[og::aliases("lap time, race timer, stopwatch, cooldown timer")]
pub fn formatDuration(
    /// The world (its active locale).
    world: World,
    /// The length in seconds; negative is written with a minus.
    seconds: f64,
    /// Clock face (default), stopwatch or a narrow cooldown label.
    #[og::optional]
    style: DurationStyle,
) -> String {
}
