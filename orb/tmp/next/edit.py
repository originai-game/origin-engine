p='/tmp/next/shallow.rs'
s=open(p).read()
def r(a,b,n=1):
    global s
    assert s.count(a)>=1,a
    s=s.replace(a,b,n)
r("""/// A change of a cell in one substep too small to be made (m and m²/s): a
/// few roundings of a river a metre deep, which never otherwise ended.
const STILL: f32 = 2e-7;
""","""/// A change of a cell too slow to be made (m/s and m²/s²): a few roundings of
/// a river a metre deep, which never otherwise ended. It is a rate, so what
/// rests at one length of step rests at every other.
const STILL: f32 = 3e-5;

/// Cells that wake and rest together: a run of the curve they are in order
/// of, so a patch of the river.
pub(super) const BLOCK: usize = 64;
""")
r("""    /// Integrated outlet volume per transverse strip, reset every step.
    pub(super) escaped: Vec<f32>,
}
""","""    /// Integrated outlet volume per transverse strip, reset every step.
    pub(super) escaped: Vec<f32>,
    patches: Arc<Patches>,
    /// How often the fastest wave of each block crosses its cell in a second.
    rates: Vec<f32>,
    /// The blocks whose water moved in the last substep, or was moved since.
    moved: Vec<bool>,
    /// The steps taken, and the last that each block's water moved in.
    steps: u32,
    stamps: Vec<u32>,
    /// What pours into cells from above in a second.
    pours: Vec<(u32, Change)>,
}

/// How the cells' blocks lie. Its faces are in the order of their low cells,
/// a block's own in one run.
#[derive(Clone, Debug, Default, PartialEq)]
struct Patches {
    /// Where each block's faces begin, and where the last one's end.
    faces: Vec<u32>,
    /// The blocks with a cell within two faces of one of each block's, itself
    /// too: a cell's change is of the water that far around it.
    near: Vec<Vec<u32>>,
    /// The faces to cells a fall drains, and the cells that are parts of
    /// others.
    drains: Vec<u32>,
    parts: Vec<(u32, u32)>,
}
""")
r("""    Open,
    /// Into the fall its low or its high cell drains to.
    Low,
    High,
}
""","""    Open,
}
""")
r("#[derive(Clone, Copy, Default)]\nstruct Change","#[derive(Clone, Copy, Debug, Default, PartialEq)]\nstruct Change")
r("""            escaped: Vec::new(),
        };
        grid.face_banks();""","""            escaped: Vec::new(),
            patches: Arc::default(),
            rates: Vec::new(),
            moved: Vec::new(),
            steps: 0,
            stamps: Vec::new(),
            pours: Vec::new(),
        };
        grid.face_banks();""")
r("""            .filter(|f| f.low != f.high)
            .collect();
        self.beds""","""            .filter(|f| f.low != f.high)
            .collect();
        Arc::make_mut(&mut self.faces).sort_by_key(|f| f.low);
        self.beds""")
