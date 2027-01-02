//! Checked FX declarations become native render data, never author text.
//! Resource callbacks bind canonical content references; field assets are
//! supplied by the cook's prepared lattice/image inputs.
use super::*;
use og_render_data as render;

fn curve_input(input: &CurveInput) -> Result<render::Curve, String> {
    match input {
        CurveInput::Keys(c) => curve_eased(&c.0, None),
        CurveInput::Eased(e) => curve_eased(&e.keys.0, e.ease.as_ref()),
    }
}

fn curve_eased(keys: &[[f32; 2]], ease: Option<&Ease>) -> Result<render::Curve, String> {
    ordered(keys.iter().map(|p| p[0]))?;
    if keys.iter().any(|p| !p[1].is_finite()) {
        return Err("curve values must be finite".into());
    }
    let Some(ease) = ease else {
        return Ok(render::Curve::new(
            &keys.iter().map(|p| (p[0], p[1])).collect::<Vec<_>>(),
        ));
    };
    if matches!(ease, Ease::Linear) || keys.len() <= 1 {
        return Ok(render::Curve::new(
            &keys.iter().map(|p| (p[0], p[1])).collect::<Vec<_>>(),
        ));
    }
    if matches!(ease, Ease::Hold) {
        if keys.len() > 4 {
            return Err(
                "a `hold` curve accepts at most 4 keyframes (step edges fit within 8 keys)".into(),
            );
        }
        let mut baked = Vec::with_capacity(keys.len() * 2);
        for (idx, &[t, v]) in keys.iter().enumerate() {
            baked.push((t, v));
            if let Some(&[next_t, _]) = keys.get(idx + 1)
                && next_t > t + 1e-4
            {
                baked.push(((next_t - 1e-4).max(t), v));
            }
        }
        return Ok(render::Curve::new(&baked));
    }
    let t0 = keys[0][0];
    let t1 = keys[keys.len() - 1][0];
    if (t1 - t0).abs() <= 1e-6 {
        return Ok(render::Curve::new(
            &keys.iter().map(|p| (p[0], p[1])).collect::<Vec<_>>(),
        ));
    }
    let samples = render::MAX_CURVE_KEYS;
    let mut baked = Vec::with_capacity(samples);
    for i in 0..samples {
        let f = i as f32 / (samples - 1) as f32;
        let t = if i == 0 {
            t0
        } else if i == samples - 1 {
            t1
        } else {
            t0 + (t1 - t0) * f
        };
        let v = eval_eased_piecewise(keys, t, ease);
        baked.push((t, v));
    }
    Ok(render::Curve::new(&baked))
}

fn eval_eased_piecewise(keys: &[[f32; 2]], t: f32, ease: &Ease) -> f32 {
    if t <= keys[0][0] {
        return keys[0][1];
    }
    let last = keys[keys.len() - 1];
    if t >= last[0] {
        return last[1];
    }
    for w in keys.windows(2) {
        let [t0, v0] = w[0];
        let [t1, v1] = w[1];
        if t <= t1 {
            let span = t1 - t0;
            if span <= 1e-6 {
                return v1;
            }
            let u = ((t - t0) / span).clamp(0.0, 1.0);
            let s = match ease {
                Ease::Linear => u,
                Ease::In => u * u,
                Ease::Out => 1.0 - (1.0 - u) * (1.0 - u),
                Ease::InOut => u * u * (3.0 - 2.0 * u),
                Ease::Hold => 0.0,
            };
            return v0 + (v1 - v0) * s;
        }
    }
    last[1]
}

fn ordered(times: impl Iterator<Item = f32>) -> Result<(), String> {
    let mut previous = f32::NEG_INFINITY;
    let mut count = 0;
    for time in times {
        if !time.is_finite() || time < previous {
            return Err("curve keys must be finite and ordered by time".into());
        }
        previous = time;
        count += 1;
    }
    if !(1..=render::MAX_CURVE_KEYS).contains(&count) {
        return Err(format!("a curve has 1..={} keys", render::MAX_CURVE_KEYS));
    }
    Ok(())
}

fn color_curve(keys: &[(f32, [f32; 4])]) -> Result<render::ColorCurve, String> {
    ordered(keys.iter().map(|p| p.0))?;
    Ok(render::ColorCurve::new(keys))
}

fn value(input: &EffectValue) -> Result<render::EffectValue, String> {
    Ok(match input {
        EffectValue::Constant(v) => render::EffectValue::Constant(*v),
        EffectValue::Variable(ValueInput::Random { min, max }) => {
            render::EffectValue::Random([*min, *max])
        }
        EffectValue::Variable(ValueInput::Curve { keys, ease }) => {
            render::EffectValue::Curve(curve_eased(keys, ease.as_ref())?)
        }
    })
}

fn slot(
    input: &EffectTextureSlot,
    default: render::EffectChannel,
    texture: &mut dyn FnMut(&str) -> Result<Option<render::TextureHandle>, String>,
) -> Result<render::EffectTexture, String> {
    let mut uv = render::EffectUv::default();
    if let Some(input) = &input.uv {
        if let Some(v) = input.tile {
            uv.tile = v.into();
        }
        if let Some(v) = input.offset {
            uv.offset = v.into();
        }
        if let Some(v) = input.scroll {
            uv.scroll = v.into();
        }
        if let Some(v) = input.rotate {
            uv.rotation = v;
        }
        if let Some(v) = input.polar {
            uv.polar = v;
        }
    }
    Ok(render::EffectTexture {
        texture: input
            .texture
            .as_ref()
            .map(|r| texture(&r.id))
            .transpose()?
            .flatten(),
        uv,
        channel: match input.channel.as_ref() {
            None => default,
            Some(Channel::Rgba) => render::EffectChannel::Rgba,
            Some(Channel::Red) => render::EffectChannel::Red,
            Some(Channel::Green) => render::EffectChannel::Green,
            Some(Channel::Blue) => render::EffectChannel::Blue,
            Some(Channel::Alpha) => render::EffectChannel::Alpha,
        },
    })
}

