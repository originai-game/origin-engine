p='/home/user/workspace/repo/crates/og-env/src/river.rs'
s=open(p).read()
i=s.index('        if std::env::var_os("WF_FLOW")'); j=s.index('    /// Discharge measured across the lip')
s=s[:i]+'''        if std::env::var_os("WF_FLOW").is_some() {
            use std::sync::atomic::{AtomicU64, Ordering};
            static N: AtomicU64 = AtomicU64::new(0);
            let n = N.fetch_add(1, Ordering::Relaxed);
            if n % 5 == 1 && (n / 5) % 60 == 0 {
                let mut line = String::new();
                for (k, c) in self.channels.iter().enumerate() {
                    let lip = c.segments.end;
                    let (v, gain, wet) = c.budget();
                    let level = c.level_off(self);
                    line += &format!(" | {k} asked {:.2} out {:.2} gain {:.3} V {:.0} wet {:.0} off {:+.2} len {:.0}", self.flows[lip].unwrap_or(-1.0), c.discharge.unwrap_or(-1.0), gain, v, wet, level, self.along[lip]-self.along[c.segments.start]);
                }
                eprintln!("BUD {} {}", n / 5, line);
            }
        }
    }

'''+s[j:]
open(p,'w').write(s)
p='/home/user/workspace/repo/crates/og-env/src/river/channel.rs'
s=open(p).read()
a='    pub(super) fn advance(&mut self, dt: f32, incoming: Transfer) -> Transfer {'
s=s.replace(a,'''    pub(super) fn budget(&self) -> (f64, f64, f64) {
        let g = &self.grid;
        let mut t = (0.0, 0.0, 0.0);
        for i in 0..g.cells.len() {
            if !g.accepts_impulse(i) { continue }
            let a = f64::from(g.area(i));
            t.0 += a * f64::from(g.cells[i].depth);
            t.1 += a * f64::from(g.gain(i));
            if g.cells[i].depth > 0.01 { t.2 += a; }
        }
        t
    }
    pub(super) fn level_off(&self, r: &River) -> f32 {
        let datum = r.points[self.segments.start].y;
        let (mut a, mut s) = (0.0, 0.0);
        for i in 0..self.grid.cells.len() {
            let c = self.grid.cells[i];
            if !self.grid.accepts_impulse(i) || c.depth < 0.01 { continue }
            let Some((_, w)) = r.project(self.mesh.centre(i) + r.grid_origin, self.segments.clone()) else { continue };
            a += self.grid.area(i); s += self.grid.area(i) * (c.bed + datum + c.depth - w.level);
        }
        if a > 0.0 { s / a } else { f32::NAN }
    }

'''+a,1)
open(p,'w').write(s)
p='/home/user/workspace/repo/crates/og-env/src/river/shallow.rs'
s=open(p).read()
a='    pub(super) fn is_outfall(&self'
s=s.replace(a,'    pub(super) fn gain(&self, i: usize) -> f32 { self.beds[i].gain }\n'+a,1)
open(p,'w').write(s)
