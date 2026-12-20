//! Asset loading and look binding calls.

use super::*;

pub fn og_load_field(world: u32, path: String) -> Result<wire::FieldData, String> {
    let eng = engine(world)?;
    let assets = eng.assets.borrow();
    let id = og_bundle::runtime::asset_id(&path);
    let (bytes, bundle) = assets.blob(id)?;
    let data = bundle.field(id, bytes.bytes()).map_err(|e| e.to_string())?;
    Ok(wire::FieldData {
        dimensions: data.dimensions,
        channels: data.channels,
        origin: data.origin,
        spacing: data.spacing,
        values: data.values,
    })
}

pub fn og_load_texture(world: u32, path: String) -> Result<u64, String> {
    engine(world).and_then(|eng| assets::load_texture(&eng, &path).map(asset_value))
}

// ── load ────────────────────────────────────────────────────────────────────

fn asset_value(i: usize) -> u64 {
    assets::handle(i)
}

pub fn og_load_bundle(world: u32, path: String) -> Result<u64, String> {
    (|| {
        let tick = crate::host::platform::tick_now(world)?;
        let eng = engine(world)?;
        let i = eng.assets.borrow_mut().open_runtime_bundle(&path, tick);
        Ok(asset_value(i))
    })()
}

pub fn og_load_bundle_info(
    world: u32,
    asset: f64,
) -> Result<crate::host::wire::BundleInfo, String> {
    (|| {
        let eng = engine(world)?;
        let a = eng.assets.borrow();
        let e = index_of(asset)
            .and_then(|i| a.entries.get(i))
            .ok_or_else(|| format!("asset {asset} is not alive"))?;
        match (&e.status, &e.payload) {
            (Status::Failed(r), _) => Err(r.clone()),
            (Status::Pending, _) => Err(format!("{} is still loading", e.path)),
            (_, Payload::Bundle { bundle, dir }) => {
                let m = bundle.manifest();
                Ok(wire::BundleInfo {
                    path: dir.clone(),
                    assets: m.assets.len() as u32,
                    outputs: m.outputs().count() as u32,
                })
            }
            _ => Err(format!("{} is not a bundle", e.path)),
        }
    })()
}

pub fn og_load_default_bundle(world: u32) -> Result<u64, String> {
    (|| {
        let eng = engine(world)?;
        let a = eng.assets.borrow();
        let i = a
            .default_bundle
            .ok_or("no cooked bundle: the host gave the engine no project root")?;
        match &a.entries[i].status {
            Status::Failed(r) => Err(r.clone()),
            _ => Ok(asset_value(i)),
        }
    })()
}

pub fn og_load_gltf(world: u32, path: String, desc: Option<&[u8]>) -> Result<u64, String> {
    (|| {
        let eng = engine(world)?;
        let d: wire::GltfDesc = wire::decode(desc, "desc")?;
        let shadows = assets::ModelShadows {
            cast: d.cast_shadow,
            receive: d.receive_shadow,
        };
        let index = assets::load_gltf(&eng, &path)?;
        // The flags belong to the asset: this load's, for the models
        // instantiated after it.
        eng.assets.borrow_mut().model_shadows.insert(index, shadows);
        Ok(asset_value(index))
    })()
}

pub fn og_load_scene(world: u32, path: String) -> Result<u64, String> {
    engine(world).and_then(|eng| assets::load_scene(&eng, &path).map(asset_value))
}

pub fn og_load_prefab(world: u32, path: String) -> Result<u64, String> {
    engine(world).and_then(|eng| crate::world::prefab::load(&eng, &path).map(asset_value))
}

pub fn og_load_lut(world: u32, path: String) -> Result<u64, String> {
    engine(world).and_then(|eng| super::fx::load_lut(&eng, &path).map(asset_value))
}

pub fn og_load_look(world: u32, path: String) -> Result<u64, String> {
    engine(world).and_then(|eng| super::look::load(&eng, &path).map(asset_value))
}

pub fn og_load_look_info(world: u32, look: f64) -> Result<wire::LookInfo, String> {
    engine(world).and_then(|eng| super::look::info(&eng, super::look::index(look)?))
}

pub fn og_load_palette(world: u32, path: String) -> Result<u64, String> {
    engine(world).and_then(|eng| super::look::load_palette(&eng, &path).map(asset_value))
}

