//! Material, geometry and immediate rendering binding calls.

use super::*;

// ── render ──────────────────────────────────────────────────────────────────

fn material_field<'a>(desc: &'a wire::WireValue, key: &str) -> Option<&'a wire::WireValue> {
    match desc {
        wire::WireValue::Object(fields) => fields.get(key),
        _ => None,
    }
}

/// A StandardMaterialDesc applied over `base` (fields the desc omits keep
/// their values): og-render's StandardMaterial carries every field under
/// the same name; texture fields are Texture handles and texture-array
/// fields TextureArray handles (null clears them).
pub(crate) fn material(
    base: og_render::StandardMaterial,
    t: &wire::StandardMaterialDesc,
    desc: &wire::WireValue,
    textures: &crate::world::assets::Slots<og_render::TextureHandle>,
    arrays: &[super::assets::LoadedArray],
) -> Result<og_render::StandardMaterial, String> {
    let mut m = base;
    // Patch: only the fields the desc names (not null) change.
    let given =
        |k: &str| material_field(desc, k).is_some_and(|v| !matches!(v, wire::WireValue::Null));
    let num = |k: &str, v: f32| given(k).then_some(v);
    let flag = |k: &str, v: bool| given(k).then_some(u32::from(v));
    let rgb = |k: &str, c: &wire::Color| given(k).then(|| glam::Vec3::new(c.r, c.g, c.b));
    let vec2 = |k: &str, v: glam::Vec2| given(k).then_some(v);
    // A texture field the desc names: null clears it (slot 0).
    let tex = |k: &str, h: Option<u64>| -> Result<Option<u32>, String> {
        match (material_field(desc, k).is_some(), h) {
            (false, _) => Ok(None),
            (true, None) => Ok(Some(0)),
            (true, Some(t)) => index_of(t as f64)
                .and_then(|i| textures.get(i))
                .map(|h| Some(h.slot()))
                .ok_or_else(|| format!("{k}: texture {t} is not alive")),
        }
    };
    macro_rules! set {
        ($field:ident, $v:expr) => {
            if let Some(v) = $v {
                m.$field = v;
            }
        };
    }
    // The rest of a car's paint, before what the desc says of it.
    if num("carPaint", t.car_paint).is_some_and(|paint| paint > 0.0) {
        let paint = og_render::StandardMaterial::car_paint();
        m.clearcoat = paint.clearcoat;
        m.clearcoatRoughness = paint.clearcoatRoughness;
        m.metalness = paint.metalness;
        m.roughness = paint.roughness;
    }
    set!(carPaint, num("carPaint", t.car_paint));
    set!(color, rgb("color", &t.color));
    set!(map, tex("map", t.map)?);
    set!(metalness, num("metalness", t.metalness));
    set!(metalnessMap, tex("metalnessMap", t.metalness_map)?);
    set!(roughness, num("roughness", t.roughness));
    set!(roughnessMap, tex("roughnessMap", t.roughness_map)?);
    set!(normalMap, tex("normalMap", t.normal_map)?);
    set!(
        detailNormalMap,
        tex("detailNormalMap", t.detail_normal_map)?
    );
    set!(
        detailNormalScale,
        num("detailNormalScale", t.detail_normal_scale)
    );
    set!(detailRepeat, num("detailRepeat", t.detail_repeat));
    set!(heightMap, tex("heightMap", t.height_map)?);
    set!(heightScale, num("heightScale", t.height_scale));
    set!(heightRepeat, num("heightRepeat", t.height_repeat));
    set!(aoMap, tex("aoMap", t.ao_map)?);
    set!(emissive, rgb("emissive", &t.emissive));
    set!(
        emissiveIntensity,
        num("emissiveIntensity", t.emissive_intensity)
    );
    set!(emissiveMap, tex("emissiveMap", t.emissive_map)?);
    set!(opacity, num("opacity", t.opacity));
    set!(transparent, flag("transparent", t.transparent));
    set!(alphaTest, num("alphaTest", t.alpha_test));
    set!(side, given("side").then_some(t.side as u32));
    set!(flatShading, flag("flatShading", t.flat_shading));
    set!(wireframe, flag("wireframe", t.wireframe));
    set!(
        alphaToCoverage,
        flag("alphaToCoverage", t.alpha_to_coverage)
    );
    set!(paintDetail, num("paintDetail", t.paint_detail));
    set!(weathering, num("weathering", t.weathering));
    set!(seamWidth, num("seamWidth", t.seam_width));
    set!(seamStrength, num("seamStrength", t.seam_strength));
    set!(snow, num("snow", t.snow));
    set!(grime, num("grime", t.grime));
    set!(grimeColor, rgb("grimeColor", &t.grime_color));
    set!(grimeHeight, num("grimeHeight", t.grime_height));
    set!(stains, num("stains", t.stains));
    set!(scuffs, num("scuffs", t.scuffs));
    set!(stochastic, num("stochastic", t.stochastic));
    set!(wireframeAngle, num("wireframeAngle", t.wireframe_angle));
    set!(wireframeColor, rgb("wireframeColor", &t.wireframe_color));
    // Patch within foliage too: only the members it names.
    let foliage = |k: &str| {
        material_field(desc, "foliage")
            .and_then(|v| material_field(v, k))
            .is_some_and(|v| !matches!(v, wire::WireValue::Null))
    };
    if foliage("translucency") {
        m.foliage = t.foliage.translucency;
    }
    if foliage("thicknessFromRoughness") {
        m.thicknessFromRoughness = u32::from(t.foliage.thickness_from_roughness);
    }
    set!(envMapIntensity, num("envMapIntensity", t.env_map_intensity));
    set!(normalScale, vec2("normalScale", t.normal_scale));
    set!(aoMapIntensity, num("aoMapIntensity", t.ao_map_intensity));
    set!(unlit, flag("unlit", t.unlit));
    set!(styled, flag("styled", t.styled));
    set!(toon, flag("toon", t.toon));
    set!(gradientMap, tex("gradientMap", t.gradient_map)?);
    set!(rimColor, rgb("rimColor", &t.rim_color));
    set!(rimIntensity, num("rimIntensity", t.rim_intensity));
    set!(rimPower, num("rimPower", t.rim_power));
    set!(flashColor, rgb("flashColor", &t.flash_color));
    set!(flash, num("flash", t.flash));
    set!(dissolve, num("dissolve", t.dissolve));
    set!(dissolveMap, tex("dissolveMap", t.dissolve_map)?);
    set!(dissolveRepeat, num("dissolveRepeat", t.dissolve_repeat));
    set!(
        dissolveEdgeColor,
        rgb("dissolveEdgeColor", &t.dissolve_edge_color)
    );
    set!(
        dissolveEdgeWidth,
        num("dissolveEdgeWidth", t.dissolve_edge_width)
    );
    set!(dissolveScale, num("dissolveScale", t.dissolve_scale));
    set!(outlineColor, rgb("outlineColor", &t.outline_color));
    set!(outlineWidth, num("outlineWidth", t.outline_width));
    set!(clearcoat, num("clearcoat", t.clearcoat));
    set!(
        clearcoatRoughness,
        num("clearcoatRoughness", t.clearcoat_roughness)
    );
    set!(clearcoatMap, tex("clearcoatMap", t.clearcoat_map)?);
    set!(
        clearcoatRoughnessMap,
        tex("clearcoatRoughnessMap", t.clearcoat_roughness_map)?
    );
    set!(
        clearcoatNormalMap,
        tex("clearcoatNormalMap", t.clearcoat_normal_map)?
    );
    set!(
        clearcoatNormalScale,
        vec2("clearcoatNormalScale", t.clearcoat_normal_scale)
    );
    set!(sheen, num("sheen", t.sheen));
    set!(sheenColor, rgb("sheenColor", &t.sheen_color));
    set!(sheenRoughness, num("sheenRoughness", t.sheen_roughness));
    set!(sheenColorMap, tex("sheenColorMap", t.sheen_color_map)?);
    set!(
        sheenRoughnessMap,
        tex("sheenRoughnessMap", t.sheen_roughness_map)?
    );
    set!(transmission, num("transmission", t.transmission));
    set!(transmissionMap, tex("transmissionMap", t.transmission_map)?);
    set!(thickness, num("thickness", t.thickness));
    set!(thicknessMap, tex("thicknessMap", t.thickness_map)?);
    set!(
        attenuationDistance,
        num("attenuationDistance", t.attenuation_distance)
    );
    set!(
        attenuationColor,
        rgb("attenuationColor", &t.attenuation_color)
    );
    set!(ior, num("ior", t.ior));
    set!(
        specularIntensity,
        num("specularIntensity", t.specular_intensity)
    );
    set!(specularColor, rgb("specularColor", &t.specular_color));
    set!(dispersion, num("dispersion", t.dispersion));
    set!(iridescence, num("iridescence", t.iridescence));
    set!(iridescenceIOR, num("iridescenceIOR", t.iridescence_ior));
    set!(
        iridescenceThicknessRange,
        vec2("iridescenceThicknessRange", t.iridescence_thickness_range)
    );
    set!(iridescenceMap, tex("iridescenceMap", t.iridescence_map)?);
    set!(
        iridescenceThicknessMap,
        tex("iridescenceThicknessMap", t.iridescence_thickness_map)?
    );
    set!(anisotropy, num("anisotropy", t.anisotropy));
    set!(
        anisotropyRotation,
        num("anisotropyRotation", t.anisotropy_rotation)
    );
    set!(anisotropyMap, tex("anisotropyMap", t.anisotropy_map)?);
    set!(subsurface, num("subsurface", t.subsurface));
    set!(
        subsurfaceRadius,
        given("subsurfaceRadius").then_some(t.subsurface_radius)
    );
    set!(hair, num("hair", t.hair));
    set!(irisRadius, num("irisRadius", t.iris_radius));
    set!(irisDepth, num("irisDepth", t.iris_depth));
    set!(minWidth, num("minWidth", t.min_width));
    // Each slot's uv transform (KHR_texture_transform, three.js Texture.offset/repeat/rotation).
    set!(mapOffset, vec2("mapOffset", t.map_offset));
    set!(mapRepeat, vec2("mapRepeat", t.map_repeat));
    set!(mapRotation, num("mapRotation", t.map_rotation));
    set!(
        metalnessMapOffset,
        vec2("metalnessMapOffset", t.metalness_map_offset)
    );
    set!(
        metalnessMapRepeat,
        vec2("metalnessMapRepeat", t.metalness_map_repeat)
    );
    set!(
        metalnessMapRotation,
        num("metalnessMapRotation", t.metalness_map_rotation)
    );
    set!(
        normalMapOffset,
        vec2("normalMapOffset", t.normal_map_offset)
    );
    set!(
        normalMapRepeat,
        vec2("normalMapRepeat", t.normal_map_repeat)
    );
    set!(
        normalMapRotation,
        num("normalMapRotation", t.normal_map_rotation)
    );
    set!(
        emissiveMapOffset,
        vec2("emissiveMapOffset", t.emissive_map_offset)
    );
    set!(
        emissiveMapRepeat,
        vec2("emissiveMapRepeat", t.emissive_map_repeat)
    );
    set!(
        emissiveMapRotation,
        num("emissiveMapRotation", t.emissive_map_rotation)
    );
    set!(aoMapOffset, vec2("aoMapOffset", t.ao_map_offset));
    set!(aoMapRepeat, vec2("aoMapRepeat", t.ao_map_repeat));
    set!(aoMapRotation, num("aoMapRotation", t.ao_map_rotation));
    // A texture-array field the desc names: null clears it (slot 0).
    let array = |k: &str, h: Option<u64>| -> Result<Option<u32>, String> {
        match (material_field(desc, k).is_some(), h) {
            (false, _) => Ok(None),
            (true, None) => Ok(Some(0)),
            (true, Some(a)) => {
                let loaded = index_of(a as f64)
                    .and_then(|i| arrays.get(i))
                    .ok_or_else(|| format!("{k}: texture array {a} is not loaded in this world"))?;
                let h = loaded.handle.ok_or_else(|| {
                    format!(
                        "{k}: {}'s streaming group is not resident (the array loads with it)",
                        loaded.id
                    )
                })?;
                Ok(Some(h.slot()))
            }
        }
    };
    set!(mapArray, array("mapArray", t.map_array)?);
    set!(mapLayer, given("mapLayer").then_some(t.map_layer));
    set!(normalMapArray, array("normalMapArray", t.normal_map_array)?);
    set!(
        normalMapLayer,
        given("normalMapLayer").then_some(t.normal_map_layer)
    );
    Ok(m)
}

