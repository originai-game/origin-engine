r='/home/user/workspace/repo/crates/og-env/src/river/'
s=''
def rep(a,b,n=1):
    global s
    assert s.count(a)==n,(s.count(a),a)
    s=s.replace(a,b)
# ---- mesh
s=open(r+'mesh.rs').read()
rep('''#[derive(Clone, Debug, PartialEq)]
pub struct Mesh {''','''/// Samples across a cell, and along an edge, that find what is open of it.
const PROBES: usize = 8;

/// The part of a cell that holds water.
#[derive(Clone, Copy, Debug)]
pub struct Part {
    /// (m²)
    pub area: f32,
    /// Its middle, from the course's grid origin, and a point in it.
    pub middle: Vec2,
    pub at: Vec2,
    /// The mean height of the bed over it (m).
    pub bed: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Mesh {''')
rep('''            .filter(|&(&at, tile)| {
                ground(tree.centre(at, tile.level) + river.grid_origin).is_some()
            })
''','''            .filter(|&(&at, tile)| {
                let (middle, size) = (tree.centre(at, tile.level), spacing * (1u32 << tile.level) as f32);
                probes(middle, size).any(|p| ground(p + river.grid_origin).is_some())
            })
''')
rep('''impl Mesh {
    /// Over `segments`''','''fn probes(middle: Vec2, size: f32) -> impl Iterator<Item = Vec2> {
    let at = |k: usize| ((k as f32 + 0.5) / PROBES as f32 - 0.5) * size;
    (0..PROBES * PROBES).map(move |k| middle + Vec2::new(at(k % PROBES), at(k / PROBES)))
}

impl Mesh {
    /// The part of cell `i` where `open` finds a bed under water.
    pub fn part(&self, i: usize, open: &dyn Fn(Vec2) -> Option<f32>) -> Option<Part> {
        let size = self.size(i);
        let (mut n, mut middle, mut bed) = (0.0, Vec2::ZERO, 0.0);
        let mut wet = Vec::new();
        for p in probes(self.centre(i), size) {
            if let Some(height) = open(p) {
                n += 1.0;
                middle += p;
                bed += height;
                wet.push(p);
            }
        }
        let middle = middle / n;
        let at = wet
            .into_iter()
            .min_by(|a, b| a.distance_squared(middle).total_cmp(&b.distance_squared(middle)))?;
        Some(Part {
            area: size * size * n / (PROBES * PROBES) as f32,
            middle,
            at,
            bed: bed / n,
        })
    }

    /// Over `segments`''')
rep('''    /// Every edge once: between two cells, or a cell and the bank.
    pub fn faces(&self) -> Vec<Face> {''','''    /// Every edge once: between two cells, or a cell and the bank, as long as
    /// `open` finds a bed under water along it.
    pub fn faces(&self, open: &dyn Fn(Vec2) -> Option<f32>) -> Vec<Face> {''')
rep('''                    for &(j, length) in sides {
                        let (low, high)''','''                    for (part, &(j, length)) in sides.iter().enumerate() {
                        let (low, high)''')
rep('''                        faces.push(Face {
                            low,
                            high,
                            along_y,
                            length: length as f32 * self.spacing,
                        });''','''                        let length = length as f32 * self.spacing;
                        let side = if up { size as f32 * self.spacing } else { 0.0 };
                        let corner = self.first + corner(self.codes[i]).as_vec2() * self.spacing;
                        let (mut n, mut bed) = (0.0, 0.0);
                        for k in 0..PROBES {
                            let run = length * (part as f32 + (k as f32 + 0.5) / PROBES as f32);
                            let p = corner + if along_y { Vec2::new(run, side) } else { Vec2::new(side, run) };
                            if let Some(height) = open(p) {
                                n += 1.0;
                                bed += height;
                            }
                        }
                        if n == 0.0 || low == OUTSIDE || high == OUTSIDE {
                            continue;
                        }
                        faces.push(Face {
                            low,
                            high,
                            along_y,
                            length: length * n / PROBES as f32,
                            bed: Some(bed / n),
                            at: if along_y { corner.y } else { corner.x } + side,
                        });''')
