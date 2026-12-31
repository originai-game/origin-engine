use super::*;

/// Hexagons per texture repeat along the lattice (terrain_layers.wgsl
/// `HEX_SCALE`, 2√3 as Mikkelsen's demo).
pub(super) const HEX_SCALE: f64 = 3.464_101_615_137_754_6;

/// Where the hex-tiling lattice of a layer of `tile` metres stands at the
/// scene's `origin`, per projection plane (xz, zy, xy): the origin's place
/// in its skewed cell and that cell's centre in uv (whole `repeat`s
/// dropped, [`uv_offset`]), and the cell's ids. Computed in f64 from the world's zero,
/// so a hexagon covers the same ground wherever the origin is: the
/// shader adds the point's uv from the origin to these.
pub(super) fn hex_lattice(origin: Vec3, tile: f32, repeat: f64) -> ([[f32; 4]; 3], [[i32; 4]; 2]) {
    let k = f64::from(1.0 / tile.max(1e-3));
    let o = [
        f64::from(origin.x),
        f64::from(origin.y),
        f64::from(origin.z),
    ];
    let mut hex = [[0.0; 4]; 3];
    let mut ids = [[0i32; 2]; 3];
    for (plane, (a, b)) in [(0, 2), (2, 1), (0, 1)].into_iter().enumerate() {
        let st = [o[a] * k * HEX_SCALE, o[b] * k * HEX_SCALE];
        let skewed = [st[0] - st[1] / 3f64.sqrt(), st[1] * 2.0 / 3f64.sqrt()];
        let base = skewed.map(f64::floor);
        let centre = [
            ((base[0] + 0.5 * base[1]) / HEX_SCALE).rem_euclid(repeat),
            (base[1] * 3f64.sqrt() * 0.5 / HEX_SCALE).rem_euclid(repeat),
        ];
        hex[plane] = [
            (skewed[0] - base[0]) as f32,
            (skewed[1] - base[1]) as f32,
            centre[0] as f32,
            centre[1] as f32,
        ];
        // Wrapping: the shader adds its cells in i32 the same way.
        ids[plane] = base.map(|b| b.rem_euclid(4_294_967_296.0) as u32 as i32);
    }
    (
        hex,
        [
            [ids[0][0], ids[0][1], ids[1][0], ids[1][1]],
            [ids[2][0], ids[2][1], 0, 0],
        ],
    )
}

/// A layer's anti-tiling, blend and macro fields at the scene's origin and
/// under its look, its image of the shape `[across, down]` in lowest terms.
pub(super) fn layer_look(
    l: &TerrainLayer,
    [across, down]: [u32; 2],
    scene: &crate::RenderScene,
) -> LayerGpu {
    let origin = scene.frame.origin;
    let repeat = f64::from(down);
    let (hex, hex_base) = hex_lattice(origin, l.tile, repeat);
    let fine = l.detail.clamp(0.0, 64.0);
    LayerGpu {
        look: [
            l.anti_tiling.clamp(0.0, 1.0),
            l.height_contrast.clamp(0.0, 1.0),
            l.cover.clamp(0.0, 1.0),
            l.macro_tint.clamp(0.0, 1.0),
        ],
        hex,
        hex_base,
        detail: {
            let mut d = uv_offset(origin, l.tile / fine.max(1.0), repeat);
            d[3] = if fine > 1.0 {
                l.detail_strength.clamp(0.0, 4.0)
            } else {
                0.0
            };
            d
        },
        macro_color: l
            .macro_color
            .extend(l.macro_relief.clamp(0.0, 1.0))
            .to_array(),
        shape: [
            fine.max(1.0),
            l.cell_variation.clamp(0.0, 1.0),
            l.beds(scene.look.stylise.is_active()),
            f32::from(l.directed),
        ],
        pressed: [
            l.pressed.dark,
            l.pressed.gloss,
            across as f32 / down as f32,
            0.0,
        ],
        ..LayerGpu::default()
    }
}

/// How far lying snow lifts the drawn ground, in world metres
/// (terrain_vertex.wgsl terrain_snow_lift): the weather's lying depth
/// (`SurfaceWeather::snow_depth`) once its cover has built up, at most
/// 10 cm. Only the drawn ground moves (collision, `og.terrain.sample`,
/// picking and what stands on the ground keep the field), so it stays
/// small enough that nothing visibly floats or sinks.
pub(crate) fn snow_lift(scene: &crate::RenderScene) -> f32 {
    scene.atmosphere.surface_weather.as_ref().map_or(0.0, |w| {
        let t = (w.snow / 0.3).clamp(0.0, 1.0);
        w.snow_depth.clamp(0.0, 0.1) * t * t * (3.0 - 2.0 * t)
    })
}

