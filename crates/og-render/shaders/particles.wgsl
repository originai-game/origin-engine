// Particle draw: one instanced quad per slot of a system's ring (dead slots
// collapse), camera-facing or stretched along the velocity, sized and
// coloured by the emitter's curves, animated through a sprite sheet, and
// softened against the depth prepass. The instance data is the simulation's
// storage buffer or the CPU path's upload as the tick left it; a frame
// between ticks draws each particle where it was at the frame's instant
// (`drawn_particle`) from the emitter's drawn transform. Prepended by frame.wgsl, the
// light tables, lighting.wgsl and area.wgsl (renderer::fluid_shared_source:
// lit particles), noise.wgsl and particle_common.wgsl.
//
// `vs_mesh`/`fs_mesh` draw a mesh per particle instead of a quad (the mesh's
// vertices beside the particle as instance data); `fs_distort` draws a
// billboard as the opaque scene behind it, shifted (heat haze), from the
// main pass's scene copy.
//
// An emitter with an effect material (effect.rs; group 3, effect.wgsl and
// the hook contract prepended) shades through `effect_shade` instead of
// its fixed look; its driven values are evaluated per vertex. A mesh
// particle whose emitter.look.z is 2 is an effect mesh (effect.rs
// EffectMesh): placed whole by the entry's transform, its life the
// particle's.

@group(1) @binding(0) var sprite_tex: texture_2d<f32>;
@group(1) @binding(1) var sprite_sampler: sampler;
@group(2) @binding(0) var<uniform> emitter: EmitterDraw;
@group(2) @binding(1) var<uniform> view: ParticleView;
@group(2) @binding(2) var scene_depth: texture_2d<f32>;
// The opaque scene copied before the transparent draws (white where the pass
// has none: its distortion systems are not drawn there).
@group(2) @binding(3) var scene_color: texture_2d<f32>;

struct ParticleIn {
  @location(0) pos_age: vec4<f32>,
  @location(1) vel_life: vec4<f32>,
  @location(2) misc: vec4<f32>,
};

struct ParticleOut {
  @builtin(position) clip: vec4<f32>,
  @location(0) uv: vec2<f32>,
  @location(1) local: vec2<f32>,
  @location(2) color: vec4<f32>,
  // x: its view depth; y: the radius of the ball a billboard stands for
  // (half its larger side; a trail's half width; 0 for meshes).
  @location(3) depth: vec2<f32>,
  @location(4) world: vec3<f32>,
  @location(5) normal: vec3<f32>,
  // Where the fragment lies on a billboard as drawn (turned by the
  // particle's rotation, along the camera's right and up, a half-size
  // from the centre at 0.5): its lit normal (`ball_normal`). `local` is
  // the corner before the rotation, which the texture and the round dot use.
  @location(6) facing: vec2<f32>,
  // oit.wgsl `oit_key`: the particle and which of its triangles.
  @location(7) @interpolate(flat, either) oit_key: vec2<u32>,
  // The effect material's driven values (effect.wgsl EffectDriven) and
  // the surface's own 0 to 1 coordinates.
  @location(8) @interpolate(flat, either) fx_a: vec4<f32>,
  @location(9) @interpolate(flat, either) fx_b: vec4<f32>,
  @location(10) @interpolate(flat, either) fx_c1: vec4<f32>,
  @location(11) @interpolate(flat, either) fx_c2: vec4<f32>,
  @location(12) shape_uv: vec2<f32>,
  // A blended sheet's next frame (xy) and how far into it (z; 0 without);
  // w the frame `uv` is in on a sheet of more than one (`sheet_frame`), -1
  // elsewhere.
  @location(13) uv_next: vec4<f32>,
};

// Corner `c` (-0.5 to 0.5) of frame `f` on a sheet of `columns` × `rows`.
fn sheet_uv(f: f32, c: vec2<f32>, columns: f32, rows: f32) -> vec2<f32> {
  let col = f % columns;
  let row = floor(f / columns);
  return vec2<f32>((col + c.x + 0.5) / columns, (row + 0.5 - c.y) / rows);
}

// The rectangle (min xy, max zw) of the emitter's sheet frame a fragment
// lies in (ParticleOut's uv_next.w), none (zero) off a sheet.
fn sheet_frame(in: ParticleOut) -> vec4<f32> {
  if (in.uv_next.w < 0.0) { return vec4<f32>(0.0); }
  let size = vec2<f32>(max(emitter.sheet.x, 1.0), max(emitter.sheet.y, 1.0));
  let f = round(in.uv_next.w);
  let at = vec2<f32>(f % size.x, floor(f / size.x)) / size;
  return vec4<f32>(at, at + 1.0 / size);
}

// The particle's texture where the fragment is: a blended sheet's frame
// cross-faded into the next (sampled with the first's gradients, the same
// on every frame of a sheet).
fn particle_tex(in: ParticleOut) -> vec4<f32> {
  let a = textureSample(sprite_tex, sprite_sampler, in.uv);
  if (emitter.sheet2.z < 0.5) { return a; }
  let dx = dpdx(in.uv);
  let dy = dpdy(in.uv);
  if (in.uv_next.z <= 0.0) { return a; }
  let b = textureSampleGrad(sprite_tex, sprite_sampler, in.uv_next.xy, dx, dy);
  return mix(a, b, in.uv_next.z);
}

// A particle's effect inputs: its driven values at life `t`, from its
// random value (misc.w) as bits.
fn particle_effect(o: ptr<function, ParticleOut>, t: f32, random: f32) {
  if (!effect_on()) { return; }
  let d = effect_driven(t, u32(random * 16777216.0) ^ (emitter.info.y * 2246822519u));
  (*o).fx_a = d.a;
  (*o).fx_b = d.b;
  (*o).fx_c1 = d.c1;
  (*o).fx_c2 = d.c2;
}

