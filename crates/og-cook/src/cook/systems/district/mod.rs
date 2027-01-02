//! Districts (`file.district`): a whole area laid out from rules and a
//! seed, expanded by the scan into the sources the rest of the cook
//! already cooks, so levels of detail, colliders, instancing, streaming
//! cells and HLOD proxies are the existing ones.
//!
//! - og-shape's `layout` lays out the streets, blocks, lots and prop sites;
//!   og-shape's `building` builds each lot's building by the district's
//!   rules, as a `file.buildings` plot's ([`buildings`]), every part with
//!   its label.
//! - A material library (`file.materials`) gives each label its
//!   materials: each building draws one per label by weight from its own
//!   seed (labels covered by the same materials, a wall and its jambs,
//!   draw the same one), with its own brightness and warmth in its vertex colours and
//!   its own phase of the pattern, so neighbours differ and one building
//!   stays one brick.
//! - The district becomes a scene. Without a `cells` block it holds
//!   everything; with one, each cell of `size` metres that holds anything
//!   is an og.StreamCell whose sub-scene (`<district>#cell-<i>-<j>`)
//!   is its own cell group, with the district's `hlod` block. A cell's
//!   streets and pavements are one model per cell
//!   (`<district>#cell-<i>-<j>#model`, a primitive per material); each
//!   building is its own entity (`<district>/building-<k>`) with its
//!   storeys' models, a probe per storey, its trimesh collider and its
//!   doors' og.Door leaves, streamed with its cell; props and pieces are
//!   entities placing their own model, so copies draw instanced. What
//!   hangs outside the buildings ([`fittings`]) is a scene's instance set
//!   (`<scene>#instances`), an og.CoverModel for each unlike model. A prop
//!   collides as the shape its `collider` line states. Every entity is
//!   named under the district's id, as names are unique in the whole
//!   world, across cells and districts.
//!
//! The library is part of the district (consumed); the textures it names
//! are read by each model, as a glTF's are.

mod build;
pub(crate) mod buildings;
pub(crate) mod fittings;
pub(crate) mod glb;
pub(crate) mod parse;
mod place;
pub(crate) mod terrain;
#[cfg(test)]
mod tests;
mod texts;

use super::surface::Recipe;
use super::*;
use crate::cook::source_schemas::world::place::{PlaceInput, Use};

/// A district's kind: expanded by the scan into a scene, so it plans
/// nothing of its own (an expansion that failed carries its error).
pub(crate) static DISTRICT: KindDef = KindDef {
    name: "district",
    extensions: &[],
    by_content: false,
    streams: false,
    plan: plan_nothing,
};

/// A place's kind: expanded by the scan into a scene, as a district is.
pub(crate) static PLACE: KindDef = KindDef {
    name: "place",
    extensions: &[],
    by_content: false,
    streams: false,
    plan: plan_nothing,
};

/// A material library: part of the districts that name it.
pub(crate) static MATERIALS: KindDef = KindDef {
    name: "materials",
    extensions: &[],
    by_content: false,
    streams: false,
    plan: plan_check,
};

/// A district's streets, for what drives along them.
static STREETS: KindDef = KindDef {
    name: "streets",
    extensions: &[],
    by_content: false,
    streams: false,
    plan: plan_streets,
};

/// The kinds this module cooks.
pub(crate) static KINDS: &[&KindDef] = &[&DISTRICT, &PLACE, &MATERIALS, &STREETS];

fn plan_streets<'a>(
    _: &Cx<'a>,
    _: &mut PlanState,
    s: &'a Source,
    hash: [u8; 8],
    outs: &mut Vec<Out<'a>>,
) {
    outs.push((
        s.rel.clone(),
        format::WorldSemantics::NAME,
        stamp(&[Area::Terrain], &[b"streets", &hash]),
        Box::new(StreetsJob(s)),
    ));
}

/// A district's `#semantics`: its streets as a terrain's has its roads.
struct StreetsJob<'a>(&'a Source);

