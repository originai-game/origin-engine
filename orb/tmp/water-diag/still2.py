p='crates/og-render/src/renderer/render/water_fluids.rs'; s=open(p).read()
i=s.index("    fn diag_still()"); h=s[:i]; t=s[i:]
a='                let mut line = format!("S {tick}'
assert t.count(a)==1
t=t.replace(a,'''                let mut packed = pool.clone();
                packed.sort_by(|a, b| b[7].total_cmp(&a[7]));
                let m = packed[0];
                let dens = pool.iter().map(|p| p[7]).sum::<f32>() / pool.len() as f32;
                eprintln!("D {tick} mean {dens:.3} max {:.2} p99 {:.2} at ({:.2} {:.2} {:.2}) wall {} over {}", m[7], packed[packed.len() / 100][7], m[0], m[1], m[2], pool.iter().filter(|p| p[2] < 0.0).count(), pool.iter().filter(|p| p[7] > 1.3).count());
'''+a,1)
b="        let rate = slot.fluid.emit_rate;"
t=t.replace(b,'''        if std::env::var_os("OG_BOX").is_some() {
            let cell = slot.fluid.cell;
            let half = 0.5 * env("OG_WIDTH", 5.0);
            let block = |lo: Vec3, hi: Vec3| crate::SceneCollider::Box { transform: glam::Mat4::from_translation(0.5 * (lo + hi)), half_extents: 0.5 * (hi - lo) };
            Arc::make_mut(&mut slot.fluid).solids = vec![
                block(Vec3::new(-20.0, -5.0, -9.0), Vec3::new(20.0, 11.0, -cell)),
                block(Vec3::new(-20.0, -5.0, -9.0), Vec3::new(20.0, -0.5, 30.0)),
                block(Vec3::new(-20.0, -5.0, -9.0), Vec3::new(-half, 5.0, 30.0)),
                block(Vec3::new(half, -5.0, -9.0), Vec3::new(20.0, 5.0, 30.0)),
            ];
        }
'''+b,1)
open(p,'w').write(h+t)
p='crates/og-render/src/systems/fluids/visual_fluid.rs'; s=open(p).read()
def r(a,b):
    global s
    assert s.count(a)==1,(s.count(a),a); s=s.replace(a,b)
r('    let mut w = WGSL.to_string();\n','    let mut w = WGSL.replace("vec4<f32>(vec(COLOR), word(DENSITY_K))", "vec4<f32>(vec(COLOR), p.v.w)");\n')
r('        ("out", "v = mix','''        ("push", "x = in_grid(x + wall.n * min(reach - wall.d, 1.0));", "x = in_grid(x + wall.n * min(max(-wall.d, 0.0), 1.0));"),
        ("ends", "        if along > end {\\n", "        if false {\\n"),
        ("out", "v = mix''')
r("3.0 * f.stiffness.max(0.0)","3.0 * f.stiffness.max(0.0) * dg(\"OG_STIFF\")")
r("0.1 * f.viscosity.max(0.0)","0.1 * f.viscosity.max(0.0) * dg(\"OG_VISC\")")
r("/// The header for this frame.\n","fn dg(k: &str) -> f32 { std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(1.0) }\n\n/// The header for this frame.\n")
open(p,'w').write(s)
p='crates/og-render/src/fields/fluid.rs'; s=open(p).read()
a="        let (lattice, spawn_step, rest_density) ="
assert s.count(a)==1
s=s.replace(a,'        substeps *= std::env::var("OG_SUB").ok().and_then(|v| v.parse::<u32>().ok()).unwrap_or(1);\n        if f.lip.is_some() { eprintln!("SUB {substeps} unit {}", unit(substeps)); }\n'+a)
open(p,'w').write(s)
