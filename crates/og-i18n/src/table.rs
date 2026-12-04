//! Native string tables (one per locale) and the catalog a
//! game's tables make: the active locale, its fallback chain, `t`, and the
//! cook's check that every locale has every key with the same arguments.

use crate::locale::{Direction, canonical, direction_of_locale, language, negotiate};
use crate::message::{Arg, Message};
use std::collections::{BTreeMap, BTreeSet};

/// One locale's strings.
#[derive(Clone, Debug, PartialEq)]
pub struct StringTable {
    /// The locale, canonical (`zh-CN`, `ja`, `ar`).
    pub locale: String,
    /// The table to read a missing key from (default: the base table).
    pub fallback: Option<String>,
    /// The table every other must match (the `base true` one, else `en`, else the first).
    pub base: bool,
    pub direction: Direction,
    /// This locale's font chain (asset paths), first first.
    pub fonts: Vec<String>,
    /// Key → (source text, parsed message), sorted by key.
    pub entries: BTreeMap<String, (String, Message)>,
}

impl StringTable {
    /// Build a locale table from native values; compile only the ICU messages.
    pub fn new(
        locale: String,
        fallback: Option<String>,
        base: bool,
        direction: Option<Direction>,
        fonts: Vec<String>,
        entries: BTreeMap<String, String>,
    ) -> Result<Self, String> {
        let tag = |s: &str| {
            if s.trim().is_empty()
                || !s
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))
            {
                return Err(format!("invalid locale tag '{s}'"));
            }
            let canonical = canonical(s);
            if canonical.is_empty() {
                return Err(format!("invalid locale tag '{s}'"));
            }
            Ok(canonical)
        };
        let locale = tag(&locale)?;
        Ok(Self {
            direction: direction.unwrap_or_else(|| direction_of_locale(&locale)),
            locale,
            fallback: fallback.as_deref().map(tag).transpose()?,
            base,
            fonts,
            entries: entries
                .into_iter()
                .map(|(key, source)| {
                    let message = Message::parse(&source).map_err(|e| format!("'{key}': {e}"))?;
                    Ok((key, (source, message)))
                })
                .collect::<Result<_, String>>()?,
        })
    }
}

/// A key a locale lacks, or whose message takes other arguments than the base's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MissingKey {
    pub locale: String,
    pub key: String,
    /// `missing`, `arguments` (they differ from the base's) or `extra` (not in the base).
    pub problem: &'static str,
    pub detail: String,
}

/// The base table of a project's tables: the one marked `base`, else `en`,
/// else the first (what the others are checked against).
pub fn base_table(tables: &[StringTable]) -> Option<&StringTable> {
    base_of(tables)
}

fn base_of(tables: &[StringTable]) -> Option<&StringTable> {
    base_in(tables.iter())
}

/// [`base_of`] over borrowed tables (the catalog's, without copying them).
fn base_in<'a, I>(tables: I) -> Option<&'a StringTable>
where
    I: Iterator<Item = &'a StringTable> + Clone,
{
    let mut all = tables.clone();
    tables
        .clone()
        .find(|t| t.base)
        .or_else(|| tables.clone().find(|t| t.locale == "en"))
        .or_else(|| all.next())
}

/// A project's tables one per locale: the files of one locale (a game's
/// `shell.zh` and `kit.zh`) are fragments of its table, merged in the
/// order given (a later fragment's entry wins), the locale first seen first.
pub fn merge_locales<'a>(fragments: impl IntoIterator<Item = &'a StringTable>) -> Vec<StringTable> {
    let mut out: Vec<StringTable> = Vec::new();
    for f in fragments {
        match out.iter_mut().find(|t| t.locale == f.locale) {
            Some(t) => {
                t.base |= f.base;
                if f.fallback.is_some() {
                    t.fallback.clone_from(&f.fallback);
                }
                t.entries.extend(f.entries.clone());
            }
            None => out.push(f.clone()),
        }
    }
    out
}