/// How high the weather's standing water fills the layers' relief, 0 (its
/// hollows' floor) to 1 (its crests), 0.5 their middle: the joints and
/// cracks fill first, to just under the middle by half the `puddles`, so
/// the stones always stand out of it (weather_surface.wgsl `weather_flood`, the same
/// level). The drawn ground rises to it (terrain_vertex.wgsl
/// terrain_relief), flat, so the water in the joints is seen and mirrors the
/// sky; 0 without puddles.
pub(crate) fn flood(scene: &crate::RenderScene) -> f32 {
    scene.atmosphere.surface_weather.as_ref().map_or(0.0, |w| {
        let t = (w.puddles / 0.5).clamp(0.0, 1.0);
        0.48 * t * t * (3.0 - 2.0 * t)
    })
}

/// The layers' sampling (after [`TERRAIN_WGSL`]): the lit pass's shading
/// and the displacement's heights.
const TERRAIN_LAYERS_WGSL: &str = wgsl!("terrain_layers.wgsl");
/// The clipmap's mesh with its displacement (after [`TERRAIN_LAYERS_WGSL`]):
/// the lit and shadow modules' `terrain_local_vertex`.
const TERRAIN_VERTEX_WGSL: &str = wgsl!("terrain_vertex.wgsl");
/// What the ground takes of the shared shading: the weather, and the lit
/// passes' effect group at group 3 with the screen AO and the decals
/// (`fx.rs`: the trample map after them).
const SHADING: crate::Shading = crate::Shading::lit().weather().effects(3).decals();

const CORNERS_BUF_DECL: &str = "@group(2) @binding(1) var<storage, read> terrain_corners: array<vec4<u32>>;\nfn corner_load(idx: u32) -> vec4<u32> { return terrain_corners[idx]; }";

const CORNERS_OUT_BUF_DECL: &str = "@group(0) @binding(0) var<storage, read_write> corners_out: array<vec4<u32>>;\nfn corner_store(idx: u32, v: vec4<u32>) { corners_out[idx] = v; }";

fn terrain_vertex_wgsl(vertex_storage: bool) -> String {
    use og_gpu::shader_composer::{ShaderComposeRequest, ShaderDefines, compose};
    compose(&ShaderComposeRequest {
        source: TERRAIN_VERTEX_WGSL,
        defines: ShaderDefines::NONE.with(ShaderDefines::VERTEX_STORAGE, vertex_storage),
        hooks: &[("terrain_corners_read", CORNERS_BUF_DECL)],
        ..ShaderComposeRequest::new(TERRAIN_VERTEX_WGSL)
    })
    .expect("valid terrain_vertex WGSL composition")
}

/// The far canopy's lift as the lit module's vertex stage reads it: the
/// cover field's where the vertex stage reads storage (the effect group
/// shows the field to it, [`super::fx::TerrainFx::new`]), none elsewhere.
fn canopy_lift_wgsl(vertex_storage: bool) -> &'static str {
    if vertex_storage {
        "fn terrain_canopy_lift(p: vec3<f32>) -> f32 { return cover_canopy_lift(p); }\n"
    } else {
        "fn terrain_canopy_lift(p: vec3<f32>) -> f32 { return 0.0; }\n"
    }
}

/// The terrain's lit module: the frame, the shared shading, then the
/// ground.
pub(crate) fn terrain_lit_source(vertex_storage: bool) -> String {
    let vertex = terrain_vertex_wgsl(vertex_storage);
    crate::assemble(
        &[
            crate::FRAME_WGSL,
            &SHADING.text(),
            crate::wind::WIND_COMMON_WGSL,
            wgsl!("foliage_sway.wgsl"),
            crate::trample::READ_WGSL,
            TERRAIN_WGSL,
            TERRAIN_LAYERS_WGSL,
            &vertex,
            wgsl!("terrain_macro.wgsl"),
            wgsl!("terrain_weather.wgsl"),
            wgsl!("terrain_look.wgsl"),
            wgsl!("terrain_tracks.wgsl"),
            &super::marks::lit_wgsl(),
            wgsl!("terrain_far.wgsl"),
            &crate::fields::cover_field::reader_wgsl(3, crate::terrain::fx::COVER_BINDING),
            wgsl!("terrain_cover.wgsl"),
            canopy_lift_wgsl(vertex_storage),
            wgsl!("terrain_debug.wgsl"),
            wgsl!("terrain_lit.wgsl"),
            wgsl!("seam_band.wgsl"),
            wgsl!("terrain_stamp.wgsl"),
            &seam_ground_wgsl(vertex_storage),
        ],
        &crate::Capability::OPAQUE_SURFACE,
    )
}

