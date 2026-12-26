
#[cfg(test)]
mod scratch_probe {
    use super::*;
    fn rivers() -> Vec<(&'static str, River)> {
        let st = |x: f32, y: f32, z: f32, width: f32| og_env::river::Station {
            at: Vec3::new(x, y, z), width, speed: 1.5, white: 0.2, depth: 0.08 * width + 0.2,
        };
        let rock = |p: Vec3| p.y - 0.7 + 1.3 * ((p.x * 0.9).sin() * (p.z * 1.1 + 0.4 * p.x).sin() - 0.35).max(0.0) + 0.1 * (p.z * 3.).sin();
        let bend = |n: usize, w: f32| (0..=n).map(|i| { let x = i as f32 * 4.; st(x, -0.006 * x, 6. * (x / 14.).sin(), w) }).collect::<Vec<_>>();
        let mut falls = bend(10, 6.);
        let last = falls.last().unwrap().at;
        falls.push(st(last.x + 2.5, last.y - 9., last.z, 7.));
        for i in 1..=10 { falls.push(st(last.x + 2.5 + 4. * i as f32, last.y - 9. - 0.02 * i as f32, last.z + 5. * (i as f32 * 0.4).sin(), 7.)); }
        vec![
            ("rocks 40 m", River::over_bed(&bend(10, 6.), Some(&rock)).unwrap()),
            ("rocks 100 m", River::over_bed(&bend(25, 7.), Some(&rock)).unwrap()),
            ("falls 80 m", River::over_bed(&falls, Some(&rock)).unwrap()),
            ("falls no bed", River::stations(&falls).unwrap()),
            ("flat", River::new(&[Vec3::ZERO, Vec3::X * 60.], 5., 2.).unwrap()),
        ]
    }
    fn bytes(r: &Ribbon) -> Vec<u8> {
        let mut b = bytemuck::cast_slice::<_, u8>(&r.vertices).to_vec();
        b.extend_from_slice(bytemuck::cast_slice(&r.indices));
        b.extend_from_slice(bytemuck::cast_slice(&r.flow));
        b
    }
    #[test]
    fn scratch_probe() {
        let p50 = |f: &mut dyn FnMut()| { let mut v: Vec<f32> = (0..15).map(|_| { let t = std::time::Instant::now(); f(); t.elapsed().as_secs_f32() * 1e3 }).collect(); v.sort_by(f32::total_cmp); v[7] };
        for (name, mut river) in rivers() {
            for fluid in [false, true] {
                for tick in 0..=120 {
                    if tick % 40 == 0 {
                        let out = bytes(&ribbon(&river, &Course::of(&river, fluid)));
                        let path = format!("/tmp/ribbon-base/{}-{fluid}-{tick}", name.replace(' ', "_"));
                        match std::fs::read(&path) {
                            Ok(b) => eprintln!("SAME {name} {fluid} {tick} {}", b == out),
                            Err(_) => { std::fs::create_dir_all("/tmp/ribbon-base").unwrap(); std::fs::write(&path, &out).unwrap(); }
                        }
                    }
                    river.advance(1. / 60.);
                }
            }
            let course = Course::of(&river, true);
            let n = ribbon(&river, &course).vertices.len();
            let sweep = p50(&mut || { std::hint::black_box(Course::of(&river, true)); });
            let all = p50(&mut || { std::hint::black_box(ribbon(&river, &course)); });
            let pts: Vec<Vec2> = ribbon(&river, &course).vertices.iter().map(|v| Vec2::new(v.position[0], v.position[2])).collect();
            let reach = p50(&mut || { for &p in &pts { std::hint::black_box(river.at(p)); } });
            let step = p50(&mut || { std::hint::black_box(&mut river.clone()).advance(1. / 60.); });
            eprintln!("COST {name}: vertices {n} course {sweep:.2} ribbon {all:.2} one at() each {reach:.2} solve {step:.2} ms");
        }
    }
}
