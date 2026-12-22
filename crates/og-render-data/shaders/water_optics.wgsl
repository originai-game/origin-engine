// The water's optics (medium.rs): one physical model for every body, over water_light.wgsl. What lies under the surface
// is seen through it, Beer–Lambert along the view ray's path in it and the light's path down to it: sharp by what
// crosses unscattered, blurred by what is scattered nearly along the ray. The light it lets in it scatters back to the
// eye: the sun's, from where along the view ray the sun reaches the water, the sky's, and the local lights'. Where the
// view crosses a crest, the light's way through it is the crest's own. The surface itself reflects by Fresnel's law
// averaged over its facets.

// What the water does to light along a view ray into it.
struct Optics {
  // The share of what lies below that reaches the eye in its place, and blurred about it.
  through: vec3<f32>,
  blurred: vec3<f32>,
  // The light the water itself sends up out of the surface.
  light: vec3<f32>,
};

fn water_medium() -> WaterLight {
  return water_light(water.body.absorption.rgb, water.body.scattering.rgb);
}

fn water_extinction() -> vec3<f32> {
  return max(water.body.absorption.rgb + water.body.scattering.rgb, vec3<f32>(1e-5));
}

// A direction in the air over a level surface, bent into the water (both towards what is seen or shines).
fn water_bent(d: vec3<f32>) -> vec3<f32> {
  return vec3<f32>(d.x / WATER_IOR, sqrt(1.0 - (1.0 - d.y * d.y) / (WATER_IOR * WATER_IOR)), d.z / WATER_IOR);
}

// The light endless water under an open sky sends up inside it at `up`, a direction in the water: what its surface
// mirrors from under, and spread as it leaves (WATER_LEAVING) what a far wave's face shows.
fn water_deep(up: vec3<f32>, l: vec3<f32>, sun_e: vec3<f32>, sky_e: vec3<f32>) -> vec3<f32> {
  let m = water_medium();
  let rise = max(up.y, 0.05);
  var light = water_sky_return(m, rise, 1e4) * sky_e;
  if (l.y > 0.0) {
    let sun = water_bent(l);
    let r = water_return(m, rise, sun.y, 1e4);
    light += (r.once * hg_water(-dot(sun, up)) + r.more) * water_entering(l.y, sun.y) * sun_e;
  }
  return light;
}

fn crest_bent(c: Crest, x: vec2<f32>) -> vec2<f32> {
  return vec2<f32>(c.bend.x * x.x + c.bend.z * x.y, c.bend.z * x.x + c.bend.y * x.y);
}

// How far a ray from `start` (from the crest's point) along `to` runs in the water before it leaves the crest; -1 where
// it does not.
fn crest_way(c: Crest, start: vec3<f32>, to: vec3<f32>) -> f32 {
  let bent = crest_bent(c, start.xz);
  let a = -0.5 * dot(to.xz, crest_bent(c, to.xz));
  let b = to.y - dot(c.slope + bent, to.xz);
  let under = start.y - dot(c.slope + 0.5 * bent, start.xz);
  let root = b * b - 4.0 * a * under;
  if (root < 0.0) { return -1.0; }
  let below = b + sqrt(root);
  return select(-1.0, -2.0 * under / below, below > 1e-5 && under < 0.0);
}

// The share of the light along the view ray the shadow at the surface stands for, and where the rest of it is asked
// for, each point standing for as much of it as the next.
const WATER_SHALLOWS: f32 = 0.25;
const WATER_SHADES: u32 = 2u;

// The share of the sun's light that reaches the view ray `p` + `down` s in the water over its first `path` metres,
// weighed by what of each colour comes back from there (`rate` per metre): x of what is scattered once. A shadow lies
// in the water along the sun's way down, so it is asked for where the light enters.
fn water_sunlit(p: vec3<f32>, down: vec3<f32>, sun: vec3<f32>, rate: vec3<f32>, path: f32, at_surface: f32) -> vec3<f32> {
  let seen = luma(rate);
  let filled = 1.0 - exp(-seen * path);
  let slide = down.xz - sun.xz * (down.y / sun.y);
  // Water its light does not run a hand's breadth through sideways is lit as its surface is.
  if (min(path, 1.0 / seen) * length(slide) < 0.1) { return vec3<f32>(at_surface); }
  let share = (1.0 - WATER_SHALLOWS) / f32(WATER_SHADES);
  let near = -log(1.0 - 0.5 * WATER_SHALLOWS * filled) / seen;
  var all = WATER_SHALLOWS * exp(-(rate - seen) * near);
  var lit = all * at_surface;
  for (var i = 0u; i < WATER_SHADES; i++) {
    let s = -log(1.0 - (WATER_SHALLOWS + (f32(i) + 0.5) * share) * filled) / seen;
    let q = p + vec3<f32>(slide.x, 0.0, slide.y) * s;
    let w = share * exp(-(rate - seen) * s);
    lit += w * light_visibility(SUN_LIGHT, q, vec3<f32>(0.0, 1.0, 0.0), OFF_SURFACE);
    all += w;
  }
  return lit / all;
}