impl Job for StreetsJob<'_> {
    fn cook(&self, p: &Planned, _: &Exec) -> Result<(Vec<u8>, Vec<String>), CookError> {
        let streets: terrain::Lines =
            serde_json::from_slice(&self.0.bytes).map_err(|e| CookError(e.to_string()))?;
        Ok((terrain::semantics(&streets).to_blob(p.stamp), Vec::new()))
    }

    fn action(&self) -> crate::cook::ActionKey {
        crate::cook::ActionKey::source(self.0, false)
    }
}

fn plan_nothing<'a>(
    _: &Cx<'a>,
    _: &mut PlanState,
    _: &'a Source,
    _: [u8; 8],
    _: &mut Vec<Out<'a>>,
) {
}

/// A library no district names cooks nothing, but a mistake in it is still
/// reported.
fn plan_check<'a>(
    _: &Cx<'a>,
    state: &mut PlanState,
    s: &'a Source,
    _: [u8; 8],
    _: &mut Vec<Out<'a>>,
) {
    let checked = s
        .input()
        .and_then(|input| crate::cook::materials::declaration(input, og_core::form::Form::LIFE))
        .map(|_| ());
    if let Err(e) = checked {
        state.early_errors.push((s.rel.clone(), s.kind.name, e));
    }
}

/// Each material library by id (its materials and the assets root its
/// maps are under), and the images generated for them by path.
pub(crate) type Libraries = (
    BTreeMap<String, (Vec<parse::Material>, PathBuf)>,
    BTreeMap<PathBuf, Vec<u8>>,
);

/// Every material library among `sources` (its materials and the assets
/// root its maps are under), its own maps made in the look's `form`, and the
/// images generated for them by path.
pub(crate) fn libraries(
    sources: &[Source],
    form: og_core::form::Form,
) -> Result<Libraries, String> {
    let libraries: BTreeMap<_, _> = sources
        .iter()
        .filter(|s| s.kind == &MATERIALS)
        .map(|s| {
            Ok((
                s.rel.clone(),
                (
                    crate::cook::materials::declaration(s.input()?, form)?,
                    assets_root(s),
                ),
            ))
        })
        .collect::<Result<_, String>>()?;
    let generated = sources
        .iter()
        .filter(|s| {
            s.kind == &super::super::texture::TEXTURE
                && s.rel
                    .split_once('#')
                    .is_some_and(|(id, _)| libraries.contains_key(id))
        })
        .map(|s| (s.path.clone(), s.bytes.clone()))
        .collect();
    Ok((libraries, generated))
}

/// The maps of `materials` (a library under `module`) as a model at `rel`
/// names them: by the path its glTF gives (`../` up to the assets root,
/// then the map's asset path), with their bytes.
pub(crate) fn library_images(
    rel: &str,
    materials: &[parse::Material],
    module: &Path,
    generated: &BTreeMap<PathBuf, Vec<u8>>,
) -> Result<BTreeMap<String, Vec<u8>>, String> {
    let mut images = BTreeMap::new();
    for m in materials {
        for path in [
            &m.fields.map,
            &m.fields.normal_map,
            &m.fields.metalness_map,
            &m.fields.ao_map,
        ]
        .into_iter()
        .flatten()
        {
            let asset = format!("assets/{path}");
            use crate::cook::materials::{pattern, plaster};
            let made = pattern::image(path, m).or_else(|| plaster::image(path, m.tile, m.form));
            let bytes = if let Some(bytes) = made {
                bytes
            } else if let Some(bytes) = generated.get(&module.join(&asset)) {
                bytes.clone()
            } else {
                let checked = crate::cook::source_path::checked(module, &asset)
                    .map_err(|e| format!("{asset}: {e}"))?;
                std::fs::read(checked).map_err(|e| format!("{asset}: {e}"))?
            };
            images.insert(
                format!("{}{path}", "../".repeat(rel.matches('/').count())),
                bytes,
            );
        }
    }
    Ok(images)
}