fn particle_driven(in: ParticleOut) -> EffectDriven {
  var d: EffectDriven;
  d.a = in.fx_a;
  d.b = in.fx_b;
  d.c1 = in.fx_c1;
  d.c2 = in.fx_c2;
  return d;
}

fn vs_billboard(vi: u32, p: ParticleIn, res_scale: f32) -> ParticleOut {
  var o: ParticleOut;
  let d = drawn_particle(p.pos_age, p.vel_life);
  if (!d.alive) {
    o.clip = vec4<f32>(2.0, 2.0, 2.0, 1.0);
    return o;
  }
  let q = quad_corner(vi);
  let c = vec2<f32>(
    mix(emitter.crop.x, emitter.crop.z, q.x) - 0.5,
    0.5 - mix(emitter.crop.w, emitter.crop.y, q.y),
  );
  let corner = c - emitter.pivot.xy;
  o.oit_key = oit_key4(p.pos_age, vec3<f32>(f32(vi / 3u), p.misc.x, 0.0));
  let age = d.age;
  let t = clamp(age / max(p.vel_life.w, 1e-6), 0.0, 1.0);
  let size = particle_size(p.misc.x, t);
  var center = d.pos;
  var vel = p.vel_life.xyz;
  if (emitter.sheet2.w > 0.5) {
    center = (emitter.transform * vec4<f32>(center, 1.0)).xyz;
    vel = (emitter.transform * vec4<f32>(vel, 0.0)).xyz;
  }
  var right = view.cam_right.xyz;
  var up = view.cam_up.xyz;
  var offset: vec3<f32>;
  let v2 = vec2<f32>(dot(vel, right), dot(vel, up));
  let speed = length(v2);
  let align = particle_align();
  // What of a pixel's width a streak covers: 1 for one a pixel wide or
  // more (below).
  var coverage = 1.0;
  var centered_offset = vec3<f32>(0.0);
  if (align == 1u && speed > 1e-4) {
    let axis = v2 / speed;
    let len = size.y + speed * emitter.render.y;
    let along = right * axis.x + up * axis.y;
    let across = right * -axis.y + up * axis.x;
    // A streak narrower than a pixel (a raindrop, a far spark) is drawn a
    // pixel wide at the share of it it covers (Persson's phone-wire
    // anti-aliasing, 2011): thinner than that it would fall between the
    // pixel centres and flicker in and out along its length.
    let at = view.view_proj * vec4<f32>(center, 1.0);
    let per_unit = abs((view.view_proj * vec4<f32>(up, 0.0)).y) * (view.screen.y / res_scale);
    let pixel = 2.0 * max(at.w, 1e-4) / max(per_unit, 1e-6);
    let width = max(size.x, pixel);
    coverage = size.x / width;
    offset = along * (corner.y * len) + across * (corner.x * width);
    centered_offset = along * (c.y * len) + across * (c.x * width);
  } else {
    if (align >= 2u) {
      let b = particle_basis(align, center);
      right = b[0];
      up = b[1];
    }
    let rot = particle_rotation(p.misc, age, p.vel_life.w, t);
    let cs = cos(rot);
    let sn = sin(rot);
    // The height as a share of the width: exactly 1 for a square one,
    // whose corner is then the same arithmetic as before heights.
    let aspect = size.y / max(size.x, 1e-6);
    let cy = corner.y * aspect;
    offset = (right * (corner.x * cs - cy * sn) + up * (corner.x * sn + cy * cs)) * size.x;
    let ccy = c.y * aspect;
    centered_offset = (right * (c.x * cs - ccy * sn) + up * (c.x * sn + ccy * cs)) * size.x;
  }
  let world = center + offset;
  o.clip = frame.view_proj * vec4<f32>(world, 1.0);
  // Keep lit billboard normal centred on the quad regardless of pivot offset or rotation.
  o.facing = vec2<f32>(dot(centered_offset, right), dot(centered_offset, up)) / max(max(size.x, size.y), 1e-6);
  // The sprite sheet frame.
  let columns = max(emitter.sheet.x, 1.0);
  let rows = max(emitter.sheet.y, 1.0);
  let frames = max(emitter.sheet.z, 1.0);
  let mode = u32(emitter.sheet.w);
  // Where it is in the frames played so far (a blended sheet fades by
  // its fraction into the next; one playing once holds its last frame).
  var played = 0.0;
  var total = frames;
  if (mode == 1u) {
    let cycles = max(emitter.sheet2.x, 0.0);
    total = max(cycles * frames, 1.0);
    played = clamp(t * cycles * frames, 0.0, max(total - 1e-4, 0.0));
  }
  if (mode == 2u) { played = age * max(emitter.sheet2.x, 0.0); }
  var f = floor(played) % frames;
  if (mode == 3u) { f = min(floor(p.misc.w * frames), frames - 1.0); }
  o.uv = sheet_uv(f, c, columns, rows);
  var fade = 0.0;
  if (emitter.sheet2.z > 0.5 && (mode == 1u || mode == 2u)) {
    fade = fract(played);
    if (mode == 1u && played >= total - 1.0) { fade = 0.0; }
  }
  o.uv_next = vec4<f32>(sheet_uv((f + 1.0) % frames, c, columns, rows), fade, select(-1.0, f, frames > 1.0));
  // A streak drawn wider than it is keeps its own width's place across
  // it (its round fall-off across a pixel-wide quad left it dashed), and
  // along it: a drop crossing the exposure at its speed is as bright all
  // along its streak, its ends rounded over its own width, which is under
  // a pixel (the dot's fall-off along it drew a short dash).
  o.local = c * coverage;
  o.shape_uv = vec2<f32>(c.x + 0.5, 0.5 - c.y);
  particle_effect(&o, t, p.misc.w);
  o.color = color_curve(t, p.misc.w) * emitter.color;
  o.color.a *= coverage;
  o.depth = vec2<f32>(dot(world - view.cam_pos.xyz, view.cam_forward.xyz), 0.5 * max(size.x, size.y));
  o.world = world;
  o.normal = -view.cam_forward.xyz;
  return o;
}

