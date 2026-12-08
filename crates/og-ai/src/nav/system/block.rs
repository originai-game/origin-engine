use super::*;
use og_core::block_form::BlockForm;
use og_core::bytes::{ByteReader, ByteWriter};

/// What a snapshot holds: the paths, and the registry's edits.
#[derive(Debug)]
struct Saved {
    paths: IdMap<u64, PathState>,
    grids: Vec<(u64, Vec<u8>)>,
    obstacles: Vec<(u64, Vec<(u32, Shape)>)>,
    flows: Vec<(u64, Vec<(u32, u32)>)>,
    /// The trailer's (G2-4): per navmesh, its run-time areas, and its
    /// links where they moved from the built ones.
    areas: BTreeMap<u64, Vec<(u32, Shape, u8)>>,
    links: BTreeMap<u64, Vec<(u32, Link)>>,
    /// Per agent, the links its path crosses and the one it is crossing.
    crossing: IdMap<u64, (Vec<PathLink>, Option<Traverse>)>,
    /// Per grid or navmesh whose edit count its paths do not give.
    versions: BTreeMap<u64, u64>,
    /// [`State::origin`] (the trailer's, when not zero).
    origin: Vec3,
    /// The grids whose rows game code counts down from the top
    /// ([`Grid::rows_down`]); `None` when the save holds no such list (no
    /// grid counted down, or it was written before grids could): each
    /// grid then keeps the way it was made.
    rows_down: Option<Vec<u64>>,
    /// Round-robin planning cursor.
    plan_cursor: u32,
    /// Per navmesh whose tile salts moved from the initial `1`: its salt vector.
    tile_salts: BTreeMap<u64, Vec<u16>>,
    /// Active time-sliced navmesh A* queries per agent.
    sliced: IdMap<u64, (u64, SlicedPathQuery)>,
    /// Per agent stuck progress tracker (`stuck_ticks`, `last_progress_pos`).
    stuck: IdMap<u64, (u32, Vec3)>,
}

/// The edit count each grid or navmesh had when its newest path was
/// planned: what a restore sets it back to, and what the trailer need not
/// hold. A nav no path was planned on is left out (nothing saved reads its
/// count).
fn path_versions<'a>(paths: impl Iterator<Item = &'a PathState>) -> BTreeMap<u64, u64> {
    let mut out = BTreeMap::new();
    for p in paths {
        let v = out.entry(p.nav).or_insert(p.version);
        *v = (*v).max(p.version);
    }
    out
}

/// The `og.nav` trailer's tags (`og_ecs::trailer`): what a world using no
/// G2-4 feature never writes, so its block is byte for byte as before.
mod tag {
    /// Per navmesh whose links moved from the built ones: its links.
    pub const LINKS: u16 = 1;
    /// Per navmesh: its obstacles that are not boxes, and its run-time areas.
    pub const SHAPES: u16 = 2;
    /// Per agent whose path crosses a link: those links, and its crossing.
    pub const CROSSING: u16 = 3;
    /// Per grid or navmesh edited after its newest path was planned: its
    /// edit count, which a restore cannot otherwise rebuild.
    pub const VERSIONS: u16 = 4;
    /// The world's nav origin (R12), when og.WorldOrigin has moved it.
    pub const ORIGIN: u16 = 5;
    /// The grids whose rows game code counts down from the top (a grid
    /// made over a tilemap), when there is one.
    pub const ROWS_DOWN: u16 = 6;
    /// Round-robin planning cursor (`State::plan_cursor`), when non-zero.
    pub const PLAN_CURSOR: u16 = 7;
    /// Per navmesh whose tile salts moved from 1: its salt vector.
    pub const TILE_SALTS: u16 = 8;
    /// Active time-sliced navmesh A* queries (`State::sliced`), when non-empty.
    pub const SLICED_QUERIES: u16 = 9;
    /// Per-agent stuck progress tracker (`stuck_ticks`, `last_progress_pos`).
    pub const STUCK: u16 = 10;
}