r("""        for i in 0..self.cells.len() {
            if let Kind::Part(j) = self.kinds[i] {
                self.cells[i] = self.cells[j as usize];
            }
        }
""","""        for &(i, j) in &self.patches.parts {
            self.cells[i as usize] = self.cells[j as usize];
        }
""")
r("""        self.beds = beds.into();
        self.share();
        self.face_banks();
""","""        self.beds = beds.into();
        self.face_banks();
        self.share();
""")
a=s.index("    /// Advance in seconds. Bound the work"); b=s.index("    /// The force on each cell's water but")
s=s[:a]+"""    /// The water of cell `i` was changed from outside.
    pub(super) fn wake(&mut self, i: usize) {
        self.moved[i / BLOCK] = true;
    }

    /// Any of the water may have been.
    pub(super) fn wake_all(&mut self) {
        self.moved.fill(true);
    }

    /// The step the water of each block of [`BLOCK`] cells last moved in.
    pub(super) fn stamps(&self) -> &[u32] {
        &self.stamps
    }

    /// What pours into cells from above from now on: (cell, m³/s, m⁴/s²).
    pub(super) fn pour(&mut self, into: impl Iterator<Item = (usize, f32, Vec2)>) {
        let mut same = 0;
        for (k, (i, depth, momentum)) in into.enumerate() {
            let pour = (i as u32, Change { depth, momentum });
            same = k + 1;
            if self.pours.get(k) == Some(&pour) {
                continue;
            }
            self.wake(i);
            self.pours.truncate(k.max(self.pours.len()));
            if let Some(old) = self.pours.get_mut(k) {
                self.moved[old.0 as usize / BLOCK] = true;
                *old = pour;
            } else {
                self.pours.push(pour);
            }
        }
        for (i, _) in self.pours.drain(same..) {
            self.moved[i as usize / BLOCK] = true;
        }
    }

    /// The blocks near those `from`, in order.
    fn around(&self, from: &[u32], marks: &mut Vec<bool>, out: &mut Vec<u32>) {
        out.clear();
        marks.clear();
        marks.resize(self.moved.len(), false);
        for &b in from {
            for &near in &self.patches.near[b as usize] {
                marks[near as usize] = true;
            }
        }
        out.extend((0..marks.len()).filter(|&b| marks[b]).map(|b| b as u32));
    }

    fn block(&self, b: u32) -> std::ops::Range<usize> {
        let first = b as usize * BLOCK;
        first..(first + BLOCK).min(self.cells.len())
    }

    /// Advance in seconds. Bound the work for extreme inputs rather than
    /// taking an unstable last step if the CFL budget runs out.
    ///
    /// Only the water near what moved is worked out: the rest has all it had
    /// when it last came out unmoved, and would again.
    pub fn step(&mut self, dt: f32, gravity: f32) -> Transfer {
        let mut out = Transfer::default();
        self.escaped.fill(0.0);
        if !(dt > 0.0 && dt.is_finite() && gravity.is_finite()) {
            return out;
        }
        self.steps = self.steps.wrapping_add(1);
        let g = gravity.max(0.0);
        let mut remaining = dt;
        let mut work = Work::default();
        let mut any = false;
        for _ in 0..64 {
            work.stirred.clear();
            for b in 0..self.moved.len() {
                if std::mem::take(&mut self.moved[b]) {
                    work.stirred.push(b as u32);
                    self.stamps[b] = self.steps;
                    self.rates[b] = self
                        .block(b as u32)
                        .map(|i| {
                            let cell = self.cells[i];
                            let speed =
                                cell.velocity().abs().max_element() + (g * cell.depth).sqrt();
                            0.25 * speed * self.narrow[i]
                        })
                        .fold(0.0, f32::max);
                }
            }
            let rate = self.rates.iter().copied().fold(0.0, f32::max);
            if !rate.is_finite() || (rate == 0.0 && self.pours.is_empty()) {
                break;
            }
            // Each of four sides exports at most speed * depth. Recompute
            // the bound after each update, keeping even a wet front positive.
            let sub_dt = remaining.min(0.24 / rate);
            let mut awake = std::mem::take(&mut work.awake);
            self.around(&work.stirred, &mut work.marks, &mut awake);
            if !awake.is_empty() {
                any = true;
                let mut reach = std::mem::take(&mut work.reach);
                self.around(&awake, &mut work.marks, &mut reach);
                self.pass(g, &awake, &reach, &mut work);
                work.reach = reach;
            }
            self.drain(sub_dt, &mut work, &mut out);
            for &b in &awake {
                self.moved[b as usize] = self.settle(b, sub_dt, &work.changes);
            }
            work.awake = awake;
            remaining -= sub_dt;
            if remaining <= 0.0 {
                break;
            }
        }
        for b in 0..self.moved.len() {
            if self.moved[b] {
                self.stamps[b] = self.steps;
            }
        }
        if any {
            self.share();
        }
        out
    }

    /// Make the changes to the water of block `b`. Whether any was.
    fn settle(&mut self, b: u32, sub_dt: f32, changes: &[Change]) -> bool {
        let mut moved = false;
        for i in self.block(b) {
            if self.kinds[i] != Kind::Fluid {
                continue;
            }
            let Bed {
                area, drag, gain, ..
            } = self.beds[i];
            let cell = &mut self.cells[i];
            let rise = changes[i].depth / area + gain;
            let pull = changes[i].momentum / area;
            let held = if cell.depth > DRY {
                drag * cell.momentum.length() / (cell.depth * cell.depth) * cell.momentum
            } else {
                pull - cell.momentum
            };
            if rise.abs() <= STILL && (pull - held).abs().max_element() <= STILL {
                continue;
            }
            moved = true;
            cell.depth = (cell.depth + sub_dt * rise).max(0.0);
            let momentum = cell.momentum + sub_dt * pull;
            // The drag at the speed it leaves: it slows the water, never
            // turns it round, and what it balances it balances at any step.
            cell.momentum = if cell.depth <= DRY {
                Vec2::ZERO
            } else {
                let hold = 4.0 * sub_dt * drag * momentum.length() / (cell.depth * cell.depth);
                momentum * (2.0 / (1.0 + (1.0 + hold).sqrt()))
            };
        }
        moved
    }

    /// What drains into a fall over a substep, asleep above it or not.
    fn drain(&mut self, sub_dt: f32, work: &mut Work, out: &mut Transfer) {
        for &k in &self.patches.drains {
            let face = self.faces[k as usize];
            let n = if face.along_y { Vec2::Y } else { Vec2::X };
            let (strip, from, n) = match [face.low, face.high].map(|i| self.kinds[i as usize]) {
                [Kind::Outfall(strip), _] => (strip, face.high as usize, -n),
                [_, Kind::Outfall(strip)] => (strip, face.low as usize, n),
                _ => continue,
            };
            let mut spare = Change::default();
            let change = work.changes.get_mut(from).unwrap_or(&mut spare);
            self.escaped[usize::from(strip)] +=
                out.drain(self.cells[from], n, change, face.length, sub_dt);
        }
    }

"""+s[b:]
# pull / through
r("""        let mut work = Work {
            velocity: self.cells.iter().map(|c| c.velocity()).collect(),
            ..Work::default()
        };
        self.clone()
            .pass(gravity, 0.0, &mut work, &mut Transfer::default());
""","""        let mut work = Work::default();
        let all: Vec<u32> = (0..self.moved.len() as u32).collect();
        self.pass(gravity, &all, &all, &mut work);
""")
r("""        let mut work = Work {
            velocity: self.cells.iter().map(|c| c.velocity()).collect(),
            ..Work::default()
        };
        self.steepen(&mut work);
""","""        let mut work = Work::default();
        let all: Vec<u32> = (0..self.moved.len() as u32).collect();
        self.pass(g, &all, &all, &mut work);
""")
a=s.index("    /// What passes through every edge in a second."); b=s.index("    /// `faces`, from the one of index `first` on, and the water either side.")
s=s[:a]+"""    /// The faces of block `b`, [`LANES`] at a time, and the index of the first.
    fn faces_of(&self, b: u32) -> impl Iterator<Item = (usize, &[Face])> {
        let [from, to] = [0, 1].map(|k| self.patches.faces[b as usize + k] as usize);
        self.faces[from..to]
            .chunks(LANES)
            .enumerate()
            .map(move |(i, faces)| (from + i * LANES, faces))
    }

    /// What changes the water of the blocks `awake` in a second, `reach`
    /// being the blocks near those. The others' changes come out wrong.
    fn pass(&self, g: f32, awake: &[u32], reach: &[u32], work: &mut Work) {
        let count = self.cells.len();
        work.velocity.resize(count, Vec2::ZERO);
        work.changing.resize(count, Default::default());
        work.slopes.resize(count, Default::default());
        work.changes.resize(count, Change::default());
        for &b in reach {
            for i in self.block(b) {
                work.velocity[i] = self.cells[i].velocity();
                work.changing[i] = Default::default();
                work.changes[i] = Change::default();
            }
        }
        self.steepen(reach, work);
        for &b in reach {
            for (first, faces) in self.faces_of(b) {
                let through = self.edges(first, faces, work).across(g);
                let changes = &mut work.changes;
                for (k, (face, way)) in faces.iter().zip(&self.ways[first..]).enumerate() {
                    if *way == Way::Shut {
                        continue;
                    }
                    let (i, j) = (face.low as usize, face.high as usize);
                    changes[i].depth -= through.depth.0[k];
                    changes[j].depth += through.depth.0[k];
                    changes[i].momentum -= Vec2::new(through.low[0].0[k], through.low[1].0[k]);
                    changes[j].momentum += Vec2::new(through.high[0].0[k], through.high[1].0[k]);
                }
            }
        }
        let changes = &mut work.changes;
        for i in awake.iter().flat_map(|&b| self.block(b)) {
            if self.kinds[i] != Kind::Fluid {
                continue;
            }
            let (cell, bank, between) = (self.cells[i], self.banks[i], self.between[i]);
            if bank != Vec2::ZERO {
                changes[i].momentum -= reflection(cell, bank, g);
            }
            for bank in [Vec2::new(between.x, 0.0), Vec2::new(0.0, between.y)] {
                if bank != Vec2::ZERO {
                    changes[i].momentum -=
                        reflection(cell, bank, g) + reflection(cell, -bank, g);
                }
            }
        }
        for &(i, pour) in &self.pours {
            changes[i as usize].depth += pour.depth;
            changes[i as usize].momentum += pour.momentum;
        }
    }

"""+s[b:]
r("""                |face| match [face.low, face.high].map(|i| self.kinds[i as usize]) {
                    [Kind::Outfall(_), Kind::Fluid] => Way::Low,
                    [Kind::Fluid, Kind::Outfall(_)] => Way::High,
""","""                |face| match [face.low, face.high].map(|i| self.kinds[i as usize]) {
""")
r("""        self.banks = banks.into();
        self.between""","""        self.lay_blocks();
        self.banks = banks.into();
        self.between""")
