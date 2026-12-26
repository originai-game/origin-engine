import re
p='/tmp/next/shallow.rs'
s=open(p).read()
def r(a,b,n=1):
    global s
    assert s.count(a)>=1,a
    s=s.replace(a,b,n)
a=s.index("    fn steepen(&self, reach"); b=s.index("/// The gentler of two slopes of one sign")
s=s[:a]+"""    fn steepen(&self, reach: &[u32], work: &mut Work) {
        let Work {
            velocity,
            changing,
            slopes,
            ..
        } = work;
        for &b in reach {
            for (first, faces) in self.faces_of(b) {
                // The run between the middles, the change over it, x and y.
                let mut run = Lanes::ZERO;
                let mut change = [Lanes::ZERO; 2];
                let mut length = Lanes::ZERO;
                let reaches = &self.reaches[first..first + faces.len()];
                for (k, (face, [to_low, to_high])) in faces.iter().zip(reaches).enumerate() {
                    let over = velocity[face.high as usize] - velocity[face.low as usize];
                    run.0[k] = to_low - to_high;
                    change[0].0[k] = over.x;
                    change[1].0[k] = over.y;
                    length.0[k] = face.length;
                }
                let [x, y] = change.map(|change| change / run * length);
                for (k, (face, way)) in faces.iter().zip(&self.ways[first..]).enumerate() {
                    let (i, j) = (face.low as usize, face.high as usize);
                    if *way == Way::Open
                        && run.0[k] > 0.0
                        && self.cells[i].depth > DRY
                        && self.cells[j].depth > DRY
                    {
                        let at = 2 * usize::from(face.along_y);
                        for (side, cell) in [(1, i), (0, j)] {
                            let Changing { sum, open } = &mut changing[cell];
                            sum[side].0[at] += x.0[k];
                            sum[side].0[at + 1] += y.0[k];
                            open[side].0[at] += length.0[k];
                            open[side].0[at + 1] += length.0[k];
                        }
                    }
                }
            }
        }
        for &b in reach {
            let block = self.block(b);
            for (slopes, Changing { sum, open }) in
                slopes[block.clone()].iter_mut().zip(&changing[block])
            {
                let [low, high] = [0, 1].map(|side| sum[side] / open[side].max(Lanes([1e-6; 4])));
                let [xx, xy, yx, yy] = gentler(low, high).0;
                *slopes = [Vec2::new(xx, xy), Vec2::new(yx, yy)];
            }
        }
    }
}

"""+s[b:]
a=s.index("/// The gentler of two slopes of one sign"); b=s.index("impl Transfer {")
s=s[:a]+"""/// The gentler of two slopes of one sign, none between two that differ:
/// along it to a cell's edge a value stays between its neighbours'.
#[inline(always)]
fn gentler<const N: usize>(a: Lanes<N>, b: Lanes<N>) -> Lanes<N> {
    let less = b.map(f32::abs).above(a.map(f32::abs));
    let gentler = Lanes::pick(less, a, b);
    Lanes::pick((a * b).above(Lanes::ZERO), gentler, Lanes::ZERO)
}

"""+s[b:]
r("""    /// How a cell's velocity changes along x and y to its neighbours, each
    /// time the length of the edge between: x and y to the low side, then to
    /// the high. And the lengths they are over (m).
    changing: Vec<[([f32; 4], [f32; 2]); 2]>,
""","    changing: Vec<Changing>,\n")
r("#[derive(Default)]\nstruct Work {","""/// How a cell's velocity changes to its neighbours', to the low side and to
/// the high: its x and y along x, then along y, each times the length of the
/// edge between, and those lengths (m).
#[derive(Clone, Copy)]
struct Changing {
    sum: [Lanes<4>; 2],
    open: [Lanes<4>; 2],
}

impl Changing {
    const NONE: Self = Self {
        sum: [Lanes::ZERO; 2],
        open: [Lanes::ZERO; 2],
    };
}

#[derive(Default)]
struct Work {""")
r("work.changing.resize(count, Default::default());","work.changing.resize(count, Changing::NONE);")
r("                work.changing[i] = Default::default();","                work.changing[i] = Changing::NONE;")
r("""/// A number for each of [`LANES`] edges. Every operation runs over all of
/// them on its own, which is what the compiler gives to wide registers.
#[derive(Clone, Copy)]
struct Lanes([f32; LANES]);

impl Lanes {
    const ZERO: Self = Self([0.0; LANES]);""","""/// A number for each of [`LANES`] edges. Every operation runs over all of
/// them on its own, which is what the compiler gives to wide registers.
#[derive(Clone, Copy)]
struct Lanes<const N: usize = LANES>([f32; N]);

impl<const N: usize> Lanes<N> {
    const ZERO: Self = Self([0.0; N]);""")
s=s.replace("fn above(self, other: Self) -> [u32; LANES]","fn above(self, other: Self) -> [u32; N]").replace("fn pick(mask: [u32; LANES],","fn pick(mask: [u32; N],")
r("        impl std::ops::$name for Lanes {","        impl<const N: usize> std::ops::$name for Lanes<N> {")
r("impl std::ops::Mul<Lanes> for f32 {\n    type Output = Lanes;","impl<const N: usize> std::ops::Mul<Lanes<N>> for f32 {\n    type Output = Lanes<N>;")
r("fn mul(self, lanes: Lanes) -> Lanes {","fn mul(self, lanes: Lanes<N>) -> Lanes<N> {")
open(p,'w').write(s)
