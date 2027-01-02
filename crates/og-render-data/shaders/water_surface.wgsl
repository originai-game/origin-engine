// A body of water's surface (systems/water/mod.rs): one shader for every form. The vertices are the clipmap about
// the camera (a sea; a rectangular lake, clamped to its rectangle) displaced by the wave composer (water_waves.wgsl)
// and by og.WaterSurface's heights and the disturbance, or a mesh (a river's ribbon, a lake's outline). Each pixel
// takes its waves' mean slope and the spread of the slopes it cannot draw, and is shaded in one order:
//
// 1. the waves (the composer's sea and inland fields; a river's carried along its flow), the rain's rings and the
//    disturbance's slopes over them;
// 2. the key light's shadow on the surface, the clouds' included (lighting.wgsl cascade_shadow);
// 3. the water's body (water_optics.wgsl): what lies under it seen through it, bent by the facet, and the light it
//    scatters back, by its medium and through its crests;
// 4. Fresnel over the facets, and what the surface mirrors (water_reflect.wgsl);
// 5. the key light's highlight (water_glitter.wgsl: its average over the pixel, broken into the glints of the facets
//    no wave draws);
// 6. the foam (water_foam.wgsl: the foam field and its sources; its light here, `foam_light`);
// 7. the air between the surface and the eye (media.wgsl apply_fog: the fog and the physical sky's aerial perspective).
//
// From under the surface (the eye below it) the pixel is Snell's window (water_window.wgsl). The surface is first
// drawn into the depth prepass (`fs_prepass`: its normal, velocity, view depth and roughness, so the screen's
// reflections trace it and the passes that read the view depth end at it), then in the main pass after the opaque
// scene and the sky, over a copy of the frame drawn so far (scene_color) and the view depth of what lies under it
// (under_depth: the prepass's before the water, or without a prepass the main pass's depth before it as view depth,
// systems/water/under_depth.rs), writing depth; `fs_marked` marks the reactive target beside it.
// Prepended by frame.wgsl, the lighting and the rain's part.

// A body's own numbers (body.rs, uniform.rs `BodyGpu`).
struct BodyBlock {
  // World from the body's frame, and back.
  model: mat4x4<f32>,
  inverse: mat4x4<f32>,
  // x: its form (0 sea, 1 lake drawn as the clipmap, 2 lake over its outline's mesh, 3 river), y: 1 endless, zw: half
  // its rectangle along the frame's x and z.
  kind: vec4<f32>,
  // rgb: absorption per metre, w: how much foam every source lays down.
  absorption: vec4<f32>,
  // rgb: scattering per metre, w: unused.
  scattering: vec4<f32>,
  // rgb: the foam's colour, w: how strongly the disturbance is drawn.
  foam_color: vec4<f32>,
  // xy: the wind's direction in the frame's xz, z: its speed (m/s), w: how far its waves are raised (a lake's
  // exposure; 1 for a sea).
  wind: vec4<f32>,
  // x: 1 drawn with the planar reflection, y: 1 when the screen's reflections were traced for it (it is in the
  // prepass), z: unused, w: the mips of
  // scene_color past its first the refraction blurs by (0: none).
  look: vec4<f32>,
  // x: how agitated it is (0 still .. 1 a gale's sea: the contact foam's band; a river's is told by its current, and
  // 0 here), y: its waves' significant height (m), z: a river's fastest current (m/s), w: unused.
  agitation: vec4<f32>,
  // x: the water's clock (s, folded: uniform.rs clock), y: the frame's step (s), w: 1 with the eye under the surface.
  clock: vec4<f32>,
  // The surface at the lens: x its level at the eye (world y) and yz its slopes along x and z there, over a mesh; w how
  // far from the eye (m) it is the tick's alone (`off_lens`).
  lens: vec4<f32>,
  // w, h, 1/w, 1/h of the target.
  screen: vec4<f32>,
  // The camera's view projection without the temporal jitter, now and a frame earlier (the prepass's velocity).
  motion: array<mat4x4<f32>, 2>,
};

// What the body's form maps over it (uniform.rs `FormGpu`).
struct FormBlock {
  // The form map (binding 6): x, y its texel (0, 0)'s centre in the frame's xz (a seabed), z its texel (m),
  // w what it holds: 0 nothing, 1 a seabed (depth, distance to the waterline, the distance's gradient xz),
  // 2 a river's flow over its ribbon's uv (its signed velocity in the frame's xz over the river's fastest,
  // its whiteness, its depth over its deepest).
  map: vec4<f32>,
  // xy: its texels along x and y, zw unused.
  map_size: vec4<f32>,
  // The disturbance's square (binding 7): xy its centre (frame xz), z one over its side (1/m), w 1 over this body.
  stir: vec4<f32>,
  // og.WaterSurface's heights (binding 8): x its side (m), y its points along a side, z 1 with them, w unused.
  heights: vec4<f32>,
  // Where falls land, under a toon style: the centre and the radius of one's plunge, then the line from its centre to
  // an end (frame xz), how white it is (0: no more of them) and how far off the centre's height its pool may stand.
  falls: array<array<vec4<f32>, 2>, 16>,
};

struct WaterUniform {
  body: BodyBlock,
  waves: WavesBlock,
  foam: FoamBlock,
  form: FormBlock,
};

@group(1) @binding(0) var<uniform> water: WaterUniform;
// The body's wave field (waves/mod.rs): the FFT's cascades, mipped.
@group(1) @binding(1) var water_waves: texture_2d_array<f32>;
// The foam field (foam/mod.rs): its levels and the foam's micro-structure.
@group(1) @binding(2) var water_foam: texture_2d_array<f32>;
// The frame drawn so far (the refraction's source).
@group(1) @binding(3) var scene_color: texture_2d<f32>;
// The view depth of what lies under the surface (r; the prepass's before the water, or the main pass's: under_depth.rs).
@group(1) @binding(4) var under_depth: texture_2d<f32>;
// The planar reflection pass's frame (the mirrored camera's view, flipped left to right), when this body is drawn with it.
@group(1) @binding(5) var reflection_tex: texture_2d<f32>;
// The form map (FormBlock.map), read with textureLoad and filtered by hand.
@group(1) @binding(6) var form_map: texture_2d<f32>;
// The disturbance (disturbance.rs): (height, its slopes along x and z, foam), its square about the camera.
@group(1) @binding(7) var disturbance: texture_2d<f32>;
// og.WaterSurface's heights (r).
@group(1) @binding(8) var heights: texture_2d<f32>;
@group(1) @binding(9) var water_repeat: sampler;
@group(1) @binding(10) var water_clamp: sampler;

