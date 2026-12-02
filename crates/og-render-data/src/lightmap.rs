/// The most light volumes a frame samples.
pub const PROBE_VOLUMES: usize = 8;

/// The WGSL of the ambient-light hook over the probe buffer (frame binding
/// 10, declared with the frame group: gi_probes.wgsl), placed after
/// lighting.wgsl in the lit shaders.
pub fn probe_wgsl() -> String {
    format!("const PROBE_VOLUMES: u32 = {PROBE_VOLUMES}u;\n{AMBIENT_WGSL}")
}

const AMBIENT_WGSL: &str = r#"
// The baked lightmap texel of this fragment (fs_lightmap sets it through
// lightmap_texel; a: 1), irradiance over π.
var<private> baked_lightmap: vec4<f32>;
// The direction its light arrives from (xyz: world space, length 0 to 1,
// og-bake's `lightmap`), and w what weighs it along the normal it was baked
// for ([`lightmap_lean`]).
var<private> baked_direction: vec4<f32>;

// How much of a lightmap texel's irradiance a surface turned to `n` takes,
// before the rebalance: a half-Lambert lobe about the light's mean
// direction `d` (Unity's and Enlighten's directional lightmaps), widened
// by how spread that light is (|d| < 1). A lightmap was baked along the
// surface's interpolated normal: the lobe there (`baked_direction.w`)
// divides it, so a flat surface takes the bake unchanged and only a
// normal map's bumps move it, lighter towards where the light comes from
// and darker away.
fn lightmap_lean(d: vec3<f32>, n: vec3<f32>) -> f32 {
  return max(0.5 + 0.5 * dot(d, n), 0.05);
}

// The baked irradiance over π along `n` (lightmap_lean).
fn lightmap_along(n: vec3<f32>) -> vec3<f32> {
  return baked_lightmap.rgb * (lightmap_lean(baked_direction.xyz, n) / baked_direction.w);
}

fn probe_irradiance(at: u32, n: vec3<f32>) -> vec3<f32> {
  let r = probe_data.v[at];
  let g = probe_data.v[at + 1u];
  let b = probe_data.v[at + 2u];
  return max(vec3<f32>(r.w + dot(r.xyz, n), g.w + dot(g.xyz, n), b.w + dot(b.xyz, n)), vec3<f32>(0.0));
}

// The baked light volumes' irradiance over π at p for normal n, and w how
// much of it to take (1 inside a volume, falling to 0 over the volume's
// fade past its faces). A volume's header is three rows: its min and first
// probe, its max and packed counts, its fade. A realtime light volume is
// the probe GI's region instead (gi_probes.rs), in `env`.
fn light_volumes(p: vec3<f32>, n: vec3<f32>) -> vec4<f32> {
  var sum = vec3<f32>(0.0);
  var weight = 0.0;
  for (var i = 0u; i < PROBE_VOLUMES; i++) {
    let h0 = probe_data.v[3u * i];
    let h1 = probe_data.v[3u * i + 1u];
    if (h0.w < 0.0) { break; }
    let packed = u32(h1.w);
    let c = vec3<u32>(packed & 127u, (packed >> 7u) & 127u, (packed >> 14u) & 127u);
    let cmax = vec3<f32>(c - vec3<u32>(1u));
    let size = max(h1.xyz - h0.xyz, vec3<f32>(1e-4));
    // Whole up to its faces, so the walls, floor and ceiling on them take
    // its probes, and fading out over its fade beyond (frame.wgsl).
    let w = region_weight(box_outside(p, h0.xyz, h1.xyz), probe_data.v[3u * i + 2u].x);
    if (w <= 0.0) { continue; }
    let g = clamp((p - h0.xyz) / size * cmax, vec3<f32>(0.0), cmax);
    let g0 = min(vec3<u32>(floor(g)), c - vec3<u32>(2u));
    let f = g - vec3<f32>(g0);
    var irr = vec3<f32>(0.0);
    for (var k = 0u; k < 8u; k++) {
      let o = vec3<u32>(k & 1u, (k >> 1u) & 1u, k >> 2u);
      let q = g0 + o;
      let wk = select(1.0 - f.x, f.x, o.x == 1u) * select(1.0 - f.y, f.y, o.y == 1u) * select(1.0 - f.z, f.z, o.z == 1u);
      let at = u32(h0.w) + ((q.z * c.y + q.y) * c.x + q.x) * 3u;
      irr += probe_irradiance(at, n) * wk;
    }
    sum += irr * w;
    weight += w;
  }
  return select(vec4<f32>(0.0), vec4<f32>(sum / weight, min(weight, 1.0)), weight > 0.0);
}

// The diffuse ambient light of a lit fragment, already in linear
// irradiance/π units (the caller scales sky env by frame.params.x before
// passing `env`, so baked lightmaps and captured probe volumes remain
// intact even when env.intensity == 0).
fn ambient_irradiance(env: vec3<f32>, p: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
  if (baked_lightmap.a > 0.5) { return lightmap_along(n); }
  let v = light_volumes(p, n);
  return mix(env, v.rgb, v.w);
}
"#;
