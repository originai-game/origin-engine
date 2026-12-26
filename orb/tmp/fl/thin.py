f='crates/og-env/src/river/mesh.rs'
s=open(f).read()
def r(a,b):
    global s
    assert s.count(a)==1,(s.count(a),a)
    s=s.replace(a,b)
r("""    /// How wide it is to what runs along x and along y (m).
    pub span: Vec2,
}
""","""    /// How wide it is to what runs along x and along y (m).
    pub span: Vec2,
    /// Which of the cell's probes it holds.
    wet: Wet,
}

/// Probes of a cell, a bit each, along x and then along y.
type Wet = u64;

/// Those beside any of `wet`, across and along.
fn spill(wet: Wet) -> Wet {
    const LOW: Wet = 0x0101_0101_0101_0101;
    (wet & !(LOW << 7)) << 1 | (wet & !LOW) >> 1 | wet << 8 | wet >> 8
}

/// The most of `wet` that is joined: what a wall through the cell leaves on
/// its smaller side is no water of the cell's.
fn joined(wet: Wet) -> Wet {
    let (mut left, mut most) = (wet, 0);
    while left.count_ones() > Wet::count_ones(most) {
        let mut body = left & left.wrapping_neg();
        loop {
            let more = body | spill(body) & wet;
            if more == body {
                break;
            }
            body = more;
        }
        left &= !body;
        if body.count_ones() > most.count_ones() {
            most = body;
        }
    }
    most
}

/// How many ways through `wet` lead side by side from its low side along x
/// to its high side: each keeps as far to one hand as those before leave it.
fn ways(wet: Wet) -> u32 {
    let mut left = wet;
    let mut found = 0;
    for start in 0..PROBES {
        let mut path = Vec::new();
        let mut at = Some((0usize, start, 0usize));
        while let Some((x, y, heading)) = at.take() {
            if left >> (y * PROBES + x) & 1 == 1 {
                left &= !(1 << (y * PROBES + x));
                if x == PROBES - 1 {
                    found += 1;
                    break;
                }
                path.push((x, y, heading, 0));
            }
            // Down y, on along x, up y and back, from the way it came.
            while let Some((x, y, heading, tried)) = path.last_mut() {
                if *tried == 3 {
                    path.pop();
                    continue;
                }
                let turn = (*heading + 3 + *tried) % 4;
                *tried += 1;
                let next = match turn {
                    0 => (x.checked_add(1), Some(*y)),
                    1 => (Some(*x), y.checked_add(1)),
                    2 => (x.checked_sub(1), Some(*y)),
                    _ => (Some(*x), y.checked_sub(1)),
                };
                if let (Some(x), Some(y)) = next
                    && x < PROBES
                    && y < PROBES
                {
                    at = Some((x, y, turn));
                    break;
                }
            }
        }
    }
    found
}

fn turned(wet: Wet) -> Wet {
    (0..PROBES * PROBES)
        .filter(|k| wet >> k & 1 == 1)
        .fold(0, |sum, k| sum | 1 << (k % PROBES * PROBES + k / PROBES))
}
""")
r("""        let (mut n, mut middle, mut bed) = (0.0, Vec2::ZERO, 0.0);
        let mut wet = Vec::new();
        let mut lines = [[false; PROBES]; 2];
        for (k, p) in probes(self.centre(i), size).enumerate() {
            if let Some(height) = open(p) {
""","""        let (mut n, mut middle, mut bed) = (0.0, Vec2::ZERO, 0.0);
        let mut wet = Vec::new();
        let mut lines = [[false; PROBES]; 2];
        let heights: Vec<_> = probes(self.centre(i), size).map(open).collect();
        let held = joined(
            (heights.iter().enumerate())
                .filter(|(_, height)| height.is_some())
                .fold(0, |sum, (k, _)| sum | 1 << k),
        );
        for (k, p) in probes(self.centre(i), size).enumerate() {
            if let Some(height) = heights[k]
                && held >> k & 1 == 1
            {
""")
r("""                lines.map(|l| size * l.iter().filter(|wet| **wet).count() as f32 / PROBES as f32),
            ),
""","""                lines.map(|l| size * l.iter().filter(|wet| **wet).count() as f32 / PROBES as f32),
            ),
            wet: held,
""")
r("""    /// Every edge between two cells once, as long as `open` finds a bed under
    /// water along it.
    pub fn faces(&self, open: &dyn Fn(Vec2) -> Option<f32>) -> Vec<Face> {
""","""    /// Every edge between two cells once, as long as `open` finds a bed under
    /// water along it that runs on into both cells' `parts`, and no longer
    /// than the way on through either is wide.
    pub fn faces(
        &self,
        parts: &[Option<Part>],
        open: &dyn Fn(Vec2) -> Option<f32>,
    ) -> Vec<Face> {
""")
r("""                    let (mut n, mut bed) = (0.0, 0.0);
                    for k in 0..PROBES {
                        let run = length * (part as f32 + (k as f32 + 0.5) / PROBES as f32);
""","""                    let (mut n, mut bed) = (0.0, 0.0);
                    let mut heights = [None; PROBES];
                    let mut meets = [[false; PROBES]; 2];
                    for k in 0..PROBES {
                        let run = length * (part as f32 + (k as f32 + 0.5) / PROBES as f32);
""")
r("""                        if let Some(height) = open(corner + p) {
                            n += 1.0;
                            bed += height;
                        }
                    }
""","""                        heights[k] = open(corner + p);
                        for (meets, (cell, last)) in meets.iter_mut().zip([(i, true), (j, false)]) {
                            let from = self.first + self.low(cell);
                            let along = corner + p - from;
                            let along = if along_y { along.x } else { along.y };
                            let lane = (along / self.size(cell) * PROBES as f32) as usize;
                            let row = if last { PROBES - 1 } else { 0 };
                            let bit = if along_y {
                                row * PROBES + lane
                            } else {
                                lane * PROBES + row
                            };
                            meets[k] = parts[cell].is_some_and(|p| p.wet >> bit & 1 == 1);
                        }
                    }
                    for run in heights.chunk_by(|a, b| a.is_some() == b.is_some()) {
                        let from = (run.as_ptr() as usize - heights.as_ptr() as usize)
                            / size_of::<Option<f32>>();
                        let lanes = from..from + run.len();
                        if meets.iter().all(|m| m[lanes.clone()].contains(&true)) {
                            for height in run.iter().flatten() {
                                n += 1.0;
                                bed += height;
                            }
                        }
                    }
""")
r("""            }
        }
        faces
    }
""","""            }
        }
        // What is open of each cell's sides, low and high along x and y.
        let mut sides = vec![[[0.0f32; 2]; 2]; self.len()];
        for face in &faces {
            let axis = usize::from(face.along_y);
            sides[face.low as usize][axis][1] += face.length;
            sides[face.high as usize][axis][0] += face.length;
        }
        // Where less leads through a cell than into it and out of it, the
        // side the narrows is nearer to is no wider than they are.
        let mut share = vec![[[1.0f32; 2]; 2]; self.len()];
        for (i, part) in parts.iter().enumerate() {
            let Some(part) = part.filter(|p| p.wet != Wet::MAX) else {
                continue;
            };
            let lane = self.size(i) / PROBES as f32;
            for axis in 0..2 {
                let wet = if axis == 0 { part.wet } else { turned(part.wet) };
                let most = sides[i][axis][0].min(sides[i][axis][1]);
                let width = ways(wet) as f32 * lane;
                if width + lane < most {
                    let across = |x: usize| (wet >> x & 0x0101_0101_0101_0101).count_ones();
                    let narrows = (0..PROBES).min_by_key(|x| across(*x)).unwrap_or(0);
                    let side = usize::from(2 * narrows >= PROBES);
                    share[i][axis][side] = width / sides[i][axis][side];
                }
            }
        }
        for face in &mut faces {
            let axis = usize::from(face.along_y);
            face.length *= share[face.low as usize][axis][1].min(share[face.high as usize][axis][0]);
        }
        faces.retain(|face| face.length > 0.0);
        faces
    }

    /// A cell's lowest corner, from the lattice's.
    fn low(&self, i: usize) -> Vec2 {
        corner(self.codes[i]).as_vec2() * self.spacing
    }
""")
open(f,'w').write(s)
f='crates/og-env/src/river/channel.rs'
s=open(f).read()
r("        for (i, held) in held.iter_mut().enumerate() {\n            let size = mesh.size(i);\n            let part = mesh.part(i, &open);\n",
"        let parts: Vec<_> = (0..mesh.len()).map(|i| mesh.part(i, &open)).collect();\n        for (i, held) in held.iter_mut().enumerate() {\n            let size = mesh.size(i);\n            let part = parts[i];\n")
r("mesh.faces(&open)","mesh.faces(&parts, &open)")
open(f,'w').write(s)
