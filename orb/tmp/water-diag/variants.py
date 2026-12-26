p='crates/og-gpu/src/lib.rs'
s=open(p).read()
a=""") -> std::borrow::Cow<'a, str> {
    if cfg!(target_arch"""
assert s.count(a)==1
R=[
 (1,"let reach = select(0.0, select(thrown, cloud, fine), p.remaining > 0.0);","let reach = 0.0;"),
 (2,"let foam_c = foam_light(f, n, l, sun_e, sky_e);","let foam_c = foam_light(f, n, l, sun_e, sky_e); if (true) { let dg = textureLoad(ssr_tex, vec2<i32>(in.clip.xy)); return WaterShade(unexposed(vec3<f32>(f.opacity, fresnel, dg.a)), vec2<f32>(0.0)); }"),
 (3,"var color = mix(body, reflected, fresnel);","var color = mix(body, vec3<f32>(0.0), fresnel);"),
 (4,"const CROWDING: f32 = 96.0;","const CROWDING: f32 = 24.0;"),
]
code="".join('        ("%d", "%s", "%s"),\n'%x for x in R)
s=s.replace(a,""") -> std::borrow::Cow<'a, str> {
    let mut wgsl = wgsl;
    if let Ok(v) = std::env::var("OG_DIAG") { for (k, from, to) in [
%s    ] { if v == k && wgsl.contains(from) { eprintln!("DIAG {k} applied"); wgsl = wgsl.replace(from, to).into(); } } }
    if cfg!(target_arch"""%code)
open(p,'w').write(s)
