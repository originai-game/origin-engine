//! Looks and palettes (IDL `load.look`, `load.lookInfo`, `load.palette`,
//! `render.applyLook`, `render.look`, `GameDesc.look`): a cooked `type
//! look` blob (og-bundle's `look` module: flattened and checked against the
//! records by the cook) is loaded with every asset it names, and applying
//! it writes the resources it names whole, through the same path as
//! `world.setResource` (so a system that applies one must declare those
//! writes). A look is the scene alone: the UI's pack and seeds are the
//! project's (project.ts's `ui`, configured at boot).
//!
//! A look is data over existing resources: applying one changes nothing
//! the world could not change by itself, and rendering reads the resources
//! as always (`crate::present::fx` maps `Stylise` and `MaterialStyle` into the
//! scene). A snapshot carries the resources; [`LookState::applied`] is only
//! what `og.render.look` answers.
//!
//! A palette or a look in a streaming group's pack is let go when the
//! group unloads (`crate::world::stream`): the palette leaves the renderer and
//! Stylise.palette quantises to none until the group is resident again,
//! when it is added back ([`resolve`]); the look's values go and applying
//! it is refused until then. One the frame still uses (the stylisation's
//! palette, the look last applied) is kept, with a warning naming it.

use crate::engine::Engine;
use og_bundle::look::{ANIMATED_FIELDS, LookFile, LookValue};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

/// One loaded look: its file and, per resource it sets, the fields as the
/// resource's JSON with the assets it names loaded.
pub(crate) struct LoadedLook {
    pub id: String,
    pub file: LookFile,
    pub values: Vec<(String, Map<String, Value>)>,
    /// False once its streaming group unloaded it (its values are gone
    /// until the group is resident again).
    pub resident: bool,
}

/// The looks and palettes an engine loaded.
#[derive(Default)]
pub(crate) struct LookState {
    pub looks: Vec<LoadedLook>,
    pub by_path: BTreeMap<String, usize>,
    pub look_bundles: BTreeMap<usize, usize>,
    /// The look last applied.
    pub applied: Option<usize>,
    /// Palettes by load index (`og.load.palette`): the asset id and the
    /// renderer's palette (`None` while its streaming group is not resident).
    pub palettes: Vec<(String, Option<og_render::PaletteHandle>)>,
    pub palette_by_path: BTreeMap<String, usize>,
    pub palette_bundles: BTreeMap<usize, usize>,
}

fn handle_value(i: usize) -> Value {
    json!(crate::world::assets::handle(i) as f64)
}

/// Reads a cooked palette and adds it to the renderer.
fn add_palette(eng: &Engine, id: &str) -> Result<og_render::PaletteHandle, String> {
    let colors = {
        let assets = eng.assets.borrow();
        let (bytes, bundle) = assets.blob(id)?;
        bundle
            .palette(id, bytes.bytes())
            .map_err(|e| e.to_string())?
    };
    Ok(eng
        .render
        .borrow_mut()
        .scene
        .add_palette(og_render::Palette { colors }))
}

/// `og.load.palette`: a cooked `.hex` or `.gpl` palette added to the
/// renderer once.
pub(crate) fn load_palette(eng: &Engine, path: &str) -> Result<usize, String> {
    let id = og_bundle::runtime::asset_id(path).to_string();
    if let Some(&i) = eng.render.borrow().fx.look.palette_by_path.get(&id) {
        return Ok(i);
    }
    let owner = eng.assets.borrow().source(&id, None).ok();
    let h = add_palette(eng, &id)?;
    let mut rs = eng.render.borrow_mut();
    let state = &mut rs.fx.look;
    state.palettes.push((id.clone(), Some(h)));
    let i = state.palettes.len() - 1;
    state.palette_by_path.insert(id, i);
    if let Some(b) = owner {
        state.palette_bundles.insert(i, b);
    }
    Ok(i)
}

/// The asset a handle field names, loaded by its column's loader.
fn load_handle(eng: &Engine, column: &str, path: &str) -> Result<Value, String> {
    let i = match column {
        "Texture" => crate::world::assets::load_texture(eng, path)?,
        "Lut" => crate::present::fx::load_lut(eng, path)?,
        "Palette" => load_palette(eng, path)?,
        "EnvironmentMap" => crate::present::environment::load(eng, path)?,
        "Post" => crate::present::views::load_post(eng, path)?,
        other => return Err(format!("a {other} is not loaded by a look")),
    };
    Ok(handle_value(i))
}

