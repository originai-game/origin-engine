//! Composed effects (`file.vfx`, og_bundle::vfx) in the tick: `og.load.vfx`,
//! which links an effect's elements to the handles of what they name, and
//! the `og.vfx` system, which runs each playing og.Vfx's gameplay side on
//! the effect's clock (the global time scale times its og.TimeGroup's, hit
//! stop aside): og.VfxEvent, shakes, hit stops, its sounds and flipbook sprites (its
//! og.VfxPart children, moved and played on that clock), its stop and its
//! end (og.VfxEnded). What an instance cues at a tick is og_bundle::vfx's
//! answer (`Vfx::cues_timed`); what it draws is extracted by
//! `crate::present::vfx`.
//!
//! og.Vfx and its records are lazy (`crate::engine::lazy`): a world that
//! never names them keeps its type table and hash, and has no og.vfx system.

pub(crate) mod contact;

use crate::host::codec::{Layout, Rec, RecordKind, Row, RowMut, Slot};
use glam::Vec3;
use og_bundle::vfx::{
    Vfx, VfxCue, VfxFieldKind, VfxFieldNow, VfxFootprint, VfxKind, VfxPush, VfxShape,
};
use og_core::{Error, ErrorKind, IdMap};
use og_ecs::{Entity, QueryDesc, SchemaId, SystemContext, SystemDesc, World};
use og_render::{EffectMaterial, EffectMaterialHandle, EmitterHandle, FxLook, MeshHandle};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

pub(crate) const COMPONENT: &str = "og.Vfx";
pub(crate) const EVENT: &str = "og.VfxEvent";
pub(crate) const PART: &str = "og.VfxPart";
pub(crate) const ENDED: &str = "og.VfxEnded";
pub(crate) const RECORDS: [&str; 4] = [COMPONENT, EVENT, PART, ENDED];
pub(crate) const SYSTEM: &str = "og.vfx";
const TIME_GROUP: &str = "og.TimeGroup";
const LOCKSTEP: &str = "og.Lockstep";
const WIND: &str = "og.WindMotor";
const FORCE: &str = "og.ForceField";
const FOG: &str = "og.FogVolume";
const VOLUME: &str = "og.Volume";
const WATER: &str = "og.WaterStir";
/// What a wind, force, fog or water element's part holds, granted when either
/// registers (crate::registry).
pub(crate) const FIELDS: [&str; 5] = [WIND, FORCE, FOG, VOLUME, WATER];
/// og.Vfx.startTick's and ran's unwritten value.
pub(crate) const UNSET: u64 = u32::MAX as u64;
/// VfxAsset handles: this tag, then the load index plus one.
const TAG: u64 = 0x7d << 32;

pub(crate) fn handle(index: usize) -> f64 {
    (TAG | (index as u64 + 1)) as f64
}

/// A VfxAsset handle's load index.
pub(crate) fn index(h: u64) -> Option<usize> {
    (h & !0xffff_ffff == TAG && h & 0xffff_ffff > 0).then(|| (h & 0xffff_ffff) as usize - 1)
}

/// `og.VfxEvent`, registered from this type (its name is a str64), not
/// from the IDL's declaration.
#[derive(Clone, Copy, Debug, Default, PartialEq, og_core::Reflect)]
#[reflect(name = "og.VfxEvent")]
pub struct VfxEvent {
    pub entity: u64,
    pub asset: u64,
    pub name: og_core::Str64,
    pub time: f32,
    pub params: og_core::List<f32, { og_bundle::vfx::MAX_PARAMS }>,
    pub seed: u32,
    pub source: u64,
    #[reflect(name = "surfaceTag")]
    pub surface_tag: u32,
}

/// What an element draws from or plays, linked at load.
#[derive(Clone, Debug)]
pub(crate) enum Link {
    /// `(emitter load index in FxState::emitters, renderer handle)`.
    Emitter(usize, EmitterHandle),
    Mesh(MeshHandle, EffectMaterialHandle),
    Effect(Option<EffectMaterialHandle>),
    /// A sound's handle (og.AudioSource.sound).
    Sound(f64),
    /// A decal's image and normal map.
    Decal {
        texture: Option<og_render::TextureHandle>,
        normal: Option<og_render::TextureHandle>,
    },
    /// A solid's mesh, or those debris is of (each piece one of them), with
    /// the points of its hull; the material and the textures that samples.
    Solid {
        meshes: Vec<(MeshHandle, Vec<Vec3>)>,
        material: og_render::MaterialHandle,
        textures: Vec<og_render::TextureHandle>,
    },
    /// A flipbook sheet (og.load.flipbook): its handle, texture, the first
    /// frame's width over height and the first clip, which og.vfx plays.
    Flipbook {
        sheet: f64,
        texture: f64,
        aspect: f32,
        clip: Option<Arc<og_anim::FlipClip>>,
        /// Where each of the clip's frames is on the texture.
        uvs: Vec<[f32; 4]>,
    },
    None,
}

/// A loaded composed effect.
#[derive(Debug)]
pub(crate) struct Loaded {
    pub id: String,
    /// Source bundle index for safe bundle release checks.
    pub bundle: Option<usize>,
    pub vfx: Vfx,
    /// Per element, in file order.
    pub links: Vec<Link>,
    /// Per element, the effect its contact plays where it lands.
    pub contacts: Vec<Option<f64>>,
    /// Per element, the seconds what it leaves lives on once it stops: an
    /// emitter's particles (with their trails and sub-emitters'), a
    /// trail's points; 0 for the rest.
    pub lives: Vec<f32>,
    /// Whether any element is a particle emitter (fast early-out in `before_tick`).
    pub has_emitters: bool,
    /// Whether any element builds simulation history (`Emitter` or `Trail`).
    pub has_sim_elements: bool,
}

impl Loaded {
    fn new(
        id: String,
        bundle: Option<usize>,
        vfx: Vfx,
        links: Vec<Link>,
        contacts: Vec<Option<f64>>,
        lives: Vec<f32>,
    ) -> Self {
        let mut selected = vfx.elements.iter().filter(|e| !e.muted);
        let has_emitters = selected
            .clone()
            .any(|e| matches!(e.kind, VfxKind::Emitter { .. }));
        let has_sim_elements =
            has_emitters || selected.any(|e| matches!(e.kind, VfxKind::Trail { .. }));
        Self {
            id,
            bundle,
            vfx,
            links,
            contacts,
            lives,
            has_emitters,
            has_sim_elements,
        }
    }
}

/// The effects a world loaded, by load index; shared by the loads, the
/// og.vfx system and extraction.
pub(crate) type Registry = Arc<Mutex<Vec<Arc<Loaded>>>>;

/// og.vfx on one engine: the effects its world loaded.
#[derive(Clone, Default)]
pub(crate) struct ModuleState(pub(crate) Registry);

pub(crate) use og_core::lock;

/// What a UI `<Effect>` plays for the effect `handle` names (og.load.vfx's,
/// or a pack's): the effect itself and, per element, what it draws from
/// or plays there: an emitter's description (`emitter` reads the scene's),
/// what colours a mesh, trail or beam (`material`, as `emitter`),
/// a flipbook's first clip with its texture (`texture` answers a loaded
/// texture's index with the handle the UI draws by) and a sound's clip.
/// The UI asks the effect what it cues and draws at a tick as og.vfx
/// does. `None`: no effect of this engine's.
pub(crate) fn ui_effect(
    eng: &crate::engine::Engine,
    handle: f64,
    emitter: &dyn Fn(EmitterHandle) -> Option<og_render::ParticleEmitter>,
    material: &dyn Fn(EffectMaterialHandle) -> Option<og_render::EffectMaterial>,
    texture: &dyn Fn(usize) -> Option<u32>,
) -> Option<og_ui::tree::EffectSource> {
    use og_ui::tree::{EffectPart, EffectSprite};
    let loaded = lock(&eng.modules.vfx.0).get(index(handle as u64)?)?.clone();
    let sprite = |sheet: u64, aspect: f32| -> Option<EffectSprite> {
        let feel = crate::present::feel::feel_of(eng).ok()?;
        let crate::present::feel::SheetImage::Texture(i) =
            *lock(&feel.sheet_textures).get(&sheet)?
        else {
            return None;
        };
        let sheet = feel.flipbooks.sheet(sheet)?;
        let clip = sheet.clips.first()?;
        // One pass in play order: a ping-pong clip's way back too.
        let mut order: Vec<usize> = (0..clip.frames.len()).collect();
        if clip.mode == og_anim::FlipMode::PingPong && order.len() > 2 {
            order.extend((1..clip.frames.len() - 1).rev());
        }
        Some(EffectSprite {
            texture: texture(i)?,
            frames: order
                .into_iter()
                .map(|k| {
                    (
                        sheet.uv(clip.frames[k]),
                        clip.durations.get(k).copied().unwrap_or(0.0),
                    )
                })
                .collect(),
            looped: clip.mode != og_anim::FlipMode::Once,
            aspect,
        })
    };
    let parts = loaded
        .links
        .iter()
        .zip(&loaded.vfx.elements)
        .map(|(link, el)| match link {
            _ if el.muted => EffectPart::None,
            Link::Emitter(_, h) => {
                emitter(*h).map_or(EffectPart::None, |e| EffectPart::Emitter(Box::new(e)))
            }
            Link::Flipbook { sheet, aspect, .. } => {
                sprite(*sheet as u64, *aspect).map_or(EffectPart::None, EffectPart::Sprite)
            }
            Link::Mesh(_, h) | Link::Effect(Some(h)) => {
                material(*h).map_or(EffectPart::None, |m| EffectPart::Material(Box::new(m)))
            }
            Link::Sound(h) => crate::world::assets::index_of(*h)
                .and_then(|i| eng.assets.borrow().sound_handles.get(i).copied())
                .map_or(EffectPart::None, EffectPart::Sound),
            _ => EffectPart::None,
        })
        .collect();
    Some(og_ui::tree::EffectSource {
        vfx: Arc::new(loaded.vfx.clone()),
        parts,
    })
}

fn invalid(m: impl Into<String>) -> Error {
    Error::new(ErrorKind::Invalid, m.into())
}

// ── loading ─────────────────────────────────────────────────────────────────