impl EffectInput {
    /// Build validated native material fields, resolving resources through the
    /// same typed links as the runtime. This does not serialize author text.
    pub fn build(
        &self,
        links: &mut og_bundle::effect::EffectLinks<'_>,
    ) -> Result<render::EffectMaterial, String> {
        let mut m = render::EffectMaterial::default();
        if let Some(v) = &self.main {
            m.main = slot(v, render::EffectChannel::Rgba, links.texture)?;
        }
        if let Some(v) = &self.mask {
            m.mask = Some(slot(v, render::EffectChannel::Red, links.texture)?);
        }
        if let Some(v) = &self.ramp {
            m.ramp = Some(color_curve(v)?);
        }
        if let Some(amount) = &self.erosion {
            let mut erosion = render::Erosion {
                amount: value(amount)?,
                ..Default::default()
            };
            if let Some(v) = &self.noise {
                erosion.noise = slot(v, render::EffectChannel::Red, links.texture)?;
            }
            if let Some(v) = self.erosion_softness {
                erosion.softness = v;
            }
            if let Some(v) = &self.erosion_edge {
                erosion.edge = v.width;
                erosion.edge_color = v.color;
            }
            m.erosion = Some(erosion);
        } else if self.noise.is_some() {
            return Err("a noise texture needs erosion".into());
        }
        if let Some(map) = &self.flow_map {
            m.flow = Some(render::Flow {
                map: slot(map, render::EffectChannel::Rgba, links.texture)?,
                strength: self.flow.as_ref().and_then(|v| v.strength).unwrap_or(0.05),
                speed: self.flow.as_ref().and_then(|v| v.frequency).unwrap_or(0.5),
            });
        }
        if let Some(v) = &self.fresnel {
            m.fresnel = Some(render::Fresnel {
                power: v.power,
                strength: v.strength.unwrap_or(1.0),
                invert: v.invert.unwrap_or(false),
            });
        }
        m.soft_depth = self.soft_depth;
        if let Some(v) = &self.color {
            m.color = v.resolve_default()?;
            m.color_source = v.source();
        }
        if let Some(v) = &self.intensity {
            m.intensity = value(v)?;
        }
        if let Some(v) = &self.alpha {
            m.alpha = value(v)?;
        }
        if let Some(v) = &self.offset_u {
            m.offset[0] = value(v)?;
        }
        if let Some(v) = &self.offset_v {
            m.offset[1] = value(v)?;
        }
        if let Some(custom) = &self.custom {
            if custom.len() > 8 {
                return Err("an effect has at most 8 custom values".into());
            }
            for (v, target) in custom.iter().zip(m.custom.iter_mut().flatten()) {
                *target = value(v)?;
            }
        }
        m.look = self.look.as_ref().map(EffectLookInput::native);
        m.double_sided = self.double_sided.unwrap_or(false);
        if let Some(shader) = &self.shader {
            if let Some((handle, params)) = (links.shader)(&shader.id)? {
                m.shader = Some(handle);
                for (target, p) in m.params.iter_mut().zip(&params) {
                    *target = p.default;
                }
                for (name, v) in self.params.iter().flatten() {
                    let index = params
                        .iter()
                        .position(|p| &p.name == name)
                        .ok_or_else(|| format!("the shader declares no parameter '{name}'"))?;
                    let target = m.params.get_mut(index).ok_or_else(|| {
                        format!("parameter '{name}' exceeds the effect parameter slots")
                    })?;
                    *target = [0.0; 4];
                    target[..v.0.len()].copy_from_slice(&v.0);
                }
            }
        } else if self.params.as_ref().is_some_and(|p| !p.is_empty()) {
            return Err("effect params need a shader".into());
        }
        if let Some(maps) = &self.shader_maps {
            if self.shader.is_none() {
                return Err("shaderMaps needs a shader".into());
            }
            for (target, source) in
                m.shader_maps
                    .iter_mut()
                    .zip([&maps.mask, &maps.noise, &maps.flow])
            {
                if let Some(r) = source {
                    *target = (links.texture)(&r.id)?;
                }
            }
        }
        m.validate()?;
        Ok(m)
    }
}

fn mesh(
    input: &MeshInput,
    links: &mut og_bundle::fx::EmitterLinks<'_>,
) -> Result<render::MeshHandle, String> {
    use og_bundle::fx::ParticleMesh as M;
    let reference = match input {
        MeshInput::Builtin(ParticleMesh::Box) => M::Builtin("box"),
        MeshInput::Builtin(ParticleMesh::Sphere) => M::Builtin("sphere"),
        MeshInput::Builtin(ParticleMesh::Tetrahedron) => M::Builtin("tetrahedron"),
        MeshInput::Model(r) => M::Asset(&r.id),
    };
    Ok((links.mesh)(reference)?.unwrap_or(render::MeshHandle::from_bits(0)))
}

fn sheet_mode(input: &SheetMode) -> render::SheetMode {
    match input {
        SheetMode::Off => render::SheetMode::Off,
        SheetMode::Random => render::SheetMode::Random,
        SheetMode::Life { cycles } => render::SheetMode::OverLife {
            cycles: cycles.unwrap_or(1.0),
        },
        SheetMode::Fps { fps } => render::SheetMode::Fps(*fps),
    }
}

impl ParticlesInput {
    /// The effect material written inside it, which the cook makes an asset of its own.
    pub fn inline_effect(&self) -> Option<&EffectInput> {
        match &self.effect {
            Some(EffectInputOrRef::Inline(e)) => Some(e),
            _ => None,
        }
    }

