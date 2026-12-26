r='/home/user/workspace/repo/crates/og-env/src/river/'
s=''
def rep(a,b,n=1):
    global s
    assert s.count(a)==n,(s.count(a),a)
    s=s.replace(a,b)
s=open(r+'shallow.rs').read()
rep('''        let bed = Bed {
            size: spacing,
            drag: 0.0,
            gain: 0.0,
        };
        Grid::new(vec![bed; columns * rows], faces)''','''        let beds = (0..columns * rows)
            .map(|i| Bed {
                area: spacing * spacing,
                middle: spacing * Vec2::new((i % columns) as f32 + 0.5, (i / columns) as f32 + 0.5),
                drag: 0.0,
                gain: 0.0,
            })
            .collect();
        Grid::new(beds, faces)''')
rep('grid.beds[0].size * grid.beds[0].size','grid.beds[0].area')
rep('''        self.banks = banks.into();
        self.narrow = round.into();
''','''        // A held cell is as wide as those it hands its water to.
        let mut narrow = round.clone();
        for (i, kind) in self.kinds.iter().enumerate() {
            if *kind != Kind::Fluid {
                narrow[i] = 0.0;
            }
        }
        for face in &*self.faces {
            for (i, j) in [(face.low, face.high), (face.high, face.low)] {
                let (i, j) = (i as usize, j as usize);
                if self.kinds.get(i) == Some(&Kind::Reservoir)
                    && self.kinds.get(j) == Some(&Kind::Fluid)
                {
                    narrow[i] = narrow[i].max(round[j]);
                }
            }
        }
        self.banks = banks.into();
        self.narrow = narrow.into();
''')
s=s.replace('''let edge = |i: usize, way: f32| {
                        let slope''','''let edge = |i: usize| {
                        let slope''').replace('                        let _ = way;\n','').replace('let edge = |i: usize, way: f32| {\n                { let _ = way; ','let edge = |i: usize| {\n                { ').replace('edge(i, 1.0), edge(j, -1.0)','edge(i), edge(j)')
open(r+'shallow.rs','w').write(s)

s=open(r+'channel.rs').read()
rep('''        let ends = river.widths[a].max(river.widths[b]) / ACROSS;''','''        // Where the course's water lies, and the bed under it from the datum.
        let open = |p: Vec2| {
            let (_, water, _, depth) = column(p + river.grid_origin)?;
            (depth > 0.0).then_some(water.level - depth - points[0].y)
        };
        let ends = river.widths[a].max(river.widths[b]) / ACROSS;''')
rep('''            let p = river.grid_origin + mesh.centre(i);
            let size = mesh.size(i);
            let (at, water, ground, depth) = column(p).expect("a cell lies in the channel");
            let level = water.level - points[0].y;
            initial_depth.push(depth);
            beds.push(Bed {
                size,
                drag: 0.0,
                gain: 0.0,
            });
''','''            let size = mesh.size(i);
            let part = mesh.part(i, &open);
            let at = part.map_or_else(|| mesh.within(i, &|p| column(p + river.grid_origin).is_some()), |p| p.at);
            let (at, water, ground, _) = column(at + river.grid_origin).expect("a cell lies in the channel");
            let level = water.level - points[0].y;
            let depth = part.map_or(0.0, |part| (level - part.bed).max(0.0));
            initial_depth.push(depth);
            beds.push(Bed {
                area: part.map_or(0.0, |p| p.area),
                middle: part.map_or(mesh.centre(i), |p| p.middle),
                drag: 0.0,
                gain: 0.0,
            });
''')
rep('        let area = |i: usize| beds[i].size * beds[i].size;\n','        let area = |i: usize| beds[i].area;\n')
rep('        let open = |i: usize| cells[i].depth > 0.0 && !held[i];\n        for i in (0..cells.len()).filter(|&i| open(i)) {','        let runs = |i: usize| cells[i].depth > 0.0 && !held[i];\n        for i in (0..cells.len()).filter(|&i| runs(i)) {')
rep('                if open(i) {\n                    rises','                if runs(i) {\n                    rises')
rep('Grid::new(beds, mesh.faces());','Grid::new(beds, mesh.faces(&open));')
rep('''            grid.set_reservoir(i);
        }
        grid.face_banks();
''','''            grid.set_reservoir(i);
        }
        grid.gather(|i| mesh.size(i) * mesh.size(i));
''')
rep('''                let size = mesh.size(i);
                let b = &mut balance''','''                let b = &mut balance''')
