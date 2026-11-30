//! The probe's `ui:` commands (material, action), and the hot reload of
//! an edited style in place.

use crate::engine::{Engine, engine};
use std::cell::RefCell;
use std::collections::BTreeMap;

/// The styles and layouts one engine loaded: their cooked hashes, by load index (a
/// hot reload re-applies an edited one).
#[derive(Default)]
pub(crate) struct Docs {
    styles: BTreeMap<usize, u64>,
    layouts: BTreeMap<usize, u64>,
}

pub(crate) type ModuleState = RefCell<Docs>;

fn with<T>(engine: u32, f: impl FnOnce(&mut Docs) -> T) -> T {
    match crate::engine::engine(engine) {
        Ok(eng) => f(&mut eng.modules.docs.borrow_mut()),
        // An engine that is gone, or not made yet, has none: a fresh one.
        Err(_) => f(&mut Docs::default()),
    }
}

fn hash_of(eng: &Engine, id: &str) -> u64 {
    let a = eng.assets.borrow();
    a.bundle_for(id)
        .ok()
        .and_then(|(b, _)| b.manifest().outputs().find(|o| o.id == id).map(|o| o.hash))
        .unwrap_or(0)
}

/// After a hot reload (`og dev`): every style or layout the UI is configured with
/// that changed is applied again, the UI's state kept.
/// `fresh_ui`: the UI is a new one (a hot reload's rebuilt world), so the
/// configured style and layout are applied to it whatever changed. Each step's time
/// goes to `laps`.
pub(crate) fn refresh(
    eng: &Engine,
    fresh_ui: bool,
    laps: &mut Vec<(&'static str, f64)>,
) -> Vec<String> {
    let mut failed = Vec::new();
    let mut lap = {
        let mut t = crate::author::probe::now_ms();
        move |laps: &mut Vec<(&'static str, f64)>, name| {
            let now = crate::author::probe::now_ms();
            laps.push((name, now - t));
            t = now;
        }
    };
    // Styles: an edited one is parsed again and the UI configured again.
    let styles: Vec<(usize, String)> = eng
        .assets
        .borrow()
        .styles
        .iter()
        .enumerate()
        .map(|(i, s)| (i, s.id.clone()))
        .collect();
    let mut changed = false;
    for (i, id) in styles {
        let now = hash_of(eng, &id);
        let before = with(eng.id, |d| d.styles.get(&i).copied());
        if before.is_none_or(|b| b == now) {
            continue;
        }
        match super::ui_config::read_style(eng, &id) {
            Ok(style) => {
                eng.assets.borrow_mut().styles[i] = style;
                with(eng.id, |d| d.styles.insert(i, now));
                changed = true;
            }
            Err(e) => failed.push(format!("og dev: {e} (the old style stays)")),
        }
    }
    let layouts: Vec<(usize, String)> = eng
        .assets
        .borrow()
        .layouts
        .iter()
        .enumerate()
        .map(|(i, l)| (i, l.id.clone()))
        .collect();
    for (i, id) in layouts {
        let now = hash_of(eng, &id);
        let before = with(eng.id, |d| d.layouts.get(&i).copied());
        if before.is_none_or(|b| b == now) {
            continue;
        }
        match super::ui_config::read_layout(eng, &id) {
            Ok(layout) => {
                eng.assets.borrow_mut().layouts[i] = layout;
                with(eng.id, |d| d.layouts.insert(i, now));
                changed = true;
            }
            Err(e) => failed.push(format!("og dev: {e} (the old layout stays)")),
        }
    }
    lap(laps, "styles");
    if (changed
        || (fresh_ui && (configured_style(eng).is_some() || configured_layout(eng).is_some())))
        && let Err(reason) = super::og_ui_configure(eng.id, None)
    {
        failed.push(format!("og dev: the style did not apply: {reason}"));
    }
    failed
}

/// The style the last og.ui.configure named (its UiDesc, as configure
/// merged and read it).
fn configured_style(eng: &Engine) -> Option<u64> {
    eng.state.borrow().ui_desc.style
}

/// The layout the last og.ui.configure named (its UiDesc, as configure
/// merged and read it).
fn configured_layout(eng: &Engine) -> Option<u64> {
    eng.state.borrow().ui_desc.layout
}

/// The style hashes as loaded (so the first refresh compares against them).
pub(crate) fn note_styles(eng: &Engine) {
    let ids: Vec<(usize, String)> = eng
        .assets
        .borrow()
        .styles
        .iter()
        .enumerate()
        .map(|(i, s)| (i, s.id.clone()))
        .collect();
    for (i, id) in ids {
        let h = hash_of(eng, &id);
        with(eng.id, |d| {
            d.styles.entry(i).or_insert(h);
        });
    }
}

/// The layout hashes as loaded (so the first refresh compares against them).
pub(crate) fn note_layouts(eng: &Engine) {
    let ids: Vec<(usize, String)> = eng
        .assets
        .borrow()
        .layouts
        .iter()
        .enumerate()
        .map(|(i, l)| (i, l.id.clone()))
        .collect();
    for (i, id) in ids {
        let h = hash_of(eng, &id);
        with(eng.id, |d| {
            d.layouts.entry(i).or_insert(h);
        });
    }
}

// ── live edits (Tune and the probe) ─────────────────────────────────────────

// ── the probe's ui: commands ────────────────────────────────────────────────

const USAGE: &str = "ui:material:<asset>.<parameter>=<numbers> | ui:action:<name>";

pub(crate) fn register_commands(probe: &mut og_probe::Probe, engine_id: u32) {
    let _ = probe.register_command(
        "ui",
        og_probe::CommandDesc {
            usage: USAGE.into(),
            doc: "adjust the UI live (docs/ui.md §6): set a UI material's parameter, fire a UI action".into(),
        },
        move |_world, args| command(engine_id, args),
    );
}

fn command(engine_id: u32, args: &[String]) -> Result<(), String> {
    let verb = args.first().map(String::as_str).unwrap_or("");
    let rest = args.get(1..).map(|a| a.join(":")).unwrap_or_default();
    let eng = engine(engine_id)?;
    match verb {
        "material" => {
            let (target, value) = rest.split_once('=').ok_or_else(|| {
                format!("write ui:material:<asset>.<parameter>=<numbers>; {USAGE}")
            })?;
            let (path, parameter) = target
                .rsplit_once('.')
                .filter(|(p, n)| !p.is_empty() && !n.is_empty())
                .ok_or_else(|| format!("'{target}': write <asset>.<parameter>; {USAGE}"))?;
            crate::present::ui_draw::tune_material(&eng, path, parameter, value)
        }
        "action" => {
            // The tree takes it at the next tick's end, as a fired action.
            eng.render
                .borrow_mut()
                .ui_next
                .get_or_insert_with(|| Box::new(crate::present::ui_next::Next::new()))
                .fired
                .push(rest);
            Ok(())
        }
        _ => Err(format!("'{verb}' is not a ui command; {USAGE}")),
    }
}
