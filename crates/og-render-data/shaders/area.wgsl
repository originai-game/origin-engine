// Area lights and light cookies (area.rs), after lighting.wgsl and
// shadow_local.wgsl in the lit shaders (pbr.wgsl's local_light,
// physical.wgsl's physical_local).
//
// A rect light rides in the light tables as a LocalLight with color_kind.w
// -1 (one-sided) or -2 (two-sided): position_range its centre and range,
// direction_slot.xyz and cone.xyz its half-width and half-height vectors
// (no shadow slot). It is shaded with linearly transformed cosines (Heitz,
// Dupuy, Hill and Neubelt 2016; the fitted GGX tables of their ltc_code,
// resampled to 32 x 32 and held in a 16 KiB uniform so the lit pipelines
// keep their texture slots: frame binding 11).
//
// Cookies are layers of their own array (frame.wgsl `light_cookies`): a
// spot's layer in color_kind.w - 2 (w >= 2), a point's six faces from
// -cone.y - 1 (cone.y < 0). A shadowed rect light's views are tiles of the
// shadow atlas (shadow_local.wgsl `rect_shadow`).

// Four words to a vec4, a uniform array's element.
struct LtcWords { v: array<vec4<u32>, 1024> };
@group(0) @binding(9) var<uniform> ltc_table: LtcWords;

struct LtcSample {
  m: vec4<f32>,       // the inverse transform's a, b, c, d (three.js ltc_1)
  fresnel: vec2<f32>, // the GGX norm and fresnel terms (ltc_2)
};

// An IEEE half (no infinities in the table) decoded by hand:
// unpack2x16float needs a capability some backends lack.
fn ltc_half(h: u32) -> f32 {
  // Copy the fraction and rebias a normal exponent from 15 to 127.
  // Subnormals are integer multiples of 2^-24. Neither case needs exp2.
  let mag = h & 0x7fffu;
  let normal = bitcast<f32>((mag << 13u) + 0x38000000u);
  let v = select(normal, f32(mag) * 5.960464477539063e-8, mag < 0x400u);
  return bitcast<f32>(bitcast<u32>(v) | ((h & 0x8000u) << 16u));
}

fn ltc_pair(w: u32) -> vec2<f32> {
  return vec2<f32>(ltc_half(w & 0xffffu), ltc_half(w >> 16u));
}

fn ltc_texel(x: u32, y: u32) -> LtcSample {
  let t = ltc_table.v[y * 32u + x];
  var s: LtcSample;
  s.m = vec4<f32>(ltc_pair(t.x), ltc_pair(t.y));
  s.fresnel = ltc_pair(t.z);
  return s;
}

// The tables at (roughness, sqrt(1 - n·v)), bilinear.
fn ltc_lookup(uv: vec2<f32>) -> LtcSample {
  let g = clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0)) * 31.0;
  let i = min(vec2<u32>(floor(g)), vec2<u32>(30u));
  let f = g - vec2<f32>(i);
  let a = ltc_texel(i.x, i.y);
  let b = ltc_texel(i.x + 1u, i.y);
  let c = ltc_texel(i.x, i.y + 1u);
  let d = ltc_texel(i.x + 1u, i.y + 1u);
  var s: LtcSample;
  s.m = mix(mix(a.m, b.m, f.x), mix(c.m, d.m, f.x), f.y);
  s.fresnel = mix(mix(a.fresnel, b.fresnel, f.x), mix(c.fresnel, d.fresnel, f.x), f.y);
  return s;
}

fn ltc_edge(v1: vec3<f32>, v2: vec3<f32>) -> vec3<f32> {
  let x = dot(v1, v2);
  let y = abs(x);
  let a = 0.8543985 + (0.4965155 + 0.0145206 * y) * y;
  let b = 3.4175940 + (4.1616724 + y) * y;
  let v = a / b;
  let theta = select(0.5 * inverseSqrt(max(1.0 - x * x, 1e-7)) - v, v, x > 0.0);
  return cross(v1, v2) * theta;
}