/// Every key the base table has that another lacks (or takes other
/// arguments for), and every key another has that the base lacks: one
/// table per locale ([`merge_locales`]).
pub fn check_tables(tables: &[StringTable]) -> Vec<MissingKey> {
    let Some(base) = base_of(tables) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for t in tables.iter().filter(|t| t.locale != base.locale) {
        for (key, (_, m)) in &base.entries {
            match t.entries.get(key) {
                None => out.push(MissingKey {
                    locale: t.locale.clone(),
                    key: key.clone(),
                    problem: "missing",
                    detail: format!("{} has it", base.locale),
                }),
                Some((_, tm)) if tm.arguments() != m.arguments() => out.push(MissingKey {
                    locale: t.locale.clone(),
                    key: key.clone(),
                    problem: "arguments",
                    detail: format!(
                        "{} takes {{{}}}, {} {{{}}}",
                        t.locale,
                        tm.arguments().join("}, {"),
                        base.locale,
                        m.arguments().join("}, {")
                    ),
                }),
                _ => {}
            }
        }
        for key in t.entries.keys().filter(|k| !base.entries.contains_key(*k)) {
            out.push(MissingKey {
                locale: t.locale.clone(),
                key: key.clone(),
                problem: "extra",
                detail: format!("{} does not have it", base.locale),
            });
        }
    }
    out
}

/// A game's tables and the active locale.
#[derive(Clone, Debug, Default)]
pub struct Catalog {
    tables: BTreeMap<String, StringTable>,
    authored: BTreeMap<String, BTreeMap<String, (String, Message)>>,
    active: Option<String>,
    requested: Vec<String>,
    /// Locales only the engine's own UI tables made (`@ui/...`): they
    /// translate the built-in components and are no language of the game,
    /// so the active locale is chosen among the game's own.
    ui: BTreeSet<String>,
}

impl Catalog {
    /// Adds (or replaces) a locale's table; the active locale is
    /// renegotiated against the request.
    pub fn insert(&mut self, table: StringTable) {
        self.ui.remove(&table.locale);
        self.tables.insert(table.locale.clone(), table);
        self.renegotiate();
    }

    /// Adds authored base strings without replacing a locale's fonts or translations.
    pub fn extend_base(
        &mut self,
        locale: &str,
        strings: &BTreeMap<String, String>,
    ) -> Result<(), String> {
        self.extend(locale, strings, true)
    }

    /// Adds authored strings of a translation (the engine's own UI in
    /// another locale than its base): as [`Catalog::extend_base`], but a
    /// locale it makes is not a base, so the game's base stays the one
    /// every other table falls back to, and a game's table of the locale
    /// keeps its own entries over these.
    pub fn extend_translation(
        &mut self,
        locale: &str,
        strings: &BTreeMap<String, String>,
    ) -> Result<(), String> {
        self.extend(locale, strings, false)
    }

    /// Adds the strings of one of the engine's own UI tables (`@ui/...`):
    /// a built-in component's text in `locale`. It is never the game's
    /// base and makes no locale the game is played in; the active locale's
    /// language, then English, answer a built-in key the game's tables lack.
    pub fn extend_ui(
        &mut self,
        locale: &str,
        strings: &BTreeMap<String, String>,
    ) -> Result<(), String> {
        let locale = canonical(locale);
        let ui = !self.tables.contains_key(&locale) || self.ui.contains(&locale);
        self.extend(&locale, strings, false)?;
        if ui {
            self.ui.insert(locale);
            self.renegotiate();
        }
        Ok(())
    }

    fn extend(
        &mut self,
        locale: &str,
        strings: &BTreeMap<String, String>,
        base: bool,
    ) -> Result<(), String> {
        let locale = canonical(locale);
        // The game's own strings make the locale one of the game's.
        self.ui.remove(&locale);
        let entries: BTreeMap<_, _> = strings
            .iter()
            .map(|(key, text)| {
                Message::parse(text)
                    .map(|message| (key.clone(), (text.clone(), message)))
                    .map_err(|e| format!("{key}: {e}"))
            })
            .collect::<Result<_, _>>()?;
        self.authored
            .entry(locale.clone())
            .or_default()
            .extend(entries);
        self.tables
            .entry(locale.clone())
            .or_insert_with(|| StringTable {
                locale: locale.clone(),
                fallback: None,
                base,
                direction: direction_of_locale(&locale),
                fonts: Vec::new(),
                entries: BTreeMap::new(),
            });
        self.renegotiate();
        Ok(())
    }

    pub fn locales(&self) -> Vec<String> {
        self.tables.keys().cloned().collect()
    }

    /// Asks for a locale (or a list, best first: the player's languages);
    /// the active one is the best table for it, or the base table.
    pub fn request(&mut self, locales: &[&str]) {
        self.requested = locales.iter().map(|l| canonical(l)).collect();
        self.renegotiate();
    }

