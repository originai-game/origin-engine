import re
R='/tmp/wl/crates/'
def sub(f,a,b,n=1):
    s=open(R+f).read(); assert s.count(a)==n,(f,a[:60],s.count(a)); open(R+f,'w').write(s.replace(a,b))
S='og-render-data/shaders/water_surface.wgsl'
sub(S,"""  // x: the water's clock (s, folded: uniform.rs clock), y: the frame's step (s), z: over a mesh, the surface's level at
  // the eye (world y; the waterline's), w: 1 with the eye under it.
  clock: vec4<f32>,
""","""  // x: the water's clock (s, folded: uniform.rs clock), y: the frame's step (s), w: 1 with the eye under the surface.
  clock: vec4<f32>,
  // The surface at the lens: x its level at the eye (world y) and yz its slopes along x and z there, over a mesh; w how
  // far from the eye (m) it is the tick's alone (`off_lens`).
  lens: vec4<f32>,
""")
sub(S,"// The disturbance at frame point `p` (xz): (height,","""// How much of the relief only the renderer knows (`river_delta`, `stir_at`) the surface is raised by at `p`: none by the
// lens. There the surface drawn is the tick's, by which the frame is told to be over or under the water (underwater.rs):
// drawn a few centimetres off it, the near plane cut into water the frame still saw as air.
fn off_lens(p: vec3<f32>) -> f32 {
  let near = max(water.body.lens.w, 1e-3);
  return smoothstep(near, 3.0 * near, distance(p, frame.view_pos.xyz));
}

// The disturbance at frame point `p` (xz): (height,""")
sub(S,"""  let lift = surface_height(body_local(c.rest)) + stir_at(c.rest).x;
  let world =""","""  var lift = surface_height(body_local(c.rest));
  lift += stir_at(c.rest).x * off_lens(vec3<f32>(c.rest.x, level + lift, c.rest.y) + c.d);
  let world =""")
sub(S,"{ world.y += river_delta(world.xz).x; }","{ world.y += river_delta(world.xz).x * off_lens(world.xyz); }")
sub(S,"""    let behind = unexposed(textureSampleLevel(scene_color, water_clamp, uv, 0.0).rgb);
    let body = water_deep(vec3<f32>(-v.x, max(-v.y, 0.0), -v.z), l, sun_e, sky_e);
    let colour = water_window(p, n, v, behind, is_sky_depth(under_here), sun, unseen, body);
    return WaterShade(apply_fog(colour, p), vec2<f32>(0.0));
""","""    let body = water_deep(vec3<f32>(-v.x, max(-v.y, 0.0), -v.z), l, sun_e, sky_e);
    let seen = water_window(p, n, v, is_sky_depth(under_here), sun, unseen, body);
    // What stands over the water was drawn through the water between it and the eye.
    let behind = textureSampleLevel(scene_color, water_clamp, uv, 0.0).rgb;
    return WaterShade(mix(apply_fog(seen.light, p), behind, seen.behind), vec2<f32>(0.0));
""")
W='og-render-data/shaders/water_window.wgsl'
s=open(R+W).read()
i=s.index("// The surface's colour from below at `world`")
s=s[:i]+"""// The surface from below: `light` what it passes of the sky and mirrors of the water, and how much of the pixel is
// what stands `behind` it, over the water.
struct WaterWindow {
  light: vec3<f32>,
  behind: f32,
};

// The surface from below at `world`, its normal `n` (up out of the water) and the unit vector to the eye `v`. Where
// something stands behind it along the view the window shows that; where the sky is open (`open`) it shows the sky
// along the ray as the surface bends it. `body` is the water's own light along the mirrored ray (what the surface
// mirrors outside the window). The slopes a pixel does not draw (`unseen`) soften the window's rim: some of its facets
// pass the ray and some mirror it.
fn water_window(
  world: vec3<f32>, n: vec3<f32>, v: vec3<f32>, open: bool, sun: f32, unseen: f32, body: vec3<f32>,
) -> WaterWindow {
  let nf = select(n, -n, dot(n, v) < 0.0);
  let ci = dot(nf, v);
  // The sine of the angle in the air, squared: 1 at the critical angle (about 49 degrees from the normal).
  let st2 = WATER_IOR * WATER_IOR * (1.0 - ci * ci);
  let rim = 1.75 * sqrt(unseen);
  let passed = 1.0 - smoothstep(1.0 - 2.0 * rim, 1.0 + 2.0 * rim, st2);
  let ct = sqrt(clamp(1.0 - st2 + 2.0 * rim, 0.0, 1.0));
  let window = (1.0 - WATER_F0) * (1.0 - pow(1.0 - ct, 5.0)) * select(step(st2, 1.0), passed, rim > 0.0);
  if (!open) { return WaterWindow(body, window); }
  if (window <= 0.0) { return WaterWindow(body, 0.0); }
  var out = refract(-v, nf, WATER_IOR);
  if (st2 >= 1.0) { out = normalize(nf * ci - v); }
  // (A facet tilted from the level looks under the horizon, where the reflection maps hold the ground.)
  out = normalize(vec3<f32>(out.x, max(out.y, 0.02), out.z));
  return WaterWindow(mix(body, sky_over(out, world, sun, unseen), window), 0.0);
}
"""
open(R+W,'w').write(s)
L='og-render-data/shaders/water_waterline.wgsl'
sub(L,"""// og.WaterSurface's heights and the disturbance over it; over a mesh (a river, a lake's outline) its level at the eye
// (body.clock.z, the tick's: extent.rs surface_height).
""","""// og.WaterSurface's heights over it; over a mesh (a river, a lake's outline) as it lies at the eye (extent.rs lens).
// It is the tick's: the renderer's own relief stays off the lens (water_surface.wgsl off_lens).
""")
sub(L,"{ return water.body.clock.z; }","""{
    let lens = water.body.lens;
    return lens.x + dot(lens.yz, q - frame.view_pos.xz);
  }""")
