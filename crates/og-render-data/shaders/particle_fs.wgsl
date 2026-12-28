// The particles' fragment stages (particle_draw.wgsl): a billboard's,
// a trail's and a mesh's colour as its look draws it (fx_look.wgsl), in
// the main pass, the order-independent passes (oit.rs), the
// half-resolution pass (half_res.rs) and the reactive pass. What shows of
// a fragment is known before its light: one that shows nothing ends
// there.

// The scene's view depth behind a fragment, over what this pass draws. A
// pass without a depth prepass binds a 1x1 far plane: nothing hides.
fn particle_scene(in: ParticleOut) -> f32 {
  let at = min(vec2<i32>(in.clip.xy), vec2<i32>(textureDimensions(scene_depth)) - vec2<i32>(1));
  return textureLoad(scene_depth, at, 0).r;
}

// How much of a particle shows before the scene: a puff's `puff_share`, else
// the depth between them through its soft distance (ParticleOut's depth.z).
// Without one: 1 in
// a pass that tests the depth itself (`depth_tested`), else 0 behind the
// scene and 1 before it (the half-resolution pass, which has no depth
// attachment).
fn particle_soft(in: ParticleOut, depth_tested: bool) -> f32 {
  let soft = in.depth.z;
  if (soft < 0.0) { return puff_share(in, view.cam_up.w > 0.0 || !depth_tested); }
  if (emitter.render.z == 0.0 && depth_tested) { return 1.0; }
  let scene = particle_scene(in);
  if (soft <= 0.0) { return select(0.0, 1.0, depth_tested || scene >= in.depth.x); }
  return clamp((scene - in.depth.x) / soft, 0.0, 1.0);
}

// The share of a puff's medium that stands before the scene: the light's
// way through its ball, thickest in the middle, as far as the surface that
// cuts it. So the ground takes a puff that sinks into it gradually, over
// the whole ball at a grazing eye, where the billboard's plane alone met
// it in a line. The depth its emitter fades by is the least the ball has.
// A pass that tests the plane's depth (not `whole`) has the back half alone.
fn puff_share(in: ParticleOut, whole: bool) -> f32 {
  let deep = max(puff_chord(in), -in.depth.z);
  let past = (particle_scene(in) - in.depth.x) / deep;
  let x = clamp(select(2.0 * past, past + 0.5, whole), 0.0, 1.0);
  return x * x * (3.0 - 2.0 * x);
}

// Where a fragment stands among the blended ones: a puff at its middle,
// whose quad is tested against the depth from its ball's front.
fn particle_place(in: ParticleOut) -> vec4<f32> {
  if (in.depth.z >= 0.0 || view.cam_up.w == 0.0) { return in.clip; }
  let middle = frame.view_proj * vec4<f32>(in.world, 1.0);
  return vec4<f32>(in.clip.xy, middle.z / middle.w, in.clip.w);
}

// How much of a particle shows as the eye comes to it: none nearer than
// NEAR_FADE_START, all from its fade depth (depth.w) beyond.
fn particle_near(in: ParticleOut) -> f32 {
  return clamp((in.depth.x - NEAR_FADE_START) / max(in.depth.w, 1e-3), 0.0, 1.0);
}

// A billboard's normal at `facing`: a ball facing the camera, so an
// effect material's fresnel reads it as a soft ball. The ball spans the
// middle of the quad (its rim at 0.6 of the half-size), where a soft
// texture is still dense.
fn billboard_normal(facing: vec2<f32>) -> vec3<f32> {
  var q = facing * (2.0 / 0.6);
  let r = length(q);
  if (r > 1.0) { q = q / r; }
  let z = sqrt(max(1.0 - dot(q, q), 0.0));
  return normalize(view.cam_right.xyz * q.x + view.cam_up.xyz * q.y - view.cam_forward.xyz * (z + 0.1));
}

// The effect material's colour for a particle fragment (`shape` its
// untextured falloff).
fn particle_effect_color(in: ParticleOut, shape: f32, normal: vec3<f32>, front: bool) -> vec4<f32> {
  var f: EffectFragment;
  f.uv = in.uv;
  f.shape_uv = in.shape_uv;
  f.frame = sheet_frame(in);
  f.color = in.color;
  f.shape = shape;
  f.profile = 1.0;
  f.textured = emitter.sheet2.y;
  f.front = select(-1.0, 1.0, front);
  f.world = in.world;
  f.normal = normal;
  f.driven = particle_driven(in);
  hook_gap = particle_scene(in) - in.depth.x;
  return effect_shade(f, sprite_tex);
}