/// The mesh called `name`, made once.
fn made_once(
    eng: &crate::engine::Engine,
    name: String,
    make: impl FnOnce() -> og_render::MeshData,
) -> MeshHandle {
    let mut rs = eng.render.borrow_mut();
    if let Some(&h) = rs.fx.particle_meshes.get(&name) {
        return h;
    }
    let h = rs.scene.add_mesh(make());
    rs.fx.particle_meshes.insert(name, h);
    h
}

/// A built-in effect mesh; one of its own shape is made once per shape.
fn builtin_mesh(eng: &crate::engine::Engine, shape: &VfxShape) -> Result<MeshHandle, String> {
    use og_render::shapes;
    let (name, make): (String, Box<dyn FnOnce() -> og_render::MeshData + '_>) = match shape {
        VfxShape::Sphere => ("sphere".into(), Box::new(|| shapes::sphere(32, 20))),
        VfxShape::Quad => ("quad".into(), Box::new(|| shapes::plane_xy(1.0, 1.0))),
        VfxShape::Generated(g) => (
            format!("{g:?}"),
            Box::new(move || og_render::effect_shape(g)),
        ),
        VfxShape::Ring(ring) => (
            format!("ring {ring:?}"),
            Box::new(move || og_render::effect_ring(&ring.unwrap_or_default())),
        ),
        VfxShape::Box => ("box".into(), Box::new(|| shapes::cuboid(Vec3::ONE))),
        VfxShape::Cylinder => ("cylinder".into(), Box::new(og_render::effect_cylinder)),
        VfxShape::Model(m) => {
            return crate::present::fx::particle_mesh(eng, og_bundle::fx::ParticleMesh::Asset(m));
        }
    };
    Ok(made_once(eng, format!("vfx:{name}"), make))
}

/// [`builtin_mesh`] of a lit object: a cylinder has its ends.
fn solid_mesh(eng: &crate::engine::Engine, shape: &VfxShape) -> Result<MeshHandle, String> {
    use og_render::geometry::primitives as p;
    if *shape != VfxShape::Cylinder {
        return builtin_mesh(eng, shape);
    }
    Ok(made_once(eng, "vfx:closed cylinder".into(), || {
        p::cylinder(&p::Cylinder {
            radius_top: 0.5,
            radius_bottom: 0.5,
            ..Default::default()
        })
    }))
}

/// A ring that bends the image: without colours of its own it bends most at
/// its band and not at all at its edges, which would show as an outline.
fn shock_ring(ring: Option<og_render::EffectRing>) -> og_render::EffectRing {
    let plain = og_render::EffectRing::default();
    let mut ring = ring.unwrap_or(plain);
    if ring.colors == plain.colors {
        ring.colors[0][3] = 0.0;
        ring.colors[2][3] = 0.0;
    }
    ring
}

/// Points of a mesh's hull: its farthest along the axes and the diagonals.
fn hull(mesh: &og_render::MeshData) -> Vec<Vec3> {
    let mut out: Vec<Vec3> = Vec::new();
    for k in 0..27 {
        let way = Vec3::new((k % 3) as f32, (k / 3 % 3) as f32, (k / 9) as f32) - Vec3::ONE;
        // The axes and the corners, as many as a piece collides at.
        if way.abs().element_sum() as u32 % 2 == 0 {
            continue;
        }
        let points = mesh.vertices.iter().map(|v| Vec3::from(v.position));
        let far = points.max_by(|a, b| a.dot(way).total_cmp(&b.dot(way)));
        out.extend(far.filter(|p| !out.contains(p)));
    }
    out
}

/// A solid's or debris's material, one of its own: its shape is told apart by
/// it.
fn solid(
    eng: &crate::engine::Engine,
    meshes: Vec<(MeshHandle, Vec<Vec3>)>,
    surface: &og_bundle::vfx::VfxSurface,
) -> Result<Link, String> {
    let mut textures = Vec::new();
    let mut slot = |id: &Option<String>| -> Result<u32, String> {
        let Some(id) = id else { return Ok(0) };
        let i = crate::world::assets::load_texture(eng, id)?;
        let handle = eng.render.borrow().textures.get(i).copied();
        textures.extend(handle);
        Ok(handle.map_or(0, og_render::TextureHandle::slot))
    };
    let (map, normal, arm) = (
        slot(&surface.map)?,
        slot(&surface.normal)?,
        slot(&surface.arm)?,
    );
    let mut material = og_render::StandardMaterial {
        color: Vec3::from_array(surface.color),
        map,
        normalMap: normal,
        aoMap: arm,
        roughnessMap: arm,
        metalnessMap: arm,
        roughness: surface.roughness,
        metalness: surface.metalness,
        ..Default::default()
    };
    let tiled = og_render::UvTransform {
        scale: glam::Vec2::from_array(surface.tile),
        ..og_render::UvTransform::IDENTITY
    };
    material.set_uv_transforms([tiled; 5]);
    let material = eng
        .render
        .borrow_mut()
        .scene
        .add_standard_material(material);
    Ok(Link::Solid {
        meshes,
        material,
        textures,
    })
}

/// The glow element's material (og_render's glow), made once.
fn flash_material(eng: &crate::engine::Engine) -> EffectMaterialHandle {
    let mut rs = eng.render.borrow_mut();
    if let Some(h) = rs.effects.flash {
        return h;
    }
    let h = rs.scene.add_effect_material(EffectMaterial::glow());
    rs.effects.flash = Some(h);
    h
}

/// A body's outline's and hole edges' material, made once.
fn plain_material(eng: &crate::engine::Engine) {
    let mut rs = eng.render.borrow_mut();
    if rs.effects.plain.is_none() {
        let plain = EffectMaterial {
            soft_depth: Some(0.0),
            ..Default::default()
        };
        rs.effects.plain = Some(rs.scene.add_effect_material(plain));
    }
}

fn link(eng: &crate::engine::Engine, kind: &VfxKind) -> Result<Link, String> {
    Ok(match kind {
        VfxKind::Emitter { id, .. } => {
            let i = crate::present::fx::load_emitter(eng, id)?;
            Link::Emitter(i, eng.render.borrow().fx.emitters[i])
        }
        VfxKind::Mesh {
            shape,
            effect,
            look,
            ..
        } => {
            let material = crate::present::effect::load_effect(eng, effect)?;
            let drawn = (eng.render.borrow().scene.effect_material(material))
                .and_then(|m| m.look)
                .unwrap_or(*look);
            let mesh = match shape {
                VfxShape::Ring(ring) if matches!(drawn, og_render::FxLook::Distortion { .. }) => {
                    builtin_mesh(eng, &VfxShape::Ring(Some(shock_ring(*ring))))?
                }
                _ => builtin_mesh(eng, shape)?,
            };
            Link::Mesh(mesh, material)
        }
        VfxKind::Trail { effect, .. } | VfxKind::Beam { effect, .. } => Link::Effect(
            effect
                .as_deref()
                .map(|e| crate::present::effect::load_effect(eng, e))
                .transpose()?,
        ),
        VfxKind::Body(b) => {
            plain_material(eng);
            let load = |e: &str| crate::present::effect::load_effect(eng, e);
            Link::Effect(b.effect.as_deref().map(load).transpose()?)
        }
        VfxKind::Glow { .. } => {
            Link::Mesh(builtin_mesh(eng, &VfxShape::Sphere)?, flash_material(eng))
        }
        VfxKind::Sound { id, .. } => Link::Sound(crate::world::assets::handle(
            crate::world::assets::load_sound(eng, id)?,
        ) as f64),
        VfxKind::Flipbook { id, .. } => {
            let info = crate::present::feel::load_flipbook(eng, id)?;
            let w = f64::from(info.frame_width);
            let h = f64::from(info.frame_height).max(1.0);
            let sheet = crate::present::feel::feel_of(eng)?
                .flipbooks
                .sheet(info.sheet);
            Link::Flipbook {
                sheet: info.sheet as f64,
                texture: info.texture as f64,
                aspect: (w / h) as f32,
                uvs: sheet.as_ref().map_or_else(Vec::new, |s| {
                    let frames = s.clips.first().map_or(&[][..], |c| &c.frames);
                    frames.iter().map(|f| s.uv(*f)).collect()
                }),
                clip: sheet.and_then(|s| s.clips.first().cloned().map(Arc::new)),
            }
        }
        VfxKind::Decal {
            texture, normal, ..
        } => {
            let load = |id: &Option<String>| -> Result<_, String> {
                let Some(id) = id else { return Ok(None) };
                let i = crate::world::assets::load_texture(eng, id)?;
                Ok(eng.render.borrow().textures.get(i).copied())
            };
            Link::Decal {
                texture: load(texture)?,
                normal: load(normal)?,
            }
        }
        VfxKind::Solid { shape, surface, .. } => {
            solid(eng, vec![(solid_mesh(eng, shape)?, Vec::new())], surface)?
        }
        VfxKind::Debris(d) => {
            eng.render.borrow_mut().scene.objects.prepare_debris = true;
            let meshes = match &d.shape {
                Some(shape) => {
                    let mesh = solid_mesh(eng, shape)?;
                    let points = eng.render.borrow().scene.mesh(mesh).map(hull);
                    vec![(mesh, points.unwrap_or_default())]
                }
                None => crate::present::extract::chip_meshes(&mut eng.render.borrow_mut()).to_vec(),
            };
            solid(eng, meshes, &d.surface)?
        }
        VfxKind::Light { .. }
        | VfxKind::Shake { .. }
        | VfxKind::HitStop
        | VfxKind::SlowMotion { .. }
        | VfxKind::Field(_)
        | VfxKind::Contact { .. }
        | VfxKind::Screen(_) => Link::None,
    })
}

/// `og.load.vfx`: its load index, loading what it names once.
pub(crate) fn load(eng: &crate::engine::Engine, path: &str) -> Result<usize, String> {
    load_within(eng, path, &[])
}

