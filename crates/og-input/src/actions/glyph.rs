use super::*;

fn modifier_glyph(m: &ModifierControl, device: Device) -> (Glyph, String) {
    match m {
        ModifierControl::Exact(c) => (c.glyph(device), c.name()),
        ModifierControl::AnyShift => (
            Glyph {
                text: "Shift".into(),
                icon: String::new(),
            },
            "Shift".into(),
        ),
        ModifierControl::AnyCtrl => (
            Glyph {
                text: "Ctrl".into(),
                icon: String::new(),
            },
            "Ctrl".into(),
        ),
        ModifierControl::AnyAlt => (
            Glyph {
                text: "Alt".into(),
                icon: String::new(),
            },
            "Alt".into(),
        ),
        ModifierControl::AnyMeta => (
            Glyph {
                text: "Meta".into(),
                icon: String::new(),
            },
            "Meta".into(),
        ),
    }
}

/// Glyph for a control or chord string (e.g. `"Shift+KeyE"`).
pub fn chord_glyph(spec: &str, device: Option<Device>) -> Option<(Glyph, Device)> {
    let (mods, primary) = parse_chord(spec)?;
    let d = device.unwrap_or(match primary.class() {
        Device::Gamepad => Device::Xbox,
        other => other,
    });
    if mods.is_empty() {
        return Some((primary.glyph(d), d));
    }
    let mut parts: Vec<(Glyph, String)> = mods.iter().map(|m| modifier_glyph(m, d)).collect();
    parts.push((primary.glyph(d), primary.name()));
    Some((combined_glyph(&parts, d)?, d))
}

/// The glyphs of the first of `bindings` with a control on `device`'s
/// class, each with its control's name (a composite's parts in prompt
/// order). og-ui's UI actions draw theirs with it too.
pub fn binding_glyphs(bindings: &[Binding], device: Device) -> Vec<(Glyph, String)> {
    let class = device.class();
    for b in bindings {
        let chords = b.chord_controls();
        if chords.is_empty() || chords.iter().any(|(_, _, c)| c.class() != class) {
            continue;
        }
        let mut ordered = chords;
        let rank = |p: Option<&str>| {
            ["up", "left", "down", "right", "negative", "positive"]
                .iter()
                .position(|x| Some(*x) == p)
                .unwrap_or(0)
        };
        ordered.sort_by_key(|(p, _, _)| rank(*p));
        let mut out = Vec::new();
        for (_, mods, c) in ordered {
            for m in &mods {
                out.push(modifier_glyph(m, device));
            }
            out.push((c.glyph(device), c.name()));
        }
        return out;
    }
    Vec::new()
}

/// One glyph for a list of a binding's glyphs: a single control's own, a
/// d-pad's icon, four keys' texts side by side (`W A S D`: an icon of four
/// keys is too small to read at a letter's height), else `+`-joined chord text
/// (`LB+RB`, `Ctrl+S`), so that a chord is never cut to its first control.
pub fn combined_glyph(parts: &[(Glyph, String)], device: Device) -> Option<Glyph> {
    match parts {
        [] => None,
        [(g, _)] => Some(g.clone()),
        _ => {
            let names: Vec<&str> = parts.iter().map(|(_, n)| n.as_str()).collect();
            let texts: Vec<&str> = parts.iter().map(|(g, _)| g.text.as_str()).collect();
            let (icon, sep) = match names.as_slice() {
                ["KeyW", "KeyA", "KeyS", "KeyD"]
                | ["ArrowUp", "ArrowLeft", "ArrowDown", "ArrowRight"] => (String::new(), " "),
                ["pad.up", "pad.left", "pad.down", "pad.right"] => {
                    (Control::Axis2(Axis2::Dpad).glyph(device).icon, " ")
                }
                _ => (String::new(), "+"),
            };
            Some(Glyph {
                icon,
                text: texts.join(sep),
            })
        }
    }
}

impl ActionMap {
    // ── glyphs ──────────────────────────────────────────────────────────

    /// The glyphs of an action's first binding on `device` (the device
    /// used last when `None`), one per control: a composite's parts in
    /// prompt order (up, left, down, right; negative, positive). `None`
    /// for an unknown action; empty when it has no binding there.
    pub fn glyphs(&self, action: &str, device: Option<Device>) -> Option<Vec<(Glyph, String)>> {
        let i = self.find(action)?;
        let device = device.unwrap_or(self.device);
        Some(binding_glyphs(self.actions[i].bindings(), device))
    }
}
