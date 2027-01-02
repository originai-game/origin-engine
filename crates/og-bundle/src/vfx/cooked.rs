//! Validation and binary transport of the native timeline; no author grammar.
use super::*;

/// How far past the effect's end an element may run (rounding).
const END: f32 = 1e-3;

fn value(v: &EffectValue) -> bool {
    match v {
        EffectValue::Constant(v) => v.is_finite(),
        EffectValue::Random(v) => v.iter().all(|v| v.is_finite()),
        EffectValue::Curve(c) => {
            (1..=og_render_data::MAX_CURVE_KEYS).contains(&c.keys.len())
                && c.keys.iter().all(|(t, v)| t.is_finite() && v.is_finite())
                && c.keys.windows(2).all(|w| w[0].0 <= w[1].0)
        }
    }
}

/// Whether every value `v` takes is 0 or more.
fn non_negative(v: &EffectValue) -> bool {
    match v {
        EffectValue::Constant(v) => *v >= 0.0,
        EffectValue::Random(v) => v.iter().all(|v| *v >= 0.0),
        EffectValue::Curve(c) => c.keys.iter().all(|(_, v)| *v >= 0.0),
    }
}

fn finite(vs: &[f32]) -> bool {
    vs.iter().all(|v| v.is_finite())
}

/// What is wrong with a mesh's or a solid's shape, and what to write instead.
fn wrong_shape(shape: &VfxShape) -> Option<&'static str> {
    match shape {
        VfxShape::Model(id) if id.is_empty() => Some("a model shape without a model: name one"),
        VfxShape::Ring(Some(r))
            if !r.inner.is_finite()
                || !r.band.is_finite()
                || !finite(&r.height)
                || !r.start.is_finite()
                || !r.length.is_finite()
                || !r.colors.iter().all(|c| finite(c)) =>
        {
            Some("a ring with a non-finite field: write numbers")
        }
        VfxShape::Ring(Some(r)) if !r.width.iter().all(|w| w.is_finite() && *w >= 0.0) => {
            Some("a ring with a negative width: write shares of 0 or more")
        }
        VfxShape::Ring(Some(r)) if !(3..=256).contains(&r.segments) => {
            Some("a ring of too few or too many segments: write 3 to 256")
        }
        VfxShape::Generated(g) => g.wrong(),
        _ => None,
    }
}

/// What is wrong with a solid's or debris's surface, and what to write instead.
fn wrong_surface(surface: &super::VfxSurface) -> Option<&'static str> {
    let numbers = finite(&surface.color)
        && finite(&surface.tile)
        && finite(&[surface.roughness, surface.metalness]);
    (!numbers).then_some("a surface with a non-finite field: write numbers")
}

