import sys
p=sys.argv[1]+'/crates/og-render/src/systems/water/pipelines.rs'; s=open(p).read()
a="    .concat()\n}\n"; assert s.count(a)==1
s=s.replace(a,'''    .concat();
    let mut text = text;
    let mut swap = |a: &str, b: &str| {
        assert!(text.contains(a), "{a}");
        text = text.replace(a, b);
    };
    const JIT: &str = "path, lit, water_jitter(px))";
    const WIDE: &str = "light_visibility(SUN_LIGHT, q, vec3<f32>(0.0, 1.0, 0.0), OFF_SURFACE)";
    const TIGHT: &str = "light_visibility(SUN_LIGHT, q, vec3<f32>(0.0, 1.0, 0.0), INTEGRATED)";
    match std::env::var("WVAR").unwrap_or_default().as_str() {
        "surf" => swap("let reached = water_sunlit(p, down, sun, rate, path, lit, water_jitter(px));", "let reached = vec3<f32>(lit);"),
        "still" => swap(JIT, "path, lit, 0.5)"),
        "int2" => swap(WIDE, TIGHT),
        "int4" => { swap(WIDE, TIGHT); swap("const WATER_SHADES: u32 = 2u;", "const WATER_SHADES: u32 = 4u;"); }
        "norun" => swap("if (water_is(FORM_RIVER)) { path = river_run(path, dot(v, lie), in.uv); }", ""),
        "nocrest" => swap("if (crest.height > 0.02) {", "if (crest.height > 1e9) {"),
        "noblur" => swap("luma(o.blurred) > 0.002", "luma(o.blurred) > 1e9"),
        _ => {}
    }
    text
}
''').replace('''fn surface_parts() -> String {
    [''','''fn surface_parts() -> String {
    let text = [''')
open(p,'w').write(s)