// The system's hue turn (og.Vfx.hue) on the colour it draws, before light
// and fog; none at 0.
fn particle_hue(c: vec4<f32>) -> vec4<f32> {
  if (emitter.counts2.y == 0.0) { return c; }
  return vec4<f32>(hue_rotate(c.rgb, emitter.counts2.y), c.a);
}

// What a billboard or a trail shows before its light: its colour times
// its texture or effect, else a soft round dot; its hue turned.
fn board_color(in: ParticleOut, front: bool) -> vec4<f32> {
  let tex = particle_tex(in);
  let dot_d = clamp(1.0 - length(in.place.xy) * 2.0, 0.0, 1.0);
  var c = in.color;
  if (effect_on()) {
    c = particle_effect_color(in, dot_d * dot_d, billboard_normal(in.place.zw), front);
  } else if (emitter.sheet2.y > 0.5) {
    c *= tex;
  } else {
    c.a *= dot_d * dot_d;
  }
  return particle_hue(c);
}

// What a mesh particle shows before its light.
fn mesh_color(in: ParticleOut, front: bool) -> vec4<f32> {
  let tex = particle_tex(in);
  if (effect_on()) {
    return particle_hue(particle_effect_color(in, 1.0, normalize(in.normal), front));
  }
  var c = in.color;
  if (emitter.sheet2.y > 0.5) { c *= tex; }
  return particle_hue(c);
}

// `c` at its coverage after the soft and near fades, a puff's torn by its
// turbulence (`puff_cover`): what is left to show, or the fragment is
// discarded, as one the pass leaves out is.
fn particle_covered(in: ParticleOut, c: vec4<f32>, depth_tested: bool) -> vec4<f32> {
  let shown = particle_soft(in, depth_tested);
  var cover = c.a;
  // (What the scene hides whole needs no turbulence.)
  if (shown > 0.0 && !oit_left_out && !effect_on() && emitter.sheet2.y <= 0.5) { cover = puff_cover(cover, in.fx_a, in.place.xy); }
  // A share of a ball's medium takes that share of its optical depth.
  if (in.depth.z < 0.0) { cover = 1.0 - pow(max(1.0 - cover, 1e-4), shown); } else { cover *= shown; }
  let a = cover * particle_near(in);
  if (a <= 0.0 || oit_left_out) { discard; }
  return vec4<f32>(c.rgb, a);
}

// How far towards the sun a fragment lies across its puff (-1 to 1): its
// place on the quad along the sun's direction on the screen.
fn puff_toward_sun(in: ParticleOut) -> f32 {
  let facing = in.place.zw;
  let l = normalize(frame.light_dir.xyz);
  let s = vec2<f32>(dot(l, view.cam_right.xyz), dot(l, view.cam_up.xyz));
  return clamp(dot(facing * 2.0, s) + puff_billow(in, s), -1.0, 1.0);
}

// How far its own billows turn a fragment of a puff to the sun, which stands
// towards `s` on the screen: its pattern falls off that way, or rises.
const BILLOW_STEP: f32 = 0.07;
const BILLOWS: f32 = 0.34;
fn puff_billow(in: ParticleOut, s: vec2<f32>) -> f32 {
  if (in.fx_a.w <= 0.0 || effect_on() || emitter.sheet2.y > 0.5) { return 0.0; }
  let falls = puff_pattern(in.fx_a, in.place.xy) - puff_pattern(in.fx_a, in.place.xy + BILLOW_STEP * s);
  return BILLOWS * min(in.fx_a.w, 1.0) * clamp(falls, -1.6, 1.6);
}

// The depth along the view of the ball a billboard stands for where the
// fragment is (`facing`, a half-size from the centre at 0.5; `depth.y`
// its radius): a trail's, a flat strip's, is 0.
fn puff_chord(in: ParticleOut) -> f32 {
  let q = min(length(in.place.zw) * 2.0, 1.0);
  return 2.0 * in.depth.y * sqrt(1.0 - q * q) * f32(in.place.zw.x != 0.0 || in.place.zw.y != 0.0);
}

// Where a fragment's medium takes its light, and how much depth of it there
// is (w): the middle of what stands before the scene. A puff's own middle
// lies under the ground it sinks into, in the ground's shadow.
fn puff_lit(in: ParticleOut) -> vec4<f32> {
  let chord = puff_chord(in);
  if (in.depth.z >= 0.0) { return vec4<f32>(in.world, chord); }
  let scene = particle_scene(in);
  let seen = clamp(scene - in.depth.x + 0.5 * chord, 0.0, chord);
  let nearer = max(0.5 * (chord - seen), in.depth.x - scene);
  let v = toward_eye(in.world);
  return vec4<f32>(in.world - v * (nearer / dot(v, view.cam_forward.xyz)), seen);
}