open(r+'mesh.rs','w').write(s)
# ---- shallow
s=open(r+'shallow.rs').read()
rep('''    /// The cell's edge (m).
    pub size: f32,
''','''    /// How much of the cell holds water (m²).
    pub area: f32,
    /// The middle of that part.
    pub middle: Vec2,
''')
rep('''    /// (m)
    pub length: f32,
}''','''    /// How much of it is open (m).
    pub length: f32,
    /// The mean height of the bed under what is open, None where it steps
    /// between the two cells' own.
    pub bed: Option<f32>,
    /// Where it lies along the axis it faces.
    pub at: f32,
}''')
rep('''    /// Which way the bank by each cell faces, out of the water: unit, zero by
    /// none.
    banks: Arc<[Vec2]>,
''','''    /// The bank along each cell, out of the water and as long as it is: what
    /// the cell's open edges leave of a closed outline.
    banks: Arc<[Vec2]>,
    /// The edges of each cell over its area (1/m).
    narrow: Arc<[f32]>,
''')
rep('    Outfall(u16),\n}','    Outfall(u16),\n    /// Too small for a cell of its own: one with the cell of this index.\n    Part(u32),\n}')
rep('beds.iter().all(|b| b.size.is_finite() && b.size > 0.0)','beds.iter().all(|b| b.area.is_finite() && b.area >= 0.0)')
rep('            banks: Arc::default(),\n','            banks: Arc::default(),\n            narrow: Arc::default(),\n')
rep('''    pub(super) fn is_outfall(''','''    /// Give each cell that holds less than half of what its square would to
    /// the neighbour it opens widest on: a step as short as it asks for would
    /// hold up the whole river.
    pub(super) fn gather(&mut self, whole: impl Fn(usize) -> f32) {
        let count = self.cells.len();
        let mut widest = vec![(0.0f32, u32::MAX); count];
        let better = |i: usize, j: usize| {
            self.kinds[i] == Kind::Fluid
                && self.kinds[j] == Kind::Fluid
                && self.beds[i].area < 0.5 * whole(i)
                && (self.beds[j].area, j) > (self.beds[i].area, i)
        };
        for face in &*self.faces {
            for (i, j) in [(face.low, face.high), (face.high, face.low)] {
                if better(i as usize, j as usize) && face.length > widest[i as usize].0 {
                    widest[i as usize] = (face.length, j);
                }
            }
        }
        let root = |mut i: usize| {
            while widest[i].1 != u32::MAX {
                i = widest[i].1 as usize;
            }
            i
        };
        let mut beds = self.beds.to_vec();
        for i in 0..count {
            let j = root(i);
            if i == j {
                continue;
            }
            let (a, b) = (self.beds[i].area, beds[j].area);
            let (small, large) = (self.cells[i], self.cells[j]);
            let share = a / (a + b);
            let mix = |x: f32, y: f32| x + (y - x) * share;
            self.cells[j] = Cell {
                bed: mix(large.bed, small.bed),
                depth: mix(large.depth, small.depth),
                momentum: large.momentum.lerp(small.momentum, share),
            };
            beds[j].middle = beds[j].middle.lerp(self.beds[i].middle, share);
            beds[j].area += a;
            beds[i].area = 0.0;
            self.kinds[i] = Kind::Part(j as u32);
        }
        self.faces = self
            .faces
            .iter()
            .map(|f| Face {
                low: root(f.low as usize) as u32,
                high: root(f.high as usize) as u32,
                ..*f
            })
            .filter(|f| f.low != f.high)
            .collect();
        self.beds = beds.into();
        self.share();
        self.face_banks();
    }

    /// The cells that are parts of others read as those do.
    fn share(&mut self) {
        for i in 0..self.cells.len() {
            if let Kind::Part(j) = self.kinds[i] {
                self.cells[i] = self.cells[j as usize];
            }
        }
    }

    /// The cell that holds the water of cell `i`.
    pub(super) fn owner(&self, i: usize) -> usize {
        match self.kinds.get(i) {
            Some(Kind::Part(j)) => *j as usize,
            _ => i,
        }
    }

    /// How much of cell `i` holds water of its own (m²).
    pub(super) fn area(&self, i: usize) -> f32 {
        self.beds[i].area
    }

    pub(super) fn is_outfall(''')