/// [`load`] of what the effects `within`, each a contact of the one before,
/// play where they land.
fn load_within(eng: &crate::engine::Engine, path: &str, within: &[&str]) -> Result<usize, String> {
    let id = og_bundle::runtime::asset_id(path).to_string();
    if within.contains(&id.as_str()) {
        return Err(format!(
            "{} -> {id}: each plays the next where it lands, without end; name another effect in one of their contacts",
            within.join(" -> ")
        ));
    }
    let registry = eng.modules.vfx.0.clone();
    if let Some(i) = lock(&registry)
        .iter()
        .position(|l| !l.id.is_empty() && l.id == id)
    {
        return Ok(i);
    }
    let (mut vfx, owner) = {
        let assets = eng.assets.borrow();
        let owner = assets.source(&id, None).ok();
        let (bytes, bundle) = assets.blob(&id)?;
        let vfx = bundle.vfx(&id, bytes.bytes()).map_err(|e| e.to_string())?;
        (vfx, owner)
    };
    if vfx.elements.iter().any(|e| e.color_source.is_some())
        && let Some(ctx) = crate::present::look::active_color_context(eng)
    {
        vfx.resolve_colors(&ctx);
    }
    let links = vfx
        .elements
        .iter()
        .map(|e| link(eng, &e.kind))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("{id}: {e}"))?;
    for (i, link) in links.iter().enumerate() {
        if let Link::Flipbook { clip: Some(c), .. } = link {
            vfx.set_clip_length(i, c.duration());
        }
    }
    let within: Vec<&str> = within.iter().copied().chain([id.as_str()]).collect();
    let contacts = (vfx.elements.iter())
        .map(|e| {
            let on = e.kind.contact().and_then(|c| c.vfx.as_deref());
            on.map(|v| load_within(eng, v, &within).map(handle))
                .transpose()
        })
        .collect::<Result<Vec<_>, _>>()?;
    let lives = {
        let rs = eng.render.borrow();
        vfx.elements
            .iter()
            .zip(&links)
            .map(|(e, l)| match (&e.kind, l) {
                (VfxKind::Emitter { .. }, Link::Emitter(_, h)) => leftover(&rs.scene, *h, 0),
                (VfxKind::Trail { lifetime, .. }, _) => lifetime.max(0.0),
                _ => 0.0,
            })
            .collect()
    };
    let mut r = lock(&registry);
    r.push(Arc::new(Loaded::new(
        id, owner, vfx, links, contacts, lives,
    )));
    eng.render.borrow_mut().effects.vfx = Some(registry.clone());
    Ok(r.len() - 1)
}

/// The elements of `l` that a layered og.Vfx leaves out, each with why.
fn undrawn_layered(scene: &og_render::RenderScene, l: &Loaded) -> Vec<String> {
    let elements = l.vfx.elements.iter().zip(&l.links).enumerate();
    elements
        .filter(|(_, (e, link))| {
            !e.muted && !crate::present::vfx::layered_draw(&e.kind, scene, link)
        })
        .map(|(i, (e, _))| {
            let what = match e.kind {
                VfxKind::Emitter { .. } => "an emitter that is not sprite mode (render sprite)",
                _ => e.kind.name(),
            };
            format!(
                "{}: element {i} is {what}, which has no 2D draw; a layered effect draws every element in the sprite order",
                l.id
            )
        })
        .collect()
}

/// Logs once each element of `l` that a layered og.Vfx written by hand leaves
/// out; og.vfx.spawn refuses them.
fn warn_undrawn_layered(engine: u32, tick: u64, l: &Loaded) {
    let Ok(eng) = crate::engine::engine(engine) else {
        return;
    };
    let undrawn = match eng.render.try_borrow() {
        Ok(rs) => undrawn_layered(&rs.scene, l),
        Err(_) => return,
    };
    let Ok(mut st) = eng.state.try_borrow_mut() else {
        return;
    };
    for text in undrawn {
        if st.ui_warned.insert(text.clone()) {
            st.log
                .push(json!({ "tick": tick, "warning": true, "text": text }));
        }
    }
}

/// Seconds emitter `h`'s particles outlive its emission: their longest
/// life, their trails' and, at their end, their sub-emitters' (four deep).
fn leftover(scene: &og_render::RenderScene, h: EmitterHandle, depth: u32) -> f32 {
    let Some(e) = scene.emitter(h) else {
        return 0.0;
    };
    let subs = if depth < 4 {
        e.sub_emitters
            .iter()
            .map(|s| leftover(scene, s.emitter, depth + 1))
            .fold(0.0, f32::max)
    } else {
        0.0
    };
    e.max_lifetime() + e.trail.as_ref().map_or(0.0, |t| t.lifetime.max(0.0)) + subs
}

/// Composed effect `path` loaded, as a timeline's `vfx` key plays it: its
/// handle, length in seconds and whether it needs an explicit stop.
pub(crate) fn load_timed(
    eng: &crate::engine::Engine,
    path: &str,
) -> Result<(f64, f32, bool), String> {
    let i = load(eng, path)?;
    let l = lock(&eng.modules.vfx.0)[i].clone();
    Ok((
        handle(i),
        l.vfx.duration,
        l.vfx.looping || l.vfx.sustain.is_some(),
    ))
}

/// The records effect `i` needs in a world that plays it: og.Vfx, and its
/// wind, force and fog elements' own.
pub(crate) fn records(eng: &crate::engine::Engine, i: usize) -> Vec<&'static str> {
    let registry = lock(&eng.modules.vfx.0).clone();
    let mut out = vec![COMPONENT];
    // An effect and those its contacts play: a tree, as `load` made sure.
    let mut open = vec![i];
    while let Some(i) = open.pop() {
        let l = &registry[i];
        open.extend(l.contacts.iter().flatten().filter_map(|h| index(*h as u64)));
        for el in &l.vfx.elements {
            let needs: &[&'static str] = match &el.kind {
                VfxKind::Field(f) => field_records(&f.what),
                kind if kind.contact().is_some() => &contact::RECORDS,
                _ => &[],
            };
            for name in needs {
                if !out.contains(name) {
                    out.push(name);
                }
            }
        }
    }
    out
}

fn field_records(what: &VfxFieldKind) -> &'static [&'static str] {
    match what {
        VfxFieldKind::Wind { .. } => &[WIND],
        VfxFieldKind::Force { .. } => &[FORCE, VOLUME],
        VfxFieldKind::Fog { .. } => &[FOG, VOLUME],
        VfxFieldKind::Water { .. } => &[WATER],
    }
}

fn loaded(engine: u32, asset: f64) -> Result<Arc<Loaded>, String> {
    let registry = crate::engine::engine(engine).map(|e| e.modules.vfx.0.clone());
    index(asset as u64)
        .and_then(|i| lock(registry.as_ref().ok()?).get(i).cloned())
        .ok_or_else(|| format!("{asset} is not a vfx loaded in this world (og.load.vfx)"))
}

pub fn og_load_vfx(world: u32, path: String) -> Result<u64, String> {
    crate::engine::engine(world).and_then(|eng| {
        let i = load(&eng, &path)?;
        let records = records(&eng, i);
        // Inside a system its records cannot register: what plays the effect
        // (og.vfx.spawn, og.destruction's breakVfx) needs them already.
        if let Some(f) = crate::engine::running(world) {
            // SAFETY: the frame is published while its system runs.
            let ctx = unsafe { f.ctx() };
            if let Some(name) = records.iter().find(|n| ctx.id_by_name(n).is_err()) {
                return Err(format!(
                    "og.load.vfx('{path}') inside a system, before {name} is registered: load it in setup, or name {name} in a system's reads or writes"
                ));
            }
        } else if let Ok(mut w) = eng.world() {
            for name in records {
                crate::engine::lazy::ensure(&eng, &mut w, name)?;
            }
        }
        Ok(handle(i) as u64)
    })
}

pub fn og_vfx_select(world: u32, asset: f64, layers: &[u8]) -> Result<u64, String> {
    let layers: Vec<u32> = crate::host::wire::decode(Some(layers), "layers")?;
    if layers.is_empty() {
        return Err("layers must contain at least one element index".into());
    }
    let eng = crate::engine::engine(world)?;
    let mut registry = lock(&eng.modules.vfx.0);
    let source = index(asset as u64)
        .and_then(|i| registry.get(i))
        .filter(|l| !l.id.is_empty() && asset.fract() == 0.0)
        .ok_or_else(|| format!("{asset} is not a vfx loaded in this world (og.load.vfx)"))?;
    let mut muted = vec![true; source.vfx.elements.len()];
    for i in layers {
        let Some(el) = source.vfx.elements.get(i as usize) else {
            return Err(format!("{}: element index {i} is out of range", source.id));
        };
        if el.muted {
            return Err(format!(
                "{}: element {i} is outside the selection",
                source.id
            ));
        }
        muted[i as usize] = false;
    }
    // The original is always first for this id, so load(path) still finds it.
    if let Some(i) = registry.iter().position(|l| {
        l.id == source.id
            && l.vfx
                .elements
                .iter()
                .map(|e| e.muted)
                .eq(muted.iter().copied())
    }) {
        return Ok(handle(i) as u64);
    }
    let mut vfx = source.vfx.clone();
    for (el, muted) in vfx.elements.iter_mut().zip(muted) {
        el.muted = muted;
    }
    let selection = Loaded::new(
        source.id.clone(),
        source.bundle,
        vfx,
        source.links.clone(),
        source.contacts.clone(),
        source.lives.clone(),
    );
    registry.push(Arc::new(selection));
    Ok(handle(registry.len() - 1) as u64)
}

pub fn og_vfx_info(world: u32, asset: f64) -> Result<crate::host::wire::VfxInfo, String> {
    (|| {
        crate::engine::engine(world)?;
        let l = loaded(world, asset)?;
        let v = &l.vfx;
        Ok(crate::host::wire::VfxInfo {
            asset: asset as u64,
            duration: v.duration,
            r#loop: v.looping,
            sustain: v.sustain.into_iter().flatten().collect(),
            events: v.events.iter().map(|e| e.name.clone()).collect(),
            impact: v
                .events
                .iter()
                .find(|e| e.name == og_bundle::vfx::IMPACT)
                .map_or(-1.0, |e| e.time),
            elements: v
                .elements
                .iter()
                .map(|e| e.kind.name().to_string())
                .collect(),
            params: v.params.iter().map(|p| p.name.clone()).collect(),
            defaults: v.params.iter().map(|p| p.default).collect(),
            switches: v
                .params
                .iter()
                .enumerate()
                .filter(|(i, _)| v.elements.iter().any(|e| e.when == Some(*i)))
                .map(|(_, p)| p.name.clone())
                .collect(),
        })
    })()
}

