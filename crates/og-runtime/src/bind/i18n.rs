//! The IDL's `i18n` module over og-i18n: an engine's string tables (loaded
//! from the bundle), the locale the host asked for, `t`, and the UI's font
//! chain and direction for the active locale.

use crate::engine::{Engine, engine};
use crate::host::wire::LocaleInfo;
use og_i18n::{Authored, BundleFontPacks, BundleStrings, Catalog, Localization, StringTable};
use serde_json::json;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(crate) struct State {
    /// The catalog and what `t` and the formatters read of it.
    l: Localization,
    tables: BTreeSet<String>,
    components: BTreeSet<String>,
    base: BTreeMap<String, BTreeMap<String, String>>,
    /// Font paths of the active chain, as last applied to the UI.
    fonts: Vec<String>,
    warned: BTreeSet<String>,
    /// The bundle's font packs (docs/ui.md §3.4), read once it is open
    /// (`None`: not yet).
    packs: Option<Vec<og_i18n::FontPack>>,
    /// Packs loaded beyond the locale's own: a frame drew a character only
    /// they cover. Kept across locale changes.
    loaded: Vec<String>,
    /// Pack faces of the chain still being fetched (the web reads a pack's
    /// faces on demand, not at boot): the chain is applied again as they land.
    pending: Vec<String>,
    /// The style pack's faces still being fetched, likewise.
    styling: Vec<String>,
    /// The packs' ICU word dictionaries still being fetched, by dictionary
    /// and output id (the web reads them after the boot): each is installed
    /// as it lands, and text is laid out again with it.
    words: Vec<(String, String)>,
    /// The characters the last UI frame drew that no loaded face has:
    /// while one is left and a face is pending, the first frame waits
    /// ([`fonts_pending`]).
    missed: Vec<char>,
}

/// og.i18n on one engine: its string tables, the active locale and its
/// fonts.
pub(crate) type ModuleState = RefCell<State>;

fn with<T>(engine: u32, f: impl FnOnce(&mut State) -> T) -> T {
    match crate::engine::engine(engine) {
        Ok(eng) => f(&mut eng.modules.i18n.borrow_mut()),
        // An engine that is gone, or not made yet, has none: a fresh one.
        Err(_) => f(&mut State::default()),
    }
}

/// Adds a document's or a dialogue's authored strings to the base table.
/// The base table can take over from a loaded translation (a game that
/// loaded its `ar` table before its first document, with no locale asked
/// for, had `ar` active until the documents' English base arrived), so the
/// UI then takes the active locale's fonts and direction again. Without a
/// table before, nothing was applied and nothing is.
pub(crate) fn base_strings(
    eng: &Engine,
    locale: &str,
    strings: &BTreeMap<String, String>,
) -> Result<(), String> {
    with(eng.id, |s| {
        s.base
            .entry(locale.to_string())
            .or_default()
            .extend(strings.clone());
    });
    authored(eng, locale, strings, Authored::Base)
}

/// Authored strings of `locale` into the catalog, as `kind` says.
fn authored(
    eng: &Engine,
    locale: &str,
    strings: &BTreeMap<String, String>,
    kind: Authored,
) -> Result<(), String> {
    if with(eng.id, |s| s.l.author(locale, strings, kind))? {
        apply(eng)?;
    }
    Ok(())
}

/// The cooked string table `id` of the engine's bundle.
pub(crate) fn read_table(eng: &Engine, id: &str) -> Result<StringTable, String> {
    let assets = eng.assets.borrow();
    let (bytes, bundle) = assets.blob(id)?;
    bundle.strings(id, bytes.bytes()).map_err(|e| e.to_string())
}

/// A UI's string table `id` as authored strings of its locale
/// ([`Localization::component_table`]).
fn add_base(eng: &Engine, id: &str, table: StringTable) -> Result<(), String> {
    if with(eng.id, |s| s.l.component_table(id, table))? {
        apply(eng)?;
    }
    Ok(())
}

