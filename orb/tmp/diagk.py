p='/home/user/workspace/repo/crates/og-render/src/systems/fluids/visual_fluid.rs'; s=open(p).read()
a='''        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("visual fluid"),
            timestamp_writes: None,
        });
        let groups = |n: u32| n.div_ceil(64);
'''
assert a in s
s=s.replace(a,'''        if let Ok(only) = std::env::var("OG_DIAG_KERNEL") {
            let only: usize = only.parse().unwrap();
            let groups = |n: u32| n.div_ceil(64);
            for job in &self.jobs {
                let sim = &self.sims[&job.key];
                let g = &sim.grid;
                let Some(group) = sim.group.get() else { continue };
                let (particles, cells) = (groups(g.n), groups(g.cells()));
                let secondary = groups(secondary_count(sim.shape.lip.is_some(), g.n));
                let mut run = |entry: usize, count: u32| {
                    let desc = wgpu::ComputePassDescriptor { label: Some("visual fluid"), timestamp_writes: None };
                    let mut pass = if entry == only { encoder.begin_compute_pass(&desc) } else { wgpu::CommandEncoder::begin_compute_pass(&mut *encoder, &desc) };
                    pass.set_bind_group(0, group, &[]);
                    pass.set_pipeline(self.pipelines[entry].wait());
                    pass.dispatch_workgroups(count, 1, 1);
                };
                if job.solids { run(9, cells); run(10, cells); }
                for _ in 0..job.plan.steps {
                    run(0, particles);
                    for _ in 0..g.substeps { run(1, cells); run(2, particles); run(3, particles); run(4, cells); run(5, particles); }
                    if secondary > 0 { run(6, secondary); }
                    run(7, 1);
                }
                run(8, particles);
            }
            return;
        }
'''+a)
a="            self.jobs.push(Job {\n"; assert a in s
s=s.replace(a,'''            if std::env::var_os("OG_DIAG_FLUID").is_some() && tick % 60 == 0 && plan.steps > 0 {
                let g = &sim.grid;
                eprintln!("FLUID tick {tick} key {:x} n {} dims {:?} cell {:.3} sub {} rate {:.1}", f.key, g.n, g.dims, g.cell, g.substeps, f.emit_rate);
            }
'''+a,1)
open(p,'w').write(s)
