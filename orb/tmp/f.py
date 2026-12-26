p='/tmp/wl/crates/og-render-data/shaders/water_light.wgsl'; s=open(p).read()
a='  let spread = (1.0 - g * g) / (4.0 * PI * pow(1.0 + g * g - 2.0 * g * cos_t, vec3<f32>(1.5)));\n'
assert a in s
s=s.replace(a,'  let spread = vec3<f32>(hg_phase(cos_t, g.r), hg_phase(cos_t, g.g), hg_phase(cos_t, g.b));\n'); open(p,'w').write(s)
t=open('/tmp/wl/crates/og-render/tests/water_light.rs').read()
t=t.replace('#[test]\n#[ignore = "requires GPU"]\nfn water_returns_the_light_a_path_trace_does()','fn main()').replace('        height: 16,\n','        height: 16,\n        allow_software: true,\n').replace('include_str!("../../og-render-data/','include_str!("/home/user/workspace/repo/crates/og-render-data/')
i=t.index('fn agree('); j=t.index('fn main()')
t=t[:i]+'''fn agree(case: &[f32; 8], sent: &[f32], traced: &[f32], within: f32) {
    let r: Vec<f32> = sent.iter().zip(traced).map(|(g, t)| g / t).collect();
    println!("{} {case:?} {r:.2?}", if r.iter().all(|r| r.ln().abs() < within.ln()) { "ok" } else { "FAIL" });
}
'''+t[j:]
open('/tmp/water-optics/lt.rs','w').write(t)