struct WaterOut {
  @builtin(position) clip: vec4<f32>,
  @location(0) world: vec3<f32>,
  // The rest point the vertex came from (frame xz): where its waves are read.
  @location(1) rest: vec2<f32>,
  // A mesh's uv (a river's ribbon: u across from the left bank, v down it); the rest point elsewhere.
  @location(2) uv: vec2<f32>,
  // Where the vertex stands now and stood a frame earlier, in clip space without the jitter (the prepass's velocity).
  @location(3) now: vec4<f32>,
  @location(4) prev: vec4<f32>,
  @location(5) bed_slope: vec2f,
};

const FORM_SEA: f32 = 0.0;
const FORM_LAKE_CLIP: f32 = 1.0;
const FORM_LAKE_MESH: f32 = 2.0;
const FORM_RIVER: f32 = 3.0;

fn water_form() -> f32 { return water.body.kind.x; }
fn water_is(form: f32) -> bool { return abs(water.body.kind.x - form) < 0.5; }

// ---- The form's maps ----------------------------------------------------------------------------------------------

// The form map bilinear at texel coordinate `g` (texel centres at whole numbers).
fn form_map_at(g: vec2<f32>) -> vec4<f32> {
  let size = vec2<i32>(water.form.map_size.xy);
  let i = clamp(vec2<i32>(floor(g)), vec2<i32>(0), size - 2);
  let f = clamp(g - vec2<f32>(i), vec2<f32>(0.0), vec2<f32>(1.0));
  let a = textureLoad(form_map, i, 0);
  let b = textureLoad(form_map, i + vec2<i32>(1, 0), 0);
  let c = textureLoad(form_map, i + vec2<i32>(0, 1), 0);
  let d = textureLoad(form_map, i + vec2<i32>(1, 1), 0);
  return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}

// The seabed under frame point `p` (xz).
fn shore_at(p: vec2<f32>) -> ShoreSample {
  if (abs(water.form.map.w - 1.0) > 0.5) { return NO_SHORE; }
  let g = (p - water.form.map.xy) / water.form.map.z;
  let size = vec2<i32>(water.form.map_size.xy);
  if (any(g < vec2<f32>(0.0)) || any(g > water.form.map_size.xy - 1.0)) { return NO_SHORE; }
  let i = clamp(vec2<i32>(floor(g)), vec2<i32>(0), size - 2);
  let f = clamp(g - vec2<f32>(i), vec2<f32>(0.0), vec2<f32>(1.0));
  let a = textureLoad(form_map, i, 0);
  let b = textureLoad(form_map, i + vec2<i32>(1, 0), 0);
  let c = textureLoad(form_map, i + vec2<i32>(0, 1), 0);
  let d = textureLoad(form_map, i + vec2<i32>(1, 1), 0);
  return shore_between(g, water.form.map_size.xy, a, b, c, d, f);
}

// A river's flow at its ribbon's `uv`: x, y its velocity in the frame's xz (m/s), z its whiteness, w its depth (m).
fn river_at(uv: vec2<f32>) -> vec4<f32> {
  if (abs(water.form.map.w - 2.0) > 0.5) { return vec4<f32>(0.0); }
  let g = uv * (water.form.map_size.xy - 1.0);
  let s = form_map_at(g);
  return vec4<f32>(s.xy * water.body.agitation.z, s.z, s.w * water.waves.clock.z);
}

// The fine grid's change in stage and velocity, shared with foam transport.
// Its toroidal addressing is valid only within the current world window.
fn river_delta(p: vec2f) -> vec3f {
  if (water.foam.head.x < 0.5) { return vec3f(0); }
  let win = water.foam.window[0];
  let d = abs(p - win.xy);
  let edge = win.w - max(d.x, d.y);
  if (edge <= win.z) { return vec3f(0); }
  let uv = p * water.foam.place[0].z + water.foam.place[0].xy;
  return textureSampleLevel(water_foam, water_repeat, uv, u32(water.foam.head.x), 0.0).xyz * smoothstep(win.z, 4.0 * win.z, edge);
}

// How much of the relief only the renderer knows (`river_delta`, `stir_at`) the surface is raised by at `p`: none by the
// lens. There the surface drawn is the tick's, by which the frame is told to be over or under the water (underwater.rs):
// drawn a few centimetres off it, the near plane cut into water the frame still saw as air.
fn off_lens(p: vec3<f32>) -> f32 {
  let near = max(water.body.lens.w, 1e-3);
  return smoothstep(near, 3.0 * near, distance(p, frame.view_pos.xyz));
}

// The disturbance at frame point `p` (xz): (height, its slopes along x and z, foam); none off its square.
fn stir_at(p: vec2<f32>) -> vec4<f32> {
  if (water.form.stir.w < 0.5) { return vec4<f32>(0.0); }
  let uv = (p - water.form.stir.xy) * water.form.stir.z + 0.5;
  if (any(uv <= vec2<f32>(0.0)) || any(uv >= vec2<f32>(1.0))) { return vec4<f32>(0.0); }
  // Faded out towards the square's edge, so its waves never end in a line.
  let edge = min(min(uv.x, 1.0 - uv.x), min(uv.y, 1.0 - uv.y));
  // A quadratic B-spline across the half-metre cells. Split the centre
  // weight between two linear samples per axis so the reflected image
  // bends continuously as a crest passes a grid line.
  let size = vec2<f32>(textureDimensions(disturbance));
  let p0 = uv * size;
  let centre = floor(p0) + 0.5;
  let f = fract(p0);
  let lo = (centre - (1.0 - f) * (1.0 - f)) / size;
  let hi = (centre + f * f) / size;
  let value = textureSampleLevel(disturbance, water_clamp, lo, 0.0)
    + textureSampleLevel(disturbance, water_clamp, vec2<f32>(lo.x, hi.y), 0.0)
    + textureSampleLevel(disturbance, water_clamp, vec2<f32>(hi.x, lo.y), 0.0)
    + textureSampleLevel(disturbance, water_clamp, hi, 0.0);
  // The FFT continues through land. Never lift a dry part of the clipmap.
  let shore = shore_at(p);
  let wet = smoothstep(0.0, 0.5, min(shore.depth, shore.distance));
  return value * (0.25 * smoothstep(0.0, 0.1, edge) * wet * water.body.foam_color.w);
}

// og.WaterSurface's height at the body's local point (x, z), bilinear; 0 without its heights or off them.
fn surface_height(local: vec2<f32>) -> f32 {
  if (water.form.heights.z < 0.5) { return 0.0; }
  let n = water.form.heights.y;
  let cell = water.form.heights.x / max(n - 1.0, 1.0);
  let g = (local + vec2<f32>(water.form.heights.x * 0.5)) / cell;
  if (any(g < vec2<f32>(0.0)) || any(g > vec2<f32>(n - 1.0))) { return 0.0; }
  let i = clamp(vec2<i32>(floor(g)), vec2<i32>(0), vec2<i32>(i32(n) - 2));
  let f = g - vec2<f32>(i);
  let a = textureLoad(heights, i, 0).r;
  let b = textureLoad(heights, i + vec2<i32>(1, 0), 0).r;
  let c = textureLoad(heights, i + vec2<i32>(0, 1), 0).r;
  let d = textureLoad(heights, i + vec2<i32>(1, 1), 0).r;
  return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}