pub fn og_render_apply_look(world: u32, look: f64) -> Result<(), String> {
    engine(world).and_then(|eng| super::look::apply(&eng, super::look::index(look)?))
}

/// `og.render.applyQuality`: the preset's row of RenderSettings' quality
/// fields (og-render's [`og_render::RenderQuality::preset`], the table in
/// api/render.rs's doc), written as the game would write them.
pub fn og_render_apply_quality(world: u32, preset: String) -> Result<(), String> {
    let row = match preset.as_str() {
        "low" => og_render::QualityPreset::Low,
        "medium" => og_render::QualityPreset::Medium,
        "high" => og_render::QualityPreset::High,
        other => {
            return Err(format!(
                "'{other}' is not a graphics preset (low, medium or high)"
            ));
        }
    };
    let q = og_render::RenderQuality::preset(row);
    let mut fields = quality_fields(&q);
    fields["quality"] = Value::String(preset);
    engine(world).and_then(|eng| {
        super::engine::write_resource_value(eng.id, "og.RenderSettings", &fields)?;
        // Screen-space GI's switch lives on its own lazy resource, written
        // only where the world has it: a world that never named it keeps
        // its type table and hash.
        let has_gi = eng
            .state
            .borrow()
            .id_by_name
            .contains_key(crate::present::fx::GLOBAL_ILLUMINATION);
        // Where it has not, the preset's switch waits in the presentation
        // state for it (crate::present::fx::gi_allowed).
        if has_gi {
            super::engine::write_resource_value(
                eng.id,
                crate::present::fx::GLOBAL_ILLUMINATION,
                &json!({ "allowed": q.global_illumination }),
            )?;
        }
        eng.render.borrow_mut().fx.gi_preset = (!has_gi).then_some(q.global_illumination);
        Ok(())
    })
}

/// RenderSettings fields shared by applyQuality and the submitted frame's dump.
pub(crate) fn quality_fields(q: &og_render::RenderQuality) -> Value {
    json!({
        "shadowFilter": match q.shadow_filter {
            og_render::ShadowFilter::Hard => "hard",
            og_render::ShadowFilter::Soft => "soft",
            og_render::ShadowFilter::Layered => "layered",
        },
        "bloomEnabled": q.bloom,
        "shadowedLights": q.shadowed_lights,
        "shadowCascades": q.shadow_cascades,
        "shadowCascadesSliced": q.shadow_cascades_sliced,
        "shadowMapScale": q.shadow_map_scale,
        "farShadows": q.far_shadows,
        "volumetricFog": q.volumetric_fog,
        "skyCaptureSliced": q.sky_capture_sliced,
        "softParticles": q.soft_particles,
        "particleEmission": q.particle_emission,
        "maxVfx": q.max_vfx,
        "maxVfxParticles": q.max_vfx_particles,
        "screenSpaceReflections": q.ssr,
        "reflectionLayers": q.reflection_layers,
        "reflectionSize": q.reflection_size,
        "contactShadows": q.contact_shadows,
        "ssrResolution": crate::present::extract::ao_resolution_setting(q.ssr_resolution),
        "ambientOcclusion": q.ambient_occlusion,
        "screenSpaceGi": q.ssgi,
        "giCascades": q.gi_cascades,
        "giRays": q.gi_rays,
        "aoResolution": crate::present::extract::ao_resolution_setting(q.ao_resolution),
        "ssrStepScale": q.ssr_step_scale,
        "volumetricStepScale": q.volumetric_step_scale,
        "msaaSamples": q.msaa_samples,
        "upscaler": crate::present::extract::upscaler_setting(q.upscaler),
        "maxAnisotropy": q.max_anisotropy,
        "cloudStepScale": q.cloud_step_scale,
        "cloudLayers": q.cloud_layers,
        "cloudDetail": q.cloud_detail,
        "cloudTexel": q.cloud_texel,
        "airStepScale": q.air_step_scale,
        "terrainQuality": crate::present::extract::terrain_quality_setting(q.terrain),
        "waterQuality": crate::present::extract::graphics_quality_setting(q.water),
        "vegetationQuality": crate::present::extract::graphics_quality_setting(q.vegetation),
        "effectsQuality": crate::present::extract::graphics_quality_setting(q.effects),
        "skyQuality": crate::present::extract::graphics_quality_setting(q.sky),
    })
}

