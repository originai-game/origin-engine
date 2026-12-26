//! Only retained runtime fields make delivery edges. Author inputs and cook
//! stamps remain build dependencies even when their data is embedded here.
use super::*;
use crate::format;
use crate::runtime::{LoadError, invalid};
use og_anim::cooked::BundleAnim;
use og_i18n::{BundleFontPacks, BundleStrings};

fn relocations(value: &serde_json::Value, out: &mut BTreeSet<String>) {
    match value {
        serde_json::Value::Object(fields) => {
            if let Some(id) = fields.get("$ogRef").and_then(serde_json::Value::as_str) {
                out.insert(id.into());
            } else {
                fields.values().for_each(|v| relocations(v, out));
            }
        }
        serde_json::Value::Array(values) => values.iter().for_each(|v| relocations(v, out)),
        _ => {}
    }
}

pub(super) fn retained(
    bundle: &Bundle,
    output: &ManifestOutput,
) -> Result<BTreeSet<String>, LoadError> {
    let id = output.id.as_str();
    let mut out = BTreeSet::new();
    // No runtime handles in these value/embedded-data payloads. In particular
    // do not read large media chunks or baked navigation geometry to index them.
    if matches!(
        output.ty.as_str(),
        "og.Behaviour"
            | "og.EnvironmentMap"
            | "og.Field"
            | "og.Font"
            | "og.Fracture"
            | "og.Lightmap"
            | "og.Lut"
            | "og.MaterialShader"
            | "og.MotionFile"
            | "og.NavMesh"
            | "og.Palette"
            | "og.PostPass"
            | "og.Rig"
            | "og.SoundChunk"
            | "og.UiLayout"
            | "og.UiMaterial"
            | "og.VideoChunk"
            | "og.WordDictionary"
            | "og.WorldSemantics"
    ) {
        return Ok(out);
    }
    let exists = |id: &str| bundle.output(id).is_ok();
    // Zero-decode fast path: when `manifest.refs` is populated for this output,
    // read its directed edges directly from `BundleManifest` with 0 disk I/O!
    let all_outputs: Vec<&ManifestOutput> = bundle.manifest().outputs().collect();
    if !bundle.manifest().refs.is_empty()
        && let Some(my_idx) = all_outputs.iter().position(|o| o.id == id)
    {
        let start = bundle
            .manifest()
            .refs
            .partition_point(|r| r.from_output < my_idx as u32);
        let mut found_any = false;
        for edge in &bundle.manifest().refs[start..] {
            if edge.from_output != my_idx as u32 {
                break;
            }
            found_any = true;
            if let Some(target) = all_outputs.get(edge.to_output as usize) {
                out.insert(target.id.clone());
            }
        }
        if found_any {
            out.remove("");
            out.remove(id);
            return Ok(out);
        }
    }
    // Companion sub-assets including `#impostor*`, `#proxy`, `#semantics` so
    // publish pruning never drops derived sub-assets.
    let companions: &[&str] = match output.ty.as_str() {
        "og.Model" => &[
            "#anim",
            "#fracture",
            "#impostor",
            "#impostor-normal",
            "#impostor-material",
            "#proxy",
        ],
        "og.Scene" => &["#hlod"],
        "og.Texture" => &["#normal", "#sway"],
        "og.Terrain" => &["#semantics"],
        _ => &[],
    };
    out.extend(
        companions
            .iter()
            .map(|s| format!("{id}{s}"))
            .filter(|s| exists(s)),
    );
    // A plant's set is drawn whole wherever a cover names its first.
    if output.ty == "og.Model" {
        out.extend(
            (1..)
                .map(|at| crate::runtime::individual_id(id, at))
                .take_while(|s| exists(s)),
        );
    }
    // Zero-decode streamed mip check via ManifestOutput::flags when set.
    if output.ty == "og.Texture" && (output.flags & format::output_flag::HAS_STREAMED_MIPS != 0) {
        out.insert(crate::runtime::mips_id(id));
        out.remove("");
        out.remove(id);
        return Ok(out);
    }
    let bytes = bundle.read(id)?;
    match output.ty.as_str() {
        "og.Animation" => {
            let blob = bundle.blob::<format::Animation>(id, &bytes)?;
            let meta = crate::runtime::one::<format::AnimMeta>(&blob)?;
            let rig = format::pool_str(blob.raw("strings")?, meta.rig_offset, meta.rig_len)
                .ok_or_else(|| invalid(&blob, "animation rig out of range"))?;
            out.insert(rig.to_owned());
        }
        "og.Model" => out.extend(bundle.model(id, &bytes)?.textures.into_iter().map(|t| t.id)),
        "og.Scene" => {
            let scene = bundle.scene(id, &bytes)?;
            out.extend(scene.prefabs);
            for entity in scene.entities {
                out.extend(entity.instance);
                out.extend(entity.subscene);
            }
            for fields in scene
                .bindings
                .values()
                .chain(std::iter::once(&scene.resource_bindings))
            {
                for value in fields.values().flat_map(|f| f.values()) {
                    relocations(value, &mut out);
                }
            }
            out.extend(bundle.manifest().lightmaps.get(id).cloned());
        }
        "og.Table" => {
            for fields in bundle.table(id, &bytes)?.bindings.values() {
                for value in fields.values() {
                    relocations(value, &mut out);
                }
            }
        }
        "og.TextureArray" => out.extend(bundle.texture_array(id, &bytes)?.layers),
        "og.Texture" => {
            if bundle.texture(id, &bytes)?.mips.is_some() {
                out.insert(crate::runtime::mips_id(id));
            }
        }
        "og.ParticleEmitter" => out.extend(
            bundle
                .emitter(id, &bytes)?
                .resources
                .iter()
                .filter_map(|r| r.asset().map(str::to_owned)),
        ),
        "og.EffectMaterial" => out.extend(
            bundle
                .effect(id, &bytes)?
                .resources
                .iter()
                .filter_map(|r| r.asset().map(str::to_owned)),
        ),
        "og.Vfx" => {
            let r = bundle.vfx(id, &bytes)?.references();
            out.extend(
                [
                    r.emitters,
                    r.effects,
                    r.models,
                    r.sounds,
                    r.flipbooks,
                    r.textures,
                    r.vfx,
                ]
                .into_iter()
                .flatten(),
            );
        }
        "og.Look" => {
            let look = bundle.look(id, &bytes)?;
            for block in look.blocks {
                let record = og_records::RECORDS
                    .iter()
                    .find(|r| r.name == block.resource);
                for (name, values, _) in block.fields {
                    if record
                        .and_then(|r| r.fields.iter().find(|f| f.name == name))
                        .is_some_and(|f| {
                            matches!(
                                f.column,
                                "Texture" | "TextureArray" | "Palette" | "Lut" | "EnvironmentMap"
                            )
                        })
                    {
                        out.extend(values.iter().filter_map(|v| v.as_str().map(str::to_owned)));
                    }
                }
            }
        }
        "og.Terrain" => {
            let terrain = bundle.terrain(id, &bytes)?;
            for layer in terrain.layers {
                out.extend(layer.albedo);
                out.extend(layer.normal);
            }
        }
        // Kinds by index; what draws them names their models.
        "og.InstanceSet" => {
            bundle.instance_set(id, &bytes)?;
        }
        "og.Tileset" => {
            out.insert(bundle.tileset(id, &bytes)?.texture);
        }
        "og.Tilemap" => {
            for tileset in bundle.tilemap(id, &bytes)?.tilesets {
                out.insert(match tileset {
                    og_tilemap::TilesetRef::Asset(id) => id,
                    og_tilemap::TilesetRef::Embedded(t) => t.texture,
                });
            }
        }
        "og.Flipbook" => {
            let sheet = bundle.flipbook(id, &bytes)?;
            out.insert(if sheet.array {
                format!("{id}#array")
            } else {
                sheet.texture
            });
        }
        "og.Rig2D" => {
            out.insert(bundle.rig2d(id, &bytes)?.texture);
        }
        "og.AnimGraph" => {
            let graph = bundle.animgraph(id, &bytes)?;
            out.extend(
                graph
                    .bindings
                    .into_iter()
                    .map(|b| crate::runtime::anim_id(&b.source)),
            );
        }
        "og.MotionAction" => {
            let action = bundle.motion_action(id, &bytes)?;
            out.insert(crate::runtime::anim_id(&action.source));
            out.insert(action.rig);
        }
        "og.TimelineAsset" => out.extend(super::super::super::timeline::refs(
            &bundle.timeline(id, &bytes)?,
        )),
        "og.Strings" => out.extend(bundle.strings(id, &bytes)?.fonts),
        "og.FontPack" => {
            let pack = bundle.font_pack(id, &bytes)?;
            out.extend(pack.faces);
            out.extend(
                pack.segmentation
                    .iter()
                    .map(|d| og_i18n::font_pack::word_dictionary_id(id, d)),
            );
        }
        "og.Dialogue" | "og.Quest" => {
            let blob = if output.ty == "og.Dialogue" {
                bundle.blob::<format::Dialogue>(id, &bytes)?
            } else {
                bundle.blob::<format::Quest>(id, &bytes)?
            };
            let mut story = og_story::asset::Asset::from_bytes(blob.raw("data")?)
                .map_err(|e| invalid(&blob, e))?;
            story
                .map_resources(|_, id| {
                    out.insert(id.clone());
                    Ok(())
                })
                .map_err(|e| invalid(&blob, e))?;
        }
        "og.Sound" => {
            for n in 1..bundle.sound(id, &bytes)?.meta.chunk_count {
                out.insert(crate::runtime::chunk_id(id, n));
            }
            // Its takes are loaded by its id (og.load.soundVariants).
            out.extend(
                (1..crate::runtime::SOUND_TAKES)
                    .map(|n| crate::runtime::take_id(id, n))
                    .filter(|t| exists(t)),
            );
        }
        "og.Video" => {
            bundle.video(id, &bytes)?;
            // Quality/codec variants and localized audio are selected at
            // runtime. Pruning them would remove a supported playback path.
            out.extend(
                bundle
                    .manifest()
                    .outputs()
                    .filter(|o| {
                        o.id.strip_prefix(id).is_some_and(|s| match o.ty.as_str() {
                            "og.VideoStream" => s.starts_with("#stream"),
                            "og.Sound" => s == "#audio" || s.starts_with("#audio."),
                            "og.TextureArray" => s == "#frames",
                            "og.Texture" => s == "#poster",
                            _ => false,
                        })
                    })
                    .map(|o| o.id.clone()),
            );
        }
        "og.VideoStream" => {
            let stream = bundle.video_stream(id, &bytes)?;
            out.extend((0..stream.meta.chunks).map(|n| crate::runtime::video_chunk_id(id, n)));
        }
        "og.Hlod" => {
            let tree = bundle.hlod(id, &bytes)?;
            let scene = id.strip_suffix("#hlod").unwrap_or(id);
            out.extend(
                (0..tree.nodes.len())
                    .map(|n| crate::hlod::node_id(scene, n))
                    .filter(|id| exists(id)),
            );
        }
        ty => {
            return Err(LoadError::Invalid {
                path: id.into(),
                reason: format!("{ty}: missing retained-reference contract"),
            });
        }
    }
    out.remove("");
    out.remove(id);
    Ok(out)
}