fn normal_map_srgb_warning(
    call: &str,
    field: &str,
    id: &str,
    blob_srgb: Option<bool>,
    in_stream_group: bool,
    scene_is_srgb: bool,
) -> Option<String> {
    let srgb = match blob_srgb {
        Some(v) => v,
        None if in_stream_group => false,
        None => scene_is_srgb,
    };
    srgb.then(|| {
        format!(
            "{call}: {field} '{id}' is cooked as a colour texture (sRGB), so its normals are read wrong and the surface is lit wrong; set `usage: \"normal\"` in `file.import({{ kind: \"texture\", ... }})` and cook again"
        )
    })
}

/// A warning in the engine log for each normal map the desc names that is a
/// cooked colour texture: it is decoded as sRGB, so the normals read from
/// it are bent and the surface is lit wrong, with nothing else to say why.
/// Once a texture.
fn warn_color_normal_maps(
    eng: &Engine,
    rs: &mut crate::present::extract::RenderState,
    call: &str,
    desc: &wire::StandardMaterialDesc,
) {
    for (field, texture) in [
        ("normalMap", desc.normal_map),
        ("clearcoatNormalMap", desc.clearcoat_normal_map),
    ] {
        let Some(handle) = texture
            .map(|t| t as f64)
            .and_then(index_of)
            .and_then(|i| rs.textures.get(i).copied())
        else {
            continue;
        };
        // A cooked texture holding its own texels (not a streaming group's
        // stand-in, which is sRGB whatever the texture is).
        let Some(id) = rs.decoded.ids.get(&handle) else {
            continue;
        };
        // Judged by what the cook wrote, not by the scene texture: one the
        // host is still transcoding or whose streaming group is not yet
        // resident is drawn as the 1x1 sRGB placeholder.
        let blob_srgb =
            (eng.assets.borrow().texture_facts(id, None).ok()).map(|t| t.meta.color_space == 0);
        let in_stream_group = blob_srgb.is_none() && eng.assets.borrow().group_of(id).is_some();
        let scene = crate::present::extract::inputs(&rs.scene, &rs.backend, &rs.pending_frame);
        let scene_is_srgb = scene.texture_color_space(handle) == Some(og_render::ColorSpace::Srgb);
        let Some(text) =
            normal_map_srgb_warning(call, field, id, blob_srgb, in_stream_group, scene_is_srgb)
        else {
            continue;
        };
        if !rs.decoded.color_normals.insert(handle) {
            continue;
        }
        eng.state.borrow_mut().log.push(json!({
            "tick": og_ecs::last_tick(), "warning": true, "text": text,
        }));
    }
}