fn put_traverse(w: &mut ByteWriter<'_>, t: &Traverse) {
    w.u32(t.link);
    w.u8(t.kind as u8);
    w.vec3(t.from);
    w.vec3(t.to);
    w.f32(t.elapsed);
    w.f32(t.duration);
    w.u8(
        u8::from(t.game)
            | (u8::from(t.finished) << 1)
            | (u8::from(t.reverse) << 2)
            | (u8::from(t.cancelled) << 3),
    );
    w.u32(t.corner);
    w.u64(t.land);
}

fn get_traverse(r: &mut ByteReader<'_>) -> Result<Traverse> {
    let link = r.u32()?;
    let kind = LinkKind::from_index(r.take(1)?[0] as u32);
    let (from, to) = (r.vec3()?, r.vec3()?);
    let (elapsed, duration) = (r.f32()?, r.f32()?);
    let flags = r.take(1)?[0];
    Ok(Traverse {
        link,
        kind,
        from,
        to,
        elapsed,
        duration,
        game: flags & 1 != 0,
        finished: flags & 2 != 0,
        reverse: flags & 4 != 0,
        cancelled: flags & 8 != 0,
        corner: r.u32()?,
        land: r.u64()?,
    })
}

fn put_shape(w: &mut ByteWriter<'_>, s: &Shape) {
    s.write(w.out());
}

fn get_shape(r: &mut ByteReader<'_>) -> Result<Shape> {
    r.parse(Shape::read).ok_or_else(|| {
        Error::new(
            ErrorKind::Invalid,
            "the og.nav state block holds a shape it cannot read",
        )
    })
}

fn v3(v: Vec3) -> [f32; 3] {
    v.to_array()
}

fn shape_json(s: &Shape) -> serde_json::Value {
    use serde_json::json;
    match s {
        Shape::Box { min, max } => json!({ "box": { "min": v3(*min), "max": v3(*max) } }),
        Shape::Oriented { center, half, yaw } => {
            json!({ "oriented": { "center": v3(*center), "half": v3(*half), "yaw": yaw } })
        }
        Shape::Cylinder {
            base,
            radius,
            height,
        } => json!({ "cylinder": { "base": v3(*base), "radius": radius, "height": height } }),
        Shape::Convex {
            points,
            bottom,
            top,
        } => {
            let points: Vec<[f32; 2]> = points.iter().map(|p| p.to_array()).collect();
            json!({ "convex": { "points": points, "bottom": bottom, "top": top } })
        }
    }
}

fn link_json(l: &Link) -> serde_json::Value {
    serde_json::json!({
        "start": v3(l.start), "end": v3(l.end), "kind": format!("{:?}", l.kind),
        "bidirectional": l.bidirectional, "cost": l.cost, "open": l.open,
        "duration": l.duration, "game": l.game, "area": l.area,
    })
}

fn traverse_json(t: &Traverse) -> serde_json::Value {
    serde_json::json!({
        "link": t.link, "kind": format!("{:?}", t.kind), "from": v3(t.from), "to": v3(t.to),
        "elapsed": t.elapsed, "duration": t.duration, "game": t.game, "finished": t.finished,
        "reverse": t.reverse, "cancelled": t.cancelled,
        "corner": t.corner, "land": t.land,
    })
}

impl StateBlock for NavBlock {
    fn scope(&self) -> og_core::StateScope {
        og_core::StateScope::Sim
    }