/// The string tables a world's TSX components import (op 12 of the UI's
/// batches), registered as base strings; one that does not read is a
/// warning, as a missing key is.
pub(crate) fn component_tables(eng: &Engine, ids: Vec<String>) {
    for id in ids {
        with(eng.id, |s| {
            s.components.insert(id.clone());
        });
        if let Err(e) = read_table(eng, &id).and_then(|t| add_base(eng, &id, t)) {
            note(eng.id, format!("og.ui: the string table {id}: {e}"));
        }
    }
}

/// Rebuild from current table blobs, rather than extending stale keys forever.
pub(crate) fn refresh(eng: &Engine) -> Result<(), String> {
    let (tables, components, requested, base) = with(eng.id, |s| {
        (
            s.tables.clone(),
            s.components.clone(),
            s.l.catalog.requested().map(str::to_owned),
            s.base.clone(),
        )
    });
    let loaded = tables
        .iter()
        .map(|id| read_table(eng, id))
        .collect::<Result<Vec<_>, _>>()?;
    let authored = components
        .iter()
        .map(|id| Ok((id.clone(), read_table(eng, id)?)))
        .collect::<Result<Vec<_>, String>>()?;
    let mut catalog = Catalog::default();
    for table in loaded {
        catalog.insert(table);
    }
    for (locale, strings) in &base {
        catalog.extend_base(locale, strings)?;
    }
    if let Some(requested) = requested {
        catalog.request(&[&requested]);
    }
    with(eng.id, |s| {
        s.l.catalog = catalog;
        s.packs = None;
        s.warned.clear();
        s.l.generation = s.l.generation.wrapping_add(1);
    });
    for (id, table) in authored {
        add_base(eng, &id, table)?;
    }
    apply(eng)
}

fn info(engine: u32) -> LocaleInfo {
    with(engine, |s| og_ui::wire::locale_info(&s.l, s.fonts.clone()))
}

/// The full formatting locale for documents ([`Localization::language`]).
pub(crate) fn language(engine: u32) -> String {
    with(engine, |s| s.l.language())
}

/// The active locale writes right to left (og.ui.frameDirection).
pub(crate) fn rtl(engine: u32) -> bool {
    direction(engine) == og_i18n::Direction::Rtl
}

/// The active locale's writing direction, which text without a direction
/// of its own takes.
pub(crate) fn direction(engine: u32) -> og_i18n::Direction {
    with(engine, |s| s.l.catalog.direction())
}

/// The host's locale at creation (`og run --locale`, the browser's language).
pub(crate) fn request(eng: &Engine, locale: &str) {
    if !locale.trim().is_empty() {
        eng.modules.i18n.borrow_mut().l.catalog.request(&[locale]);
    }
}

