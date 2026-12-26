import sys
p=sys.argv[1]+'/crates/og-render/src/systems/water/pipelines.rs'; s=open(p).read()
a="    .concat()\n}\n"; assert s.count(a)==1
s=s.replace(a,'''    .concat();
    let mut text = text;
    let mut swap = |a: &str, b: &str| {
        assert!(text.contains(a), "{a}");
        text = text.replace(a, b);
    };

    const N: &str = "vec2<u32>(2u, 8u)";
    match std::env::var("WVAR").unwrap_or_default().as_str() {
        "n4" => swap(N, "vec2<u32>(2u, 4u)"),
        "n6" => swap(N, "vec2<u32>(2u, 6u)"),
        "n2" => swap(N, "vec2<u32>(2u, 2u)"),
        _ => {}
    }
    text
}
''').replace('''fn surface_parts() -> String {
    [''','''fn surface_parts() -> String {
    let text = [''')
open(p,'w').write(s)
