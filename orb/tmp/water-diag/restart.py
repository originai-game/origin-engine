p='crates/og-render/src/systems/water/fall/fluid.rs'; s=open(p).read()
def r(a,b,n=1):
    global s
    assert s.count(a)==n,(s.count(a),a); s=s.replace(a,b)
r("    let throw = launch * time * RESIDENCE;","    let env = |k: &str, d: f32| std::env::var(k).ok().and_then(|v| v.parse::<f32>().ok()).unwrap_or(d);\n    let throw = launch * time * RESIDENCE + env(\"OG_EXTRA\", 0.0);")
r("clamp(CELL[0], CELL[1]),","clamp(CELL[0], CELL[1]) * env(\"OG_CELL\", 1.0),")
r("    // Keep the allocation fixed","    eprintln!(\"GEOM cell {cell} depth {depth} width {} q {discharge} rate {} launch {launch} end {} count {} volume {volume}\", fall.width, discharge / volume, throw + 1.0, shape.count);\n    // Keep the allocation fixed")
open(p,'w').write(s)
p='crates/og-render/src/renderer/render/water_fluids.rs'; s=open(p).read()
i=s.index("    #[test]\n    #[ignore = \"requires GPU\"]\n    fn plunge_transfers"); body=s[i:s.rindex("}")]
j=body.index("        for tick in 0..=480 {")
head=body[:j].replace("fn plunge_transfers_momentum_and_keeps_the_pool_after_shutoff","fn diag_restart").replace("&points, 5.0, 2.0","&points, env(\"OG_WIDTH\", 5.0), 2.0").replace("        use wgpu::BufferUsages as U;\n","        use wgpu::BufferUsages as U;\n        let env = |k: &str, d: f32| std::env::var(k).ok().and_then(|v| v.parse::<f32>().ok()).unwrap_or(d);\n",1)
head=head.replace("        let mut standing = 0;\n","")
k=body.index("            solver.prepare("); m=body.index("            let sample = matches!")
loop=body[k:m]
tail='''            let sample = tick == 2 || (tick >= 60 && tick % 10 == 0);
            if sample { enc.copy_buffer_to_buffer(&instances, 0, &read, 0, bytes); }
            queue.submit([enc.finish()]);
            if !sample { continue; }
            let slice = read.slice(..);
            crate::traffic::map_async(&slice, wgpu::MapMode::Read, |result| result.unwrap());
            renderer.wait_idle().unwrap();
            {
                let view = slice.get_mapped_range().unwrap();
                let parcels = &bytemuck::cast_slice::<_, [f32; 16]>(&view)[..n as usize];
                let live = parcels.iter().filter(|p| p[3] > 0.0).count();
                let mut line = format!("R {tick} live {live}");
                let half = 0.3 * env("OG_WIDTH", 5.0);
                for (a, b) in [(0.0, 1.5), (1.5, 3.0), (3.0, 4.5), (4.5, 6.0), (6.0, 7.5), (7.5, 9.0), (9.0, 12.0)] {
                    let near: Vec<_> = parcels.iter().filter(|p| p[3] > 0.0 && p[15] >= 3.0 && p[0].abs() < half && p[2] > a && p[2] <= b).collect();
                    if near.is_empty() { continue; }
                    let mut y: Vec<f32> = near.iter().map(|p| p[1]).collect();
                    y.sort_by(f32::total_cmp);
                    let q = |f: f32| y[((y.len() - 1) as f32 * f) as usize];
                    let vz = near.iter().map(|p| p[14]).sum::<f32>() / near.len() as f32;
                    line += &format!(" | {a}: d {:.2} max {:.2} p98 {:.2} p90 {:.2} u {:.2}", near.len() as f32 * volume / ((b - a) * 2.0 * half), q(1.0), q(0.98), q(0.9), vz);
                }
                eprintln!("{line}");
            }
            read.unmap();
        }
    }
'''
test=head.replace("        let mut slot =","        let volume = f.volume;\n        let mut slot =",1)+'''        let rate = slot.fluid.emit_rate;
        let (off, on) = (env("OG_OFF", 200.0) as u64, env("OG_ON", 420.0) as u64);
        for tick in 0..=(env("OG_TICKS", 700.0) as u64) {
            Arc::make_mut(&mut slot.fluid).emit_rate = if (off..on).contains(&tick) { 0.0 } else { rate };
'''+loop+tail
s=s[:i]+test+"\n"+s[i:]
open(p,'w').write(s)
