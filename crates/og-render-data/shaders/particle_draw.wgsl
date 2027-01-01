// Particle draws (particles_gpu.rs `draw_source`): what every vertex and
// fragment entry shares. One instance per slot of a system's ring (dead
// slots collapse); the instance data is the simulation's storage buffer or
// the CPU path's upload as the tick left it; a frame between ticks draws
// each particle where it was at the frame's instant (`drawn_particle`)
// from the emitter's drawn transform. After the lit prelude, oit.wgsl,
// oit_arena.wgsl, particle_common.wgsl, particle_draw_common.wgsl,
// effect.wgsl and its hook contract, fx_look.wgsl and fx_light.wgsl; the
// vertex stages (particle_billboard.wgsl, particle_mesh.wgsl,
// particle_trail.wgsl) and the fragment stages (particle_fs.wgsl,
// particle_distort.wgsl) follow.
//
// An emitter with an effect material (effect.rs; group 3) shades through
// `effect_shade` instead of its fixed look; its driven values are
// evaluated per vertex.

@group(1) @binding(0) var sprite_tex: texture_2d<f32>;
@group(1) @binding(1) var sprite_sampler: sampler;
@group(2) @binding(0) var<uniform> emitter: EmitterDraw;
@group(2) @binding(1) var<uniform> view: ParticleView;
@group(2) @binding(2) var scene_depth: texture_2d<f32>;
// The HDR scene copied after the blended surfaces, which distortion bends
// (white where the pass has none: its distortion systems are not drawn there).
@group(2) @binding(3) var scene_color: texture_2d<f32>;

struct ParticleIn {
  @location(0) pos_age: vec4<f32>,
  @location(1) vel_life: vec4<f32>,
  @location(2) misc: vec4<f32>,
};