// What a crest changes of the light scattered once along the view ray's first `path` metres (per unit of the sun's
// irradiance): the sun comes in by its far side, turned by it, and through what of it lies between; a level surface
// had it come down from over it.
fn crest_scatter(m: WaterLight, c: Crest, down: vec3<f32>, l: vec3<f32>, path: f32) -> vec3<f32> {
  var sum = vec3<f32>(0.0);
  for (var i = 0; i < 3; i++) {
    let s = (f32(i) + 0.5) / 3.0 * path;
    let start = down * s;
    var sun = water_bent(l);
    var way = crest_way(c, start, sun);
    if (way < 0.0) { way = -start.y / sun.y; }
    // Once more, along the ray that face bends.
    let x = start.xz + sun.xz * way;
    let slope = c.slope + crest_bent(c, x);
    let n = normalize(vec3<f32>(-slope.x, 1.0, -slope.y));
    let face = dot(n, l);
    if (face <= 0.0) { continue; }
    sun = -refract(-l, n, 1.0 / WATER_IOR);
    let bent = crest_way(c, start, sun);
    if (bent >= 0.0) { way = bent; }
    sum += exp(-m.taken * (s + way)) * (hg_water(dot(down, sun)) * water_entering(face, max(dot(n, sun), 0.05)));
  }
  return m.scattering * sum * (path / 3.0);
}

// The point and spot and rect lights' light scattered once on the view ray, gathered where their light is
// strongest along it (Kulla and Fajardo 2012, equiangular sampling), and what the water makes of it in turn.
const WATER_LIGHT_STEPS: u32 = 3u;

fn water_local(px: vec2<f32>, m: WaterLight, p: vec3<f32>, down: vec3<f32>, path: f32) -> vec3<f32> {
  var sum = vec3<f32>(0.0);
  if (!OG_LOCAL_LIGHTS) { return sum; }
  let lights = frame_lights(px, p);
  let up = vec3<f32>(0.0, 1.0, 0.0);
  let reach = min(path, 6.0 / luma(m.taken));
  let rise = max(-down.y, 0.05);
  for (var k = 0u; k < lights.y; k++) {
    let light = frame_light(lights, k);
    // Seen from in the water, a light over it stands higher by the index.
    let over = light.position_range.y - p.y;
    let stands = vec3<f32>(light.position_range.x, p.y + select(over, over * WATER_IOR, over > 0.0), light.position_range.z);
    let to = stands - p;
    let near = dot(to, down);
    let off = max(length(to - down * near), 0.05);
    let first = atan(-near / off);
    let last = atan((reach - near) / off);
    for (var i = 0u; i < WATER_LIGHT_STEPS; i++) {
      let turn = mix(first, last, (f32(i) + 0.5) / f32(WATER_LIGHT_STEPS));
      let s = clamp(near + off * tan(turn), 0.0, reach);
      let step = (last - first) / f32(WATER_LIGHT_STEPS) * (off * off + (s - near) * (s - near)) / off;
      let q = p + down * s;
      let way = stands - q;
      let far = length(way);
      let sun = way / max(far, 1e-3);
      // Where its light comes in: through the surface, or from the light itself.
      var at = q;
      var crossed = far;
      if (over > 0.0) {
        crossed = (p.y - q.y) / max(sun.y, 0.05);
        at = q + sun * crossed;
      }
      var e = vec3<f32>(0.0);
      if (light.color_kind.w < -0.5) {
        let white = Surface(vec3<f32>(1.0), 0.0, 1.0, vec3<f32>(0.0), 0.0, 0.0, up, 0.0);
        e = area_shade(light, white, at, up, up, up).diffuse * PI;
      } else {
        let r = local_reach(light, 1.0, at, up);
        e = r.radiance * select(1.0, water_entering(max(r.l.y, 0.0), max(sun.y, 0.05)), over > 0.0);
      }
      if (max(e.x, max(e.y, e.z)) <= 0.0) { continue; }
      // It has spread on over what it crossed.
      if (over > 0.0) { let kept = 1.0 - crossed / max(far, 1e-3); e *= kept * kept; }
      e *= light_visibility(ShadowLight(light, false), at, up, OFF_SURFACE);
      let falls = max(abs(sun.y), 0.05);
      let again = WATER_TURNED / (4.0 * PI) * (chandrasekhar_h(rise, m.held) * chandrasekhar_h(falls, m.held) - 1.0);
      sum += e * m.scattering * exp(-m.taken * (s + crossed)) * (hg_water(dot(down, sun)) + again) * step;
    }
  }
  return sum;
}

