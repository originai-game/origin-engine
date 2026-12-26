# still pool: every tick, the kinetic energy and the fastest parcel; OG_WG picks shader variants
p='crates/og-render/src/renderer/render/water_fluids.rs'; s=open(p).read()
i=s.index("    fn diag_restart()"); i=s.rindex("    #[test]",0,i); e=s.index("    #[test]",i+10)
t=s[i:e].replace("fn diag_restart","fn diag_still")
t=t.replace("tick == 2 || (tick >= 60 && tick % 10 == 0)","tick >= 2")
a=t.index("                let mut line ="); b=t.index('                eprintln!("{line}");')
t=t[:a]+'''                let pool: Vec<_> = parcels.iter().filter(|p| p[3] > 0.0 && p[15] >= 3.0).collect();
                let v2 = |p: &[f32; 16]| p[12] * p[12] + p[13] * p[13] + p[14] * p[14];
                let e = pool.iter().map(|p| v2(p)).sum::<f32>() / pool.len() as f32;
                let mut fast = pool.clone();
                fast.sort_by(|a, b| v2(b).total_cmp(&v2(a)));
                let mut line = format!("S {tick} live {live} e {e:.5} top {:.2} hi {:.3}", v2(fast[0]).sqrt(), pool.iter().map(|p| p[1]).fold(f32::MIN, f32::max));
                for p in fast.iter().take(3) { line += &format!(" ({:.2} {:.2} {:.2} v {:.2} {:.2} {:.2})", p[0], p[1], p[2], p[12], p[13], p[14]); }
'''+t[b:]
s=s[:e]+t+"\n"+s[e:]
open(p,'w').write(s)
p='crates/og-render/src/systems/fluids/visual_fluid.rs'; s=open(p).read()
a='    format!("{COLLIDERS}\\n{WGSL}")'
assert s.count(a)==1
s=s.replace(a,'''    let mut w = WGSL.to_string();
    let k = std::env::var("OG_WG").unwrap_or_default();
    for (on, from, to) in [
        ("leaf", "if a.d >= SOLID_BAND || b.d >= SOLID_BAND || dot(a.n, b.n) > -0.3 { return false; }", "if true { return false; }"),
        ("dens", "density /= max(1.0 - beyond_leaf.w, 0.1);", ""),
        ("tens", "stress += tangent * (area * tension * density);", ""),
        ("join", "    if best.w > 1e8 { return; }", "    if true { return; }"),
        ("bulk", "pressure += density * compression * compression;", ""),
        ("out", "v = mix(run * speed_out, v, damping);", ""),
    ] {
        if k == on { assert!(w.contains(from), "{on}"); w = w.replace(from, to); }
    }
    format!("{COLLIDERS}\\n{w}")''')
open(p,'w').write(s)