    fn save(&self, writer: &mut dyn std::io::Write) -> og_core::Result<()> {
        let mut buf = Vec::new();
        let write_into = |out: &mut Vec<u8>| {
            let st = lock(&self.0.state);
            let navs = lock(&self.0.navs);
            let mut w = ByteWriter::new(out);
            w.u32(st.paths.len() as u32);
            for (k, p) in &st.paths {
                w.u64(*k);
                w.u32(p.corners.len() as u32);
                for c in &p.corners {
                    w.vec3(*c);
                }
                w.u32(p.next);
                w.vec3(p.target);
                w.u64(p.nav);
                w.u64(p.version);
                w.u32(p.age);
                w.u64(p.poly);
                w.u32(p.status);
            }
            let grids: Vec<(&u64, &Grid)> = navs
                .entries
                .iter()
                .filter_map(|(h, n)| {
                    if let Nav::Grid(g) = n {
                        Some((h, g))
                    } else {
                        None
                    }
                })
                .collect();
            w.u32(grids.len() as u32);
            for (h, g) in grids {
                w.u64(*h);
                w.u32(g.costs().len() as u32);
                w.bytes(g.costs());
            }
            let meshes: Vec<(&u64, &NavMesh)> = navs
                .entries
                .iter()
                .filter_map(|(h, n)| {
                    if let Nav::Mesh(m) = n {
                        Some((h, m.as_ref()))
                    } else {
                        None
                    }
                })
                .collect();
            w.u32(meshes.len() as u32);
            // Boxes in the block's first form; other shapes, areas and moved
            // links in the trailer.
            let mut shapes = Vec::new();
            let mut shaped = 0u32;
            let mut links = Vec::new();
            let mut linked = 0u32;
            for (h, m) in &meshes {
                if m.links_moved() {
                    linked += 1;
                    let mut x = ByteWriter::new(&mut links);
                    x.u64(**h);
                    let list: Vec<(u32, &Link)> = m.links().collect();
                    x.u32(list.len() as u32);
                    for (id, l) in list {
                        x.u32(id);
                        l.write(x.out());
                    }
                }
                w.u64(**h);
                let boxes: Vec<(u32, Vec3, Vec3)> = m
                    .obstacles()
                    .filter_map(|(id, o)| match o {
                        Shape::Box { min, max } => Some((id, *min, *max)),
                        _ => None,
                    })
                    .collect();
                w.u32(boxes.len() as u32);
                for (id, min, max) in boxes {
                    w.u32(id);
                    w.vec3(min);
                    w.vec3(max);
                }
                let others: Vec<(u32, &Shape)> = m
                    .obstacles()
                    .filter(|(_, o)| !matches!(o, Shape::Box { .. }))
                    .collect();
                let areas: Vec<(u32, &(Shape, u8))> = m.areas().collect();
                if others.is_empty() && areas.is_empty() {
                    continue;
                }
                shaped += 1;
                let mut x = ByteWriter::new(&mut shapes);
                x.u64(**h);
                x.u32(others.len() as u32);
                for (id, o) in others {
                    x.u32(id);
                    put_shape(&mut x, o);
                }
                x.u32(areas.len() as u32);
                for (id, (shape, area)) in areas {
                    x.u32(id);
                    x.u8(*area);
                    put_shape(&mut x, shape);
                }
            }
            let flows: Vec<(&u64, &Vec<(u32, u32)>)> = navs
                .entries
                .iter()
                .filter_map(|(h, n)| {
                    if let Nav::Flow { targets, .. } = n {
                        Some((h, targets))
                    } else {
                        None
                    }
                })
                .collect();
            w.u32(flows.len() as u32);
            for (h, t) in flows {
                w.u64(*h);
                w.u32(t.len() as u32);
                for &(x, y) in t {
                    w.u32(x);
                    w.u32(y);
                }
            }
            let mut sections = Vec::new();
            if linked > 0 {
                let mut b = linked.to_le_bytes().to_vec();
                b.extend_from_slice(&links);
                sections.push((tag::LINKS, b));
            }
            if shaped > 0 {
                let mut b = shaped.to_le_bytes().to_vec();
                b.extend_from_slice(&shapes);
                sections.push((tag::SHAPES, b));
            }
            let crossing: Vec<(&u64, &PathState)> = st
                .paths
                .iter()
                .filter(|(_, p)| !p.links.is_empty() || p.traverse.is_some())
                .collect();
            if !crossing.is_empty() {
                let mut b = Vec::new();
                let mut x = ByteWriter::new(&mut b);
                x.u32(crossing.len() as u32);
                for (k, p) in crossing {
                    x.u64(*k);
                    x.u32(p.links.len() as u32);
                    for l in &p.links {
                        x.u32(l.corner);
                        x.u32(l.link);
                        x.u8(u8::from(l.reverse));
                    }
                    match &p.traverse {
                        Some(t) => {
                            x.u8(1);
                            put_traverse(&mut x, t);
                        }
                        None => x.u8(0),
                    }
                }
                sections.push((tag::CROSSING, b));
            }
            let planned = path_versions(st.paths.values());
            let stale: Vec<(u64, u64)> = navs
                .entries
                .iter()
                .filter_map(|(h, n)| {
                    let v = match n {
                        Nav::Grid(g) => g.version(),
                        Nav::Mesh(m) => m.version(),
                        Nav::Flow { .. } => return None,
                    };
                    planned.get(h).is_some_and(|&p| p != v).then_some((*h, v))
                })
                .collect();
            if !stale.is_empty() {
                let mut b = Vec::new();
                let mut x = ByteWriter::new(&mut b);
                x.u32(stale.len() as u32);
                for (h, v) in stale {
                    x.u64(h);
                    x.u64(v);
                }
                sections.push((tag::VERSIONS, b));
            }
            if st.origin != Vec3::ZERO {
                let mut b = Vec::new();
                ByteWriter::new(&mut b).vec3(st.origin);
                sections.push((tag::ORIGIN, b));
            }
            let down: Vec<u64> = navs
                .entries
                .iter()
                .filter_map(|(h, n)| matches!(n, Nav::Grid(g) if g.rows_down).then_some(*h))
                .collect();
            if !down.is_empty() {
                let mut b = Vec::new();
                let mut x = ByteWriter::new(&mut b);
                x.u32(down.len() as u32);
                for h in down {
                    x.u64(h);
                }
                sections.push((tag::ROWS_DOWN, b));
            }
            if st.plan_cursor != 0 {
                let mut b = Vec::new();
                ByteWriter::new(&mut b).u32(st.plan_cursor);
                sections.push((tag::PLAN_CURSOR, b));
            }
            let salted: Vec<(u64, &[u16])> = meshes
                .iter()
                .filter_map(|(h, m)| {
                    m.tile_salts
                        .iter()
                        .any(|&s| s != 1)
                        .then_some((**h, m.tile_salts.as_slice()))
                })
                .collect();
            if !salted.is_empty() {
                let mut b = Vec::new();
                let mut x = ByteWriter::new(&mut b);
                x.u32(salted.len() as u32);
                for (h, salts) in salted {
                    x.u64(h);
                    x.u32(salts.len() as u32);
                    for &s in salts {
                        x.u16(s);
                    }
                }
                sections.push((tag::TILE_SALTS, b));
            }
            if !st.sliced.is_empty() {
                let mut b = Vec::new();
                let mut x = ByteWriter::new(&mut b);
                x.u32(st.sliced.len() as u32);
                for (&k, (h, q)) in &st.sliced {
                    x.u64(k);
                    x.u64(*h);
                    q.write(&mut x);
                }
                sections.push((tag::SLICED_QUERIES, b));
            }
            let stuck: Vec<(&u64, &PathState)> = st
                .paths
                .iter()
                .filter(|(_, p)| p.stuck_ticks > 0 || p.last_progress_pos != Vec3::ZERO)
                .collect();
            if !stuck.is_empty() {
                let mut b = Vec::new();
                let mut x = ByteWriter::new(&mut b);
                x.u32(stuck.len() as u32);
                for (k, p) in stuck {
                    x.u64(*k);
                    x.u32(p.stuck_ticks);
                    x.vec3(p.last_progress_pos);
                }
                sections.push((tag::STUCK, b));
            }
            og_ecs::trailer::write(out, &sections);
        };
        write_into(&mut buf);
        writer
            .write_all(&buf)
            .map_err(|e| og_core::Error::new(og_core::ErrorKind::Invalid, e.to_string()))
    }

