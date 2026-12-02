// IBL generation by render passes: a procedural sky into a cubemap, its
// light's harmonics (fs_sky_sh), its GGX-prefiltered levels into a layer of
// the reflection atlas (fs_oct_prefilter, reflect.wgsl's octahedral map),
// and the split-sum BRDF LUT. Each cube face is a fullscreen triangle whose
// fragment direction is derived from the face index; each atlas texel's
// direction is its place on the layer's map.

struct Params {
  face: u32,
  roughness: f32,
  sample_count: u32,
  source_size: f32,
  // An atlas layer's level drawn (fs_oct_*): x its side in texels, y the
  // octahedral map's share of it (reflection_atlas.rs CONTENT).
  oct: vec4<f32>,
  sun_dir: vec4<f32>,
  sun_color: vec4<f32>,
  // A chosen look (`SkyLook::gpu`): zenith (w: 1 when set), horizon (w:
  // brightness), ground (w: stars), disc (outer, inner, intensity, glow),
  // glow power and sun colour. Unset: the built-in sky below.
  look: array<vec4<f32>, 5>,
  // A cooked environment map (fs_env_copy, fs_oct_env_copy): (cos, sin) of
  // its turn about +y, the scale of what is copied and the blended map's
  // weight.
  env: vec4<f32>,
  // The physical sky (sky_scatter.wgsl, appended to this module; [0].w 0: off).
  scatter: array<vec4<f32>, 38>,
  // The moon the physical sky scatters: [0] xyz towards it, [1] rgb its
  // light above the air (SkyLook::moon_light; zero: none).
  moon: array<vec4<f32>, 2>,
};
@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var source_cube: texture_cube<f32>;
@group(0) @binding(2) var cube_sampler: sampler;
// The map a cooked environment blends towards (env[0].w its weight); the
// source again for every other pass.
@group(0) @binding(3) var blend_cube: texture_cube<f32>;
// An uncooked environment's equirectangular image (fs_equirect); a
// placeholder for every other pass.
@group(0) @binding(4) var equirect_map: texture_2d<f32>;

struct VsOut { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };

@vertex
fn vs(@builtin(vertex_index) i: u32) -> VsOut {
  var o: VsOut;
  o.pos = fullscreen_clip(i);
  o.uv = o.pos.xy;
  return o;
}

// The sky of a chosen look (sky_look.wgsl's sky_look without the stars, which
// would only add noise to the lighting).
fn looked_sky(d: vec3<f32>) -> vec3<f32> {
  let sun = normalize(params.sun_dir.xyz);
  if (scatter_on()) {
    // The physical sky from the look's altitude (sky.wgsl's sky_physical_look
    // without the stars and the moon's disc).
    let h0 = params.scatter[3].z;
    let sky = physical_sky_lit(d, sun, params.look[4].yzw, params.moon[0].xyz, params.moon[1].rgb, vec4<f32>(0.0, 0.0, 0.0, 1.0), h0, 16u) + params.scatter[5].rgb;
    let disc = smoothstep(params.look[3].x, params.look[3].y, dot(d, sun)) * params.look[3].z;
    return sky * params.look[1].w + params.look[4].yzw * physical_sun(d, h0) * disc;
  }
  let up = clamp(d.y, -1.0, 1.0);
  var sky = mix(params.look[1].rgb, params.look[0].rgb, pow(max(up, 0.0), 0.55));
  sky = mix(params.look[2].rgb, sky, smoothstep(-0.08, 0.02, up));
  let cos_sun = dot(d, sun);
  let glow = pow(max(cos_sun, 0.0), max(params.look[4].x, 1.0)) * params.look[3].w;
  let disc = smoothstep(params.look[3].x, params.look[3].y, cos_sun) * params.look[3].z;
  return sky * params.look[1].w + params.look[4].yzw * (glow + disc);
}

// A simple analytic sky: horizon haze, zenith blue, a sun disc with a glow, dark ground.
@fragment
fn fs_sky(in: VsOut) -> @location(0) vec4<f32> {
  let d = face_dir(params.face, in.uv);
  if (params.look[0].w > 0.5) { return vec4<f32>(looked_sky(d), 1.0); }
  let sun = normalize(params.sun_dir.xyz);
  let up = clamp(d.y, -1.0, 1.0);
  let zenith = vec3<f32>(0.18, 0.36, 0.78);
  let horizon = vec3<f32>(0.78, 0.84, 0.92);
  let ground = vec3<f32>(0.16, 0.14, 0.12);
  var sky = mix(horizon, zenith, pow(max(up, 0.0), 0.55));
  sky = mix(ground, sky, smoothstep(-0.08, 0.02, up));
  let cos_sun = dot(d, sun);
  let glow = pow(max(cos_sun, 0.0), 24.0) * 0.6;
  let disc = smoothstep(0.9993, 0.9997, cos_sun) * 40.0;
  let color = sky * 1.1 + params.sun_color.rgb * (glow + disc);
  return vec4<f32>(color, 1.0);
}

