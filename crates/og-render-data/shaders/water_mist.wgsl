// A river fall's mist (fall/mist.rs): clouds of droplets over its pool, each a Gaussian of extinction
// density · e^(-r² / radius²), drawn with its river's group after the curtain, premultiplied, tested against the depth
// and writing none. A cloud is a quad facing the eye on the near side of its sphere of reach; the pixel integrates the
// cloud's density along its view ray in closed form, ∫ e^(-(d² + (t - tc)²) / s²) dt = e^(-d²/s²) s √π / 2 · [erf],
// from the eye to what the ray meets: the scene's depth before the water (under_depth) or the pool's surface. So the
// mist thins softly into what stands in it and lies on the water with no seam. Noise rising through the cloud at the
// droplets' speed and tumbling slowly breaks its density, read at two points about the ray's nearest approach.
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

struct MistIn {
  // xyz its centre (the body's frame), w its radius (m)
  @location(0) centre: vec4<f32>,
  // x its extinction at the centre (1/m), y how fast its droplets rise (m/s), z its own number, w its pool's level
  // (the body's frame y)
  @location(1) look: vec4<f32>,
};

struct MistOut {
  @builtin(position) clip: vec4<f32>,
  @location(0) world: vec3<f32>,
  // xyz its centre (world), w its radius
  @location(1) centre: vec4<f32>,
  // x its extinction, y its rise, z its own number, w its pool's level (world y)
  @location(2) look: vec4<f32>,
};

// erf(x) to some 1e-4 (Winitzki's approximation).
fn mist_erf(x: f32) -> f32 {
  let x2 = x * x;
  let a = 0.147;
  return sign(x) * sqrt(1.0 - exp(-x2 * (1.2732395 + a * x2) / (1.0 + a * x2)));
}

@vertex
fn vs_mist(@builtin(vertex_index) vi: u32, in: MistIn) -> MistOut {
  let corner = vec2<f32>(
    select(-1.0, 1.0, vi == 1u || vi == 2u || vi == 4u),
    select(-1.0, 1.0, vi == 2u || vi == 4u || vi == 5u),
  );
  let centre = (water.body.model * vec4<f32>(in.centre.xyz, 1.0)).xyz;
  let pool = (water.body.model * vec4<f32>(in.centre.x, in.look.w, in.centre.z, 1.0)).y;
  let reach = MIST_REACH * in.centre.w;
  let eye = frame.view_pos.xyz;
  var plane = centre - frame.view_forward.xyz * reach;
  var size = reach;
  var right = frame.view_right.xyz;
  var up = frame.view_up.xyz;
  if (frame.view_pos.w < 0.5) {
    let to = centre - eye;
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
  let world = plane + (right * corner.x + up * corner.y) * size;
  var o: MistOut;
  o.clip = frame.view_proj * vec4<f32>(world, 1.0);
  o.world = world;
  o.centre = vec4<f32>(centre, in.centre.w);
  o.look = vec4<f32>(in.look.xyz, pool);
  return o;
}

// The cloud's density at world point `p` over its mean (0 to about 2): two octaves of noise rising at the droplets'
// speed, the finer drifting across the coarser, so the cloud billows and rolls upward.
fn mist_billow(p: vec3<f32>, centre: vec4<f32>, look: vec4<f32>) -> f32 {
  let t = water.body.clock.x;
  let q = (p - centre.xyz - vec3<f32>(0.0, look.y * t, 0.0)) / (0.6 * centre.w) + vec3<f32>(look.z * 31.0);
  let a = grad_noise3(q + vec3<f32>(0.0, 0.0, t * 0.05), 81u);
  let b = grad_noise3(q * 2.3 + vec3<f32>(7.0, 0.0, -t * 0.15), 82u);
  return clamp(1.0 + 1.1 * (0.65 * a + 0.35 * b), 0.0, 2.2);
}

@fragment
fn fs_mist(in: MistOut) -> @location(0) vec4<f32> {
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
  let s = in.centre.w;
  let tc = dot(c - o, r);
  let d2 = max(dot(c - o, c - o) - tc * tc, 0.0);
  if (t1 <= 0.0) { return vec4<f32>(0.0); }
  let line = in.look.x * exp(-d2 / (s * s)) * s * 0.8862269 * (mist_erf((t1 - tc) / s) - mist_erf(-tc / s));
  if (line < 1e-4) { return vec4<f32>(0.0); }
  let ta = clamp(tc - 0.5 * s, 0.0, t1);
  let tb = clamp(tc + 0.5 * s, 0.0, t1);
  let tau = line * 0.5 * (mist_billow(o + r * ta, in.centre, in.look) + mist_billow(o + r * tb, in.centre, in.look));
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
    for (var i = 0; i < MIST_SUN_TAPS; i++) {
      let t = mix(t_lo, t_hi, (f32(i) + jitter) / f32(MIST_SUN_TAPS));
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