pub fn og_vfx_spawn(world: u32, desc: Option<&[u8]>) -> Result<u64, String> {
    (|| {
        use crate::host::wire::{self, WireValue};
        let raw = wire::decode::<WireValue>(desc, "desc")?;
        let d: crate::host::wire::VfxSpawnDesc = crate::host::wire::decode(desc, "desc")?;
        let given = |k: &str| match &raw {
            WireValue::Object(fields) => {
                fields.get(k).is_some_and(|v| !matches!(v, WireValue::Null))
            }
            _ => false,
        };
        let asset = d.asset as f64;
        let l = loaded(world, asset)?;
        if d.trail_target.is_some() && (d.layered || d.trail_axis != Vec3::ZERO) {
            return Err("desc.trailTarget requires a 3D effect without trailAxis".into());
        }
        if d.layered {
            if given("trailAxis") && d.trail_axis != Vec3::ZERO {
                return Err("desc.trailAxis is for 3D trails: omit it for layered effects".into());
            }
            // A layered effect draws in the 2D sprite order: every node
            // needs a 2D draw, none silently stays 3D.
            let eng = crate::engine::engine(world)?;
            if let Some(why) = undrawn_layered(&eng.render.borrow().scene, &l).first() {
                return Err(why.clone());
            }
        }
        if d.node.is_some() && d.bone.is_some() {
            return Err("desc.node and desc.bone are mutually exclusive: give one".into());
        }
        if (d.node.is_some() || d.bone.is_some()) && d.parent.is_none() {
            return Err(
                "desc.node / desc.bone names a joint of the parent's og.Animation: give desc.parent too".into(),
            );
        }
        if let Some(g) = d.time_group.filter(|g| *g > 15) {
            return Err(format!("desc.timeGroup is {g}: write a group of 0 to 15"));
        }
        if d.time_groups.len() > 4 || d.time_groups.iter().any(|g| *g > 15) {
            return Err("desc.timeGroups: write up to 4 groups of 0 to 15".into());
        }
        if !d.significance_radius.is_finite() || d.significance_radius < 0.0 {
            return Err("desc.significanceRadius must be finite and non-negative".into());
        }
        if d.params.len() > og_bundle::vfx::MAX_PARAMS {
            return Err(format!(
                "desc.params has {} values; an effect has at most {} params",
                d.params.len(),
                og_bundle::vfx::MAX_PARAMS
            ));
        }
        // Validate the whole set before allocating the effect or any socket.
        // Keep the name for skeleton changes and the node for paced playback.
        let mut anchors = std::collections::BTreeMap::new();
        if !d.anchors.is_empty() {
            // Wire records zero-fill absent numbers, but zero is a real element.
            if let WireValue::Object(fields) = &raw
                && let Some(WireValue::Array(items)) = fields.get("anchors")
                && items
                    .iter()
                    .any(|item| !matches!(item, WireValue::Object(m) if m.contains_key("element")))
            {
                return Err("desc.anchors: each anchor requires an element index".into());
            }
            if d.bone.is_some() || d.node.is_some() {
                return Err("desc.anchors cannot be combined with desc.bone or desc.node".into());
            }
            let parent = d.parent.ok_or("desc.anchors requires desc.parent")?;
            let skeleton: wire::record::Skeleton =
                crate::host::api::component_read_typed(world, parent as f64, "og.Skeleton")?;
            let eng = crate::engine::engine(world)?;
            let rig = eng
                .state
                .borrow()
                .anim
                .as_ref()
                .and_then(|anim| anim.skeleton(skeleton.asset))
                .ok_or("desc.anchors: parent's skeleton is not loaded")?;
            for anchor in &d.anchors {
                let i = anchor.element;
                let Some(el) = l.vfx.elements.get(i as usize).filter(|el| !el.muted) else {
                    return Err(format!(
                        "desc.anchors: element {i} outside the effect or selection"
                    ));
                };
                if matches!(
                    el.kind,
                    VfxKind::Body(_)
                        | VfxKind::Shake { .. }
                        | VfxKind::HitStop
                        | VfxKind::SlowMotion { .. }
                ) {
                    return Err(format!(
                        "desc.anchors: {} element {i} has no position",
                        el.kind.name()
                    ));
                }
                let bone = &anchor.bone;
                if bone.is_empty() || bone.len() > 64 {
                    return Err("desc.anchors: bone must be 1..=64 UTF-8 bytes".into());
                }
                let node = rig
                    .node(bone)
                    .ok_or_else(|| format!("desc.anchors: unknown bone '{bone}'"))?;
                if anchors.insert(i, (bone, node)).is_some() {
                    return Err(format!("desc.anchors repeats element {i}"));
                }
            }
        }
        let mut spawn = serde_json::Map::new();
        if given("position") {
            let p = d.position;
            spawn.insert("position".into(), json!({ "x": p.x, "y": p.y, "z": p.z }));
        }
        if given("quaternion") {
            let q = d.quaternion;
            spawn.insert(
                "quaternion".into(),
                json!({ "x": q.x, "y": q.y, "z": q.z, "w": q.w }),
            );
        }
        if let Some(parent) = d.parent {
            spawn.insert("parent".into(), json!(parent));
        }
        let spawn_bytes = crate::host::wire::encode_value(&WireValue::from(Value::Object(spawn)));
        let e = crate::host::api::og_world_spawn(world, Some(&spawn_bytes))?;
        let bits = e;
        let seed = match d.seed {
            0 => (og_core::hash::splitmix64(bits) as u32).max(1),
            s => s,
        };
        if let Some(node) = d.node {
            let b = crate::host::wire::encode_value(&WireValue::from(json!({ "node": node })));
            crate::host::api::og_world_insert(
                world,
                bits as f64,
                "og.BoneAttachment".into(),
                Some(&b),
            )?;
        } else if let Some(bone) = d.bone.as_deref() {
            if bone.is_empty() || bone.len() > 64 {
                return Err(format!("desc.bone '{}' must be 1..=64 UTF-8 bytes", bone));
            }
            let b = crate::host::wire::encode_value(&WireValue::from(json!({ "bone": bone })));
            crate::host::api::og_world_insert(
                world,
                bits as f64,
                "og.BoneAttachment".into(),
                Some(&b),
            )?;
        }
        if let Some(group) = d.time_group {
            let b = crate::host::wire::encode_value(&WireValue::from(json!({ "group": group })));
            crate::host::api::og_world_insert(world, bits as f64, TIME_GROUP.into(), Some(&b))?;
        }
        // The entity is the effect's own: it goes when the effect ends.
        let mut v = json!({
            "asset": asset,
            "seed": seed,
            "source": d.source.unwrap_or_default(),
            "surfaceTag": d.surface_tag,
            "significanceRadius": d.significance_radius,
            "startTick": crate::host::api::og_world_get_tick(world) + delay_ticks(world, d.delay),
            "despawn": true,
        });
        if given("scale") {
            v["scale"] = json!(d.scale);
        }
        if given("tint") {
            let t = &d.tint;
            v["tint"] = json!({ "r": t.r, "g": t.g, "b": t.b });
        }
        if given("amount") {
            v["amount"] = json!(d.amount);
        }
        if given("emission") {
            v["emission"] = json!(d.emission);
        }
        if given("hue") {
            v["hue"] = json!(d.hue);
        }
        if given("volume") {
            v["volume"] = json!(d.volume);
        }
        if given("shake") {
            v["shake"] = json!(d.shake);
        }
        if given("push") {
            v["push"] = json!(d.push);
        }
        if given("screen") {
            v["screen"] = json!(d.screen);
        }
        if given("hitStop") {
            v["hitStop"] = json!(d.hit_stop.as_str());
        }
        if !d.time_groups.is_empty() {
            v["timeGroups"] = json!(d.time_groups);
        }
        if given("params") {
            v["params"] = json!(d.params);
        }
        if given("layers") {
            v["layers"] = json!(d.layers);
        }
        if given("priority") {
            v["priority"] = json!(d.priority);
        }
        if d.pause_on_hit_stop {
            v["pauseOnHitStop"] = json!(true);
        }
        if let Some(target) = d.beam_target {
            v["beamTarget"] = json!(target);
        }
        if let Some(target) = d.particle_target {
            v["particleTarget"] = json!(target);
        }
        if let Some(target) = d.body {
            v["body"] = json!(target);
        }
        if let Some(target) = d.trail_target {
            v["trailTarget"] = json!(target);
        }
        if given("trailAxis") {
            let a = d.trail_axis;
            v["trailAxis"] = json!({ "x": a.x, "y": a.y, "z": a.z });
        }
        if d.layered {
            v["layered"] = json!(true);
            v["layer"] = json!(d.layer);
        }
        let v_bytes = crate::host::wire::encode_value(&WireValue::from(v));
        crate::host::api::og_world_insert(world, bits as f64, COMPONENT.into(), Some(&v_bytes))?;
        for (element, (bone, node)) in anchors {
            // A sibling, not another effect: the ordinary attachment hierarchy
            // supplies both tick and interpolated frames, including after restore.
            let socket = crate::host::api::og_world_spawn(world, Some(&spawn_bytes))? as f64;
            let part = wire::encode_value(&WireValue::from(
                json!({"anchorFor": e, "element": element}),
            ));
            crate::host::api::og_world_insert(world, socket, PART.into(), Some(&part))?;
            let joint = wire::encode_value(&WireValue::from(json!({"bone": bone, "node": node})));
            crate::host::api::og_world_insert(
                world,
                socket,
                "og.BoneAttachment".into(),
                Some(&joint),
            )?;
        }
        Ok(e)
    })()
}

// ── the tick: events, shakes, parts, the stop and the end ───────────────────

struct VfxSlots {
    asset: Slot,
    seed: Slot,
    source: Slot,
    surface_tag: Slot,
    start_tick: Slot,
    stop_tick: Slot,
    scale: Slot,
    pause_on_hit_stop: Slot,
    volume: Slot,
    shake: Slot,
    hit_stop: Slot,
    time_groups: Slot,
    amount: Slot,
    beam_target: Slot,
    push: Slot,
    tint: Slot,
    hue: Slot,
    params: Slot,
    despawn: Slot,
    layers: Slot,
    layered: Slot,
    layer: Slot,
    ran: Slot,
    ran_from: Slot,
    elapsed: Slot,
    stopped_at: Slot,
    ended: Slot,
}

struct PartSlots {
    anchor_for: Slot,
    element: Slot,
    run: Slot,
    born: Slot,
}

