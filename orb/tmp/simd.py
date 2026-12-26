import sys
p='/home/user/workspace/repo/crates/og-env/src/river/shallow.rs'
s=open(p).read()
def r(a,b,n=1):
    global s
    assert s.count(a)>=1,a
    s=s.replace(a,b,n)
r("""    /// How a cell's velocity changes to its neighbours', per metre: along x
    /// and y, first to its low side and its high, then the gentler of them.
    slopes: Vec<[[Vec2; 2]; 2]>,
    /// The edges those are over (m).
    open: Vec<[[f32; 2]; 2]>,
""","""    /// How a cell's velocity changes along x and y to its neighbours, each
    /// time the length of the edge between: x and y to the low side, then to
    /// the high. And the lengths they are over (m).
    changing: Vec<[([f32; 4], [f32; 2]); 2]>,
    /// The gentler of the two sides' changes per metre, along x and y.
    slopes: Vec<[Vec2; 2]>,
""")
r("""/// Per-face flux in the solver""","""/// What passes through a face, as the kinds of its cells have it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    Shut,
    Open,
    /// Into the fall its low or its high cell drains to.
    Low,
    High,
}

/// The edges worked out side by side: as many as wide registers hold.
const LANES: usize = 8;

/// Per-face flux in the solver""")
r("""    faces: Arc<[Face]>,
    kinds: Vec<Kind>,
""","""    faces: Arc<[Face]>,
    kinds: Vec<Kind>,
    ways: Arc<[Way]>,
    /// From the middle of each face's cells to it, along the axis it faces.
    reaches: Arc<[[f32; 2]]>,
""")
r("""            faces: faces.into(),
            banks""","""            faces: faces.into(),
            ways: Arc::default(),
            reaches: Arc::default(),
            banks""")