fn numbers(v: &[LookValue]) -> Vec<f64> {
    v.iter().filter_map(LookValue::as_f64).collect()
}

/// One field's values as the resource's JSON (the cook checked them).
fn field_value(
    eng: &Engine,
    decl: &og_api::host::FieldDecl,
    v: &[LookValue],
) -> Result<Value, String> {
    if !decl.variants.is_empty() {
        return Ok(json!(
            v.first().and_then(LookValue::as_word).unwrap_or_default()
        ));
    }
    let n = numbers(v);
    if decl.list > 0 {
        // A list on its one line: numbers, or a handle per element by its
        // asset id, each loaded by the element's loader.
        if matches!(decl.column, "f32" | "f64" | "u32" | "i32") {
            return Ok(json!(n));
        }
        return v
            .iter()
            .map(|x| match x.as_str() {
                Some(path) => load_handle(eng, decl.column, path),
                None => Err(format!("{} takes asset ids", decl.name)),
            })
            .collect::<Result<Vec<_>, _>>()
            .map(Value::Array);
    }
    let at = |i: usize| n.get(i).copied().unwrap_or(0.0);
    Ok(match decl.column {
        "bool" => json!(v.first().and_then(LookValue::as_word) == Some("true")),
        "f32" | "f64" | "u32" | "i32" => json!(at(0)),
        "Color" => json!({ "r": at(0), "g": at(1), "b": at(2) }),
        "Vector2" => json!({ "x": at(0), "y": at(1) }),
        "Vector3" => json!({ "x": at(0), "y": at(1), "z": at(2) }),
        column => match v.first().and_then(LookValue::as_str) {
            Some(path) => load_handle(eng, column, path)?,
            None => return Err(format!("{} takes an asset id", decl.name)),
        },
    })
}

/// What a look's blob holds, read with the assets it names loaded.
type LookParts = (LookFile, Vec<(String, Map<String, Value>)>);

fn read(eng: &Engine, id: &str) -> Result<LookParts, String> {
    let id = id.to_string();
    let file = {
        let assets = eng.assets.borrow();
        let (bytes, bundle) = assets.blob(&id)?;
        bundle.look(&id, bytes.bytes()).map_err(|e| e.to_string())?
    };
    let mut values = Vec::new();
    for block in &file.blocks {
        let schema = format!("og.{}", block.resource);
        let record = og_api::host::RECORDS
            .iter()
            .find(|r| r.schema == schema && r.kind == "resource")
            .ok_or_else(|| format!("{id}: {} is not a resource of this engine", block.resource))?;
        let mut map = Map::new();
        for (field, v, _) in &block.fields {
            let decl = record
                .fields
                .iter()
                .find(|f| f.name == field)
                .ok_or_else(|| {
                    format!(
                        "{id}: {} has no field '{field}' (cook it again)",
                        block.resource
                    )
                })?;
            let value =
                field_value(eng, decl, v).map_err(|e| format!("{id}: {}.{e}", block.resource))?;
            map.insert(field.clone(), value);
        }
        values.push((block.resource.clone(), map));
    }
    Ok((file, values))
}

/// `og.load.look`: the look's load index, the assets it names loaded
/// (once per path).
pub(crate) fn load(eng: &Engine, path: &str) -> Result<usize, String> {
    let id = og_bundle::runtime::asset_id(path).to_string();
    if let Some(&i) = eng.render.borrow().fx.look.by_path.get(&id) {
        return Ok(i);
    }
    let owner = eng.assets.borrow().source(&id, None).ok();
    let (file, values) = read(eng, &id)?;
    let mut rs = eng.render.borrow_mut();
    let state = &mut rs.fx.look;
    state.looks.push(LoadedLook {
        id: id.clone(),
        file,
        values,
        resident: true,
    });
    let i = state.looks.len() - 1;
    state.by_path.insert(id, i);
    if let Some(b) = owner {
        state.look_bundles.insert(i, b);
    }
    Ok(i)
}