struct TransformSlots {
    position: Slot,
    quaternion: Slot,
}

struct FlipbookSlots {
    playing: Slot,
    time: Slot,
    frame: Slot,
}

struct EndedSlots {
    entity: Slot,
    asset: Slot,
    template: Vec<u8>,
}

struct Records {
    /// og.Lockstep and its `enabled`, in a world that has it.
    lockstep: Option<(SchemaId, Layout, Slot)>,
    vfx: (SchemaId, Layout, VfxSlots),
    event: (SchemaId, Layout),
    ended: (SchemaId, Layout, EndedSlots),
    part: (SchemaId, Layout, PartSlots),
    source: (SchemaId, Layout, Slot),
    transform: (SchemaId, Layout, TransformSlots),
    parent: (SchemaId, Layout, Slot),
    sprite: (SchemaId, Layout),
    flipbook: (SchemaId, Layout, FlipbookSlots),
}

fn layout(world: &World, name: &str, kind: RecordKind) -> og_core::Result<(SchemaId, Layout)> {
    let id = world.id_by_name(name)?;
    Ok((id, Layout::from_schema(world.schema(id)?, kind)))
}

/// A component the system spawns from a partial value: the IDL's layout,
/// whose defaults fill the rest (a schema read back has none).
fn spawned(world: &World, name: &str) -> og_core::Result<(SchemaId, Layout)> {
    let id = world.id_by_name(name)?;
    let decl = og_api::host::RECORDS.iter().find(|d| d.schema == name);
    match decl.and_then(|d| Layout::from_decl(d).ok()) {
        Some(l) => Ok((id, l)),
        None => layout(world, name, RecordKind::Component),
    }
}

/// Registers og.vfx on a world that names og.Vfx or one of its records
/// (`crate::engine::lazy`), after every system scheduled so far.
pub(crate) fn enable(world: &mut World, mount: crate::engine::Mount<'_>) -> og_core::Result<()> {
    if world.systems().contains(&SYSTEM) || RECORDS.iter().any(|n| world.id_by_name(n).is_err()) {
        // Its records register together (crate::engine::lazy's TOGETHER);
        // the last one's enable schedules the system.
        return Ok(());
    }
    let event = layout(world, EVENT, RecordKind::Event)?;
    let (ended_id, ended_l) = spawned(world, ENDED)?;
    let ended_s = EndedSlots {
        entity: Slot::of(&ended_l, "entity"),
        asset: Slot::of(&ended_l, "asset"),
        template: ended_l.encode(None, None).map_err(invalid)?,
    };
    let (vfx_id, vfx_l) = layout(world, COMPONENT, RecordKind::Component)?;
    let vfx_s = VfxSlots {
        asset: Slot::of(&vfx_l, "asset"),
        seed: Slot::of(&vfx_l, "seed"),
        source: Slot::of(&vfx_l, "source"),
        surface_tag: Slot::of(&vfx_l, "surfaceTag"),
        start_tick: Slot::of(&vfx_l, "startTick"),
        stop_tick: Slot::of(&vfx_l, "stopTick"),
        scale: Slot::of(&vfx_l, "scale"),
        pause_on_hit_stop: Slot::of(&vfx_l, "pauseOnHitStop"),
        volume: Slot::of(&vfx_l, "volume"),
        shake: Slot::of(&vfx_l, "shake"),
        hit_stop: Slot::of(&vfx_l, "hitStop"),
        time_groups: Slot::of(&vfx_l, "timeGroups"),
        push: Slot::of(&vfx_l, "push"),
        amount: Slot::of(&vfx_l, "amount"),
        beam_target: Slot::of(&vfx_l, "beamTarget"),
        tint: Slot::of(&vfx_l, "tint"),
        hue: Slot::of(&vfx_l, "hue"),
        params: Slot::of(&vfx_l, "params"),
        despawn: Slot::of(&vfx_l, "despawn"),
        layers: Slot::of(&vfx_l, "layers"),
        layered: Slot::of(&vfx_l, "layered"),
        layer: Slot::of(&vfx_l, "layer"),
        ran: Slot::of(&vfx_l, "ran"),
        ran_from: Slot::of(&vfx_l, "ranFrom"),
        elapsed: Slot::of(&vfx_l, "elapsed"),
        stopped_at: Slot::of(&vfx_l, "stoppedAt"),
        ended: Slot::of(&vfx_l, "ended"),
    };
    let (part_id, part_l) = spawned(world, PART)?;
    let part_s = PartSlots {
        anchor_for: Slot::of(&part_l, "anchorFor"),
        element: Slot::of(&part_l, "element"),
        run: Slot::of(&part_l, "run"),
        born: Slot::of(&part_l, "born"),
    };
    let (src_id, src_l) = spawned(world, "og.AudioSource")?;
    let src_playing = Slot::of(&src_l, "playing");
    let (xf_id, xf_l) = spawned(world, "og.Transform")?;
    let xf_s = TransformSlots {
        position: Slot::of(&xf_l, "position"),
        quaternion: Slot::of(&xf_l, "quaternion"),
    };
    let (par_id, par_l) = spawned(world, "og.Parent")?;
    let par_entity = Slot::of(&par_l, "entity");
    let (fb_id, fb_l) = spawned(world, "og.Flipbook")?;
    let fb_s = FlipbookSlots {
        playing: Slot::of(&fb_l, "playing"),
        time: Slot::of(&fb_l, "time"),
        frame: Slot::of(&fb_l, "frame"),
    };
    let lockstep = layout(world, LOCKSTEP, RecordKind::Resource).ok();
    let lockstep_enabled = lockstep.as_ref().map(|(_, l)| Slot::of(l, "enabled"));
    let mut reads = vec![COMPONENT.into(), PART.into(), "og.Parent".into()];
    reads.extend(lockstep.is_some().then(|| LOCKSTEP.to_string()));
    let r = Records {
        lockstep: lockstep
            .zip(lockstep_enabled)
            .map(|((id, l), enabled)| (id, l, enabled)),
        vfx: (vfx_id, vfx_l, vfx_s),
        event,
        ended: (ended_id, ended_l, ended_s),
        part: (part_id, part_l, part_s),
        source: (src_id, src_l, src_playing),
        transform: (xf_id, xf_l, xf_s),
        parent: (par_id, par_l, par_entity),
        sprite: spawned(world, "og.Sprite")?,
        flipbook: (fb_id, fb_l, fb_s),
    };
    // The engine's own, from its modules: this runs while the engine is being created (a game
    // that names og.Vfx or og.VfxEvent) as well as on first use, before any state can be read.
    let camera_presentation = mount.modules.camera.clone();
    let registry = mount.modules.vfx.0.clone();
    let physics = mount.modules.destruction.clone();
    let engine = mount.id;
    let mut writes: Vec<String> = [
        COMPONENT,
        EVENT,
        ENDED,
        PART,
        "og.AudioSource",
        "og.Transform",
        "og.Parent",
        "og.Sprite",
        "og.Flipbook",
    ]
    .map(String::from)
    .to_vec();
    // Its parts join the effect's time group and hold what blows, pushes and
    // fogs (granted when one registers later: crate::registry).
    for name in [TIME_GROUP].iter().chain(&FIELDS).chain(&contact::RECORDS) {
        if world.id_by_name(name).is_ok() {
            writes.push(name.to_string());
        }
    }
    world.add_system(
        SystemDesc {
            name: SYSTEM.into(),
            reads,
            writes,
            queries: [COMPONENT, PART]
                .iter()
                .map(|n| QueryDesc {
                    read: vec![n.to_string()],
                    ..QueryDesc::default()
                })
                .collect(),
            ..Default::default()
        },
        move |ctx| {
            let physics = crate::bind::destruction::physics(&physics);
            system(
                ctx,
                engine,
                &registry,
                &camera_presentation,
                physics.as_ref(),
                &r,
            )
        },
    )?;
    // og.destruction plays an og.Destructible's breakVfx and hitVfx.
    if world.systems().contains(&crate::bind::destruction::SYSTEM) {
        world.grant(crate::bind::destruction::SYSTEM, &[COMPONENT])?;
    }
    Ok(())
}

/// The IDL layout of `name`, one of [`FIELDS`].
fn field_decl(name: &str) -> Option<&'static Layout> {
    static L: std::sync::OnceLock<Vec<(&'static str, Layout)>> = std::sync::OnceLock::new();
    L.get_or_init(|| {
        let decls = og_api::host::RECORDS.iter();
        decls
            .filter(|d| FIELDS.contains(&d.schema))
            .filter_map(|d| Some((d.schema, Layout::from_decl(d).ok()?)))
            .collect()
    })
    .iter()
    .find_map(|(n, l)| (*n == name).then_some(l))
}

/// og.Vfx's IDL layout, whose defaults fill a partial value (og.destruction's
/// breakVfx and hitVfx).
pub(crate) fn layout_decl() -> Option<&'static Layout> {
    static L: std::sync::OnceLock<Option<Layout>> = std::sync::OnceLock::new();
    L.get_or_init(|| {
        og_api::host::RECORDS
            .iter()
            .find(|d| d.schema == COMPONENT)
            .and_then(|d| Layout::from_decl(d).ok())
    })
    .as_ref()
}

/// og.TimeGroup's IDL layout: what a part joining its effect's group holds.
fn time_group_decl() -> Option<&'static Layout> {
    static L: std::sync::OnceLock<Option<Layout>> = std::sync::OnceLock::new();
    L.get_or_init(|| {
        og_api::host::RECORDS
            .iter()
            .find(|d| d.schema == TIME_GROUP)
            .and_then(|d| Layout::from_decl(d).ok())
    })
    .as_ref()
}

/// The turn that lays +X along `d`: one towards -X goes half round y first,
/// so that in 2D it is mirrored and not upside down.
fn x_along(d: Vec3) -> glam::Quat {
    let d = d.normalize();
    if d.x >= 0.0 {
        return og_core::math::quat_from_rotation_arc(Vec3::X, d);
    }
    let back = Vec3::new(-d.x, d.y, -d.z);
    glam::Quat::from_xyzw(0.0, 1.0, 0.0, 0.0) * og_core::math::quat_from_rotation_arc(Vec3::X, back)
}