@vertex
fn vs(@builtin(vertex_index) vi: u32, p: ParticleIn) -> ParticleOut {
  return vs_billboard(vi, p, 1.0);
}

@vertex
fn vs_half(@builtin(vertex_index) vi: u32, p: ParticleIn) -> ParticleOut {
  return vs_billboard(vi, p, 2.0);
}

// A rough white surface: what a lit particle's light falls on.
fn particle_surface(n: vec3<f32>) -> Surface {
  var s: Surface;
  s.albedo = vec3<f32>(1.0);
  s.metallic = 0.0;
  s.roughness = 1.0;
  s.f0 = vec3<f32>(0.04);
  s.coat = 0.0;
  s.coat_roughness = 1.0;
  s.coat_normal = n;
  return s;
}

// The light a particle at `p` with normal `n` receives (emitter.look.x),
// sent out along `v`: the sun with its cascades (one bilinear lookup: a
// particle's penumbra is its own softness), the image-based light, the
// cluster's local lights, on a rough white surface.
fn particle_light(frag: vec2<f32>, p: vec3<f32>, n: vec3<f32>, v: vec3<f32>) -> vec3<f32> {
  let s = particle_surface(n);
  let l = normalize(frame.light_dir.xyz);
  let n_dot_l = max(dot(n, l), 0.0);
  var shadow = 1.0;
  if (frame.light_dir.w > 0.5) { shadow = cascade_shadow_lookup(p, n, n_dot_l, false); }
  // The caustics, the local lights and the diffuse light around it, as
  // every lit surface's (surface_shade.wgsl).
  let at = ShadeAt(p, n, n, v, frag, false, false, false);
  return surface_matte(s, at, brdf(s, n, v, l) * frame.light_color.rgb * shadow, n_dot_l * shadow);
}

// How forwards a lit puff scatters (Henyey-Greenstein's g): smoke, dust
// and steam send most of the light they scatter on along its way.
const PUFF_G: f32 = 0.55;

// The share of a Henyey-Greenstein phase of asymmetry `g` that scatters
// into the forward hemisphere (its integral over it).
fn hg_forward_share(g: f32) -> f32 {
  if (abs(g) < 1e-3) { return 0.5; }
  return (1.0 + g) / (2.0 * g) * (1.0 - (1.0 - g) / sqrt(1.0 + g * g));
}

// The sun's visibility over a lit puff (`p` a point on it, `n` its
// normal there, `r` its ball's radius): the cascades' shadow averaged over
// three points round it at half its radius, square to the light (the
// first towards the eye's up). A puff is a volume: a shadow's edge
// shades the share of it the edge crosses, instead of slicing every puff
// at one hard line.
fn puff_shadow(p: vec3<f32>, n: vec3<f32>, n_dot_l: f32, l: vec3<f32>, r: f32) -> f32 {
  if (frame.light_dir.w <= 0.5) { return 1.0; }
  var up = view.cam_up.xyz - l * dot(view.cam_up.xyz, l);
  if (dot(up, up) < 1e-4) { up = view.cam_right.xyz - l * dot(view.cam_right.xyz, l); }
  up = normalize(up) * (0.5 * r);
  let across = cross(l, up);
  // cos and sin of 90°, 210° and 330°.
  let side = 0.8660254;
  return (cascade_shadow_lookup(p + up, n, n_dot_l, false)
    + cascade_shadow_lookup(p - 0.5 * up - side * across, n, n_dot_l, false)
    + cascade_shadow_lookup(p - 0.5 * up + side * across, n, n_dot_l, false)) / 3.0;
}

// The light a lit puff (a billboard that is not a streak) sends to the
// eye along `v` at `p`: a ball of scattering medium of radius `r`, `n` its
// normal there (`ball_normal`), `a` its opacity along the view there.
// Opaque, it is a matte ball (`particle_light`'s light); thinner, light
// passes through it, so it also takes what arrives on its far side,
// scattered forwards (PUFF_G):
// - the sun through its body, Beer-Lambert along the chord from the point
//   to the light (2r(-n.l) of the 2r it is thick along the view, at the
//   optical depth its opacity gives), so a backlit puff's thin rim glows
//   and its thick middle shades itself;
// - the diffuse light around it from beyond it as well as from the eye's
//   side, so in a shadow it keeps the sky behind it.
// The sun reaches it as `puff_shadow` lets it.
fn puff_light(frag: vec2<f32>, p: vec3<f32>, n: vec3<f32>, v: vec3<f32>, a: f32, r: f32) -> vec3<f32> {
  let s = particle_surface(n);
  let l = normalize(frame.light_dir.xyz);
  let n_dot_l = max(dot(n, l), 0.0);
  let shadow = puff_shadow(p, n, n_dot_l, l, r);
  let at = ShadeAt(p, n, n, v, frag, false, false, false);
  let sun = frame.light_color.rgb * shadow;
  let direct = surface_direct(s, at, brdf(s, n, v, l) * sun, n_dot_l * shadow);
  let thin = 1.0 - clamp(a, 0.0, 1.0);
  let through = pow(max(thin, 1e-4), max(-dot(n, l), 0.0));
  let forward = sun_cloud_restore(p) * sun * hg_phase(clamp(dot(-v, l), -1.0, 1.0), PUFF_G) * through;
  let front = surface_irradiance(at, n, gi_sample_at(p, n));
  let behind = ShadeAt(p, -n, -n, v, frag, false, false, false);
  let back = surface_irradiance(behind, -n, gi_sample_at(p, -n));
  let f = hg_forward_share(PUFF_G) * thin;
  return direct + forward + front * (1.0 - f) + back * f;
}

