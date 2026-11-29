//! Where a field's samples stand: a rectangle of the world's sample lattice,
//! with a halo of samples around it that a neighbour owns.

/// The world's sample lattice. Sample `[i, j]` stands at
/// `[i · spacing[0], j · spacing[1]]` metres in the world frame, so two
/// regions that name the same sample compute the same position bit for bit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lattice {
    /// Metres between samples along x and z.
    pub spacing: [f64; 2],
}

impl Lattice {
    /// The world position of lattice sample `index`, in metres.
    pub fn position(&self, index: [i64; 2]) -> [f64; 2] {
        [
            index[0] as f64 * self.spacing[0],
            index[1] as f64 * self.spacing[1],
        ]
    }
}

/// A rectangle of lattice samples and the halo computed around it. Fields
/// over a region are row-major over the haloed grid, from -z to +z and -x
/// to +x.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Region {
    /// Lattice index of the first interior sample.
    pub start: [i64; 2],
    /// Interior samples along x and z.
    pub size: [u32; 2],
    /// Samples computed on every side beyond the interior.
    pub halo: u32,
}

impl Region {
    /// Samples along x, halo included.
    pub fn columns(&self) -> usize {
        self.size[0] as usize + 2 * self.halo as usize
    }

    /// Samples along z, halo included.
    pub fn rows(&self) -> usize {
        self.size[1] as usize + 2 * self.halo as usize
    }

    /// Samples in the haloed grid.
    pub fn len(&self) -> usize {
        self.columns() * self.rows()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The lattice index of haloed sample `[c, r]`.
    pub fn index(&self, c: usize, r: usize) -> [i64; 2] {
        let h = i64::from(self.halo);
        [self.start[0] - h + c as i64, self.start[1] - h + r as i64]
    }

    /// The same interior with `halo` samples around it.
    pub fn with_halo(self, halo: u32) -> Region {
        Region { halo, ..self }
    }

    /// The tile `steps` tiles along x and z: tiles of one size share their
    /// edge samples, so a tile's last column is its neighbour's first.
    pub fn neighbour(&self, steps: [i64; 2]) -> Region {
        Region {
            start: [
                self.start[0] + steps[0] * (i64::from(self.size[0]) - 1),
                self.start[1] + steps[1] * (i64::from(self.size[1]) - 1),
            ],
            ..*self
        }
    }
}

/// One value per sample of a region's haloed grid.
#[derive(Clone, Debug, PartialEq)]
pub struct Field<T> {
    pub region: Region,
    pub data: Vec<T>,
}

impl<T: Copy> Field<T> {
    /// A field whose sample `[c, r]` is `f(c, r)`, in row-major order.
    pub fn from_fn(region: Region, mut f: impl FnMut(usize, usize) -> T) -> Field<T> {
        let mut data = Vec::with_capacity(region.len());
        for r in 0..region.rows() {
            for c in 0..region.columns() {
                data.push(f(c, r));
            }
        }
        Field { region, data }
    }

    /// The value at haloed sample `[c, r]`.
    pub fn at(&self, c: usize, r: usize) -> T {
        self.data[r * self.region.columns() + c]
    }

    /// The interior without its halo.
    pub fn interior(&self) -> Field<T> {
        let h = self.region.halo as usize;
        let inner = self.region.with_halo(0);
        Field::from_fn(inner, |c, r| self.at(c + h, r + h))
    }
}
