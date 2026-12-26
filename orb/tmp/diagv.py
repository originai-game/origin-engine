exec(open('/tmp/diagk.py').read())
p='/home/user/workspace/repo/crates/og-render/src/systems/fluids/visual_fluid.rs'; s=open(p).read()
a='    format!("{COLLIDERS}\\n{WGSL}")'
assert a in s
s=s.replace(a,'''    let on = std::env::var("OG_DIAG_VF").unwrap_or_default();
    let mut w = WGSL.to_string();
    if on.contains("leaf") {
        let a = "    if own.d >= SOLID_BAND { return side; }";
        assert!(w.contains(a));
        w = w.replace(a, "    if own.d >= -100.0 { return side; }");
    }
    if on.contains("atom") {
        let a = "    if high != 0 { atomicAdd(&cells[at * 2u + 1u], high); }";
        assert!(w.contains(a));
        w = w.replace(a, "    atomicAdd(&cells[at * 2u + 1u], high);");
    }
    format!("{COLLIDERS}\\n{w}")''')
s=s.replace('eprintln!("FLUID tick {tick} key {:x} n {} dims','eprintln!("FLUID tick {tick} count {} key {:x} n {} dims').replace('", f.key, g.n','", f.count, f.key, g.n')
open(p,'w').write(s)