a=s.index("        let changes = &mut work.changes;\n"); b=s.index("        for (i, bank) in self.banks.iter()")
clock="        tick(3, &mut t);\n" if "tick(3" in s else ""
s=s[:a]+"""        let Work { velocity, slopes, changes, .. } = work;
        for (first, faces) in self.faces.chunks(LANES).enumerate().map(|(i, f)| (i * LANES, f)) {
            let mut edges = Edges::default();
            for (k, face) in faces.iter().enumerate() {
                let (i, j) = (face.low as usize, face.high as usize);
                let (low, high) = (self.cells[i], self.cells[j]);
                let axis = usize::from(face.along_y);
                let [to_low, to_high] = self.reaches[first + k];
                let vl = velocity[i] + slopes[i][axis] * to_low;
                let vr = velocity[j] + slopes[j][axis] * to_high;
                edges.normal[axis][k] = 1.0;
                edges.length[k] = face.length;
                edges.sill[k] = face.bed.unwrap_or_else(|| low.bed.max(high.bed));
                edges.bed[0][k] = low.bed;
                edges.bed[1][k] = high.bed;
                edges.depth[0][k] = low.depth;
                edges.depth[1][k] = high.depth;
                edges.velocity[0][0][k] = vl.x;
                edges.velocity[0][1][k] = vl.y;
                edges.velocity[1][0][k] = vr.x;
                edges.velocity[1][1][k] = vr.y;
            }
            let through = edges.across(g);
            for (k, (face, way)) in faces.iter().zip(&self.ways[first..]).enumerate() {
                let (i, j) = (face.low as usize, face.high as usize);
                let (outfall, from, n) = match way {
                    Way::Shut => continue,
                    Way::Open => {
                        changes[i].depth -= through.depth[k];
                        changes[j].depth += through.depth[k];
                        changes[i].momentum -= Vec2::new(through.low[0][k], through.low[1][k]);
                        changes[j].momentum += Vec2::new(through.high[0][k], through.high[1][k]);
                        continue;
                    }
                    Way::Low => (i, j, -1.0),
                    Way::High => (j, i, 1.0),
                };
                if let Kind::Outfall(strip) = self.kinds[outfall] {
                    let n = n * if face.along_y { Vec2::Y } else { Vec2::X };
                    self.escaped[usize::from(strip)] +=
                        out.drain(self.cells[from], n, &mut changes[from], face.length, sub_dt);
                }
            }
        }
"""+clock+s[b:]
a=s.index("    /// From the middle of cell `i` to `face`"); b=s.index("    /// Find the bank along each cell, once")
s=s[:a]+s[b:]
r("""        self.banks = banks.into();
""","""        self.ways = self
            .faces
            .iter()
            .map(|face| match [face.low, face.high].map(|i| self.kinds[i as usize]) {
                [Kind::Outfall(_), Kind::Fluid] => Way::Low,
                [Kind::Fluid, Kind::Outfall(_)] => Way::High,
                [Kind::Wall | Kind::Outfall(_), _] | [_, Kind::Wall | Kind::Outfall(_)] => Way::Shut,
                _ => Way::Open,
            })
            .collect();
        self.reaches = self
            .faces
            .iter()
            .map(|face| {
                [face.low, face.high].map(|i| {
                    face.at - self.beds[i as usize].middle[usize::from(face.along_y)]
                })
            })
            .collect();
        self.banks = banks.into();
""")
a=s.index("    fn steepen(&self"); b=s.index("/// The gentler of two slopes of one sign")
s=s[:a]+"""    fn steepen(&self, work: &mut Work) {
        let Work { velocity, changing, slopes, .. } = work;
        changing.clear();
        changing.resize(self.cells.len(), Default::default());
        for (first, faces) in self.faces.chunks(LANES).enumerate().map(|(i, f)| (i * LANES, f)) {
            // The run between the middles, the change over it, x and y.
            let mut run = [0.0f32; LANES];
            let mut change = [[0.0f32; LANES]; 2];
            let mut length = [0.0f32; LANES];
            for (k, face) in faces.iter().enumerate() {
                let [to_low, to_high] = self.reaches[first + k];
                let over = velocity[face.high as usize] - velocity[face.low as usize];
                run[k] = to_low - to_high;
                change[0][k] = over.x;
                change[1][k] = over.y;
                length[k] = face.length;
            }
            for change in &mut change {
                for k in 0..LANES {
                    change[k] = change[k] / run[k] * length[k];
                }
            }
            for (k, (face, way)) in faces.iter().zip(&self.ways[first..]).enumerate() {
                let (i, j) = (face.low as usize, face.high as usize);
                if *way != Way::Open
                    || run[k] <= 0.0
                    || self.cells[i].depth <= DRY
                    || self.cells[j].depth <= DRY
                {
                    continue;
                }
                let axis = usize::from(face.along_y);
                let (sum, open) = &mut changing[i][axis];
                sum[2] += change[0][k];
                sum[3] += change[1][k];
                open[1] += length[k];
                let (sum, open) = &mut changing[j][axis];
                sum[0] += change[0][k];
                sum[1] += change[1][k];
                open[0] += length[k];
            }
        }
        slopes.clear();
        slopes.extend(changing.iter().map(|axes| {
            axes.map(|(sum, open)| {
                let open = open.map(|o| o.max(1e-6));
                let slope = [sum[0] / open[0], sum[1] / open[0], sum[2] / open[1], sum[3] / open[1]];
                Vec2::new(gentler(slope[0], slope[2]), gentler(slope[1], slope[3]))
            })
        }));
    }
}

/// [`LANES`] edges and the water either side of each, the low side's first.
#[derive(Default)]
struct Edges {
    /// 1 along the axis each faces, x or y, 0 along the other.
    normal: [[f32; LANES]; 2],
    length: [f32; LANES],
    /// The bed it passes over.
    sill: [f32; LANES],
    bed: [[f32; LANES]; 2],
    depth: [[f32; LANES]; 2],
    /// At the edge, along x and y.
    velocity: [[[f32; LANES]; 2]; 2],
}

/// What passes through [`Edges`]: water to the high side, and the momentum
/// the low side loses and the high gains by it and by the pressure there.
struct Through {
    depth: [f32; LANES],
    low: [[f32; LANES]; 2],
    high: [[f32; LANES]; 2],
}

"""+s[b:]
a=s.index("/// Between two cells, each with its velocity"); b=s.index("#[cfg(test)]\nmod tests")
s=s[:a]+"""impl Edges {
    #[inline(never)]
    fn across(&self, g: f32) -> Through {
        let mut out = Through {
            depth: [0.0; LANES],
            low: [[0.0; LANES]; 2],
            high: [[0.0; LANES]; 2],
        };
        for k in 0..LANES {
            let over = |side: usize| {
                let left = (self.depth[side][k] - (self.sill[k] - self.bed[side][k])).max(0.0);
                if self.depth[side][k] > DRY { left } else { 0.0 }
            };
            let [nx, ny] = [self.normal[0][k], self.normal[1][k]];
            let [[vlx, vly], [vrx, vry]] = self.velocity.map(|v| [v[0][k], v[1][k]]);
            let (hl, hr) = (over(0), over(1));
            let ul = vlx * nx + vly * ny;
            let ur = vrx * nx + vry * ny;
            let speed = (ul.abs() + (g * hl).sqrt()).max(ur.abs() + (g * hr).sqrt());
            // The momentum along the edge goes with the water through it (the
            // contact wave of Toro's HLLC). Spread as fast as a wave runs, a
            // river's banks held back its middle many times harder than its
            // bed does.
            let depth = 0.5 * (hl * ul + hr * ur - speed * (hr - hl));
            // Over an edge deeper than the cell is, no more leaves than it
            // holds.
            let up = depth > 0.0;
            let held = 2.0 * if up { self.depth[0][k] } else { self.depth[1][k] };
            let edge = if up { hl } else { hr };
            let part = held / edge;
            let kept = if edge > held { part } else { 1.0 };
            let depth = depth * kept;
            let along_x = if up { vlx - nx * ul } else { vrx - nx * ur };
            let along_y = if up { vly - ny * ul } else { vry - ny * ur };
            let through = 0.5 * (hl * ul * ul + hr * ur * ur - speed * (hr * ur - hl * ul)) * kept;
            let x = nx * through + along_x * depth;
            let y = ny * through + along_y * depth;
            // Hydrostatic source correction adds p(original) - p(reconstructed)
            // on each side. The original pressures cancel on opposite faces of
            // a cell, leaving half the reconstructed pressure jump pushing
            // both cells.
            let pressure = 0.25 * g * (hr - hl) * (hr + hl);
            let length = self.length[k];
            out.depth[k] = length * depth;
            out.low[0][k] = length * (x + nx * pressure);
            out.low[1][k] = length * (y + ny * pressure);
            out.high[0][k] = length * (x - nx * pressure);
            out.high[1][k] = length * (y - ny * pressure);
        }
        out
    }
}

"""+s[b:]
# scratch-only test helper
a=s.index("    /// Water through the faces between cells `side`"); b=s.index("    #[cfg(test)]\n    pub fn drag")
open('/tmp/through.rs','w').write(s[a:b])
s=s[:a]+s[b:]
# tests lattice without walls beyond
r("""                if at == 0 {
                    join(OUTSIDE as usize, i, along_y);
                }
                join(
                    i,
                    if at + 1 < count {
                        i + stride
                    } else {
                        OUTSIDE as usize
                    },
                    along_y,
                );
""","""                if at + 1 < count {
                    join(i, i + stride, along_y);
                }
""")
r("""/// The far side of a [`Face`] on the bank.
pub const OUTSIDE: u32 = u32::MAX;

""","")
r("""/// An edge water passes through, from the cell on its low side to the one on
/// its high side along x (or y). [`OUTSIDE`] is a wall.
""","""/// An edge water passes through, from the cell on its low side to the one on
/// its high side along x (or y). What no face opens is bank.
""")
open(p,'w').write(s)
