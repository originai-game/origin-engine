// Full-screen video / camera plate (under-scene far plane or over-scene pre-tonemap):
// dual-slot dissolve (`plate_cur` over `plate_prev` at `mix`), CSS `cover` or
// `contain` aspect fitting matching `computeVideoBox`, and display-referred
// output (`HDR.a = 0` so post.wgsl `tonemapped` skips HDR exposure/curve while
// still applying grading, vignette, grain, bloom and Stylise).
// Prepended by fullscreen.wgsl (which defines `VsOut` and `vs` at far-plane z = 0).
struct PlateUniform {
  // x: dissolve mix (0..1), y: fit (0 cover, 1 contain), z: has_cur (0/1), w: has_prev (0/1)
  params: vec4<f32>,
  // x: alpha composite (0 opaque, 1 use texture alpha), y: viewport aspect (w/h), zw: unused
  flags: vec4<f32>,
  // Letterbox/background linear colour (Camera.background)
  bg: vec4<f32>,
};

@group(1) @binding(0) var plate_cur: texture_2d<f32>;
@group(1) @binding(1) var plate_prev: texture_2d<f32>;
@group(1) @binding(2) var plate_sampler: sampler;
@group(1) @binding(3) var<uniform> plate_u: PlateUniform;

fn sample_plate(tex: texture_2d<f32>, uv_in: vec2<f32>, fit_contain: f32, view: f32, alpha_mode: f32) -> vec4<f32> {
  let size = vec2<f32>(textureDimensions(tex));
  let image = size.x / max(size.y, 1.0);
  var p = uv_in - vec2<f32>(0.5);
  if (fit_contain >= 0.5) {
    if (image > view) { p.y *= image / view; } else { p.x *= view / image; }
  } else {
    if (image > view) { p.x *= view / image; } else { p.y *= image / view; }
  }
  let uv = p + vec2<f32>(0.5);
  let inside = all(uv >= vec2<f32>(0.0)) && all(uv <= vec2<f32>(1.0));
  let sampled = textureSampleLevel(tex, plate_sampler, clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0)), 0.0);
  let bar_alpha = select(1.0, 0.0, alpha_mode >= 0.5);
  return select(vec4<f32>(plate_u.bg.rgb, bar_alpha), sampled, inside);
}

fn eval_plate(uv: vec2<f32>) -> vec4<f32> {
  let mix_t = clamp(plate_u.params.x, 0.0, 1.0);
  let fit_contain = plate_u.params.y;
  let has_cur = plate_u.params.z > 0.5;
  let has_prev = plate_u.params.w > 0.5;
  let alpha_mode = plate_u.flags.x;
  let view = max(plate_u.flags.y, 1e-4);

  let cur = sample_plate(plate_cur, uv, fit_contain, view, alpha_mode);
  let prev = sample_plate(plate_prev, uv, fit_contain, view, alpha_mode);

  var rgb = plate_u.bg.rgb;
  var cov = 0.0;
  if (has_cur && has_prev) {
    if (alpha_mode >= 0.5) {
      let a = mix(prev.a, cur.a, mix_t);
      let premul = mix(prev.rgb * prev.a, cur.rgb * cur.a, mix_t);
      rgb = select(vec3<f32>(0.0), premul / max(a, 1e-5), a > 1e-5);
      cov = a;
    } else {
      rgb = mix(prev.rgb, cur.rgb, mix_t);
      cov = 1.0;
    }
  } else if (has_cur) {
    rgb = cur.rgb;
    cov = select(1.0, cur.a, alpha_mode >= 0.5) * mix_t;
  } else if (has_prev) {
    rgb = prev.rgb;
    cov = select(1.0, prev.a, alpha_mode >= 0.5) * (1.0 - mix_t);
  }
  return vec4<f32>(rgb, clamp(cov, 0.0, 1.0));
}

// Under-scene background plate at the far plane: writes HDR alpha 0 so the
// tonemap leaves the plate's display-referred colour unexposed and uncurved.
@fragment
fn fs_plate(in: VsOut) -> @location(0) vec4<f32> {
  let c = eval_plate(in.uv);
  return vec4<f32>(mix(plate_u.bg.rgb, c.rgb, c.a), 0.0);
}

// Over-scene video plate drawn after sprites and before Tonemap/Stylise:
// colour blends by SrcAlpha/OneMinusSrcAlpha and HDR alpha scales by
// (1 - cov), keeping covered video pixels at HDR.a = 0 (untonemapped) and
// uncovered 3D pixels at HDR.a = 1 (tone-mapped).
@fragment
fn fs_plate_over(in: VsOut) -> @location(0) vec4<f32> {
  return eval_plate(in.uv);
}