/// Material handles are the render state's material index with generation 1.
pub(crate) fn material_handle(index: usize) -> u64 {
    assets::handle(index)
}

// A recreated image has a new slot. Compare the material by what made
// its maps, retaining the exact values of the other material parameters.
pub(crate) fn material_identity(assets: &assets::Assets, mut desc: wire::WireValue) -> Vec<u8> {
    use wire::WireValue;
    if let WireValue::Object(fields) = &mut desc {
        for (key, value) in fields {
            let column = match key.as_str() {
                "mapArray" | "normalMapArray" => "TextureArray",
                k if k == "map" || k.ends_with("Map") => "Texture",
                _ => continue,
            };
            if let WireValue::Number(h) = value
                && let Some(names) = assets.made.get(&(*h as u64))
                && let Some((_, name)) = names.iter().find(|(c, _)| *c == column)
            {
                *value = WireValue::String(name.clone());
            }
        }
    }
    wire::encode_value(&desc)
}

const MATERIAL: assets::numbers::Kind = assets::numbers::Kind::Material;

pub fn og_render_standard_material(world: u32, desc: Option<&[u8]>) -> Result<u64, String> {
    (|| {
        let eng = engine(world)?;
        let d: wire::StandardMaterialDesc = wire::decode(desc, "desc")?;
        let raw: wire::WireValue = wire::decode(desc, "desc")?;
        // three.js MeshStandardMaterial defaults: white, metalness 0, roughness 1.
        let m = {
            let rs = eng.render.borrow_detached();
            let standard = og_render::StandardMaterial::default();
            material(standard, &d, &raw, &rs.textures, &rs.texture_arrays)?
        };
        let identity = material_identity(&eng.assets.borrow(), raw);
        let name = assets::Assets::made_name("og.render.standardMaterial", &[&identity]);
        let number = match assets::numbers::place(&eng, MATERIAL, &name)? {
            assets::numbers::Place::Held(i) => return Ok(material_handle(i)),
            assets::numbers::Place::New(number) => number,
        };
        let mut rs = eng.render.try_borrow_inputs().expect("render state");
        warn_color_normal_maps(&eng, &mut rs, "og.render.standardMaterial", &d);
        let index = if rs.pending_frame.is_some() {
            let index = number.unwrap_or_else(|| {
                rs.deferred_materials
                    .iter()
                    .rev()
                    .find(|(i, _)| *i < assets::TICKS)
                    .map_or_else(|| rs.materials.next(), |(i, _)| i + 1)
            });
            rs.deferred_materials.push((index, m));
            index
        } else {
            let h = rs.scene.add_standard_material(m);
            rs.materials.put(number, h)
        };
        let handle = material_handle(index);
        eng.assets.borrow_mut().made_as("Material", handle, name);
        Ok(handle)
    })()
}