/// The sources of models made as `Raiser` makes them, their materials' maps
/// `images`.
fn models(
    root: &Path,
    made: Vec<(String, Vec<u8>)>,
    images: BTreeMap<String, Vec<u8>>,
) -> Vec<Source> {
    let images: BTreeMap<String, std::sync::Arc<[u8]>> =
        images.into_iter().map(|(k, v)| (k, v.into())).collect();
    (made.into_iter())
        .map(|(rel, glb)| {
            let collision = rel.ends_with("#collision");
            let mut source = Source::made(root, rel, &crate::cook::model::MODEL, glb);
            if !collision {
                source.settings.files = images.clone();
            }
            source.settings.role = crate::cook::conform::ModelRole::Architecture;
            source
        })
        .collect()
}

/// The sources of a district's or place's sub-scenes, `content`'s own, each
/// with its instance set of `sets`.
fn scenes(
    root: &Path,
    content: &crate::cook::source_content::Content,
    records: &std::sync::Arc<BTreeMap<String, crate::cook::source_records::PackedRecord>>,
    made: Vec<(
        String,
        crate::cook::source_schemas::world::scene::SceneInput,
    )>,
    sets: &mut BTreeMap<String, Vec<u8>>,
) -> Result<Vec<Source>, String> {
    (made.into_iter())
        .map(|(rel, input)| {
            let mut doc = scene::Document::scene(input);
            doc.locate(content);
            doc.records = records.clone();
            doc.instances = sets.remove(&rel).map(std::sync::Arc::new);
            let bytes = serde_json::to_vec(&doc).map_err(|e| e.to_string())?;
            let mut source = Source::made(root, rel, &scene::SCENE, bytes);
            source.scene = Some(std::sync::Arc::new(doc));
            Ok(source)
        })
        .collect()
}

/// The source of `rel`'s `#semantics`; none without a street.
fn streets(root: &Path, rel: &str, lines: &terrain::Lines) -> Result<Option<Source>, String> {
    if lines.is_empty() {
        return Ok(None);
    }
    let bytes = serde_json::to_vec(lines).map_err(|e| e.to_string())?;
    let rel = format::world_semantics_id(rel);
    Ok(Some(Source::made(root, rel, &STREETS, bytes)))
}

/// The source of a model of props, from its `file.model` input, in the style's
/// `form`. `own`: the surfaces its place brings, by id.
fn prop(
    root: &Path,
    rel: String,
    input: serde_json::Value,
    form: og_core::form::Form,
    own: &BTreeMap<String, Recipe>,
) -> Result<Source, String> {
    use crate::cook::source_schemas::world::model::ModelInput;
    let bytes = serde_json::to_vec(&input).map_err(|e| e.to_string())?;
    let ModelInput::Geometry(model) =
        serde_json::from_value(input).map_err(|e| format!("{rel}: {e}"))?;
    let none = |path: &str| Err(format!("{path}: a prop reads no file"));
    let mut surfaces = model_text::Surfaces::default();
    for id in model_text::Surfaces::named(&model) {
        if let Some(recipe) = own.get(id) {
            surfaces.insert(id, recipe.clone());
        }
    }
    let prepared = model_text::Prepared::new(model, bytes.clone(), surfaces, form, &none)?;
    let mut source = Source::made(root, rel, &crate::cook::model::MODEL, bytes);
    source.authored_model = Some(std::sync::Arc::new(prepared));
    Ok(source)
}

/// The source `rel` of `kind` from its input `value`, as content declares one.
fn declared(
    root: &Path,
    rel: String,
    kind: Kind,
    value: &serde_json::Value,
) -> Result<Source, String> {
    let file = serde_json::json!({"$ogFile": kind.name, "value": value});
    let data = crate::cook::generator::value::Data::from_json(&file)?;
    Ok(Source::made(root, rel, kind, data.as_bytes().to_vec()))
}