// A smooth lit mesh particle (emitter.look.w, its roughness, below 1):
// evaluates diffuse (premultiplied by c.a) and dielectric specular (at full
// strength) in a single `surface_shade` pass, raising alpha to carry bright
// glints on clear shards without duplicating shadow or cluster light loops.
fn particle_gloss(frag: vec2<f32>, p: vec3<f32>, n: vec3<f32>, c: vec4<f32>, rough: f32) -> vec4<f32> {
  var s: Surface;
  s.albedo = c.rgb * c.a;
  s.metallic = 0.0;
  s.roughness = clamp(rough, 0.02, 1.0);
  s.f0 = vec3<f32>(0.04);
  s.coat = 0.0;
  s.coat_roughness = 1.0;
  s.coat_normal = n;
  let v = toward_eye(p);
  let l = normalize(frame.light_dir.xyz);
  let n_dot_l = max(dot(n, l), 0.0);
  var shadow = 1.0;
  if (frame.light_dir.w > 0.5) { shadow = cascade_shadow_lookup(p, n, n_dot_l, false); }
  let at = ShadeAt(p, n, n, v, frag, false, false, false);
  let sun_total = brdf(s, n, v, l) * frame.light_color.rgb * shadow;
  let lit = surface_shade(s, at, StyleSun(sun_total, 1.0), n_dot_l * shadow, vec3<f32>(0.0), 1.0, 1.0);
  var spec_s = s;
  spec_s.albedo = vec3<f32>(0.0);
  let spec = lit.specular + brdf(spec_s, n, v, l) * sun_radiance_at(p) * shadow;
  let a = clamp(c.a + max(spec.r, max(spec.g, spec.b)), 0.0, 1.0);
  if (a <= 0.0) { return vec4<f32>(0.0); }
  return vec4<f32>((lit.direct + lit.diffuse + lit.specular) / a, a);
}

// A billboard's normal at `facing` (ParticleOut's, the rotation applied:
// a puff's lit side faces the light whatever its spin): a ball facing the
// camera, so a lit puff shades away from the light. The ball spans the middle of the quad (its rim at
// 0.6 of the half-size), where a soft texture is still dense: a ball as
// wide as the quad tilts only at the edges, which a puff's alpha has
// already faded, and both sides then read alike.
// A particle's trail (CpuParticles::trail): its samples, one instance per
// particle beside it.
struct TrailIn {
  @location(3) s0: vec4<f32>,
  @location(4) s1: vec4<f32>,
  @location(5) s2: vec4<f32>,
  @location(6) s3: vec4<f32>,
  @location(7) s4: vec4<f32>,
  @location(8) s5: vec4<f32>,
  @location(9) s6: vec4<f32>,
  @location(10) s7: vec4<f32>,
};

const TRAIL_POINTS: u32 = 8u;

// Point `k` of a particle's trail: 0 where it is drawn (`head`), then its
// samples newest first (emitter.trail.w the newest's ring index); xyz its
// place in the simulation space, w its age in seconds at the drawn instant.
// A sample taken since the drawn instant (between ticks) lies ahead of the
// head: it is drawn at the head.
fn trail_point(ring: ptr<function, array<vec4<f32>, 8>>, head: vec3<f32>, k: u32) -> vec4<f32> {
  if (k == 0u) { return vec4<f32>(head, 0.0); }
  let newest = u32(emitter.trail.w + 0.5);
  let i = (newest + TRAIL_POINTS - (k - 1u) % TRAIL_POINTS) % TRAIL_POINTS;
  let age = emitter.counts2.z + f32(k - 1u) * emitter.trail.z;
  let back = emitter.pivot.z;
  if (back < 0.0) {
    let drawn_age = age + back;
    if (drawn_age < 0.0) { return vec4<f32>(head, 0.0); }
    return vec4<f32>((*ring)[i].xyz, drawn_age);
  }
  return vec4<f32>((*ring)[i].xyz, age);
}