/// `og.render.destroyMaterial`: frees a material og.render.standardMaterial
/// or og.render.shaderMaterial made, with the renderer's bind groups.
pub fn og_render_destroy_material(world: u32, material: f64) -> Result<(), String> {
    let eng = engine(world)?;
    let h = material as u64;
    let made = eng
        .assets
        .borrow()
        .made
        .get(&h)
        .is_some_and(|names| names.iter().any(|(c, _)| *c == "Material"));
    let live = index_of(material).is_some_and(|i| {
        let rs = eng.render.borrow();
        made && (rs.materials.get(i)).is_some_and(|m| rs.scene.contains_material(*m))
    });
    if !live {
        return Err(format!(
            "{material} is not a material made at run time (or it was destroyed); a loaded model's go with its bundle (og.load.release)"
        ));
    }
    let index = index_of(material).expect("a live material's");
    refuse_material(&eng, index)?;
    if !assets::numbers::later(&eng, "og.render.destroyMaterial", MATERIAL, index)? {
        free_material(&eng, index);
    }
    Ok(())
}

/// Refuses while a record names material `index`.
pub(crate) fn refuse_material(eng: &Engine, index: usize) -> Result<(), String> {
    crate::world::assets::refuse_named(
        eng,
        "og.render.destroyMaterial",
        "material",
        &["Material"],
        &[material_handle(index)],
    )
}

/// Frees a material a game made.
pub(crate) fn free_material(eng: &Engine, index: usize) {
    let mut rs = eng.render.borrow_mut();
    let m = rs.materials[index];
    rs.scene.remove_material(m);
}

pub fn og_render_update_material(
    world: u32,
    handle: f64,
    desc: Option<&[u8]>,
) -> Result<(), String> {
    (|| {
        let eng = engine(world)?;
        let d: wire::StandardMaterialDesc = wire::decode(desc, "desc")?;
        let raw: wire::WireValue = wire::decode(desc, "desc")?;
        let mut rs = eng.render.borrow_mut();
        let h = index_of(handle)
            .and_then(|i| rs.materials.get(i).copied())
            .filter(|m| rs.scene.contains_material(*m))
            .ok_or_else(|| format!("material {handle} is not alive"))?;
        let current = *rs
            .scene
            .standard_material(h)
            .ok_or("material is not alive")?;
        let m = material(current, &d, &raw, &rs.textures, &rs.texture_arrays)?;
        warn_color_normal_maps(&eng, &mut rs, "og.render.updateMaterial", &d);
        rs.scene.set_standard_material(h, m);
        assets::numbers::changed(&eng, index_of(handle).expect("a live material's"));
        Ok(())
    })()
}

/// Hard determinism guard for `og.render.capabilities()`: GPU/viewport state
/// depends on the host adapter and must never feed back into simulation ticks.
pub fn check_render_capabilities_sim_guard(in_sim_tick: bool) -> og_core::Result<()> {
    if in_sim_tick {
        return Err(og_core::Error::with_code(
            og_core::ErrorCode::DeterminismViolation,
            "og.render.capabilities() reads host GPU/viewport state and must not feed back into a simulation tick",
        ));
    }
    Ok(())
}