/// What is wrong with an element's own fields, and what to write instead.
fn wrong(kind: &VfxKind) -> Option<&'static str> {
    use VfxKind as K;
    // Lit pieces are mesh particles'; here the look would draw as a medium.
    if let K::Mesh { look, .. } | K::Trail { look, .. } | K::Beam { look, .. } = kind
        && matches!(look, FxLook::Surface { .. })
    {
        return Some(
            "a surface look, which mesh particles draw and this does not: throw lit pieces with an emitter whose particles render a mesh with the look, or write medium",
        );
    }
    if let Some(c) = kind.contact() {
        if ![c.radius, c.every]
            .iter()
            .all(|v| v.is_finite() && *v >= 0.0)
        {
            return Some("a contact with a negative radius or every: write 0 or more");
        }
        if c.vfx.as_ref().is_some_and(String::is_empty) {
            return Some("a contact with an unnamed vfx: name one, or leave it out");
        }
    }
    match kind {
        K::Contact { to, .. } => to
            .is_some_and(|t| !t.is_finite() || t == glam::Vec3::ZERO)
            .then_some("a contact that reaches nowhere: write `to` in metres, or leave it out to meet what the element moves into"),
        K::Emitter { id, brightness, .. } => {
            if id.is_empty() {
                Some("no emitter: name one")
            } else if !value(brightness) || !non_negative(brightness) {
                Some("a negative brightness: write 0 or more")
            } else {
                None
            }
        }
        K::Mesh {
            shape,
            effect,
            size,
            scale,
            spin,
            color,
            ..
        } => {
            if effect.is_empty() {
                Some("no effect: name one")
            } else if !size.is_finite() || !value(scale) || !spin.is_finite() || !finite(color) {
                Some("a non-finite size, scale, spin or color: write numbers")
            } else {
                wrong_shape(shape)
            }
        }
        K::Solid {
            shape,
            surface,
            size,
            scale,
            spin,
            fade,
        } => {
            if !size.is_finite() || size.min_element() <= 0.0 {
                Some("a size of nothing: write metres above 0")
            } else if !value(scale) || !non_negative(scale) || !spin.is_finite() {
                Some("a negative or non-finite scale or spin: write a scale of 0 or more")
            } else if !fade.is_finite() || *fade < 0.0 {
                Some("a negative fade: write 0 or more seconds")
            } else {
                wrong_surface(surface).or_else(|| wrong_shape(shape))
            }
        }
        K::Debris(d) => {
            let range = |r: [f32; 2]| finite(&r) && r[0] >= 0.0 && r[1] >= r[0];
            if d.count == 0 || d.count > super::MAX_DEBRIS {
                Some("a debris count outside 1 to 256")
            } else if !range(d.size) || d.size[1] <= 0.0 || !range(d.speed) {
                Some("a debris size or speed that is no range: write [least, most], 0 or more")
            } else if !d.proportions.iter().all(|v| v.is_finite() && *v > 0.0) {
                Some("debris proportions of 0 or less: write how long it is along each axis")
            } else if ![d.spread, d.radius, d.spin, d.bounce, d.fade]
                .iter()
                .all(|v| v.is_finite() && *v >= 0.0)
            {
                Some("a negative or non-finite debris field: write 0 or more")
            } else {
                let shape = d.shape.as_ref().and_then(wrong_shape);
                wrong_surface(&d.surface).or(shape)
            }
        }
        K::Screen(s) => {
            if !s.values().iter().all(|(_, v)| value(v)) || !finite(&s.color) {
                Some("a non-finite field: write numbers")
            } else if !s.reach.is_finite() || s.reach < 0.0 {
                Some("a negative reach: write 0 or more metres")
            } else {
                None
            }
        }
        K::Body(b) => {
            let line = b.outline.as_ref();
            let holes = b.dissolve.as_ref();
            if b.effect.is_none() && line.is_none() && holes.is_none() {
                Some(
                    "nothing to do: name an effect to lay over the model, an outline or a dissolve",
                )
            } else if b.effect.as_ref().is_some_and(String::is_empty) {
                Some("no effect: name one, or leave it out")
            } else if !value(&b.lift)
                || !finite(&b.color)
                || line.is_some_and(|l| !value(&l.width) || !finite(&l.color))
            {
                Some("a non-finite color, lift or outline: write numbers")
            } else if holes.is_some_and(|d| !(d.grain.is_finite() && d.grain > 0.0)) {
                Some(
                    "a dissolve grain of 0 or less: write how large its holes start, such as 0.08 metres",
                )
            } else if holes.is_some_and(|d| {
                !value(&d.amount) || !finite(&d.edge) || !(0.0..1.0).contains(&d.edge_width)
            }) {
                Some(
                    "a dissolve with a non-finite field or an edgeWidth outside 0 to 1: write a share such as 0.1",
                )
            } else {
                None
            }
        }
        K::Field(f) => {
            use super::VfxFieldKind as F;
            let (edge, rest) = match &f.what {
                F::Wind { band, .. } => (*band, true),
                F::Force { fade, .. } => (*fade, true),
                F::Fog {
                    color,
                    scattering,
                    fade,
                    size,
                } => {
                    let sized = size.is_none_or(|s| s.iter().all(|v| v.is_finite() && *v > 0.0));
                    if !non_negative(&f.strength) {
                        return Some(
                            "a negative density: write 0.05 for a haze, 0.3 for thick smoke",
                        );
                    }
                    let fine = finite(color) && scattering.is_finite() && *scattering >= 0.0;
                    (*fade, sized && fine)
                }
                F::Water {
                    footprint,
                    direction,
                    splash,
                } => {
                    use super::VfxFootprint::{Disc, Ring, Strip};
                    if !(0.0..=1.0).contains(splash) {
                        return Some(
                            "a splash outside 0 to 1: write 0 for waves alone, 1 for the most drops and foam",
                        );
                    }
                    let edge = match footprint {
                        Disc => 0.0,
                        Ring(size) | Strip(size) => *size,
                    };
                    (edge, finite(direction))
                }
            };
            if !value(&f.strength) || !value(&f.radius) || !non_negative(&f.radius) || !rest {
                Some(
                    "a field that is no number, or a radius or size below 0: write metres of 0 or more",
                )
            } else if !edge.is_finite() || edge < 0.0 {
                Some("a negative band, length or fade: write 0 or more metres")
            } else {
                None
            }
        }
        K::HitStop => None,
        K::SlowMotion { pace } => {
            let paces = MIN_PACE..=og_core::time::MAX_TIME_SCALE;
            let within = match pace {
                EffectValue::Constant(v) => paces.contains(v),
                EffectValue::Random(v) => v.iter().all(|v| paces.contains(v)),
                EffectValue::Curve(c) => c.keys.iter().all(|(_, v)| paces.contains(v)),
            };
            (!within || !value(pace))
                .then_some("a pace outside 0.05 to 10: write 0.2 for a fifth of the speed, or a hit-stop to stop time")
        }
        K::Trail {
            width,
            lifetime,
            color,
            tail_color,
            orbit,
            rise,
            ground,
            ..
        } => {
            if !(ground.is_finite() && *ground >= 0.0) {
                Some("a negative ground: write how far below it the ground may be, in metres")
            } else if !finite(width) || width.iter().any(|w| *w < 0.0) {
                Some("a negative or non-finite width: write widths of 0 or more")
            } else if !lifetime.is_finite() || *lifetime < 0.0 {
                Some("a negative lifetime: write 0 or more seconds")
            } else if !finite(color)
                || tail_color.is_some_and(|c| !finite(&c))
                || !finite(orbit)
                || !rise.is_finite()
            {
                Some("a non-finite color, orbit or rise: write numbers")
            } else {
                None
            }
        }
        K::Beam {
            to,
            width,
            color,
            path,
            ..
        } => {
            if !width.is_finite() || *width < 0.0 {
                Some("a negative width: write 0 or more")
            } else if path.wrong().is_some() {
                path.wrong()
            } else if !to.is_finite() || !finite(color) {
                Some("a non-finite `to` or color: write numbers")
            } else {
                None
            }
        }
        K::Light {
            color,
            intensity,
            distance,
            exposure_weight,
            cast_shadow: _,
        } => {
            if !distance.is_finite() || *distance < 0.0 {
                Some("a negative distance: write 0 or more metres")
            } else if !(0.0..=1.0).contains(exposure_weight) {
                Some("an exposureWeight out of range: write 0 to 1")
            } else if !finite(color) || !value(intensity) {
                Some("a non-finite color or intensity: write numbers")
            } else {
                None
            }
        }
        K::Decal {
            normal_scale,
            uv,
            size,
            fade,
            color,
            emissive,
            exposure_weight,
            roughness,
            metallic,
            angle_fade,
            turn,
            ..
        } => {
            if !size.is_finite() || size.min_element() < 0.0 {
                Some("a negative size: write sizes of 0 or more")
            } else if !fade.is_finite() || *fade < 0.0 {
                Some("a negative fade: write 0 or more seconds")
            } else if !(0.0..=1.0).contains(exposure_weight) {
                Some("an exposureWeight out of range: write 0 to 1")
            } else if !finite(uv)
                || !finite(color)
                || !finite(emissive)
                || !finite(turn)
                || !finite(&[*normal_scale, *roughness, *metallic, *angle_fade])
            {
                Some("a non-finite field: write numbers")
            } else {
                None
            }
        }
        K::Glow { size, color } => {
            if !value(size) || !non_negative(size) {
                Some("a negative or non-finite size: write sizes of 0 or more")
            } else if !finite(color) {
                Some("a non-finite color: write numbers")
            } else {
                None
            }
        }
        K::Shake { trauma } => {
            (!(0.0..=1.0).contains(trauma)).then_some("a trauma outside 0 to 1: write 0 to 1")
        }
        K::Sound { id, volume, pitch } => {
            if id.is_empty() {
                Some("no sound: name one")
            } else if !(0.0..=4.0).contains(volume) {
                Some("a volume outside 0 to 4: write 0 to 4")
            } else if !pitch.iter().all(|p| (0.0625..=16.0).contains(p)) {
                Some("a pitch (a playback rate) outside 0.0625 to 16: write 0.0625 to 16")
            } else {
                None
            }
        }
        K::Flipbook {
            id, size, color, ..
        } => {
            if id.is_empty() {
                Some("no flipbook: name one")
            } else if !size.is_finite() || *size < 0.0 {
                Some("a negative size: write 0 or more metres")
            } else if !finite(color) {
                Some("a non-finite color: write numbers")
            } else {
                None
            }
        }
    }
}

