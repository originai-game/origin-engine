//! The probe's `ui:` commands (material, action).

use crate::engine::{Engine, engine};

pub(crate) fn refresh(
    _eng: &Engine,
    _fresh_ui: bool,
    _laps: &mut Vec<(&'static str, f64)>,
) -> Vec<String> {
    Vec::new()
}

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
            eng.render
                .borrow_mut()
                .ui
                .get_or_insert_with(|| Box::new(crate::present::ui::Ui::new()))
                .fired
                .push(rest);
            Ok(())
        }
        _ => Err(format!("'{verb}' is not a ui command; {USAGE}")),
    }
}