// A particle's trail: a camera-facing strip through where it is and its
// samples (TRAIL_POINTS segments of a quad each), cut where it is
// emitter.trail.x seconds old, its width (a share emitter.trail.y of the
// particle's) and alpha falling to nothing there. u runs along it from
// the particle, v across; `local` across, for the untextured round fall
// off.
@vertex
fn vs_trail(@builtin(vertex_index) vi: u32, p: ParticleIn, h: TrailIn) -> ParticleOut {
  var o: ParticleOut;
  o.clip = vec4<f32>(2.0, 2.0, 2.0, 1.0);
  let d = drawn_particle(p.pos_age, p.vel_life);
  if (!d.alive) { return o; }
  var ring = array<vec4<f32>, 8>(h.s0, h.s1, h.s2, h.s3, h.s4, h.s5, h.s6, h.s7);
  let life = emitter.trail.x;
  let c = quad_corner(vi);
  let seg = vi / 6u;
  let head = d.pos;
  let a = trail_point(&ring, head, seg);
  var b = trail_point(&ring, head, seg + 1u);
  if (a.w >= life) { return o; }
  if (b.w > life) {
    b = vec4<f32>(mix(a.xyz, b.xyz, (life - a.w) / max(b.w - a.w, 1e-6)), life);
  }
  // c.y: the segment's end nearer the particle (0) or its far one.
  let k = seg + u32(c.y > 0.5);
  let at = select(a, b, c.y > 0.5);
  // Its direction there: between the points either side.
  var tangent = trail_point(&ring, head, max(k, 1u) - 1u).xyz
    - trail_point(&ring, head, min(k + 1u, TRAIL_POINTS)).xyz;
  // Where a sample lies on the particle (taken this tick), the way it
  // moves; else the camera's right below.
  if (dot(tangent, tangent) < 1e-12) { tangent = p.vel_life.xyz; }
  var pos = at.xyz;
  if (emitter.sheet2.w > 0.5) {
    pos = (emitter.transform * vec4<f32>(pos, 1.0)).xyz;
    tangent = (emitter.transform * vec4<f32>(tangent, 0.0)).xyz;
  }
  let t = clamp(d.age / max(p.vel_life.w, 1e-6), 0.0, 1.0);
  let fade = 1.0 - clamp(at.w / life, 0.0, 1.0);
  let width = particle_size(p.misc.x, t).x * emitter.trail.y * fade;
  let side = cross(tangent, toward_eye(pos));
  let across = select(view.cam_right.xyz, normalize(side), dot(side, side) > 1e-12);
  let world = pos + across * ((c.x - 0.5) * width);
  o.clip = frame.view_proj * vec4<f32>(world, 1.0);
  o.uv = vec2<f32>(at.w / life, c.x);
  o.uv_next = vec4<f32>(0.0, 0.0, 0.0, -1.0);
  o.local = vec2<f32>(c.x - 0.5, 0.0);
  o.facing = o.local;
  o.shape_uv = o.uv;
  o.oit_key = oit_key4(p.pos_age, vec3<f32>(f32(vi / 3u), p.misc.x, 1.0));
  particle_effect(&o, t, p.misc.w);
  o.color = color_curve(t, p.misc.w) * emitter.color;
  o.color.a *= fade;
  o.depth = vec2<f32>(dot(world - view.cam_pos.xyz, view.cam_forward.xyz), 0.5 * width);
  o.world = world;
  o.normal = toward_eye(world);
  return o;
}

// How its quads face: 0 the camera, 1 along the velocity, 2 upright on
// the emitter's axis, 3 across it.
fn particle_align() -> u32 {
  return u32(emitter.render.x + 0.5);
}

// An upright or facing particle's right, up and normal (towards the eye
// for an upright one) at `center`, in the world.
fn particle_basis(align: u32, center: vec3<f32>) -> mat3x3<f32> {
  let axis = normalize((emitter.transform * vec4<f32>(emitter.axis.xyz, 0.0)).xyz);
  if (align == 2u) {
    let side = cross(axis, toward_eye(center));
    // Seen along its axis it has no side to turn to: the camera's right.
    let right = select(view.cam_right.xyz, normalize(side), dot(side, side) > 1e-8);
    return mat3x3<f32>(right, axis, cross(right, axis));
  }
  // Up: the emitter's +y laid into the plane, else its +x.
  let ey = (emitter.transform * vec4<f32>(0.0, 1.0, 0.0, 0.0)).xyz;
  let ex = (emitter.transform * vec4<f32>(1.0, 0.0, 0.0, 0.0)).xyz;
  var up = ey - axis * dot(ey, axis);
  if (dot(up, up) < 1e-6 * dot(ey, ey)) { up = ex - axis * dot(ex, axis); }
  up = normalize(up);
  return mat3x3<f32>(cross(up, axis), up, axis);
}

fn ball_normal(local: vec2<f32>) -> vec3<f32> {
  var q = local * (2.0 / 0.6);
  let r = length(q);
  if (r > 1.0) { q = q / r; }
  let z = sqrt(max(1.0 - dot(q, q), 0.0));
  return normalize(view.cam_right.xyz * q.x + view.cam_up.xyz * q.y - view.cam_forward.xyz * (z + 0.1));
}

struct MeshIn {
  @location(5) position: vec3<f32>,
  @location(6) normal: vec3<f32>,
  @location(7) color: vec4<f32>,
  @location(8) uv: vec2<f32>,
};

// Rotates `v` by `angle` about the unit `axis` (Rodrigues).
fn rotate(v: vec3<f32>, axis: vec3<f32>, angle: f32) -> vec3<f32> {
  let c = cos(angle);
  let s = sin(angle);
  return v * c + cross(axis, v) * s + axis * dot(axis, v) * (1.0 - c);
}