    /// Build the native emitter. Asset vector fields are supplied as prepared
    /// grids, never guessed sibling files or text inserted into a declaration.
    /// `inline_effect` is the id its own [`Self::inline_effect`] is cooked under.
    pub fn build(
        &self,
        inline_effect: &str,
        links: &mut og_bundle::fx::EmitterLinks<'_>,
        field: &dyn Fn(&ContentRef, f32, f32) -> Result<render::VectorField, String>,
    ) -> Result<render::ParticleEmitter, String> {
        let mut em = render::ParticleEmitter::default();
        macro_rules! set {
            ($($input:ident => $target:ident),* $(,)?) => { $(if let Some(v) = self.$input { em.$target = v; })* };
        }
        set!(max_particles => max_particles, spread => spread_degrees, rate => rate,
            rate_over_distance => rate_over_distance, duration => duration, looping => looping,
            prewarm => prewarm, pivot => pivot, lifetime => lifetime, speed => speed,
            size => size, rotation => rotation_degrees,
            angular_velocity => angular_velocity_degrees, drag => drag, wind => wind,
            force_fields => force_fields, soft_distance => soft_distance, round => round,
            inherit_velocity => inherit_velocity);
        if let Some(v) = &self.color {
            em.color = v.resolve_default()?;
            em.color_source = v.source();
        }
        if let Some(v) = self.gravity {
            em.gravity = v.into();
        }
        if let Some(shape) = &self.shape {
            em.shape = match shape {
                EmitterShape::Point => render::EmitterShape::Point,
                EmitterShape::Sphere { radius, surface } => render::EmitterShape::Sphere {
                    radius: *radius,
                    surface: surface.unwrap_or(false),
                },
                EmitterShape::Cone {
                    angle_degrees,
                    radius,
                } => render::EmitterShape::Cone {
                    angle_degrees: *angle_degrees,
                    radius: *radius,
                },
                EmitterShape::Ring { radius, inner } => render::EmitterShape::Ring {
                    inner: inner.unwrap_or(0.0),
                    radius: *radius,
                },
                EmitterShape::Box { half_extents } => render::EmitterShape::Box {
                    half_extents: (*half_extents).into(),
                },
                EmitterShape::Mesh { mesh: m } => render::EmitterShape::Mesh {
                    mesh: mesh(m, links)?,
                },
                EmitterShape::Spline { points, closed } => {
                    if !(2..=render::MAX_SPLINE_POINTS).contains(&points.len()) {
                        return Err("a spline has 2..=8 points".into());
                    }
                    let mut native = [glam::Vec3::ZERO; render::MAX_SPLINE_POINTS];
                    for (target, p) in native.iter_mut().zip(points) {
                        *target = (*p).into();
                    }
                    render::EmitterShape::Spline {
                        points: native,
                        count: points.len() as u32,
                        closed: closed.unwrap_or(false),
                    }
                }
            };
        }
        if let Some(v) = &self.bursts {
            em.bursts = v
                .iter()
                .map(|b| render::Burst {
                    time: b.time,
                    count: b.count,
                    cycles: b.cycles.unwrap_or(1),
                    interval: b.interval.unwrap_or(0.0),
                })
                .collect();
        }
        if let Some(v) = &self.size_over_life {
            em.size_over_life = curve_input(v)?;
        }
        if let Some(v) = &self.color_over_life {
            em.color_over_life = color_curve(&v.0)?;
        }
        if let Some(v) = &self.random_color_over_life {
            em.random_color_over_life = Some(color_curve(&v.0)?);
        }
        for (input, target) in [
            (&self.height_over_life, &mut em.height_over_life),
            (&self.speed_over_life, &mut em.speed_over_life),
            (&self.spin_over_life, &mut em.spin_over_life),
            (&self.rate_over_time, &mut em.rate_over_time),
        ] {
            *target = input.as_ref().map(curve_input).transpose()?;
        }
        if let Some(v) = &self.noise {
            em.noise.strength = v.strength;
            if let Some(f) = v.frequency {
                em.noise.frequency = f;
            }
            if let Some(s) = v.scroll {
                em.noise.scroll = s;
            }
        }
        if let Some(v) = &self.texture {
            em.texture = (links.texture)(&v.id)?;
        }
        if let Some(v) = &self.sheet {
            if v.directions.unwrap_or(1) > 1 && (self.texture.is_none() || self.effect.is_some()) {
                return Err("directional sheets need a texture without an effect material".into());
            }
            em.sheet = render::SpriteSheet {
                columns: v.columns,
                rows: v.rows,
                frames: v.frames.unwrap_or(0),
                directions: v.directions.unwrap_or(1),
                mode: v.mode.as_ref().map(sheet_mode).unwrap_or_default(),
                blend: v.blend.unwrap_or(false),
            };
        }
        if let Some(v) = &self.array {
            if self.sheet.is_some() {
                return Err("particles use a sheet or an array, not both".into());
            }
            em.array = (links.array)(&v.asset.id)?;
            em.sheet.columns = 1;
            em.sheet.rows = 1;
            em.sheet.frames = v.layers.unwrap_or(0);
            em.sheet.mode = v.mode.as_ref().map(sheet_mode).unwrap_or_default();
        }
        em.look = self.look.as_ref().map(FxLookInput::native);
        if let Some(v) = &self.space {
            em.space = match v {
                Space::World => render::SimulationSpace::World,
                Space::Local => render::SimulationSpace::Local,
            };
        }
        if let Some(v) = &self.align {
            em.align = match v {
                Align::Camera => render::ParticleAlign::Camera,
                Align::Velocity { stretch } => render::ParticleAlign::Velocity {
                    stretch: stretch.unwrap_or(0.05),
                },
                Align::Upright { axis } => render::ParticleAlign::Upright {
                    axis: (*axis).into(),
                },
                Align::Facing { normal } => render::ParticleAlign::Facing {
                    normal: (*normal).into(),
                },
            };
            let axis = match em.align {
                render::ParticleAlign::Upright { axis } => Some(axis),
                render::ParticleAlign::Facing { normal } => Some(normal),
                _ => None,
            };
            if axis.is_some_and(|a| a.length_squared() < 1e-12) {
                return Err("particle alignment needs a nonzero axis".into());
            }
        }
        if let Some(v) = &self.collision {
            let d = render::ParticleCollision::default();
            em.collision = Some(render::ParticleCollision {
                bounce: v.bounce.unwrap_or(d.bounce),
                friction: v.friction.unwrap_or(d.friction),
                die: v.die.unwrap_or(false),
                against: match v.against.as_ref() {
                    None => d.against,
                    Some(CollisionTarget::Depth) => render::CollisionTarget::Depth,
                    Some(CollisionTarget::Colliders) => render::CollisionTarget::Colliders,
                },
            });
        }
        if let Some(v) = &self.render {
            em.render = match v {
                ParticleRender::Billboard => render::ParticleRender::Billboard,
                ParticleRender::Sprite { layer } => render::ParticleRender::Sprite {
                    layer: layer.unwrap_or(0),
                },
                ParticleRender::Mesh { mesh: m } => render::ParticleRender::Mesh {
                    mesh: mesh(m, links)?,
                },
            };
        }
        if self.array.is_some() && !matches!(em.render, render::ParticleRender::Sprite { .. }) {
            return Err("a texture array needs sprite rendering".into());
        }
        if let Some(v) = &self.events {
            for event in v {
                let event = match event {
                    ParticleEvent::Birth => render::ParticleEventKind::Birth,
                    ParticleEvent::Death => render::ParticleEventKind::Death,
                    ParticleEvent::Collision => render::ParticleEventKind::Collision,
                };
                if !em.events.contains(&event) {
                    em.events.push(event);
                }
            }
        }
        if let Some(v) = &self.sub_emitters {
            if v.len() > render::MAX_SUB_EMITTERS {
                return Err("at most 4 sub-emitters".into());
            }
            for s in v {
                let trigger = match s.trigger {
                    Trigger::Birth => render::SubTrigger::Event(render::ParticleEventKind::Birth),
                    Trigger::Death => render::SubTrigger::Event(render::ParticleEventKind::Death),
                    Trigger::Collision => {
                        render::SubTrigger::Event(render::ParticleEventKind::Collision)
                    }
                    Trigger::Life => render::SubTrigger::Life,
                };
                let count = if trigger == render::SubTrigger::Life {
                    if s.count.is_some() {
                        return Err(
                            "a life sub-emitter runs its own emission, without count".into()
                        );
                    }
                    0
                } else {
                    s.count
                        .filter(|n| (1..=4096).contains(n))
                        .ok_or("an event sub-emitter needs count 1..=4096")?
                };
                if let Some(emitter) = (links.emitter)(&s.emitter.id)? {
                    em.sub_emitters.push(render::SubEmitter {
                        trigger,
                        emitter,
                        count,
                        inherit_velocity: s.inherit_velocity.unwrap_or(0.0),
                    });
                }
            }
        }
        if let Some(v) = &self.effect {
            em.effect = (links.effect)(match v {
                EffectInputOrRef::Ref(r) => &r.id,
                EffectInputOrRef::Inline(_) => inline_effect,
            })?;
        }
        if let Some(v) = &self.trail {
            em.trail = Some(render::ParticleTrail {
                lifetime: v.lifetime,
                width: v.width.unwrap_or(1.0),
                head: v.head.unwrap_or(true),
            });
        }
        if let Some(v) = &self.attractors {
            em.attractors = v
                .iter()
                .map(|a| render::Attractor {
                    position: a.position.into(),
                    strength: a.strength,
                    radius: a.radius.unwrap_or(0.0),
                    swirl: a.swirl.unwrap_or(0.0),
                })
                .collect();
        }
        em.seek = self.seek;
        if let Some(v) = &self.field {
            em.field = Some(match v {
                ParticleField::Curl {
                    strength,
                    frequency,
                    scroll,
                } => render::VectorField::Curl {
                    strength: *strength,
                    frequency: frequency.unwrap_or(0.5),
                    scroll: scroll.unwrap_or(0.2),
                },
                ParticleField::Asset {
                    asset,
                    strength,
                    size,
                } => field(asset, *strength, *size)?,
                ParticleField::Grid {
                    cells,
                    size,
                    strength,
                    vectors,
                } => render::VectorField::Grid {
                    cells: *cells,
                    size: *size,
                    strength: *strength,
                    vectors: vectors.iter().map(|v| (*v).into()).collect(),
                },
            });
        }
        if let Some(budget) = self.emission_budget {
            if !matches!(em.look(), render::FxLook::Emissive { .. }) {
                return Err("emissionBudget needs an emissive look".into());
            }
            if !budget.is_finite() || budget <= 0.0 || em.rate_over_distance > 0.0 {
                return Err(
                    "emissionBudget needs a positive finite value and time-based emission".into(),
                );
            }
            // Bake into both gradients so runtime colour bindings and random
            // interpolation retain the same scale on CPU and GPU.
            let alive = em.estimated_alive();
            if alive > budget {
                let scale = budget / alive;
                for curve in
                    std::iter::once(&mut em.color_over_life).chain(&mut em.random_color_over_life)
                {
                    for (_, color) in &mut curve.keys {
                        for channel in &mut color[..3] {
                            *channel *= scale;
                        }
                    }
                }
            }
        }
        em.validate()?;
        Ok(em)
    }
}

