use crate::oit::{ARENA_WGSL, OIT_WGSL};
use crate::shader_capability::{Capability, assemble};
use crate::{Shading, skin};

/// What any shader may call, one copy for every module: the integer
/// hashes (hash.wgsl), then pi, the octahedral map, the fullscreen
/// triangle, the view-space point under a pixel and interleaved gradient
/// noise (common.wgsl), the sRGB curve, luminance and Oklab (color.wgsl),
/// value noise (noise.wgsl). [`FRAME_WGSL`] starts with it, and a module without the frame group puts this first.
pub const LIBRARY_WGSL: &str = concat!(
    wgsl!("hash.wgsl"),
    wgsl!("common.wgsl"),
    wgsl!("color.wgsl"),
    wgsl!("noise.wgsl")
);
/// Distances to solids and what joins, cuts and bends them (shapes.wgsl),
/// over [`LIBRARY_WGSL`]'s noise.
/// `swell3` is one octave of it: worked out here, read from a texture in a
/// medium an effect marches through (effect.wgsl).
pub const SHAPES_WGSL: &str = concat!(
    wgsl!("shapes.wgsl"),
    "fn swell3(p: vec3<f32>, seed: u32) -> f32 { return grad_noise3(p, seed); }\n"
);
/// The frame group (frame.wgsl) after the library ([`LIBRARY_WGSL`]), with
/// the physical sky's scattering (sky_scatter.wgsl) and the air it puts
/// between the eye and the scene (aerial.wgsl), what the air, the fog and
/// the water do to a point's light (water_light.wgsl, media.wgsl), the sky of a chosen look
/// (sky_look.wgsl), the irradiance field's buffer and its sampling that
/// `ambient_light` reads (field.rs), the sky's harmonics and the split-sum
/// BRDF table in that buffer (sky_sh.wgsl, brdf_table.wgsl) and what
/// surfaces reflect (reflect.wgsl: the reflection
/// atlas and the probe table).
pub const FRAME_WGSL: &str = concat!(
    wgsl!("hash.wgsl"),
    wgsl!("common.wgsl"),
    wgsl!("color.wgsl"),
    wgsl!("noise.wgsl"),
    wgsl!("frame.wgsl"),
    wgsl!("sky_scatter.wgsl"),
    wgsl!("aerial.wgsl"),
    wgsl!("fog_column.wgsl"),
    wgsl!("water_light.wgsl"),
    wgsl!("media.wgsl"),
    wgsl!("sky_look.wgsl"),
    wgsl!("gi_common.wgsl"),
    wgsl!("gi_sample.wgsl"),
    wgsl!("gi_seen.wgsl"),
    wgsl!("gi_probes.wgsl"),
    wgsl!("sky_sh.wgsl"),
    wgsl!("brdf_table.wgsl"),
    wgsl!("reflect.wgsl")
);
/// The lit shader's vertex stages and lights; the standard fragment
/// shader and the prepass's follow it (`pbr_fs.wgsl`, `pbr_prepass.wgsl`),
/// the physical one replaces both (`physical.wgsl`).
const PBR_WGSL: &str = wgsl!("pbr.wgsl");
/// Projected decals on a surface (decals.wgsl), over the effect group's
/// decal bindings or a module's own ([`Shading::decals`]).
pub const DECALS_WGSL: &str = wgsl!("decals.wgsl");
pub(crate) const MATERIAL_SURFACE_WGSL: &str = wgsl!("material_surface.wgsl");
const PBR_FS_WGSL: &str = wgsl!("pbr_fs.wgsl");
const PBR_PREPASS_WGSL: &str = wgsl!("pbr_prepass.wgsl");
/// The lean entry points plain materials draw through ([`GpuMaterial::lean`]).
const PBR_LEAN_WGSL: &str = wgsl!("pbr_lean.wgsl");
const PHYSICAL_WGSL: &str = wgsl!("physical.wgsl");
const SUBSURFACE_WGSL: &str = wgsl!("subsurface.wgsl");
const HAIR_WGSL: &str = wgsl!("hair.wgsl");
/// How a coat's grids hold their numbers, and how they are read (og-render's
/// `systems::groom::density`): for its compute and the coats' pipelines.
pub const COAT_CODE_WGSL: &str = wgsl!("coat_code.wgsl");
pub const COAT_GRID_WGSL: &str = wgsl!("coat_grid.wgsl");
const COAT_WGSL: &str = wgsl!("coat.wgsl");
const EYE_WGSL: &str = wgsl!("eye.wgsl");
use crate::ibl::SHEEN_WGSL;
/// `instance_matrix`: an instance's transform from its columns in the
/// instance buffers ([`instances::GpuTransform`]); `world_normal`: how it
/// carries a normal; `mul_point`: how the points it moves are projected.
pub const INSTANCE_WGSL: &str = wgsl!("instance.wgsl");
/// The GGX specular lobe (its distribution and visibility), one copy for
/// direct light ([`LIGHTING_WGSL`]), the image-based light's prefilter and
/// BRDF table (og-render's `ibl::ibl_source`) and screen-space reflections.
pub const GGX_WGSL: &str = wgsl!("ggx.wgsl");
/// The sun's shadow (shadow_sun.wgsl) read through the shadow atlas's
/// filters (shadow_filter.wgsl), after the frame group: what a module that
/// lights nothing but needs the sun's visibility takes (the probe GI's
/// trace).
pub const SHADOW_SUN_WGSL: &str = concat!(wgsl!("shadow_filter.wgsl"), wgsl!("shadow_sun.wgsl"));
/// The BRDF and the sun's shadow the lit passes share (pbr, terrain,
/// water), with the vegetation's thin-leaf transmission (foliage_bsdf.wgsl)
/// before them, then the water's caustics on what they light
/// (caustics.wgsl).
pub const LIGHTING_WGSL: &str = concat!(
    wgsl!("ggx.wgsl"),
    wgsl!("shadow_filter.wgsl"),
    wgsl!("shadow_sun.wgsl"),
    wgsl!("foliage_bsdf.wgsl"),
    wgsl!("lighting.wgsl"),
    wgsl!("caustics.wgsl")
);
/// The weather's noise, its shelter test and the rain's rings: before
/// [`WEATHER_SURFACE_WGSL`] in the lit modules, and the water's.
pub const WEATHER_RAIN_WGSL: &str = wgsl!("weather_rain.wgsl");
/// Rain, puddles, snow and dust on lit surfaces (weather.rs): what the
/// weather lays on them (weather_layers.wgsl: snow, sand), then what lays
/// those and the rest on a surface (weather_surface.wgsl, with the swash
/// on its beaches, water_swash.wgsl), after
/// lighting.wgsl, in the standard, physical and terrain lit modules.
pub const WEATHER_SURFACE_WGSL: &str = concat!(
    wgsl!("weather_layers.wgsl"),
    wgsl!("water_swash.wgsl"),
    wgsl!("weather_surface.wgsl")
);

