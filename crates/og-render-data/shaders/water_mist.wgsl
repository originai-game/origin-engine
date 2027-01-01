// A river fall's mist (fall/mist.rs): clouds of droplets over its pool, each a Gaussian of extinction
// density · e^(-r² / radius²), drawn with its river's group after the curtain, premultiplied, tested against the depth
// and writing none. A cloud is a quad facing the eye on the near side of its sphere of reach; the pixel integrates the
// cloud's density along its view ray in closed form, ∫ e^(-(d² + (t - tc)²) / s²) dt = e^(-d²/s²) s √π / 2 · [erf],
// from the eye to what the ray meets: the scene's depth before the water (under_depth) or the pool's surface. So the
// mist thins softly into what stands in it and lies on the water with no seam. Noise rising through the cloud at the
// droplets' speed and tumbling slowly breaks its density, read at two points about the ray's nearest approach.
//
// The wind takes each cloud along in a plume (fall/drift.rs): MIST_PUFFS clouds down its way, by the age of the
// droplets in them, each wider and thinner the further it has gone and less of it left; in still air they are one.
//
// Under a toon style each instance is a round lump of froth or a drop thrown up where the water strikes
// (fall/mist.rs `lumps`): out and up at its own speed and down again by the clock, swelling as it leaves and gone as it
// lands, lit in two tones with a clean edge.
//
// It is lit as droplets of some tens of microns light: single scattering of the sun (Mie's forward lobe, a
// Henyey–Greenstein of g 0.8 with a quarter even, the shadows' and clouds' included) and of the light around it
// (the sky's, from every side), turning even as its optical depth grows (the light scattered more than once). The
// sun reaches the share of the cloud along the ray that no shadow covers, read at points down the ray through it by
// their density: a fall's cloud is metres across, wider than the shadows that cross it, so it stands part in the sun
// and part out of it with no edge between.

// How far a cloud reaches, in its radii: its quad covers its density to e^-9.
const MIST_REACH: f32 = 3.0;
// The points down a ray the sun's shadows are read at, over a radius and a half either side of the cloud's middle.
const MIST_SUN_TAPS: i32 = 6;

// The clouds of a plume, each this much further on than the last, to this age in the times a droplet hangs; and how
// much wider one is for each metre it has gone (fall/mist.rs).
const MIST_PUFFS: i32 = 12;
const MIST_FURTHER: f32 = 1.25;
const MIST_AGE: f32 = 2.4;
const MIST_SPREAD: f32 = 0.15;
// The optical depth from which a carried cloud is drawn: what is thinner nobody sees.
const MIST_LEAST: f32 = 0.001;
// Carried mist thinner than this reads the sun at MIST_THIN_TAPS: how much of it is lit shows as little as it does.
const MIST_THIN: f32 = 0.04;
const MIST_THIN_TAPS: i32 = 2;

struct MistIn {
  // xyz its centre (the body's frame), w its radius (m)
  @location(0) centre: vec4<f32>,
  // x its extinction at the centre (1/m), y how fast its droplets rise (m/s), z its own number, w its pool's level
  // (the body's frame y)
  @location(1) look: vec4<f32>,
  // The plume: what left it `a` hanging times ago is at along a + bend a²; w how far the air has gone, x and z
  @location(2) along: vec4<f32>,
  @location(3) bend: vec4<f32>,
};

struct MistOut {
  @builtin(position) clip: vec4<f32>,
  @location(0) world: vec3<f32>,
  // xyz its centre (world), w its radius
  @location(1) centre: vec4<f32>,
  // x its extinction, y its rise, z its own number, w its pool's level (world y)
  @location(2) look: vec4<f32>,
  @location(3) @interpolate(flat, either) along: vec4<f32>,
  @location(4) @interpolate(flat, either) bend: vec4<f32>,
};

// A cloud of a plume: xyz how far it has gone, w its radius, its density's share of the source's.
struct MistPuff { at: vec4<f32>, share: f32 };

fn mist_still(along: vec3<f32>, bend: vec3<f32>) -> bool { return all(along == vec3<f32>(0.0)) && all(bend == vec3<f32>(0.0)); }

fn mist_puff(k: i32, radius: f32, along: vec3<f32>, bend: vec3<f32>) -> MistPuff {
  let scale = MIST_AGE / (pow(MIST_FURTHER, f32(MIST_PUFFS)) - 1.0);
  let first = scale * (pow(MIST_FURTHER, f32(k)) - 1.0);
  let last = scale * (pow(MIST_FURTHER, f32(k + 1)) - 1.0);
  let age = 0.5 * (first + last);
  let at = (along + bend * age) * age;
  let wide = radius + MIST_SPREAD * length(at);
  let thin = radius / wide;
  let left = select(exp(-last), 0.0, k + 1 == MIST_PUFFS);
  return MistPuff(vec4<f32>(at, wide), (exp(-first) - left) * thin * thin * thin);
}