pub fn og_render_look(world: u32) -> Option<wire::LookInfo> {
    let eng = engine(world).ok()?;
    let applied = eng.render.borrow().fx.look.applied?;
    super::look::info(&eng, applied).ok()
}

pub fn og_load_texture_array(world: u32, path: String) -> Result<wire::TextureArrayInfo, String> {
    engine(world).and_then(|eng| assets::load_texture_array(&eng, &path))
}

pub fn og_load_environment(world: u32, path: String) -> Result<u64, String> {
    engine(world).and_then(|eng| super::environment::load(&eng, &path).map(asset_value))
}

pub fn og_load_environment_sun(
    world: u32,
    map: f64,
    rotation: f32,
    intensity: f32,
) -> Result<wire::EnvironmentSun, String> {
    if !rotation.is_finite() || !intensity.is_finite() {
        return Err("environmentSun rotation and intensity must be finite".into());
    }
    let sun = engine(world)
        .and_then(|eng| super::environment::sun(&eng, index_of(map), rotation, intensity))?;
    let [r, g, b] = sun.color;
    Ok(wire::EnvironmentSun {
        direction: sun.direction.into(),
        color: wire::Color { r, g, b },
        intensity: sun.intensity,
        angular_size: sun.angular_size,
    })
}

pub fn og_load_emitter(world: u32, path: String) -> Result<u64, String> {
    engine(world).and_then(|eng| super::fx::load_emitter(&eng, &path).map(asset_value))
}

pub fn og_load_effect(world: u32, path: String) -> Result<u64, String> {
    engine(world)
        .and_then(|eng| crate::present::effect::load_effect_index(&eng, &path).map(asset_value))
}

pub fn og_load_font(world: u32, path: String) -> Result<u64, String> {
    let eng = engine(world)?;
    {
        // A synchronous public load cannot depend on a host fetch, even if
        // the native disk or i18n happens to have made the face resident.
        // Internal i18n loads still use load_font after their readiness gate.
        let a = eng.assets.borrow();
        let (bundle, _) = a.bundle_for(&path)?;
        let output = bundle.output(&path).map_err(|e| e.to_string())?;
        if output.group.is_none()
            && output.file.ends_with(".face.ogb")
            && !bundle.manifest().preload.contains(&output.file)
        {
            return Err(format!(
                "{path}: not declared for synchronous font loading; the web cannot prefetch this font. Reference its path in game TypeScript or add it to project.ts publish.keep; og dev, run, build and test prepare it automatically. Optional font-pack coverage is loaded through og.i18n, not og.load.font"
            ));
        }
    }
    assets::load_font(&eng, &path).map(asset_value)
}

pub fn og_load_font_info(world: u32, font: f64) -> Result<wire::FontInfo, String> {
    (|| {
        let eng = engine(world)?;
        let a = eng.assets.borrow();
        index_of(font)
            .and_then(|i| a.fonts.get(i))
            .map(|f| f.info.clone())
            .ok_or_else(|| format!("font {font} is not alive"))
    })()
}

pub fn og_load_sound(world: u32, path: String) -> Result<u64, String> {
    engine(world).and_then(|eng| {
        let i = assets::load_sound(&eng, &path)?;
        let handle = eng.assets.borrow().sound_handles[i];
        Ok(handle)
    })
}

/// `og.load.soundVariants`: the sound and each take cooked beside it, in
/// take order.
pub fn og_load_sound_variants(world: u32, path: String) -> Result<Vec<u64>, String> {
    let eng = engine(world)?;
    let mut sounds = vec![og_load_sound(world, path.clone())?];
    for n in 1..og_bundle::runtime::SOUND_TAKES {
        let take = og_bundle::runtime::take_id(&path, n);
        if eng.assets.borrow().source(&take, None).is_err() {
            break;
        }
        sounds.push(og_load_sound(world, take)?);
    }
    Ok(sounds)
}

