import sys
R=sys.argv[1]
def sub(p,prs):
    p=R+'/'+p; s=open(p).read()
    for a,b,*n in prs:
        n=n[0] if n else 1
        assert s.count(a)==n,(p,a,s.count(a)); s=s.replace(a,b)
    open(p,'w').write(s)
sub('crates/og-render/src/systems/fluids/fluid3d.rs',[
 ('                label: Some("fluid 3d depth"),\n                color','                label: Some("fluid-3d: depth"),\n                color'),
 ('                label: Some("fluid 3d thickness"),\n                color','                label: Some("fluid-3d: thickness"),\n                color'),
 ('                label: Some("fluid 3d white"),\n                color','                label: Some("fluid-3d: white"),\n                color'),
 ('                label: Some("fluid 3d white front"),\n                color','                label: Some("fluid-3d: front"),\n                color'),
 ('        for (target, group) in [\n            (views.blur, x_depth),','        for (k, (target, group)) in [\n            (views.blur, x_depth),'),
 ('            (views.smooth, square_blur),\n        ] {','            (views.smooth, square_blur),\n        ].into_iter().enumerate() {'),
 ('                "fluid 3d smoothing",','                if k < 4 { "fluid-3d: smooth line" } else { "fluid-3d: smooth square" },'),
 ('        pass.set_pipeline(composite);','        let draws = std::env::var("FL_DRAWS").unwrap_or_default();\n        if draws == "none" { return 0; }\n        pass.set_pipeline(composite);'),
 ('        pass.set_pipeline(veil);\n','        if draws == "surface" { return 1; }\n        pass.set_pipeline(veil);\n'),
 ('    crate::assemble(\n        &[shared, wgsl!("fluid3d.wgsl")],\n        &[crate::Capability::ScreenAo],\n    )','''    let s = crate::assemble(
        &[shared, wgsl!("fluid3d.wgsl")],
        &[crate::Capability::ScreenAo],
    );
    let swap = |s: String, a: &str, b: &str| { assert!(s.contains(a), "{a}"); s.replace(a, b) };
    match std::env::var("FL_COMP").unwrap_or_default().as_str() {
        "sun1" => swap(swap(s, "j < 12; j++", "j < 1; j++"), "OFF_SURFACE) / 12.0", "OFF_SURFACE)"),
        "mid1" => swap(s, "const TAPS = 16;", "const TAPS = 1;"),
        "thick0" => swap(s, "k < 32; k++", "k < 0; k++"),
        "early" | "earlyhide" => {
            // What the pixel can hold decides before the packets are summed.
            let s = swap(s, "  var kernel = broad;\n", "  var kernel = broad;\n  let chord0 = select(reach, reach * sqrt(max(1.0 - q, 1e-6)), in.sheet.z >= 1.0 && in.sheet.z < 3.0);\n  if (in.white.x * in.white.y <= 0.0 || scene - center_depth + chord0 <= 0.0) { discard; }\n");
            if std::env::var("FL_COMP").unwrap() == "early" { s } else { swap(s, "if (surfaced) { color =", "if (surfaced && over.a < 0.998) { color =") }
        }
        "packets0" => swap(s, "f32(j) < many; j++", "f32(j) < min(many, 0.0); j++"),
        _ => s,
    }'''),
 ('crate::deferred::module(device, "fluid 3d blur", FLUID_BLUR_WGSL.into())','crate::deferred::module(device, "fluid 3d blur", blur_diag().into())'),
])
p=R+'/crates/og-render/src/systems/fluids/fluid3d.rs'; s=open(p).read()
s+='''
fn blur_diag() -> String {
    let s = FLUID_BLUR_WGSL.to_string();
    let swap = |s: String, a: &str, b: &str| { assert!(s.contains(a), "{a}"); s.replace(a, b) };
    let fs = "  let px = vec2<i32>(pos.xy);\\n";
    match std::env::var("FL_BLUR").unwrap_or_default().as_str() {
        "none" => swap(s, fs, "  let px = vec2<i32>(pos.xy);\\n  if (pos.x > -1.0) { return vec4<f32>(texel(px), 0.0, 0.0); }\\n"),
        "nofind" => swap(s, "let most = i32(blur.dir.w);", "let most = 0;"),
        "share" => swap(swap(s, "@fragment\\nfn fs(", &format!("{SHARED}\\n@fragment\\nfn fs(")), fs, "  let px = vec2<i32>(pos.xy);\\n  if (blur.params.w <= 0.5) { let at = texel(px); if (at.r > 0.0 && at.r < NONE && 1.4 * particle_px(at.r) <= blur.dir.w) { return shared_line(px, at); } }\\n"),
        _ => s,
    }
}

const SHARED: &str = r#"
// Both blurs of a pixel on the surface, over one reading of its line.
fn shared_line(px: vec2<i32>, here: vec2<f32>) -> vec4<f32> {
  let step = vec2<i32>(blur.dir.xy);
  let d = here.r;
  let wide = max(0.7 * particle_px(d), 1e-4);
  let taps = i32(ceil(clamp(2.0 * wide, 1.0, blur.dir.w)));
  let inv_wide = 1.0 / (2.0 * wide * wide);
  let r = max(blur.params.z, 1e-4);
  let threshold = 10.0 * r;
  let behind = d + 3.0 * r;
  var radius = blur.params.x * blur.params.y;
  if (blur.dir.z < 0.5) { radius /= max(d, 1e-3); }
  let size = i32(ceil(clamp(radius, 0.0, blur.dir.w)));
  let sigma = f32(max(size, 1)) * 0.5;
  let inv = 1.0 / (2.0 * sigma * sigma);
  var cover = here.g;
  var cover_w = 1.0;
  var sum = d;
  var wsum = 1.0;
  var lo = Range(d - threshold, d + threshold);
  var hi = Range(d - threshold, d + threshold);
  for (var i = 1; i <= max(taps, size); i++) {
    let ta = texel(px - step * i);
    let tb = texel(px + step * i);
    if (i <= taps) {
      let x = f32(i);
      let g = exp(-x * x * inv_wide);
      cover += (layer(ta, d, threshold) + layer(tb, d, threshold)) * g;
      cover_w += 2.0 * g;
    }
    if (i <= size) {
      let g = exp(-f32(i * i) * inv);
      let a = take(select(ta.r, NONE, ta.r < 0.0), &lo, threshold, behind);
      let b = take(select(tb.r, NONE, tb.r < 0.0), &hi, threshold, behind);
      let w = g * a.y * b.y;
      sum += (a.x + b.x) * w;
      wsum += 2.0 * w;
    }
  }
  return vec4<f32>(sum / wsum, cover / cover_w, 0.0, 0.0);
}
"#;
'''
open(p,'w').write(s)
sub('crates/og-render/src/renderer/render/pass_main.rs',[('"main (fluid)"','"main: fluid"')])
