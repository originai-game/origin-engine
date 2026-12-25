//! Checked FX declarations compile to native fields and typed resource tables.
//! Runtime loading only binds those resources to host handles.
use super::fx_field;
use super::*;
use crate::format::{self, Area, BlobKind};
use og_blob::BlobWriter;
use og_bundle::fx::cooked::{Effect, Emitter, Resource};

/// Native boundary shared by checked author inputs and external importers.
#[derive(Clone, Debug, PartialEq)]
pub enum Prepared {
    Emitter(Emitter),
    Effect(Effect),
    Vfx(og_bundle::vfx::Vfx),
}

impl Prepared {
    /// Resolves any semantic Look / Mood colour bindings (`color_source`)
    /// against `ctx` while preserving `color_source` for dynamic runtime look swaps.
    pub(crate) fn resolve_colors(&mut self, ctx: &og_render_data::LookColorContext) {
        match self {
            Self::Vfx(v) => v.resolve_colors(ctx),
            Self::Effect(e) => {
                if let Some(src) = e.data.color_source {
                    e.data.color = src.resolve(ctx);
                }
            }
            Self::Emitter(em) => {
                if let Some(src) = em.data.color_source {
                    em.data.color = src.resolve(ctx);
                }
            }
        }
    }

    fn bytes(&self) -> Result<Vec<u8>, String> {
        match self {
            Self::Emitter(v) => v.to_bytes(),
            Self::Effect(v) => v.to_bytes(),
            Self::Vfx(v) => v.to_bytes(),
        }
    }

    pub(crate) fn references(&self) -> Vec<String> {
        match self {
            Self::Emitter(v) => v
                .resources
                .iter()
                .filter_map(Resource::asset)
                .map(str::to_owned)
                .collect(),
            Self::Effect(v) => v
                .resources
                .iter()
                .filter_map(Resource::asset)
                .map(str::to_owned)
                .collect(),
            Self::Vfx(v) => {
                let r = v.references();
                [
                    r.emitters,
                    r.effects,
                    r.models,
                    r.sounds,
                    r.flipbooks,
                    r.textures,
                    r.vfx,
                ]
                .concat()
            }
        }
    }
}

