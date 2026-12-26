"""Scratch only, applied on top of apply_dump.py: with OG_FLUID_SOLO=<ticks>
the first real `prepare` of a lip fluid runs the solver alone on the slots
and colliders the engine handed it, dumps, and exits. The river is advanced
first so its lip has a measured discharge.
"""
import pathlib
import sys

root = pathlib.Path(sys.argv[1])
path = root / "crates/og-render/src/systems/fluids/visual_fluid.rs"
s = path.read_text()
old = "        self.jobs.clear();\n        let shift = self.origin - origin;\n"
assert s.count(old) == 1
s = s.replace(
    old,
    """        static SOLO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        if let Some(ticks) = std::env::var("OG_FLUID_SOLO").ok().and_then(|v| v.parse::<u64>().ok())
            && slots.iter().any(|s| s.fluid.lip.is_some())
            && !SOLO.swap(true, std::sync::atomic::Ordering::Relaxed)
        {
            for s in slots {
                eprintln!("SOLO fluid key {:x} count {} max {} rate {}", s.fluid.key, s.fluid.count, s.fluid.max_count, s.fluid.emit_rate);
            }
            for c in colliders {
                eprintln!("SOLO collider {}", match c {
                    SceneCollider::HeightField { data, .. } => format!("heightfield {}x{}", data.columns, data.rows),
                    SceneCollider::TriMesh { indices, .. } => format!("trimesh {} triangles", indices.len()),
                    _ => "primitive".into(),
                });
            }
            let mut solver = VisualFluids::new(device);
            let start = std::time::Instant::now();
            for t in 0..=ticks {
                solver.prepare(device, queue, slots, colliders, motion, forces, t, tick_rate, origin, instances);
                let mut enc = crate::Encoder::new(device.create_command_encoder(&Default::default()), None);
                solver.encode(&mut enc);
                let (list, maps) = (enc.finish(), ());
                let _ = maps;
                queue.submit([list]);
                let _ = crate::traffic::poll(device, wgpu::PollType::wait_indefinitely());
                if t % 30 == 0 { eprintln!("SOLO tick {t} at {:.1} s", start.elapsed().as_secs_f32()); }
            }
            std::process::exit(0);
        }
        self.jobs.clear();
        let shift = self.origin - origin;
""",
)
path.write_text(s)

path = root / "crates/og-render/src/systems/water/fall/fluid.rs"
s = path.read_text()
old = """    river
        .course
        .falls()
"""
assert s.count(old) == 1
s = s.replace(
    old,
    """    let mut river = river.clone();
    if std::env::var_os("OG_FLUID_SOLO").is_some() {
        let c = Arc::make_mut(&mut river.course);
        for _ in 0..120 { c.advance(1.0 / 60.0); }
    }
    river
        .course
        .falls()
""",
)
path.write_text(s)
