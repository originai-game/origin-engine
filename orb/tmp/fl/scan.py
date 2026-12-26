import sys
R=sys.argv[1]
p=R+'/crates/og-render/src/systems/fluids/visual_fluid.rs'; s=open(p).read()
a='    format!("{COLLIDERS}\\n{WGSL}")'; assert s.count(a)==1
s=s.replace(a,'    let gate = std::env::var("GATE").unwrap_or("exposed".into());\n    let w = format!("{COLLIDERS}\\n{WGSL}"); assert!(w.contains("max(exposed * smoothstep")); w.replace("max(exposed * smoothstep", &format!("max(({gate}) * smoothstep"))')
a='crate::Renderer::new_blocking(&Default::default()).unwrap();\n    let (device'; assert s.count(a)==1
s=s.replace(a,'crate::Renderer::new_blocking(&crate::RenderDesc { allow_software: true, ..Default::default() }).unwrap();\n    let (device')
s+='''
#[cfg(test)]
#[test]
fn scan_gate() {
    let q = |v: &mut Vec<f32>| { v.sort_by(f32::total_cmp); format!("{:?}", [0.5, 0.9, 0.99].map(|k| v.get((k * v.len() as f32) as usize).copied().unwrap_or(-1.0))) };
    let still = VisualFluid { key: 1, count: 12_000, size: Vec3::new(6.0, 1.0, 0.5), bounds: Vec3::new(6.0, 4.0, 0.5), cell: 0.1, max_count: 12_000, ..Default::default() };
    let bed = SceneCollider::Plane { normal: Vec3::new(-0.1, 1.0, 0.0).normalize(), offset: -0.5 };
    for t in [60, 240] {
        let r = parcels_after(still.clone(), t, |_| Vec3::ZERO, |tick| {
            let ph = tick as f32 / 60.0 * std::f32::consts::PI;
            (vec![SceneCollider::Box { transform: glam::Mat4::from_translation(Vec3::X * (-3.3 - 0.2 * ph.cos())), half_extents: Vec3::new(0.5, 4.0, 1.0) }, bed.clone()],
             vec![crate::ColliderMotion { collider: 0, about: Vec3::ZERO, linear: Vec3::X * (0.2 * std::f32::consts::PI * ph.sin()), angular: Vec3::ZERO }])
        });
        let (white, under) = white_below(&r, 0.1);
        println!("rocked {t}: body {white}/{under}, all {}", r.iter().filter(|p| p[8] > 0.5).count());
    }
    for t in [42, 50, 65, 90] {
        let f = parcels_after(VisualFluid { count: 4_000, max_count: 4_000, centre: Vec3::new(0.0, 0.5, 0.0), size: Vec3::ONE, bounds: Vec3::new(6.0, 5.0, 1.0), ..still.clone() }, t, |_| Vec3::ZERO, |_| (Vec::new(), Vec::new()));
        let mut v: Vec<f32> = f.iter().map(|p| p[8]).collect();
        println!("fallen {t}: {}/{} white {}", v.iter().filter(|x| **x > 0.5).count(), f.len(), q(&mut v));
    }
}
'''
open(p,'w').write(s)
