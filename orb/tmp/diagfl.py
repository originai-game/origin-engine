p='/home/user/workspace/repo/crates/og-render/src/systems/fluids/visual_fluid.rs'; s=open(p).read()
a="            let solids = plan.steps > 0 && sim.solids != Some(written);\n"; assert a in s
s=s.replace(a,a+'''            let solids = solids && !(sim.solids.is_some() && std::env::var_os("OG_DIAG_NOSOLID").is_some());
            if std::env::var_os("OG_DIAG_FLUID").is_some() && (tick % 30 == 0 || (solids && tick % 7 == 0)) {
                let g = &sim.grid;
                eprintln!("FLUID tick {tick} key {:x} n {} dims {:?} cell {:.3} sub {} steps {} solids {} stamp {stamp:x} crops {} sims {}", f.key, g.n, g.dims, g.cell, g.substeps, plan.steps, solids, self.colliders.diag(), self.jobs.len());
            }
''')
open(p,'w').write(s)
p='/home/user/workspace/repo/crates/og-render/src/fields/scene_colliders.rs'; s=open(p).read()
a="    pub(crate) fn buffer(&self) -> &wgpu::Buffer {\n"; assert a in s
s=s.replace(a,'''    pub(crate) fn diag(&self) -> String {
        format!("{}x faces {:?} written {}", self.crops.len(), self.crops.iter().map(|c| c.faces).collect::<Vec<_>>(), self.crops_written)
    }

'''+a,1)
open(p,'w').write(s)