// The outline of a rectangle's part over a surface's horizon, seen from the
// surface: a corner cut off leaves five.
struct LtcOutline {
  at: array<vec3<f32>, 5>,
  count: u32,
};

// The surface's frame: the view's way along it, across it, and its normal.
fn ltc_frame(n: vec3<f32>, v: vec3<f32>) -> mat3x3<f32> {
  var t1 = v - n * dot(v, n);
  if (dot(t1, t1) < 1e-10) {
    t1 = orthonormal_basis(n)[0];
  }
  t1 = normalize(t1);
  return transpose(mat3x3<f32>(t1, -cross(n, t1), n));
}

// What lies under the surface lights nothing, whatever the lobe: the fitted
// lobes reach under it, so the cut comes before theirs.
fn ltc_outline(frame: mat3x3<f32>, p: vec3<f32>, rect: array<vec3<f32>, 4>) -> LtcOutline {
  var c = rect;
  var o: LtcOutline;
  o.count = 0u;
  var a = frame * (c[3] - p);
  for (var i = 0u; i < 4u; i++) {
    let b = frame * (c[i] - p);
    if ((a.z > 0.0) != (b.z > 0.0)) {
      o.at[o.count] = mix(a, b, a.z / (a.z - b.z));
      o.count++;
    }
    if (b.z > 0.0) {
      o.at[o.count] = b;
      o.count++;
    }
    a = b;
  }
  return o;
}

// The outline's form factor through the cosine distribution m_inv transforms
// (identity: the diffuse lobe), cut again where that distribution ends.
fn ltc_evaluate(m_inv: mat3x3<f32>, outline: LtcOutline) -> f32 {
  if (outline.count < 3u) { return 0.0; }
  var o = outline;
  // Where the outline leaves the distribution and enters it again.
  var sets = vec3<f32>(0.0);
  var rises = vec3<f32>(0.0);
  var f = 0.0;
  var last = m_inv * o.at[o.count - 1u];
  for (var i = 0u; i < o.count; i++) {
    var a = last;
    var b = m_inv * o.at[i];
    last = b;
    if (a.z <= 0.0 && b.z <= 0.0) { continue; }
    if (a.z <= 0.0) {
      a = mix(a, b, a.z / (a.z - b.z));
      rises = normalize(a);
    } else if (b.z <= 0.0) {
      b = mix(a, b, a.z / (a.z - b.z));
      sets = normalize(b);
    }
    f += ltc_edge(normalize(a), normalize(b)).z;
  }
  return max(f + ltc_edge(sets, rises).z, 0.0);
}

// A rect light's diffuse and specular radiance towards v (three.js's
// RE_Direct_RectArea_Physical), faded to zero at its range.
struct AreaShade {
  diffuse: vec3<f32>,
  specular: vec3<f32>,
};

// Whether a pipeline has the rect lights' code (pipeline_features.rs):
// without it a rect light sends nothing.
override OG_AREA: bool = true;