sub(L,"surface_height(body_local(rest)) + stir_at(rest).x;","surface_height(body_local(rest));")
U='og-render/src/systems/water/uniform.rs'
sub(U,"""    /// x the water's clock (s, folded), y the frame's step (s), z over a
    /// mesh the surface's level at the eye (the waterline's), w 1 with the
    /// eye under it.
    pub clock: [f32; 4],
""","""    /// x the water's clock (s, folded), y the frame's step (s), w 1 with the
    /// eye under the surface.
    pub clock: [f32; 4],
    /// The surface at the lens ([`super::extent::lens`]).
    pub lens: [f32; 4],
""")
sub(U,"""/// the screen's reflections traced for it, `level` over a mesh the surface's
/// level at the eye (the waterline's), `within` with the eye under it.""","""/// the screen's reflections traced for it, `lens` the surface at the lens
/// ([`super::extent::lens`]), `within` with the eye under it.""")
sub(U,"    level: f32,\n    within: bool,","    lens: [f32; 4],\n    within: bool,")
sub(U,"            look.dt,\n            level,\n            f32::from(u8::from(within)),\n        ],","            look.dt,\n            0.0,\n            f32::from(u8::from(within)),\n        ],\n        lens,")
B='og-render/src/systems/water/bodies.rs'
sub(B,"(planar, traced, level, within): (bool, bool, f32, bool)","(planar, traced, lens, within): (bool, bool, [f32; 4], bool)")
sub(B,"planar, traced, level, within)","planar, traced, lens, within)")
P='og-render/src/systems/water/prepare.rs'
sub(P,"""            // Over a mesh the waterline's level is the tick's at the eye.
            let level = (line == Some(i) && !clip_drawn(body))
                .then(|| surface_height(body, Vec2::new(eye.x, eye.z), frame.seconds, origin))
                .flatten()
                .unwrap_or(0.0);
            let within = surface_height(body, Vec2::new(eye.x, eye.z), frame.seconds, origin)
""","""            let at = Vec2::new(eye.x, eye.z);
            let lens = super::extent::lens(body, at, w.gpu.levels[0][2]);
            let within = surface_height(body, at, frame.seconds, origin)
""")
sub(P,"frame.traced, level, within)","frame.traced, lens, within)")
E='og-render/src/systems/water/extent.rs'
sub(E,"/// Wet surface before the ocean spectrum,","""/// The surface of `body` as it lies at the lens at `at` (the frame's xz;
/// `BodyBlock::lens` in water_surface.wgsl): over a mesh its level there and
/// its slopes along x and z; then how far from the eye it is drawn as the tick
/// has it, without the relief only the renderer knows: past the triangles the
/// near plane can cut, whose edges are `cell` metres in a clipmap.
pub(super) fn lens(body: &WaterBody, at: Vec2, cell: f32) -> [f32; 4] {
    let cell = match &body.form {
        WaterForm::River(r) => super::river::cell(&r.course),
        _ => cell,
    };
    let near = 1.5 * cell + 0.1;
    if super::prepare::clip_drawn(body) {
        return [0.0, 0.0, 0.0, near];
    }
    let Some(level) = rest_height(body, at) else {
        return [0.0, 0.0, 0.0, near];
    };
    let along = |axis: Vec2| {
        let [a, b] = [-1.0, 1.0].map(|way| rest_height(body, at + axis * (way * cell)));
        let run = cell * (u8::from(a.is_some()) + u8::from(b.is_some())) as f32;
        (b.unwrap_or(level) - a.unwrap_or(level)) / run.max(1e-3)
    };
    [level, along(Vec2::X), along(Vec2::Y), near]
}

/// Wet surface before the ocean spectrum,""")
V='og-render/src/systems/water/river.rs'
sub(V,"/// The course sampled for the ribbon, eased","""/// The longest edge (m) of the triangles `river` is drawn in, but for the plain
/// stretches of a very long one ([`thin`]).
pub(super) fn cell(river: &River) -> f32 {
    let widest = river.widths().iter().copied().fold(0.0, f32::max);
    (widest / ACROSS as f32).min(STEP)
}

/// The course sampled for the ribbon, eased""")
D='og-render/src/systems/water/underwater.rs'
sub(D,"""    pub(crate) fn of(body: &WaterBody, eye: Vec3) -> Underwater {
        Underwater {
            surface: surface_near(body, eye).0,""","""    pub(crate) fn of(body: &WaterBody, eye: Vec3, seconds: f64, origin: Vec3) -> Underwater {
        let at = Vec2::new(eye.x, eye.z);
        Underwater {
            // The surface over the eye, as the waterline has it: the light is
            // the same on both sides of the frame that hands over.
            surface: surface_height(body, at, seconds, origin)
                .unwrap_or_else(|| surface_near(body, eye).0),""")
C='og-render/src/renderer/render/camera.rs'
sub(C,"under.map(|i| water::Underwater::of(&scene_water[i], camera.position));","""under.map(|i| {
            let (seconds, origin) = (water::seconds(scene), scene.frame.origin);
            water::Underwater::of(&scene_water[i], camera.position, seconds, origin)
        });""")