/// Where element `el` is `te` seconds into its life, in the effect's
/// space at size `scale`: its offset moved by its motion, and its turn.
fn placed_pose(el: &og_bundle::vfx::VfxElement, te: f32, scale: f32) -> ([f32; 3], [f32; 4]) {
    let (_, q, p) = el.local_at(te).to_scale_rotation_translation();
    let p = p * scale;
    let q = match &el.kind {
        VfxKind::Flipbook { along: Some(d), .. } => q * x_along(*d),
        _ => q,
    };
    ([p.x, p.y, p.z], [q.x, q.y, q.z, q.w])
}

fn placed(el: &og_bundle::vfx::VfxElement, te: f32, scale: f32) -> Value {
    let (p, q) = placed_pose(el, te, scale);
    json!({
        "position": { "x": p[0], "y": p[1], "z": p[2] },
        "quaternion": { "x": q[0], "y": q[1], "z": q[2], "w": q[3] },
    })
}

/// One playing effect's own values, read once for its tick.
struct Look {
    scale: f32,
    tint: Vec3,
    hue: f32,
    layers: u32,
    /// Layered: its flipbooks are flat sprites at its layer.
    layer: Option<i32>,
    /// Its og.TimeGroup's group, which its parts join.
    group: Option<u32>,
}

/// Spawns part `element` of effect `e` (an og.VfxPart child), born at
/// `born` of the effect's seconds, with `extra` (its sound or sprite).
#[allow(clippy::too_many_arguments)]
fn spawn_part(
    ctx: &mut SystemContext<'_>,
    r: &Records,
    e: Entity,
    look: &Look,
    (element, run, born): (usize, u64, f64),
    at: &Value,
    extra: Vec<(SchemaId, Vec<u8>)>,
) -> og_core::Result<()> {
    let part = json!({ "element": element, "run": run, "born": born });
    let mut parts = vec![
        (
            r.part.0,
            r.part.1.encode(None, Some(&part)).map_err(invalid)?,
        ),
        (
            r.transform.0,
            r.transform.1.encode(None, Some(at)).map_err(invalid)?,
        ),
        (
            r.parent.0,
            r.parent
                .1
                .encode(None, Some(&json!({ "entity": e.to_bits() })))
                .map_err(invalid)?,
        ),
    ];
    parts.extend(extra);
    parts.extend(time_group(ctx, look)?);
    ctx.spawn_bytes(parts)?;
    Ok(())
}

/// The og.TimeGroup of what joins the effect's, packed.
fn time_group(
    ctx: &SystemContext<'_>,
    look: &Look,
) -> og_core::Result<Option<(SchemaId, Vec<u8>)>> {
    let (Some(group), Ok(id), Some(l)) =
        (look.group, ctx.id_by_name(TIME_GROUP), time_group_decl())
    else {
        return Ok(None);
    };
    let b = l.encode(None, Some(&json!({ "group": group })));
    Ok(Some((id, b.map_err(invalid)?)))
}

/// Where a wind, force, fog or water element's part is `now`, and what it holds: the
/// engine's own records of such a thing. `push` is og.Vfx.push.
fn field_part(
    el: &og_bundle::vfx::VfxElement,
    now: &VfxFieldNow<'_>,
    look: &Look,
    push: f32,
) -> (Value, Vec<(&'static str, Value)>) {
    let mut at = placed(el, now.seconds, look.scale);
    let radius = now.radius * look.scale;
    let volume = |size: Option<[f32; 3]>, fade: f32| {
        let [x, y, z] = size.unwrap_or([1.0; 3]).map(|v| v * look.scale);
        json!({
            "size": { "x": x, "y": y, "z": z },
            // A radius of 0 is the box.
            "radius": if size.is_some() { 0.0 } else { radius.max(1e-3) },
            "fade": fade * look.scale,
        })
    };
    let held = match now.what {
        VfxFieldKind::Wind { push: way, band } => {
            let kind = match way {
                VfxPush::Outward => "omni",
                VfxPush::Up => "directional",
                VfxPush::Around => "vortex",
            };
            if *way == VfxPush::Up {
                // A motor blows along its -Z.
                let (_, turn) = placed_pose(el, now.seconds, look.scale);
                let up = glam::Quat::from_array(turn)
                    * glam::Quat::from_xyzw(
                        std::f32::consts::FRAC_1_SQRT_2,
                        0.0,
                        0.0,
                        std::f32::consts::FRAC_1_SQRT_2,
                    );
                at["quaternion"] = json!({ "x": up.x, "y": up.y, "z": up.z, "w": up.w });
            }
            let motor = json!({
                "kind": kind, "radius": radius, "strength": now.strength,
                "bandWidth": band * look.scale,
            });
            vec![(WIND, motor)]
        }
        VfxFieldKind::Force { push: way, fade } => {
            let kind = match way {
                VfxPush::Outward => "radial",
                VfxPush::Up => "directional",
                VfxPush::Around => "vortex",
            };
            let field = json!({ "kind": kind, "strength": now.strength * push });
            vec![(FORCE, field), (VOLUME, volume(None, *fade))]
        }
        VfxFieldKind::Fog {
            color,
            scattering,
            fade,
            size,
        } => {
            let c = og_bundle::vfx::hue_rotated(Vec3::from(*color) * look.tint, look.hue);
            let fog = json!({
                "color": { "r": c.x, "g": c.y, "b": c.z },
                "density": now.strength, "scattering": scattering,
            });
            vec![(FOG, fog), (VOLUME, volume(*size, *fade))]
        }
        VfxFieldKind::Water {
            footprint,
            direction: [x, y, z],
            splash,
        } => {
            use crate::bind::water::MAX_HEAD;
            let mut stir = json!({
                "strength": (now.strength * look.scale).clamp(-MAX_HEAD, MAX_HEAD),
                "radius": radius,
                "direction": { "x": x, "y": y, "z": z },
                "splash": splash,
            });
            match footprint {
                VfxFootprint::Disc => stir["kind"] = json!("disc"),
                VfxFootprint::Ring(band) => {
                    stir["kind"] = json!("ring");
                    stir["band"] = json!(band * look.scale);
                }
                VfxFootprint::Strip(length) => {
                    stir["kind"] = json!("strip");
                    stir["length"] = json!(length * look.scale);
                }
            }
            vec![(WATER, stir)]
        }
    };
    (at, held)
}

/// Keeps one part per wind, force, fog and water element in its life, as it is now.
/// `parts` are the effect's own with such an element, whatever run made them.
#[allow(clippy::too_many_arguments)]
fn keep_fields<'a>(
    ctx: &mut SystemContext<'_>,
    r: &Records,
    fx: &Vfx,
    playing: impl Iterator<Item = VfxFieldNow<'a>>,
    parts: &[(usize, Entity)],
    (look, push, start): (&Look, f32, u64),
    parent: impl Fn(usize) -> Entity,
) -> og_core::Result<()> {
    let mut kept = Vec::new();
    for now in playing {
        let barred = push == 0.0 && matches!(now.what, VfxFieldKind::Force { .. });
        if now.strength == 0.0 || barred {
            continue;
        }
        let el = &fx.elements[now.element];
        let (at, held) = field_part(el, &now, look, push);
        let mut bytes = Vec::with_capacity(held.len());
        for (name, value) in &held {
            // Unregistered (an effect the world never loaded): nothing to hold.
            let (Ok(id), Some(l)) = (ctx.id_by_name(name), field_decl(name)) else {
                continue;
            };
            bytes.push((id, l.encode(None, Some(value)).map_err(invalid)?));
        }
        let Some(&(_, part)) = parts.iter().find(|(i, _)| *i == now.element) else {
            let at_life = (now.element, start, f64::from(el.at));
            spawn_part(ctx, r, parent(now.element), look, at_life, &at, bytes)?;
            continue;
        };
        kept.push(part);
        bytes.push((
            r.transform.0,
            r.transform.1.encode(None, Some(&at)).map_err(invalid)?,
        ));
        for (id, b) in bytes {
            if ctx.get_bytes(part, id)? != b {
                ctx.set_bytes(part, id, &b)?;
            }
        }
    }
    for (_, part) in parts {
        if !kept.contains(part) {
            ctx.despawn(*part)?;
        }
    }
    Ok(())
}

/// A flipbook part's sprite and og.Flipbook, `te` seconds into its clip.
fn flipbook_part(
    r: &Records,
    fx: &Vfx,
    values: &og_bundle::vfx::VfxValues,
    element: usize,
    link: &Link,
    look: &Look,
    te: f32,
) -> og_core::Result<Vec<(SchemaId, Vec<u8>)>> {
    let el = &fx.elements[element];
    let (
        VfxKind::Flipbook {
            size,
            along,
            color,
            look: fx_look,
            ..
        },
        Link::Flipbook {
            sheet,
            texture,
            aspect,
            ..
        },
    ) = (&el.kind, link)
    else {
        return Ok(Vec::new());
    };
    // Its colour tinted and turned as the drawn elements' are.
    let c = og_bundle::vfx::hue_rotated(
        Vec3::new(color[0], color[1], color[2]) * look.tint,
        look.hue,
    );
    let size = size * look.scale * fx.amount(element, values);
    let adds = matches!(fx_look, FxLook::Emissive { opacity, .. } if *opacity < 0.5);
    let mut sprite = json!({
        "texture": texture,
        "width": size * aspect,
        "height": size,
        "facing": match (look.layer, along) {
            (Some(_), _) => "none",
            (None, Some(_)) => "along",
            (None, None) => "camera",
        },
        "color": { "r": c.x, "g": c.y, "b": c.z },
        "opacity": color[3],
        "blend": if adds { "additive" } else { "alpha" },
        // A drawing keeps the colours it was drawn in, outside exposure,
        // bloom, fog and the tone curve; an added one is light, and goes
        // through them with the scene.
        "toneMapped": adds,
        "layers": look.layers,
    });
    if let Some(layer) = look.layer {
        sprite["layer"] = json!(layer);
    }
    // og.vfx plays it on the effect's clock (og.flipbook leaves a stopped
    // flipbook's time to it).
    let frame = flipbook_frame(link, te);
    let book = json!({ "sheet": sheet, "clip": 0, "playing": false, "time": te, "frame": frame });
    Ok(vec![
        (
            r.sprite.0,
            r.sprite.1.encode(None, Some(&sprite)).map_err(invalid)?,
        ),
        (
            r.flipbook.0,
            r.flipbook.1.encode(None, Some(&book)).map_err(invalid)?,
        ),
    ])
}

