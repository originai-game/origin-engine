//! A `file.model` plant as glTF: og-shape grows it, and this writes its
//! levels (`MSFT_lod`), its materials and the textures it paints: the
//! bark's colour and normal maps, the leaves' outlines, the leaf-cluster
//! cards' atlas. The crown is drawn as leaves (and cards farther), or as
//! solid masses when the project's look is faceted ([`Canopy`]).
use super::*;
use crate::cook::formats::geometry;
use crate::cook::source_schemas::world::model::plant as input;
use og_shape::generators::{Canopy, LeafKind, LeafShape, PlantMesh, plant};

/// How much light a style's round mass of leaves lets through.
pub(super) const MASS_PASSES: f64 = 0.12;

/// Where a texture the cook painted goes: its PNG's buffer view, the
/// material it is set on and in which slot.
pub(super) struct Embedded {
    pub view: usize,
    pub material: usize,
    pub slot: Slot,
}

/// What a painted texture tells the material.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Slot {
    Colour,
    Normal,
    /// Occlusion, roughness and metalness.
    Finish,
    /// A leaf's optical thickness and roughness.
    Leaf,
}

/// What the plant writes into the model being built.
pub(super) struct Out<'a> {
    pub bin: &'a mut Bin,
    pub materials: &'a mut Vec<serde_json::Value>,
    pub meshes: &'a mut Vec<serde_json::Value>,
    pub nodes: &'a mut Vec<serde_json::Value>,
    pub children: &'a mut Vec<Vec<usize>>,
    pub embedded: &'a mut Vec<Embedded>,
}

pub(super) fn png(
    bin: &mut Bin,
    rgba: &[u8],
    [width, height]: [u32; 2],
    what: &str,
) -> Result<usize, String> {
    use image::ImageEncoder;
    let mut png = Vec::new();
    image::codecs::png::PngEncoder::new(&mut png)
        .write_image(rgba, width, height, image::ExtendedColorType::Rgba8)
        .map_err(|e| format!("the {what} texture: {e}"))?;
    Ok(bin.view(&png))
}