    fn decode(&self, bytes: &[u8]) -> Result<Box<dyn Any + Send>> {
        let mut r = ByteReader::new(bytes, "the og.nav state block");
        let mut paths = IdMap::new();
        for _ in 0..r.u32()? {
            let k = r.u64()?;
            let n = r.u32()? as usize;
            let mut corners = Vec::with_capacity(n.min(4096));
            for _ in 0..n {
                corners.push(r.vec3()?);
            }
            let p = PathState {
                corners,
                next: r.u32()?,
                target: r.vec3()?,
                nav: r.u64()?,
                version: r.u64()?,
                age: r.u32()?,
                poly: r.u64()?,
                status: r.u32()?,
                links: Vec::new(),
                traverse: None,
                stuck_ticks: 0,
                last_progress_pos: Vec3::ZERO,
            };
            paths.insert(k, p);
        }
        let mut grids = Vec::new();
        for _ in 0..r.u32()? {
            let h = r.u64()?;
            let n = r.u32()? as usize;
            grids.push((h, r.take(n)?.to_vec()));
        }
        let mut obstacles = Vec::new();
        for _ in 0..r.u32()? {
            let h = r.u64()?;
            let mut list = Vec::new();
            for _ in 0..r.u32()? {
                list.push((
                    r.u32()?,
                    Shape::Box {
                        min: r.vec3()?,
                        max: r.vec3()?,
                    },
                ));
            }
            obstacles.push((h, list));
        }
        let mut flows = Vec::new();
        for _ in 0..r.u32()? {
            let h = r.u64()?;
            let mut t = Vec::new();
            for _ in 0..r.u32()? {
                t.push((r.u32()?, r.u32()?));
            }
            flows.push((h, t));
        }
        let mut areas = BTreeMap::new();
        let mut links = BTreeMap::new();
        let mut crossing = IdMap::new();
        let mut versions = BTreeMap::new();
        let mut origin = Vec3::ZERO;
        let mut rows_down = None;
        let mut plan_cursor = 0u32;
        let mut tile_salts = BTreeMap::new();
        let mut sliced = IdMap::new();
        let mut stuck = IdMap::new();
        for (t, body) in og_ecs::trailer::read(SYSTEM_NAME, r.rest())? {
            let mut r = ByteReader::new(body, "the og.nav state block");
            if t == tag::ORIGIN {
                origin = r.vec3()?;
            }
            if t == tag::PLAN_CURSOR {
                plan_cursor = r.u32()?;
            }
            if t == tag::TILE_SALTS {
                for _ in 0..r.u32()? {
                    let h = r.u64()?;
                    let n = r.u32()? as usize;
                    let mut salts = Vec::with_capacity(n.min(65536));
                    for _ in 0..n {
                        salts.push(r.u16()?);
                    }
                    tile_salts.insert(h, salts);
                }
            }
            if t == tag::SLICED_QUERIES {
                for _ in 0..r.u32()? {
                    let k = r.u64()?;
                    let h = r.u64()?;
                    let q = SlicedPathQuery::read(&mut r)?;
                    sliced.insert(k, (h, q));
                }
            }
            if t == tag::STUCK {
                for _ in 0..r.u32()? {
                    let k = r.u64()?;
                    let ticks = r.u32()?;
                    let pos = r.vec3()?;
                    stuck.insert(k, (ticks, pos));
                }
            }
            if t == tag::ROWS_DOWN {
                let mut list = Vec::new();
                for _ in 0..r.u32()? {
                    list.push(r.u64()?);
                }
                rows_down = Some(list);
            }
            if t == tag::LINKS {
                for _ in 0..r.u32()? {
                    let h = r.u64()?;
                    let mut list = Vec::new();
                    for _ in 0..r.u32()? {
                        let id = r.u32()?;
                        let l = r.parse(Link::read).ok_or_else(|| {
                            Error::new(
                                ErrorKind::Invalid,
                                "the og.nav state block's links are cut short",
                            )
                        })?;
                        list.push((id, l));
                    }
                    links.insert(h, list);
                }
            }
            if t == tag::CROSSING {
                for _ in 0..r.u32()? {
                    let k = r.u64()?;
                    let mut list = Vec::new();
                    for _ in 0..r.u32()? {
                        list.push(PathLink {
                            corner: r.u32()?,
                            link: r.u32()?,
                            reverse: r.take(1)?[0] != 0,
                        });
                    }
                    let tr = match r.take(1)?[0] {
                        0 => None,
                        _ => Some(get_traverse(&mut r)?),
                    };
                    crossing.insert(k, (list, tr));
                }
            }
            if t == tag::VERSIONS {
                for _ in 0..r.u32()? {
                    versions.insert(r.u64()?, r.u64()?);
                }
            }
            if t == tag::SHAPES {
                for _ in 0..r.u32()? {
                    let h = r.u64()?;
                    let mut shapes = Vec::new();
                    for _ in 0..r.u32()? {
                        shapes.push((r.u32()?, get_shape(&mut r)?));
                    }
                    if let Some((_, list)) = obstacles.iter_mut().find(|(m, _)| *m == h) {
                        list.extend(shapes);
                        og_core::sort::sort_by_key(list, |(id, _)| *id);
                    }
                    let mut list = Vec::new();
                    for _ in 0..r.u32()? {
                        let id = r.u32()?;
                        let area = r.take(1)?[0];
                        list.push((id, get_shape(&mut r)?, area));
                    }
                    areas.insert(h, list);
                }
            }
        }
        Ok(Box::new(Saved {
            paths,
            grids,
            obstacles,
            flows,
            areas,
            links,
            crossing,
            versions,
            origin,
            rows_down,
            plan_cursor,
            tile_salts,
            sliced,
            stuck,
        }))
    }