/// Build after the complete content graph and field snapshots are available.
/// Imported FX already carry native fields and need no author evaluation.
/// Inline emitter/effect nodes inside `file.vfx` are lowered into derived
/// `<vfx_id>#emitter-N` / `<vfx_id>#effect-N` sources appended to `sources`.
/// Every bad source is reported together, one line each.
pub(crate) fn prepare(
    root: &Path,
    sources: &mut Vec<Source>,
    graph: &source_content::Graph,
) -> Result<(), String> {
    use source_schemas::procedural::{EffectInput, InlineVfxAsset, ParticlesInput, VfxInput};
    let builtins: BTreeSet<_> = sources
        .iter()
        .filter(|s| s.rel.starts_with('@'))
        .map(|s| s.rel.clone())
        .collect();
    let asset = |id: &str| {
        if id.starts_with('@') {
            return builtins
                .get(id)
                .cloned()
                .ok_or_else(|| format!("FX reference '{id}' has no built-in output"));
        }
        graph
            .outputs
            .get(id)
            .map(|o| o.asset.clone())
            .ok_or_else(|| format!("FX reference '{id}' has no checked output"))
    };
    let build_emitter = |sources: &[Source],
                         fields: &field::Fields,
                         inline_effect: &str,
                         input: &ParticlesInput|
     -> Result<Emitter, String> {
        let mut em = Emitter::capture(|links| {
            input.build(inline_effect, links, &|r, strength, size| {
                let output = graph
                    .outputs
                    .get(&r.id)
                    .ok_or_else(|| format!("field '{}' has no checked output", r.id))?;
                fx_field::bake(sources, fields, output, strength, size)
            })
        })?;
        bind_resources(&mut em.resources, &|id| match id == inline_effect {
            true => Ok(id.to_owned()),
            false => asset(id),
        })?;
        Ok(em)
    };
    let build_effect = |sources: &[Source], input: &EffectInput| -> Result<Effect, String> {
        let mut ef = Effect::capture(|links| input.build(links), &|id| {
            let id = asset(id)?;
            let shader_src = sources
                .iter()
                .find(|s| s.rel == id)
                .ok_or_else(|| format!("effect shader '{id}' has no checked declaration"))?;
            let shader = shader_check::material_shader(&id, shader_src.input()?)?;
            shader_check::validate_effect_shader(&shader)?;
            Ok(shader.params)
        })?;
        bind_resources(&mut ef.resources, &asset)?;
        Ok(ef)
    };
    let derived = |id: String, kind: &'static KindDef, fx: Prepared| -> Result<Source, String> {
        let mut s = Source::made(root, id, kind, fx.bytes()?);
        s.hash = hash_bytes(&s.bytes);
        s.fx = Some(fx);
        Ok(s)
    };
    let mut errors = Vec::new();
    let mut derived_sources: Vec<Source> = Vec::new();
    let count = sources.len();
    for i in 0..count {
        let s = &sources[i];
        if s.fx.is_some() || ![&EMITTER, &EFFECT, &vfx::VFX].contains(&s.kind) {
            continue;
        }
        let prepared: Result<(Prepared, Vec<Source>), String> = (|| {
            if s.kind == &EMITTER {
                let input: ParticlesInput = s.input()?;
                let id = format!("{}#effect-0", s.rel);
                let em = build_emitter(sources, &s.fields, &id, &input)?;
                let mut made = Vec::new();
                if let Some(e) = input.inline_effect() {
                    let ef = Prepared::Effect(build_effect(sources, e)?);
                    made.push(derived(id, &EFFECT, ef)?);
                }
                Ok((Prepared::Emitter(em), made))
            } else if s.kind == &EFFECT {
                let input: EffectInput = s.input()?;
                Ok((Prepared::Effect(build_effect(sources, &input)?), Vec::new()))
            } else {
                let input: VfxInput = s.input()?;
                let (mut v, inlines) = input.build_with_inlines(&s.rel)?;
                let mut local_derived = Vec::with_capacity(inlines.len());
                let mut derived_ids = BTreeSet::new();
                for inline in inlines {
                    match inline {
                        InlineVfxAsset::Emitter(id, effect, em_input) => {
                            let em = build_emitter(sources, &s.fields, &effect, em_input)?;
                            if !em.data.events.is_empty() {
                                return Err(format!(
                                    "inline emitter '{id}' declares `events`, which an effect's emitter cannot send: play it as an og.ParticleSystem to read its events, or write it without `events`"
                                ));
                            }
                            derived_ids.insert(id.clone());
                            local_derived.push(derived(id, &EMITTER, Prepared::Emitter(em))?);
                        }
                        ef @ (InlineVfxAsset::Effect(..) | InlineVfxAsset::Made(..)) => {
                            let (id, ef) = match ef {
                                InlineVfxAsset::Effect(id, input) => {
                                    (id, build_effect(sources, input)?)
                                }
                                InlineVfxAsset::Made(id, input) => {
                                    (id, build_effect(sources, &input)?)
                                }
                                InlineVfxAsset::Emitter(..) => continue,
                            };
                            derived_ids.insert(id.clone());
                            local_derived.push(derived(id, &EFFECT, Prepared::Effect(ef))?);
                        }
                    }
                }
                use og_bundle::vfx::{VfxKind as K, VfxShape};
                for (n, e) in v.elements.iter_mut().enumerate() {
                    if let K::Contact { contact: c, .. }
                    | K::Beam {
                        contact: Some(c), ..
                    } = &mut e.kind
                        && let Some(id) = &mut c.vfx
                    {
                        *id = asset(id)?;
                        if *id == s.rel {
                            return Err(format!(
                                "element {n} ({}) plays this effect again where it lands, without end: name another effect",
                                e.kind.name()
                            ));
                        }
                    }
                    match &mut e.kind {
                        K::Emitter { id, .. } => {
                            if !derived_ids.contains(id.as_str()) {
                                *id = asset(id)?;
                                if sends_events(sources, id)? {
                                    return Err(format!(
                                        "element {n} (emitter) plays '{id}', whose `events` line sends og.ParticleEvent, which an effect's emitter cannot: play '{id}' as an og.ParticleSystem to read its events, or write it without `events`"
                                    ));
                                }
                            }
                        }
                        K::Sound { id, .. } | K::Flipbook { id, .. } => *id = asset(id)?,
                        K::Mesh { shape, effect, .. } => {
                            if !derived_ids.contains(effect.as_str()) {
                                *effect = asset(effect)?;
                            }
                            if let VfxShape::Model(id) = shape {
                                *id = asset(id)?;
                            }
                        }
                        K::Solid { shape, surface, .. } => {
                            if let VfxShape::Model(id) = shape {
                                *id = asset(id)?;
                            }
                            for id in surface.textures() {
                                *id = asset(id)?;
                            }
                        }
                        K::Debris(d) => {
                            if let Some(VfxShape::Model(id)) = &mut d.shape {
                                *id = asset(id)?;
                            }
                            for id in d.surface.textures() {
                                *id = asset(id)?;
                            }
                        }
                        K::Trail { effect, .. } | K::Beam { effect, .. } => {
                            if let Some(id) = effect
                                && !derived_ids.contains(id.as_str())
                            {
                                *id = asset(id)?;
                            }
                        }
                        K::Body(b) => {
                            if let Some(id) = &mut b.effect
                                && !derived_ids.contains(id.as_str())
                            {
                                *id = asset(id)?;
                            }
                        }
                        K::Decal {
                            texture, normal, ..
                        } => {
                            for id in [texture, normal].into_iter().flatten() {
                                *id = asset(id)?;
                            }
                        }
                        _ => {}
                    }
                }
                Ok((Prepared::Vfx(v), local_derived))
            }
        })();
        match prepared {
            Ok((prepared, extra)) => {
                sources[i].fx = Some(prepared);
                derived_sources.extend(extra);
            }
            Err(e) => errors.push(format!("{}: {e}", s.path.display())),
        }
    }
    sources.extend(derived_sources);
    match errors.len() {
        0 => Ok(()),
        1 => Err(errors.remove(0)),
        n => Err(format!(
            "{n} FX sources are invalid:\n{}",
            errors.join("\n")
        )),
    }
}