// The body's local xz of frame point `p` (xz, at its level).
fn body_local(p: vec2<f32>) -> vec2<f32> {
  return (water.body.inverse * vec4<f32>(p.x, water.body.model[3].y, p.y, 1.0)).xz;
}

// ---- The vertices ---------------------------------------------------------------------------------------------------

// A point `p` of a sea drawn to the horizon (water.waves.clip.z its reach, 0 for any other body) farther over the
// level than its reach from the eye, moved along its view ray to that reach: in the frame where it was, inside the
// far plane. The sea past the far plane was clipped there, short of the horizon by the eye's height over the far
// plane's distance (a dozen pixels from a hill), and the sky's ground showed through between, unlike the sea.
fn sea_in_reach(p: vec3<f32>) -> vec3<f32> {
  let reach = water.waves.clip.z;
  let to = p - frame.view_pos.xyz;
  let along = length(to.xz);
  if (reach <= 0.0 || along <= reach) { return p; }
  return frame.view_pos.xyz + to * (reach / along);
}

// The clipmap's vertex (a sea; a lake drawn as the clipmap): the composer's waves, then og.WaterSurface's heights and
// the disturbance over them.
@vertex
fn vs_clip(@builtin(vertex_index) vi: u32) -> WaterOut {
  let c = clip_vertex(vi);
  var o: WaterOut;
  let level = water.body.model[3].y;
  var lift = surface_height(body_local(c.rest));
  lift += stir_at(c.rest).x * off_lens(vec3<f32>(c.rest.x, level + lift, c.rest.y) + c.d);
  let world = sea_in_reach(vec3<f32>(c.rest.x, level + lift, c.rest.y) + c.d);
  let before = sea_in_reach(vec3<f32>(c.rest.x, level + lift, c.rest.y) + c.d_prev);
  o.clip = frame.view_proj * vec4<f32>(world, 1.0);
  o.now = water.body.motion[0] * vec4<f32>(world, 1.0);
  o.prev = water.body.motion[1] * vec4<f32>(before, 1.0);
  o.world = world;
  o.rest = c.rest;
  o.uv = c.rest;
  return o;
}

// A mesh's vertex (a river's ribbon, a lake's outline): in the body's frame, its waves the pixels' alone.
@vertex
fn vs_mesh(@location(0) position: vec3<f32>, @location(1) normal: vec3<f32>, @location(2) uv: vec2<f32>) -> WaterOut {
  var world = water.body.model * vec4<f32>(position, 1.0);
  if (water_is(FORM_RIVER)) { world.y += river_delta(world.xz).x * off_lens(world.xyz); }
  var o: WaterOut;
  o.clip = frame.view_proj * world;
  o.now = water.body.motion[0] * world;
  o.prev = water.body.motion[1] * world;
  o.world = world.xyz;
  o.rest = world.xz;
  o.uv = uv;
  if (water_is(FORM_RIVER)) {
    o.bed_slope = -normal.xz / max(normal.y, 0.01);
  }
  return o;
}

// ---- The pixel ------------------------------------------------------------------------------------------------------

fn screen_uv(p: vec3<f32>) -> vec2<f32> {
  let c = frame.view_proj * vec4<f32>(p, 1.0);
  let ndc = c.xy / max(c.w, 1e-6);
  return vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
}

fn under_texel(uv: vec2<f32>) -> vec2<i32> {
  let size = vec2<i32>(textureDimensions(under_depth));
  return clamp(vec2<i32>(uv * vec2<f32>(size)), vec2<i32>(0), size - 1);
}

// How strongly the wind raises the inland waves at frame point `p`: the body's exposure, in patches the wind carries
// (cat's paws: two octaves of value noise some 40 m across, drifting at half the wind), so an open lake has rough
// and glassy stretches; a sea's waves are its own.
fn wave_amp(p: vec2<f32>) -> f32 {
  if (water_is(FORM_SEA)) { return 1.0; }
  let drift = water.body.wind.xy * water.body.wind.z * 0.5 * water.body.clock.x;
  let q = (p - drift) / 40.0;
  let patches = 0.65 * value_noise2(q, 41) + 0.35 * value_noise2(q * 2.13, 42);
  return water.body.wind.w * smoothstep(0.15, 0.75, patches);
}

// The foam's light (foam_look `f` over water whose own colour is `under`): a layer of bubbles, its albedo the foam's
// colour, its opacity its thickness's. Light crosses it scattered many times, so the sun lights a face turned
// partly away (wrapped further the thicker it is) and the sky lights it from above; the relief's hollows are darker
// (their sky half hidden). Thin, old foam lets the water's colour through and is wet: darker, and the surface's
// highlight stays on it. The lamps light it (at pixel `px`, at `p` seen along `v`) as the sun does.
fn foam_light(f: FoamLook, n: vec3<f32>, l: vec3<f32>, sun_e: vec3<f32>, sky_e: vec3<f32>, px: vec2<f32>, p: vec3<f32>, v: vec3<f32>) -> vec3<f32> {
  let albedo = water.body.foam_color.rgb * mix(1.0, 0.55, f.wet);
  let wrap = 0.35 + 0.5 * f.thickness;
  let nb = normalize(n - vec3<f32>(f.bump.x, 0.0, f.bump.y));
  let sun = max((dot(nb, l) + wrap) / (1.0 + wrap), 0.0) / PI;
  let hollow = mix(0.7, 1.0, clamp(nb.y, 0.0, 1.0));
  // A thin layer scatters back less of the light than a deep pile: the rest goes down into the water under it.
  let back = mix(0.45, 1.0, f.thickness);
  var lamps = vec3<f32>(0.0);
  if (OG_LOCAL_LIGHTS && f.opacity > 0.0) {
    let lights = frame_lights(px, p);
    for (var k = 0u; k < lights.y; k++) {
      let one = frame_light(lights, k);
      let r = local_reach(one, 1.0, p, v);
      let facing = max((dot(nb, r.l) + wrap) / (1.0 + wrap), 0.0) / PI;
      if (!r.lit || facing <= 0.0) { continue; }
      lamps += r.radiance * light_visibility(ShadowLight(one, false), p, r.l, INTEGRATED) * facing;
    }
  }
  return albedo * back * (sun_e * sun + sky_e * hollow + lamps);
}