r("    fn steepen(&self, work: &mut Work) {","""    fn lay_blocks(&mut self) {
        let count = self.cells.len().div_ceil(BLOCK);
        let block = |i: u32| i / BLOCK as u32;
        let faces = (0..=count as u32)
            .map(|b| self.faces.partition_point(|f| block(f.low) < b) as u32)
            .collect();
        let mut beside = vec![Vec::new(); self.cells.len()];
        for face in &*self.faces {
            beside[face.low as usize].push(face.high);
            beside[face.high as usize].push(face.low);
        }
        let mut near: Vec<Vec<u32>> = (0..count as u32).map(|b| vec![b]).collect();
        for (i, cells) in beside.iter().enumerate() {
            let near = &mut near[i / BLOCK];
            for &j in cells {
                near.push(block(j));
                near.extend(beside[j as usize].iter().map(|&k| block(k)));
            }
        }
        for near in &mut near {
            near.sort_unstable();
            near.dedup();
        }
        let falls = |i: u32| matches!(self.kinds[i as usize], Kind::Outfall(_));
        let runs = |i: u32| self.kinds[i as usize] == Kind::Fluid;
        self.patches = Arc::new(Patches {
            faces,
            near,
            drains: (0..self.faces.len() as u32)
                .filter(|&k| {
                    let Face { low, high, .. } = self.faces[k as usize];
                    (falls(low) && runs(high)) || (runs(low) && falls(high))
                })
                .collect(),
            parts: (0..self.cells.len() as u32)
                .filter_map(|i| match self.kinds[i as usize] {
                    Kind::Part(j) => Some((i, j)),
                    _ => None,
                })
                .collect(),
        });
        self.moved = vec![true; count];
        self.rates = vec![0.0; count];
        self.stamps = vec![self.steps; count];
    }

    fn steepen(&self, reach: &[u32], work: &mut Work) {""")
r("""        changing.clear();
        changing.resize(self.cells.len(), Default::default());
        for (first, faces) in self
            .faces
            .chunks(LANES)
            .enumerate()
            .map(|(i, f)| (i * LANES, f))
        {
""","""        for (first, faces) in reach.iter().flat_map(|&b| self.faces_of(b)) {
""")
r("""        slopes.clear();
        slopes.extend(changing.iter().map(|axes| {
            axes.map(""","""        for i in reach.iter().flat_map(|&b| self.block(b)) {
            slopes[i] = changing[i].map(""")
r("""                Vec2::new(gentler(slope[0], slope[2]), gentler(slope[1], slope[3]))
            })
        }));
""","""                Vec2::new(gentler(slope[0], slope[2]), gentler(slope[1], slope[3]))
            });
        }
""")
r("""    changes: Vec<Change>,
}
""","""    changes: Vec<Change>,
    /// The blocks that moved, those worked out for it, those near these, and
    /// room to find them in.
    stirred: Vec<u32>,
    awake: Vec<u32>,
    reach: Vec<u32>,
    marks: Vec<bool>,
}
""")
open(p,'w').write(s)