/// The clip's frame a flipbook element shows `te` seconds into its clip.
pub(crate) fn flipbook_frame(link: &Link, te: f32) -> u32 {
    match link {
        Link::Flipbook { clip: Some(c), .. } => c.frame_at(te),
        _ => 0,
    }
}

/// Updates `e`'s `og.Transform` position and quaternion in place without JSON.
fn patch_transform(
    ctx: &SystemContext<'_>,
    e: Entity,
    (id, l, s): &(SchemaId, Layout, TransformSlots),
    el: &og_bundle::vfx::VfxElement,
    te: f32,
    scale: f32,
) -> og_core::Result<()> {
    let orig = ctx.get_bytes(e, *id)?;
    let mut out = orig.clone();
    let (p, q) = placed_pose(el, te, scale);
    let mut row = RowMut::new(l, &mut out);
    row.set_vec3(&s.position, p);
    row.set_quat(&s.quaternion, q);
    if out != orig {
        ctx.set_bytes(e, *id, &out)?;
    }
    Ok(())
}

/// Updates `e`'s `og.Flipbook` playback state in place without JSON.
fn patch_flipbook(
    ctx: &SystemContext<'_>,
    e: Entity,
    (id, l, s): &(SchemaId, Layout, FlipbookSlots),
    time: f32,
    frame: u32,
) -> og_core::Result<()> {
    let orig = ctx.get_bytes(e, *id)?;
    let mut out = orig.clone();
    let mut row = RowMut::new(l, &mut out);
    row.set_bool(&s.playing, false);
    row.set_f32(&s.time, time);
    row.set_u32(&s.frame, frame);
    if out != orig {
        ctx.set_bytes(e, *id, &out)?;
    }
    Ok(())
}

/// Whether several peers run this world together (og.Lockstep.enabled, the
/// same on each).
fn in_session(ctx: &SystemContext<'_>, r: &Records) -> og_core::Result<bool> {
    let Some((id, l, enabled)) = &r.lockstep else {
        return Ok(false);
    };
    let bytes = ctx.resource_bytes(*id)?;
    Ok(Row::new(l, &bytes).flag(enabled).unwrap_or(false))
}

/// Whether an effect's hit-stop and slow-motion elements may hold time
/// (og.Vfx.hitStop).
fn holds_time(ctx: &SystemContext<'_>, r: &Records, row: &Row<'_>) -> og_core::Result<bool> {
    Ok(match row.text(&r.vfx.2.hit_stop).as_deref() {
        Some("always") => true,
        Some("never") => false,
        _ => !in_session(ctx, r)?,
    })
}

/// What the slow-motion elements playing this tick make of time: the slowest
/// for the whole world, and for each group they are kept to.
struct Paces {
    all: Option<f32>,
    groups: [Option<f32>; og_core::TIME_GROUPS],
}

impl Default for Paces {
    fn default() -> Self {
        Paces {
            all: None,
            groups: [None; og_core::TIME_GROUPS],
        }
    }
}

impl Paces {
    fn add(&mut self, groups: &[u32], pace: f32) {
        let slower = |at: &mut Option<f32>| *at = Some(at.map_or(pace, |p| p.min(pace)));
        if groups.is_empty() {
            slower(&mut self.all);
        }
        for g in groups {
            if let Some(at) = self.groups.get_mut(*g as usize) {
                slower(at);
            }
        }
    }

    /// Writes them where they changed, back to 1 once none plays.
    fn write(self, ctx: &SystemContext<'_>) -> og_core::Result<()> {
        let all = self.all.unwrap_or(1.0);
        if ctx.time_scale().pace != all {
            ctx.set_pace(all)?;
        }
        if let Some(now) = ctx.time_groups() {
            let mut next = now;
            next.set_paces(&self.groups.map(|p| p.unwrap_or(1.0)))?;
            if next != now {
                ctx.edit_time_groups(|g| {
                    *g = next;
                    Ok(())
                })?;
            }
        }
        Ok(())
    }
}