/// The terrain `<place>#terrain` a place brings with it, from its `file.terrain`
/// input `land`.
fn own_land(
    root: &Path,
    place: &Source,
    land: &serde_json::Value,
    form: &og_core::form::Form,
    declarations: &BTreeMap<String, crate::cook::source_content::Content>,
) -> Result<(Source, super::terrain::Prepared), String> {
    use super::terrain::{TERRAIN, declaration, prepare};
    let content = &declarations[&place.rel];
    let at =
        crate::cook::source_content::diagnostic(content.source(), &content.entry().file, "", "");
    let rel = format!("{}#terrain", place.rel);
    let mut source = declared(root, rel, &TERRAIN, land)?;
    source.hash = crate::cook::pipeline::stage::source_hash(&source);
    let doc = declaration(source.input()?, form, &|_| None)?;
    let prepared = prepare(root, &source, doc, at)?;
    Ok((source, prepared))
}

/// Every district and place becomes a scene and the sources it places; the
/// libraries they name are consumed.
pub(crate) fn expand(
    root: &Path,
    sources: &mut Vec<Source>,
    consumed: &mut BTreeSet<String>,
    records: &crate::cook::source_records::Records,
    declarations: &BTreeMap<String, crate::cook::source_content::Content>,
    terrains: &mut super::terrain::Terrains,
    form: og_core::form::Form,
) -> Result<(), String> {
    let packed = std::sync::Arc::new(records.packed()?);
    let (libraries, generated) = libraries(sources, form)?;
    let located = |rel: &str, e: String| {
        let content = &declarations[rel];
        crate::cook::source_content::diagnostic(content.source(), &content.entry().file, "", e)
            .to_string()
    };
    // Each district's plan, and the streets it lays into its terrain.
    let mut planned = Vec::new();
    let mut laid: BTreeMap<String, Vec<terrain::DistrictStreets>> = BTreeMap::new();
    // What is built on each terrain, which its own wild land keeps off.
    let mut built: BTreeMap<String, Vec<Vec<glam::DVec2>>> = BTreeMap::new();
    for (at, s) in sources.iter().enumerate() {
        if s.kind != &DISTRICT || s.error.is_some() {
            continue;
        }
        let mut d = parse::district(s.input()?).map_err(|e| located(&s.rel, e))?;
        for r in &mut d.buildings.rules {
            r.rule.building.form = form;
        }
        let plan = build::plan(&d).map_err(|e| located(&s.rel, e))?;
        if let Some(on) = &d.terrain {
            if !terrains.contains_key(&on.id) {
                let e = format!("terrain `{}` is not a terrain content ID", on.id);
                return Err(located(&s.rel, e));
            }
            laid.entry(on.id.clone())
                .or_default()
                .push(terrain::streets(&plan, on));
            (built.entry(on.id.clone()).or_default()).extend(terrain::built(&plan));
        }
        planned.push((at, d, plan));
    }
    // Wild land first: a village or a castle may lie on it.
    let mut lands = Vec::new();
    let mut wilds = BTreeMap::new();
    let mut own = BTreeMap::new();
    for s in sources.iter() {
        if s.kind != &PLACE || s.error.is_some() {
            continue;
        }
        let d: PlaceInput = s.input()?;
        if d.r#use != Use::Desert {
            continue;
        }
        (|| {
            let w = place::wild::plan(&s.rel, &d)?;
            let seed = d.seed.unwrap_or(0);
            let (land, prepared) = own_land(root, s, &w.land(&s.rel, seed), &form, declarations)?;
            terrains.insert(land.rel.clone(), prepared);
            lands.push(land);
            for (name, input) in w.surfaces(seed) {
                let rel = format!("{}#{name}", s.rel);
                lands.push(declared(
                    root,
                    rel.clone(),
                    &super::surface::SURFACE,
                    &input,
                )?);
                let input = serde_json::from_value(input).map_err(|e| format!("{rel}: {e}"))?;
                own.insert(rel, Recipe::read(input, root)?);
            }
            laid.entry(w.terrain.clone()).or_default();
            wilds.insert(s.rel.clone(), w);
            Ok(())
        })()
        .map_err(|e| located(&s.rel, e))?;
    }
    // A village's lanes and yards are its terrain's as a district's are.
    let mut villages = BTreeMap::new();
    for s in sources.iter() {
        if s.kind != &PLACE || s.error.is_some() {
            continue;
        }
        let mut d: PlaceInput = s.input()?;
        if d.r#use != Use::Village {
            continue;
        }
        (|| {
            let v = place::village::plan(&s.rel, &mut d)?;
            if v.own() {
                let land = v.land(d.seed.unwrap_or(0));
                let (land, prepared) = own_land(root, s, &land, &form, declarations)?;
                terrains.insert(land.rel.clone(), prepared);
                lands.push(land);
            } else if !terrains.contains_key(&v.on.id) {
                return Err(format!("terrain `{}` is not a terrain content ID", v.on.id));
            }
            laid.entry(v.on.id.clone())
                .or_default()
                .push(terrain::streets(&v.layout(), &v.on));
            (built.entry(v.on.id.clone()).or_default())
                .extend(terrain::built(&v.layout()).chain(v.grounds()));
            villages.insert(s.rel.clone(), v);
            Ok(())
        })()
        .map_err(|e| located(&s.rel, e))?;
    }
    // A castle levels the ground it stands on.
    let mut castles = BTreeMap::new();
    for s in sources.iter() {
        if s.kind != &PLACE || s.error.is_some() {
            continue;
        }
        let mut d: PlaceInput = s.input()?;
        if d.r#use != Use::Castle {
            continue;
        }
        let levels = place::rampart::levels(&mut d).map_err(|e| located(&s.rel, e))?;
        let Some((on, layout)) = levels else { continue };
        if !terrains.contains_key(&on.id) {
            let e = format!("terrain `{}` is not a terrain content ID", on.id);
            return Err(located(&s.rel, e));
        }
        (laid.entry(on.id.clone()).or_default()).push(terrain::streets(&layout, &on));
        (built.entry(on.id.clone()).or_default()).extend(terrain::built(&layout));
        castles.insert(s.rel.clone(), on.id);
    }
    sources.extend(lands);
    // The ground each terrain's districts lie on: its surface with every
    // district's streets laid.
    let mut reliefs = BTreeMap::new();
    for (id, streets) in &laid {
        let field = terrains[id].with_streets(streets)?;
        reliefs.insert(id.clone(), terrain::Relief::of(&field));
    }
    let mut extra = Vec::new();
    for (at, d, plan) in planned {
        let s = &mut sources[at];
        let content = &declarations[&s.rel];
        let content_rel = s.rel.clone();
        let mut images = BTreeMap::new();
        let mut out = (|| {
            let (materials, module) = libraries
                .get(&d.materials)
                .ok_or_else(|| format!("`{}` is not a material library content ID", d.materials))?;
            images = library_images(&s.rel, materials, module, &generated)?;
            // What it names is part of it, built or not.
            consumed.insert(d.materials.clone());
            let relief = d.terrain.as_ref().map(|on| &reliefs[&on.id]);
            build::build(&s.rel, &d, &plan, materials, relief)
        })()
        .map_err(|e| located(&s.rel, e))?;
        let mut doc = scene::Document::scene(out.scene);
        doc.locate(content);
        doc.records = packed.clone();
        doc.warnings = out.warnings;
        doc.instances = out.sets.remove(&s.rel).map(std::sync::Arc::new);
        s.bytes = serde_json::to_vec(&doc).map_err(|e| e.to_string())?;
        s.scene = Some(std::sync::Arc::new(doc));
        s.kind = &scene::SCENE;
        // Generated glTF URIs are rooted at the captured material
        // library's assets/. There is no authored model file to re-read.
        extra.extend(scenes(root, content, &packed, out.scenes, &mut out.sets)?);
        let relief = d.terrain.as_ref().map(|on| &reliefs[&on.id]);
        let lines = terrain::lines(&plan, relief);
        extra.extend(streets(root, &s.rel, &lines)?);
        extra.extend(models(root, out.models, images));
        for (rel, input) in out.props {
            extra.push(prop(root, rel, input, form, &own).map_err(|e| located(&content_rel, e))?);
        }
    }
    for s in sources.iter_mut() {
        if s.kind != &PLACE || s.error.is_some() {
            continue;
        }
        let content = &declarations[&s.rel];
        let d: PlaceInput = s.input()?;
        let (out, images) = (|| {
            let own;
            let (materials, module) = match &d.materials {
                Some(m) => {
                    consumed.insert(m.id.clone());
                    let (materials, module) = (libraries.get(&m.id)).ok_or_else(|| {
                        format!("`{}` is not a material library content ID", m.id)
                    })?;
                    (materials, module.as_path())
                }
                None => {
                    own = place::materials(form)?;
                    (&own, root)
                }
            };
            let images = library_images(&s.rel, materials, module, &generated)?;
            if let Some(w) = wilds.get(&s.rel) {
                let on = built.get(&w.terrain).map_or(&[][..], |b| b);
                let out = place::wild::build(&s.rel, &d, w, &reliefs[&w.terrain], on)?;
                return Ok((out, BTreeMap::new()));
            }
            let out = match villages.get(&s.rel) {
                Some(v) => {
                    let relief = &reliefs[&v.on.id];
                    place::village::build(&s.rel, &d, v, materials, relief, form)?
                }
                None => {
                    let relief = castles.get(&s.rel).map(|on| &reliefs[on]);
                    place::build(&s.rel, &d, materials, relief, form)?
                }
            };
            Ok((out, images))
        })()
        .map_err(|e: String| located(&s.rel, e))?;
        let mut doc = scene::Document::scene(out.scene);
        doc.locate(content);
        doc.warnings = out.warnings;
        doc.records = packed.clone();
        doc.instances = (out.instances).map(|set| std::sync::Arc::new(set.encode()));
        s.bytes = serde_json::to_vec(&doc).map_err(|e| e.to_string())?;
        s.scene = Some(std::sync::Arc::new(doc));
        s.kind = &scene::SCENE;
        let declared = |suffix: &str, kind: Kind, value: &serde_json::Value| {
            declared(root, format!("{}#{suffix}", s.rel), kind, value)
        };
        let mut nav = declared("nav", &navmesh::NAVMESH, &out.nav)?;
        let at = crate::cook::source_content::diagnostic(
            content.source(),
            &content.entry().file,
            "",
            "",
        );
        nav.navmesh = Some(navmesh::Prepared::new(nav.input()?, at).reaching(out.reach));
        extra.push(nav);
        extra.push(declared("spots", &super::table::TABLE, &out.spots)?);
        if out.fires {
            let [fire, flames] = place::fire(&s.rel)?;
            extra.push(declared("fire", &super::vfx::VFX, &fire)?);
            extra.push(declared(
                "flames",
                &super::effect_texture::TEXTURE,
                &flames,
            )?);
        }
        extra.extend(scenes(
            root,
            content,
            &packed,
            out.scenes,
            &mut BTreeMap::new(),
        )?);
        extra.extend(streets(root, &s.rel, &out.streets)?);
        extra.extend(models(root, out.models, images));
        for (rel, input) in out.props {
            extra.push(prop(root, rel, input, form, &own).map_err(|e| located(&s.rel, e))?);
        }
    }
    // Settings enter the cook stamp. A nav bake reading this terrain
    // needs the same streets and must invalidate when they move.
    // Navigation consumes the terrain's shared checked surface, so only
    // the owning terrain receives these native district steps.
    for s in sources.iter_mut() {
        if let Some(streets) = laid.remove(&s.rel) {
            s.settings.streets.extend(streets);
        }
    }
    sources.extend(extra);
    Ok(())
}