/// The local lights' shadows (shadow_local.wgsl), rect lights and cookies
/// (area.rs), after lighting.wgsl and the light tables.
pub const AREA_WGSL: &str = concat!(wgsl!("shadow_local.wgsl"), wgsl!("area.wgsl"));

/// Visibility of a receiver without the screen-space mask (media, water, meters).
pub const NO_CONTACT: &str =
    "fn contact_visibility(w: f32, sun: bool, frag: vec2f) -> f32 { return 1.0; }\n";
/// The lightmap pages at group 3 and their lookup (lightmap.rs), in the
/// standard and physical lit modules.
const LIGHTMAP_PAGES_WGSL: &str = wgsl!("lightmap_pages.wgsl");
/// The lightmapped entry points (lightmap.rs), after the standard lit shader.
const LIGHTMAP_WGSL: &str = wgsl!("lightmap.wgsl");
/// The physical lightmapped entry points, after the physical lit shader.
const LIGHTMAP_PHYSICAL_WGSL: &str = wgsl!("lightmap_physical.wgsl");

/// The screen-space AO on lit surfaces and the local lights' contact
/// shadows (screen_ao.wgsl), after the effect group ([`fx_wgsl`]):
/// `screen_ao(p)` for material shaders, `screen_occlusion` and
/// `ambient_normal` for the lit surfaces.
pub const SCREEN_AO_WGSL: &str = wgsl!("screen_ao.wgsl");

/// What every lit surface does after its own sun term (surface_shade.wgsl):
/// `surface_ambient`, the one gather of the light around it, and
/// `surface_shade`, its sum with the caustics and the local lights. After
/// [`LIGHTING_WGSL`], [`AREA_WGSL`], the lightmap's hook
/// ([`lightmap::ambient_wgsl`]) and [`SCREEN_AO_WGSL`] or its stub.
pub const SURFACE_SHADE_WGSL: &str = wgsl!("surface_shade.wgsl");

/// The lit passes' effect group (fx.wgsl) declared at bind group `group`:
/// 2 in the lit and physical modules, wherever a surface with its own
/// groups has room for it. The module also carries decals.wgsl, which
/// declares the decal records.
pub fn fx_wgsl(group: u32) -> String {
    wgsl!("fx.wgsl").replace("FX_GROUP", &group.to_string())
}

/// `planar_reflection` over the effect group at `group` (planar.wgsl).
pub fn planar_wgsl(group: u32) -> String {
    wgsl!("planar.wgsl").replace("FX_GROUP", &group.to_string())
}
/// Whether the effect group carries the planar reflection material shaders
/// read (binding 4): with two planar reflections
/// ([`RenderDesc::planar_reflections`]). With one, the effect group is the
/// four bindings it was before material shaders could read the mirror.
pub fn planar_slot(planar_reflections: u32) -> bool {
    planar_reflections > 1
}

/// What a mesh's lit surface takes of the shared shading (the standard,
/// physical and full custom modules): the weather, the effect group at
/// group 2 with the screen AO, and the decals.
pub const SURFACE: Shading = Shading::lit().weather().effects(2).decals();