@vertex
fn vs_mesh(p: ParticleIn, m: MeshIn) -> ParticleOut {
  var o: ParticleOut;
  let d = drawn_particle(p.pos_age, p.vel_life);
  if (!d.alive) {
    o.clip = vec4<f32>(2.0, 2.0, 2.0, 1.0);
    return o;
  }
  let age = d.age;
  let t = clamp(age / max(p.vel_life.w, 1e-6), 0.0, 1.0);
  let size = particle_size(p.misc.x, t);
  var center = d.pos;
  var vel = p.vel_life.xyz;
  if (emitter.sheet2.w > 0.5) {
    center = (emitter.transform * vec4<f32>(center, 1.0)).xyz;
    vel = (emitter.transform * vec4<f32>(vel, 0.0)).xyz;
  }
  var pos = m.position * vec3<f32>(size.x, size.y, size.x);
  var nrm = m.normal;
  let speed = length(vel);
  let align = particle_align();
  if (align >= 2u) {
    // Its own +z across the quad's plane, spun about it by its rotation.
    let b = particle_basis(align, center);
    let rot = particle_rotation(p.misc, age, p.vel_life.w, t);
    let z = vec3<f32>(0.0, 0.0, 1.0);
    pos = rotate(pos, z, rot);
    nrm = rotate(nrm, z, rot);
    pos = b[0] * pos.x + b[1] * pos.y + b[2] * pos.z;
    nrm = b[0] * nrm.x + b[1] * nrm.y + b[2] * nrm.z;
  } else if (align == 1u && speed > 1e-4) {
    // +y along the velocity, stretched by the speed.
    let y = vel / speed;
    var x = cross(y, vec3<f32>(0.0, 0.0, 1.0));
    if (dot(x, x) < 1e-6) { x = cross(y, vec3<f32>(1.0, 0.0, 0.0)); }
    x = normalize(x);
    let z = cross(x, y);
    let stretch = 1.0 + speed * emitter.render.y / max(size.y, 1e-4);
    pos = x * pos.x + y * (pos.y * stretch) + z * pos.z;
    nrm = x * nrm.x + y * (nrm.y / stretch) + z * nrm.z;
  } else {
    // Tumbling about an axis of its own (its random value).
    let a = p.misc.w * 43.758;
    let axis = normalize(vec3<f32>(sin(a), cos(a * 1.7), sin(a * 2.3 + 1.0)) + vec3<f32>(1e-3, 0.0, 0.0));
    let rot = particle_rotation(p.misc, age, p.vel_life.w, t);
    pos = rotate(pos, axis, rot);
    nrm = rotate(nrm, axis, rot);
  }
  let world = center + pos;
  o.clip = frame.view_proj * vec4<f32>(world, 1.0);
  o.uv = m.uv;
  o.uv_next = vec4<f32>(0.0, 0.0, 0.0, -1.0);
  o.local = vec2<f32>(0.0);
  o.shape_uv = m.uv;
  o.oit_key = oit_key4(p.pos_age, vec3<f32>(p.misc.x, p.misc.w, 2.0));
  particle_effect(&o, t, p.misc.w);
  o.color = color_curve(t, p.misc.w) * emitter.color * m.color;
  o.depth = vec2<f32>(dot(world - view.cam_pos.xyz, view.cam_forward.xyz), 0.0);
  o.world = world;
  o.normal = normalize(nrm);
  return o;
}

// The scene's view depth behind a fragment minus its own, through the
// soft distance. Where the emitter has none: 1 in a pass that tests the
// depth itself (`depth_tested`), else 0 behind the scene and 1 before it
// (the half-resolution pass, which has no depth attachment).
fn particle_soft(in: ParticleOut, depth_tested: bool) -> f32 {
  if (emitter.render.z <= 0.0 && depth_tested) { return 1.0; }
  // Clamped: a pass without a depth of its own binds a 1x1 far plane.
  let at = min(vec2<i32>(in.clip.xy), vec2<i32>(textureDimensions(scene_depth)) - vec2<i32>(1));
  let scene = textureLoad(scene_depth, at, 0).r;
  if (emitter.render.z <= 0.0) { return select(0.0, 1.0, scene >= in.depth.x); }
  return clamp((scene - in.depth.x) / emitter.render.z, 0.0, 1.0);
}

// The effect material's colour for a particle fragment (`shape` its
// untextured falloff).
fn particle_effect_color(in: ParticleOut, shape: f32, normal: vec3<f32>) -> vec4<f32> {
  var f: EffectFragment;
  f.uv = in.uv;
  f.shape_uv = in.shape_uv;
  f.frame = sheet_frame(in);
  f.color = in.color;
  f.shape = shape;
  f.profile = 1.0;
  f.textured = emitter.sheet2.y;
  f.world = in.world;
  f.normal = normal;
  f.driven = particle_driven(in);
  return effect_shade(f, sprite_tex);
}

// The system's hue turn (og.Vfx.hue) on the colour it draws, before light
// and fog; none at 0, so an unturned system draws exactly as it did.
fn particle_hue(c: vec4<f32>) -> vec4<f32> {
  if (emitter.counts2.y == 0.0) { return c; }
  return vec4<f32>(hue_rotate(c.rgb, emitter.counts2.y), c.a);
}

fn is_alpha_blend() -> bool {
  return abs(emitter.render.w - 1.0) < 0.5;
}

fn mesh_fragment(in: ParticleOut) -> vec4<f32> {
  let tex = particle_tex(in);
  let n = normalize(in.normal);
  var c: vec4<f32>;
  if (effect_on()) {
    c = particle_hue(particle_effect_color(in, 1.0, n));
  } else {
    var base = in.color;
    if (emitter.sheet2.y > 0.5) {
      base *= tex;
    }
    c = particle_hue(base);
  }
  c.a *= particle_soft(in, true);
  let albedo = c.rgb;
  if (emitter.look.x > 0.5 && emitter.look.w < 1.0) {
    c = particle_gloss(in.clip.xy, in.world, n, c, emitter.look.w);
  } else if (emitter.look.x > 0.5) {
    c = vec4<f32>(c.rgb * particle_light(in.clip.xy, in.world, n, toward_eye(in.world)), c.a);
  }
  // Translucency: the share of the light on the far side (the sun with its
  // shadow, the sky, local lights) that passes through a thin piece.
  let through = emitter.counts2.w;
  if (emitter.look.x > 0.5 && through > 0.0) {
    c = vec4<f32>(c.rgb + albedo * through * particle_light(in.clip.xy, in.world, -n, toward_eye(in.world)), c.a);
  }
  c = fx_fog(c, in.world, in.clip.xy, is_alpha_blend());
  if (c.a <= 0.0) { discard; }
  if (frame.light_color.w > 0.5) { return debug_unsupported(in.clip.xy); }
  return blend_out(c);
}