fn area_shade(light: LocalLight, s: Surface, p: vec3<f32>, n: vec3<f32>, geo: vec3<f32>, v: vec3<f32>) -> AreaShade {
  var o: AreaShade;
  o.diffuse = vec3<f32>(0.0);
  o.specular = vec3<f32>(0.0);
  if (!OG_AREA) { return o; }
  let center = light.position_range.xyz;
  var hw = light.direction_slot.xyz;
  let hh = light.cone.xyz;
  let to_p = p - center;
  let d2 = max(dot(to_p, to_p), 1e-4);
  let window = range_window(light, d2);
  if (window <= 0.0) { return o; }
  // Emits along -(hw × hh); the back face too when two-sided (reversed
  // winding).
  if (dot(to_p, cross(hw, hh)) >= 0.0) {
    if (light.color_kind.w > -1.5) { return o; }
    hw = -hw;
  }
  // A surface the whole rectangle has set behind reflects none of its light:
  // its highest corner over the surface says so, not its centre, past which
  // up to half of it still shines. Translucent leaves can still transmit it.
  let corner = center + hw * select(-1.0, 1.0, dot(geo, hw) > 0.0) + hh * select(-1.0, 1.0, dot(geo, hh) > 0.0);
  let terminator = shadow_terminator(n, geo, normalize(corner - p));
  if (terminator == 0.0 && s.translucency <= 0.0) { return o; }
  let rect = array<vec3<f32>, 4>(center + hw - hh, center - hw - hh, center - hw + hh, center + hw + hh);
  let n_dot_v = clamp(dot(n, v), 1e-4, 1.0);
  let t = ltc_lookup(vec2<f32>(s.roughness, sqrt(1.0 - n_dot_v)));
  let m_inv = mat3x3<f32>(vec3<f32>(t.m.x, 0.0, t.m.y), vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(t.m.z, 0.0, t.m.w));
  let fresnel = s.f0 * t.fresnel.x + (vec3<f32>(1.0) - s.f0) * t.fresnel.y;
  let identity = mat3x3<f32>(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(0.0, 0.0, 1.0));
  let radiance = light.color_kind.rgb * window;
  let front = radiance * terminator;
  let outline = ltc_outline(ltc_frame(n, v), p, rect);
  o.specular = front * fresnel * ltc_evaluate(m_inv, outline);
  // Both diffuse terms below carry (1 - metallic).
  if (s.metallic == 1.0) { return o; }
  let paths = foliage_pigment(s.albedo, s.translucency);
  o.diffuse = front * paths.reflected * (1.0 - s.metallic) * ltc_evaluate(identity, outline);
  if (s.translucency > 0.0) {
    // Integrate the thin leaf's rear diffuse hemisphere over the rectangle.
    o.diffuse += radiance * paths.transmitted * (1.0 - s.metallic) * ltc_evaluate(identity, ltc_outline(ltc_frame(-n, -v), p, rect));
  }
  return o;
}

// The rectangle in a surface's clear coat (an eye's tears too), and what the
// coat leaves of the light for the base under it.
struct AreaCoat {
  specular: vec3<f32>,
  keep: f32,
};

fn area_coat(light: LocalLight, s: Surface, p: vec3<f32>, geo: vec3<f32>, v: vec3<f32>) -> AreaCoat {
  if (!OG_AREA || s.coat <= 0.0) { return AreaCoat(vec3<f32>(0.0), 1.0); }
  // A metal's shade is its reflection alone.
  var coat = s;
  coat.f0 = vec3<f32>(0.04);
  coat.roughness = s.coat_roughness;
  coat.metallic = 1.0;
  coat.translucency = 0.0;
  let n_dot_v = clamp(dot(s.coat_normal, v), 1e-4, 1.0);
  let fresnel = ltc_lookup(vec2<f32>(s.coat_roughness, sqrt(1.0 - n_dot_v))).fresnel;
  let reflected = 0.04 * fresnel.x + 0.96 * fresnel.y;
  return AreaCoat(area_shade(light, coat, p, s.coat_normal, geo, v).specular * s.coat, 1.0 - reflected * s.coat);
}

// A rect light as one beam for a strand at `p`, which light reaches from all
// round: its radiance times the solid angle it fills (Van Oosterom and
// Strackee, 1983) and, last, how far its rays' lean along `strand` varies.
fn area_beam(light: LocalLight, p: vec3<f32>, strand: vec3<f32>) -> vec4<f32> {
  if (!OG_AREA) { return vec4<f32>(0.0); }
  let hw = light.direction_slot.xyz;
  let hh = light.cone.xyz;
  let away = light.position_range.xyz - p;
  let d2 = max(dot(away, away), 1e-4);
  let window = range_window(light, d2);
  if (window <= 0.0 || (light.color_kind.w > -1.5 && dot(away, cross(hw, hh)) <= 0.0)) { return vec4<f32>(0.0); }
  let a = normalize(away - hw - hh);
  let b = normalize(away + hw - hh);
  let c = normalize(away + hw + hh);
  let d = normalize(away - hw + hh);
  let across = dot(a, c);
  let angle = 2.0 * (atan2(abs(dot(a, cross(b, c))), 1.0 + dot(a, b) + dot(b, c) + across)
    + atan2(abs(dot(a, cross(c, d))), 1.0 + dot(c, d) + dot(d, a) + across));
  // Evenly from every point of it, each past the way to its middle.
  let past = strand - away * (dot(strand, away) / d2);
  let lean = vec2<f32>(dot(past, hw), dot(past, hh));
  return vec4<f32>(light.color_kind.rgb * (window * angle), dot(lean, lean) / (3.0 * d2));
}