/// Applies the active locale to the UI: its fonts first, then the other
/// tables', each loaded from the bundle; and its direction.
pub(crate) fn apply(eng: &Engine) -> Result<(), String> {
    let locale = language(eng.id);
    let (paths, _) = with(eng.id, |s| {
        let mut paths: Vec<String> =
            s.l.catalog
                .active()
                .map(|t| t.fonts.clone())
                .unwrap_or_default();
        // The locale's own font pack after the table's own fonts, then the
        // packs a frame needed; no game code names them.
        let packs = s.packs.as_deref().unwrap_or_default();
        let own = og_i18n::font_pack::for_locale(packs, &locale).map(|p| p.name.clone());
        for name in own.iter().chain(&s.loaded) {
            for p in packs.iter().filter(|p| &p.name == name) {
                for f in &p.faces {
                    if !paths.contains(f) {
                        paths.push(f.clone());
                    }
                }
            }
        }
        for t in s.l.catalog.tables() {
            for f in &t.fonts {
                if !paths.contains(f) {
                    paths.push(f.clone());
                }
            }
        }
        (paths, s.l.catalog.direction())
    });
    // The same fonts for TSX text (present::faces): the default faces
    // whenever the bundle has them, then the locale's in order, so a family
    // no file backs and a character no family has still draw.
    let mut faces = Vec::with_capacity(paths.len() + 3);
    let mut pending = Vec::new();
    let mut drawn = Vec::with_capacity(paths.len() + 3);
    for p in &paths {
        let id = og_bundle::runtime::asset_id(p);
        if eng.assets.borrow().pending(id) {
            pending.push(p.clone());
            continue;
        }
        drawn.push(p.clone());
        let i = crate::world::assets::load_font(eng, p).map_err(|e| format!("font '{p}': {e}"))?;
        faces.push(i);
    }
    // The default faces lead, in their order, right behind the pack's
    // faces and before the locale's: a character a pack face lacks (→ in
    // Fredoka) takes a default face, as a browser takes its default font.
    let unfonted = eng.state.borrow().ui_desc.font.is_none();
    let mut lead = Vec::new();
    for &default in og_ui::pack::DEFAULT_FONT_ASSETS {
        let bundled = eng
            .assets
            .borrow()
            .bundle_for(default)
            .is_ok_and(|(bundle, _)| bundle.output(default).is_ok());
        if !bundled {
            continue;
        }
        if eng
            .assets
            .borrow()
            .pending(og_bundle::runtime::asset_id(default))
        {
            if !pending.iter().any(|p| p == default) {
                pending.push(default.to_string());
            }
            continue;
        }
        lead.push(
            crate::world::assets::load_font(eng, default)
                .map_err(|e| format!("font '{default}': {e}"))?,
        );
        if unfonted {
            drawn.insert(lead.len() - 1, default.to_string());
        }
    }
    faces.splice(0..0, lead);
    // The style pack's files, in its order, by the same rule: one still
    // being fetched joins when it lands, and text draws from the next
    // face meanwhile.
    let (mut style, mut styling) = (Vec::new(), Vec::new());
    for p in crate::present::faces::style_files(eng) {
        if eng
            .assets
            .borrow()
            .pending(og_bundle::runtime::asset_id(&p))
        {
            styling.push(p);
            continue;
        }
        style.push(
            crate::world::assets::load_font(eng, &p).map_err(|e| format!("font '{p}': {e}"))?,
        );
    }
    with(eng.id, |s| {
        s.fonts = drawn;
        s.pending = pending;
        s.styling = styling;
    });
    crate::present::faces::configure(eng, &style, &faces);
    Ok(())
}