// The waves a pixel of the surface sees (every derivative taken here, before any branch on a per-pixel value): its
// mean slope and the covariance of the slopes it does not hold (the composer's waves, the disturbance's and the rain's
// rings over them, widened by the slopes' change across the pixel: Kaplanyan 2016's geometric antialiasing), the
// composer's surface, a river's current and whiteness there, the disturbance, the pixel's footprint (m: its longer
// side, and its area in m²) and the slope variance of the facets no wave draws in it (the spectrum's tail and the rain's
// rings: the highlight's glints, water_glitter.wgsl).
struct PixelWaves {
  slope: vec2<f32>,
  cov: vec3<f32>,
  surface: WaveSurface,
  flow: vec2<f32>,
  white: f32,
  stir: vec4<f32>,
  footprint: f32,
  area: f32,
  facets: f32,
};

fn pixel_waves(in: WaterOut) -> PixelWaves {
  let p = in.world;
  let gx = dpdxFine(in.rest);
  let gy = dpdyFine(in.rest);
  var o: PixelWaves;
  o.footprint = max(length(gx), length(gy));
  o.area = abs(gx.x * gy.y - gx.y * gy.x);
  var r = vec4<f32>(0.0);
  var hydraulic_slope = vec2f(0);
  if (water_is(FORM_RIVER)) {
    r = river_at(in.uv);
    let delta = river_delta(in.rest);
    r = vec4f(r.xy + delta.yz, r.z, max(r.w + delta.x, 0.0));
    if (water.foam.head.x > 0.5) {
      let dx = vec2f(water.foam.window[0].z, 0);
      hydraulic_slope = vec2f(river_delta(in.rest + dx).x - river_delta(in.rest - dx).x,
                             river_delta(in.rest + dx.yx).x - river_delta(in.rest - dx.yx).x) / (2.0 * dx.x);
    }
    o.white = river_white(r.xy, r.w, r.z);
  }
  o.flow = r.xy;
  let df = mat2x2<f32>(dpdxFine(r.xy), dpdyFine(r.xy));
  let amp = wave_amp(in.rest);
  o.surface = wave_surface(in.rest, gx, gy, r, df, amp);
  o.facets = water.waves.tail.x * amp * amp;
  o.stir = stir_at(in.rest);
  var slope = in.bed_slope + hydraulic_slope + o.surface.slope + o.stir.yz;
  var cov = o.surface.cov;
  // The rain's rings where the sky is open over the water (a puddle's: weather_rain.wgsl), their slopes a pixel
  // cannot hold kept as spread.
  if (OG_WEATHER && frame.weather.w > 0.0) {
    let up = vec3<f32>(0.0, 1.0, 0.0);
    let rain = frame.weather.w * weather_open(p, up);
    slope -= weather_ripples(p.xz + frame.origin.xz, frame.time.x, o.footprint) * rain;
    let held = weather_ripples_held(o.footprint);
    let spread = WEATHER_RIPPLES_SPREAD * rain * rain * (1.0 - held * held);
    cov += vec3<f32>(spread, spread, 0.0);
    o.facets += 2.0 * spread;
  }
  // The slopes' change across the pixel widens the lobe (geometric specular antialiasing, Kaplanyan 2016), up to the
  // surface's whole slope variance (Cox and Munk's at its wind, stats.w; at least 0.004, so a calm lake's ripples
  // still filter): what it adds is the drawn slopes the pixel averages, which LEAN already counts once they fade, so
  // far off (a grazing pixel spans many waves) it never widens the lobe past the sea's own and dims the horizon.
  let dsx = dpdxFine(slope);
  let dsy = dpdyFine(slope);
  let aa = vec3<f32>(dsx.x * dsx.x + dsy.x * dsy.x, dsx.y * dsx.y + dsy.y * dsy.y, dsx.x * dsx.y + dsy.x * dsy.y) * 0.5;
  let room = max(max(water.waves.stats.w, 0.004) - (cov.x + cov.y), 0.0);
  cov += aa * min(1.0, room / max(aa.x + aa.y, 1e-8));
  o.slope = slope;
  // Kept a covariance: the filtered moments (LEAN's second moments less the square of the mean, a river's two flow
  // phases through its stretch) can leave a variance under zero or the cross term past what the variances allow,
  // whose roughness and Gaussian are then no number.
  let xx = max(cov.x, 0.0);
  let zz = max(cov.y, 0.0);
  let bound = 0.99 * sqrt(xx * zz);
  o.cov = vec3<f32>(xx, zz, clamp(cov.z, -bound, bound));
  return o;
}

// What lies under the surface along the refracted view at `ruv`, `path` metres of water away, for a pixel
// `footprint` metres across: the frame drawn so far, blurred where it has mips (body.look.w) by the cone the facets'
// roughness spreads the refracted rays over along the path (a quarter of the facets' tilt: 1 - 1/1.333), measured in
// the pixels it covers at the surface.
fn refracted_color(ruv: vec2<f32>, path: f32, rough: f32, footprint: f32) -> vec3<f32> {
  var lod = 0.0;
  if (water.body.look.w > 0.0) {
    let spread = 0.25 * rough * min(path, 30.0);
    lod = clamp(log2(max(spread / max(footprint, 1e-4), 1.0)), 0.0, water.body.look.w);
  }
  return unexposed(textureSampleLevel(scene_color, water_clamp, ruv, lod).rgb);
}

// The roughness of a surface that spreads what is seen through it as wide as light scattered nearly along its way in
// the water is spread (water_phase's forward lobe: half of it within 6 degrees, over a quarter of the facets' tilt).
const WATER_BLUR: f32 = 0.45;

// The facets' roughness the slopes a pixel does not hold give (the reflections' lobe).
fn water_roughness(cov: vec3<f32>) -> f32 {
  return clamp(sqrt(sqrt(cov.x + cov.y)), 0.0, 1.0);
}

// What a pixel of the surface shows (`fs`) and the marks it leaves for the temporal resolve (`fs_marked`,
// post/reactive.rs): its foam's coverage (the foam's pattern moves over the surface, which its velocity does not
// follow) and its highlight's light (the glitter changes from frame to frame).
struct WaterShade {
  color: vec3<f32>,
  mark: vec2<f32>,
};

// The share of the foam's coverage it marks: half (its pattern drifts slowly against the surface).
const FOAM_REACTIVE: f32 = 0.5;

// The current of a river as agitated as a gale's sea (m/s).
const RIVER_TORRENT: f32 = 4.0;

// How high a mesh's water laps what stands in it (m), `speed` its current there: a still water's meniscus and lap and a
// share of the stream's velocity head, the film it leaves on its bank (shore.rs bank_film).
fn lap_height(speed: f32) -> f32 {
  return 0.03 + 0.2 * speed * speed / (2.0 * 9.81);
}