impl Vfx {
    /// Checks the timeline; every refusal says what to write instead.
    pub fn validate(&self) -> Result<(), String> {
        let d = self.duration;
        if !d.is_finite() || d <= 0.0 {
            return Err(format!(
                "a vfx's duration is {d}: write a duration above 0 seconds"
            ));
        }
        if let Some([s0, s1]) = self.sustain {
            if self.looping {
                return Err(
                    "a vfx cannot set both `looping: true` and `sustain`: use `sustain` for intro/loop/outro or `looping` for full-timeline loops".into(),
                );
            }
            if !s0.is_finite() || !s1.is_finite() || s0 < 0.0 || s1 <= s0 || s1 > d + END {
                return Err(format!(
                    "vfx sustain [{s0}, {s1}] is invalid for duration {d}: write 0 <= start < end <= duration"
                ));
            }
        }
        if self.elements.len() > MAX_ELEMENTS {
            return Err(format!(
                "a vfx has {} elements: write at most {MAX_ELEMENTS} (split it into effects spawned together)",
                self.elements.len()
            ));
        }
        if self.events.len() > MAX_EVENTS {
            return Err(format!(
                "a vfx has {} events: write at most {MAX_EVENTS}",
                self.events.len()
            ));
        }
        if self.params.len() > MAX_PARAMS {
            return Err(format!(
                "a vfx has {} params: write at most {MAX_PARAMS}",
                self.params.len()
            ));
        }
        for (i, p) in self.params.iter().enumerate() {
            if p.name.is_empty() || self.params[..i].iter().any(|q| q.name == p.name) {
                return Err(format!(
                    "vfx param '{}' is empty or named twice: give each param a name of its own",
                    p.name
                ));
            }
            if !p.default.is_finite() {
                return Err(format!(
                    "vfx param '{}' has no finite default: write a number",
                    p.name
                ));
            }
        }
        for e in &self.events {
            if e.name.is_empty() || e.name.len() > MAX_EVENT_NAME {
                return Err(format!(
                    "vfx event '{}' has a name of {} bytes: write 1 to {MAX_EVENT_NAME}",
                    e.name,
                    e.name.len()
                ));
            }
            if !e.time.is_finite() || e.time < 0.0 || e.time > d {
                return Err(format!(
                    "vfx event '{}' at {} s is outside the effect (0 to {d} s): write a time inside it, or a longer duration",
                    e.name, e.time
                ));
            }
            if self.looping && e.time >= d {
                return Err(format!(
                    "vfx event '{}' at {} s is a looping effect's end, which is its next start: write time 0",
                    e.name, e.time
                ));
            }
        }
        if self.events.windows(2).any(|w| w[0].time > w[1].time) {
            return Err("vfx events are not in time order: write them earliest first".into());
        }
        for (i, e) in self.elements.iter().enumerate() {
            let what = e.kind.name();
            if !e.at.is_finite() || e.at < 0.0 || !e.life.is_finite() || e.life < 0.0 {
                return Err(format!(
                    "element {i} ({what}) starts at {} s and lasts {} s: write an `at` and a `life` of 0 or more",
                    e.at, e.life
                ));
            }
            if e.at > d {
                return Err(format!(
                    "element {i} ({what}) starts at {} s, after the effect ends at {d} s: write an `at` up to {d}, or a longer duration",
                    e.at
                ));
            }
            if e.at + e.life > d + END {
                return Err(format!(
                    "element {i} ({what}) runs to {} s, past the effect's end at {d} s: write a `life` up to {} (an `until` up to {d}), or a longer duration",
                    e.at + e.life,
                    d - e.at
                ));
            }
            if !e.offset.is_finite()
                || !e.rotate.is_finite()
                || !e.velocity.is_finite()
                || !e.acceleration.is_finite()
            {
                return Err(format!(
                    "element {i} ({what}) has a non-finite offset, rotate, move or accelerate: write numbers"
                ));
            }
            if let Some(p) = [e.when, e.amount, e.stretch]
                .into_iter()
                .flatten()
                .find(|&p| p >= self.params.len())
            {
                return Err(format!(
                    "element {i} ({what}) reads param {p}, which the effect does not declare: name a declared param"
                ));
            }
            if matches!(e.kind, VfxKind::HitStop | VfxKind::SlowMotion { .. }) && self.looping {
                return Err(format!(
                    "element {i} ({what}) would hold the game's time each time the effect loops: write it in an effect that does not"
                ));
            }
            if let Some(wrong) = wrong(&e.kind) {
                return Err(format!("element {i} ({what}) has {wrong}"));
            }
        }
        Ok(())
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>, String> {
        self.validate()?;
        crate::fx::cooked::encode(self)
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        let v: Self = crate::fx::cooked::decode(bytes)?;
        v.validate()?;
        Ok(v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;

    /// A one-element effect: a sphere mesh drawn with `look`.
    fn shell(look: FxLook) -> Vfx {
        Vfx {
            duration: 1.0,
            looping: false,
            sustain: None,
            events: Vec::new(),
            params: Vec::new(),
            elements: vec![VfxElement {
                muted: false,
                at: 0.0,
                life: 0.5,
                offset: Vec3::ZERO,
                rotate: Vec3::ZERO,
                velocity: Vec3::ZERO,
                acceleration: Vec3::ZERO,
                when: None,
                amount: None,
                stretch: None,
                color_source: None,
                kind: VfxKind::Mesh {
                    size: glam::Vec3::ONE,
                    shape: VfxShape::Sphere,
                    effect: "base/fx/shell".into(),
                    scale: EffectValue::Constant(1.0),
                    spin: Vec3::ZERO,
                    color: [1.0; 4],
                    look,
                    facing: Default::default(),
                },
            }],
        }
    }

    /// A look the element's renderer would draw as something else is refused where it is
    /// written, not drawn wrong.
    #[test]
    fn a_mesh_refuses_the_surface_look_only_particles_draw() {
        for drawn in [FxLook::EMISSIVE, FxLook::Distortion { strength: 0.05 }] {
            assert_eq!(shell(drawn).validate(), Ok(()));
        }
        let refused = shell(FxLook::SURFACE).validate().unwrap_err();
        assert!(refused.contains("surface look"), "{refused}");
    }
}
