//! A host's localization with no engine around it: the catalog its string
//! tables build, the locale asked for, and what `t`, a label and the
//! formatters read of them. og-runtime keeps one an engine, beside the
//! fonts it applies; a page drawing the UI alone (og-ui-preview) keeps one
//! as well, so a component's `t()` answers the same on both.

use crate::segmenter::SegmenterRegistry;
use crate::{Arg, Catalog, StringTable};
use std::collections::BTreeMap;
use std::sync::Arc;

/// What authored strings are to the catalog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Authored {
    /// The game's base language.
    Base,
    /// A translation of it: a component's table of another locale.
    Translation,
    /// The engine's own UI (`@ui/...`): no language of the game.
    Ui,
}

impl Authored {
    /// What a UI's string table `id` is: the engine's own (`@ui/...`) are
    /// no language of the game; of the game's, English is the base and a
    /// table of another locale is a translation of it, unless it says
    /// `base true`.
    pub fn of(id: &str, table: &StringTable) -> Authored {
        if id.starts_with("@ui/") {
            Authored::Ui
        } else if table.base
            || table
                .locale
                .split(['-', '_'])
                .next()
                .is_some_and(|l| l.eq_ignore_ascii_case("en"))
        {
            Authored::Base
        } else {
            Authored::Translation
        }
    }
}

#[derive(Clone, Debug)]
pub struct Localization {
    pub catalog: Catalog,
    /// Counts the catalog's rebuilds (`LocaleInfo.generation`).
    pub generation: u32,
    /// Instance-owned segmentation and hyphenation dictionaries (zero `Box::leak`).
    pub segmenters: Arc<SegmenterRegistry>,
}

impl Default for Localization {
    fn default() -> Self {
        Self {
            catalog: Catalog::default(),
            generation: 0,
            segmenters: SegmenterRegistry::new(),
        }
    }
}

impl Localization {
    /// Authored strings of `locale` into the catalog, as `kind` says.
    /// Whether the active locale moved (its fonts and direction apply
    /// again); not when none was active before.
    pub fn author(
        &mut self,
        locale: &str,
        strings: &BTreeMap<String, String>,
        kind: Authored,
    ) -> Result<bool, String> {
        let before = self.catalog.active().map(|t| t.locale.clone());
        match kind {
            Authored::Base => self.catalog.extend_base(locale, strings)?,
            Authored::Translation => self.catalog.extend_translation(locale, strings)?,
            Authored::Ui => self.catalog.extend_ui(locale, strings)?,
        }
        Ok(before.is_some() && self.catalog.active().map(|t| &t.locale) != before.as_ref())
    }

    /// A UI's string table `id` as authored strings of its locale, beside
    /// the game's tables: a game's table of the same locale keeps its own
    /// entries ([`Authored::of`]). Whether the active locale moved.
    pub fn component_table(&mut self, id: &str, table: StringTable) -> Result<bool, String> {
        let kind = Authored::of(id, &table);
        let strings = table
            .entries
            .into_iter()
            .map(|(key, (text, _))| (key, text))
            .collect();
        self.author(&table.locale, &strings, kind)
    }

    /// The locale formatters read: a pseudo-locale asked for, else the
    /// active table's, else the one asked for; empty with neither.
    pub fn tag(&self) -> String {
        if let Some(requested) = self.catalog.requested()
            && crate::is_pseudo_locale(requested)
        {
            return requested.to_string();
        }
        self.catalog
            .active()
            .map(|t| t.locale.clone())
            .or_else(|| self.catalog.requested().map(str::to_string))
            .unwrap_or_default()
    }

    /// The full formatting locale for documents (`en` with none); plural
    /// rules derive their language themselves, while Chinese scripts and
    /// pseudo tags must survive.
    pub fn language(&self) -> String {
        let locale = self.tag();
        if locale.is_empty() {
            "en".into()
        } else {
            locale
        }
    }

    /// `text` as shown: the pseudo-locale lengthens it (and isolates RTL for `ar-XB`).
    pub fn shown(&self, text: String) -> String {
        let tag = self.tag();
        if crate::is_pseudo_locale(&tag) {
            crate::pseudo_text_for(&text, &tag)
        } else {
            text
        }
    }

    /// `key` translated with `args`, as shown; `None` where no table has it.
    pub fn t(&self, key: &str, args: &BTreeMap<String, Arg>) -> Option<String> {
        self.catalog.t(key, args).map(|text| self.shown(text))
    }

    /// A label written either as a key or as the text itself (a flow
    /// node's `og-flow-title`): its translation when a table has it, else
    /// the text as written.
    pub fn label(&self, text: &str) -> String {
        let found = self.catalog.t(text, &BTreeMap::new());
        self.shown(found.unwrap_or_else(|| text.to_string()))
    }
}