// The standard real spherical harmonic `k` (0 to 8; z up, the cook's
// order: sky_sh.wgsl `sky_irradiance`) at unit `d`.
fn sh_basis(k: u32, d: vec3<f32>) -> f32 {
  switch k {
    case 0u: { return 0.282095; }
    case 1u: { return 0.488603 * d.y; }
    case 2u: { return 0.488603 * d.z; }
    case 3u: { return 0.488603 * d.x; }
    case 4u: { return 1.092548 * d.x * d.y; }
    case 5u: { return 1.092548 * d.y * d.z; }
    case 6u: { return 0.315392 * (3.0 * d.z * d.z - 1.0); }
    case 7u: { return 1.092548 * d.x * d.z; }
    default: { return 0.546274 * (d.x * d.x - d.y * d.y); }
  }
}

// Coefficient `pixel x` (a 9 × 1 target) of the irradiance over π of the
// radiance in `source_cube`: the radiance projected onto harmonic k over
// SH_TEXELS² texels a face, each weighed by its solid angle, read at the
// level as fine as them (the sun's disc kept whole, not aliased), then
// convolved with the cosine lobe over π (1, 2/3 and 1/4 per band:
// Ramamoorthi and Hanrahan 2001).
const SH_TEXELS: u32 = 16u;

@fragment
fn fs_sky_sh(in: VsOut) -> @location(0) vec4<f32> {
  let k = u32(in.pos.x);
  let lod = max(log2(params.source_size / f32(SH_TEXELS)), 0.0);
  var sum = vec3<f32>(0.0);
  for (var face = 0u; face < 6u; face++) {
    for (var j = 0u; j < SH_TEXELS; j++) {
      for (var i = 0u; i < SH_TEXELS; i++) {
        let uv = (vec2<f32>(f32(i), f32(j)) + 0.5) * (2.0 / f32(SH_TEXELS)) - 1.0;
        let w = 1.0 / pow(1.0 + dot(uv, uv), 1.5);
        let d = face_dir(face, uv);
        sum += textureSampleLevel(source_cube, cube_sampler, d, lod).rgb * (sh_basis(k, d) * w);
      }
    }
  }
  let texel = 4.0 / f32(SH_TEXELS * SH_TEXELS);
  let band = select(select(0.25, 2.0 / 3.0, k <= 3u), 1.0, k == 0u);
  return vec4<f32>(sum * (texel * band), 0.0);
}

// The direction of the texel at `pos` (pixels) of an atlas layer's level
// `side` texels wide whose octahedral map takes `content` of it
// (reflect.wgsl `reflect_uv`'s inverse): in the border, the map folded
// over its edge (an edge's point and its mirror across the edge's middle
// are one direction; a corner's four are one).
fn oct_texel_dir(pos: vec2<f32>, side: f32, content: f32) -> vec3<f32> {
  var e = (pos / side * 2.0 - 1.0) / content;
  let s = select(vec2<f32>(-1.0), vec2<f32>(1.0), e >= vec2<f32>(0.0));
  let out = abs(e) > vec2<f32>(1.0);
  if (out.x && out.y) {
    e = 2.0 * s - e;
  } else if (out.x) {
    e = vec2<f32>(2.0 * s.x - e.x, -e.y);
  } else if (out.y) {
    e = vec2<f32>(-e.x, 2.0 * s.y - e.y);
  }
  return oct_decode(e).xzy;
}

fn radical_inverse(bits_in: u32) -> f32 {
  var bits = bits_in;
  bits = (bits << 16u) | (bits >> 16u);
  bits = ((bits & 0x55555555u) << 1u) | ((bits & 0xAAAAAAAAu) >> 1u);
  bits = ((bits & 0x33333333u) << 2u) | ((bits & 0xCCCCCCCCu) >> 2u);
  bits = ((bits & 0x0F0F0F0Fu) << 4u) | ((bits & 0xF0F0F0F0u) >> 4u);
  bits = ((bits & 0x00FF00FFu) << 8u) | ((bits & 0xFF00FF00u) >> 8u);
  return f32(bits) * 2.3283064365386963e-10;
}

fn hammersley(i: u32, n: u32) -> vec2<f32> {
  return vec2<f32>(f32(i) / f32(n), radical_inverse(i));
}