/// What a weathered stamp ([`StampAged`]) adds to the lit module, by the
/// `//#hook` line it goes to. Nothing else binds them, so no other module
/// has code of it.
const AGED_HOOKS: &[(&str, &str)] = &[
    (
        "stamp_aged_uniform",
        "  // The colour the rock is multiplied by where the sun has bleached it, water
  // has stained it and moss has covered it; w: how wide the patches are (m), and
  // how far it goes by patches.
  fade: vec4<f32>,
  stain: vec4<f32>,
  moss: vec4<f32>,",
    ),
    ("stamp_aged_in", "  @location(3) aged: vec4<f32>,"),
    ("stamp_aged_out", "  @location(4) aged: vec4<f32>,"),
    ("stamp_aged_vertex", "  o.aged = v.aged;"),
    (
        "stamp_aged_look",
        "  let grain = max(length(dpx), length(dpy)) / stamp.fade.w;
  let aged = in.aged * (1.0 - g.ground);
  look = stamp_age(look, aged, g.local, in.normal.y, grain);
  stamp_seep(aged.x, g.local, grain);",
    ),
    (
        "stamp_aged_gloss",
        "  let grain = max(length(dpdxFine(p)), length(dpdyFine(p))) / stamp.fade.w;
  stamp_seep(in.aged.x * (1.0 - g.ground), g.local, grain);",
    ),
    (
        "weather_seep_carried",
        "  carried = max(carried, weather_seep);",
    ),
    (
        "weather_seep_wet",
        "  wet = max(wet, weather_seep * (1.0 - snow));",
    ),
    (
        "weather_seep_film",
        "  // What always seeps has filled the rock's pores: none of it dries in patches.
  let through = weather_seep * (1.0 - snow);
  o.s.albedo *= mix(1.0, 0.3, max(through, soaked) * porosity) / mix(1.0, 0.3, soaked * porosity);
  // What keeps running keeps a film on the rock.
  let film = smoothstep(0.5, 1.0, weather_film) * (1.0 - snow);
  o.s.roughness = mix(o.s.roughness, min(o.s.roughness, 0.25), film);",
    ),
];

/// The weathered stamps' lit module: [`terrain_lit_source`] with
/// [`AGED_HOOKS`] bound, its other directives left for the composer.
pub(crate) fn terrain_aged_source(vertex_storage: bool) -> String {
    let mut source = terrain_lit_source(vertex_storage);
    for (slot, body) in AGED_HOOKS {
        let line = format!("//#hook {slot}\n");
        assert_eq!(source.matches(&line).count(), 1, "{line}");
        source = source.replace(&line, &format!("{body}\n"));
    }
    source + wgsl!("terrain_stamp_aged.wgsl")
}

fn seam_ground_wgsl(vertex_storage: bool) -> String {
    use og_gpu::shader_composer::{ShaderComposeRequest, ShaderDefines, compose};
    let source = wgsl!("seam_ground.wgsl");
    compose(&ShaderComposeRequest {
        source,
        defines: ShaderDefines::NONE.with(ShaderDefines::VERTEX_STORAGE, vertex_storage),
        ..ShaderComposeRequest::new(source)
    })
    .expect("valid seam_ground WGSL composition")
}

/// The module that lists the tiles objects' seams with the ground cover
/// (`seam.rs`).
pub(crate) fn seam_tiles_source() -> String {
    format!(
        "{}{}{TERRAIN_WGSL}{TERRAIN_LAYERS_WGSL}{}{}{}",
        crate::FRAME_WGSL,
        crate::wind::WIND_COMMON_WGSL,
        wgsl!("terrain_macro.wgsl"),
        wgsl!("seam_band.wgsl"),
        wgsl!("seam_tiles.wgsl"),
    )
}

/// The far albedo's bake module (`renderer/far.rs`).
pub(crate) fn terrain_far_bake_source() -> String {
    format!(
        "{}{}{TERRAIN_WGSL}{TERRAIN_LAYERS_WGSL}{}{}",
        crate::LIBRARY_WGSL,
        crate::wind::WIND_COMMON_WGSL,
        wgsl!("terrain_macro.wgsl"),
        wgsl!("terrain_far_bake.wgsl"),
    )
}

/// The corner cache's writer module.
pub(crate) fn terrain_corners_source(vertex_storage: bool) -> String {
    use og_gpu::shader_composer::{ShaderComposeRequest, ShaderDefines, compose};
    let vertex = terrain_vertex_wgsl(vertex_storage);
    let corners_src = wgsl!("terrain_corners.wgsl");
    let corners = compose(&ShaderComposeRequest {
        source: corners_src,
        defines: ShaderDefines::NONE.with(ShaderDefines::VERTEX_STORAGE, vertex_storage),
        hooks: &[("terrain_corners_write", CORNERS_OUT_BUF_DECL)],
        ..ShaderComposeRequest::new(corners_src)
    })
    .expect("valid terrain_corners WGSL composition");
    format!(
        "{}{}{TERRAIN_WGSL}{TERRAIN_LAYERS_WGSL}{vertex}{}{corners}",
        crate::LIBRARY_WGSL,
        crate::wind::WIND_COMMON_WGSL,
        super::marks::corners_wgsl(0, 1),
    )
}

/// The terrain's shadow module.
pub(crate) fn terrain_shadow_source(vertex_storage: bool) -> String {
    let vertex = terrain_vertex_wgsl(vertex_storage);
    format!(
        "{}{}{TERRAIN_WGSL}{TERRAIN_LAYERS_WGSL}{vertex}{}{}",
        crate::LIBRARY_WGSL,
        crate::wind::WIND_COMMON_WGSL,
        crate::SHADOW_PASS_WGSL,
        wgsl!("terrain_shadow.wgsl")
    )
}
