p='/tmp/next/shallow.rs'
s=open(p).read()
def r(a,b,n=1):
    global s
    assert s.count(a)>=1,a
    s=s.replace(a,b,n)
r("""    /// The steps taken, and the last that each block's water moved in.
    steps: u32,
    stamps: Vec<u32>,
""","""    /// A number no other state of the block's water has ([`stamp`]).
    stamps: Vec<u64>,
""")
r("            steps: 0,\n","")
r("""/// Three times the kinematic""","""/// A number no block's water was given before, whatever river it is of. One
/// brought back from a save would come to a count of its steps again.
fn stamp() -> u64 {
    static LAST: AtomicU64 = AtomicU64::new(0);
    LAST.fetch_add(1, Ordering::Relaxed) + 1
}

/// Three times the kinematic""")
r("use std::sync::Arc;\n","use std::sync::Arc;\nuse std::sync::atomic::{AtomicU64, Ordering};\n")
r("""        self.moved[i / BLOCK] = true;
    }
""","""        self.moved[i / BLOCK] = true;
        self.stamps[i / BLOCK] = stamp();
    }
""")
r("""        self.moved.fill(true);
    }
""","""        self.moved.fill(true);
        self.stamps.fill(stamp());
    }
""")
r("""    /// The step the water of each block of [`BLOCK`] cells last moved in.
    pub(super) fn stamps(&self) -> &[u32] {
        &self.stamps
    }
""","""    /// Whether none of the water moves, nor will until something moves it.
    pub(super) fn rests(&self) -> bool {
        !self.moved.contains(&true)
    }

    /// The block whose water cell `i` reads as, and what that is stamped with.
    pub(super) fn block_of(&self, i: usize) -> u32 {
        (self.owner(i) / BLOCK) as u32
    }

    pub(super) fn stamp(&self, block: u32) -> u64 {
        self.stamps[block as usize]
    }
""")
r("        self.steps = self.steps.wrapping_add(1);\n","        let now = stamp();\n")
s=s.replace("self.stamps[b] = self.steps;","self.stamps[b] = now;")
r("        self.stamps = vec![self.steps; count];","        self.stamps = vec![stamp(); count];")
i=s.index("    #[cfg(test)]\n    pub(super) fn rests"); j=s.index("    }\n\n",i)+7
s=s[:i]+s[j:]
open(p,'w').write(s)

p='/tmp/next/channel.rs'
s=open(p).read()
r("""    pub(super) discharge: Option<f32>,
""","""    pub(super) discharge: Option<f32>,
    /// The tick whose water in the air was just as it was the tick before,
    /// and will be after: as long as what leaves the lip is (s).
    steady: Option<f32>,
""")
r("            discharge: None,\n","            discharge: None,\n            steady: None,\n")
r("""        if self.flight_time == 0.0 {
            return Transfer::default();
        }
""","""        if self.flight_time == 0.0 {
            self.steady = Some(dt);
            return Transfer::default();
        }
        let before = self.airborne.clone();
""")
r("""            landed.momentum += parcel.momentum;
            false
        });
        landed
    }
""","""            landed.momentum += parcel.momentum;
            false
        });
        self.steady = (self.airborne == before).then_some(dt);
        landed
    }

    /// Whether ticks of `dt` leave it all as it is.
    pub(super) fn rests(&self, dt: f32) -> bool {
        self.steady == Some(dt) && self.grid.rests()
    }

    /// The blocks of water that what reads at `among` reads.
    pub(super) fn blocks(&self, among: &[(usize, f32, Vec2)]) -> impl Iterator<Item = u32> {
        among.iter().flat_map(|&(i, ..)| {
            std::iter::once(i)
                .chain(self.mesh.beside(i, 8))
                .map(|j| self.grid.block_of(j))
        })
    }
""")
r("""    /// What every cell reads as.
    pub(super) fn readings(&self) -> Vec<Reading> {
        (0..self.grid.cells.len())
            .map(|i| self.reading(i))
            .collect()
    }
""","")
open(p,'w').write(s)

p='/tmp/next/river.rs'
s=open(p).read()
r("""/// A river's water at one tick, each cell of it read once
/// ([`River::surface`]).
pub struct Surface<'a> {
    river: &'a River,
    cells: Vec<Vec<channel::Reading>>,
}
""","""/// A river's water at one tick, each cell of it read once at most
/// ([`River::surface`]).
pub struct Surface<'a> {
    river: &'a River,
    cells: Vec<Vec<std::cell::OnceCell<channel::Reading>>>,
}
""")
r("        self.river.read(place, |c, i| self.cells[c][i])","""        self.river.read(place, |c, i| {
            *self.cells[c][i].get_or_init(|| self.river.channels[c].reading(i))
        })""")
r("            cells: self.channels.iter().map(|c| c.readings()).collect(),","""            cells: self
                .channels
                .iter()
                .map(|c| vec![Default::default(); c.grid.cells.len()])
                .collect(),""")
r("""    /// The water as it stands, to be read at many places.""","""    /// Whether ticks of `dt` leave all its water as it is, whatever of it
    /// still runs: [`River::advance`] would change nothing.
    pub fn rests(&self, dt: f32) -> bool {
        self.channels.iter().all(|c| c.rests(dt))
    }

    /// The parts of the water that decide what is read at `place`.
    pub fn parts(&self, place: &Place) -> impl Iterator<Item = Part> {
        place.cells.iter().flat_map(|(c, among)| {
            self.channels[*c]
                .blocks(among)
                .map(|block| Part(*c as u32, block))
        })
    }

    /// A number the part's water had never had until it last changed.
    pub fn stamp(&self, part: Part) -> u64 {
        self.channels[part.0 as usize].grid.stamp(part.1)
    }

    /// The water as it stands, to be read at many places.""")
r("""/// A river's water at one tick, each cell""","""/// A patch of a river's water that changes as one ([`River::parts`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Part(u32, u32);

/// A river's water at one tick, each cell""")
r("            c.discharge = None;\n","            c.discharge = None;\n            c.steady = None;\n")
r("            cell.momentum = Vec2::new(x, z);\n        }\n        true","            cell.momentum = Vec2::new(x, z);\n        }\n        for c in &mut self.channels {\n            c.grid.wake_all();\n        }\n        true")
r("            c.grid.wake_all();\n        }\n        for &(i, t,","        }\n        for &(i, t,")
open(p,'w').write(s)