// How far from its middle a cloud of a plume is thicker than MIST_LEAST, 0 where it nowhere is; `density` its source's.
fn mist_reach(puff: MistPuff, density: f32) -> f32 {
  let most = density * puff.share * puff.at.w * 1.7724539;
  return puff.at.w * min(sqrt(max(log(max(most, 1e-12) / MIST_LEAST), 0.0)), MIST_REACH);
}

// erf(x) to some 1e-4 (Winitzki's approximation).
fn mist_erf(x: f32) -> f32 {
  let x2 = x * x;
  let a = 0.147;
  return sign(x) * sqrt(1.0 - exp(-x2 * (1.2732395 + a * x2) / (1.0 + a * x2)));
}

// A thrown lump at the clock: xyz its middle (world), w its radius. Each throw goes another way than the last.
fn mist_lump(in: MistIn) -> vec4<f32> {
  let throws = water.body.clock.x / in.look.x + in.look.z * 17.0;
  let t = fract(throws);
  let own = fract(floor(throws) * 0.61803399 + in.look.z);
  let turn = 1.4 * (own - 0.5);
  let way = vec2<f32>(in.along.x * cos(turn) - in.along.z * sin(turn), in.along.x * sin(turn) + in.along.z * cos(turn));
  let age = t * in.look.x;
  let at = in.centre.xyz + vec3<f32>(way.x, in.look.y * (1.0 - t), way.y) * age;
  let size = smoothstep(-0.15, 0.3, t) * (1.0 - smoothstep(0.55, 1.0, t)) * (0.75 + 0.5 * own);
  return vec4<f32>((water.body.model * vec4<f32>(at, 1.0)).xyz, in.centre.w * size);
}

@vertex
fn vs_mist(@builtin(vertex_index) vi: u32, in: MistIn) -> MistOut {
  let corner = vec2<f32>(
    select(-1.0, 1.0, vi == 1u || vi == 2u || vi == 4u),
    select(-1.0, 1.0, vi == 2u || vi == 4u || vi == 5u),
  );
  let centre = (water.body.model * vec4<f32>(in.centre.xyz, 1.0)).xyz;
  let pool = (water.body.model * vec4<f32>(in.centre.x, in.look.w, in.centre.z, 1.0)).y;
  if (style_toon()) {
    let lump = mist_lump(in);
    let right = select(frame.view_right.xyz, normalize(cross(lump.xyz - frame.view_pos.xyz, frame.view_up.xyz)), frame.view_pos.w < 0.5);
    let up = select(frame.view_up.xyz, normalize(cross(right, lump.xyz - frame.view_pos.xyz)), frame.view_pos.w < 0.5);
    var o: MistOut;
    o.world = lump.xyz + (right * corner.x + up * corner.y) * lump.w * 1.1;
    o.clip = frame.view_proj * vec4<f32>(o.world, 1.0);
    o.centre = lump;
    o.look = vec4<f32>(in.look.xyz, pool);
    o.along = in.along;
    o.bend = in.bend;
    return o;
  }
  var reach = MIST_REACH * in.centre.w;
  var middle = centre;
  let carried = !mist_still(in.along.xyz, in.bend.xyz);
  var end = vec3<f32>(0.0);
  if (carried) {
    // About its root and every puff that shows.
    var lo = centre - reach;
    var hi = centre + reach;
    for (var k = 0; k < MIST_PUFFS; k++) {
      let puff = mist_puff(k, in.centre.w, in.along.xyz, in.bend.xyz);
      let r = mist_reach(puff, in.look.x);
      if (r <= 0.0) { continue; }
      end = puff.at.xyz;
      lo = min(lo, centre + end - r);
      hi = max(hi, centre + end + r);
    }
    middle = 0.5 * (lo + hi);
    reach = 0.5 * length(hi - lo);
  }
  let eye = frame.view_pos.xyz;
  var plane = middle - frame.view_forward.xyz * reach;
  var size = reach;
  var right = frame.view_right.xyz;
  var up = frame.view_up.xyz;
  if (frame.view_pos.w < 0.5) {
    let to = middle - eye;
    let d = length(to);
    if (d > reach * 1.02) {
      // The plane touching the sphere of reach on the eye's side, and the cone of the sphere through it.
      let dir = to / d;
      plane = eye + dir * (d - reach);
      size = (d - reach) * reach / sqrt(d * d - reach * reach);
      right = normalize(cross(dir, frame.view_up.xyz) + frame.view_right.xyz * 1e-4);
      up = cross(right, dir);
    } else {
      // The eye inside it: a quad over the whole view just past the near plane.
      plane = eye + frame.view_forward.xyz * 0.3;
      size = 1.2;
    }
  }
  var world = plane + (right * corner.x + up * corner.y) * size;
  if (carried && frame.view_pos.w < 0.5) {
    // A plume is long and thin: a quad along it as seen, about the cones of its puffs, on the near side of them all.
    let dir = normalize(middle - eye + frame.view_forward.xyz * 1e-4);
    let side = cross(dir, frame.view_up.xyz) + frame.view_right.xyz * 1e-4;
    let along = normalize(end - dir * dot(end, dir) + side * 1e-4);
    let over = cross(along, dir);
    var lo = vec2<f32>(9.0);
    var hi = vec2<f32>(-9.0);
    var near = 1e9;
    for (var k = 0; k < MIST_PUFFS; k++) {
      let puff = mist_puff(k, in.centre.w, in.along.xyz, in.bend.xyz);
      let r = mist_reach(puff, in.look.x);
      if (r <= 0.0) { continue; }
      let to = centre + puff.at.xyz - eye;
      let z = dot(to, dir);
      let at = vec2<f32>(dot(to, along), dot(to, over));
      let angle = vec2<f32>(atan2(at.x, z), atan2(at.y, z));
      let half = asin(min(r / max(sqrt(at * at + z * z), vec2<f32>(1e-6)), vec2<f32>(1.0)));
      lo = min(lo, angle - half);
      hi = max(hi, angle + half);
      near = min(near, z - r);
    }
    if (near > 1e8) {
      world = middle;
    } else if (near > 0.3 && all(lo > vec2<f32>(-1.4)) && all(hi < vec2<f32>(1.4))) {
      let t = tan(mix(lo, hi, 0.5 * corner + 0.5));
      world = eye + (dir + along * t.x + over * t.y) * near;
    } else {
      // The eye in it: the whole view.
      world = eye + (frame.view_forward.xyz + (frame.view_right.xyz * corner.x + frame.view_up.xyz * corner.y) * 4.0) * 0.3;
    }
  }
  var o: MistOut;
  o.clip = frame.view_proj * vec4<f32>(world, 1.0);
  o.world = world;
  o.centre = vec4<f32>(centre, in.centre.w);
  o.look = vec4<f32>(in.look.xyz, pool);
  o.along = in.along;
  o.bend = in.bend;
  return o;
}

