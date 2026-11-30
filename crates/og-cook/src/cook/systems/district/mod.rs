//! Districts (`file.district`): a whole area laid out from rules and a
//! seed, expanded by the scan into the sources the rest of the cook
//! already cooks, so levels of detail, colliders, instancing, streaming
//! cells and HLOD proxies are the existing ones.
//!
//! - og-shape's `layout` lays out the streets, blocks, lots and prop sites;
//!   og-shape's `grammar` builds each lot's building from the rules the
//!   district names (checked `file.grammar`), every part with its label.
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
//!   buildings, streets and pavements are one model per cell
//!   (`<district>#cell-<i>-<j>#model`, a primitive per material), or one per
//!   building with `merge false`; props and the models a grammar inserts
//!   are entities placing their own model, so copies draw instanced.
//!   Every building collides as the box round its lot and its height, a
//!   prop as the shape its `collider` line states. Every entity is named
//!   under the district's id (`<district>/building-<k>`), as names are
//!   unique in the whole world, across cells and districts.
//!
//! The grammars and the library are part of the district (consumed); the
//! textures the library names are read by each model, as a glTF's are.

mod build;
pub(crate) mod buildings;
pub(crate) mod glb;
pub(crate) mod grammar;
pub(crate) mod parse;
pub(crate) mod terrain;
mod texts;

use super::*;

/// A district's kind: expanded by the scan into a scene, so it plans
/// nothing of its own (an expansion that failed carries its error).
pub(crate) static DISTRICT: KindDef = KindDef {
    name: "district",
    extensions: &[],
    by_content: false,
    streams: false,
    plan: plan_nothing,
};

/// A grammar: part of the districts that name it.
pub(crate) static GRAMMAR: KindDef = KindDef {
    name: "grammar",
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

/// The kinds this module cooks.
pub(crate) static KINDS: &[&KindDef] = &[&DISTRICT, &GRAMMAR, &MATERIALS];

fn plan_nothing<'a>(
    _: &Cx<'a>,
    _: &mut PlanState,
    _: &'a Source,
    _: [u8; 8],
    _: &mut Vec<Out<'a>>,
) {
}

/// A library no district names cooks nothing, but a mistake in it is still
/// reported. Grammars are checked when their TS declarations enter the cook.
fn plan_check<'a>(
    _: &Cx<'a>,
    state: &mut PlanState,
    s: &'a Source,
    _: [u8; 8],
    _: &mut Vec<Out<'a>>,
) {
    let checked = s
        .input()
        .and_then(crate::cook::materials::declaration)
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
/// root its maps are under), and the images generated for them by path.
pub(crate) fn libraries(sources: &[Source]) -> Result<Libraries, String> {
    let libraries: BTreeMap<_, _> = sources
        .iter()
        .filter(|s| s.kind == &MATERIALS)
        .map(|s| {
            Ok((
                s.rel.clone(),
                (
                    crate::cook::materials::declaration(s.input()?)?,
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
            let bytes = if let Some(bytes) = generated.get(&module.join(&asset)) {
                bytes.clone()
            } else {
                let checked = crate::cook::source_path::checked(module, &asset)
                    .map_err(|e| format!("{path}: {e}"))?;
                std::fs::read(checked).map_err(|e| format!("{path}: {e}"))?
            };
            images.insert(
                format!("{}{path}", "../".repeat(rel.matches('/').count())),
                bytes,
            );
        }
    }
    Ok(images)
}

/// Every district becomes a scene and the sources it places; the grammars
/// and libraries they name are consumed.
pub(crate) fn expand(
    root: &Path,
    sources: &mut Vec<Source>,
    consumed: &mut BTreeSet<String>,
    grammars: &BTreeMap<String, og_shape::generators::grammar::Grammar>,
    records: &crate::cook::source_records::Records,
    declarations: &BTreeMap<String, crate::cook::source_content::Content>,
    terrains: &super::terrain::Terrains,
) -> Result<(), String> {
    let packed = std::sync::Arc::new(records.packed()?);
    let (libraries, generated) = libraries(sources)?;
    let located = |rel: &str, e: String| {
        let content = &declarations[rel];
        crate::cook::source_content::diagnostic(content.source(), &content.entry().file, "", e)
            .to_string()
    };
    // Each district's plan, and the streets it lays into its terrain.
    let mut planned = Vec::new();
    let mut laid: BTreeMap<String, Vec<terrain::DistrictStreets>> = BTreeMap::new();
    for (at, s) in sources.iter().enumerate() {
        if s.kind != &DISTRICT || s.error.is_some() {
            continue;
        }
        let d = parse::district(s.input()?).map_err(|e| located(&s.rel, e))?;
        let plan = build::plan(&d).map_err(|e| located(&s.rel, e))?;
        if let Some(on) = &d.terrain {
            if !terrains.contains_key(&on.id) {
                let e = format!("terrain `{}` is not a terrain content ID", on.id);
                return Err(located(&s.rel, e));
            }
            laid.entry(on.id.clone())
                .or_default()
                .push(terrain::streets(&plan, on));
        }
        planned.push((at, d, plan));
    }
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
        let mut images = BTreeMap::new();
        let out = (|| {
            let (materials, module) = libraries
                .get(&d.materials)
                .ok_or_else(|| format!("`{}` is not a material library content ID", d.materials))?;
            images = library_images(&s.rel, materials, module, &generated)?;
            // What it names is part of it, built or not.
            consumed.insert(d.materials.clone());
            consumed.extend(d.buildings.rules.iter().map(|r| r.grammar.clone()));
            let relief = d.terrain.as_ref().map(|on| &reliefs[&on.id]);
            build::build(&s.rel, &d, &plan, materials, grammars, relief)
        })()
        .map_err(|e| located(&s.rel, e))?;
        let mut doc = scene::Document::scene(out.scene);
        doc.locate(content);
        doc.records = packed.clone();
        s.bytes = serde_json::to_vec(&doc).map_err(|e| e.to_string())?;
        s.scene = Some(std::sync::Arc::new(doc));
        s.kind = &scene::SCENE;
        // Generated glTF URIs are rooted at the captured material
        // library's assets/. There is no authored model file to re-read.
        let made = |rel: String, kind: Kind, bytes: Vec<u8>| Source::made(root, rel, kind, bytes);
        for (rel, input) in out.scenes {
            let mut doc = scene::Document::scene(input);
            doc.locate(content);
            doc.records = packed.clone();
            let mut source = made(
                rel,
                &scene::SCENE,
                serde_json::to_vec(&doc).map_err(|e| e.to_string())?,
            );
            source.scene = Some(std::sync::Arc::new(doc));
            extra.push(source);
        }
        let images: std::collections::BTreeMap<String, std::sync::Arc<[u8]>> =
            images.into_iter().map(|(k, v)| (k, v.into())).collect();
        for (rel, glb) in out.models {
            let mut source = made(rel, &crate::cook::model::MODEL, glb);
            source.settings.files = images.clone();
            source.settings.role = crate::cook::conform::ModelRole::Architecture;
            extra.push(source);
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