/// Whether emitter source `id` names particle events (its `events` line).
fn sends_events(sources: &[Source], id: &str) -> Result<bool, String> {
    use source_schemas::procedural::ParticlesInput;
    let Some(s) = sources.iter().find(|s| s.rel == id) else {
        return Ok(false);
    };
    Ok(match &s.fx {
        Some(Prepared::Emitter(e)) => !e.data.events.is_empty(),
        _ if s.kind == &EMITTER => s
            .input::<ParticlesInput>()?
            .events
            .is_some_and(|v| !v.is_empty()),
        _ => false,
    })
}

fn bind_resources(
    resources: &mut [Resource],
    asset: &dyn Fn(&str) -> Result<String, String>,
) -> Result<(), String> {
    for resource in resources {
        let id = match resource {
            Resource::Builtin(_) => continue,
            Resource::Texture(id)
            | Resource::Array(id)
            | Resource::Model(id)
            | Resource::Emitter(id)
            | Resource::Effect(id)
            | Resource::Shader(id) => id,
        };
        *id = asset(id)?;
    }
    Ok(())
}

pub(crate) static EMITTER: KindDef = KindDef {
    name: "emitter",
    extensions: &[],
    by_content: true,
    streams: false,
    plan,
};
pub(crate) static EFFECT: KindDef = KindDef {
    name: "effect",
    extensions: &[],
    by_content: false,
    streams: false,
    plan,
};
pub(crate) static KINDS: &[&KindDef] = &[&EMITTER, &EFFECT];