@fragment
fn fs_mesh(in: ParticleOut) -> Marked {
  return marked(mesh_fragment(in), particle_blend());
}

@fragment
fn fs_mesh_oit(in: ParticleOut) -> OitOutput {
  return oit_weighted(mesh_fragment(in), in.clip.z);
}

@fragment
fn fs_mesh_oit_list(in: ParticleOut, @builtin(sample_mask) mask: u32) -> OitOutput {
  let c = mesh_fragment(in);
  oit_store(in.clip, c, mask, in.oit_key);
  return oit_weighted(c, in.clip.z);
}

@fragment
fn fs_mesh_oit_front(in: ParticleOut) -> OitOutput {
  let c = mesh_fragment(in);
  return oit_hybrid(c, in.clip);
}

@fragment
fn fs_mesh_oit_mark(in: ParticleOut) {
  let tex = particle_tex(in);
  var a: f32;
  if (effect_on()) {
    a = particle_effect_color(in, 1.0, normalize(in.normal)).a;
  } else {
    a = in.color.a;
    if (emitter.sheet2.y > 0.5) {
      a *= tex.a;
    }
  }
  a *= particle_soft(in, true);
  if (a <= 0.0) { discard; }
  oit_front_mark(in.clip, a);
}

// Distortion: the scene copy behind the particle, shifted along the
// texture's red and green (a normal map), an EffectMaterial, or a smooth
// wavering field in screen space that rises over time (heat haze).
// Samples the scene copy bilinearly and rejects shifted taps that lie on a
// foreground surface in front of the distortion particle.
@fragment
fn fs_distort(in: ParticleOut) -> Marked {
  return marked(distort_fragment(in), 1u);
}

fn distort_fragment(in: ParticleOut) -> vec4<f32> {
  let tex = particle_tex(in);
  let r = length(in.local) * 2.0;
  let soft_dot = smoothstep(0.0, 0.6, clamp(1.0 - r, 0.0, 1.0));
  let size_f = max(vec2<f32>(textureDimensions(scene_color)), vec2<f32>(1.0));
  var bend: vec2<f32>;
  var w: f32;
  if (effect_on()) {
    let fx = particle_effect_color(in, soft_dot, ball_normal(in.facing));
    w = fx.a;
    if ((effect.flags.x & FX_MAIN) != 0u || emitter.sheet2.y > 0.5) {
      bend = fx.rg * 2.0 - 1.0;
    } else {
      let cells = in.clip.xy / size_f.y * 18.0;
      let q = vec3<f32>(cells.x, cells.y + frame.time.x * 1.2, frame.time.x * 0.6);
      bend = vec2<f32>(value_noise3(q, 11u), value_noise3(q, 23u)) * 2.0 - 1.0;
    }
  } else if (emitter.sheet2.y > 0.5) {
    bend = tex.rg * 2.0 - 1.0;
    w = in.color.a * tex.a;
  } else {
    w = in.color.a * soft_dot;
    let cells = in.clip.xy / size_f.y * 18.0;
    let q = vec3<f32>(cells.x, cells.y + frame.time.x * 1.2, frame.time.x * 0.6);
    bend = vec2<f32>(value_noise3(q, 11u), value_noise3(q, 23u)) * 2.0 - 1.0;
  }
  w *= particle_soft(in, true);
  if (w <= 0.0) { discard; }
  if (frame.light_color.w > 0.5) { return debug_unsupported(in.clip.xy); }
  // Screen rows run down: the bend's +y is up.
  let shift = vec2<f32>(bend.x, -bend.y) * emitter.look.y * size_f.y * w;
  let target_px = clamp(in.clip.xy + shift, vec2<f32>(0.5), size_f - vec2<f32>(0.5));
  let d_size = vec2<i32>(textureDimensions(scene_depth));
  let d_at = clamp(
    vec2<i32>(target_px * (vec2<f32>(d_size) / size_f)),
    vec2<i32>(0),
    max(d_size - vec2<i32>(1), vec2<i32>(0)),
  );
  let refracted_depth = textureLoad(scene_depth, d_at, 0).r;
  let safe_px = select(in.clip.xy, target_px, refracted_depth + 0.05 >= in.depth.x);
  let half_tex = vec2<f32>(0.5) / size_f;
  let uv = clamp(safe_px / size_f, half_tex, vec2<f32>(1.0) - half_tex);
  return vec4<f32>(textureSampleLevel(scene_color, sprite_sampler, uv, 0.0).rgb, clamp(w, 0.0, 1.0));
}

// The colour and, in the main pass under TAA, the mark in the reactive
// target of its blend (oit.wgsl `marked`).
@fragment
fn fs(in: ParticleOut) -> Marked {
  return marked(particle_fragment(in, in.clip.xy, true), particle_blend());
}

// Its blend as oit.wgsl `reactive_of` numbers it.
fn particle_blend() -> u32 {
  return u32(emitter.render.w + 0.5);
}

// A system's mark in the reactive pass (post/reactive.rs) on a device
// without a second colour target, cheaply: its texture's and colour's
// alpha, its unlit colour's light, its soft fade; no lighting, no effect
// shading, no fog (oit.wgsl `reactive_of` by its blend).
fn particle_mark(in: ParticleOut) -> vec4<f32> {
  var c = in.color;
  if (emitter.sheet2.y > 0.5) {
    c *= particle_tex(in);
  } else {
    let dot_d = clamp(1.0 - length(in.local) * 2.0, 0.0, 1.0);
    c.a *= dot_d * dot_d;
  }
  c.a *= particle_soft(in, true);
  return reactive_of(blend_out(c), particle_blend());
}