pub fn og_render_capabilities(world: u32) -> wire::RenderCapabilities {
    let deterministic_default = || wire::RenderCapabilities {
        backend: wire::RenderBackend::None,
        tier: wire::RenderTier::Full,
        antialias: wire::Antialias::Off,
        volumetric_fog: wire::VolumetricFog::Raymarch,
        transparency: wire::Transparency::Weighted,
        world3d: true,
        exr_decode: crate::world::uncooked::EXR_DECODE,
        ..Default::default()
    };
    if let Err(err) = check_render_capabilities_sim_guard(crate::engine::running(world).is_some()) {
        if let Ok(eng) = engine(world) {
            eng.state.borrow_mut().warnings.push(err.to_string());
        }
        return deterministic_default();
    }
    let caps = engine(world).ok().and_then(|eng| {
        let rs = eng.render.borrow();
        rs.backend.as_ref().map(|b| {
            let tier = b.tier();
            let (w, h) = b.size();
            let info = b.info();
            let mut result = wire::RenderCapabilities {
                backend: wire::RenderBackend::parse(&tier)
                    .expect("renderer backend has an IDL variant"),
                tier: wire::RenderTier::parse(
                    info.as_ref()
                        .map_or(og_render::Tier::Full, |i| i.tier)
                        .name(),
                )
                .expect("renderer tier has an IDL variant"),
                caps: render_caps(info.as_ref().map_or(og_render::Caps::FULL, |i| i.caps)),
                compute: info
                    .as_ref()
                    .is_none_or(|i| i.caps.contains(og_render::Caps::COMPUTE)),
                antialias: wire::Antialias::parse(&b.antialias())
                    .expect("renderer antialias has an IDL variant"),
                hdr_supported: info.as_ref().is_some_and(|i| i.hdr_supported),
                hdr: info.as_ref().is_some_and(|i| i.hdr),
                wide_gamut: info.as_ref().is_some_and(|i| i.wide_gamut),
                max_lights: og_render::MAX_LIGHTS as u32,
                max_shadowed_lights: info.as_ref().map_or(0, |i| i.shadowed_lights),
                max_msaa_samples: info.as_ref().map_or(0, |i| i.msaa_samples),
                width: w,
                height: h,
                stylise: og_render::STYLISE_DRAWN
                    .iter()
                    .map(|s| (*s).to_string())
                    .collect(),
                ssr: true,
                reflection_probes: info.as_ref().map_or(0, |i| i.reflection_probes),
                render_target_depth: false,
                max_render_target_size: 0,
                max_custom_posts: 0,
                volumetric_fog: match info.as_ref().map(|i| i.volumetric) {
                    Some(og_render::VolumetricMethod::Froxel) | None => wire::VolumetricFog::Froxel,
                    Some(og_render::VolumetricMethod::Raymarch) => wire::VolumetricFog::Raymarch,
                },
                volumetric_lights: info
                    .as_ref()
                    .map_or(og_render::MAX_CLUSTER_LIGHTS as u32, |i| {
                        i.volumetric_lights
                    }),
                max_light_cookies: og_render::MAX_COOKIE_LAYERS as u32,
                gpu_timestamps: b.gpu_timing_absent().is_none(),
                sprite_anisotropy: info.as_ref().map_or(0, |i| u32::from(i.sprite_anisotropy)),
                planar_reflections: info.as_ref().map_or(0, |i| i.planar_reflections),
                without: info.as_ref().map_or_else(Vec::new, |i| {
                    i.without
                        .names()
                        .into_iter()
                        .map(|name| {
                            wire::LitFeature::parse(name).expect("lit feature has an IDL variant")
                        })
                        .collect()
                }),
                upscalers: crate::present::extract::upscalers(
                    info.as_ref().map_or(og_render::Caps::FULL, |i| i.caps),
                )
                .iter()
                .map(|s| (*s).to_string())
                .collect(),
                transparency: wire::Transparency::parse(
                    info.as_ref()
                        .map_or("weighted", |i| crate::transparency_name(i.transparency)),
                )
                .expect("transparency has an IDL variant"),
                gpu_crowds: info.as_ref().is_some_and(|i| i.gpu_crowds),
                visual_simulation: info.as_ref().is_some_and(|i| i.visual_simulation),
                world3d: true,
                exr_decode: crate::world::uncooked::EXR_DECODE,
                visibility_buffer: info.is_some() && b.visibility_buffer_refused().is_none(),
                visibility_buffer_refused: b.visibility_buffer_refused(),
            };
            super::views::capabilities(&rs, &mut result);
            result
        })
    });
    caps.unwrap_or_else(|| wire::RenderCapabilities {
        backend: wire::RenderBackend::None,
        tier: wire::RenderTier::Full,
        antialias: wire::Antialias::Off,
        volumetric_fog: wire::VolumetricFog::Raymarch,
        transparency: wire::Transparency::Weighted,
        world3d: true,
        exr_decode: crate::world::uncooked::EXR_DECODE,
        ..Default::default()
    })
}

/// The IDL's `RenderCaps`: each of `Caps`'s names, and whether `caps` has it
/// (but for `TERRAIN_COMPUTE`, which is the renderer's own affair: a frame's
/// `absentPasses` names the terrain's pass where it is lacking).
fn render_caps(caps: og_render::Caps) -> wire::RenderCaps {
    use og_render::Caps;
    wire::RenderCaps {
        compute: caps.contains(Caps::COMPUTE),
        mrt: caps.contains(Caps::MRT),
        async_pipelines: caps.contains(Caps::ASYNC_PIPELINES),
        timestamps: caps.contains(Caps::TIMESTAMPS),
        indirect: caps.contains(Caps::INDIRECT),
        indirect_first_instance: caps.contains(Caps::INDIRECT_FIRST_INSTANCE),
        fragment_storage: caps.contains(Caps::FRAGMENT_STORAGE),
        vertex_storage: caps.contains(Caps::VERTEX_STORAGE),
        independent_blend: caps.contains(Caps::INDEPENDENT_BLEND),
        rg32_storage: caps.contains(Caps::RG32_STORAGE),
        rg32_renderable: caps.contains(Caps::RG32_RENDERABLE),
        high_binding_slots: caps.contains(Caps::HIGH_BINDING_SLOTS),
        rg11b10_renderable: caps.contains(Caps::RG11B10_RENDERABLE),
        depth_clip_control: caps.contains(Caps::DEPTH_CLIP_CONTROL),
        shader_f16: caps.contains(Caps::SHADER_F16),
        subgroup: caps.contains(Caps::SUBGROUP),
        multi_draw_indirect_count: caps.contains(Caps::MULTI_DRAW_INDIRECT_COUNT),
        bindless_textures: caps.contains(Caps::BINDLESS_TEXTURES),
    }
}

/// `og.render.snap`: `entity` drawn at its tick until the next tick
/// (`super::interpolate`).
pub fn og_render_snap(world: u32, entity: f64) -> Result<(), String> {
    (|| {
        let eng = engine(world)?;
        let (e, tick) = match running(world) {
            Some(f) => {
                // SAFETY: the frame is published while its system runs.
                let ctx = unsafe { f.ctx() };
                let e = live(&eng, "render.snap", entity, |e| Ok(ctx.is_alive(e)))?;
                (e, ctx.time().tick)
            }
            None => {
                let w = eng.world_ref()?;
                let e = live(&eng, "render.snap", entity, |e| Ok(w.is_alive(e)))?;
                (e, w.time().tick)
            }
        };
        eng.render
            .borrow_mut_detached()
            .interp
            .snap(e.to_bits(), tick);
        Ok(())
    })()
}

