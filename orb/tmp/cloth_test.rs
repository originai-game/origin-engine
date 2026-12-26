
// SCRATCH: a sheet dropped on a boulder of triangles
#[cfg(test)]
#[test]
fn scratch_cloth_on_a_boulder() {
    use crate::*;
    let mut scene = RenderScene::new();
    let n = 33u32;
    let mut v = Vec::new();
    for y in 0..n { for x in 0..n {
        v.push(Vertex { position: [(x as f32 / 32.0 - 0.5) * 2.0, 1.5, (y as f32 / 32.0 - 0.5) * 2.0], uv: [x as f32 / 32.0, y as f32 / 32.0], ..Default::default() });
    } }
    let mut idx = Vec::new();
    for y in 0..n - 1 { for x in 0..n - 1 { let i = y * n + x; idx.extend([i, i + n, i + 1, i + 1, i + n, i + n + 1]); } }
    let sheet = MeshData { vertices: v, indices: idx };
    let h = scene.add_mesh(MeshData::default());
    assert!(scene.set_simulation_surface(h, sheet, SimulationSurface::Cloth { columns: n, rows: n }));
    assert!(scene.set_visual_body(h, Some(std::sync::Arc::new(VisualBody { radius: 0.015, friction: 0.4, ..Default::default() }))));
    let m = scene.add_material(Material::default());
    scene.add_instance(h, m, glam::Mat4::IDENTITY);
    // Boulder: a lumpy sphere of 0.6 m, 5120+ faces, and a floor.
    let (a, b) = (96u32, 64u32);
    let at = |i: u32, j: u32| { let (t, p) = (i as f32 / a as f32 * std::f32::consts::TAU, j as f32 / b as f32 * std::f32::consts::PI);
        let d = Vec3::new(p.sin() * t.cos(), p.cos(), p.sin() * t.sin()); d * (0.6 + 0.05 * (5.0 * d.x).sin() * (4.0 * d.z).cos()) + Vec3::Y * 0.5 };
    let mut faces = Vec::new();
    for j in 0..b { for i in 0..a { let q = [at(i, j), at((i + 1) % a, j), at((i + 1) % a, j + 1), at(i, j + 1)];
        for f in [[q[0], q[1], q[2]], [q[0], q[2], q[3]]] { if (f[1] - f[0]).cross(f[2] - f[0]).length() > 1e-9 { faces.push(f); } } } }
    let c0 = Vec3::Y * 0.5;
    let f0 = faces[1000]; assert!((f0[1]-f0[0]).cross(f0[2]-f0[0]).dot(f0[0]-c0) > 0.0, "wound outwards");
    let (nodes, order) = og_core::bvh::build(&faces);
    let boulder = SceneCollider::TriMesh { transform: glam::Mat4::IDENTITY, positions: faces.iter().flatten().copied().collect(),
        indices: (0..faces.len() as u32).map(|f| [f * 3, f * 3 + 1, f * 3 + 2]).collect(), nodes: nodes.into(), order: order.into() };
    scene.world.colliders.push(SceneCollider::Plane { normal: Vec3::Y, offset: 0.0 });
    scene.world.colliders.push(boulder);
    scene.frame.camera = Camera { position: Vec3::new(0.0, 1.5, 4.0), target: Vec3::new(0.0, 0.5, 0.0), ..Default::default() };
    let mut r = Renderer::new_blocking(&RenderDesc { width: 64, height: 64, allow_software: true, ..Default::default() }).unwrap();
    for t in 0..=150u64 {
        scene.frame.tick = t; scene.frame.tick_rate = 60.0;
        r.render(&scene, &RenderTarget::Offscreen).unwrap();
        if t % 15 != 0 { continue; }
        let mesh = r.rw.cache.surfaces.iter().flatten().find_map(|s| s.visual.as_ref()).unwrap();
        let size = mesh.state.size();
        let read = r.device().create_buffer(&wgpu::BufferDescriptor { label: None, size, usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let mut e = r.device().create_command_encoder(&Default::default());
        e.copy_buffer_to_buffer(&mesh.state, 0, &read, 0, size); r.queue().submit([e.finish()]);
        read.slice(..).map_async(wgpu::MapMode::Read, |x| x.unwrap()); r.wait_idle().unwrap();
        let d = read.slice(..).get_mapped_range().unwrap(); let s: &[[f32; 4]] = bytemuck::cast_slice(&d);
        let p: Vec<Vec3> = s[..(n * n) as usize].iter().map(|v| Vec3::new(v[0], v[1], v[2])).collect();
        let inside = p.iter().filter(|p| { let d = **p - c0; let l = d.length(); let u = d / l; l < 0.6 + 0.05 * (5.0 * u.x).sin() * (4.0 * u.z).cos() - 0.002 }).count();
        let edge = (0..n).flat_map(|y| (0..n - 1).map(move |x| (y * n + x) as usize)).map(|i| (p[i + 1] - p[i]).length() * 16.0).fold(0.0f32, f32::max);
        let hi = p.iter().map(|p| p.y).fold(f32::MIN, f32::max); let lo = p.iter().map(|p| p.y).fold(f32::MAX, f32::min); let far = p.iter().map(|p| p.length()).fold(0.0, f32::max);
        eprintln!("CLOTH tick {t}: inside {inside} of {}, y {lo:.3}..{hi:.3}, furthest {far:.2}, longest edge x{edge:.2}", p.len());
    }
}