pub fn og_load_sound_info(world: u32, sound: f64) -> Result<crate::host::wire::SoundInfo, String> {
    (|| {
        let eng = engine(world)?;
        let i = assets::sound_index(&eng, sound);
        let a = eng.assets.borrow();
        let s = i
            .and_then(|i| a.sounds.get(i))
            .ok_or_else(|| format!("sound {sound} is not alive"))?;
        let m = &s.meta;
        Ok(wire::SoundInfo {
            rate: m.sample_rate,
            channels: m.channels,
            frames: m.frames,
            chunks: m.chunk_count,
            seconds: (f64::from(m.frames) / f64::from(m.sample_rate.max(1))) as f32,
        })
    })()
}

/// `og.load.progress`: a pending bundle's manifest, then its eager outputs,
/// as the host receives them; any other handle by its status.
pub fn og_load_progress(world: u32, asset: f64) -> Result<wire::LoadProgress, String> {
    let eng = engine(world)?;
    let a = eng.assets.borrow();
    let i = index_of(asset)
        .filter(|&i| i < a.entries.len())
        .ok_or_else(|| format!("asset {asset} is not alive"))?;
    let e = &a.entries[i];
    let status = match e.status {
        Status::Ready => wire::LoadStatus::Ready,
        Status::Pending => wire::LoadStatus::Pending,
        Status::Failed(_) => wire::LoadStatus::Failed,
    };
    let (received, bytes) = match (&e.status, &e.payload) {
        (Status::Pending, Payload::None) => {
            let manifest = format!("{}/{}", assets::join(&a.root, &e.path), assets::MANIFEST);
            crate::engine::hooks()
                .and_then(|h| h.read_progress(&manifest))
                .unwrap_or((0.0, 0.0))
        }
        // The manifest is in; its eager outputs are on their way.
        (Status::Pending, Payload::Bundle { bundle, dir }) => assets::eager_progress(bundle, dir),
        _ => (0.0, 0.0),
    };
    let fraction = match status {
        wire::LoadStatus::Ready => 1.0,
        wire::LoadStatus::Failed => 0.0,
        wire::LoadStatus::Pending if bytes > 0.0 => (received / bytes).clamp(0.0, 1.0) as f32,
        wire::LoadStatus::Pending => 0.0,
    };
    Ok(wire::LoadProgress {
        status,
        received,
        bytes,
        fraction,
    })
}

pub fn og_load_status(world: u32, asset: f64) -> String {
    let status = engine(world).ok().and_then(|eng| {
        let a = eng.assets.borrow();
        index_of(asset)
            .and_then(|i| a.entries.get(i))
            .map(|e| e.status.clone())
    });
    match status {
        Some(Status::Ready) => "ready",
        Some(Status::Pending) => "pending",
        _ => "failed",
    }
    .into()
}

pub fn og_load_error(world: u32, asset: f64) -> Option<String> {
    let eng = engine(world).ok()?;
    let a = eng.assets.borrow();
    match index_of(asset).and_then(|i| a.entries.get(i)) {
        Some(e) => match &e.status {
            Status::Failed(r) => Some(r.clone()),
            _ => None,
        },
        None => Some(format!("{asset} is not an asset handle")),
    }
}

/// A model's clip names from its `#anim` blob, in glTF order; none when the
/// cook wrote no `#anim` (no skins, clips or morph targets).
fn clip_names(
    a: &assets::Assets,
    model: &str,
    owner: Option<usize>,
) -> Result<Vec<String>, String> {
    let id = og_bundle::runtime::anim_id(model);
    if a.bundle_from(&id, owner).is_err() {
        return Ok(Vec::new());
    }
    let (bytes, bundle) = a.blob_from(&id, owner)?;
    bundle
        .clip_names(&id, bytes.bytes())
        .map_err(|e| e.to_string())
}