// Whether the surface is seen from under it: by the side of the triangle drawn, `front` its upper one. A crest that
// stands over the eye is still seen from above. A lake's outline is a game's own mesh, wound either way, and level. An
// eye out of the water and over a pixel sees no surface from below: there a folded crest turns its triangles over.
fn seen_from_below(in: WaterOut, front: bool) -> bool {
  let under = dot(vec3<f32>(-in.bed_slope.x, 1.0, -in.bed_slope.y), toward_eye(in.world)) < 0.0;
  if (water_is(FORM_LAKE_MESH)) { return under; }
  return !front && (under || water.body.clock.w > 0.5);
}

// Whether a river's surface is seen from `below` by an eye that is not in it: through the open end of a reach over a
// fall. What closes that end is the falling water, which is drawn as itself.
fn through_open_end(below: bool) -> bool {
  return water_is(FORM_RIVER) && water.body.clock.w < 0.5 && below;
}

// How far of `path` metres a view ray down from a river's surface at `uv` runs in its water, `steep` the sine it goes
// down at. What it meets far under the deepest of the river is no bed of it: the ray left by the open end of a reach over
// a fall, and ran no further in water than to the bed of its section.
fn river_run(path: f32, steep: f32, uv: vec2<f32>) -> f32 {
  if (path * steep < 1.5 * water.waves.clock.z) { return path; }
  let depth = max(river_at(uv).w, river_at(vec2<f32>(0.5, uv.y)).w);
  return min(path, depth / max(steep, 0.05));
}

// The strokes a brush lays along a current: noise long in the flow (0 to 1), `at` in metres, `wide` metres across,
// carried by the current in two phases that fade into each other, so it never shears.
fn water_strokes(at: vec2<f32>, flow: vec2<f32>, wide: f32, time: f32) -> f32 {
  let speed = length(flow);
  let along = select(vec2<f32>(1.0, 0.0), flow / max(speed, 1e-3), speed > 0.02);
  let across = vec2<f32>(-along.y, along.x);
  // A stroke is carried its own length before another takes its place.
  let life = 8.0 * wide / max(speed, 0.2);
  let phase = fract(vec2<f32>(time / life, time / life + 0.5));
  let q0 = at - flow * (phase.x * life);
  let q1 = at - flow * (phase.y * life);
  let grain = vec2<f32>(0.1, 1.0) / wide;
  let s0 = value_noise2(vec2<f32>(dot(q0, along), dot(q0, across)) * grain, 51);
  let s1 = value_noise2(vec2<f32>(dot(q1, along), dot(q1, across)) * grain + 17.0, 51);
  return mix(s0, s1, abs(2.0 * phase.x - 1.0));
}

// How far round a pixel a drawn shore is read (m): past the ground's own triangles' bends.
const SHOAL_REACH: f32 = 0.75;

// The depth (m, straight down) under a drawn surface at `p`, `lie` the plane it lies in, `straight` metres of the view
// along `v` from its bed: the mean of what lies round it, heights over the water counting under zero, so a shelving
// shore bends as a brush does where the ground's triangles meet in corners; the depth itself against a face too steep
// for its corners to show (x); and how far the drawn edge stands in from the ground's own waterline (y, 0 to 1).
fn drawn_shoal(p: vec3<f32>, lie: vec3<f32>, v: vec3<f32>, straight: f32, footprint: f32) -> vec2<f32> {
  let here = straight * max(v.y, 0.0);
  let near = 1.0 - smoothstep(0.1, 0.25, footprint);
  if (near <= 0.0 || here > 2.0 || frame.view_pos.w > 0.5) { return vec2<f32>(here, 0.0); }
  let size = vec2<f32>(textureDimensions(under_depth));
  let own = clamp(here, 0.0, 1.2);
  var sum = vec3<f32>(own, own * own, 1.0);
  // Read in pairs across the point, whose mean over an even slope is the depth there: a pair the screen does not hold
  // is left out without a bend.
  for (var k = 0u; k < 6u; k++) {
    let turn = 2.39996 * f32(k);
    let off = SHOAL_REACH * sqrt((f32(k) + 0.7) / 6.0) * vec2<f32>(cos(turn), sin(turn));
    var pair = vec2<f32>(0.0);
    var held = 1.0;
    for (var side = 0u; side < 2u; side++) {
      let to = select(off, -off, side == 1u);
      let uv = screen_uv(p + vec3<f32>(to.x, -dot(to, lie.xz) / lie.y, to.y));
      let inside = min(uv, 1.0 - uv);
      held *= smoothstep(0.0, 0.015, min(inside.x, inside.y));
      if (held <= 0.0) { break; }
      // The point its texel holds.
      let texel = floor(uv * size);
      let ndc = (texel + 0.5) / size * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0);
      let through = frame.inv_view_proj * vec4<f32>(ndc, 1.0, 1.0);
      let ray = through.xyz / through.w - frame.view_pos.xyz;
      let seen = textureLoad(under_depth, vec2<i32>(texel), 0).r / dot(ray, frame.view_forward.xyz) * ray
        + frame.view_pos.xyz - p;
      // What stands between the eye and the shore is none of it.
      if (dot(seen.xz, seen.xz) > 9.0 && seen.y > -0.5) { held = 0.0; break; }
      pair[side] = clamp(-dot(seen, lie) / lie.y, -0.12, 1.2);
    }
    sum += held * vec3<f32>(pair.x + pair.y, dot(pair, pair), 2.0);
  }
  let mean = sum.x / sum.z;
  let spread = sqrt(max(sum.y / sum.z - mean * mean, 0.0));
  let shelving = near * (1.0 - smoothstep(0.28, 0.45, spread));
  return vec2<f32>(mix(here, mean, shelving), shelving);
}

// The froth where falls land on a drawn surface at `p` (0 to 1): solid where the water strikes, breaking into lumps
// that ride out over the pool and thin.
fn fall_froth(p: vec3<f32>, time: f32, footprint: f32) -> f32 {
  var froth = 0.0;
  for (var k = 0u; k < 16u; k++) {
    let at = water.form.falls[k][0];
    let how = water.form.falls[k][1];
    if (how.z <= 0.0) { break; }
    let d = p.xz - at.xz;
    let long = max(length(how.xy), 1e-3);
    let reach = 0.5 + (at.w - long) * how.z;
    let axis = how.xy / long;
    let across = dot(d, axis);
    let out = length(d - axis * clamp(across, -long, long));
    if (abs(p.y - at.y) > how.w || out > 3.0 * reach) { continue; }
    let q = vec2<f32>(across, out - 0.7 * time);
    let lumps = 0.6 * value_noise2(q * vec2<f32>(1.5, 2.2), 55) + 0.4 * value_noise2(q * vec2<f32>(3.7, 5.1), 56);
    let soft = clamp(3.0 * footprint, 0.03, 0.3);
    froth = max(froth, smoothstep(-soft, soft, lumps - mix(0.1, 0.9, smoothstep(0.0, 3.0, out / reach))));
  }
  return froth;
}