rep('u.length() * u.dot(along) * size * size;','u.length() * u.dot(along) * grid.area(i);')
rep('depth * mesh.size(i) * mesh.size(i))\n            .sum();','depth * grid.area(i))\n            .sum();')
rep('''        upper.grid.face_banks();
        lower.grid.face_banks();
''','''        upper.grid.face_banks();
        let mesh = &lower.mesh;
        lower.grid.gather(|i| mesh.size(i) * mesh.size(i));
''')
rep('''                let cell = &mut self.grid.cells[i];
                cell.depth += incoming''','''                let i = self.grid.owner(i);
                let area = self.grid.area(i);
                let cell = &mut self.grid.cells[i];
                cell.depth += incoming''')
rep('cell.depth += incoming.volume * weight;','cell.depth += incoming.volume * weight / area;')
rep('cell.momentum += incoming.momentum * weight;','cell.momentum += incoming.momentum * weight / area;')
rep('for &(i, depth) in','for &(i, depth) in',0)
# weights: share of the volume each inlet cell takes, by its area
rep('''        for (_, weight) in &mut inlet {
            *weight /= receiving_volume;
        }''','''        for (i, weight) in &mut inlet {
            *weight *= grid.area(*i) / receiving_volume;
        }''')
i=s.index('        let mut weight = 0.0;\n        self.mesh.stencil(p, &mut |i, w, _| {\n            if self.grid.accepts_impulse(i)'); j=s.index('    /// The water in cell `i`. A cell a fall drains',i)
s=s[:i]+'''        let mut weight = 0.0;
        self.mesh.stencil(p, &mut |i, w, _| {
            if self.grid.accepts_impulse(self.grid.owner(i)) {
                weight += w;
            }
        });
        if weight <= 0.0 || !impulse.is_finite() {
            return;
        }
        self.still = None;
        let grid = &mut self.grid;
        self.mesh.stencil(p, &mut |i, w, _| {
            let i = grid.owner(i);
            if w > 0.0 && grid.accepts_impulse(i) {
                let area = grid.area(i);
                grid.cells[i].momentum += impulse * (w / weight) / area;
            }
        });
    }

'''+s[j:]
# diagnostics and tests by area
s=s.replace('c.mesh.size(i) * c.mesh.size(i);','c.grid.area(i);').replace('f64::from(c.mesh.size(i)).powi(2)','f64::from(c.grid.area(i))').replace('f64::from(c.mesh.size(i).powi(2))','f64::from(c.grid.area(i))').replace('let a = c.mesh.size(i).powi(2);','let a = c.grid.area(i);')
s=s.replace('c.mesh.faces().len()','c.grid.edges()')
s=s.replace('r.project(r.grid_origin + c.mesh.centre(i)','r.project(r.grid_origin + c.grid.middle(i)')
open(r+'channel.rs','w').write(s)
s=open(r+'shallow.rs').read()
rep('    pub(super) fn is_outfall(','''    #[cfg(test)]
    pub(super) fn middle(&self, i: usize) -> Vec2 {
        self.beds[i].middle
    }

    #[cfg(test)]
    pub(super) fn edges(&self) -> usize {
        self.faces.len()
    }

    pub(super) fn is_outfall(''')
open(r+'shallow.rs','w').write(s)
s=open(r+'mesh.rs').read()
rep('    /// The part of cell `i` where','''    /// A point of cell `i` that is `inside`.
    pub fn within(&self, i: usize, inside: &dyn Fn(Vec2) -> bool) -> Vec2 {
        probes(self.centre(i), self.size(i))
            .find(|p| inside(*p))
            .expect("a cell lies in the channel")
    }

    /// The part of cell `i` where''')
open(r+'mesh.rs','w').write(s)