fn system(
    ctx: &mut SystemContext<'_>,
    engine: u32,
    registry: &Mutex<Vec<Arc<Loaded>>>,
    camera_presentation: &Mutex<crate::present::feel::CameraPresentation>,
    physics: Option<&og_physics::PhysicsSystem>,
    r: &Records,
) -> og_core::Result<()> {
    let mut rows = Vec::new();
    for a in ctx.query(0)? {
        rows.extend_from_slice(a.entities());
    }
    og_core::sort::sort_by_key(&mut rows, |e| e.index());
    let live = |bits| {
        let entity = Entity::from_bits(bits);
        rows.binary_search_by_key(&entity.index(), |x| x.index())
            .is_ok_and(|k| rows[k] == entity)
    };
    // An anchor shares the skeleton parent with its effect. Its sprite or
    // sound children still belong to that effect's one clock and cleanup.
    let (part_id, part_l, part_s) = &r.part;
    let mut anchors: IdMap<u64, IdMap<usize, Entity>> = IdMap::new();
    let mut owners = IdMap::new();
    let mut children = Vec::new();
    for a in ctx.query(1)? {
        for &c in a.entities() {
            let bytes = ctx.get_bytes(c, *part_id)?;
            let part = Row::new(part_l, &bytes);
            let owner = part.uint(&part_s.anchor_for).unwrap_or(0);
            if owner == 0 {
                children.push(c);
            } else {
                owners.insert(c.to_bits(), owner);
                if live(owner) {
                    let element = part.uint(&part_s.element).unwrap_or(0) as usize;
                    anchors.entry(owner).or_default().insert(element, c);
                } else {
                    ctx.despawn(c)?;
                }
            }
        }
    }
    let mut parts_of: IdMap<u64, Vec<Entity>> = IdMap::new();
    for c in children {
        let Ok(bytes) = ctx.get_bytes(c, r.parent.0) else {
            continue;
        };
        let p = Row::new(&r.parent.1, &bytes).uint(&r.parent.2).unwrap_or(0);
        let owner = owners.get(&p).copied().unwrap_or(p);
        if live(owner) {
            parts_of.entry(owner).or_default().push(c);
        } else if owner != p {
            ctx.despawn(c)?;
        }
    }
    if rows.is_empty() {
        return Paces::default().write(ctx);
    }
    let mut paces = Paces::default();
    let time = ctx.time();
    let rate = time.rate as f32;
    let tick = time.tick;
    let groups = ctx.time_groups();

    let (vfx_id, vfx_l, vfx_s) = &r.vfx;
    let loaded = lock(registry).clone();
    let mut params_buf = Vec::new();
    let eps = 1e-4 / f64::from(rate);
    for &e in &rows {
        let mut bytes = ctx.get_bytes(e, *vfx_id)?;
        let row = Row::new(vfx_l, &bytes);
        let asset = row.uint(&vfx_s.asset).unwrap_or(0);
        let start = row.uint(&vfx_s.start_tick).unwrap_or(UNSET);
        let Some(l) = index(asset).and_then(|i| loaded.get(i)) else {
            continue;
        };
        if start == UNSET || tick < start {
            continue;
        }
        let fx = &l.vfx;
        let ran = row.uint(&vfx_s.ran).unwrap_or(UNSET);
        // A startTick it has not run from plays from the start, written
        // before or after og.vfx ran this tick.
        let first = ran == UNSET || row.uint(&vfx_s.ran_from).unwrap_or(UNSET) != start;
        if !first && (ran >= tick || row.flag(&vfx_s.ended).unwrap_or(false)) {
            continue;
        }
        let held = row.flag(&vfx_s.pause_on_hit_stop) == Some(true);
        let ts = f64::from(ctx.effect_pace(groups.as_ref(), e, held));
        let per_tick = ts / f64::from(rate);
        let prev = if first {
            0.0
        } else {
            row.num(&vfx_s.elapsed).unwrap_or(0.0).max(0.0)
        };
        if first && row.flag(&vfx_s.layered) == Some(true) {
            warn_undrawn_layered(engine, tick, l);
        }
        // Through this tick: from its start on a first run (frozen, none).
        let next = prev + (tick - if first { start } else { ran + 1 } + 1) as f64 * per_tick;
        // Stopped as stopTick started (its seconds as the tick before left
        // them): from there it cues nothing.
        let mut stopped_at = if first {
            -1.0
        } else {
            row.num(&vfx_s.stopped_at).unwrap_or(-1.0)
        };
        let stop_tick = row.uint(&vfx_s.stop_tick).unwrap_or(0);
        if stopped_at < 0.0 && stop_tick != 0 && stop_tick >= start && tick >= stop_tick {
            let from = if first { start } else { ran + 1 };
            stopped_at = (prev + stop_tick.saturating_sub(from) as f64 * per_tick).min(next);
        }
        let stopped = (stopped_at >= 0.0).then_some(stopped_at);
        let stop = fx.stops_at(stopped, rate);
        // Cues run through a non-looping effect's last tick (its end's
        // events), and to a stop. For `sustain` released at or past `sustain[0]`,
        // cues continue through the outro up to `stop + 1 tick`.
        let early = stopped.is_some_and(|s| fx.early_release(s, rate));
        let cue_end = if fx.sustain.is_some() {
            match (stopped, stop) {
                (Some(_), Some(end)) if !early => end + 1.0 / f64::from(rate),
                (Some(s), _) => s,
                (None, _) => f64::INFINITY,
            }
        } else {
            match (stopped, fx.looping) {
                (Some(s), _) => s,
                (None, false) => fx.cycle_seconds(rate) + 1.0 / f64::from(rate),
                (None, true) => f64::INFINITY,
            }
        };
        let seed = row.uint(&vfx_s.seed).map_or(0, |x| x as u32);
        let hue = row.num(&vfx_s.hue).map_or(0.0, |x| x as f32);
        let look = Look {
            scale: row.num(&vfx_s.scale).map_or(1.0, |x| x as f32),
            tint: Vec3::new(
                row.lane(&vfx_s.tint, "r").map_or(1.0, |x| x as f32),
                row.lane(&vfx_s.tint, "g").map_or(1.0, |x| x as f32),
                row.lane(&vfx_s.tint, "b").map_or(1.0, |x| x as f32),
            ),
            hue: if hue.is_finite() { hue } else { 0.0 },
            layers: row.uint(&vfx_s.layers).map_or(1, |x| x as u32),
            layer: row
                .flag(&vfx_s.layered)
                .unwrap_or(false)
                .then(|| row.int(&vfx_s.layer).map_or(0, |x| x as i32)),
            group: ctx
                .id_by_name(TIME_GROUP)
                .ok()
                .and_then(|_| ctx.get::<og_core::TimeGroup>(e).ok())
                .map(|g| g.group),
        };
        let despawn = row.flag(&vfx_s.despawn).unwrap_or(false);
        row.list_f32(&vfx_s.params, &mut params_buf);
        let mut values = fx.values(&params_buf);
        values.amount = row.num(&vfx_s.amount).map_or(1.0, |x| x as f32);
        let to = next.min(cue_end);
        let cues = if to > prev {
            fx.cues_timed_stopped(seed, &values, prev, to, rate, stopped)
        } else {
            Vec::new()
        };
        let mut sounding = false;
        let sockets = anchors.get(&e.to_bits());
        let parent = |i| sockets.and_then(|a| a.get(&i)).copied().unwrap_or(e);
        for cue in cues {
            match cue {
                VfxCue::Event(ev) => {
                    let value = json!({
                        "entity": e.to_bits(), "asset": asset, "name": ev.name, "time": ev.time,
                        "params": &values.params[..fx.params.len()], "seed": seed,
                        "source": row.uint(&vfx_s.source).unwrap_or(0),
                        "surfaceTag": row.uint(&vfx_s.surface_tag).unwrap_or(0),
                    });
                    let b = r.event.1.encode(None, Some(&value)).map_err(invalid)?;
                    ctx.send_bytes(r.event.0, &b)?;
                }
                VfxCue::Shake { trauma } => {
                    let trauma =
                        (trauma * row.num(&vfx_s.shake).map_or(1.0, |x| x as f32)).min(1.0);
                    if trauma > 0.0 {
                        lock(camera_presentation)
                            .push_op(crate::present::feel::CameraOp::Shake(trauma));
                    }
                }
                VfxCue::HitStop { seconds } => {
                    // As long as the effect takes to play that part of it.
                    let ticks = (f64::from(seconds) / per_tick).round();
                    if ticks >= 1.0 && holds_time(ctx, r, &row)? {
                        let ticks = ticks.min(f64::from(u32::MAX)) as u32;
                        match row.uints(&vfx_s.time_groups) {
                            kept if kept.is_empty() => ctx.hit_stop(ticks)?,
                            // Unregistered, no entity is in a group to hold.
                            _ if groups.is_none() => {}
                            kept => {
                                for group in kept {
                                    ctx.group_hit_stop(group, ticks)?;
                                }
                            }
                        }
                    }
                }
                VfxCue::Sound {
                    element,
                    playback_rate,
                    tick: k,
                } => {
                    let el = &fx.elements[element];
                    let (VfxKind::Sound { volume, .. }, Link::Sound(sound)) =
                        (&el.kind, &l.links[element])
                    else {
                        continue;
                    };
                    let born = k as f64 / f64::from(rate);
                    let volume = volume
                        * fx.amount(element, &values)
                        * row.num(&vfx_s.volume).map_or(1.0, |x| x as f32);
                    if volume <= 0.0 {
                        continue;
                    }
                    let src = json!({
                        "sound": sound, "volume": volume, "playbackRate": playback_rate,
                        "playing": true, "spatial": true,
                    });
                    let b = r.source.1.encode(None, Some(&src)).map_err(invalid)?;
                    let at = placed(el, (next - born).max(0.0) as f32, look.scale);
                    spawn_part(
                        ctx,
                        r,
                        parent(element),
                        &look,
                        (element, start, born),
                        &at,
                        vec![(r.source.0, b)],
                    )?;
                    sounding = true;
                }
            }
        }
        if let Some(pace) = fx.pace_at(seed, &values, next, rate, stopped)
            && holds_time(ctx, r, &row)?
        {
            paces.add(&row.uints(&vfx_s.time_groups), pace);
        }
        let mut fields = Vec::new();
        let mut contacts = Vec::new();
        let mut books = Vec::new();
        // Its parts: moved and played on its clock; a sound goes once played.
        for &c in parts_of.get(&e.to_bits()).map_or(&[][..], Vec::as_slice) {
            let pb = ctx.get_bytes(c, *part_id)?;
            let p = Row::new(part_l, &pb);
            let element = p.uint(&part_s.element).unwrap_or(u64::MAX) as usize;
            let run = p.uint(&part_s.run).unwrap_or(UNSET);
            let born = p.num(&part_s.born).unwrap_or(0.0);
            let playing = ctx
                .get_bytes(c, r.source.0)
                .ok()
                .map(|b| Row::new(&r.source.1, &b).flag(&r.source.2).unwrap_or(false));
            let Some(el) = fx.elements.get(element) else {
                ctx.despawn(c)?;
                continue;
            };
            let te = (next - born).max(0.0) as f32;
            match (playing, &el.kind) {
                // A sound lives out, an earlier run's too.
                (Some(false), _) => ctx.despawn(c)?,
                (None, VfxKind::Field(_)) => fields.push((element, c)),
                (None, kind) if kind.contact().is_some() => contacts.push((element, c)),
                (Some(true), _) if run != start => {}
                (Some(true), _) => {
                    sounding = true;
                    patch_transform(ctx, c, &r.transform, el, te, look.scale)?;
                }
                (None, VfxKind::Flipbook { .. }) if run == start => books.push((element, c)),
                (None, _) => ctx.despawn(c)?,
            }
        }
        // Its flipbooks show as its meshes do, by where its clock is; those that
        // fill the screen are the frame's alone.
        let shown = fx.flipbooks_at(&values, next, rate, stopped);
        for (element, te) in shown {
            if matches!(
                fx.elements[element].kind,
                VfxKind::Flipbook { fill: true, .. }
            ) {
                continue;
            }
            let (el, link) = (&fx.elements[element], &l.links[element]);
            if let Some(k) = books.iter().position(|(i, _)| *i == element) {
                let (_, c) = books.swap_remove(k);
                patch_flipbook(ctx, c, &r.flipbook, te, flipbook_frame(link, te))?;
                patch_transform(ctx, c, &r.transform, el, te, look.scale)?;
                continue;
            }
            let extra = flipbook_part(r, fx, &values, element, link, &look, te)?;
            let at = placed(el, te, look.scale);
            let born = next - f64::from(te);
            spawn_part(
                ctx,
                r,
                parent(element),
                &look,
                (element, start, born),
                &at,
                extra,
            )?;
        }
        for (_, c) in books {
            ctx.despawn(c)?;
        }
        let push = row.num(&vfx_s.push).map_or(0.0, |x| x as f32);
        let playing = fx.fields_at(seed, &values, next, rate, stopped);
        keep_fields(ctx, r, fx, playing, &fields, (&look, push, start), parent)?;
        // Held still, it moves into nothing and lands on nothing.
        if next > prev {
            let caster = contact::Caster {
                entity: e,
                loaded: l,
                vfx: &bytes,
                asset,
                source: row.uint(&vfx_s.source).unwrap_or(0),
                beam_target: row.uint(&vfx_s.beam_target).unwrap_or(0),
                seed,
                start,
                elapsed: next,
                look: &look,
            };
            let playing = fx.contacts_at(&values, next, rate, stopped);
            contact::keep(ctx, r, physics, &caster, playing, &contacts, parent)?;
        }
        // Ended once stopped and what it left lived out: its emitters'
        // particles and its trails' points (from where each stopped), and
        // its sounds.
        let done = stop.is_some_and(|s| {
            let lived = fx
                .elements
                .iter()
                .zip(&l.lives)
                .filter(|(el, live)| !el.muted && **live > 0.0)
                .map(|(el, live)| {
                    let end = if let Some([_, s1]) = fx.sustain {
                        let rel = stopped.unwrap_or(s);
                        if early {
                            rel.min(if el.life > 0.0 {
                                f64::from(el.at + el.life)
                            } else {
                                rel
                            })
                        } else if el.at >= s1 - 1e-4 {
                            if el.life > 0.0 {
                                s.min(rel + f64::from((el.at + el.life - s1).max(0.0)))
                            } else {
                                s
                            }
                        } else if el.life == 0.0 || el.at + el.life > s1 + 1e-4 {
                            s
                        } else {
                            rel
                        }
                    } else if fx.looping || el.life <= 0.0 {
                        s
                    } else {
                        s.min(f64::from(el.at + el.life))
                    };
                    end + f64::from(*live)
                })
                .fold(s, f64::max);
            next + eps >= lived.max(cue_end)
        }) && !sounding;
        {
            let mut out = RowMut::new(vfx_l, &mut bytes);
            out.set_u32(&vfx_s.ran, tick as u32);
            out.set_u32(&vfx_s.ran_from, start as u32);
            out.set_f64(&vfx_s.elapsed, next);
            out.set_f64(&vfx_s.stopped_at, stopped_at);
            out.set_bool(&vfx_s.ended, done);
        }
        ctx.set_bytes(e, *vfx_id, &bytes)?;
        if done {
            let mut b = r.ended.2.template.clone();
            {
                let mut out = RowMut::new(&r.ended.1, &mut b);
                out.set_u64(&r.ended.2.entity, e.to_bits());
                out.set_u64(&r.ended.2.asset, asset);
            }
            ctx.send_bytes(r.ended.0, &b)?;
            if despawn {
                if let Some(sockets) = sockets {
                    for &socket in sockets.values() {
                        ctx.despawn(socket)?;
                    }
                }
                ctx.despawn(e)?;
            }
        }
    }
    paces.write(ctx)
}

/// VfxSpawnDesc.delay in whole ticks of the world's fixed rate, rounded up.
fn delay_ticks(world: u32, delay: f32) -> u32 {
    if delay <= 0.0 {
        return 0;
    }
    let tick = match crate::engine::running(world) {
        // SAFETY: the frame is published while its system runs.
        Some(f) => unsafe { f.ctx() }.time().seconds(1),
        None => crate::engine::engine(world)
            .ok()
            .and_then(|e| e.world_ref().map(|w| w.time().seconds(1)).ok())
            .unwrap_or(1.0 / 60.0),
    };
    (f64::from(delay) / tick - 1e-9).ceil().max(0.0) as u32
}