fn importance_sample_ggx(xi: vec2<f32>, n: vec3<f32>, roughness: f32) -> vec3<f32> {
  let a = roughness * roughness;
  let phi = 2.0 * PI * xi.x;
  let cos_theta = sqrt((1.0 - xi.y) / (1.0 + (a * a - 1.0) * xi.y));
  let sin_theta = sqrt(1.0 - cos_theta * cos_theta);
  let h = vec3<f32>(cos(phi) * sin_theta, sin(phi) * sin_theta, cos_theta);
  return normalize(orthonormal_basis(n) * h);
}

// The radiance in `source_cube` (`params.source_size` a face) about `n`
// GGX-filtered at `params.roughness` with `params.sample_count` samples,
// each read at the level of its own solid angle and none finer than
// `floor_mip`.
fn ggx_prefilter(n: vec3<f32>, floor_mip: f32) -> vec3<f32> {
  let v = n;
  var sum = vec3<f32>(0.0);
  var weight = 0.0;
  let count = params.sample_count;
  for (var i = 0u; i < count; i++) {
    let xi = hammersley(i, count);
    let h = importance_sample_ggx(xi, n, params.roughness);
    let l = normalize(2.0 * dot(v, h) * h - v);
    let n_dot_l = max(dot(n, l), 0.0);
    if (n_dot_l > 0.0) {
      // Filtered importance sampling: pick the source mip from the sample's solid angle.
      let n_dot_h = max(dot(n, h), 0.0);
      let d = d_ggx(n_dot_h, params.roughness * params.roughness);
      let pdf = d * n_dot_h / (4.0 * max(dot(h, v), 1e-4)) + 1e-4;
      let sa_texel = 4.0 * PI / (6.0 * params.source_size * params.source_size);
      let sa_sample = 1.0 / (f32(count) * pdf + 1e-4);
      var mip = 0.0;
      if (params.roughness > 0.0) { mip = 0.5 * log2(sa_sample / sa_texel) + 1.0; }
      sum += textureSampleLevel(source_cube, cube_sampler, l, max(mip, floor_mip)).rgb * n_dot_l;
      weight += n_dot_l;
    }
  }
  return sum / max(weight, 1e-4);
}

// A GGX-prefiltered level of a cube (an uncooked environment's bake).
@fragment
fn fs_prefilter(in: VsOut) -> @location(0) vec4<f32> {
  return vec4<f32>(ggx_prefilter(face_dir(params.face, in.uv), 0.0), 1.0);
}

// A GGX-prefiltered level of a radiance cube into a level of an atlas
// layer: the environment's (the sky's cube) or a probe's (its capture's).
// None of its samples reads the source finer than the level's own texels.
@fragment
fn fs_oct_prefilter(in: VsOut) -> @location(0) vec4<f32> {
  let n = oct_texel_dir(in.pos.xy, params.oct.x, params.oct.y);
  let content = params.oct.x * params.oct.y;
  let floor_mip = max(0.5 * log2(6.0 * params.source_size * params.source_size / (content * content)), 0.0);
  return vec4<f32>(ggx_prefilter(n, floor_mip), 1.0);
}

@fragment
fn fs_brdf_lut(in: VsOut) -> @location(0) vec4<f32> {
  let n_dot_v = max(in.uv.x * 0.5 + 0.5, 1e-3);
  let roughness = clamp(0.5 - in.uv.y * 0.5, 0.02, 1.0);
  let v = vec3<f32>(sqrt(1.0 - n_dot_v * n_dot_v), 0.0, n_dot_v);
  let n = vec3<f32>(0.0, 0.0, 1.0);
  var a = 0.0;
  var b = 0.0;
  let count = 256u;
  for (var i = 0u; i < count; i++) {
    let xi = hammersley(i, count);
    let h = importance_sample_ggx(xi, n, roughness);
    let l = normalize(2.0 * dot(v, h) * h - v);
    let n_dot_l = max(l.z, 0.0);
    let n_dot_h = max(h.z, 0.0);
    let v_dot_h = saturate(dot(v, h));
    if (n_dot_l > 0.0) {
      // The lobe's D V over the samples' pdf, D n.h / (4 v.h), times n.l,
      // with direct light's visibility (ggx.wgsl).
      let g_vis = 4.0 * v_ggx(n_dot_v, n_dot_l, roughness * roughness) * n_dot_l * v_dot_h / (n_dot_h + 1e-5);
      let fc = pow(1.0 - v_dot_h, 5.0);
      a += (1.0 - fc) * g_vis;
      b += fc * g_vis;
    }
  }
  // b: the sheen's directional albedo E(n.v, alpha) (sheen.wgsl), over
  // the hemisphere sampled evenly in cos(theta) (pdf 1 / 2 pi): what the
  // fibres reflect of light from everywhere, which the layers under the
  // sheen give up and which lights it under the image-based light.
  var e = 0.0;
  let alpha = roughness * roughness;
  let sheen_count = 1024u;
  for (var i = 0u; i < sheen_count; i++) {
    let xi = hammersley(i, sheen_count);
    let cos_l = 1.0 - xi.y;
    let sin_l = sqrt(max(1.0 - cos_l * cos_l, 0.0));
    let phi = 2.0 * PI * xi.x;
    let l = vec3<f32>(cos(phi) * sin_l, sin(phi) * sin_l, cos_l);
    let h = normalize(v + l);
    e += d_charlie(alpha, h.z) * v_charlie(alpha, n_dot_v, cos_l) * cos_l;
  }
  return vec4<f32>(a / f32(count), b / f32(count), e * 2.0 * PI / f32(sheen_count), 1.0);
}