rep('''            for (cell, bed) in self.cells.iter().zip(&*self.beds) {''','''            for (cell, narrow) in self.cells.iter().zip(&*self.narrow) {''')
rep('rate = rate.max(speed / bed.size);','rate = rate.max(0.25 * speed * narrow);')
rep('let Bed { size, drag, gain } = self.beds[i];\n                let scale = sub_dt / (size * size);','let Bed { area, drag, gain, .. } = self.beds[i];\n                let scale = sub_dt / area;')
rep('''            remaining -= sub_dt;
''','''            self.share();
            remaining -= sub_dt;
''')
for a in ('i','j'):
    pass
i=s.index('                (Kind::Wall, _) => {\n                    changes[j]'); j=s.index('                (Kind::Outfall(strip), Kind::Fluid) => {',i)
s=s[:i]+'                (Kind::Wall, _) | (_, Kind::Wall) => {}\n'+s[j:]
rep('''                        let velocity = work.velocity[i] + slope * (way * 0.5 * self.beds[i].size);
                        (self.cells[i], velocity)''','''                        let _ = way;
                        (self.cells[i], work.velocity[i] + slope * self.reach(i, face))''')
rep('(self.cells[i], work.velocity[i] + work.slopes[i][axis][0] * (way * 0.5 * self.beds[i].size))','{ let _ = way; (self.cells[i], work.velocity[i] + work.slopes[i][axis][0] * self.reach(i, face)) }')
rep('let (flux, pressure) = across(edge(i, 1.0), edge(j, -1.0), n, g);','let (flux, pressure) = across(edge(i, 1.0), edge(j, -1.0), face.bed, n, g);')
rep('let (flux, _) = across(edge(i, 1.0), edge(j, -1.0), n, g);','let (flux, _) = across(edge(i, 1.0), edge(j, -1.0), face.bed, n, g);')
rep('''                    changes[j].momentum += face.length * (flux.momentum - pressure);
                }
            }
        }
    }
''','''                    changes[j].momentum += face.length * (flux.momentum - pressure);
                }
            }
        }
        for (i, bank) in self.banks.iter().enumerate() {
            if *bank != Vec2::ZERO && self.kinds[i] == Kind::Fluid {
                changes[i].momentum -= reflection(self.cells[i], *bank, g);
            }
        }
    }

    /// From the middle of cell `i` to `face`, along the axis it faces.
    fn reach(&self, i: usize, face: &Face) -> f32 {
        let middle = self.beds[i].middle;
        face.at - if face.along_y { middle.y } else { middle.x }
    }
''')
i=s.index('    /// Find the way the walls about each cell'); j=s.index('    fn steepen(&self',i)
s=s[:i]+'''    /// Find the bank along each cell, once its kinds are set. A cell's open
    /// edges and its bank close about it, so still water pushes it nowhere
    /// whatever way the bank runs.
    pub(super) fn face_banks(&mut self) {
        let mut banks = vec![Vec2::ZERO; self.cells.len()];
        let mut round = vec![0.0f32; self.cells.len()];
        for face in &*self.faces {
            let n = face.length * if face.along_y { Vec2::Y } else { Vec2::X };
            let wall = |i: u32| self.kinds.get(i as usize).is_none_or(|k| *k == Kind::Wall);
            if wall(face.low) || wall(face.high) {
                continue;
            }
            for (i, way) in [(face.low as usize, 1.0), (face.high as usize, -1.0)] {
                banks[i] -= way * n;
                round[i] += face.length;
            }
        }
        for ((bank, round), bed) in banks.iter_mut().zip(&mut round).zip(&*self.beds) {
            if bank.length_squared() < 1e-8 * bed.area {
                *bank = Vec2::ZERO;
            }
            *round = if bed.area > 0.0 { (*round + bank.length()) / bed.area } else { 0.0 };
        }
        self.banks = banks.into();
        self.narrow = round.into();
    }

'''+s[j:]
rep('''            let (low, high) = (self.beds[i].size, self.beds[j].size);
            let slope = (work.velocity[j] - work.velocity[i]) / (0.5 * (low + high));
            let axis = usize::from(face.along_y);
            work.slopes[i][axis][1] += slope * (face.length / low);
            work.slopes[j][axis][0] += slope * (face.length / high);
        }
        for [low, high] in work.slopes.iter_mut().flatten() {
''','''            let run = self.reach(i, face) - self.reach(j, face);
            if run <= 0.0 {
                continue;
            }
            let slope = (work.velocity[j] - work.velocity[i]) / run;
            let axis = usize::from(face.along_y);
            work.slopes[i][axis][1] += slope * face.length;
            work.slopes[j][axis][0] += slope * face.length;
            work.open[i][axis][1] += face.length;
            work.open[j][axis][0] += face.length;
        }
        for ([low, high], open) in work.slopes.iter_mut().flatten().zip(work.open.iter().flatten()) {
            *low /= open[0].max(1e-6);
            *high /= open[1].max(1e-6);
''')
rep('''        work.slopes.resize(self.cells.len(), Default::default());
''','''        work.slopes.resize(self.cells.len(), Default::default());
        work.open.clear();
        work.open.resize(self.cells.len(), Default::default());
''')
rep('''    slopes: Vec<[[Vec2; 2]; 2]>,
''','''    slopes: Vec<[[Vec2; 2]; 2]>,
    /// The edges those are over (m).
    open: Vec<[[f32; 2]; 2]>,
''')
i=s.index('// Rusanov flux against a ghost with reversed'); j=s.index('/// Between two cells, each with its velocity')
s=s[:i]+'''// Rusanov flux against a ghost with reversed velocity across the bank. Mass and
// tangential flux vanish; omit the cell's own static pressure as in across().
fn reflection(cell: Cell, bank: Vec2, g: f32) -> Vec2 {
    let length = bank.length();
    let u = cell.velocity().dot(bank) / length;
    let speed = u.abs() + (g * cell.depth).sqrt();
    bank * (cell.depth * u * (u + speed))
}

'''+s[j:]
rep('fn across((left, vl): (Cell, Vec2), (right, vr): (Cell, Vec2), n: Vec2, g: f32) -> (Change, Vec2) {\n    let sill = left.bed.max(right.bed);\n    let hl = (left.depth - (sill - left.bed)).max(0.0);\n    let hr = (right.depth - (sill - right.bed)).max(0.0);',
'''fn across(
    (left, vl): (Cell, Vec2),
    (right, vr): (Cell, Vec2),
    bed: Option<f32>,
    n: Vec2,
    g: f32,
) -> (Change, Vec2) {
    let sill = bed.unwrap_or_else(|| left.bed.max(right.bed));
    let over = |cell: Cell| {
        if cell.depth > DRY {
            (cell.depth - (sill - cell.bed)).max(0.0)
        } else {
            0.0
        }
    };
    let (hl, hr) = (over(left), over(right));''')
rep('''    let depth = 0.5 * (hl * ul + hr * ur - speed * (hr - hl));
''','''    let depth = 0.5 * (hl * ul + hr * ur - speed * (hr - hl));
    // Over an edge deeper than the cell is, no more leaves than it holds.
    let (from, edge) = if depth > 0.0 { (left, hl) } else { (right, hr) };
    let kept = if edge > 2.0 * from.depth { 2.0 * from.depth / edge } else { 1.0 };
    let depth = depth * kept;
''')
rep('momentum: n * through + along * depth,','momentum: n * (through * kept) + along * depth,')
# tests
rep('''                    along_y,
                    length: spacing,
                });''','''                    along_y,
                    length: spacing,
                    bed: None,
                    at: spacing * (if along_y { low / columns } else { low % columns } + 1) as f32,
                });''')
open(r+'shallow.rs','w').write(s)
