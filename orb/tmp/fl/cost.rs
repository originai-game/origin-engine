

#[test]
fn scratch_cost() {
    use super::Station;
    use og_core::math::sin;
    let mut stations = vec![];
    let mut x = 2.0f32;
    while x < 1022. {
        let below = x > 980.;
        stations.push(Station { at: Vec3::new(if below { x + 2. } else { x }, 20. - 0.012 * x - if below { 6. } else { 0. }, 0.), width: 3., depth: 0.3, speed: 1.2, white: 0., flow: Some(0.86) });
        x += 4.;
    }
    let bed = |p: Vec3| {
        let rocky = (300. ..330.).contains(&p.x) || (700. ..730.).contains(&p.x);
        let rock = if rocky { (sin(p.x * 1.9) * sin(p.z * 2.6)).max(0.) } else { 0. };
        p.y - 0.3 + (p.z.abs() / 1.5).powi(4) * 0.3 + 0.45 * rock
    };
    let mut river = River::over_bed(&stations, Some(&bed)).unwrap();
    let volume = |r: &River| -> f64 { r.channels.iter().map(|c| c.grid.cells.iter().enumerate().map(|(i, k)| f64::from(k.depth + c.grid.owed[i]) * f64::from(c.grid.area(i))).sum::<f64>()).sum() };
    println!("cells {:?}", river.channels.iter().map(|c| c.mesh.len()).collect::<Vec<_>>());
    for round in 0..4 {
        let mut times = vec![];
        for _ in 0..600 { let t = std::time::Instant::now(); river.advance(1. / 60.); times.push(t.elapsed().as_secs_f32() * 1e3); }
        times.sort_by(f32::total_cmp);
        let levels: Vec<f32> = [301.5, 305., 315., 325., 500., 702., 715., 970.].iter().map(|x| river.on_reach(Vec2::new(*x, 0.2), 0..244).unwrap().level - 20. + 0.012 * x).collect();
        println!("round {round} p50 {:.2} p95 {:.2} volume {:.4} lip {:.4} levels {levels:.3?}", times[300], times[570], volume(&river), river.outflow(river.falls()[0].point).unwrap().0);
    }
}
