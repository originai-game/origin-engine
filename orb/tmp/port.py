import re
b='/home/user/workspace/repo/crates/'
s=''
def rep(a,b_,n=1):
    global s
    assert s.count(a)==n,(s.count(a),a)
    s=s.replace(a,b_)
f=b+'og-env/src/river/channel.rs'; s=open(f).read()
i=s.index('<<<<<<< HEAD\n    /// The first of the four'); j=s.index('=======\n',i)
s=s[:i]+'''    /// The cells that read at `p`, and how each weighs in.
    pub(super) fn among(&self, p: Vec2) -> Vec<(usize, f32, Vec2)> {
        let mut among = Vec::with_capacity(4);
        self.mesh.stencil(p, &mut |i, w, grad| among.push((i, w, grad)));
        among
    }

'''+s[j+8:]
rep('>>>>>>> water-long\n        // The transpose','        // The transpose') if '>>>>>>> water-long\n        // The transpose' in s else None
k=s.index('>>>>>>> water-long\n'); s=s[:k]+s[k+len('>>>>>>> water-long\n'):]
i=s.index('<<<<<<< HEAD\n'); s=s[:i]+s[i+13:]
i=s.index('=======\n'); j=s.index('>>>>>>> water-long\n',i); s=s[:i]+s[j+len('>>>>>>> water-long\n'):]
i=s.index('<<<<<<< HEAD\n'); s=s[:i]+s[i+13:]
i=s.index('=======\n'); j=s.index('>>>>>>> water-long\n',i); s=s[:i]+s[j+len('>>>>>>> water-long\n'):]
rep('''        for (i, w, grad) in self.stencil(among) {
            let Some(cell) = read(i) else { continue };
''','''        for &(i, w, grad) in among {
            let cell = read(i);
''')
s=re.sub(r'among: \(usize, Vec2\)','among: &[(usize, f32, Vec2)]',s)
s=s.replace('read: impl Fn(usize) -> Option<Reading>','read: impl Fn(usize) -> Reading')
i=s.index('    /// What cell `i` reads as'); j=s.index('    /// The solved water at `among`',i)
s=s[:i]+'''    /// What cell `i` reads as.
    pub(super) fn reading(&self, i: usize) -> Reading {
        let cell = self.water(i);
        Reading {
            bed: cell.bed,
            depth: cell.depth,
            velocity: cell.velocity(),
            // Terrain channels solve the entire stage. Adding only a
            // depth correction to the analytic centreline reintroduces
            // its straight steps between cells, even in a level pool.
            rise: if self.terrain {
                self.stage(i)
            } else {
                Some(cell.depth - self.initial_depth[i])
            },
        }
    }

    /// What every cell reads as.
    pub(super) fn readings(&self) -> Vec<Reading> {
        (0..self.grid.cells.len())
            .map(|i| self.reading(i))
            .collect()
    }

'''+s[j:]
rep('''        let mesh = &lower.mesh;
        lower.grid.gather(|i| mesh.size(i) * mesh.size(i));
''','''        lower.initial_depth = gather(&mut lower.grid, &lower.mesh, &lower.initial_depth);
''')
rep('''        grid.gather(|i| mesh.size(i) * mesh.size(i));
''','''        let initial_depth = gather(&mut grid, &mesh, &initial_depth);
''')
rep('            initial_depth: initial_depth.into(),\n','            initial_depth,\n')
rep('''impl Channel {
    pub(super) fn same_bed''','''/// Gather the cells too small to be solved ([`Grid::gather`]), and the depth
/// each began with as their water is.
fn gather(grid: &mut Grid, mesh: &Mesh, depth: &[f32]) -> Arc<[f32]> {
    let areas: Vec<f32> = (0..mesh.len()).map(|i| grid.area(i)).collect();
    grid.gather(|i| mesh.size(i) * mesh.size(i));
    let mut sums = vec![[0.0f32; 2]; mesh.len()];
    for (i, (depth, area)) in depth.iter().zip(&areas).enumerate() {
        let sum = &mut sums[grid.owner(i)];
        sum[0] += depth * area;
        sum[1] += area;
    }
    (0..mesh.len())
        .map(|i| {
            let [volume, area] = sums[grid.owner(i)];
            if area > 0.0 { volume / area } else { depth[i] }
        })
        .collect()
}

impl Channel {
    pub(super) fn same_bed''')
open(f,'w').write(s)
f=b+'og-env/src/river.rs'; s=open(f).read()
rep('''/// A point of a river's course ([`River::place`]).
#[derive(Clone, Copy, Debug)]''','''/// A point of a river's course ([`River::place`]).
#[derive(Clone, Debug)]''')
rep('''    /// The channel solved there and where among its cells.
    cells: Option<(usize, (usize, Vec2))>,''','''    /// The channel solved there, and its cells that read there with how each
    /// weighs in.
    cells: Option<(usize, Vec<(usize, f32, Vec2)>)>,''')
rep('    cells: Vec<Vec<Option<channel::Reading>>>,','    cells: Vec<Vec<channel::Reading>>,')
rep('''        self.river
            .read(place, |c, i| self.cells[c].get(i).copied().flatten())''','''        self.river.read(place, |c, i| self.cells[c][i])''')
rep('read: impl Fn(usize, usize) -> Option<channel::Reading>,','read: impl Fn(usize, usize) -> channel::Reading,')
rep('if let Some((c, among)) = place.cells {\n            let channel = &self.channels[c];','if let Some((c, among)) = &place.cells {\n            let channel = &self.channels[*c];')
rep('channel.sample(among, |i| read(c, i), datum','channel.sample(among, |i| read(*c, i), datum')
open(f,'w').write(s)
f=b+'og-render/src/systems/water/river.rs'; s=open(f).read()
i=s.index('\n#[test]\nfn scratch_ribbon_cost'); s=s[:i]
open(f,'w').write(s)