/// Reads the bundle's font packs once it is open and applies the locale's
/// chain with them: the first UI frame of a game with packs installed
/// draws in them with no call of its own. Cheap after the first time.
pub(crate) fn ensure_packs(eng: &Engine) {
    install_words(eng);
    if let Some(waiting) = with(eng.id, |s| {
        s.packs.as_ref().map(|_| {
            s.pending
                .iter()
                .chain(&s.styling)
                .cloned()
                .collect::<Vec<_>>()
        })
    }) {
        // A pack face fetched since: the chain takes it.
        let landed = {
            let assets = eng.assets.borrow();
            waiting
                .iter()
                .any(|p| !assets.pending(og_bundle::runtime::asset_id(p)))
        };
        if landed {
            if let Err(e) = apply(eng) {
                note(eng.id, format!("font packs: {e}"));
            }
            // Behind the play gate no tick lays the frame out again: what
            // the landed faces draw is no longer missing, the rest still is
            // (a Latin face landing first did not release a frame that
            // still lacked its Han).
            let missed = with(eng.id, |s| std::mem::take(&mut s.missed));
            let left: Vec<char> = {
                let rs = eng.render.borrow();
                missed
                    .into_iter()
                    .filter(|&c| !rs.ui_faces.draws(c))
                    .collect()
            };
            with(eng.id, |s| s.missed = left);
        }
        return;
    }
    let packs = {
        let assets = eng.assets.borrow();
        let Some(i) = assets.default_bundle else {
            return;
        };
        if assets.entries[i].status != crate::world::assets::Status::Ready {
            return;
        }
        let ids: Vec<String> = match &assets.entries[i].payload {
            crate::world::assets::Payload::Bundle { bundle, .. } => bundle
                .manifest()
                .assets
                .iter()
                .filter(|a| a.kind == "font-pack")
                .flat_map(|a| &a.outputs)
                .filter(|o| o.ty == "og.FontPack")
                .map(|o| o.id.clone())
                .collect(),
            _ => Vec::new(),
        };
        let mut packs = Vec::new();
        let mut dictionaries = Vec::new();
        let mut words = Vec::new();
        for id in &ids {
            let read = assets.blob(id).and_then(|(bytes, bundle)| {
                let font = bundle
                    .font_pack(id, bytes.bytes())
                    .map_err(|e| e.to_string())?;
                let hyphenation = bundle
                    .font_pack_hyphenation(id, bytes.bytes())
                    .map_err(|e| e.to_string())?;
                Ok((font, hyphenation))
            });
            match read {
                Ok((p, h)) => {
                    words.extend(
                        p.segmentation
                            .iter()
                            .map(|d| (d.clone(), og_i18n::font_pack::word_dictionary_id(id, d))),
                    );
                    packs.push(p);
                    dictionaries.extend(h);
                }
                Err(e) => note(eng.id, format!("font pack {id}: {e}")),
            }
        }
        (packs, dictionaries, words)
    };
    let (packs, dictionaries, words) = packs;
    // The hyphenation dictionaries the cook shipped for the game's
    // locales: install in both the engine-scoped registry and the default bridge.
    let segs = with(eng.id, |s| std::sync::Arc::clone(&s.l.segmenters));
    for (language, bytes) in dictionaries {
        let shared: std::sync::Arc<[u8]> = bytes.into();
        segs.install_hyphenation(&language, std::sync::Arc::clone(&shared));
        og_i18n::hyphenation::install(&language, shared);
    }
    with(eng.id, |s| {
        s.packs = Some(packs);
        s.words = words;
    });
    // The word dictionaries are their own outputs, which the web fetches
    // after the boot: until one lands its scripts break by the rules alone.
    install_words(eng);
    if let Err(e) = apply(eng) {
        note(eng.id, format!("font packs: {e}"));
    }
}

/// Installs each word dictionary of the packs ([`State::words`]) that has
/// landed; one still being fetched stays for a later call. Installing one
/// moves every font collection's revision, so the text laid out before
/// is laid out again with it (`og_text::text::add_segmentation`).
fn install_words(eng: &Engine) {
    let waiting = with(eng.id, |s| std::mem::take(&mut s.words));
    if waiting.is_empty() {
        return;
    }
    let mut left = Vec::new();
    for (attribute, id) in waiting {
        let assets = eng.assets.borrow();
        if assets.pending(&id) {
            left.push((attribute, id));
            continue;
        }
        let added = assets.blob(&id).and_then(|(bytes, bundle)| {
            let data = bundle
                .word_dictionary(&id, bytes.bytes())
                .map_err(|e| e.to_string())?;
            og_text::text::add_segmentation(&attribute, data)
        });
        if let Err(e) = added {
            note(eng.id, format!("font pack {id}: {e}"));
        }
    }
    with(eng.id, |s| s.words = left);
}