// A cookie's colour at `uv` of its layer `layer` (frame.wgsl light_cookies).
fn cookie_sample(layer: u32, uv: vec2<f32>) -> vec3<f32> {
  return textureSampleLevel(light_cookies, ibl_sampler, clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0)), layer, 0.0).rgb;
}

// What a light's cookie lets through towards d (from the light to the
// surface): white for a light without one.
fn light_cookie(light: LocalLight, d: vec3<f32>) -> vec3<f32> {
  let kind = light.color_kind.w;
  if (kind > 1.5) {
    let layer = u32(kind) - 2u;
    let axis = light.direction_slot.xyz;
    let up0 = select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(0.0, 0.0, 1.0), abs(axis.y) > 0.99);
    let right = normalize(cross(axis, up0));
    let up = cross(right, axis);
    let z = dot(d, axis);
    if (z <= 1e-4) { return vec3<f32>(0.0); }
    let c = light.cone.x;
    let tan_outer = sqrt(max(1.0 - c * c, 0.0)) / max(c, 1e-4);
    let xy = vec2<f32>(dot(d, right), dot(d, up)) / (z * tan_outer);
    return cookie_sample(layer, vec2<f32>(xy.x * 0.5 + 0.5, 0.5 - xy.y * 0.5));
  }
  if (kind > -0.5 && kind < 0.5 && light.cone.y < 0.0) {
    let base = u32(-light.cone.y) - 1u;
    let face = cube_face(d);
    let a = abs(d);
    var sc = 0.0;
    var tc = 0.0;
    var ma = 1.0;
    switch face {
      case 0u: { sc = -d.z; tc = -d.y; ma = a.x; }
      case 1u: { sc = d.z; tc = -d.y; ma = a.x; }
      case 2u: { sc = d.x; tc = d.z; ma = a.y; }
      case 3u: { sc = d.x; tc = -d.z; ma = a.y; }
      case 4u: { sc = d.x; tc = -d.y; ma = a.z; }
      default: { sc = -d.x; tc = -d.y; ma = a.z; }
    }
    let uv = vec2<f32>(sc, tc) / max(ma, 1e-6) * 0.5 + 0.5;
    return cookie_sample(base + face, uv);
  }
  return vec3<f32>(1.0);
}

// What a point or spot light sends to `p`, before its shadow: `l` the
// way to it, `radiance` its colour through its cookie, by its inverse
// square falloff windowed to zero at its range (UE4's) and by its cone.
// `lit` false where nothing arrives: past the range, outside the cone,
// or behind a surface (normal `n`) that lets no light through
// (`translucency` 0). The one falloff every lit shader's local lights
// take (surface_local_light below, pbr.wgsl local_light, physical.wgsl
// physical_local).
struct LocalReach {
  l: vec3<f32>,
  radiance: vec3<f32>,
  lit: bool,
};

fn local_reach(light: LocalLight, translucency: f32, p: vec3<f32>, n: vec3<f32>) -> LocalReach {
  var o: LocalReach;
  o.radiance = vec3<f32>(0.0);
  o.lit = false;
  let to_light = light.position_range.xyz - p;
  let d2 = max(dot(to_light, to_light), 1e-4);
  var atten = local_falloff(light, d2);
  o.l = to_light * inverseSqrt(d2);
  if (light.color_kind.w > 0.5) { atten *= spot_cone(light, o.l); }
  if (atten <= 0.0 || (dot(n, o.l) <= 0.0 && translucency <= 0.0)) { return o; }
  o.radiance = light.color_kind.rgb * light_cookie(light, -o.l) * atten;
  o.lit = true;
  return o;
}

// The least a light may add to a pixel, as the frame shows it, and be drawn: an
// eighth of an 8-bit step at middle grey.
const LAMP_SEEN: f32 = 0.0005;