// A billboard's or trail's fragment as its look draws it, lit at pixel
// `light_frag` (`depth_tested`: as `particle_soft`).
fn board_fx(in: ParticleOut, light_frag: vec2<f32>, depth_tested: bool, front: bool) -> FxOut {
  // A depth intersection or near fade hides the puff; it does not
  // change its density or turn it into a forward-scattering rim.
  // Nor does its turbulence: the light reaches a clump through the whole
  // puff round it, and taken clump by clump they stood out as dark spots.
  let source = board_color(in, front);
  let c = particle_covered(in, source, depth_tested);
  let kind = fx_kind(emitter.look);
  var o = fx_covering(c.rgb, c.a);
  if (in.around.w > 1.5) {
    let dense = clamp(source.a / max(in.color.a, 1e-6), 0.0, 1.0);
    return particle_debugged(fx_covering(mix(in.around.rgb, in.fx_b.rgb, mix(dense, 1.0, emitter.look.z)), c.a), in.clip.xy);
  }
  if (kind == FX_MEDIUM) {
    let lit = puff_lit(in);
    let light = medium_light(lit.xyz, toward_eye(in.world), light_frag, emitter.look.y, emitter.look.z, 1.0 - source.a, puff_toward_sun(in), lit.w, in.depth.y, u32(emitter.render.w), in.around);
    o = fx_covering(c.rgb * light, c.a);
  } else if (kind == FX_EMISSIVE) {
    o = fx_emissive(c, emitter.look);
  }
  return particle_debugged(fx_aired(o, kind, in.world, light_frag), in.clip.xy);
}

// A mesh particle's fragment as its look draws it.
fn mesh_fx(in: ParticleOut, front: bool) -> FxOut {
  let source = mesh_color(in, front);
  let c = particle_covered(in, source, true);
  let n = normalize(in.normal);
  let kind = fx_kind(emitter.look);
  var o = fx_covering(c.rgb, c.a);
  if (kind == FX_SURFACE) {
    o = surface_look(in.clip.xy, in.world, n, c, emitter.look);
  } else if (kind == FX_MEDIUM) {
    o = fx_covering(c.rgb * medium_light(in.world, toward_eye(in.world), in.clip.xy, emitter.look.y, emitter.look.z, 1.0 - source.a, 0.0, 0.0, 0.0, u32(emitter.render.w), in.around), c.a);
  } else if (kind == FX_EMISSIVE) {
    o = fx_emissive(c, emitter.look);
  }
  return particle_debugged(fx_aired(o, kind, in.world, in.clip.xy), in.clip.xy);
}

// Under a debug view that does not cover effects, their pattern instead.
fn particle_debugged(o: FxOut, frag: vec2<f32>) -> FxOut {
  if (frame.light_color.w > 0.5 && o.over.a > 0.0) {
    return fx_covering(debug_unsupported(frag).rgb, 1.0);
  }
  return o;
}

// What a fragment hides of what lies behind it, without its light: the
// front layer's marking pass (oit_arena.wgsl `oit_front_mark`).
fn cover_of(c: vec4<f32>) -> f32 {
  if (fx_kind(emitter.look) == FX_EMISSIVE) { return c.a * clamp(emitter.look.y, 0.0, 1.0); }
  return c.a;
}

// Its mark in the reactive pass (post/reactive.rs) on a device without a
// second colour target, cheaply: its colour and coverage, no light, no
// fog.
fn particle_mark(c: vec4<f32>) -> vec4<f32> {
  let kind = fx_kind(emitter.look);
  var o = fx_covering(c.rgb, c.a);
  if (kind == FX_EMISSIVE) { o = fx_emissive(c, emitter.look); }
  o.emit = exposed(o.emit);
  return fx_reactive(o, kind);
}

@fragment
fn fs(in: ParticleOut, @builtin(front_facing) front: bool) -> Marked {
  return fx_marked(board_fx(in, in.clip.xy, true, front), fx_kind(emitter.look));
}

// The half-resolution pass: scene_depth is bound at half resolution
// (matching in.clip.xy), while the clusters and the froxels expect
// full-resolution pixels. No depth attachment: the scene hides a particle
// through `particle_soft`.
@fragment
fn fs_half(in: ParticleOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
  return fx_target(board_fx(in, in.clip.xy * 2.0, false, front), fx_kind(emitter.look));
}

@fragment
fn fs_oit(in: ParticleOut, @builtin(front_facing) front: bool) -> OitOutput {
  let o = board_fx(in, in.clip.xy, true, front);
  return oit_weighted_fx(o.over, o.emit, particle_place(in).z);
}