// A reflection probe's radiance (probes.rs) from its capture, whose faces
// were drawn by right-handed cameras and so hold each face mirrored across
// its horizontal axis: the texel of `d` is read where the capture put it.
@fragment
fn fs_probe_copy(in: VsOut) -> @location(0) vec4<f32> {
  let d = face_dir(params.face, in.uv);
  let x_major = abs(d.x) >= max(abs(d.y), abs(d.z));
  let m = select(vec3<f32>(-d.x, d.y, d.z), vec3<f32>(d.x, d.y, -d.z), x_major);
  return vec4<f32>(textureSampleLevel(source_cube, cube_sampler, m, 0.0).rgb, 1.0);
}

// An equirectangular image into a cube face (an uncooked environment,
// IblGenerator::bake_equirect): 2x2 samples per texel, as the cook's bake
// resamples its image. Column u looks towards longitude (u - 0.5) 2 pi from
// +x towards +z, rows from +y down (three.js's mapping).
@fragment
fn fs_equirect(in: VsOut) -> @location(0) vec4<f32> {
  // A texel is 2 / size wide in uv: the samples sit a quarter texel off its centre.
  let q = 0.5 / params.source_size;
  var sum = vec3<f32>(0.0);
  for (var i = 0u; i < 4u; i++) {
    let o = vec2<f32>(select(-q, q, (i & 1u) == 1u), select(-q, q, (i & 2u) == 2u));
    let d = face_dir(params.face, in.uv + o);
    let uv = vec2<f32>(atan2(d.z, d.x) / (2.0 * PI) + 0.5, 0.5 - asin(clamp(d.y, -1.0, 1.0)) / PI);
    sum += textureSampleLevel(equirect_map, cube_sampler, uv, 0.0).rgb;
  }
  return vec4<f32>(sum * 0.25, 1.0);
}

// Downsample one cube face mip from the mip above (box filter via linear sampling).
@fragment
fn fs_downsample(in: VsOut) -> @location(0) vec4<f32> {
  let d = face_dir(params.face, in.uv);
  return textureSampleLevel(source_cube, cube_sampler, d, params.roughness);
}

// A cooked environment map turned about +y: the map's direction for world
// direction `d` (what was at +x is seen at -z after a quarter turn).
fn env_turned(d: vec3<f32>) -> vec3<f32> {
  let c = params.env.x;
  let s = params.env.y;
  return vec3<f32>(c * d.x - s * d.z, d.y, s * d.x + c * d.z);
}

// A cooked environment map turned about +y at level `roughness` along world
// direction `d`, scaled: with a second map, the mix of the two (the GGX
// filter is linear, so the blend of two prefiltered levels is the
// prefiltered blend).
fn env_level(d: vec3<f32>) -> vec3<f32> {
  let m = env_turned(d);
  var c = textureSampleLevel(source_cube, cube_sampler, m, params.roughness).rgb;
  if (params.env.w > 0.0) {
    let b = textureSampleLevel(blend_cube, cube_sampler, m, params.roughness).rgb;
    c = mix(c, b, params.env.w);
  }
  return c * params.env.z;
}

// A cooked environment map's level 0 into the sky cube.
@fragment
fn fs_env_copy(in: VsOut) -> @location(0) vec4<f32> {
  return vec4<f32>(env_level(face_dir(params.face, in.uv)), 1.0);
}

// A cooked environment map's prefiltered level `roughness` into a level of
// the atlas's environment layer: 2 × 2 reads a texel, as the map's levels
// are finer than the layer's.
@fragment
fn fs_oct_env_copy(in: VsOut) -> @location(0) vec4<f32> {
  var sum = vec3<f32>(0.0);
  for (var i = 0u; i < 4u; i++) {
    let o = vec2<f32>(f32(i & 1u), f32(i >> 1u)) * 0.5 - 0.25;
    sum += env_level(oct_texel_dir(in.pos.xy + o, params.oct.x, params.oct.y));
  }
  return vec4<f32>(sum * 0.25, 1.0);
}
