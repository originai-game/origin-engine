p='/home/user/workspace/repo/crates/og-env/src/river/shallow.rs'
s=open(p).read()
s=s.replace("            for &b in &awake {\n","""            if self.steps % 600 == 0 && self.moved.len() > 10 && remaining == dt {
                let mut v: Vec<(f32, usize)> = (0..self.cells.len()).filter(|&i| self.kinds[i] == Kind::Fluid && awake.contains(&((i / BLOCK) as u32))).map(|i| ((work.changes[i].depth / self.beds[i].area).abs(), i)).collect();
                v.sort_by(|a, b| b.0.total_cmp(&a.0));
                let n = v.len();
                eprintln!("RISE step {} n {n} over still {} max {:.1e} p1 {:.1e} p10 {:.1e} p50 {:.1e} worst at {:?}", self.steps, v.iter().filter(|x| x.0 > STILL).count(), v[0].0, v[n / 100].0, v[n / 10].0, v[n / 2].0, v[..4].iter().map(|x| (x.1, self.beds[x.1].middle, self.cells[x.1].depth)).collect::<Vec<_>>());
            }
            for &b in &awake {
""",1)
open(p,'w').write(s)
