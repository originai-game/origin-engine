import re,sys
d=sys.argv[1]+'/crates/og-env/src/'
p=d+'river/shallow.rs'; s=open(p).read()
s=s.replace("    /// The cell that holds the water of cell `i`.\n", '''    pub(super) fn diag(&self) -> Vec<(usize, &'static str, f32)> {
        fn root(of: &mut [usize], mut i: usize) -> usize { while of[i] != i { of[i] = of[of[i]]; i = of[i]; } i }
        let mut of: Vec<usize> = (0..self.cells.len()).collect();
        for (k, f) in self.faces.iter().enumerate() {
            if self.ways[k] != Way::Shut && f.length > 0.0 {
                let (a, b) = (root(&mut of, f.low as usize), root(&mut of, f.high as usize));
                of[a.max(b)] = a.min(b);
            }
        }
        (0..self.cells.len()).map(|i| (root(&mut of, i), match self.kinds[i] { Kind::Fluid => "fluid", Kind::Wall => "wall", Kind::Reservoir => "reservoir", Kind::Outfall(_) => "outfall", Kind::Part(_) => "part" }, self.beds[i].gain)).collect()
    }

    /// The cell that holds the water of cell `i`.
''',1); open(p,'w').write(s)
p=d+'river/channel.rs'; s=open(p).read()
s=s.replace("    pub(super) fn land(&mut self", '''    pub(super) fn diag(&self, a: Vec3, b: Vec3, origin: Vec2) {
        use std::sync::Mutex;
        static SEEN: Mutex<Vec<(u32, u32, i32)>> = Mutex::new(Vec::new());
        let (top, most) = (0..self.grid.cells.len()).filter(|&i| self.grid.cells[i].depth > 0.0 && !self.grid.is_wall(i))
            .map(|i| (i, self.grid.cells[i].bed + self.grid.cells[i].depth)).fold((0, -1e9f32), |m, x| if x.1 > m.1 { x } else { m });
        if most < 1.5 { return; }
        { use std::collections::BTreeMap; static T: Mutex<BTreeMap<(u32, u32), u32>> = Mutex::new(BTreeMap::new());
          let mut t = T.lock().unwrap(); let n = t.entry((a.x.to_bits(), a.z.to_bits())).or_default(); *n += 1;
          if *n % 300 == 1 { let g = self.grid.diag(); let mut v = BTreeMap::<usize, f64>::new();
            for (i, c) in g.iter().enumerate() { if c.1 == "fluid" { *v.entry(c.0).or_default() += f64::from(self.grid.area(i)) * f64::from(self.grid.cells[i].depth); } }
            eprintln!("RIVERSEC {:?} s {} gives {:?} m3/s over its lip, holds by body {v:.2?}", self.segments, *n / 60, self.discharge); } }
        let key = (a.x.to_bits(), a.z.to_bits(), most.log2().floor() as i32);
        { let mut seen = SEEN.lock().unwrap(); if seen.contains(&key) { return; } seen.push(key); }
        let g = self.grid.diag();
        eprintln!("RIVER reach {:?} from {a:?} to {b:?}: cell {top} stands {most:.2} m over its start, bed {:.2}, size {:.2}, comp {}, at {:?}", self.segments, self.grid.cells[top].bed, self.mesh.size(top), g[top].0, self.mesh.centre(top) + origin);
        for (name, list) in [("inlet", self.inlet.clone()), ("outlet", self.outlet.clone())] {
            for (i, w) in list { let j = self.grid.owner(i); eprintln!("  {name} {i}->{j} w {w:.3} {} comp {} area {:.2} bed {:.2} depth {:.2} at {:?}", g[j].1, g[j].0, self.grid.area(j), self.grid.cells[j].bed, self.grid.cells[j].depth, self.mesh.centre(i) + origin); }
        }
        let mut comps = std::collections::BTreeMap::<usize, (usize, f32, f32, bool)>::new();
        for (i, c) in g.iter().enumerate() { if c.1 != "wall" && c.1 != "part" { let e = comps.entry(c.0).or_default(); e.0 += 1; e.1 += self.grid.area(i); e.2 = e.2.max(c.2); e.3 |= c.1 == "outfall" || c.1 == "reservoir"; } }
        eprintln!("  comps (cells, area, most gain, has a way out): {comps:?}");
    }

    pub(super) fn land(&mut self''',1); open(p,'w').write(s)
