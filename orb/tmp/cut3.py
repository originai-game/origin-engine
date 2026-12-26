import re
r='/home/user/workspace/repo/crates/og-env/src/river/'
s=''
def rep(a,b,n=1):
    global s
    assert s.count(a)==n,(s.count(a),a)
    s=s.replace(a,b)
# ---- mesh: how far the open part reaches across each axis
s=open(r+'mesh.rs').read()
rep('''    /// The mean height of the bed over it (m).
    pub bed: f32,
}''','''    /// The mean height of the bed over it (m).
    pub bed: f32,
    /// How wide it is to what runs along x and along y (m).
    pub span: Vec2,
}''')
rep('''        let mut wet = Vec::new();
        for p in probes(self.centre(i), size) {
            if let Some(height) = open(p) {
''','''        let mut wet = Vec::new();
        let mut lines = [[false; PROBES]; 2];
        for (k, p) in probes(self.centre(i), size).enumerate() {
            if let Some(height) = open(p) {
                lines[0][k / PROBES] = true;
                lines[1][k % PROBES] = true;
''')
rep('''            bed: bed / n,
        })''','''            bed: bed / n,
            span: Vec2::from(lines.map(|l| {
                size * l.iter().filter(|wet| **wet).count() as f32 / PROBES as f32
            })),
        })''')
open(r+'mesh.rs','w').write(s)
# ---- shallow
s=open(r+'shallow.rs').read()
rep('''    /// The middle of that part.
    pub middle: Vec2,
''','''    /// The middle of that part.
    pub middle: Vec2,
    /// How wide that part is to water along x and along y (m).
    pub span: Vec2,
''')
rep('''    banks: Arc<[Vec2]>,
''','''    banks: Arc<[Vec2]>,
    /// How much of each cell lies between banks that face each other along x
    /// and along y (m). They cancel in `banks`.
    between: Arc<[Vec2]>,
''')
rep('            banks: Arc::default(),\n','            banks: Arc::default(),\n            between: Arc::default(),\n')
i=s.index('    pub fn set_reservoir('); j=s.index('    /// Give each cell that holds less than half',i)
s=s[:i]+'''    pub fn set_reservoirs(&mut self, cells: impl IntoIterator<Item = usize>) {
        for index in cells {
            self.kinds[index] = Kind::Reservoir;
        }
        self.face_banks();
    }

    /// Drain each cell given into its strip.
    pub fn set_outfalls(&mut self, cells: impl IntoIterator<Item = (usize, usize)>) {
        for (index, strip) in cells {
            let strip = u16::try_from(strip).expect("strip within channel grid");
            self.kinds[index] = Kind::Outfall(strip);
        }
        self.face_banks();
    }

    pub fn set_fluid(&mut self, cells: impl IntoIterator<Item = usize>) {
        for index in cells {
            self.kinds[index] = Kind::Fluid;
        }
        self.face_banks();
    }

'''+s[j:]
rep('    pub(super) fn face_banks(','    fn face_banks(')
rep('''            beds[j].area += a;
            beds[i].area = 0.0;
''','''            beds[j].area += a;
            beds[j].span += self.beds[i].span;
            beds[i].area = 0.0;
''')
rep('''        self.faces = self
            .faces
            .iter()
''','''        // Side by side across an edge, two parts are no wider for it.
        for face in &*self.faces {
            let j = root(face.low as usize);
            if j == root(face.high as usize) {
                beds[j].span[usize::from(face.along_y)] -= face.length;
            }
        }
        self.faces = self
            .faces
            .iter()
''')
rep('''        let mut round = vec![0.0f32; self.cells.len()];
''','''        let mut round = vec![0.0f32; self.cells.len()];
        // What is open along x and y, to the low side and the high.
        let mut open = vec![[Vec2::ZERO; 2]; self.cells.len()];
''')
rep('''                round[i] += face.length;
            }
        }
''','''                round[i] += face.length;
                open[i][usize::from(way > 0.0)][usize::from(face.along_y)] += face.length;
            }
        }
        let between: Vec<Vec2> = self
            .beds
            .iter()
            .zip(&open)
            .map(|(bed, [low, high])| (bed.span - low.max(*high)).max(Vec2::ZERO))
            .collect();
        for (round, between) in round.iter_mut().zip(&between) {
            *round += 2.0 * between.element_sum();
        }
''')
rep('''        self.banks = banks.into();
''','''        self.banks = banks.into();
        self.between = between.into();
''')
rep('''                changes[i].momentum -= reflection(self.cells[i], *bank, g);
            }
        }
''','''                changes[i].momentum -= reflection(self.cells[i], *bank, g);
            }
        }
        for (i, between) in self.between.iter().enumerate() {
            if *between != Vec2::ZERO && self.kinds[i] == Kind::Fluid {
                for bank in [Vec2::new(between.x, 0.0), Vec2::new(0.0, between.y)] {
                    if bank != Vec2::ZERO {
                        changes[i].momentum -= reflection(self.cells[i], bank, g)
                            + reflection(self.cells[i], -bank, g);
                    }
                }
            }
        }
''')
rep('''                drag: 0.0,
                gain: 0.0,
            })
            .collect();
        Grid::new(beds, faces)''','''                span: Vec2::splat(spacing),
                drag: 0.0,
                gain: 0.0,
            })
            .collect();
        Grid::new(beds, faces)''')