// The cloud's density at world point `p` over its mean (0 to about 2): two octaves of noise rising at the droplets'
// speed and gone `way` with the air, the finer drifting across the coarser, so the cloud billows and rolls upward.
fn mist_billow(p: vec3<f32>, centre: vec4<f32>, look: vec4<f32>, way: vec2<f32>) -> f32 {
  let t = water.body.clock.x;
  let q = (p - centre.xyz - vec3<f32>(way.x, look.y * t, way.y)) / (0.6 * centre.w) + vec3<f32>(look.z * 31.0);
  let a = grad_noise3(q + vec3<f32>(0.0, 0.0, t * 0.05), 81u);
  let b = grad_noise3(q * 2.3 + vec3<f32>(7.0, 0.0, -t * 0.15), 82u);
  return clamp(1.0 + 1.1 * (0.65 * a + 0.35 * b), 0.0, 2.2);
}

fn mist_lump_shade(in: MistOut) -> vec4<f32> {
  let p = in.world;
  let c = in.centre.xyz;
  let v = toward_eye(c);
  let q = (p - c) / max(in.centre.w, 1e-4);
  let r = length(q);
  let aa = clamp(fwidth(r), 1e-3, 0.5);
  // It runs out into the froth it stands in.
  let cover = (1.0 - smoothstep(1.0 - aa, 1.0, r)) * smoothstep(0.0, 0.35 * in.centre.w + 0.01, p.y - in.look.w);
  if (cover < 0.01) { discard; }
  let n = normalize(q + v * sqrt(max(1.0 - r * r, 0.0)));
  let l = normalize(frame.light_dir.xyz);
  let up = vec3<f32>(0.0, 1.0, 0.0);
  var sun = 1.0;
  if (frame.light_dir.w > 0.5) { sun = light_visibility(SUN_LIGHT, c, l, OFF_SURFACE); }
  let sky_e = surface_irradiance(ShadeAt(c, up, up, v, in.clip.xy, false, false, false), up, gi_sample_at(c, up));
  // In the light of the froth on the pool (water_surface.wgsl water_drawn), its under side a tone down from it.
  let lit = smoothstep(-aa, aa, dot(n, l) + 0.35 * n.y - 0.2);
  let key = frame.light_color.rgb * (max(l.y, 0.0) / PI * mix(style_bands(0.0, 0.0), 1.0, style_cast(sun, 0.0)));
  let color = water.body.foam_color.rgb * (key * mix(0.65, 1.0, lit) + sky_e * mix(0.88, 1.0, lit));
  return vec4<f32>(apply_fog_over(color, c) * cover, cover);
}

