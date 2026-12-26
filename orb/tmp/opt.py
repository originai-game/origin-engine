import sys
probe=len(sys.argv)>1
s=open('/tmp/shallow.clean.rs').read()
def r(a,b):
    global s
    assert s.count(a)==1,(s.count(a),a[:70]); s=s.replace(a,b)
r('''/// The edges worked out side by side: as many as wide registers hold.
const WIDTH: usize = 8;
''','''/// The edges worked out side by side: what is read of them and what comes of
/// it stay in the nearest cache.
const WIDTH: usize = 64;
''')
r('''            let through = self.edges(first, faces, work).across(g);
''','''            self.edges(first, faces, work, &mut edges);
            edges.across(g, &mut through);
''')
r('''        self.steepen(work);
''','''        self.steepen(work);
        let (mut edges, mut through) = (Edges::NONE, Through::NONE);
''')
s=s.replace("through.depth.0[k]","through.depth[k]").replace("through.low[0].0[k]","through.low[0][k]").replace("through.low[1].0[k]","through.low[1][k]").replace("through.high[0].0[k]","through.high[0][k]").replace("through.high[1].0[k]","through.high[1][k]")
r('''    /// `faces`, from the one of index `first` on, and the water either side.
    #[inline(always)]
    fn edges(&self, first: usize, faces: &[Face], work: &Work) -> Edges {
        let mut edges = Edges::NONE;
''','''    /// Read `faces`, from the one of index `first` on, and the water either
    /// side.
    fn edges(&self, first: usize, faces: &[Face], work: &Work, edges: &mut Edges) {
''')
a=s.index("            edges.normal[axis].0[k] = 1.0;"); b=s.index("    /// Find the bank along each cell")
s=s[:a]+'''            edges.normal[axis][k] = 1.0;
            edges.normal[1 - axis][k] = 0.0;
            edges.length[k] = face.length;
            edges.sill[k] = face.bed.unwrap_or_else(|| low.bed.max(high.bed));
            for (side, (cell, v)) in [(low, vl), (high, vr)].into_iter().enumerate() {
                edges.bed[side][k] = cell.bed;
                edges.depth[side][k] = cell.depth;
                edges.velocity[side][0][k] = v.x;
                edges.velocity[side][1][k] = v.y;
            }
        }
    }

'''+s[b:]
a=s.index("/// A number for each of [`WIDTH`]"); b=s.index("#[cfg(test)]\nmod tests",a)
s=s[:a]+'''/// [`WIDTH`] edges and the water either side of each, the low side's first.
struct Edges {
    /// 1 along the axis each faces, x or y, 0 along the other.
    normal: [[f32; WIDTH]; 2],
    length: [f32; WIDTH],
    /// The bed it passes over.
    sill: [f32; WIDTH],
    bed: [[f32; WIDTH]; 2],
    depth: [[f32; WIDTH]; 2],
    /// At the edge, along x and y.
    velocity: [[[f32; WIDTH]; 2]; 2],
}

/// What passes through [`Edges`]: water to the high side, and the momentum
/// the low side loses and the high gains by it and by the pressure there.
struct Through {
    depth: [f32; WIDTH],
    low: [[f32; WIDTH]; 2],
    high: [[f32; WIDTH]; 2],
}

impl Through {
    const NONE: Self = Self {
        depth: [0.0; WIDTH],
        low: [[0.0; WIDTH]; 2],
        high: [[0.0; WIDTH]; 2],
    };
}

impl Edges {
    const NONE: Self = Self {
        normal: [[0.0; WIDTH]; 2],
        length: [0.0; WIDTH],
        sill: [0.0; WIDTH],
        bed: [[0.0; WIDTH]; 2],
        depth: [[0.0; WIDTH]; 2],
        velocity: [[[0.0; WIDTH]; 2]; 2],
    };

    /// One loop that only chooses between values and never branches: the
    /// compiler runs it over as many edges at once as registers hold.
    fn across(&self, g: f32, through: &mut Through) {
        let max = |a: f32, b: f32| if a > b { a } else { b };
        for k in 0..WIDTH {
            let over = |side: usize| {
                let depth = self.depth[side][k];
                let left = max(depth - (self.sill[k] - self.bed[side][k]), 0.0);
                if depth > DRY { left } else { 0.0 }
            };
            let (hl, hr) = (over(0), over(1));
            let [vl, vr] = [0, 1].map(|side| [0, 1].map(|axis| self.velocity[side][axis][k]));
            let n = [self.normal[0][k], self.normal[1][k]];
            let ul = vl[0] * n[0] + vl[1] * n[1];
            let ur = vr[0] * n[0] + vr[1] * n[1];
            let wave = |u: f32, h: f32| u.abs() + (g * h).sqrt();
            let speed = max(wave(ul, hl), wave(ur, hr));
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
            let share = held / edge;
            let kept = if edge > held { share } else { 1.0 };
            let depth = depth * kept;
            let along = 0.5 * (hl * ul * ul + hr * ur * ur - speed * (hr * ur - hl * ul)) * kept;
            // Hydrostatic source correction adds p(original) -
            // p(reconstructed) on each side. The original pressures cancel on
            // opposite faces of a cell, leaving half the reconstructed
            // pressure jump pushing both cells.
            let pressure = (0.25 * g) * (hr - hl) * (hr + hl);
            let length = self.length[k];
            through.depth[k] = length * depth;
            for axis in 0..2 {
                let n = n[axis];
                let (low, high) = (vl[axis] - n * ul, vr[axis] - n * ur);
                let aside = if up { low } else { high };
                let passing = n * along + aside * depth;
                through.low[axis][k] = length * (passing + n * pressure);
                through.high[axis][k] = length * (passing - n * pressure);
            }
        }
    }
}

'''+s[b:]
r('''                if (depth - cell.depth).abs() > STILL
                    || (momentum - cell.momentum).abs().max_element() > STILL
                {
                    moved = true;
                    self.owed[i] = owed - (depth - cell.depth);
                    cell.depth = depth;
                    cell.momentum = momentum;
                } else {
                    self.owed[i] = owed;
                }
''','''                let moves = ((depth - cell.depth).abs() > STILL)
                    | ((momentum - cell.momentum).abs().max_element() > STILL);
                moved |= moves;
                if !moves {
                    (depth, momentum) = (cell.depth, cell.momentum);
                }
                self.owed[i] = owed - (depth - cell.depth);
                cell.depth = depth;
                cell.momentum = momentum;
''')
r("                let depth = (cell.depth + owed).max(0.0);","                let mut depth = (cell.depth + owed).max(0.0);")
exec(open('/tmp/opt2.py').read()) if __import__('os').path.exists('/tmp/opt2.py') else None
if probe:
    s=s.replace("impl Grid {\n","pub(super) static PASSES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);\npub(super) static NS: [std::sync::atomic::AtomicU64; 4] = [const { std::sync::atomic::AtomicU64::new(0) }; 4];\nfn lap(k: usize, t: &mut std::time::Instant) { let n = std::time::Instant::now(); NS[k].fetch_add((n - *t).as_nanos() as u64, std::sync::atomic::Ordering::Relaxed); *t = n; }\n\nimpl Grid {\n    pub(super) fn count_faces(&self) -> usize { self.faces.len() }\n",1)
    r("            // How often the fastest wave crosses its cell in a second.\n","            let mut clock = std::time::Instant::now(); PASSES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);\n            // How often the fastest wave crosses its cell in a second.\n")
    r("            self.pass(g, sub_dt, &mut work, &mut out);\n","            lap(0, &mut clock);\n            self.pass(g, sub_dt, &mut work, &mut out);\n            clock = std::time::Instant::now();\n")
    r("            self.share();\n            remaining -= sub_dt;","            self.share();\n            lap(3, &mut clock);\n            remaining -= sub_dt;")
    r("        self.steepen(work);\n","        let mut clock = std::time::Instant::now();\n        self.steepen(work);\n        lap(1, &mut clock);\n")
    a=s.index("    /// Read `faces`, from"); b=s.rindex("    }\n",0,a)
    s=s[:b]+"        lap(2, &mut clock);\n"+s[b:]
open('/home/user/workspace/repo/crates/og-env/src/river/shallow.rs','w').write(s)