// How much of a light that sends `radiance` to `s` is drawn: none of one that
// would add less than LAMP_SEEN where it shines brightest, by the surface's colour
// or at the peak of its highlight, all of one that adds twice that. A candle by
// day costs its shadow and its shading and shows nothing. All of it in a view
// whose exposure is not known (frame/mod.rs UNEXPOSED).
fn lamp_seen(s: Surface, radiance: vec3<f32>) -> f32 {
  if (all(frame.exposure == vec4<f32>(1.0))) { return 1.0; }
  let a = max(s.roughness * s.roughness, 0.002);
  let c = max(s.coat_roughness * s.coat_roughness, 0.002);
  let f = max(s.f0.r, max(s.f0.g, s.f0.b));
  let peak = max(s.albedo.r, max(s.albedo.g, s.albedo.b)) / PI + (f / (a * a) + 0.04 * s.coat / (c * c)) / (4.0 * PI);
  let most = max(radiance.r, max(radiance.g, radiance.b)) * frame.exposure.x * peak;
  return clamp(most / LAMP_SEEN - 1.0, 0.0, 1.0);
}

// A point, spot or rect light's light on a surface for the lit shaders
// that draw no material effects (terrain, scattered copies, the 3D fluid):
// a rect light through linearly transformed cosines (area_light), a point
// or spot by its falloff, cone, shadow and cookie, as pbr.wgsl's
// local_light without the receive switch. `styled`: under the frame's
// material style (lighting.wgsl style_local: its toon bands). Shaded along
// `n` on a surface whose own normal is `geo`, shadowed along `face`; `ms` the surface's
// multi-scattering compensation (lighting.wgsl `multiscatter`).
fn surface_local_light(light: LocalLight, s: Surface, p: vec3<f32>, n: vec3<f32>, geo: vec3<f32>, face: vec3<f32>, v: vec3<f32>, styled: bool, ms: vec3<f32>, pixel: vec2f, ao: f32) -> vec3<f32> {
  if (!OG_LOCAL_LIGHTS) { return vec3<f32>(0.0); }
  let rect = light.color_kind.w < -0.5;
  var r = local_reach(light, s.translucency, p, n);
  if (!rect) {
    r.radiance *= lamp_seen(s, r.radiance);
    if (!r.lit || all(r.radiance <= vec3<f32>(0.0))) { return vec3<f32>(0.0); }
  }
  let shadow = light_visibility(ShadowLight(light, false), p, leaf_shadow_normal(s, face, r.l), ShadowReceiver(true, pixel)) * micro_shadow(ao, dot(n, r.l));
  if (rect) {
    let a = area_shade(light, s, p, n, geo, v);
    return (a.diffuse + a.specular) * shadow;
  }
  if (styled) { return style_local(s, n, geo, v, r.l, shadow, ms) * r.radiance; }
  return source_brdf_ms(s, n, geo, v, r.l, light.position_range.xyz - p, light.source.x, ms) * r.radiance * shadow;
}

// Every point, spot and rect light on a surface for those shaders: the
// lights of the fragment's cluster (`frag`, its pixel; clusters.rs), in
// scene order, or, in a reflection probe's face, whose frame has no
// clusters (probes.rs), every light of the frame, as pbr_fs.wgsl's
// every-light branch. A face read the main camera's first cluster before.
fn local_lights_on(frag: vec2<f32>, s: Surface, p: vec3<f32>, n: vec3<f32>, geo: vec3<f32>, face: vec3<f32>, v: vec3<f32>, styled: bool, on_screen: bool, ao: f32) -> vec3<f32> {
  var color = vec3<f32>(0.0);
  let lights = frame_lights(frag, p);
  if (lights.y == 0u) { return color; }
  let ms = surface_multiscatter(s, n, v);
  for (var k = 0u; k < lights.y; k++) {
    color += surface_local_light(frame_light(lights, k), s, p, n, geo, face, v, styled, ms, select(vec2f(-1), frag, on_screen), ao);
  }
  return color;
}