pub fn og_load_gltf_info(world: u32, asset: f64) -> Result<crate::host::wire::GltfInfo, String> {
    (|| {
        let eng = engine(world)?;
        let a = eng.assets.borrow();
        let e = index_of(asset)
            .and_then(|i| a.entries.get(i))
            .ok_or_else(|| format!("asset {asset} is not alive"))?;
        match &e.payload {
            Payload::Gltf {
                scenes,
                geometries,
                materials,
                material_names,
                variants,
                lights,
                shape,
                ..
            } => {
                let rs = eng.render.borrow();
                let parts = rs
                    .models
                    .get(&(asset as u64))
                    .into_iter()
                    .flatten()
                    .map(|(mesh, material, transform)| wire::GltfPart {
                        geometry: assets::handle(
                            rs.geometries
                                .iter()
                                .position(|m| m == mesh)
                                .expect("registered model geometry"),
                        ),
                        material: assets::handle(
                            rs.materials
                                .iter()
                                .position(|m| m == material)
                                .expect("registered model material"),
                        ),
                        transform: *transform,
                    })
                    .collect();
                Ok(wire::GltfInfo {
                    variants: variants.clone(),
                    lights: lights.len() as u32,
                    shape: shape.as_deref().map(|s| wire::ModelShape {
                        forward: glam::Vec3::new(s.forward_x, s.forward_y, s.forward_z),
                        up: glam::Vec3::new(s.up_x, s.up_y, s.up_z),
                        centre: glam::Vec3::new(s.centre_x, s.centre_y, s.centre_z),
                        length: s.length,
                        top: s.top().to_vec(),
                    }),
                    scenes: *scenes,
                    geometries: geometries.clone(),
                    parts,
                    materials: materials.clone(),
                    material_names: material_names.clone(),
                    animations: clip_names(&a, &e.path, e.bundle)?,
                })
            }
            // An uncooked load (og.load.gltfData) on its way, or failed.
            Payload::Uncooked => match &e.status {
                assets::Status::Failed(r) => Err(r.clone()),
                _ => Err(format!(
                    "{} is still loading: og.load.status answers ready once it is in place",
                    e.path
                )),
            },
            _ => Err(format!("{} is not a glTF", e.path)),
        }
    })()
}

// ── uncooked loads ─────────────────────────────────────────────────────────

/// The name of what an uncooked load was given: its name, bytes and desc
/// ([`crate::world::assets::Assets::made`]).
fn made_name(call: &str, name: &str, bytes: &[u8], desc: Option<&[u8]>) -> String {
    let given = [name.as_bytes(), bytes, desc.unwrap_or_default()];
    crate::world::assets::Assets::made_name(call, &given)
}

pub fn og_load_image_data(
    world: u32,
    name: String,
    bytes: Vec<u8>,
    desc: Option<&[u8]>,
) -> Result<u64, String> {
    (|| {
        let eng = engine(world)?;
        let d: wire::ImageDataDesc = wire::decode(desc, "desc")?;
        let named = made_name("og.load.imageData", &name, &bytes, desc);
        let h = crate::world::uncooked::image_data(&eng, &name, bytes, &d).map(asset_value)?;
        eng.assets.borrow_mut().made_as("Asset", h, named);
        Ok(h)
    })()
}

pub fn og_load_image_pixels(
    world: u32,
    name: String,
    desc: Option<&[u8]>,
) -> Result<wire::ImagePixelsInfo, String> {
    (|| {
        let eng = engine(world)?;
        let d: wire::ImagePixelsDesc = wire::decode(desc, "desc")?;
        let named = made_name("og.load.imagePixels", &name, &[], desc);
        let (asset, texture) = crate::world::uncooked::image_pixels(&eng, &name, d)?;
        let (asset, texture) = (asset_value(asset), assets::handle(texture));
        let mut assets = eng.assets.borrow_mut();
        assets.made_as("Asset", asset, named.clone());
        assets.made_as("Texture", texture, named);
        Ok(wire::ImagePixelsInfo { asset, texture })
    })()
}

pub fn og_load_gltf_data(
    world: u32,
    name: String,
    bytes: Vec<u8>,
    desc: Option<&[u8]>,
) -> Result<u64, String> {
    (|| {
        let eng = engine(world)?;
        let d: wire::GltfDataDesc = wire::decode(desc, "desc")?;
        let named = made_name("og.load.gltfData", &name, &bytes, desc);
        let h = crate::world::uncooked::gltf_data(&eng, &name, bytes, &d).map(asset_value)?;
        eng.assets.borrow_mut().made_as("Asset", h, named);
        Ok(h)
    })()
}

pub fn og_load_environment_data(
    world: u32,
    name: String,
    bytes: Vec<u8>,
    desc: Option<&[u8]>,
) -> Result<u64, String> {
    (|| {
        let eng = engine(world)?;
        let d: wire::EnvironmentDataDesc = wire::decode(desc, "desc")?;
        let named = made_name("og.load.environmentData", &name, &bytes, desc);
        let h =
            crate::world::uncooked::environment_data(&eng, &name, bytes, &d).map(asset_value)?;
        eng.assets.borrow_mut().made_as("Asset", h, named);
        Ok(h)
    })()
}