/// The lit shader's source with `hooks` (`hooks.rs`); with `planar`
/// ([`planar_slot`]) `planar_reflection` reads the effect group's binding 4,
/// else it is its stub.
pub fn lit_source_with(hooks: &str, planar: bool) -> String {
    assemble(
        &[
            FRAME_WGSL,
            OIT_WGSL,
            ARENA_WGSL,
            MATERIAL_WGSL,
            MATERIAL_MAPS_WGSL,
            wgsl!("material_stochastic.wgsl"),
            MATERIAL_DISSOLVE_WGSL,
            wgsl!("material_relief.wgsl"),
            &skin::palette_wgsl(3),
            hooks,
            &SURFACE.planar(planar).text(),
            wgsl!("material_wear.wgsl"),
            INSTANCE_WGSL,
            PBR_WGSL,
            PBR_FS_WGSL,
            PBR_PREPASS_WGSL,
            PBR_LEAN_WGSL,
            LIGHTMAP_PAGES_WGSL,
            LIGHTMAP_WGSL,
            shape_wgsl(hooks, concat!(wgsl!("shape.wgsl"), wgsl!("shape_lit.wgsl"))),
        ],
        &Capability::HOOKS_CALL,
    )
}

/// The physical lit shader's source (`physical.rs`): [`lit_source_with`]
/// with the physical material group and fragment shader.
pub fn physical_source(hooks: &str) -> String {
    assemble(
        &[
            FRAME_WGSL,
            OIT_WGSL,
            ARENA_WGSL,
            MATERIAL_WGSL,
            MATERIAL_PHYSICAL_WGSL,
            &wgsl!("material_stochastic.wgsl").replace("@binding(10)", "@binding(8)"),
            MATERIAL_DISSOLVE_WGSL,
            wgsl!("material_relief.wgsl"),
            &skin::palette_wgsl(3),
            hooks,
            &SURFACE.text(),
            wgsl!("material_wear.wgsl"),
            INSTANCE_WGSL,
            PBR_WGSL,
            SHEEN_WGSL,
            SUBSURFACE_WGSL,
            HAIR_WGSL,
            COAT_CODE_WGSL,
            COAT_GRID_WGSL,
            COAT_WGSL,
            EYE_WGSL,
            PHYSICAL_WGSL,
            LIGHTMAP_PAGES_WGSL,
            LIGHTMAP_PHYSICAL_WGSL,
        ],
        &Capability::HOOKS_CALL,
    )
}

/// [`lit_source_with`] with the planar reflection (two planar reflections,
/// [`planar_slot`]): the cook validates a material shader against the
/// module that reads it.
pub fn lit_source(hooks: &str) -> String {
    lit_source_with(hooks, planar_slot(MAX_PLANAR_REFLECTIONS))
}

/// `entries`, the passes' of a surface a distance function draws, where
/// `hooks` have one (`shape_at`).
fn shape_wgsl(hooks: &str, entries: &'static str) -> &'static str {
    match crate::hooks::defines(hooks, "shape_at") {
        true => entries,
        false => "",
    }
}

pub const SHADOW_WGSL: &str = wgsl!("shadow.wgsl");
/// The shadow pass's slot and what every caster does with it.
pub const SHADOW_PASS_WGSL: &str = wgsl!("shadow_pass.wgsl");

/// The shadow shader's source with `hooks` (a material shader's, or the
/// built-in identities).
pub fn shadow_source(hooks: &str) -> String {
    assemble(
        &[
            LIBRARY_WGSL,
            MATERIAL_WGSL,
            MATERIAL_MAPS_WGSL,
            wgsl!("material_stochastic.wgsl"),
            MATERIAL_DISSOLVE_WGSL,
            &skin::palette_wgsl(2),
            hooks,
            SHADOW_PASS_WGSL,
            wgsl!("shadow_material.wgsl"),
            INSTANCE_WGSL,
            SHADOW_WGSL,
            shape_wgsl(
                hooks,
                concat!(wgsl!("shape.wgsl"), wgsl!("shape_shadow.wgsl")),
            ),
        ],
        &Capability::HOOKS_CALL,
    )
}

pub const SPRITE_WGSL: &str = wgsl!("sprite.wgsl");
/// The material uniform; the standard group's textures and the dissolve
/// follow it (`material_maps.wgsl`, `material_dissolve.wgsl`), the
/// physical group's replace the first (`material_physical.wgsl`).
pub const MATERIAL_WGSL: &str = wgsl!("material.wgsl");
pub const MATERIAL_MAPS_WGSL: &str = wgsl!("material_maps.wgsl");
pub const MATERIAL_DISSOLVE_WGSL: &str = wgsl!("material_dissolve.wgsl");
const MATERIAL_PHYSICAL_WGSL: &str = wgsl!("material_physical.wgsl");

/// The sprite pass's module: the frame, OIT's fragment code (alpha
/// billboards join the main camera's order-independent passes, oit.rs),
/// the lighting and the sprites.
pub fn sprite_source() -> String {
    format!("{FRAME_WGSL}{OIT_WGSL}{ARENA_WGSL}{LIGHTING_WGSL}{SPRITE_WGSL}")
}

/// The most planar reflections one frame draws
/// ([`RenderDesc::planar_reflections`]).
pub const MAX_PLANAR_REFLECTIONS: u32 = 2;