// A view ray into the water at `p` (`v` towards the eye), `path` metres long in it to what it meets (1e4 for the open
// deep), under the sun along `l`, whose irradiance is `sun_e` where none of it is in shadow and `lit` of that at `p`,
// and the sky's irradiance over the surface `sky_e` (over π).
fn water_optics(
  px: vec2<f32>, p: vec3<f32>, v: vec3<f32>, l: vec3<f32>, path: f32, crest: Crest, sun_e: vec3<f32>, lit: f32,
  sky_e: vec3<f32>,
) -> Optics {
  let m = water_medium();
  let out = water_bent(v);
  let down = -out;
  let rise = max(out.y, 0.05);
  let sun = water_bent(vec3<f32>(l.x, max(l.y, 0.0), l.z));
  var o: Optics;
  let lights = exp(-m.taken * (path * rise / sun.y));
  o.through = exp(-water_extinction() * path) * lights;
  o.blurred = max(exp(-m.taken * path) * lights - o.through, vec3<f32>(0.0));
  o.light = water_sky_return(m, rise, path) * sky_e;
  if (l.y > 0.0) {
    let r = water_return(m, rise, sun.y, path);
    let rate = m.taken * (1.0 + rise / sun.y);
    let enters = water_entering(l.y, sun.y);
    let reached = water_sunlit(p, down, sun, rate, path, lit);
    var once = r.once * (hg_water(dot(down, sun)) * enters) * reached;
    // The crest over the rest level.
    if (crest.height > 0.02) {
      let n = normalize(vec3<f32>(-crest.slope.x, 1.0, -crest.slope.y));
      let into = refract(-v, n, 1.0 / WATER_IOR);
      var inside = min(path, crest.height / max(-into.y, 0.1));
      // Out by the crest's far side, where it falls away before the ray does.
      let falls = -0.5 * dot(into.xz, crest_bent(crest, into.xz));
      if (falls > 1e-5) { inside = min(inside, (dot(crest.slope, into.xz) - into.y) / falls); }
      let level = m.scattering / rate * (1.0 - exp(-rate * inside)) * (hg_water(dot(down, sun)) * enters);
      once += (crest_scatter(m, crest, into, l, inside) - level) * lit;
    }
    o.light += (max(once, vec3<f32>(0.0)) + r.more * enters * reached) * sun_e;
  }
  o.light = (o.light + water_local(px, m, p, down, path)) * WATER_LEAVING;
  return o;
}

// Fresnel's reflectance of a rough water surface seen at cos_v from its mean normal, its facets' slopes spread by
// `sigma` along the view: Bruneton, Neyret and Holzschuch's fit of the mean over the facets the eye sees (2010,
// "Real-time Realistic Ocean Lighting using Seamless Transitions from Geometry to BRDF"), which is Schlick's for a
// smooth surface and dims the grazing mirror as the slopes spread.
fn water_fresnel(cos_v: f32, sigma: f32) -> f32 {
  let c = clamp(cos_v, 0.0, 1.0);
  let mean = pow(1.0 - c, 5.0 * exp(-2.69 * sigma)) / (1.0 + 22.7 * pow(sigma, 1.5));
  return WATER_F0 + (1.0 - WATER_F0) * mean;
}

// A screen capture has no samples beyond its edge. Ease an excursion towards the undistorted ray there instead
// of copying the last row across the water. Keep the full shift for the first half of the available room; beyond
// that, return smoothly to the original ray. The largest displacement is 0.809 of the room along the shift.
fn water_capture_uv(uv: vec2f, at: vec2f) -> vec2f {
  let shift = at - uv;
  let room = select(uv, 1.0 - uv, shift > vec2f(0.0));
  let ratio = abs(shift) / max(room, vec2f(1e-7));
  let excess = max(max(ratio.x, ratio.y) - 0.5, 0.0);
  return uv + shift / (1.0 + excess * excess);
}

// Only the run inside water bends the ray. A lake fills the distance to the bed (held to a few metres for
// screen-space refraction); a curtain exits back into air after its own thickness, however far away the bank is.
fn refracted_uv(uv: vec2f, p: vec3f, v: vec3f, n: vec3f, level: vec3f, straight: f32, path: f32) -> vec2f {
  let bent = refract(-v, n, 1.0 / WATER_IOR);
  let flat = refract(-v, level, 1.0 / WATER_IOR);
  let run = min(min(straight, path), 6.0);
  return water_capture_uv(uv, screen_uv(p - v * straight + (bent - flat) * run));
}