/// At a tick boundary: adds back the palettes and reads again the looks
/// whose streaming group is resident again after an unload let them go.
pub(crate) fn resolve(eng: &Engine) {
    let palettes: Vec<(usize, String)> = {
        let rs = eng.render.borrow_detached();
        let palettes = rs.fx.look.palettes.iter().enumerate();
        palettes
            .filter(|(_, (id, h))| h.is_none() && !id.is_empty())
            .map(|(i, (id, _))| (i, id.clone()))
            .collect()
    };
    let looks: Vec<(usize, String)> = {
        let rs = eng.render.borrow_detached();
        let looks = rs.fx.look.looks.iter().enumerate();
        looks
            .filter(|(_, l)| !l.resident && !l.id.is_empty())
            .map(|(i, l)| (i, l.id.clone()))
            .collect()
    };
    for (i, id) in palettes {
        if let Ok(h) = add_palette(eng, &id) {
            eng.render.borrow_mut().fx.look.palettes[i].1 = Some(h);
        }
    }
    for (i, id) in looks {
        if let Ok((file, values)) = read(eng, &id) {
            let mut rs = eng.render.borrow_mut();
            let look = &mut rs.fx.look.looks[i];
            look.file = file;
            look.values = values;
            look.resident = true;
        }
    }
}

/// `og.render.applyLook`: every resource the look names replaced whole
/// (its fields from the look, the rest at their defaults, the animated ones
/// kept). Inside a
/// system, an art resource the system did not declare among its writes is
/// left as it is rather than refused.
pub(crate) fn apply(eng: &Engine, index: usize) -> Result<(), String> {
    let values = {
        let rs = eng.render.borrow();
        let look = rs
            .fx
            .look
            .looks
            .get(index)
            .ok_or("that look is not loaded in this world")?;
        if !look.resident {
            return Err(format!(
                "{}: its streaming group is not resident (the look loads with it)",
                look.id
            ));
        }
        look.values.clone()
    };
    for (resource, fields) in &values {
        let schema = format!("og.{resource}");
        // The art contract (ArtPalette and the rest) is the game's, read by
        // the cook before any code runs: a look applied inside a system
        // writes it only where the system declared it, and otherwise leaves
        // it as it is, so a system that declares the frame's resources (as
        // every game before the art contract does) applies its looks as
        // before.
        if og_bundle::look::ART_RESOURCES.contains(&resource.as_str())
            && let Some(f) = crate::engine::running(eng.id)
            && !eng.state.borrow().systems[f.system]
                .writes
                .contains(&schema)
        {
            continue;
        }
        let layout = eng
            .state
            .borrow()
            .layouts
            .get(&schema)
            .cloned()
            .ok_or_else(|| format!("{resource} is not registered with this world"))?;
        // A field the look does not name keeps the engine's default for
        // the world's profile (a look naming only its palette leaves 3D
        // realistic).
        let profile = crate::engine::initial(eng.state.borrow().profile, &schema);
        let mut whole = Map::new();
        for f in layout.fields.iter() {
            if ANIMATED_FIELDS.contains(&(resource.as_str(), f.name.as_str())) {
                continue;
            }
            let v = fields
                .get(&f.name)
                .or_else(|| profile.as_ref()?.get(&f.name))
                .cloned()
                .unwrap_or_else(|| f.default.clone());
            whole.insert(f.name.clone(), v);
        }
        crate::engine::write_resource_value(eng.id, &schema, &Value::Object(whole))
            .map_err(|e| format!("{resource}: {e}"))?;
        // Under the project's art contract, the look's camera preset
        // reaches the main camera (crate::present::art::apply_camera).
        if resource == "ArtCamera" {
            crate::present::art::apply_camera(eng, fields)?;
        }
    }
    eng.render.borrow_mut().fx.look.applied = Some(index);
    if let Some(ctx) = active_color_context(eng) {
        apply_look_colors(eng, &ctx);
    }
    Ok(())
}

/// Canonical VFX colour context (`outline_color`, palette `accents`, `mood`
/// tint) derived from the currently applied look, if any.
pub(crate) fn active_color_context(eng: &Engine) -> Option<og_render::LookColorContext> {
    let file = {
        let rs = eng.render.borrow();
        let index = rs.fx.look.applied?;
        rs.fx.look.looks.get(index)?.file.clone()
    };
    let assets = eng.assets.borrow();
    Some(file.color_context_with(|path| {
        let id = og_bundle::runtime::asset_id(path);
        let (bytes, bundle) = assets.blob(id).ok()?;
        bundle.palette(id, bytes.bytes()).ok()
    }))
}

