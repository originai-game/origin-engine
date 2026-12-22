use super::*;

/// [`TerrainData::height`] and [`TerrainData::normal`] over a field read
/// sample by sample (`sample(column, row)`, each at most `halo`
/// samples out of range): the runtime
/// samples a streamed terrain's decoded tiles with it, and gets the same
/// answers as from the whole field.
pub struct TerrainSampler<F: Fn(i64, i64) -> f32> {
    pub size: Vec2,
    pub columns: u32,
    pub rows: u32,
    /// Samples known beyond the edges ([`TerrainData::halo`]).
    pub halo: u32,
    pub sample: F,
}

impl TerrainSampler<fn(i64, i64) -> f32> {
    /// A sampler over a field in memory.
    pub fn of(d: &TerrainData) -> TerrainSampler<impl Fn(i64, i64) -> f32 + '_> {
        TerrainSampler {
            size: d.size,
            columns: d.columns,
            rows: d.rows,
            halo: d.halo_samples(),
            sample: move |c, r| d.at(c, r),
        }
    }
}

impl<F: Fn(i64, i64) -> f32> TerrainSampler<F> {
    fn at(&self, c: u32, r: u32) -> f32 {
        (self.sample)(c.min(self.columns - 1).into(), r.min(self.rows - 1).into())
    }

    fn cell(&self) -> Vec2 {
        self.size
            / Vec2::new(
                self.columns.max(2) as f32 - 1.0,
                self.rows.max(2) as f32 - 1.0,
            )
    }

    /// Sample coordinates of a point given relative to the terrain's centre.
    fn grid(&self, local: Vec2) -> Vec2 {
        let t = (local + self.size * 0.5) / self.cell();
        t.clamp(
            Vec2::ZERO,
            Vec2::new(self.columns as f32 - 1.0, self.rows as f32 - 1.0),
        )
    }

    /// The cell (column, row) under `local`: the quad whose -x, -z corner is
    /// that sample; `None` off the terrain.
    pub fn cell_of(&self, local: Vec2) -> Option<(u32, u32)> {
        let t = (local + self.size * 0.5) / self.cell();
        let n = Vec2::new(self.columns as f32 - 1.0, self.rows as f32 - 1.0);
        if !(t.x >= 0.0 && t.y >= 0.0 && t.x <= n.x && t.y <= n.y) {
            return None;
        }
        let c = (t.x as u32).min(self.columns - 2);
        let r = (t.y as u32).min(self.rows - 2);
        Some((c, r))
    }

    /// As [`TerrainData::height`].
    pub fn height(&self, local: Vec2) -> f32 {
        let t = self.grid(local);
        let i = t
            .floor()
            .min(Vec2::new(self.columns as f32 - 2.0, self.rows as f32 - 2.0));
        let f = (t - i).clamp(Vec2::ZERO, Vec2::ONE);
        let (c, r) = (i.x as u32, i.y as u32);
        let h00 = self.at(c, r);
        let h10 = self.at(c + 1, r);
        let h01 = self.at(c, r + 1);
        let h11 = self.at(c + 1, r + 1);
        // On the cell's border the surface is the line between that side's
        // two samples, computed from them alone: a terrain that shares the
        // side (its first column this one's last) gives the same bits.
        og_core::math::heightfield_triangle([h00, h10, h01, h11], f.x, f.y).0
    }

    fn sample_normal(&self, c: u32, r: u32) -> Vec3 {
        let cell = self.cell();
        // Central differences, one-sided at an edge nothing is known past.
        let past = i64::from(self.halo.min(1));
        let (c, r) = (i64::from(c), i64::from(r));
        let around = |i: i64, n: u32| ((i - 1).max(-past), (i + 1).min(i64::from(n) - 1 + past));
        let ((c0, c1), (r0, r1)) = (around(c, self.columns), around(r, self.rows));
        let at = &self.sample;
        let hx = (at(c1, r) - at(c0, r)) / ((c1 - c0).max(1) as f32 * cell.x);
        let hz = (at(c, r1) - at(c, r0)) / ((r1 - r0).max(1) as f32 * cell.y);
        Vec3::new(-hx, 1.0, -hz).normalize()
    }

    /// As [`TerrainData::normal`].
    pub fn normal(&self, local: Vec2) -> Vec3 {
        let t = self.grid(local);
        let i = t
            .floor()
            .min(Vec2::new(self.columns as f32 - 2.0, self.rows as f32 - 2.0));
        let f = (t - i).clamp(Vec2::ZERO, Vec2::ONE);
        let (c, r) = (i.x as u32, i.y as u32);
        let lo = self
            .sample_normal(c, r)
            .lerp(self.sample_normal(c + 1, r), f.x);
        let hi = self
            .sample_normal(c, r + 1)
            .lerp(self.sample_normal(c + 1, r + 1), f.x);
        lo.lerp(hi, f.y).normalize_or(Vec3::Y)
    }
}