rep('grid.set_outfall(index, 0);','grid.set_outfalls([(index, 0)]);')
rep('''        grid.set_reservoir(0);
        grid.set_reservoir(6);
''','''        grid.set_reservoirs([0, 6]);
''')
rep('''    #[test]
    fn outfalls_export_only_outward_flow''','''    #[test]
    fn banks_a_cell_apart_stop_water_between_them() {
        for (columns, rows, across) in [(9, 1, Vec2::Y), (1, 9, Vec2::X)] {
            let mut grid = lattice(columns, rows, 0.5);
            grid.cells.fill(Cell {
                bed: 0.0,
                depth: 1.0,
                momentum: 0.5 * across,
            });
            let (volume, before) = totals(&grid);
            for _ in 0..6 {
                grid.step(0.1, 9.81);
            }
            let (after, momentum) = totals(&grid);
            assert!((after - volume).abs() < 1e-6);
            assert!(momentum.dot(across).abs() < 0.05 * before.dot(across));
        }
    }

    #[test]
    fn outfalls_export_only_outward_flow''')
open(r+'shallow.rs','w').write(s)
# ---- channel
s=open(r+'channel.rs').read()
rep('''        for &(j, across) in &upper.outlet {
            let strip = (0.5 * (across + 1.0) * strips as f32) as usize;
            upper.grid.set_outfall(j, strip.min(strips - 1));
        }
        for &(j, _) in &lower.inlet {
            lower.grid.set_fluid(j);
        }
        upper.grid.face_banks();
''','''        upper.grid.set_outfalls(upper.outlet.iter().map(|&(j, across)| {
            let strip = (0.5 * (across + 1.0) * strips as f32) as usize;
            (j, strip.min(strips - 1))
        }));
        lower.grid.set_fluid(lower.inlet.iter().map(|&(j, _)| j));
''')
rep('''                middle: part.map_or(mesh.centre(i), |p| p.middle),
''','''                middle: part.map_or(mesh.centre(i), |p| p.middle),
                span: part.map_or(Vec2::ZERO, |p| p.span),
''')
rep('''        for (i, _) in held.iter().enumerate().filter(|(_, held)| **held) {
            grid.set_reservoir(i);
        }
''','''        grid.set_reservoirs((0..held.len()).filter(|&i| held[i]));
''')
rep('''    for &(i, _) in &a.inlet {
        a.grid.set_fluid(i);
    }
    for &(i, _) in &b.outlet {
        b.grid.set_fluid(i);
    }
''','''    a.grid.set_fluid(a.inlet.iter().map(|&(i, _)| i));
    b.grid.set_fluid(b.outlet.iter().map(|&(i, _)| i));
''')
# where along the river the level is off, for the residual at every angle
a='            let q: Vec<f32> = (1..10).map(|k| {\n'
i=s.index(a, s.index('fn scratch_angles'))
s=s[:i]+'''            eprintln!("LEVELS {degrees} cm {}", bins.iter().map(|b| if b[1] > 0. { format!("{:.0}", 100. * b[0] / b[1]) } else { "-".into() }).collect::<Vec<_>>().join(" "));
'''+s[i:]
open(r+'channel.rs','w').write(s)