/// `og.render.reveal`.
pub fn og_render_reveal(world: u32, entity: f64, seconds: f32) -> Result<(), String> {
    (|| {
        if !seconds.is_finite() || seconds < 0.0 {
            return Err(format!(
                "render.reveal: seconds must be 0 or more, got {seconds}"
            ));
        }
        let eng = engine(world)?;
        let e = match running(world) {
            Some(f) => {
                // SAFETY: the frame is published while its system runs.
                let ctx = unsafe { f.ctx() };
                live(&eng, "render.reveal", entity, |e| Ok(ctx.is_alive(e)))?
            }
            None => {
                let w = eng.world_ref()?;
                live(&eng, "render.reveal", entity, |e| Ok(w.is_alive(e)))?
            }
        };
        eng.render.borrow_mut().reveal.set(e.to_bits(), seconds);
        Ok(())
    })()
}

/// `og.render.snapCamera`.
pub fn og_render_snap_camera(world: u32) {
    if let Ok(eng) = engine(world) {
        let tick = match running(world) {
            // SAFETY: the frame is published while its system runs.
            Some(f) => unsafe { f.ctx() }.time().tick,
            None => eng.world_ref().map_or(0, |w| w.time().tick),
        };
        eng.render.borrow_mut_detached().interp.snap_camera(tick);
    }
}

pub fn og_render_text(world: u32, desc: Option<&[u8]>) -> Result<(), String> {
    (|| {
        let eng = engine(world)?;
        let d: wire::TextDesc = wire::decode(desc, "desc")?;
        let Some(font) = d.font else {
            return Ok(());
        };
        let fi = index_of(font as f64).ok_or_else(|| format!("{font} is not a font handle"))?;
        let name = eng.assets.borrow().fonts.get(fi).map(|f| f.id.clone());
        if name.is_none() {
            return Err(format!("font {font} is not alive"));
        }
        let tick = og_world_get_tick(world) as u64;
        let mut rs = eng.render.borrow_mut();
        new_frame(&mut rs, tick);
        let text = d.text;
        // Its missing glyphs warned of now, on the CPU, renderer or not.
        let missing = crate::present::faces::lacking(&mut rs, &text);
        drop(rs);
        crate::present::faces::warn_missing(&eng, tick, name.as_deref(), &missing);
        let mut rs = eng.render.borrow_mut();
        let size = d.size;
        let (facing, rotation) = facing_of(d.facing, d.rotation);
        let position = d.position;
        let color = [d.color.r, d.color.g, d.color.b, d.opacity];
        let layer = d.layer;
        let screen = d.screen;
        let clip = d.clip;
        let outline = d.outline.clamp(0.0, 1.0);
        let oc = &d.outline_color;
        let outline_color = [oc.r, oc.g, oc.b, color[3]];
        let shift = match d.align {
            wire::TextAlign::Start => 0.0,
            wire::TextAlign::Center => 0.5,
            wire::TextAlign::End => 1.0,
        };
        let family = crate::present::faces::family_of(&eng, &mut rs.ui_faces, fi)
            .ok_or_else(|| format!("font {font} ships no file to lay text out from"))?;
        rs.texts.push(super::extract::QueuedText {
            family,
            text,
            position,
            size,
            rotation,
            color,
            layer,
            screen,
            clip,
            outline,
            outline_color,
            facing,
            align: shift,
        });
        Ok(())
    })()
}

/// A generated geometry's name: its vertices and indices, whichever call
/// built them.
fn geometry_name(mesh: &og_render::MeshData) -> String {
    assets::Assets::made_name(
        "og.render geometry",
        &[
            og_core::bytemuck::cast_slice(&mesh.vertices),
            og_core::bytemuck::cast_slice(&mesh.indices),
        ],
    )
}

/// The place of the geometry a call makes ([`numbers::place`]): its mesh
/// and what else (`style`) it is made with.
///
/// [`numbers::place`]: assets::numbers::place
pub(crate) fn place_geometry(
    world: u32,
    mesh: &og_render::MeshData,
    style: &str,
) -> Result<assets::numbers::Place, String> {
    let eng = engine(world)?;
    let name = format!("{} {style}", geometry_name(mesh));
    assets::numbers::place(&eng, assets::numbers::Kind::Geometry, &name)
}

/// Makes a geometry with nothing but its mesh and `physics`.
fn shape(world: u32, mesh: og_render::MeshData, physics: bool) -> Result<u64, String> {
    match place_geometry(world, &mesh, if physics { "physics" } else { "" })? {
        assets::numbers::Place::Held(i) => Ok(assets::handle(i)),
        assets::numbers::Place::New(number) => add_geometry(world, mesh, physics, number),
    }
}

/// Adds a generated geometry; `physics` also registers it as a physics mesh
/// under its handle.
pub(crate) fn add_geometry(
    world: u32,
    mesh: og_render::MeshData,
    physics: bool,
    number: Option<usize>,
) -> Result<u64, String> {
    let eng = engine(world)?;
    let name = geometry_name(&mesh);
    let shape = physics.then(|| super::modules::mesh_of(&mesh));
    let handle = {
        let mut rs = eng.render.borrow_mut();
        let h = rs.scene.add_mesh(mesh);
        assets::handle(rs.geometries.put(number, h))
    };
    eng.assets.borrow_mut().made_as("Geometry", handle, name);
    if let Some(shape) = shape {
        super::modules::note_mesh(&eng, handle, shape)?;
    }
    Ok(handle)
}

/// A geometry desc's `uvRepeat` applied (og_render::shapes::repeat_uv).
pub(crate) fn uv_repeat(r: glam::Vec2, mesh: &mut og_render::MeshData) -> Result<(), String> {
    for (k, v) in [("x", r.x), ("y", r.y)] {
        if !v.is_finite() {
            return Err(format!("uvRepeat.{k} must be finite, got {v}"));
        }
    }
    og_render::shapes::repeat_uv(mesh, r);
    Ok(())
}

/// A geometry desc's size field `v`, checked.
fn size_of(key: &str, v: f32) -> Result<f32, String> {
    if !(v.is_finite() && v >= 0.0) {
        return Err(format!("{key} must be finite and at least 0, got {v}"));
    }
    Ok(v)
}