struct ParticleOut {
  @builtin(position) clip: vec4<f32>,
  @location(0) uv: vec2<f32>,
  // xy: the corner before the particle's rotation, which the texture and the
  // round dot use; zw: where the fragment lies on a billboard as drawn (turned
  // by that rotation, along the camera's right and up, a half-size from the
  // centre at 0.5): which side of its puff faces the sun.
  @location(1) place: vec4<f32>,
  @location(2) color: vec4<f32>,
  // x: its view depth; y: the radius of the ball a billboard stands for
  // (half its larger side; a trail's half width; 0 for meshes); z: its
  // soft distance (`particle_soft`), below 0 a puff's, whose ball the scene
  // cuts (`puff_share`); w: the depth it fades out by towards
  // the eye (`particle_near`).
  @location(3) depth: vec4<f32>,
  @location(4) world: vec3<f32>,
  @location(5) normal: vec3<f32>,
  // The diffuse light around a billboard's puff at its corners (`corner_around`),
  // w 1; 0 where each fragment gathers its own. w 2: a streak's whole colour,
  // lit and seen through the air (`streak_lit`), where it thins to nothing, and
  // in `fx_b` where it is densest.
  @location(6) around: vec4<f32>,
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

// The view depth over which a particle fades out as the eye comes to it,
// at most: one the size of its ball fades over that, a large one over
// this, from the eye's near distance (NEAR_FADE_START) out.
const NEAR_FADE: f32 = 0.7;
const NEAR_FADE_START: f32 = 0.3;
// The most of the view's height one particle covers: a puff the eye comes
// close to stays a puff in front of it, not a wall over the screen.
const SCREEN_CAP: f32 = 0.5;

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

// Mix covered radiance so disappearing silhouettes do not dim twice.
fn covered_texel(c: vec4<f32>) -> vec4<f32> {
  return vec4<f32>(c.rgb * c.a, c.a);
}

// The particle's texture where the fragment is: a blended sheet's frame
// cross-faded into the next (sampled with the first's gradients, the same
// on every frame of a sheet).
fn particle_tex(in: ParticleOut) -> vec4<f32> {
  let a = textureSample(sprite_tex, sprite_sampler, in.uv);
  if (emitter.sheet2.z < 0.5 && emitter.info.z <= 1u) { return a; }
  let dx = dpdx(in.uv);
  let dy = dpdy(in.uv);
  if (emitter.info.z > 1u) {
    let c = vec2<f32>(in.shape_uv.x - 0.5, 0.5 - in.shape_uv.y);
    let uv = sheet_uv(in.fx_a.x + in.fx_a.z, c, emitter.sheet.x, emitter.sheet.y);
    var first = covered_texel(a);
    var second = covered_texel(textureSampleGrad(sprite_tex, sprite_sampler, uv, dx, dy));
    if (in.uv_next.z > 0.0) {
      let next = sheet_uv(in.fx_a.x + in.fx_a.w, c, emitter.sheet.x, emitter.sheet.y);
      first = mix(first, covered_texel(textureSampleGrad(sprite_tex, sprite_sampler, in.uv_next.xy, dx, dy)), in.uv_next.z);
      second = mix(second, covered_texel(textureSampleGrad(sprite_tex, sprite_sampler, next, dx, dy)), in.uv_next.z);
    }
    let result = mix(first, second, in.fx_a.y);
    return vec4<f32>(result.rgb / max(result.a, 1e-8), result.a);
  }
  if (in.uv_next.z <= 0.0) { return a; }
  let b = textureSampleGrad(sprite_tex, sprite_sampler, in.uv_next.xy, dx, dy);
  return mix(a, b, in.uv_next.z);
}

// What makes an untextured puff of medium a ragged piece of turbulent air
// and not a ball: its density varies as a turbulent flow mixes what it
// carries, lognormally (a gradient noise's exponential), round a mean of 1
// at every point of it, so as much medium hangs there as without. The
// pattern is the puff's own and grows with it; its two octaves slide apart
// as it ages, so it churns.
// PUFF_CELLS across its diameter, PUFF_SLIDE of them further through its
// life; PUFF_SPREAD the standard deviation of the density's logarithm, and
// PUFF_NOISE that of the noise it is made of. A torn one's (FxLook::Medium,
// emitter.look.w) cells are finer and its density varies more.
const PUFF_CELLS: f32 = 3.0;
const PUFF_SLIDE: f32 = 1.0;
const PUFF_SPREAD: f32 = 0.75;
const PUFF_NOISE: f32 = 0.3562;

// Hands a puff's fragments its pattern (`fx_a`, which only a textured or
// an effect particle uses otherwise: xy where in the noise its centre
// lies, z how far its octaves have slid, w the spread): at life `t`, from
// its random value, `pixels` of the target across. One with too few pixels
// for the pattern is a plain dot.
fn puff_density(o: ptr<function, ParticleOut>, t: f32, random: f32, pixels: f32) {
  if (fx_kind(emitter.look) != FX_MEDIUM || emitter.sheet2.y > 0.5) { return; }
  let a = pcg(bitcast<u32>(random) ^ emitter.info.y);
  let at = 256.0 * vec2<f32>(hash_to_unit(a), hash_to_unit(pcg(a)));
  (*o).fx_a = vec4<f32>(at, PUFF_SLIDE * t, PUFF_SPREAD * (1.0 + 1.3 * emitter.look.w) * smoothstep(6.0, 24.0, pixels));
}

// What a puff of coverage `a` covers at `local` with its density's pattern
// (`puff_density`): the same light path through more or less of it.
fn puff_cover(a: f32, puff: vec4<f32>, local: vec2<f32>) -> f32 {
  if (puff.w <= 0.0 || a <= 0.0) { return a; }
  return 1.0 - pow(1.0 - min(a, 1.0), exp(puff.w * (puff_pattern(puff, local) - 0.5 * puff.w)));
}

// That pattern's height at `local`, its spread 1.
fn puff_pattern(puff: vec4<f32>, local: vec2<f32>) -> f32 {
  let p = puff.xy + local * (PUFF_CELLS * (1.0 + 1.5 * emitter.look.w));
  return (grad_noise2(p + vec2<f32>(puff.z, 0.0), 0u) + 0.6 * grad_noise2(2.0 * p - vec2<f32>(0.0, puff.z), 1u)) / PUFF_NOISE;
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

// How its quads face: 0 the camera, 1 along the velocity, 2 upright on
// the emitter's axis, 3 across it, 4 as a falling blade (a mesh).
fn particle_align() -> u32 {
  return u32(emitter.render.x + 0.5);
}

// The unit direction from `p` towards the view it is drawn from: the eye,
// or the sun (vs_sun).
fn particle_eye(p: vec3<f32>) -> vec3<f32> {
  return select(normalize(view.cam_pos.xyz - p), -view.cam_forward.xyz, view.cam_pos.w > 0.5);
}

// An upright or facing particle's right, up and normal (towards the eye
// for an upright one) at `center`, in the world.
fn particle_basis(align: u32, center: vec3<f32>) -> mat3x3<f32> {
  let axis = normalize((emitter.transform * vec4<f32>(emitter.axis.xyz, 0.0)).xyz);
  if (align == 2u) {
    let side = cross(axis, particle_eye(center));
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

// The soft distance and the near fade (ParticleOut's depth.zw) of a
// particle whose ball has radius `r`.
fn particle_fades(r: f32) -> vec2<f32> {
  var soft = emitter.render.z;
  if (soft < 0.0) { soft = 0.5 * r; }
  return vec2<f32>(soft, min(NEAR_FADE, 4.0 * r));
}
