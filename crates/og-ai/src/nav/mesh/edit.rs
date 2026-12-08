//! Runtime edits: obstacles, carved shapes and areas, each rebuilding ONLY the
//! dirty tiles it touches (never rebuilding neighbour tile geometry).

use super::*;

impl NavMesh {
    /// Sets, moves (`Some` with an id in use) or removes (`None`) a box
    /// obstacle, and rebuilds the tiles under its old and new boxes. The
    /// tiles rebuilt, in order.
    pub fn set_obstacle(&mut self, id: u32, obstacle: Option<Obstacle>) -> Vec<usize> {
        self.carve(
            id,
            obstacle.map(|o| Shape::Box {
                min: o.min,
                max: o.max,
            }),
        )
    }

    /// [`Self::set_obstacle`] for any shape.
    pub fn carve(&mut self, id: u32, shape: Option<Shape>) -> Vec<usize> {
        let mut bounds: Vec<(Vec3, Vec3)> = shape.iter().map(Shape::bounds).collect();
        let old = match shape {
            Some(s) => self.obstacles.insert(id, s),
            None => self.obstacles.remove(&id),
        };
        bounds.splice(0..0, old.iter().map(Shape::bounds));
        self.rebuild_bounds(&bounds, true)
    }

    /// Sets, moves or removes (`None`) a run-time area: the spans under
    /// `shape` take area `area` (over the baked areas and lower ids), and
    /// the tiles under its old and new shapes rebuild. The tiles rebuilt.
    pub fn set_area(&mut self, id: u32, area: Option<(Shape, u8)>) -> Vec<usize> {
        let mut bounds: Vec<(Vec3, Vec3)> = area.iter().map(|a| a.0.bounds()).collect();
        let old = match area {
            Some(a) => self.areas.insert(id, a),
            None => self.areas.remove(&id),
        };
        bounds.splice(0..0, old.iter().map(|a| a.0.bounds()));
        self.rebuild_bounds(&bounds, false)
    }

    /// Applies a full replacement of runtime obstacles and areas in a single
    /// batched local rebuild (used by snapshot restore to avoid O(N+M) rebuilds).
    pub fn apply_edits(
        &mut self,
        obstacles: BTreeMap<u32, Shape>,
        areas: BTreeMap<u32, (Shape, u8)>,
    ) -> Vec<usize> {
        let mut obs_bounds: Vec<(Vec3, Vec3)> = Vec::new();
        for (id, old) in &self.obstacles {
            if obstacles.get(id) != Some(old) {
                obs_bounds.push(old.bounds());
            }
        }
        for (id, new) in &obstacles {
            if self.obstacles.get(id) != Some(new) {
                obs_bounds.push(new.bounds());
            }
        }
        let mut area_bounds: Vec<(Vec3, Vec3)> = Vec::new();
        for (id, old) in &self.areas {
            if areas.get(id) != Some(old) {
                area_bounds.push(old.0.bounds());
            }
        }
        for (id, new) in &areas {
            if self.areas.get(id) != Some(new) {
                area_bounds.push(new.0.bounds());
            }
        }
        if obs_bounds.is_empty() && area_bounds.is_empty() {
            return Vec::new();
        }
        self.obstacles = obstacles.into_iter().collect();
        self.areas = areas.into_iter().collect();
        let mut dirty = self.tiles_for_bounds(&obs_bounds, true);
        for t in self.tiles_for_bounds(&area_bounds, false) {
            if !dirty.contains(&t) {
                dirty.push(t);
            }
        }
        dirty.sort_unstable();
        self.rebuild_tiles(dirty)
    }

    /// Rebuilds the tiles that overlap `min..max` (after a change to the
    /// level there): the region rebuild an editor or a procedural level calls.
    pub fn rebuild_region(&mut self, min: Vec3, max: Vec3) -> Vec<usize> {
        self.rebuild_bounds(&[(min, max)], true)
    }

    fn tiles_for_bounds(&self, boxes: &[(Vec3, Vec3)], grow_radius: bool) -> Vec<usize> {
        let p = self.meta.params;
        let grow = if grow_radius {
            Vec3::new(p.agent_radius, 0.0, p.agent_radius)
        } else {
            Vec3::ZERO
        };
        let ts = p.tile_size.max(4) as i32;
        let mut tiles = Vec::new();
        for &(bmin, bmax) in boxes {
            let (x0, z0, x1, z1) = self.cells_of(bmin - grow, bmax + grow);
            if x0 >= x1 || z0 >= z1 {
                continue;
            }
            let (tx0, tz0) = (x0 / ts, z0 / ts);
            let (tx1, tz1) = ((x1 - 1) / ts, (z1 - 1) / ts);
            for tz in tz0..=tz1 {
                for tx in tx0..=tx1 {
                    let t = (tz as u32 * self.tiles_x + tx as u32) as usize;
                    if t < self.tiles.len() && !tiles.contains(&t) {
                        tiles.push(t);
                    }
                }
            }
        }
        tiles.sort_unstable();
        tiles
    }

    fn rebuild_bounds(&mut self, boxes: &[(Vec3, Vec3)], grow_radius: bool) -> Vec<usize> {
        let dirty = self.tiles_for_bounds(boxes, grow_radius);
        self.rebuild_tiles(dirty)
    }

    fn rebuild_tiles(&mut self, dirty: Vec<usize>) -> Vec<usize> {
        for &t in &dirty {
            let layer_lz4 = std::mem::take(&mut self.tiles[t].layer_lz4);
            self.bump_salt(t);
            self.tiles[t] = self.build_tile_from_lz4(t, layer_lz4);
        }
        self.relink_dirty_tiles(&dirty);
        self.resolve_links_for(&dirty);
        self.version += 1;
        dirty
    }

    /// The cell rectangle `[x0, x1) × [z0, z1)` a world box covers, clamped.
    pub(in crate::nav::mesh) fn cells_of(&self, min: Vec3, max: Vec3) -> (i32, i32, i32, i32) {
        let cs = self.meta.params.cell_size;
        let o = self.meta.origin;
        let x0 = (((min.x - o.x) / cs).floor() as i32).clamp(0, self.meta.width as i32);
        let z0 = (((min.z - o.z) / cs).floor() as i32).clamp(0, self.meta.depth as i32);
        let x1 = (((max.x - o.x) / cs).ceil() as i32).clamp(0, self.meta.width as i32);
        let z1 = (((max.z - o.z) / cs).ceil() as i32).clamp(0, self.meta.depth as i32);
        (x0, z0, x1, z1)
    }
}