pub fn og_render_box_geometry(world: u32, desc: Option<&[u8]>) -> Result<u64, String> {
    (|| {
        let d: wire::BoxGeometryDesc = wire::decode(desc, "desc")?;
        let size = glam::Vec3::new(
            size_of("width", d.width)?,
            size_of("height", d.height)?,
            size_of("depth", d.depth)?,
        );
        let mut mesh = og_render::shapes::cuboid(size);
        og_render::shapes::tile_cuboid(&mut mesh, size, size_of("tile", d.tile)?);
        uv_repeat(d.uv_repeat, &mut mesh)?;
        shape(world, mesh, true)
    })()
}

pub fn og_render_plane_geometry(world: u32, desc: Option<&[u8]>) -> Result<u64, String> {
    (|| {
        let d: wire::PlaneGeometryDesc = wire::decode(desc, "desc")?;
        let mut mesh =
            og_render::shapes::plane_xy(size_of("width", d.width)?, size_of("height", d.height)?);
        uv_repeat(d.uv_repeat, &mut mesh)?;
        shape(world, mesh, true)
    })()
}

pub fn og_render_sphere_geometry(world: u32, desc: Option<&[u8]>) -> Result<u64, String> {
    (|| {
        let d: wire::SphereGeometryDesc = wire::decode(desc, "desc")?;
        let radius = size_of("radius", d.radius)?;
        let seg = d.width_segments.clamp(3, 512);
        let rings = d.height_segments.clamp(2, 512);
        let mut mesh = og_render::shapes::sphere(seg, rings);
        for v in &mut mesh.vertices {
            for c in &mut v.position {
                *c *= radius * 2.0;
            }
        }
        uv_repeat(d.uv_repeat, &mut mesh)?;
        shape(world, mesh, false)
    })()
}

/// Starts the queued draws of a new tick.
fn new_frame(rs: &mut super::extract::RenderState, tick: u64) {
    if rs.texts_tick != tick {
        rs.texts.clear();
        rs.fx.sprites.clear();
        rs.fx.ribbons.clear();
        rs.texts_tick = tick;
    }
}

pub fn og_render_sprite(world: u32, desc: Option<&[u8]>) -> Result<(), String> {
    (|| {
        let eng = engine(world)?;
        let d: wire::SpriteDesc = wire::decode(desc, "desc")?;
        let tick = og_world_get_tick(world) as u64;
        // The queue and handles stay on the tick thread. Only a sliced
        // standalone texture needs the scene owned by the render worker.
        let mut rs = if d.slice.is_some() && d.array.is_none() && d.texture.is_some() {
            eng.render.borrow_mut()
        } else {
            eng.render.borrow_mut_detached()
        };
        let texture = match d.texture {
            None => None,
            Some(t) => Some(
                index_of(t as f64)
                    .and_then(|i| rs.textures.get(i).copied())
                    .ok_or_else(|| format!("texture {t} is not alive"))?,
            ),
        };
        // A layer of a texture array in place of the texture (world or screen).
        let array = match d.array {
            None => None,
            Some(a) => {
                let loaded = index_of(a as f64)
                    .and_then(|i| rs.texture_arrays.get(i))
                    .ok_or_else(|| format!("texture array {a} is not loaded in this world"))?;
                let handle = loaded.handle.ok_or_else(|| {
                    format!(
                        "{}: its streaming group is not resident (the array loads with it)",
                        loaded.id
                    )
                })?;
                let layer = d.array_layer;
                if layer >= loaded.layers {
                    return Err(format!(
                        "arrayLayer {layer}: {} has layers 0 to {}",
                        loaded.id,
                        loaded.layers - 1
                    ));
                }
                Some((handle, layer, loaded.size))
            }
        };
        let uv = d.uv.unwrap_or([0.0, 0.0, 1.0, 1.0]);
        let c = &d.color;
        new_frame(&mut rs, tick);
        let fc = &d.flash_color;
        let flash = [fc.r, fc.g, fc.b, d.flash.clamp(0.0, 1.0)];
        let (facing, rotation) = match d.screen {
            true => (og_render::SpriteFacing::None, d.rotation),
            false => facing_of(d.facing, d.rotation),
        };
        let sprite = og_render::Sprite {
            texture,
            position: d.position,
            size: glam::Vec2::new(d.width, d.height),
            anchor: d.anchor,
            rotation,
            color: [c.r, c.g, c.b, d.opacity],
            uv_rect: uv,
            layer: d.layer,
            clip: None,
        };
        // Flips swap the region's edges; a nine-slice becomes its pieces.
        let mut sprite = sprite;
        if d.flip_x {
            sprite.uv_rect.swap(0, 2);
        }
        if d.flip_y {
            sprite.uv_rect.swap(1, 3);
        }
        let screen = d.screen;
        let order = if d.sort_y {
            if screen {
                sprite.position.y
            } else {
                -sprite.position.y
            }
        } else {
            0.0
        };
        let sliced = d.slice.and_then(|slice| {
            let size = match array {
                Some((.., size)) => size,
                None => {
                    let handle = texture?;
                    rs.scene.texture_size(handle)?
                }
            };
            Some(og_render::nine_slice(&sprite, slice, size, d.slice_scale))
        });
        let pieces = sliced.as_deref().unwrap_or(std::slice::from_ref(&sprite));
        // A faced nine-slice turns as one panel about the sprite's anchor.
        let one_panel = facing != og_render::SpriteFacing::None && pieces.len() > 1;
        for (i, &piece) in pieces.iter().enumerate() {
            rs.fx.sprites.push(super::fx::QueuedSprite {
                sprite: if one_panel {
                    piece.anchored_at(sprite.position)
                } else {
                    piece
                },
                flash,
                glow: d.glow.max(0.0),
                additive: d.blend == wire::Blend::Additive,
                cast_shadow: i == 0 && d.cast_shadow,
                screen,
                clip: d.clip,
                order,
                array: array.map(|(h, layer, _)| (h, layer)),
                drop_shadow: d.drop_shadow.clamp(0.0, 1.0),
                drop_shadow_height: d.drop_shadow_height,
                tone_mapped: d.tone_mapped,
                facing,
            });
        }
        Ok(())
    })()
}