/// Of the characters a frame drew that their faces lack, those an
/// installed pack not yet in the chain covers load that pack (the
/// locale's CJK forms first) and are answered as drawn from next frame;
/// the rest are returned, still missing.
pub(crate) fn resolve_missing(eng: &Engine, mut missing: Vec<char>) -> Vec<char> {
    // Only the active style can supply a fallback. Its tiny cmap metadata
    // is resident with the layer; the face's bytes are not requested until
    // a character actually needs them.
    let style = eng
        .state
        .borrow()
        .ui_desc
        .style
        .and_then(|h| crate::world::assets::index_of(h as f64));
    let mut style_added = false;
    if let Some(i) = style {
        let mut assets = eng.assets.borrow_mut();
        if let Some(style) = assets.styles.get_mut(i) {
            let mut fresh = BTreeSet::new();
            missing.retain(|c| {
                if let Some(font) = style.fallback_fonts.iter().find(|f| {
                    !style.files.contains(&f.id)
                        && f.coverage.iter().any(|r| r.contains(&(*c as u32)))
                }) {
                    fresh.insert(font.id.clone());
                    return false;
                }
                true
            });
            style_added = !fresh.is_empty();
            style.files.extend(fresh);
        }
    }
    if style_added && let Err(e) = apply(eng) {
        note(eng.id, format!("style fonts: {e}"));
    }
    let locale = language(eng.id);
    let (out, added) = with(eng.id, |s| {
        let Some(packs) = s.packs.as_deref().filter(|p| !p.is_empty()) else {
            return (missing, false);
        };
        let own = og_i18n::font_pack::for_locale(packs, &locale).map(|p| p.name.clone());
        let order = og_i18n::font_pack::fallback_order(packs, &locale);
        // Packs this frame loads: their characters draw from the next one.
        let mut fresh: Vec<String> = Vec::new();
        let mut left = Vec::new();
        for c in missing {
            // Only a pack not yet in the chain answers it; one already in
            // it lacks the outline after all (a cmap entry, no glyph).
            let pack = order
                .iter()
                .map(|&i| &packs[i])
                .filter(|p| Some(&p.name) != own.as_ref())
                .find(|p| p.covers(c));
            match pack {
                Some(p) if !s.loaded.contains(&p.name) => {
                    s.loaded.push(p.name.clone());
                    fresh.push(p.name.clone());
                }
                Some(p) if fresh.contains(&p.name) => {}
                _ => left.push(c),
            }
        }
        (left, !fresh.is_empty())
    });
    if added && let Err(e) = apply(eng) {
        note(eng.id, format!("font packs: {e}"));
    }
    out
}

/// [`resolve_missing`] for characters no face of the TSX UI's collection
/// draws: what is left when the packs that cover the others load.
pub(crate) fn resolve_missing_chars(eng: &Engine, missing: Vec<char>) -> Vec<char> {
    let left = resolve_missing(eng, missing);
    // A face still being fetched may have the rest: none is missing yet.
    if with(eng.id, |s| !s.pending.is_empty() || !s.styling.is_empty()) {
        return Vec::new();
    }
    left
}

/// Whether the locale's chain still waits for a font-pack face being
/// fetched (the web reads them after the boot; never on native).
pub(crate) fn faces_pending(eng: &Engine) -> bool {
    ensure_packs(eng);
    with(eng.id, |s| !s.pending.is_empty())
}

/// The characters the UI frame just laid out has that no loaded face draws.
pub(crate) fn frame_missed(eng: &Engine, missed: &[char]) {
    // A frame that laid nothing out again reports none: the set stands
    // until a frame finds others or a landed face draws them (ensure_packs).
    if !missed.is_empty() {
        with(eng.id, |s| s.missed = missed.to_vec());
    }
}

/// Faces and glyphs every engine's frame still waits for: the web Worker
/// draws the first frame again until none is left, so a boot never shows
/// text missing while its face is fetched. A face being fetched counts
/// only while the frame lacks a character: a frame its loaded faces draw
/// whole does not wait for the rest.
pub fn fonts_pending() -> u32 {
    let engines = crate::engine::engine_ids();
    // A face that landed since the last tick joins the chain now: behind the
    // play gate no tick runs (the UI's end calls ensure_packs), so counting
    // it as pending held the first frame, and with it the gate, for good.
    for &id in &engines {
        if let Ok(eng) = engine(id) {
            ensure_packs(&eng);
        }
    }
    let faces: u32 = engines
        .iter()
        .map(|&id| {
            with(id, |s| {
                if !s.missed.is_empty() {
                    (s.pending.len() + s.styling.len()) as u32
                } else {
                    0
                }
            })
        })
        .sum();
    faces
}