pub(crate) fn plan<'a>(
    cx: &Cx<'a>,
    _: &mut PlanState,
    s: &'a Source,
    hash: [u8; 8],
    outs: &mut Vec<Out<'a>>,
) {
    let prepared = s.fx.as_ref();
    let data = prepared
        .ok_or_else(|| "FX source has no prepared native fields".to_string())
        .and_then(Prepared::bytes);
    let mut references = String::new();
    if let Some(value) = prepared {
        for id in value.references() {
            references.push_str(&format!("{id}={}\n", cx.known.contains(&id)));
        }
    }
    let ty = if s.kind == &EMITTER {
        format::Emitter::NAME
    } else if s.kind == &EFFECT {
        format::Effect::NAME
    } else {
        format::Vfx::NAME
    };
    let st = stamp(
        &[Area::Effect],
        &[
            ty.as_bytes(),
            &hash,
            data.as_ref().map_or(&[], Vec::as_slice),
            references.as_bytes(),
        ],
    );
    outs.push((s.rel.clone(), ty, st, Box::new(FxJob { prepared, data })));
}

struct FxJob<'a> {
    prepared: Option<&'a Prepared>,
    data: Result<Vec<u8>, String>,
}
impl Job for FxJob<'_> {
    fn cook(&self, p: &Planned, ex: &Exec) -> Result<(Vec<u8>, Vec<String>), CookError> {
        let data = self.data.as_ref().map_err(|e| CookError(e.clone()))?;
        let prepared = self.prepared.expect("encoded native FX");
        let missing: Vec<_> = prepared
            .references()
            .into_iter()
            .filter(|id| !ex.known.contains(id))
            .collect();
        if !missing.is_empty() {
            return Err(CookError(format!(
                "FX references missing assets: {}",
                missing.join(", ")
            )));
        }
        let (mut writer, notes) = match prepared {
            Prepared::Emitter(v) => {
                let mut w = BlobWriter::new(format::Emitter::type_hash(), p.stamp);
                w.table(
                    "meta",
                    &[format::EmitterMeta {
                        data_bytes: data.len() as u32,
                    }],
                    format::row_hash::<format::EmitterMeta>(),
                );
                (
                    w,
                    format!(
                        "{} particles, {} bursts",
                        v.data.max_particles,
                        v.data.bursts.len()
                    ),
                )
            }
            Prepared::Effect(v) => {
                let mut w = BlobWriter::new(format::Effect::type_hash(), p.stamp);
                w.table(
                    "meta",
                    &[format::EffectMeta {
                        data_bytes: data.len() as u32,
                    }],
                    format::row_hash::<format::EffectMeta>(),
                );
                (
                    w,
                    format!("effect material, {} resources", v.resources.len()),
                )
            }
            Prepared::Vfx(v) => {
                let mut w = BlobWriter::new(format::Vfx::type_hash(), p.stamp);
                w.table(
                    "meta",
                    &[format::VfxMeta {
                        data_bytes: data.len() as u32,
                    }],
                    format::row_hash::<format::VfxMeta>(),
                );
                (
                    w,
                    format!(
                        "vfx: {} s, {} elements, {} events",
                        v.duration,
                        v.elements.len(),
                        v.events.len()
                    ),
                )
            }
        };
        writer.raw("data", data.clone(), 16);
        Ok((writer.finish(), vec![notes]))
    }

    fn action(&self) -> crate::cook::ActionKey {
        match &self.data {
            Ok(bytes) => crate::cook::ActionKey::content(bytes, false),
            Err(_) => crate::cook::ActionKey::Never,
        }
    }
}