    /// The game's locales: every table's but those only the engine's UI
    /// made (all of them when the game has none of its own).
    fn game_locales(&self) -> Vec<String> {
        let own: Vec<String> = self
            .tables
            .keys()
            .filter(|l| !self.ui.contains(*l))
            .cloned()
            .collect();
        if own.is_empty() { self.locales() } else { own }
    }

    /// The game's base table: the one marked base, else its English, else
    /// its first; the engine UI's tables only when the game has none.
    fn base(&self) -> Option<&StringTable> {
        base_in(
            self.tables
                .values()
                .filter(|t| !self.ui.contains(&t.locale)),
        )
        .or_else(|| base_in(self.tables.values()))
    }

    fn renegotiate(&mut self) {
        let available = self.game_locales();
        let req: Vec<&str> = self.requested.iter().map(String::as_str).collect();
        self.active = negotiate(&req, &available)
            .map(str::to_string)
            .or_else(|| self.base().map(|b| b.locale.clone()));
    }

    /// The active locale (`None` without tables).
    pub fn active(&self) -> Option<&StringTable> {
        self.tables.get(self.active.as_ref()?)
    }

    /// The locale requested first (what the host said), canonical.
    pub fn requested(&self) -> Option<&str> {
        self.requested.first().map(String::as_str)
    }

    /// The tables a key is looked up in: the active, its fallback, the base.
    fn chain(&self) -> Vec<&StringTable> {
        let mut out: Vec<&StringTable> = Vec::new();
        let mut next = self.active.as_deref();
        while let Some(l) = next {
            if out.iter().any(|t| t.locale == l) {
                break;
            }
            let Some(t) = self.tables.get(l) else { break };
            out.push(t);
            next = t.fallback.as_deref();
        }
        // A built-in component's key the game's tables lack: the engine UI's
        // table of the active language (zh-CN for a game in zh), then its
        // English. Before the base: the engine's English joins a game's own
        // English table, which would otherwise answer a game in zh.
        if let Some(active) = self.active.as_deref() {
            let lang = language(active);
            let ui = |t: &&StringTable| self.ui.contains(&t.locale);
            let pick = self
                .tables
                .values()
                .filter(ui)
                .find(|t| language(&t.locale) == lang)
                .or_else(|| self.tables.values().filter(ui).find(|t| t.locale == "en"));
            if let Some(t) = pick
                && !out.iter().any(|o| o.locale == t.locale)
            {
                out.push(t);
            }
        }
        // The base table, borrowed: copying every table on each lookup was
        // most of a tick's og.i18n.t (perf-games, kestrel-stair).
        if let Some(b) = self.base()
            && !out.iter().any(|t| t.locale == b.locale)
        {
            out.push(b);
        }
        out
    }

    fn entry(&self, key: &str) -> Option<(&str, &(String, Message))> {
        for t in self.chain() {
            if let Some(entry) = t
                .entries
                .get(key)
                .or_else(|| self.authored.get(&t.locale)?.get(key))
            {
                return Some((&t.locale, entry));
            }
        }
        None
    }

    /// The unformatted message source, through the same locale fallback
    /// chain as `t`. A document supplies its arguments after this lookup.
    pub fn source(&self, key: &str) -> Option<&str> {
        self.entry(key).map(|(_, (source, _))| source.as_str())
    }

    /// The message for `key` in the active locale (through the fallback
    /// chain), formatted; `None` when no table has it.
    pub fn t(&self, key: &str, args: &BTreeMap<String, Arg>) -> Option<String> {
        let (locale, (_, message)) = self.entry(key)?;
        Some(message.format(locale, args))
    }

    /// Whether the active locale itself (not a fallback) has `key`.
    pub fn has(&self, key: &str) -> bool {
        self.active().is_some_and(|t| {
            t.entries.contains_key(key)
                || self
                    .authored
                    .get(&t.locale)
                    .is_some_and(|a| a.contains_key(key))
        })
    }

    /// The active direction (left to right without tables).
    pub fn direction(&self) -> Direction {
        if self
            .requested()
            .is_some_and(|tag| canonical(tag) == "ar-XB")
        {
            return Direction::Rtl;
        }
        self.active().map_or(Direction::Ltr, |t| t.direction)
    }
}