@fragment
fn fs_mist(in: MistOut) -> @location(0) vec4<f32> {
  if (style_toon()) { return mist_lump_shade(in); }
  let ortho = frame.view_pos.w > 0.5;
  let o = select(frame.view_pos.xyz, in.world, ortho);
  let r = select(normalize(in.world - frame.view_pos.xyz), frame.view_forward.xyz, ortho);
  let px = in.clip.xy;
  let uv = px * water.body.screen.zw;
  // Where the ray ends: what the scene drew there, or the pool's surface.
  let under = textureLoad(under_depth, under_texel(uv), 0).r;
  var t1 = select((under - view_depth_of(o)) / max(dot(r, frame.view_forward.xyz), 1e-3), 1e5, is_sky_depth(under));
  if (r.y < -1e-4 && o.y > in.look.w) { t1 = min(t1, (in.look.w - o.y) / r.y); }
  let c = in.centre.xyz;
  if (t1 <= 0.0) { return vec4<f32>(0.0); }
  // Through each cloud of the plume; the ray meets it where, and over what width, it meets most of it.
  let puffs = select(MIST_PUFFS, 1, mist_still(in.along.xyz, in.bend.xyz));
  var line = 0.0;
  var s = in.centre.w;
  var tc = 0.0;
  for (var k = 0; k < puffs; k++) {
    var puff = MistPuff(vec4<f32>(0.0, 0.0, 0.0, in.centre.w), 1.0);
    if (puffs > 1) { puff = mist_puff(k, in.centre.w, in.along.xyz, in.bend.xyz); }
    let to = c + puff.at.xyz - o;
    let w = puff.at.w;
    let tk = dot(to, r);
    let d2 = max(dot(to, to) - tk * tk, 0.0);
    if (k > 0 && d2 > MIST_REACH * MIST_REACH * w * w) { continue; }
    let here = in.look.x * puff.share * exp(-d2 / (w * w)) * w * 0.8862269 * (mist_erf((t1 - tk) / w) - mist_erf(-tk / w));
    line += here;
    let most = select(here / max(line, 1e-12), 1.0, k == 0);
    tc = mix(tc, tk, most);
    s = mix(s, w, most);
  }
  if (line < select(1e-4, MIST_LEAST, puffs > 1)) { return vec4<f32>(0.0); }
  let way = vec2<f32>(in.along.w, in.bend.w);
  let ta = clamp(tc - 0.5 * s, 0.0, t1);
  let tb = clamp(tc + 0.5 * s, 0.0, t1);
  let tau = line * 0.5 * (mist_billow(o + r * ta, in.centre, in.look, way) + mist_billow(o + r * tb, in.centre, in.look, way));
  let alpha = 1.0 - exp(-tau);
  if (alpha < 1e-4) { return vec4<f32>(0.0); }

  let at = o + r * clamp(tc, 0.0, t1);
  let l = normalize(frame.light_dir.xyz);
  let up = vec3<f32>(0.0, 1.0, 0.0);
  var sun = 1.0;
  if (frame.light_dir.w > 0.5) {
    let t_lo = clamp(tc - 1.5 * s, 0.0, t1);
    let t_hi = clamp(tc + 1.5 * s, 0.0, t1);
    let turn = select(0.0, (frame.shadow.w - 1.0) * 0.61803399, frame.shadow.w > 0.5);
    let jitter = fract(ign(px) + turn);
    var lit = 0.0;
    var weight = 0.0;
    let taps = select(MIST_SUN_TAPS, MIST_THIN_TAPS, puffs > 1 && tau < MIST_THIN);
    for (var i = 0; i < taps; i++) {
      let t = mix(t_lo, t_hi, (f32(i) + jitter) / f32(taps));
      let w = exp(-(t - tc) * (t - tc) / (s * s)) + 1e-4;
      lit += w * light_visibility(SUN_LIGHT, o + r * t, l, INTEGRATED);
      weight += w;
    }
    sun = lit / weight;
  }
  let gi = gi_sample_at(at, up);
  let sky_e = surface_irradiance(ShadeAt(at, up, up, -r, px, false, false, false), up, gi);
  let even = 0.25 / PI;
  let lobe = mix(hg_phase(dot(l, r), 0.8), even, 0.25);
  let phase = mix(lobe, even, clamp(0.3 * tau, 0.0, 0.5));
  // The light around it: the sky above, the ground and water about a third as bright below.
  let light = frame.light_color.rgb * sun * phase + sky_e * 0.65;
  return vec4<f32>(apply_fog_over(light, at) * alpha, alpha);
}