/// How a desc turned by `rotation` in the xy plane stands, and the turn left
/// to it: one along a direction runs along that turn.
fn facing_of(facing: wire::SpriteFacing, rotation: f32) -> (og_render::SpriteFacing, f32) {
    let (sin, cos) = og_core::math::sin_cos(rotation);
    let x = glam::Vec3::new(cos, sin, 0.0);
    match super::feel::facing_named(Some(facing.as_str()), x) {
        along @ og_render::SpriteFacing::Along(_) => (along, 0.0),
        other => (other, rotation),
    }
}

pub fn og_render_ribbon(world: u32, desc: Option<&[u8]>) -> Result<(), String> {
    (|| {
        let eng = engine(world)?;
        let d: wire::RibbonDesc = wire::decode(desc, "desc")?;
        let points: Vec<og_render::RibbonPoint> = d
            .points
            .iter()
            .map(|p| og_render::RibbonPoint {
                axis: glam::Vec3::ZERO,
                position: p.position,
                width: p.width,
                color: [p.color.r, p.color.g, p.color.b, p.opacity],
            })
            .collect();
        if points.len() < 2 {
            return Err(format!(
                "a ribbon needs at least two points, got {}",
                points.len()
            ));
        }
        let tick = og_world_get_tick(world) as u64;
        // The next extraction consumes this queue after joining the worker.
        let mut rs = eng.render.borrow_mut_detached();
        let texture = match d.texture {
            None => None,
            Some(t) => Some(
                index_of(t as f64)
                    .and_then(|i| rs.textures.get(i).copied())
                    .ok_or_else(|| format!("texture {t} is not alive"))?,
            ),
        };
        let effect = match d.effect {
            None | Some(0) => None,
            Some(e) => Some(
                index_of(e as f64)
                    .and_then(|i| rs.effects.handles.get(i).copied())
                    .ok_or_else(|| format!("effect material {e} is not alive"))?,
            ),
        };
        let tile = d.uv_tile;
        new_frame(&mut rs, tick);
        rs.fx.ribbons.push(og_render::Ribbon {
            points,
            texture,
            uv: if tile > 0.0 {
                og_render::RibbonUv::Tile { length: tile }
            } else {
                og_render::RibbonUv::Stretch
            },
            look: crate::present::fx::fx_look(d.look as u64),
            effect,
        });
        Ok(())
    })()
}

pub fn og_render_measure_text(
    world: u32,
    desc: Option<&[u8]>,
) -> Result<crate::host::wire::TextMetrics, String> {
    (|| -> Result<crate::host::wire::TextMetrics, String> {
        let eng = engine(world)?;
        let d: wire::TextMeasureDesc = wire::decode(desc, "desc")?;
        let font = d
            .font
            .ok_or("TextMeasureDesc.font is null: load one with og.load.font")?;
        let fi = index_of(font as f64).ok_or_else(|| format!("{font} is not a font handle"))?;
        if eng.assets.borrow().fonts.get(fi).is_none() {
            return Err(format!("font {font} is not alive"));
        }
        let size = d.size;
        let mut rs = eng.render.borrow_mut();
        let family = crate::present::faces::family_of(&eng, &mut rs.ui_faces, fi)
            .ok_or_else(|| format!("font {font} ships no file to lay text out from"))?;
        // Laid out as og.render.text lays it out.
        let em = og_render::glyphs::FIELD_EM_PX;
        let style = og_text::layout::Style {
            family: &family,
            size: em,
            wrap: false,
            ..Default::default()
        };
        let rs = &mut *rs;
        let layout = &mut rs.text_layout;
        let fonts = &mut rs.ui_faces.collection;
        layout.shape(fonts, &d.text, &style);
        layout.break_at(fonts, &d.text, &style, None);
        let mut lines = 0;
        layout.lines(|_, _| lines += 1);
        Ok(wire::TextMetrics {
            width: layout.width() / em * size,
            height: layout.height() / em * size,
            lines: lines.max(1),
        })
    })()
}

#[cfg(test)]
mod render_cap_guard_tests {
    use super::check_render_capabilities_sim_guard;
    use og_core::ErrorCode;

    #[test]
    fn render_capabilities_guarded_in_sim_tick() {
        assert!(check_render_capabilities_sim_guard(false).is_ok());
        let err = check_render_capabilities_sim_guard(true).unwrap_err();
        assert_eq!(err.code(), ErrorCode::DeterminismViolation);
        assert!(err.reason().contains("og.render.capabilities()"));
    }

    #[test]
    fn normal_map_warning_skips_unloaded_stream_placeholder_and_uses_file_import_wording() {
        use super::normal_map_srgb_warning;
        assert_eq!(
            normal_map_srgb_warning(
                "og.render.standardMaterial",
                "normalMap",
                "courtyard#tex1",
                None,
                true,
                true
            ),
            None
        );
        let msg = normal_map_srgb_warning(
            "og.render.standardMaterial",
            "normalMap",
            "brick_n",
            Some(true),
            false,
            true,
        )
        .expect("expected warning for real sRGB normal map");
        assert!(msg.contains("file.import"));
        assert!(msg.contains("usage: \"normal\""));
        assert!(!msg.contains(".ogt"));
        assert_eq!(
            normal_map_srgb_warning(
                "og.render.standardMaterial",
                "normalMap",
                "brick_n",
                Some(false),
                false,
                false
            ),
            None
        );
    }
}