/// An inline emitter or effect declared directly inside a `file.vfx` node,
/// lowered at cook time to a derived asset (`<vfx_id>#emitter-N` or `<vfx_id>#effect-N`).
pub enum InlineVfxAsset<'a> {
    /// Its id, and the id of the effect material written inside it.
    Emitter(String, String, &'a ParticlesInput),
    Effect(String, &'a EffectInput),
    /// Of an element that is made of others.
    Made(String, Box<EffectInput>),
}

/// An optional value, `default` without one.
fn color_or(input: &Option<ColorInput>, default: [f32; 4]) -> Result<[f32; 4], String> {
    input
        .as_ref()
        .map_or(Ok(default), ColorInput::resolve_default)
}

fn value_or(input: &Option<EffectValue>, default: f32) -> Result<render::EffectValue, String> {
    input
        .as_ref()
        .map_or(Ok(render::EffectValue::Constant(default)), value)
}

impl VfxShape {
    fn native(&self) -> og_bundle::vfx::VfxShape {
        use og_bundle::vfx::VfxShape as S;
        use render::EffectShape as G;
        match self {
            VfxShape::Sphere => S::Sphere,
            VfxShape::Quad => S::Quad,
            VfxShape::Box => S::Box,
            VfxShape::Cylinder => S::Cylinder,
            VfxShape::Model { asset } => S::Model(asset.id.clone()),
            VfxShape::Ring { ring } => S::Ring(ring.as_ref().map(|r| {
                let mut n = render::EffectRing::default();
                macro_rules! set { ($($f:ident),*) => { $(if let Some(v) = r.$f { n.$f = v; })* }; }
                set!(inner, band, height, start, length, width, segments, colors);
                n
            })),
            VfxShape::Spikes {
                count,
                spread,
                radius,
                height,
                width,
                lean,
                jag,
                broken,
                seed,
            } => S::Generated(G::Spikes {
                count: count.unwrap_or(9),
                spread: spread.unwrap_or(150.0),
                radius: radius.unwrap_or([0.3, 1.0]),
                height: height.unwrap_or([0.6, 3.0]),
                width: width.unwrap_or([0.3, 0.8]),
                lean: lean.unwrap_or([5.0, 45.0]),
                jag: jag.unwrap_or(0.7),
                broken: broken.unwrap_or(0.6),
                seed: seed.unwrap_or(0),
            }),
            VfxShape::Cracks {
                count,
                spread,
                length,
                width,
                jag,
                branches,
                seed,
            } => S::Generated(G::Cracks {
                count: count.unwrap_or(7),
                spread: spread.unwrap_or(360.0),
                length: length.unwrap_or([1.5, 3.0]),
                width: width.unwrap_or(0.2),
                jag: jag.unwrap_or(0.6),
                branches: branches.unwrap_or(2),
                seed: seed.unwrap_or(0),
            }),
            VfxShape::Spiral {
                count,
                turns,
                radius,
                height,
                width,
                peak,
                tilt,
            } => S::Generated(G::Spiral {
                count: count.unwrap_or(1),
                turns: turns.unwrap_or(0.5),
                radius: radius.unwrap_or([1.0; 2]),
                height: height.unwrap_or([0.0; 2]),
                width: width.unwrap_or(0.4),
                peak: peak.unwrap_or(0.5),
                tilt: tilt.unwrap_or(0.0),
            }),
            VfxShape::Rays {
                count,
                spread,
                inner,
                length,
                width,
                seed,
            } => S::Generated(G::Rays {
                count: count.unwrap_or(24),
                spread: spread.unwrap_or(360.0),
                inner: inner.unwrap_or(0.0),
                length: length.unwrap_or([0.4, 2.0]),
                width: width.unwrap_or(0.06),
                seed: seed.unwrap_or(0),
            }),
        }
    }
}

/// What a contact looks for and leaves, from its author fields.
fn contact(
    vfx: &Option<ContentRef>,
    radius: &Option<f32>,
    every: &Option<f32>,
    layers: &Option<u32>,
) -> og_bundle::vfx::VfxContact {
    og_bundle::vfx::VfxContact {
        vfx: vfx.as_ref().map(|r| r.id.clone()),
        radius: radius.unwrap_or(0.0),
        every: every.unwrap_or(0.0),
        layers: layers.unwrap_or(0),
    }
}

impl VfxPushInput {
    fn native(this: Option<&Self>) -> og_bundle::vfx::VfxPush {
        use og_bundle::vfx::VfxPush;
        match this {
            None | Some(Self::Outward) => VfxPush::Outward,
            Some(Self::Up) => VfxPush::Up,
            Some(Self::Around) => VfxPush::Around,
        }
    }
}

impl VfxSurfaceInput {
    fn native(input: Option<&Self>) -> og_bundle::vfx::VfxSurface {
        let id = |r: Option<&ContentRef>| r.map(|r| r.id.clone());
        let arm = id(input.and_then(|s| s.arm.as_ref()));
        og_bundle::vfx::VfxSurface {
            color: input.and_then(|s| s.color).unwrap_or([1.0; 3]),
            map: id(input.and_then(|s| s.map.as_ref())),
            normal: id(input.and_then(|s| s.normal.as_ref())),
            roughness: input.and_then(|s| s.roughness).unwrap_or(1.0),
            metalness: input.and_then(|s| s.metalness).unwrap_or(if arm.is_some() {
                1.0
            } else {
                0.0
            }),
            arm,
            tile: input.and_then(|s| s.tile).unwrap_or([1.0; 2]),
        }
    }
}

impl VfxInput {
    /// A time written in seconds or against one of the effect's events.
    fn seconds(&self, time: &VfxTime) -> Result<f32, String> {
        let (name, beside) = match time {
            VfxTime::Seconds(s) => return Ok(*s),
            VfxTime::Event(name) => (name, 0.0),
            VfxTime::Beside((name, s)) => (name, *s),
        };
        let events = || self.events.iter().flatten();
        let mut named = events().filter(|e| &e.name == name);
        match (named.next(), named.next()) {
            (Some(e), None) => Ok(e.time + beside),
            (Some(_), Some(_)) => Err(format!(
                "is written against event '{name}', which the effect has twice: name an event it has once"
            )),
            (None, _) => Err(format!(
                "is written against event '{name}', which the effect does not have: name one of [{}]",
                events()
                    .map(|e| e.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            )),
        }
    }

    /// Resolve timeline parameters and native element fields. Refuses inline
    /// emitter/effect declarations when called without a parent VFX ID; use
    /// [`Self::build_with_inlines`] in the cooker.
    pub fn build(&self) -> Result<og_bundle::vfx::Vfx, String> {
        let (vfx, inlines) = self.build_inner(None)?;
        debug_assert!(inlines.is_empty());
        Ok(vfx)
    }

    /// Resolve timeline parameters and native element fields, lowering any
    /// inline emitter/effect nodes to deterministic derived IDs under `vfx_id`.
    pub fn build_with_inlines<'a>(
        &'a self,
        vfx_id: &str,
    ) -> Result<(og_bundle::vfx::Vfx, Vec<InlineVfxAsset<'a>>), String> {
        self.build_inner(Some(vfx_id))
    }

    fn build_inner<'a>(
        &'a self,
        vfx_id: Option<&str>,
    ) -> Result<(og_bundle::vfx::Vfx, Vec<InlineVfxAsset<'a>>), String> {
        use og_bundle::vfx as native;
        let mut params = Vec::<native::VfxParam>::new();
        for p in self.params.iter().flatten() {
            params.push(native::VfxParam {
                name: p.name.clone(),
                default: p.default,
            });
        }
        let parameter = |name: &Option<String>| {
            name.as_ref()
                .map(|name| {
                    params.iter().position(|p| &p.name == name).ok_or_else(|| {
                        let declared: Vec<&str> = params.iter().map(|p| p.name.as_str()).collect();
                        format!(
                            "vfx param '{name}' is not declared: name one of [{}], or declare it in `params`",
                            declared.join(", ")
                        )
                    })
                })
                .transpose()
        };
        let mut elements = Vec::new();
        let mut inlines = Vec::new();
        for (el_idx, input) in self.elements.iter().enumerate() {
            use VfxNode as N;
            use native::VfxKind as K;
            let mut stretch = None;
            let mut color_source = None;
            let mut resolve_color = |c: &Option<ColorInput>| -> Result<[f32; 4], String> {
                match c {
                    None => Ok([1.0; 4]),
                    Some(v) => {
                        color_source = v.source();
                        v.resolve_default()
                    }
                }
            };
            let resolve_emitter = |src: &'a EmitterInputOrRef,
                                   inlines: &mut Vec<InlineVfxAsset<'a>>|
             -> Result<String, String> {
                match src {
                    EmitterInputOrRef::Ref(r) => Ok(r.id.clone()),
                    EmitterInputOrRef::Inline(em) => {
                        let parent = vfx_id.ok_or_else(|| {
                            format!(
                                "element {el_idx} (emitter): inline emitter requires a parent VFX id"
                            )
                        })?;
                        let derived = format!("{parent}#emitter-{el_idx}");
                        let effect = format!("{parent}#effect-{el_idx}");
                        if let Some(e) = em.inline_effect() {
                            inlines.push(InlineVfxAsset::Effect(effect.clone(), e));
                        }
                        inlines.push(InlineVfxAsset::Emitter(derived.clone(), effect, em));
                        Ok(derived)
                    }
                }
            };
            let resolve_effect = |src: &'a EffectInputOrRef,
                                  inlines: &mut Vec<InlineVfxAsset<'a>>|
             -> Result<String, String> {
                match src {
                    EffectInputOrRef::Ref(r) => Ok(r.id.clone()),
                    EffectInputOrRef::Inline(ef) => {
                        let parent = vfx_id.ok_or_else(|| {
                            format!("element {el_idx}: inline effect requires a parent VFX id")
                        })?;
                        let derived = format!("{parent}#effect-{el_idx}");
                        inlines.push(InlineVfxAsset::Effect(derived.clone(), ef));
                        Ok(derived)
                    }
                }
            };
            let kind = match &input.node {
                N::Emitter {
                    asset,
                    seed,
                    brightness,
                } => K::Emitter {
                    id: resolve_emitter(asset, &mut inlines)?,
                    seed: seed.unwrap_or(0),
                    brightness: (brightness.as_ref().map(value).transpose()?)
                        .unwrap_or(render::EffectValue::Constant(1.0)),
                },
                N::Mesh {
                    shape,
                    effect,
                    size,
                    scale,
                    spin,
                    color,
                    look,
                    face_camera,
                    along,
                    stretch: s,
                } => {
                    stretch = parameter(s)?;
                    K::Mesh {
                        shape: shape.native(),
                        effect: resolve_effect(effect, &mut inlines)?,
                        size: size.unwrap_or([1.0; 3]).into(),
                        scale: scale
                            .as_ref()
                            .map(value)
                            .transpose()?
                            .unwrap_or(render::EffectValue::Constant(1.0)),
                        spin: spin.unwrap_or([0.0; 3]).into(),
                        color: resolve_color(color)?,
                        look: look
                            .as_ref()
                            .map_or(render::FxLook::EMISSIVE, EffectLookInput::native),
                        facing: match along.map(glam::Vec3::from) {
                            Some(_) if *face_camera == Some(true) => {
                                return Err(format!(
                                    "element {} (mesh) has both `along` and `faceCamera`: keep `along` to aim it, `faceCamera` to turn it flat to the camera",
                                    elements.len()
                                ));
                            }
                            Some(d) if !d.is_finite() || d.length_squared() < 1e-12 => {
                                return Err(format!(
                                    "element {} (mesh) runs `along` no direction: write one, [0, 0, 1] is ahead",
                                    elements.len()
                                ));
                            }
                            Some(d) => og_bundle::vfx::VfxFacing::Along(d),
                            None if *face_camera == Some(true) => og_bundle::vfx::VfxFacing::Camera,
                            None => og_bundle::vfx::VfxFacing::Fixed,
                        },
                    }
                }
                N::Shaft {
                    radius,
                    height,
                    color,
                    brightness,
                    fade,
                    streaks,
                    rise,
                    scale,
                } => {
                    let height = height.unwrap_or(6.0);
                    let up = -rise.unwrap_or(0.8) / height.max(0.1);
                    let mut effect: EffectInput = serde_json::from_value(serde_json::json!({
                        "fresnel": { "power": 1.6, "invert": true },
                        "softDepth": 0.5,
                        "doubleSided": true,
                        "erosion": streaks.unwrap_or(0.4),
                        "erosionSoftness": 1.0,
                        "noise": { "uv": { "tile": [4.0, height * 0.08], "scroll": [0.0, up] } },
                    }))
                    .map_err(|e| e.to_string())?;
                    effect.intensity = brightness.clone();
                    let parent = vfx_id.ok_or_else(|| {
                        format!("element {el_idx}: a shaft requires a parent VFX id")
                    })?;
                    let derived = format!("{parent}#effect-{el_idx}");
                    inlines.push(InlineVfxAsset::Made(derived.clone(), Box::new(effect)));
                    K::Mesh {
                        shape: og_bundle::vfx::VfxShape::Generated(render::EffectShape::Column {
                            radius: radius.unwrap_or([0.8; 2]),
                            height,
                            fade: fade.unwrap_or([0.05, 0.7]),
                        }),
                        effect: derived,
                        size: [1.0; 3].into(),
                        scale: value_or(scale, 1.0)?,
                        spin: [0.0; 3].into(),
                        color: resolve_color(color)?,
                        look: render::FxLook::EMISSIVE,
                        facing: Default::default(),
                    }
                }
                N::Trail {
                    effect,
                    width,
                    lifetime,
                    color,
                    tail_color,
                    look,
                    orbit,
                    rise,
                    ground,
                } => K::Trail {
                    effect: effect
                        .as_ref()
                        .map(|e| resolve_effect(e, &mut inlines))
                        .transpose()?,
                    width: width.unwrap_or([0.2, 0.0]),
                    lifetime: lifetime.unwrap_or(0.4),
                    color: resolve_color(color)?,
                    tail_color: tail_color
                        .as_ref()
                        .map(ColorInput::resolve_default)
                        .transpose()?,
                    look: look
                        .as_ref()
                        .map_or(render::FxLook::EMISSIVE, EffectLookInput::native),
                    orbit: orbit.unwrap_or([0.0; 2]),
                    rise: rise.unwrap_or(0.0),
                    ground: ground.unwrap_or(0.0),
                },
                N::Beam {
                    effect,
                    to,
                    width,
                    color,
                    look,
                    segments,
                    jitter,
                    jitter_rate,
                    forks,
                    contact: meets,
                    stretch: s,
                } => {
                    stretch = parameter(s)?;
                    let to: glam::Vec3 = to.unwrap_or([0.0, 1.0, 0.0]).into();
                    let forks = forks.unwrap_or(0);
                    let jitter = jitter.unwrap_or(if forks > 0 { to.length() * 0.05 } else { 0.0 });
                    let bent = forks > 0 || jitter > 0.0;
                    K::Beam {
                        effect: effect
                            .as_ref()
                            .map(|e| resolve_effect(e, &mut inlines))
                            .transpose()?,
                        to,
                        width: width.unwrap_or(0.2),
                        color: resolve_color(color)?,
                        look: look
                            .as_ref()
                            .map_or(render::FxLook::EMISSIVE, EffectLookInput::native),
                        path: render::BeamPath {
                            segments: segments.unwrap_or(if bent { 32 } else { 1 }),
                            jitter,
                            jitter_rate: jitter_rate.unwrap_or(60.0),
                            forks,
                        },
                        contact: meets
                            .as_ref()
                            .map(|c| contact(&c.vfx, &c.radius, &c.every, &c.layers)),
                    }
                }
                N::Light {
                    color,
                    intensity,
                    distance,
                    exposure_weight,
                    cast_shadow,
                } => {
                    let resolved = match color {
                        None => [1.0; 3],
                        Some(v) => {
                            color_source = v.source();
                            v.resolve_default()?
                        }
                    };
                    K::Light {
                        color: resolved,
                        intensity: intensity
                            .as_ref()
                            .map(value)
                            .transpose()?
                            .unwrap_or(render::EffectValue::Constant(1.0)),
                        distance: distance.unwrap_or(5.0),
                        exposure_weight: exposure_weight.unwrap_or(0.0),
                        cast_shadow: cast_shadow.unwrap_or(false),
                    }
                }
                N::Decal {
                    uv,
                    size,
                    fade,
                    color,
                    texture,
                    normal,
                    normal_scale,
                    emissive,
                    exposure_weight,
                    roughness,
                    metallic,
                    wet,
                    angle_fade,
                    turn,
                } => K::Decal {
                    uv: uv.unwrap_or([0.0, 0.0, 1.0, 1.0]),
                    size: size.unwrap_or([1.0; 3]).into(),
                    fade: fade.unwrap_or(0.0),
                    color: resolve_color(color)?,
                    texture: texture.as_ref().map(|r| r.id.clone()),
                    normal: normal.as_ref().map(|r| r.id.clone()),
                    normal_scale: normal_scale.unwrap_or(1.0),
                    emissive: emissive.unwrap_or([0.0; 3]),
                    exposure_weight: exposure_weight.unwrap_or(0.0),
                    roughness: roughness.unwrap_or(-1.0),
                    metallic: metallic.unwrap_or(-1.0),
                    wet: wet.unwrap_or(false),
                    angle_fade: angle_fade.unwrap_or(75.0),
                    turn: turn.unwrap_or([0.0; 2]),
                },
                N::Glow {
                    size,
                    color,
                    stretch: s,
                } => {
                    stretch = parameter(s)?;
                    K::Glow {
                        size: size
                            .as_ref()
                            .map(value)
                            .transpose()?
                            .unwrap_or(render::EffectValue::Constant(1.0)),
                        color: resolve_color(color)?,
                    }
                }
                N::Solid {
                    shape,
                    surface,
                    size,
                    scale,
                    spin,
                    fade,
                } => K::Solid {
                    shape: shape.native(),
                    surface: VfxSurfaceInput::native(surface.as_ref()),
                    size: size.unwrap_or([1.0; 3]).into(),
                    scale: value_or(scale, 1.0)?,
                    spin: spin.unwrap_or([0.0; 3]).into(),
                    fade: fade.unwrap_or(0.0),
                },
                N::Debris {
                    shape,
                    surface,
                    proportions,
                    count,
                    size,
                    speed,
                    spread,
                    radius,
                    spin,
                    bounce,
                    fade,
                } => K::Debris(native::VfxDebris {
                    shape: shape.as_ref().map(VfxShape::native),
                    surface: VfxSurfaceInput::native(surface.as_ref()),
                    proportions: proportions.unwrap_or([1.0; 3]),
                    count: count.unwrap_or(12),
                    size: size.unwrap_or([0.06, 0.2]),
                    speed: speed.unwrap_or([3.0, 7.0]),
                    spread: spread.unwrap_or(60.0),
                    radius: radius.unwrap_or(0.2),
                    spin: spin.unwrap_or(720.0),
                    bounce: bounce.unwrap_or(0.2),
                    fade: fade.unwrap_or(0.4),
                }),
                N::Body {
                    effect,
                    color,
                    look,
                    lift,
                    whole,
                    outline,
                    dissolve,
                } => K::Body(native::VfxBody {
                    effect: effect
                        .as_ref()
                        .map(|e| resolve_effect(e, &mut inlines))
                        .transpose()?,
                    color: resolve_color(color)?,
                    look: look
                        .as_ref()
                        .map_or(render::FxLook::EMISSIVE, EffectLookInput::native),
                    lift: value_or(lift, 0.0)?,
                    whole: whole.unwrap_or(false),
                    outline: outline
                        .as_ref()
                        .map(|l| -> Result<_, String> {
                            Ok(native::VfxOutline {
                                width: value_or(&l.width, 2.0)?,
                                color: color_or(&l.color, [1.0; 4])?,
                            })
                        })
                        .transpose()?,
                    dissolve: dissolve
                        .as_ref()
                        .map(|d| -> Result<_, String> {
                            let width = if d.edge.is_some() { 0.1 } else { 0.0 };
                            Ok(native::VfxDissolve {
                                amount: value(&d.amount)?,
                                grain: d.grain.unwrap_or(0.08),
                                edge: color_or(&d.edge, [1.0; 4])?,
                                edge_width: d.edge_width.unwrap_or(width),
                            })
                        })
                        .transpose()?,
                }),
                N::Wind {
                    push,
                    strength,
                    radius,
                    band,
                } => K::Field(native::VfxField {
                    what: native::VfxFieldKind::Wind {
                        push: VfxPushInput::native(push.as_ref()),
                        band: band.unwrap_or(0.0),
                    },
                    strength: value_or(strength, 10.0)?,
                    radius: value_or(radius, 6.0)?,
                }),
                N::Force {
                    push,
                    strength,
                    radius,
                    fade,
                } => K::Field(native::VfxField {
                    what: native::VfxFieldKind::Force {
                        push: VfxPushInput::native(push.as_ref()),
                        fade: fade.unwrap_or(1.0),
                    },
                    strength: value_or(strength, 20.0)?,
                    radius: value_or(radius, 3.0)?,
                }),
                N::Fog {
                    color,
                    density,
                    scattering,
                    radius,
                    size,
                    fade,
                } => {
                    let color = match color {
                        None => [1.0; 3],
                        Some(v) => {
                            color_source = v.source();
                            v.resolve_default()?
                        }
                    };
                    K::Field(native::VfxField {
                        what: native::VfxFieldKind::Fog {
                            color,
                            scattering: scattering.unwrap_or(0.8),
                            fade: fade.unwrap_or(1.0),
                            size: *size,
                        },
                        strength: value_or(density, 0.3)?,
                        radius: value_or(radius, 2.0)?,
                    })
                }
                N::Water {
                    footprint,
                    strength,
                    radius,
                    band,
                    length,
                    direction,
                    splash,
                } => {
                    use VfxFootprintInput as I;
                    use native::VfxFootprint as F;
                    let footprint = match (footprint, band, length) {
                        (None | Some(I::Disc), None, None) => F::Disc,
                        (Some(I::Ring), band, None) => F::Ring(band.unwrap_or(1.0)),
                        (Some(I::Strip), None, length) => F::Strip(length.unwrap_or(4.0)),
                        (_, Some(_), _) => {
                            return Err("a band on water that is no ring: write footprint: 'ring', or leave the band out".into());
                        }
                        (_, _, Some(_)) => {
                            return Err("a length on water that is no strip: write footprint: 'strip', or leave the length out".into());
                        }
                    };
                    K::Field(native::VfxField {
                        what: native::VfxFieldKind::Water {
                            footprint,
                            direction: direction.unwrap_or([0.0, -1.0, 0.0]),
                            splash: splash.unwrap_or(0.5),
                        },
                        strength: value_or(strength, 1.0)?,
                        radius: value_or(radius, 1.0)?,
                    })
                }
                N::Shake { trauma } => K::Shake {
                    trauma: trauma.unwrap_or(0.2),
                },
                N::Contact {
                    to,
                    vfx,
                    radius,
                    every,
                    layers,
                } => K::Contact {
                    contact: contact(vfx, radius, every, layers),
                    to: to.map(Into::into),
                },
                N::HitStop {} => K::HitStop,
                N::SlowMotion { pace } => K::SlowMotion {
                    pace: value_or(pace, 0.2)?,
                },
                N::Screen {
                    flash,
                    color,
                    blur,
                    aberration,
                    lens,
                    brightness,
                    contrast,
                    saturation,
                    invert,
                    vignette,
                    reach,
                } => K::Screen(native::VfxScreen {
                    flash: value_or(flash, 0.0)?,
                    color: color.unwrap_or([1.0; 3]),
                    blur: value_or(blur, 0.0)?,
                    aberration: value_or(aberration, 0.0)?,
                    lens: value_or(lens, 0.0)?,
                    brightness: value_or(brightness, 0.0)?,
                    contrast: value_or(contrast, 0.0)?,
                    saturation: value_or(saturation, 0.0)?,
                    invert: value_or(invert, 0.0)?,
                    vignette: value_or(vignette, 0.0)?,
                    reach: reach.unwrap_or(0.0),
                }),
                N::Sound {
                    asset,
                    volume,
                    pitch,
                } => K::Sound {
                    id: asset.id.clone(),
                    volume: volume.unwrap_or(1.0),
                    pitch: pitch.unwrap_or([1.0; 2]),
                },
                N::Flipbook {
                    asset,
                    size,
                    fill,
                    along,
                    color,
                    blend,
                } => K::Flipbook {
                    id: asset.id.clone(),
                    size: match (size, fill) {
                        (Some(_), Some(true)) => {
                            return Err(format!(
                                "element {} (flipbook) has both `size` and `fill`: a drawing that fills the screen has no size, omit it",
                                elements.len()
                            ));
                        }
                        _ => size.unwrap_or(1.0),
                    },
                    fill: match (fill.unwrap_or(false), &blend) {
                        (true, Some(SpriteBlend::Additive)) => {
                            return Err(format!(
                                "element {} (flipbook) fills the screen with `blend` additive: a drawing over the whole picture covers it by its alpha, omit `blend`",
                                elements.len()
                            ));
                        }
                        (fill, _) => fill,
                    },
                    along: match along.map(glam::Vec3::from) {
                        Some(_) if *fill == Some(true) => {
                            return Err(format!(
                                "element {} (flipbook) has both `along` and `fill`: a drawing that fills the screen has no direction, omit it",
                                elements.len()
                            ));
                        }
                        Some(d) if !d.is_finite() || d.length_squared() < 1e-12 => {
                            return Err(format!(
                                "element {} (flipbook) runs `along` no direction: write one, [0, 0, 1] is ahead",
                                elements.len()
                            ));
                        }
                        d => d,
                    },
                    color: resolve_color(color)?,
                    look: match blend {
                        Some(SpriteBlend::Additive) => render::FxLook::EMISSIVE,
                        _ => render::FxLook::SOLID,
                    },
                },
            };
            let n = elements.len();
            let moment = |t: &Option<VfxTime>| {
                t.as_ref()
                    .map(|t| self.seconds(t))
                    .transpose()
                    .map_err(|e| format!("element {n} ({}) {e}", kind.name()))
            };
            let at = moment(&input.at)?.unwrap_or(0.0);
            let life = match (input.life, moment(&input.until)?) {
                (Some(_), Some(_)) => {
                    return Err(format!(
                        "element {n} ({}) has both `life` and `until`: write one",
                        kind.name()
                    ));
                }
                _ if matches!(kind, K::Shake { .. } | K::Sound { .. }) => 0.0,
                (Some(l), None) => l,
                (None, Some(until)) if until >= at => until - at,
                (None, Some(until)) => {
                    return Err(format!(
                        "element {n} ({}) ends (`until` {until} s) before it starts (`at` {at} s): write an `until` of {at} or more",
                        kind.name()
                    ));
                }
                (None, None) if matches!(kind, K::Emitter { .. } | K::Flipbook { .. }) => 0.0,
                _ => {
                    return Err(format!(
                        "element {n} ({}) needs a `life` or an `until`: write how long it lasts",
                        kind.name()
                    ));
                }
            };
            elements.push(native::VfxElement {
                muted: false,
                at,
                life,
                offset: input.offset.unwrap_or([0.0; 3]).into(),
                rotate: input.rotate.unwrap_or([0.0; 3]).into(),
                velocity: input.velocity.unwrap_or([0.0; 3]).into(),
                acceleration: input.acceleration.unwrap_or([0.0; 3]).into(),
                when: parameter(&input.when)?,
                amount: parameter(&input.amount)?,
                stretch,
                color_source,
                kind,
            });
        }
        let mut events = Vec::<native::VfxEventKey>::new();
        for e in self.events.iter().flatten() {
            events.push(native::VfxEventKey {
                time: e.time,
                name: e.name.clone(),
            });
        }
        og_core::sort::sort_by_key(&mut events, |e| e.time.to_bits());
        let vfx = native::Vfx {
            duration: self.duration,
            looping: self.looping.unwrap_or(false),
            sustain: self.sustain,
            events,
            elements,
            params,
        };
        vfx.validate()?;
        Ok((vfx, inlines))
    }
}