/// Cooks plant `name` (described by `p`, materials by name in
/// `material_index`), the `individual`th of its set, at `detail`, its
/// crown as `canopy`, in its look's `form`: answers its root node (its levels its `MSFT_lod`)
/// and the triangles it draws.
pub(super) fn cook(
    name: &str,
    (p, individual): (&input::Plant, u32),
    models: &geometry::Models<'_>,
    material_index: &BTreeMap<String, usize>,
    detail: f64,
    (canopy, form): (Canopy, og_core::form::Form),
    mut out: Out<'_>,
) -> Result<(serde_json::Value, usize), String> {
    let (desc, look) = super::plant_input::plant(p, models, form)?;
    let mut desc = plant::individual(&desc, individual).plant;
    desc.canopy = canopy;
    desc.form = form;
    let grown = plant(&desc, detail).map_err(|e| format!("plant '{name}': {e}"))?;
    let named = |m: &Option<String>| -> Result<Option<usize>, String> {
        m.as_ref()
            .map(|m| {
                material_index
                    .get(m)
                    .copied()
                    .ok_or_else(|| format!("'{m}' is not a material defined above plant '{name}'"))
            })
            .transpose()
    };
    // The bark: its painted colour and normal maps, the wood's vertex
    // colours (the crown's shade) over them.
    let wood = match named(&look.wood)? {
        Some(m) => m,
        None => {
            out.materials.push(serde_json::json!({
                "name": format!("{name} bark"),
                "pbrMetallicRoughness": {"baseColorFactor": [1.0, 1.0, 1.0, 1.0], "metallicFactor": 0.0, "roughnessFactor": desc.bark.roughness}
            }));
            let m = out.materials.len() - 1;
            let (colour, normal, size) = og_shape::generators::plant::bark_texture(&desc);
            out.embedded.push(Embedded {
                view: png(out.bin, &colour, size, "bark")?,
                material: m,
                slot: Slot::Colour,
            });
            out.embedded.push(Embedded {
                view: png(out.bin, &normal, size, "bark normal")?,
                material: m,
                slot: Slot::Normal,
            });
            m
        }
    };
    // The leaves: vertex colours on white, lit through from behind,
    // following the year; broad leaves and tufts cut by their texture.
    let leafy = |kind: LeafKind| {
        std::iter::once(&grown.full)
            .chain(&grown.levels)
            .any(|l| l.leaf_kind == kind && !l.leaves.indices.is_empty())
    };
    let leaf = if leafy(LeafKind::Leaves) || leafy(LeafKind::Cards) {
        Some(match named(&look.leaf)? {
            Some(m) => m,
            None => {
                let mut own = serde_json::json!({"name":format!("{name} leaves"), "pbrMetallicRoughness":{"baseColorFactor":[1.0,1.0,1.0,1.0],"metallicFactor":0.0,"roughnessFactor":0.82},"doubleSided":true});
                if look.translucency > 0.0 {
                    own["extensions"] = serde_json::json!({ DIFFUSE_TRANSMISSION: {"diffuseTransmissionFactor":look.translucency} });
                }
                // Its normals are bent to the crown's dome as grown.
                if let Some(extras) = foliage_extras(&look.season) {
                    own["extras"] = extras;
                }
                out.materials.push(own);
                out.materials.len() - 1
            }
        })
    } else {
        None
    };
    // With cards the plant's own leaf material reads their atlas and draws
    // every level, cut at half coverage, where a texture cuts its leaves
    // too (they read the atlas's tile of them). Needles are solid: they keep
    // the material without it, which needs no fragment to draw their depth,
    // and a copy reads the atlas, as of a named leaf material unless broad.
    // Material `m` reading the atlas, as `at` (`m` itself, or a new one).
    let atlas_material = |m: usize,
                          atlas: &[u8],
                          out: &mut Out<'_>,
                          copy: Option<String>|
     -> Result<usize, String> {
        let mut c = out.materials[m].clone();
        if let Some(label) = &copy {
            c["name"] = label.as_str().into();
        }
        c["alphaMode"] = "MASK".into();
        c["alphaCutoff"] = 0.5.into();
        c["doubleSided"] = true.into();
        c["extras"]["ogLeafAtlas"] = plant::ATLAS_TILES.into();
        let at = if copy.is_some() {
            out.materials.push(c);
            out.materials.len() - 1
        } else {
            out.materials[m] = c;
            m
        };
        out.embedded.push(Embedded {
            view: png(
                out.bin,
                atlas,
                [og_shape::generators::plant::ATLAS_TEXELS; 2],
                "leaf card",
            )?,
            material: at,
            slot: Slot::Colour,
        });
        Ok(at)
    };
    // Broad leaves are cut by the texture the plant paints, so a named
    // material draws them as a copy that reads it.
    let broad =
        desc.leaf_mesh.is_none() && desc.leaves.is_some_and(|l| l.shape == LeafShape::Blade);
    if let (true, Some(m), Some(label)) = (broad, leaf, &look.leaf)
        && !out.materials[m]["pbrMetallicRoughness"]["baseColorTexture"].is_null()
    {
        return Err(format!(
            "plant '{name}': its leaves are cut by the texture it paints from leaves.outline, so '{label}' cannot bring a map: leave the map out, or give leafGeometry the leaf it fits"
        ));
    }
    let (full_leaf, cards) = match (leaf, &grown.atlas) {
        (Some(m), Some(atlas)) if look.leaf.is_none() && plant::leaf_texture(&desc).is_some() => {
            let own = atlas_material(m, atlas, &mut out, None)?;
            (Some(own), Some(own))
        }
        (Some(m), Some(atlas)) => {
            let copy = atlas_material(m, atlas, &mut out, Some(format!("{name} leaf cards")))?;
            (Some(if broad { copy } else { m }), Some(copy))
        }
        (Some(m), None) if (broad || look.leaf.is_none()) && leafy(LeafKind::Leaves) => {
            match plant::leaf_texture(&desc) {
                None => (Some(m), None),
                Some((side, texels)) => {
                    let mut c = out.materials[m].clone();
                    c["alphaMode"] = "MASK".into();
                    c["alphaCutoff"] = 0.5.into();
                    let at = if look.leaf.is_some() {
                        c["name"] = format!("{name} leaves").into();
                        c["doubleSided"] = true.into();
                        out.materials.push(c);
                        out.materials.len() - 1
                    } else {
                        out.materials[m] = c;
                        m
                    };
                    out.embedded.push(Embedded {
                        view: png(out.bin, &texels, [side; 2], "leaf")?,
                        material: at,
                        slot: Slot::Colour,
                    });
                    (Some(at), None)
                }
            }
        }
        (m, _) => (m, None),
    };
    // How thick they are, vein by vein, on the material the plant makes.
    if let (None, Some(m)) = (&look.leaf, full_leaf)
        && let Some((side, texels)) = plant::leaf_finish(&desc, grown.atlas.is_some())
    {
        out.materials[m]["pbrMetallicRoughness"]["roughnessFactor"] = 1.0.into();
        out.materials[m]["extras"]["ogMaterial"] = serde_json::json!({ "leafDepth": true });
        out.embedded.push(Embedded {
            view: png(out.bin, &texels, [side; 2], "leaf finish")?,
            material: m,
            slot: Slot::Leaf,
        });
    }
    // A named material's copies come after the flowers too.
    if look.blossom.is_some() && look.leaf.is_some() {
        for m in [full_leaf, cards]
            .into_iter()
            .flatten()
            .filter(|m| Some(*m) != leaf)
        {
            out.materials[m]["extras"]["ogFoliage"]["afterFlowers"] = true.into();
        }
    }
    // Its flowers, as leaves of their own colour and days: thin, so the light
    // behind them comes through.
    let blossom = match (&look.blossom, &grown.blossom) {
        (Some(season), Some(crown)) if crown.full.leaf_kind != LeafKind::Masses => {
            let mut own = serde_json::json!({"name":format!("{name} blossom"), "pbrMetallicRoughness":{"baseColorFactor":[1.0,1.0,1.0,1.0],"metallicFactor":0.0,"roughnessFactor":0.75},"doubleSided":true,"alphaMode":"MASK","alphaCutoff":0.5,
                "extensions":{ DIFFUSE_TRANSMISSION: {"diffuseTransmissionFactor":plant::PETALS_PASS} }});
            own["extras"] = foliage_extras(season).expect("a flower's days");
            out.materials.push(own);
            let m = out.materials.len() - 1;
            match &crown.atlas {
                Some(atlas) => atlas_material(m, atlas, &mut out, None)?,
                None => {
                    let flowers = desc.blossom().expect("a plant in flower");
                    let (side, texels) = plant::leaf_texture(&flowers).expect("its flowers");
                    out.embedded.push(Embedded {
                        view: png(out.bin, &texels, [side; 2], "flower")?,
                        material: m,
                        slot: Slot::Colour,
                    });
                    m
                }
            };
            Some((m, crown))
        }
        _ => None,
    };
    // The masses: faceted ones solid, one side, no light through them; a
    // style's round ones foliage, which sways, turns with the year and is
    // lined as one clump, with little light through so much of it.
    let faceted = form.roundness == 0.0;
    let masses = leafy(LeafKind::Masses).then(|| {
        let mut own = serde_json::json!({"name":format!("{name} canopy"), "pbrMetallicRoughness":{"baseColorFactor":[1.0,1.0,1.0,1.0],"metallicFactor":0.0,"roughnessFactor":0.85}});
        if !faceted {
            own["doubleSided"] = true.into();
            own["extensions"] = serde_json::json!({ DIFFUSE_TRANSMISSION: {"diffuseTransmissionFactor":MASS_PASSES} });
            // A crown in flower keeps its flowers all year.
            if let (None, Some(extras)) = (&grown.blossom, foliage_extras(&look.season)) {
                own["extras"] = extras;
            }
        }
        out.materials.push(own);
        out.materials.len() - 1
    });
    let level = |label: &str, k: usize, l: &PlantMesh, out: &mut Out<'_>| -> usize {
        let mut prims = vec![write_primitive(
            out.bin,
            &l.wood,
            wood,
            Some((&l.wood_wind, false)),
        )];
        if let Some(moss) = og_shape::generators::plant::moss_tint(&desc) {
            prims[0]["extras"]["ogFoliage"]["moss"] = moss.to_vec().into();
        }
        let material = match l.leaf_kind {
            LeafKind::Leaves => full_leaf,
            LeafKind::Cards => cards,
            LeafKind::Masses => masses,
        };
        // Level `k` of its flowers, or their last.
        let flowers = |b: &'_ plant::PlantModel| -> PlantMesh {
            let all = std::iter::once(&b.full).chain(&b.levels);
            all.take(k + 1).last().expect("a level").clone()
        };
        // Masses follow no year: they stand in flower.
        let in_flower = (l.leaf_kind == LeafKind::Masses)
            .then(|| grown.blossom.as_deref().map(flowers))
            .flatten();
        let crown = in_flower.as_ref().unwrap_or(l);
        if let Some(material) = material.filter(|_| !crown.leaves.indices.is_empty()) {
            let leaves = l.leaf_kind != LeafKind::Masses || !faceted;
            prims.push(write_primitive(
                out.bin,
                &crown.leaves,
                material,
                Some((&crown.leaf_wind, leaves)),
            ));
        }
        if let Some((material, b)) = blossom {
            let b = flowers(b);
            if !b.leaves.indices.is_empty() {
                let wind = Some((&b.leaf_wind[..], true));
                prims.push(write_primitive(out.bin, &b.leaves, material, wind));
            }
        }
        // The cook draws the level while this error covers about a pixel
        // (`primitive.rs` `stated_error`).
        if l.error > 0.0 {
            for p in &mut prims {
                p["extras"]["ogLevelError"] = l.error.into();
            }
        }
        out.meshes
            .push(serde_json::json!({"name":label,"primitives":prims}));
        out.meshes.len() - 1
    };
    let tris = |l: &PlantMesh| l.wood.triangle_count() + l.leaves.triangle_count();
    let mut n = node(name, &Placement::default());
    n["mesh"] = level(name, 0, &grown.full, &mut out).into();
    // Its coarser levels (MSFT_lod, in order): leaf-cluster cards on
    // coarser wood, then far cards on the trunk and its limbs (masses
    // with fewer faces for a faceted crown).
    let mut ids = Vec::new();
    for l in &grown.levels {
        let label = format!("{name} lod {}", ids.len() + 1);
        let mesh = level(&label, ids.len() + 1, l, &mut out);
        let mut node = node(&label, &Placement::default());
        node["mesh"] = mesh.into();
        out.nodes.push(node);
        out.children.push(Vec::new());
        ids.push(out.nodes.len() - 1);
    }
    if !ids.is_empty() {
        n["extensions"] = serde_json::json!({ MSFT_LOD: {"ids": ids} });
    }
    Ok((n, tris(&grown.full)))
}