/// Re-resolves every loaded emitter, effect material, composed VFX, and hosted
/// particle definition that carries a semantic `color_source` against `ctx`.
fn apply_look_colors(eng: &Engine, ctx: &og_render::LookColorContext) {
    eng.render.borrow_mut().scene.reapply_look_colors(ctx);
    {
        let mut reg = crate::bind::vfx::lock(&eng.modules.vfx.0);
        for entry in reg.iter_mut() {
            if entry.vfx.elements.iter().any(|e| e.color_source.is_some()) {
                let mut vfx = entry.vfx.clone();
                vfx.resolve_colors(ctx);
                *entry = std::sync::Arc::new(crate::bind::vfx::Loaded {
                    id: entry.id.clone(),
                    bundle: entry.bundle,
                    vfx,
                    links: entry.links.clone(),
                    contacts: entry.contacts.clone(),
                    lives: entry.lives.clone(),
                    has_emitters: entry.has_emitters,
                    has_sim_elements: entry.has_sim_elements,
                });
            }
        }
    }
    {
        let host = crate::bind::particles::shared(eng);
        let mut hosted = crate::bind::particles::lock(&host);
        for def in hosted.emitters.values_mut() {
            let needs = def.emitter.color_source.is_some()
                || def
                    .subs
                    .iter()
                    .any(|s| s.as_ref().is_some_and(|e| e.color_source.is_some()));
            if needs {
                let mut emitter = def.emitter.clone();
                if let Some(src) = emitter.color_source {
                    emitter.color = src.resolve(ctx);
                }
                let subs = def
                    .subs
                    .iter()
                    .map(|s| {
                        s.as_ref().map(|e| {
                            let mut e = e.clone();
                            if let Some(src) = e.color_source {
                                e.color = src.resolve(ctx);
                            }
                            e
                        })
                    })
                    .collect();
                *def = std::sync::Arc::new(crate::bind::particles::Definition {
                    handle: def.handle,
                    emitter,
                    subs,
                    points: def.points.clone(),
                });
            }
        }
    }
}

/// `og.load.lookInfo`.
pub(crate) fn info(eng: &Engine, index: usize) -> Result<crate::host::wire::LookInfo, String> {
    let rs = eng.render.borrow();
    let look = rs
        .fx
        .look
        .looks
        .get(index)
        .ok_or("that look is not loaded in this world")?;
    let name = look
        .file
        .name
        .clone()
        .unwrap_or_else(|| look.id.rsplit('/').next().unwrap_or(&look.id).to_string());
    Ok(crate::host::wire::LookInfo {
        look: crate::world::assets::handle(index),
        path: look.id.clone(),
        name,
        extends: look.file.extends.clone(),
        mood: look.file.mood.clone(),
        resources: look
            .file
            .resources()
            .into_iter()
            .map(str::to_string)
            .collect(),
        antialias: look
            .file
            .antialias
            .as_deref()
            .map(crate::host::wire::Antialias::parse)
            .transpose()?,
    })
}

/// GameDesc.look's antialias as the renderer's, when GameDesc.render
/// leaves it out: read before the host attaches the renderer, from the
/// look's blob alone. Loading the look itself loads the textures and
/// environment map it names, which the web host can only decode once its
/// renderer is attached (they go to the renderer's encodings), so a boot
/// that loaded the look left the web's renderer on the default method:
/// Lantern Vale's TAA was 4x MSAA on the since retired WebGL2 tier, its
/// ink and outlines unblended (web findings #3). A look whose blob is missing is left to `apply`
/// before start, which reports it.
pub(crate) fn boot_antialias(eng: &Engine, path: &str) {
    if eng.render.borrow().options.get("antialias").is_some() {
        return;
    }
    let id = og_bundle::runtime::asset_id(path).to_string();
    let file = {
        let assets = eng.assets.borrow();
        let Ok((bytes, bundle)) = assets.blob(&id) else {
            return;
        };
        let Ok(file) = bundle.look(&id, bytes.bytes()) else {
            return;
        };
        file
    };
    let Some(aa) = file.antialias else {
        return;
    };
    let mut rs = eng.render.borrow_mut();
    if !rs.options.is_object() {
        rs.options = json!({});
    }
    rs.options["antialias"] = json!(aa);
}

/// The handle's load index, refused for a value that is not a handle.
pub(crate) fn index(look: f64) -> Result<usize, String> {
    crate::world::assets::index_of(look).ok_or_else(|| format!("{look} is not a look"))
}