// The surface under a toon style, drawn as a brush would: two flat tones of the water's own hue over the bed that
// shows through its shallows, the sky laid over it towards grazing views, and white with a clean edge: a line where it
// meets what stands in it, another breaking off it, and what the current breaks, in long strokes down the flow. The
// strokes are of a breadth a pixel holds, so a stream is drawn alike from its bank and from a hill. Nothing is traced
// or bent for it.
fn water_drawn(
  in: WaterOut, pw: PixelWaves, uv: vec2<f32>, l: vec3<f32>, v: vec3<f32>, sun: f32, sun_e: vec3<f32>,
  sky_e: vec3<f32>, lie: vec3<f32>, shoal: vec2<f32>, shoal_rate: f32, gi: GiSample,
) -> WaterShade {
  let p = in.world;
  let at = in.rest + frame.origin.xz;
  let time = water.body.clock.x;
  let speed = length(pw.flow);
  let wander = value_noise2(at * 1.9 + vec2<f32>(0.23, -0.17) * time, 52);
  // Its bed as far down as it looks through the water, which grazing views see drawn out. A drawn shore stands a hand
  // in from the ground's own waterline, and laps.
  let bent = max(-dot(refract(-v, lie, 1.0 / WATER_IOR), lie), 0.05) / max(v.y, 0.05);
  let lap = shoal.y * (0.045 + 0.012 * sin(0.9 * time + 5.0 * wander));
  let depth = (shoal.x - lap) * bent;
  let aa = clamp(shoal_rate * bent, 1e-3, 0.3);
  // Lit in one tone, and in another where something stands in the sun's way.
  let light = frame.light_color.rgb * (max(l.y, 0.0) / PI * mix(style_bands(0.0, 0.0), 1.0, style_cast(sun, 0.0))) + sky_e;

  let bed = refracted_color(uv, 0.0, 0.0, pw.footprint);
  var color = mix(bed, drawn_water(water.body.absorption.rgb, water.body.scattering.rgb, depth, aa) * light, 0.45 + 0.45 * smoothstep(0.05, 0.7, depth));
  // Its facets as broad planes.
  let n = normalize(vec3<f32>(-0.4 * pw.slope.x, 1.0, -0.4 * pw.slope.y));
  let sky = water_environment(reflect(-v, normalize(n + v * max(0.05 - dot(n, v), 0.0))), p, 0.3, gi);
  color = mix(color, sky, 0.7 * water_fresnel(max(dot(n, v), 0.0), 0.15));

  // The breadth of a stroke: a hand near by, else some pixels, in steps of two that fade into each other.
  let size = max(log2(max(pw.footprint, 1e-4) * 5.0 / 0.28), 0.0);
  let octave = floor(size);
  let wide = 0.28 * exp2(octave);
  let run = mix(water_strokes(at, pw.flow, wide, time), water_strokes(at, pw.flow, 2.0 * wide, time), size - octave);
  let broken = clamp(0.75 * pw.white + 0.1 * speed + 0.6 * pw.stir.w, 0.0, 1.0);
  let soft = clamp(pw.footprint / wide, 0.03, 0.15);
  let strokes = max(smoothstep(-soft, soft, run - (0.96 - 0.5 * broken)) * smoothstep(0.04, 0.12, broken),
    fall_froth(p, time, pw.footprint));
  // A few of the shoal's tone tell which way it runs where it breaks nowhere.
  let threads = smoothstep(-soft, soft, run - 0.78) * smoothstep(0.05, 0.3, speed);

  // The line round what stands in it, wider in quick water, its inner edge wandering.
  // From afar a line a pixel wide, however gently its bank shelves.
  let band = (0.035 + 0.05 * min(speed, 2.0)) * (0.5 + wander) * (1.0 - 0.7 * smoothstep(0.03, 0.2, pw.footprint)) + 0.4 * aa;
  let line = 1.0 - smoothstep(band - 0.5 * aa, band + 0.5 * aa, depth);
  let off = 2.2 * band + 0.03 + 0.02 * sin(time * 1.1 + wander * 6.0);
  // It thins out to its ends.
  let thin = smoothstep(0.4, 0.56, wander);
  let second = (1.0 - smoothstep(0.0, aa, abs(depth - off) - 0.018 * thin + aa * (1.0 - thin))) * (1.0 - smoothstep(0.02, 0.08, aa));
  let white = max(max(line, 0.8 * second), strokes) * smoothstep(0.0, 0.5, water.body.absorption.w);

  color = mix(color, drawn_water(water.body.absorption.rgb, water.body.scattering.rgb, 0.0, 0.01) * light, 0.6 * threads);
  color = mix(color, water.body.foam_color.rgb * light, white);
  let held = smoothstep(-0.5 * aa, 0.5 * aa, depth);
  return WaterShade(apply_fog(mix(bed, color, held), p), vec2<f32>(held * white * FOAM_REACTIVE, 0.0));
}