s=open(p).read(); s=s.replace("            _ => Some(Self::laid(river, segments, bed, head, head)?.0),",'''            _ => { let (c, fits) = Self::laid(river, segments.clone(), bed, head, head)?; eprintln!("RIVERFIT {segments:?} of {} from {:?}: head {head:.2} fits over rock: {fits}", river.points.len(), river.points[segments.start]); Some(c) }'''); open(p,'w').write(s)
p=d+'river.rs'; s=open(p).read()
a='''        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        // A fall whose'''; assert a in s; s=s.replace(a,a.replace('        // A fall','        let clock = std::time::Instant::now();\n        // A fall'),1)
s=s.replace("            last.advance(dt, water, &mut shallow::Transfer::default());\n        });\n","            last.advance(dt, water, &mut shallow::Transfer::default());\n        });\n        { use std::sync::Mutex; static T: Mutex<(f64, u32, u32)> = Mutex::new((0., 0, 0)); let mut t = T.lock().unwrap(); t.0 += clock.elapsed().as_secs_f64() * 1e3; if self.points[0] == *FIRST.get_or_init(|| self.points[0]) { t.1 += 1; if t.1 == 600 { t.2 += 1; eprintln!(\"RIVERCOST {} all rivers {:.3} ms a tick\", t.2 * 10, t.0 / 600.); t.0 = 0.; t.1 = 0; } } }\n        for c in &self.channels { c.diag(self.points[c.segments.start], self.points[c.segments.end], self.grid_origin); }\n",1); assert 'c.diag' in s
s=s.replace("        river.channels = channel::solve(&river, bed);\n",'''        river.channels = channel::solve(&river, bed);
        if let Some(bed) = bed && river.points.iter().any(|p| p.xz().distance(Vec2::new(-104.9, 31.5)) < 0.6) {
            let mut t = String::from("S\\n");
            for i in 0..river.points.len() { let (p, k) = (river.points[i], &kept[i]); t += &format!("{} {} {} {} {} {} {} {}\\n", p.x, p.y, p.z, k.width, k.depth, k.speed, k.white, k.flow.unwrap_or(-1.)); }
            t += "B -114 20 0.05 360 440\\n";
            let last = river.points.len() - 1;
            for up in [0., 8.] { for z in 0..440 { for x in 0..360 { let q = Vec2::new(-114. + 0.05 * x as f32, 20. + 0.05 * z as f32);
                let y = river.project(q, last.saturating_sub(17)..last).map_or(14., |(_, w)| w.level); t += &format!("{:.3} ", bed(Vec3::new(q.x, y + up, q.y))); } t += "\\n"; } }
            std::fs::write("/work/river-dump.txt", t).unwrap(); eprintln!("RIVERDUMP");
        }
''',1); assert 'RIVERDUMP' in s; s=s.replace('impl River {','static FIRST: std::sync::OnceLock<Vec3> = std::sync::OnceLock::new();\nimpl River {',1); open(p,'w').write(s)

# every question a river asks of its bed, with the answer
p=d+'river.rs'; s=open(p).read()
a="    pub fn over_bed(stations: &[Station], bed: Option<&dyn Fn(Vec3) -> f32>) -> Option<River> {\n"; assert a in s
s=s.replace(a,"""    pub fn over_bed(stations: &[Station], bed: Option<&dyn Fn(Vec3) -> f32>) -> Option<River> {
        let Some(asked) = bed else { return Self::over_bed_(stations, None) };
        let told = std::cell::RefCell::new(std::collections::HashMap::<[u32; 3], u32>::new());
        let made = Self::over_bed_(stations, Some(&|p: Vec3| { let h = asked(p); told.borrow_mut().insert([p.x.to_bits(), p.y.to_bits(), p.z.to_bits()], h.to_bits()); h }));
        let mut bytes: Vec<u8> = Vec::new();
        let mut put = |v: u32| bytes.extend(v.to_le_bytes());
        put(stations.len() as u32);
        for s in stations { for v in [s.at.x, s.at.y, s.at.z, s.width, s.speed, s.white, s.depth, s.flow.unwrap_or(-1.)] { put(v.to_bits()); } }
        let told = told.into_inner(); put(told.len() as u32);
        for (k, v) in told { for v in k { put(v); } put(v); }
        std::fs::create_dir_all("/work/rivers").unwrap();
        std::fs::write(format!("/work/rivers/{:08x}{:08x}.bin", stations[0].at.x.to_bits(), stations[0].at.z.to_bits()), bytes).unwrap();
        made
    }

    fn over_bed_(stations: &[Station], bed: Option<&dyn Fn(Vec3) -> f32>) -> Option<River> {
""",1); open(p,'w').write(s)