pub fn og_i18n_load(world: u32, path: String) -> Result<crate::host::wire::LocaleInfo, String> {
    (|| -> Result<LocaleInfo, String> {
        let eng = engine(world)?;
        let id = og_bundle::runtime::asset_id(&path).to_string();
        let table = {
            let assets = eng.assets.borrow();
            let (bytes, bundle) = assets.blob(&id)?;
            bundle
                .strings(&id, bytes.bytes())
                .map_err(|e| e.to_string())?
        };
        with(world, |s| {
            s.tables.insert(id);
            s.l.catalog.insert(table);
        });
        apply(&eng)?;
        crate::bind::modules::sync_frame_header_revs(world);
        Ok(info(world))
    })()
}

pub fn og_i18n_set_locale(world: u32, locale: String) -> crate::host::wire::LocaleInfo {
    with(world, |s| s.l.catalog.request(&[&locale]));
    if let Ok(eng) = engine(world)
        && let Err(e) = apply(&eng)
    {
        note(world, format!("og.i18n.setLocale: {e}"));
    }
    crate::bind::modules::sync_frame_header_revs(world);
    info(world)
}

pub fn og_i18n_locale(world: u32) -> crate::host::wire::LocaleInfo {
    info(world)
}

fn note(world: u32, text: String) {
    let first = with(world, |s| s.warned.insert(text.clone()));
    if first
        && let Ok(eng) = engine(world)
        && let Ok(mut st) = eng.state.try_borrow_mut()
    {
        st.log
            .push(json!({ "tick": 0, "warning": true, "text": text }));
    }
}

pub fn og_i18n_t(world: u32, key: String, args: Option<&[u8]>) -> String {
    let args = og_ui::wire::t_args(args);
    match with(world, |s| s.l.t(&key, &args)) {
        Some(text) => text,
        None => {
            note(
                world,
                format!(
                    "og.i18n.t: no table has '{key}': add `string \"{key}\" \"...\"` to the base table"
                ),
            );
            with(world, |s| s.l.shown(key))
        }
    }
}

/// A label written either as a key or as the text itself
/// ([`Localization::label`]), without a warning.
pub(crate) fn label(world: u32, text: &str) -> String {
    with(world, |s| s.l.label(text))
}

pub fn og_i18n_has(world: u32, key: String) -> bool {
    with(world, |s| s.l.catalog.has(&key))
}

pub fn og_i18n_format_number(world: u32, value: f64, format: Option<&[u8]>) -> String {
    with(world, |s| og_ui::wire::format_number(&s.l, value, format))
}

pub fn og_i18n_format_compact(world: u32, value: f64, decimals: Option<u32>) -> String {
    with(world, |s| {
        og_ui::wire::format_compact(&s.l, value, decimals)
    })
}

pub fn og_i18n_format_currency(world: u32, amount: f64, currency: String) -> String {
    with(world, |s| {
        og_ui::wire::format_currency(&s.l, amount, &currency)
    })
}

pub fn og_i18n_format_date(world: u32, time_ms: f64, format: Option<&[u8]>) -> String {
    with(world, |s| og_ui::wire::format_date(&s.l, time_ms, format))
}

pub fn og_i18n_format_time(world: u32, time_ms: f64, format: Option<&[u8]>) -> String {
    with(world, |s| og_ui::wire::format_time(&s.l, time_ms, format))
}

pub fn og_i18n_format_duration(world: u32, seconds: f64, style: Option<String>) -> String {
    with(world, |s| {
        og_ui::wire::format_duration(&s.l, seconds, style.as_deref())
    })
}