fn water_shade(in: WaterOut, below: bool) -> WaterShade {
  if (frame.light_color.w > 0.5) { return WaterShade(debug_unsupported(in.clip.xy).rgb, vec2<f32>(0.0)); }
  let p = in.world;
  let up = vec3<f32>(0.0, 1.0, 0.0);
  let v = toward_eye(p);
  let l = normalize(frame.light_dir.xyz);
  let px = in.clip.xy;
  let uv = px * water.body.screen.zw;

  // 1. The waves.
  let pw = pixel_waves(in);
  let ws = pw.surface;
  let slope = pw.slope;
  let planar = planar_uv(uv, slope, length(frame.view_pos.xyz - p));
  let planar_dx = dpdxFine(planar);
  let planar_dy = dpdyFine(planar);
  let cov = pw.cov;
  let stir = pw.stir;
  let flow = pw.flow;
  var n = normalize(vec3<f32>(-slope.x, 1.0, -slope.y));
  let here = view_depth_of(p);
  let under_here = textureLoad(under_depth, under_texel(uv), 0).r;
  let edge_rate = fwidthFine(under_here - here);
  let straight = max(under_here - here, 0.0) / max(dot(-v, frame.view_forward.xyz), 0.05);
  // The plane the surface lies in: level, but a river's reach lies down its course's slope.
  let plane = normalize(vec3<f32>(-in.bed_slope.x, 1.0, -in.bed_slope.y));
  var shoal = vec2<f32>(0.0);
  if (style_toon()) { shoal = drawn_shoal(p, plane, v, straight, pw.footprint); }
  let shoal_rate = fwidthFine(shoal.x);

  // 2. The key light and the light around the surface.
  var sun = 1.0;
  if (frame.light_dir.w > 0.5) { sun = light_visibility(SUN_LIGHT, p, up, OFF_SURFACE); }
  let sun_e = frame.light_color.rgb * sun;
  let gi = water_gather(px, p);
  let at_up = ShadeAt(p, up, up, v, px, false, false, false);
  let sky_e = surface_irradiance(at_up, up, gi);
  let unseen = 0.5 * (cov.x + cov.y);

  // From under the surface: Snell's window over the water's own light.
  if (below) {
    let body = water_deep(vec3<f32>(-v.x, max(-v.y, 0.0), -v.z), l, sun_e, sky_e);
    let seen = water_window(p, n, v, is_sky_depth(under_here), sun, unseen, body);
    // What stands over the water was drawn through the water between it and the eye.
    let behind = textureSampleLevel(scene_color, water_clamp, uv, 0.0).rgb;
    return WaterShade(mix(apply_fog(seen.light, p), behind, seen.behind), vec2<f32>(0.0));
  }

  // The facets turned from the eye at a grazing view are the ones it cannot see: the normal is bent to just face it
  // (else the bright sky mirrored at Fresnel 1 along every crest's silhouette).
  n = normalize(n + v * max(0.05 - dot(n, v), 0.0));
  // How steeply the eye looks at the surface is told against its plane; where a crest stands over the eye it just
  // faces it.
  let lie = normalize(plane + v * max(1e-3 - dot(plane, v), 0.0));

  // 3. The body: what lies under the surface along the refracted view, and the light the water scatters.
  if (style_toon()) { return water_drawn(in, pw, uv, l, v, sun, sun_e, sky_e, lie, shoal, shoal_rate, gi); }
  var ruv = refracted_uv(uv, p, v, n, lie, straight, straight);
  var under_at = textureLoad(under_depth, under_texel(ruv), 0).r;
  if (under_at < here) {
    ruv = uv;
    under_at = under_here;
  }
  var path = select(max(under_at - here, 0.0) / max(dot(-v, frame.view_forward.xyz), 0.05), 1e4, is_sky_depth(under_at));
  if (water_is(FORM_RIVER)) { path = river_run(path, dot(v, lie), in.uv); }
  var footprint = pw.footprint;
  // At grazing angles the straight ray can miss a shallow seabed altogether. Project the bent
  // ray's foot onto the captured bed and use the distance it travelled in water, not in air.
  if (water_is(FORM_SEA) && water.form.map.w == 1.0 && path * luma(water_extinction()) > 0.5) {
    let bed = shore_at(p.xz);
    let down = refract(-v, n, 1.0 / WATER_IOR);
    let run = max(bed.depth + p.y - water.body.model[3].y, 0.0) / max(-down.y, 0.1);
    if (bed.inside > 0.0 && run < path && run > 0.0) {
      let foot = p + down * run;
      let at = water_capture_uv(uv, screen_uv(foot));
      let z = textureLoad(under_depth, under_texel(at), 0).r;
      // On a grazing ray a small rise in the bed moves the hit many metres towards the eye.
      // Compare heights along the projected ray, not distances along the view axis.
      let depth = view_depth_of(foot);
      let rise = clamp(abs(foot.y - frame.view_pos.y) / max(depth, 0.1), 0.05, 1.0);
      let miss = abs(z - depth) * select(rise, 1.0, frame.view_pos.w > 0.5) / max(run, 0.1);
      let weight = bed.inside * (1.0 - smoothstep(0.5, 2.0, miss)) * smoothstep(run, 2.0 * run, path);
      // The survey misses local relief; give the two estimates equal weight in inverse distance
      // so a straight ray reaching the sky does not overwhelm a finite depth. Keep the near field
      // where even the straight ray still transmits the bottom.
      let lost = smoothstep(0.5, 2.0, path * luma(water_extinction()));
      // The long axis of a grazing pixel lies along the view. Measure the refracted cone
      // across it instead, or the most distant bottom reads the sharpest mip.
      footprint = mix(footprint, pw.area / max(footprint, 1e-4), weight * lost);
      ruv = mix(ruv, at, weight * lost);
      path = 1.0 / mix(1.0 / path, 1.0 / run, 0.5 * weight * lost);
    }
  }
  let o = water_optics(px, p, v, l, path, ws.crest, frame.light_color.rgb, sun, sky_e);
  var body = refracted_color(ruv, path, water_roughness(cov), footprint) * o.through + o.light;
  if (water.body.look.w > 0.0 && luma(o.blurred) > 0.002) {
    body += refracted_color(ruv, path, WATER_BLUR, footprint) * o.blurred;
  } else {
    body += refracted_color(ruv, path, water_roughness(cov), footprint) * o.blurred;
  }
  let deep = water_deep(water_bent(v), l, sun_e, sky_e) * WATER_LEAVING;

  // 4. Fresnel and the reflection. The facets the eye sees at a grazing view lean towards it (their projected area,
  // their masking: Bruneton et al. 2010), so the mean reflector tilts up; the slopes along the view spread by sigma.
  let v_lie = dot(v, lie);
  let vh = safe_normalize(v - lie * v_lie, vec3<f32>(1.0, 0.0, 0.0));
  let sigma = sqrt(max(vh.x * vh.x * cov.x + vh.z * vh.z * cov.y + 2.0 * vh.x * vh.z * cov.z, 1e-6));
  let a_v = max(v_lie, 1e-3) / max(sqrt(1.0 - v_lie * v_lie), 1e-3) / (1.4142 * sigma);
  let nv = normalize(n + vh * (0.32 * sigma * (1.0 - smoothstep(0.0, 2.5, a_v))));
  let r = reflect(-v, nv);
  let fresnel = water_fresnel(dot(n, v), sigma);
  let rough = water_roughness(cov);
  let at_n = ShadeAt(p, n, up, v, px, false, true, false);
  var reflected: vec3<f32>;
  if (water.body.look.x > 0.5) {
    let rise = 0.5 * frame.view_proj[1].xy;
    let spread = mirror_spread(px, rough, v.y, rise, f32(frame.drawn.w % 64u));
    reflected = water_planar(uv, planar, planar_dx, planar_dy, spread);
  } else {
    reflected = water_reflected(r, p, rough, sigma, deep, at_n, px, gi);
  }
  var color = mix(body, reflected, fresnel);

  // 5. The key light's highlight, and the local lights' on the same lobe.
  var spec = water_glints(
    water_glitter(slope, cov, v, l, sun_e), sun_e, in.rest + frame.origin.xz, pw.area, slope, cov, pw.facets, v, l,
    water.body.clock.x,
  );
  let s = Surface(vec3<f32>(0.0), 0.0, max(rough, 0.02), vec3<f32>(WATER_F0), 0.0, 0.0, n, 0.0);
  spec += local_lights_on(px, s, p, n, up, up, v, false, false, 1.0);

  // 6. The foam: the field's (or its sources' of the moment) and the band where the water meets what stands in it,
  // wider the more the water moves; a still pond has none.
  let depth_under = straight * max(-dot(refract(-v, lie, 1.0 / WATER_IOR), lie), 0.05);
  // The band's foam grows with the square of the agitation (the energy its waves or current bring to the edge): a
  // gale's sea breaks white against a rock, a brisk river laps a thin broken line, a pond none.
  // A river's is its current's there, at the bank as fast as in midstream: a slow pool of a torrent laps as a pond.
  var agitation = water.body.agitation.x;
  if (water_is(FORM_RIVER)) {
    agitation = clamp(max(length(flow), length(river_at(vec2<f32>(0.5, in.uv.y)).xy)) / RIVER_TORRENT, 0.0, 1.0);
  }
  let band = 0.03 + 0.5 * agitation;
  // Contact breaks in patches. A thin film at the bank cannot support a
  // solid white ribbon, even where the foam field carries old froth in.
  let patches = smoothstep(0.35, 0.85, value_noise2((in.rest + frame.origin.xz) * 1.7, 43));
  let contact = (1.0 - smoothstep(0.0, band, depth_under + 0.5 * edge_rate)) * agitation * agitation * patches;
  var src: FoamSources;
  src.jacobian = ws.jacobian;
  src.surf = ws.surf;
  src.white = pw.white;
  src.speed = length(flow);
  src.stir = stir.w;
  src.contact = contact;
  var foam_s = foam_at(in.rest, pw.footprint, src);
  let amount = water.body.absorption.w * smoothstep(0.0, 0.16, depth_under);
  foam_s.cover *= amount;
  foam_s.lace *= amount;
  var f = foam_look(in.rest, flow, water_is(FORM_RIVER), pw.footprint, foam_s);
  // The history crosses the mouth; match the sea's clump phase over the last two flow rows too.
  let left = (1.0 - in.uv.y) * (water.form.map_size.y - 1.0);
  if (water_is(FORM_RIVER) && water.foam.tiles.w <= FOAM_JOIN && left < 2.0) {
    let sea = foam_look(in.rest, vec2<f32>(0.0), false, pw.footprint, foam_s);
    let t = smoothstep(0.0, 2.0, left);
    f = FoamLook(mix(sea.opacity, f.opacity, t), mix(sea.thickness, f.thickness, t), mix(sea.wet, f.wet, t), mix(sea.bump, f.bump, t));
  }
  let foam_c = foam_light(f, n, l, sun_e, sky_e, px, p, v);
  // The light it passes falls as the layer thickens (1 - e^-4t, at least a film's), so thin foam shows the water.
  let a = f.opacity * (1.0 - exp(-4.0 * max(f.thickness, 0.08))) / (1.0 - exp(-4.0));
  let lit_spec = spec * (1.0 - a * (1.0 - 0.6 * f.wet));
  color = mix(color, foam_c, a) + lit_spec;
  // A mesh's waves are its pixels' alone: its edge stands still where theirs would lap over it. Water shallower than
  // the lap covers the ground for a share of the time, and the ground shows for the rest.
  var held = 1.0;
  if (water_is(FORM_RIVER) || water_is(FORM_LAKE_MESH)) {
    held = smoothstep(0.0, lap_height(length(flow)), depth_under);
    if (held < 1.0) { color = mix(refracted_color(uv, 0.0, 0.0, pw.footprint), color, held); }
  }

  // 7. The air between the surface and the eye, into the frame's exposure (which holds a glint within the half-float
  // target's range: stored as infinity, the bloom and the temporal resolve would spread it as NaN).
  return WaterShade(apply_fog(color, p), held * vec2<f32>(a * FOAM_REACTIVE, luma(exposed(lit_spec))));
}