@fragment
fn fs_oit_list(in: ParticleOut, @builtin(sample_mask) mask: u32, @builtin(front_facing) front: bool) -> OitOutput {
  let place = particle_place(in);
  oit_leave_out(place);
  let o = board_fx(in, in.clip.xy, true, front);
  oit_store_fx(place, o.over, o.emit, mask, in.oit_key);
  return oit_weighted_fx(o.over, o.emit, place.z);
}

@fragment
fn fs_oit_front(in: ParticleOut, @builtin(front_facing) front: bool) -> OitOutput {
  let place = particle_place(in);
  oit_leave_out(place);
  let o = board_fx(in, in.clip.xy, true, front);
  return oit_hybrid_fx(o.over, o.emit, place);
}

@fragment
fn fs_oit_mark(in: ParticleOut, @builtin(front_facing) front: bool) {
  oit_front_mark(particle_place(in), cover_of(particle_covered(in, board_color(in, front), true)));
}

@fragment
fn fs_reactive(in: ParticleOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
  return particle_mark(particle_covered(in, board_color(in, front), true));
}

@fragment
fn fs_mesh(in: ParticleOut, @builtin(front_facing) front: bool) -> Marked {
  return fx_marked(mesh_fx(in, front), fx_kind(emitter.look));
}

@fragment
fn fs_mesh_oit(in: ParticleOut, @builtin(front_facing) front: bool) -> OitOutput {
  let o = mesh_fx(in, front);
  return oit_weighted_fx(o.over, o.emit, in.clip.z);
}

@fragment
fn fs_mesh_oit_list(in: ParticleOut, @builtin(sample_mask) mask: u32, @builtin(front_facing) front: bool) -> OitOutput {
  oit_leave_out(in.clip);
  let o = mesh_fx(in, front);
  oit_store_fx(in.clip, o.over, o.emit, mask, in.oit_key);
  return oit_weighted_fx(o.over, o.emit, in.clip.z);
}

@fragment
fn fs_mesh_oit_front(in: ParticleOut, @builtin(front_facing) front: bool) -> OitOutput {
  oit_leave_out(in.clip);
  let o = mesh_fx(in, front);
  return oit_hybrid_fx(o.over, o.emit, in.clip);
}

@fragment
fn fs_mesh_oit_mark(in: ParticleOut, @builtin(front_facing) front: bool) {
  oit_front_mark(in.clip, cover_of(particle_covered(in, mesh_color(in, front), true)));
}

@fragment
fn fs_mesh_reactive(in: ParticleOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
  return particle_mark(particle_covered(in, mesh_color(in, front), true));
}

// A puff from the sun (puff_depth.rs): where the ball it stands for begins
// and ends under the fragment, in shares of the box's depth, and its optical
// depth there, less what it scatters straight on (g², delta-Eddington).
fn sun_ball(in: ParticleOut, front: bool) -> vec3<f32> {
  let a = min(board_color(in, front).a, 0.996);
  if (a < 0.004) { discard; }
  let g = emitter.look.y;
  let half = max(0.5 * puff_chord(in), 0.1 * in.depth.y);
  return vec3<f32>(vec2<f32>(in.depth.x - half, in.depth.x + half) / view.cam_forward.w, -log(1.0 - a) * (1.0 - g * g));
}

@fragment
fn fs_sun_span(in: ParticleOut, @builtin(front_facing) front: bool) -> @location(0) vec2<f32> {
  let ball = sun_ball(in, front);
  return vec2<f32>(1.0 - ball.x, ball.y);
}

struct SunPlanes {
  @location(0) near: vec4<f32>,
  @location(1) far: vec4<f32>,
};

// Each plane takes the share of the ball before it. `scene_depth` is the
// span the first draw left.
@fragment
fn fs_sun_planes(in: ParticleOut, @builtin(front_facing) front: bool) -> SunPlanes {
  let ball = sun_ball(in, front);
  let span = textureLoad(scene_depth, vec2<i32>(in.clip.xy), 0).rg;
  let first = 1.0 - span.x;
  let step = (span.y - first) / PUFF_PLANES;
  let deep = max(ball.y - ball.x, 1e-6);
  let near = first + step * vec4<f32>(1.0, 2.0, 3.0, 4.0);
  let far = first + step * vec4<f32>(5.0, 6.0, 7.0, 8.0);
  return SunPlanes(
    ball.z * clamp((near - ball.x) / deep, vec4<f32>(0.0), vec4<f32>(1.0)),
    ball.z * clamp((far - ball.x) / deep, vec4<f32>(0.0), vec4<f32>(1.0)));
}