    fn apply(&mut self, decoded: Option<Box<dyn Any + Send>>) {
        let mut st = lock(&self.0.state);
        let Some(saved) = decoded.and_then(|d| d.downcast::<Saved>().ok()) else {
            st.paths.clear();
            st.sliced.clear();
            st.origin = Vec3::ZERO;
            st.plan_cursor = 0;
            return;
        };
        st.origin = saved.origin;
        st.plan_cursor = saved.plan_cursor;
        let mut versions = path_versions(saved.paths.values());
        versions.extend(saved.versions);
        st.paths = saved.paths;
        st.sliced = saved.sliced;
        for (k, (links, traverse)) in saved.crossing {
            if let Some(p) = st.paths.get_mut(&k) {
                p.links = links;
                p.traverse = traverse;
            }
        }
        for (k, (stuck_ticks, last_progress_pos)) in saved.stuck {
            if let Some(p) = st.paths.get_mut(&k) {
                p.stuck_ticks = stuck_ticks;
                p.last_progress_pos = last_progress_pos;
            }
        }
        let mut navs = lock(&self.0.navs);
        let mut saved_links = saved.links;
        if let Some(down) = &saved.rows_down {
            for (h, n) in navs.entries.iter_mut() {
                if let Nav::Grid(g) = n {
                    g.rows_down = down.contains(h);
                }
            }
        }
        for (h, costs) in saved.grids {
            if let Some(Nav::Grid(g)) = navs.get_mut(h)
                && g.costs() != costs.as_slice()
                && costs.len() == g.costs().len()
            {
                for (i, &c) in costs.iter().enumerate() {
                    let (x, y) = (i as u32 % g.width, i as u32 / g.width);
                    g.set(x, y, c);
                }
            }
        }
        for (h, list) in saved.obstacles {
            if let Some(Nav::Mesh(m)) = navs.get_mut(h) {
                let want_obs: BTreeMap<u32, Shape> = list.into_iter().collect();
                let want_areas: BTreeMap<u32, (Shape, u8)> = saved
                    .areas
                    .get(&h)
                    .cloned()
                    .unwrap_or_default()
                    .into_iter()
                    .map(|(k, s, a)| (k, (s, a)))
                    .collect();
                m.apply_edits(want_obs, want_areas);
                if let Some(salts) = saved.tile_salts.get(&h) {
                    m.restore_salts(salts);
                }
                m.restore_links(saved_links.remove(&h));
            }
        }
        // Rebuilding the grids and meshes above counted edits of its own:
        // the saved counts keep every restored path current (or stale) as it was.
        for (h, v) in versions {
            match navs.get_mut(h) {
                Some(Nav::Grid(g)) => g.restore_version(v),
                Some(Nav::Mesh(m)) => m.restore_version(v),
                _ => {}
            }
        }
        for (h, targets) in saved.flows {
            let grid = match navs.get(h) {
                Some(Nav::Flow { grid, .. }) => *grid,
                _ => continue,
            };
            let Some(Nav::Grid(g)) = navs.get(grid).cloned() else {
                continue;
            };
            if let Some(Nav::Flow {
                targets: t, field, ..
            }) = navs.get_mut(h)
                && *t != targets
            {
                *field = FlowField::build(&g, &targets);
                *t = targets;
            }
        }
        navs.refresh_flows();
    }