@fragment
fn fs(in: WaterOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
  let below = seen_from_below(in, front);
  let color = water_shade(in, below).color;
  if (through_open_end(below)) { discard; }
  return vec4<f32>(color, 1.0);
}

// The surface with its marks beside it (post/reactive.rs: location 1, r the coverage, g the light; kept by max).
struct MarkedOut {
  @location(0) color: vec4<f32>,
  @location(1) mark: vec4<f32>,
};

@fragment
fn fs_marked(in: WaterOut, @builtin(front_facing) front: bool) -> MarkedOut {
  let below = seen_from_below(in, front);
  let s = water_shade(in, below);
  if (through_open_end(below)) { discard; }
  return MarkedOut(vec4<f32>(s.color, 1.0), vec4<f32>(s.mark, 0.0, 0.0));
}

// ---- The prepass ----------------------------------------------------------------------------------------------------

// What the surface writes into the depth prepass's targets (frame.wgsl `PrepassTargets`), drawn after the opaque
// surfaces against a copy of their depth, which it writes: its normal (octahedral) and its velocity (uv per frame, the
// vertices' positions now and a frame earlier without the jitter), its view depth and the reflectivity the
// screen-space reflections trace it by (its facets' roughness; seen from under the water, none), no outline, and its
// window depth a frame earlier.
fn prepass_targets(in: WaterOut, below: bool) -> PrepassTargets {
  let pw = pixel_waves(in);
  let n = normalize(vec3<f32>(-pw.slope.x, 1.0, -pw.slope.y));
  let md = pack_motion_depth(in.now, in.prev);
  var o: PrepassTargets;
  o.gbuffer = vec4<f32>(oct_encode(select(n, -n, below)), md.xy);
  let reflectivity = select(reflectivity_bits(water_roughness(pw.cov), 0.0), 0.0, below);
  o.depth = vec4<f32>(view_depth_of(in.world), reflectivity, 0.0, 1.0);
  o.outline = vec4<f32>(0.0);
  o.motion_depth = md.z;
  return o;
}

// The clipmap's, a sea or a lake. It discards nothing: a fragment that may, and writes depth, is shaded where what
// stands before it hides it too.
@fragment
fn fs_prepass(in: WaterOut, @builtin(front_facing) front: bool) -> PrepassTargets {
  return prepass_targets(in, seen_from_below(in, front));
}

// A mesh's, a river's among them.
@fragment
fn fs_prepass_mesh(in: WaterOut, @builtin(front_facing) front: bool) -> PrepassTargets {
  let below = seen_from_below(in, front);
  let o = prepass_targets(in, below);
  if (through_open_end(below)) { discard; }
  return o;
}