@fragment
fn fs_reactive(in: ParticleOut) -> @location(0) vec4<f32> {
  return particle_mark(in);
}

@fragment
fn fs_mesh_reactive(in: ParticleOut) -> @location(0) vec4<f32> {
  var c = in.color;
  if (emitter.sheet2.y > 0.5) {
    c *= particle_tex(in);
  }
  c.a *= particle_soft(in, true);
  return reactive_of(blend_out(c), particle_blend());
}

// A distortion's mark: how much it bends, as the scene drawn over it.
@fragment
fn fs_distort_reactive(in: ParticleOut) -> @location(0) vec4<f32> {
  let r = length(in.local) * 2.0;
  let soft_dot = smoothstep(0.0, 0.6, clamp(1.0 - r, 0.0, 1.0));
  return reactive_of(vec4<f32>(0.0, 0.0, 0.0, in.color.a * soft_dot * particle_soft(in, true)), 1u);
}

// The half-resolution particle pass: scene_depth is bound at half resolution
// (matching in.clip.xy), while clustered lighting and froxel UVs expect
// full-resolution pixel coordinates. No depth attachment: the scene hides
// a particle through `particle_soft`.
@fragment
fn fs_half(in: ParticleOut) -> @location(0) vec4<f32> {
  return particle_fragment(in, in.clip.xy * 2.0, false);
}

// An alpha system in the main camera's order-independent passes (oit.rs).
@fragment
fn fs_oit(in: ParticleOut) -> OitOutput {
  return oit_weighted(particle_fragment(in, in.clip.xy, true), in.clip.z);
}

@fragment
fn fs_oit_list(in: ParticleOut, @builtin(sample_mask) mask: u32) -> OitOutput {
  let c = particle_fragment(in, in.clip.xy, true);
  oit_store(in.clip, c, mask, in.oit_key);
  return oit_weighted(c, in.clip.z);
}

@fragment
fn fs_oit_front(in: ParticleOut) -> OitOutput {
  let c = particle_fragment(in, in.clip.xy, true);
  return oit_hybrid(c, in.clip);
}

@fragment
fn fs_oit_mark(in: ParticleOut) {
  let tex = particle_tex(in);
  let dot_d = clamp(1.0 - length(in.local) * 2.0, 0.0, 1.0);
  var a = in.color.a;
  if (effect_on()) {
    a = particle_effect_color(in, dot_d * dot_d, ball_normal(in.facing)).a;
  } else if (emitter.sheet2.y > 0.5) {
    a *= tex.a;
  } else {
    a *= dot_d * dot_d;
  }
  a *= particle_soft(in, true);
  if (a <= 0.0) { discard; }
  oit_front_mark(in.clip, a);
}

// A billboard's or trail's colour (`depth_tested`: as `particle_soft`).
// What shows of it is known before its light: a fragment that shows
// nothing ends there, before a lit system's light is computed.
fn particle_fragment(in: ParticleOut, light_frag: vec2<f32>, depth_tested: bool) -> vec4<f32> {
  let tex = particle_tex(in);
  // No texture: a soft round dot.
  let dot_d = clamp(1.0 - length(in.local) * 2.0, 0.0, 1.0);
  var c = in.color;
  if (effect_on()) {
    // A billboard faces the eye: its normal turns out towards its rim,
    // so a fresnel fade reads it as a soft ball.
    c = particle_effect_color(in, dot_d * dot_d, ball_normal(in.facing));
  } else if (emitter.sheet2.y > 0.5) {
    c *= tex;
  } else {
    c.a *= dot_d * dot_d;
  }
  c = particle_hue(c);
  let soft = particle_soft(in, depth_tested);
  if (c.a * soft <= 0.0) { discard; }
  if (emitter.look.x > 0.5) {
    // A streak along its velocity is a drop drawn through the exposure: a
    // lens that shows the eye what lies beyond it, the light of the wide
    // field behind it (Garg and Nayar, 2006), so it takes the light of the
    // hemisphere facing away from the eye as that light leaves it, along
    // its normal. (Graded towards the eye it would be a surface seen from
    // behind, and Fresnel's grazing term would turn away the very light
    // behind it: the sun and the lamps it passes.)
    let v = toward_eye(in.world);
    var light: vec3<f32>;
    if (particle_align() == 1u) {
      light = particle_light(light_frag, in.world, -v, -v);
    } else {
      light = puff_light(light_frag, in.world, ball_normal(in.facing), v, c.a * soft, in.depth.y);
    }
    c = vec4<f32>(c.rgb * light, c.a);
  }
  c.a *= soft;
  // Fog can only thin it further: a fragment fogged to nothing blends to
  // nothing (alpha 0 under every particle blend).
  c = fx_fog(c, in.world, light_frag, is_alpha_blend());
  if (frame.light_color.w > 0.5 && c.a > 0.0) { return debug_unsupported(in.clip.xy); }
  return blend_out(c);
}

// The colour a multiply system's blend (Dst times it) needs: its own,
// mixed towards white as its alpha falls, so a faint one changes little.
fn blend_out(c: vec4<f32>) -> vec4<f32> {
  if (emitter.render.w < 2.5) { return c; }
  return vec4<f32>(mix(vec3<f32>(1.0), c.rgb, clamp(c.a, 0.0, 1.0)), c.a);
}