pub fn og_load_environment_info(world: u32, asset: f64) -> Result<wire::EnvironmentInfo, String> {
    engine(world).and_then(|eng| crate::world::uncooked::environment_info(&eng, index_of(asset)))
}

pub fn og_load_image_info(world: u32, asset: f64) -> Result<wire::ImageInfo, String> {
    engine(world).and_then(|eng| crate::world::uncooked::image_info(&eng, index_of(asset)))
}

pub fn og_load_data(world: u32, desc: Option<&[u8]>) -> Result<u64, String> {
    (|| {
        let eng = engine(world)?;
        let d: wire::DataDesc = wire::decode(desc, "desc")?;
        let h = crate::world::data::load(&eng, &d).map(asset_value)?;
        eng.assets
            .borrow_mut()
            .made("Asset", h, "og.load.data", &[desc.unwrap_or_default()]);
        Ok(h)
    })()
}

pub fn og_load_pack(world: u32, entry: Option<&[u8]>) -> Result<u64, String> {
    (|| {
        let eng = engine(world)?;
        let entry: wire::CatalogEntry = wire::decode(entry, "entry")?;
        crate::world::data::load_pack(&eng, &entry).map(asset_value)
    })()
}

/// Host lifecycle: the content base og.load.data reads, named after the
/// engine started (CreateOptions.contentLater); empty for none.
pub fn og_engine_set_content(engine_id: u32, base: String) {
    if let Ok(eng) = engine(engine_id) {
        crate::world::data::set_content(&eng, &base);
    }
}

pub fn og_load_data_json(world: u32, asset: f64) -> Result<wire::WireValue, String> {
    engine(world).and_then(|eng| {
        crate::world::data::with(&eng, asset, |path, d| match d {
            crate::world::data::Loaded::Json(v) => Ok(wire::WireValue::from(v.clone())),
            crate::world::data::Loaded::Bytes(_) => Err(format!(
                "{path} was read as bytes: og.load.dataBytes gives them"
            )),
        })
    })
}

/// Raw bytes of a ready og.load.data file (transferred over binary wire).
pub fn og_load_data_bytes(world: u32, asset: f64) -> Result<Vec<u8>, String> {
    engine(world).and_then(|eng| {
        crate::world::data::with(&eng, asset, |path, d| match d {
            crate::world::data::Loaded::Bytes(b) => Ok(b.to_vec()),
            crate::world::data::Loaded::Json(_) => Err(format!(
                "{path} was read as json: og.load.dataJson gives its value"
            )),
        })
    })
}

pub fn og_load_release(world: u32, asset: f64) -> Result<(), String> {
    engine(world).and_then(|eng| crate::world::uncooked::release(&eng, index_of(asset)))
}

pub fn og_load_completions(world: u32) -> Vec<wire::LoadCompletion> {
    match engine(world) {
        Ok(eng) => crate::world::uncooked::completions(&eng),
        Err(_) => Vec::new(),
    }
}

pub fn og_load_replay_completions(world: u32, completions: &[u8]) -> Result<(), String> {
    (|| {
        let eng = engine(world)?;
        let tick = eng.world_ref().map(|w| w.time().tick).unwrap_or(0);
        let list: Vec<wire::LoadCompletion> = wire::decode(Some(completions), "completions")?;
        let raw: wire::WireValue = wire::decode(Some(completions), "completions")?;
        let wire::WireValue::Array(items) = raw else {
            return Err("completions is a list of { kind, request, tick, ok, integrity }".into());
        };
        // Journal entries are facts, not descriptors: required values must
        // not silently become a struct reader's defaults.
        for (i, item) in items.iter().enumerate() {
            let wire::WireValue::Object(fields) = item else {
                return Err(format!("completions[{i}] is an object"));
            };
            for key in ["request", "tick"] {
                if !matches!(fields.get(key), Some(wire::WireValue::Number(_))) {
                    return Err(format!("completions[{i}].{key} is a whole number"));
                }
            }
            if !matches!(fields.get("ok"), Some(wire::WireValue::Bool(_))) {
                return Err(format!("completions[{i}].ok is a boolean"));
            }
        }
        crate::world::uncooked::replay(&eng, tick, &list)
    })()
}