    /// Every path's corners, target and crossing (agents are roots: their
    /// positions are in the world) and the nav origin the data is read at:
    /// the grids, navmeshes and flow fields stay as they are, in their
    /// frames ([`Navs::offset`]).
    fn shift(&mut self, s: &og_ecs::Shift) {
        let mut st = lock(&self.0.state);
        for p in st.paths.values_mut() {
            for c in &mut p.corners {
                *c = s.moved(*c);
            }
            p.target = s.moved(p.target);
            if let Some(t) = &mut p.traverse {
                t.from = s.moved(t.from);
                t.to = s.moved(t.to);
            }
            if p.stuck_ticks > 0 || p.last_progress_pos != Vec3::ZERO {
                p.last_progress_pos = s.moved(p.last_progress_pos);
            }
        }
        st.origin = s.moved(st.origin);
    }

    /// One `path` record per agent (its corners, crossing and the nav
    /// handle it plans on, a registry handle and not an entity); the
    /// grids', navmeshes' and flow fields' edits by handle, their edit
    /// counts and the nav origin are global.
    fn form(&self, bytes: &[u8]) -> Result<BlockForm> {
        use og_core::block_form::{Field, Record, Records};
        use serde_json::json;
        let saved = self
            .decode(bytes)?
            .downcast::<Saved>()
            .expect("decoded by NavBlock::decode");
        let mut out = Records::default();
        // A grid, navmesh or flow field by what it names, never its handle's number.
        let navs = lock(&self.0.navs);
        let named = |h: u64| navs.name(h).unwrap_or_else(|| format!("unknown {h:#x}"));
        for (k, p) in &saved.paths {
            let (links, traverse) = saved
                .crossing
                .get(k)
                .map_or((&p.links, &p.traverse), |(l, t)| (l, t));
            let links: Vec<serde_json::Value> = links
                .iter()
                .map(|l| json!({ "corner": l.corner, "link": l.link, "reverse": l.reverse }))
                .collect();
            let corners: Vec<[f32; 3]> = p.corners.iter().map(|c| v3(*c)).collect();
            out.entities.push(
                Record::new(*k, "path")
                    .field("corners", Field::of(&corners))
                    .field("next", Field::of(&p.next))
                    .field("target", Field::of(&v3(p.target)))
                    .field("nav", Field::of(&named(p.nav)))
                    .field("version", Field::of(&p.version))
                    .field("age", Field::of(&p.age))
                    .field("poly", Field::of(&p.poly))
                    .field("status", Field::of(&p.status))
                    .field("links", Field::of(&links))
                    .field("traverse", Field::of(&traverse.as_ref().map(traverse_json)))
                    .field(
                        "stuckTicks",
                        Field::of(&saved.stuck.get(k).map_or(p.stuck_ticks, |&(t, _)| t)),
                    ),
            );
        }
        for (h, costs) in &saved.grids {
            let down = saved.rows_down.as_ref().map(|d| d.contains(h));
            out.global.push((
                format!("grid {}", named(*h)),
                Field::of(&json!({ "costs": costs, "rowsDown": down })),
            ));
        }
        for (h, list) in &saved.obstacles {
            let obstacles: Vec<_> = list
                .iter()
                .map(|(id, s)| json!([id, shape_json(s)]))
                .collect();
            let areas: Vec<_> = saved
                .areas
                .get(h)
                .into_iter()
                .flatten()
                .map(|(id, s, a)| json!([id, a, shape_json(s)]))
                .collect();
            let links: Option<Vec<_>> = saved
                .links
                .get(h)
                .map(|l| l.iter().map(|(id, l)| json!([id, link_json(l)])).collect());
            out.global.push((
                format!("navmesh {}", named(*h)),
                Field::of(&json!({ "obstacles": obstacles, "areas": areas, "links": links })),
            ));
        }
        for (h, targets) in &saved.flows {
            out.global
                .push((format!("flow {}", named(*h)), Field::of(targets)));
        }
        let versions: BTreeMap<String, u64> = saved
            .versions
            .iter()
            .map(|(h, v)| (named(*h), *v))
            .collect();
        out.global
            .push(("versions".to_owned(), Field::of(&versions)));
        out.global
            .push(("origin".to_owned(), Field::of(&v3(saved.origin))));
        if !saved.sliced.is_empty() {
            out.global.push((
                "slicedQueries".to_owned(),
                Field::of(&(saved.sliced.len() as u32)),
            ));
        }
        Ok(BlockForm::Entities(out))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use og_ecs::WorldDesc;

    #[test]
    fn mid_slice_snapshot_restore_produces_bit_identical_world() {
        let make_world = || -> (World, NavSystem, Entity) {
            let mut w = World::new(&WorldDesc {
                tick_rate: 60,
                seed: 7,
            })
            .unwrap();
            let params = crate::nav::NavParams {
                tile_size: 8,
                cell_size: 0.5,
                agent_radius: 0.25,
                ..Default::default()
            };
            let mesh = NavMesh::build_flat(params, Vec3::ZERO, 32, 32, |x, z| {
                (x == 12 && z < 26) || (x == 22 && z > 6)
            });
            let mut navs = Navs::default();
            let h = navs.insert(Nav::Mesh(Box::new(mesh)));
            let sys = install(
                &mut w,
                Arc::new(Mutex::new(navs)),
                NavDesc {
                    plane: Plane::Xz,
                    raycast: None,
                    plans_per_tick: PLANS_PER_TICK,
                },
            )
            .unwrap();
            // Small per-tick node budget so the path spans multiple ticks.
            lock(&sys.state).node_budget = 4;
            let e = w
                .spawn((
                    Transform {
                        position: Vec3::new(1.5, 0.0, 1.5),
                        ..Default::default()
                    },
                    NavAgent {
                        nav: h,
                        target: Vec3::new(14.5, 0.0, 14.5),
                        seeking: true,
                        speed: 4.0,
                        repath_ticks: 0,
                        ..Default::default()
                    },
                ))
                .unwrap();
            (w, sys, e)
        };

        let (mut w_cont, sys_cont, e_cont) = make_world();
        // Step 1 tick: sliced query must be in progress!
        w_cont.step().unwrap();
        assert!(
            !lock(&sys_cont.state).sliced.is_empty(),
            "expected active sliced A* query after tick 1 with node_budget=4"
        );
        let snap = w_cont.snapshot();

        let (mut w_rest, _sys_rest, e_rest) = make_world();
        w_rest.restore(&snap).unwrap();

        for _ in 0..40 {
            w_cont.step().unwrap();
            w_rest.step().unwrap();
        }
        assert_eq!(w_cont.world_hash(), w_rest.world_hash());
        let p_cont = w_cont.get::<Transform>(e_cont).unwrap().position;
        let p_rest = w_rest.get::<Transform>(e_rest).unwrap().position;
        assert_eq!(p_cont, p_rest);
        assert!(
            p_cont.distance(Vec3::new(1.5, 0.0, 1.5)) > 0.5,
            "agent must finish sliced planning and move toward goal"
        );
    }
}
