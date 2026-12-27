// A strand of the water a thing threw up as it fell in (strand.rs): a ribbon turned to the eye along the water that
// left one place, each row of it the water of one moment on its own arc. It stands for a round jet of broken water:
// clots and threads with air between, thick at its heart. Their pattern is noise fixed in the water, so it goes along
// and is drawn out as the strand is; as the water comes apart (`torn`) the level it is cut at rises, so what was
// whole parts into clots, the clots shrink, and what they lose goes on as drops, till those are apart too.
// Drawn after the surfaces, premultiplied, tested against the depth and writing none.

struct StrandIn {
  @location(0) position: vec3<f32>,
  // which way across, and along, the ribbon lies (world)
  @location(1) across: vec3<f32>,
  @location(2) along: vec3<f32>,
  // x across it (-1 to 1), y along it in its own widths, z its own number, w how much water there is of it (0 to 1)
  @location(3) place: vec4<f32>,
  // x how far it has come apart (0 whole, 1 all clots), y how far from its ends (0 to 1), z the air in it (0 to 1),
  // w metres over the water it falls back to
  @location(4) state: vec4<f32>,
};

struct StrandOut {
  @builtin(position) clip: vec4<f32>,
  @location(0) world: vec3<f32>,
  @location(1) across: vec3<f32>,
  @location(2) along: vec3<f32>,
  @location(3) place: vec4<f32>,
  @location(4) state: vec4<f32>,
};

@vertex
fn vs_strand(in: StrandIn) -> StrandOut {
  var o: StrandOut;
  o.clip = frame.view_proj * vec4<f32>(in.position, 1.0);
  o.world = in.position;
  o.across = in.across;
  o.along = in.along;
  o.place = in.place;
  o.state = in.state;
  return o;
}

// How much water there is at `q` (across and along, in the strand's widths) over the level it is cut at: its round
// section, lumped by the turbulence, whose octaves finer than `pixel` widths are left out.
fn strand_water(q: vec2<f32>, seed: f32, torn: f32, ends: f32, pixel: f32, octaves: i32) -> f32 {
  var lumps = 0.0;
  var k = 1.3;
  // What is whole is lumped by its great eddies; what is apart, by the small ones.
  var w = mix(0.8, 0.42, clamp(torn, 0.0, 1.0));
  let finer = mix(0.62, 0.9, clamp(torn, 0.0, 1.0));
  for (var i = 0; i < octaves; i++) {
    let held = 1.0 - smoothstep(0.25, 0.6, pixel * k);
    if (held <= 0.0) { break; }
    lumps += w * held * grad_noise3(vec3<f32>(q * vec2<f32>(k, 0.8 * k), seed * 91.0 + 0.8 * torn * k), 81u + u32(i));
    k *= 2.2;
    w *= finer;
  }
  return (1.0 - q.x * q.x) * ends - 0.25 + 0.5 * (1.0 - smoothstep(0.0, 0.4, torn)) - 0.62 * torn + 1.25 * lumps;
}

// The share of a pixel at `q` that drops cover, one to a cell and `many` of the cells with one.
fn strand_drops(q: vec2<f32>, seed: f32, many: f32, pixel: f32, k: f32) -> f32 {
  let at = q * k + vec2<f32>(seed * 57.0, seed * 23.0);
  let cell = floor(at);
  let c = vec2<u32>(vec2<i32>(cell) + vec2<i32>(32768));
  let h = hash_lowbias(c.x * 65537u + c.y);
  let r = 0.08 + 0.2 * hash_unit(h + 1u) * hash_unit(h + 2u);
  let middle = vec2<f32>(0.3) + 0.4 * vec2<f32>(hash_unit(h + 3u), hash_unit(h + 4u));
  let wide = max(pixel * k, 0.02);
  let drop = 1.0 - smoothstep(r - 0.5 * wide, r + 0.5 * wide, length(at - cell - middle));
  // Where a pixel holds a cell or more they are their mean.
  return mix(select(0.0, drop, hash_unit(h) < many), 0.07 * many, smoothstep(0.3, 0.8, wide));
}

@fragment
fn fs_strand(in: StrandOut) -> @location(0) vec4<f32> {
  let q = in.place.xy;
  let seed = in.place.z;
  let much = in.place.w;
  let torn = in.state.x;
  let ends = in.state.y;
  let fw = fwidthFine(q);
  let pixel = max(fw.x, fw.y);
  let body = strand_water(q, seed, torn, ends, pixel, 5);
  let edge = 1.0 - q.x * q.x * q.x * q.x;
  let many = smoothstep(-0.95, 0.25, body) * edge * ends * (0.35 + 0.65 * much);
  let drops = max(strand_drops(q, seed, many, pixel, 9.0), strand_drops(q, seed + 0.37, many, pixel, 19.0));
  let mass = max(body, 0.0) * (0.3 + 0.7 * much);
  let above = smoothstep(-0.05, 0.12, in.state.w);
  let deep = textureLoad(under_depth, under_texel(in.clip.xy * water.body.screen.zw), 0).r - view_depth_of(in.world);
  let cover = max(1.0 - exp(-mix(5.0, 1.8, min(torn, 1.0)) * mass), 0.9 * drops) * above * smoothstep(0.0, 0.06, deep);
  if (cover < 0.004) { discard; }

  let p = in.world;
  let v = toward_eye(p);
  let l = normalize(frame.light_dir.xyz);
  var sun = 1.0;
  if (frame.light_dir.w > 0.5) { sun = light_visibility(SUN_LIGHT, p, l, OFF_SURFACE); }
  let sun_e = frame.light_color.rgb * sun;
  let up = vec3<f32>(0.0, 1.0, 0.0);
  // (Half of what a level face of it gathers, as fs_curtain has it.)
  let around = 0.5 * surface_irradiance(ShadeAt(p, up, up, v, in.clip.xy, false, false, false), up, gi_sample_at(p, up));
  // The sun reaches what lies towards it first: how much of the strand's own water is before this.
  let toward = vec2<f32>(dot(l, in.across), dot(l, in.along)) * 0.3;
  let before = max(strand_water(q + toward, seed, torn, ends, pixel, 3), 0.0);
  let lit = exp(-1.6 * before);
  // Broken water scatters the light many times: its near side is bright, and what is thin glows from behind.
  let facing = 0.5 + 0.5 * dot(l, v);
  let sunned = sun_e / PI * mix(mix(0.85, 0.5, min(mass * 2.0, 1.0)), 1.0, facing) * (0.3 + 0.7 * lit);
  let white = water.body.foam_color.rgb * (sunned + around * (0.6 + 0.4 * lit) + spray_lamps(in.clip.xy, p, v));
  // Where it leaves the water it is still clear, and has the water's own colour.
  let ext = water_extinction();
  let clear = water_glow(ext, water.body.scattering.rgb, 1.0 - exp(-ext * 0.6), -dot(l, v), sun_e, around);
  let color = mix(clear, white, max(in.state.z, 1.0 - smoothstep(0.0, 0.35, mass)));
  return vec4<f32>(apply_fog_over(color, p) * cover, cover);
}
