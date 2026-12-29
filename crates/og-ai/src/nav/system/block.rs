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
    areas: BTreeMap<u64, Vec<(u32, Shape, u8)>>,
    links: BTreeMap<u64, Vec<(u32, Link)>>,
    versions: BTreeMap<u64, u64>,
    origin: Vec3,
    rows_down: Vec<u64>,
    plan_cursor: u32,
    tile_salts: BTreeMap<u64, Vec<u16>>,
    laid: BTreeMap<u64, u64>,
    sliced: IdMap<u64, (u64, SlicedPathQuery)>,
}

/// The edit count each grid or navmesh had when its newest path was planned.
fn path_versions<'a>(paths: impl Iterator<Item = &'a PathState>) -> BTreeMap<u64, u64> {
    let mut out = BTreeMap::new();
    for p in paths {
        let v = out.entry(p.nav).or_insert(p.version);
        *v = (*v).max(p.version);
    }
    out
}

fn put_traverse(w: &mut ByteWriter<'_>, t: &Traverse) {
    w.u32(t.link);
    w.u8(t.kind as u8);
    w.vec3(t.from);
    w.vec3(t.to);
    w.f32(t.elapsed);
    w.f32(t.duration);
    w.u8(u8::from(t.game)
        | (u8::from(t.finished) << 1)
        | (u8::from(t.reverse) << 2)
        | (u8::from(t.cancelled) << 3));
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
                w.u32(p.links.len() as u32);
                for l in &p.links {
                    w.u32(l.corner);
                    w.u32(l.link);
                    w.u8(u8::from(l.reverse));
                }
                match &p.traverse {
                    Some(t) => {
                        w.u8(1 | u8::from(p.doors) << 1);
                        put_traverse(&mut w, t);
                    }
                    None => w.u8(u8::from(p.doors) << 1),
                }
                w.u32(p.stuck_ticks);
                w.vec3(p.last_progress_pos);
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
            for (h, g) in &grids {
                w.u64(**h);
                w.bool(g.rows_down);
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
            for (h, m) in &meshes {
                w.u64(**h);
                let obs: Vec<(u32, &Shape)> = m.obstacles().collect();
                w.u32(obs.len() as u32);
                for (id, shape) in obs {
                    w.u32(id);
                    put_shape(&mut w, shape);
                }
                let areas: Vec<(u32, &(Shape, u8))> = m.areas().collect();
                w.u32(areas.len() as u32);
                for (id, (shape, area)) in areas {
                    w.u32(id);
                    w.u8(*area);
                    put_shape(&mut w, shape);
                }
                let laid = m.laid();
                w.u8(u8::from(m.links_moved()) | u8::from(laid.is_some()) << 1);
                if let Some(v) = laid {
                    w.u64(v);
                }
                if m.links_moved() {
                    let list: Vec<(u32, &Link)> = m.links().collect();
                    w.u32(list.len() as u32);
                    for (id, l) in list {
                        w.u32(id);
                        l.write(w.out());
                    }
                }
                if m.tile_salts.iter().any(|&s| s != 1) {
                    w.u32(m.tile_salts.len() as u32);
                    for &s in &m.tile_salts {
                        w.u16(s);
                    }
                } else {
                    w.u32(0);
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
            // Before the first plan there is no path to recover the edit count from.
            let planned = path_versions(st.paths.values());
            let versions: Vec<(u64, u64)> = navs
                .entries
                .iter()
                .filter_map(|(h, n)| {
                    let v = match n {
                        Nav::Grid(g) => g.version(),
                        Nav::Mesh(m) => m.version(),
                        Nav::Flow { .. } => return None,
                    };
                    (planned.get(h) != Some(&v)).then_some((*h, v))
                })
                .collect();
            w.u32(versions.len() as u32);
            for (h, v) in versions {
                w.u64(h);
                w.u64(v);
            }
            w.vec3(st.origin);
            w.u32(st.plan_cursor);
            w.u32(st.sliced.len() as u32);
            for (&k, (h, q)) in &st.sliced {
                w.u64(k);
                w.u64(*h);
                q.write(&mut w);
            }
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
            let next = r.u32()?;
            let target = r.vec3()?;
            let nav = r.u64()?;
            let version = r.u64()?;
            let age = r.u32()?;
            let poly = r.u64()?;
            let status = r.u32()?;
            let mut path_links = Vec::new();
            for _ in 0..r.u32()? {
                path_links.push(PathLink {
                    corner: r.u32()?,
                    link: r.u32()?,
                    reverse: r.take(1)?[0] != 0,
                });
            }
            let flags = r.take(1)?[0];
            let traverse = match flags & 1 {
                0 => None,
                _ => Some(get_traverse(&mut r)?),
            };
            let stuck_ticks = r.u32()?;
            let last_progress_pos = r.vec3()?;
            let p = PathState {
                corners,
                next,
                target,
                nav,
                version,
                doors: flags & 2 != 0,
                age,
                poly,
                status,
                links: path_links,
                traverse,
                stuck_ticks,
                last_progress_pos,
            };
            paths.insert(k, p);
        }
        let mut grids = Vec::new();
        let mut rows_down = Vec::new();
        for _ in 0..r.u32()? {
            let h = r.u64()?;
            if r.bool()? {
                rows_down.push(h);
            }
            let n = r.u32()? as usize;
            grids.push((h, r.take(n)?.to_vec()));
        }
        let mut obstacles = Vec::new();
        let mut areas = BTreeMap::new();
        let mut links = BTreeMap::new();
        let mut tile_salts = BTreeMap::new();
        let mut laid = BTreeMap::new();
        for _ in 0..r.u32()? {
            let h = r.u64()?;
            let mut list = Vec::new();
            for _ in 0..r.u32()? {
                list.push((r.u32()?, get_shape(&mut r)?));
            }
            obstacles.push((h, list));
            let mut area_list = Vec::new();
            for _ in 0..r.u32()? {
                let id = r.u32()?;
                let area = r.take(1)?[0];
                area_list.push((id, get_shape(&mut r)?, area));
            }
            if !area_list.is_empty() {
                areas.insert(h, area_list);
            }
            let flags = r.take(1)?[0];
            if flags & 2 != 0 {
                laid.insert(h, r.u64()?);
            }
            if flags & 1 != 0 {
                let mut link_list = Vec::new();
                for _ in 0..r.u32()? {
                    let id = r.u32()?;
                    let l = r.parse(Link::read).ok_or_else(|| {
                        Error::new(
                            ErrorKind::Invalid,
                            "the og.nav state block's links are cut short",
                        )
                    })?;
                    link_list.push((id, l));
                }
                links.insert(h, link_list);
            }
            let n_salts = r.u32()? as usize;
            if n_salts > 0 {
                let mut salts = Vec::with_capacity(n_salts.min(65536));
                for _ in 0..n_salts {
                    salts.push(r.u16()?);
                }
                tile_salts.insert(h, salts);
            }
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
        let mut versions = BTreeMap::new();
        for _ in 0..r.u32()? {
            versions.insert(r.u64()?, r.u64()?);
        }
        let origin = r.vec3()?;
        let plan_cursor = r.u32()?;
        let mut sliced = IdMap::new();
        for _ in 0..r.u32()? {
            let k = r.u64()?;
            let h = r.u64()?;
            let q = SlicedPathQuery::read(&mut r)?;
            sliced.insert(k, (h, q));
        }
        Ok(Box::new(Saved {
            paths,
            grids,
            obstacles,
            flows,
            areas,
            links,
            versions,
            origin,
            rows_down,
            plan_cursor,
            tile_salts,
            laid,
            sliced,
        }))
    }

    fn apply(&mut self, decoded: Option<Box<dyn Any + Send>>) {
        lock(&self.0.navs).grounds_restored();
        let mut st = lock(&self.0.state);
        st.found.clear();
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
        let mut navs = lock(&self.0.navs);
        let mut saved_links = saved.links;
        for (h, n) in navs.entries.iter_mut() {
            if let Nav::Grid(g) = n {
                g.rows_down = saved.rows_down.contains(h);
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
                // A save names a mesh's salts only when one is past its
                // first: a mesh it does not name has every tile at 1, also
                // one rebuilt since the save was made.
                if let Some(salts) = saved.tile_salts.get(&h) {
                    m.restore_salts(salts);
                } else if m.tile_salts.iter().any(|&s| s != 1) {
                    m.restore_salts(&vec![1; m.tile_salts.len()]);
                }
                m.restore_links(saved_links.remove(&h));
            }
        }
        // Rebuilding the grids and meshes above counted edits of its own:
        // the saved counts keep every restored path current (or stale) as it was.
        for (h, v) in versions {
            match navs.get_mut(h) {
                Some(Nav::Grid(g)) => g.restore_version(v),
                Some(Nav::Mesh(m)) => m.restore_version(v, saved.laid.get(&h).copied()),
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
            // The origin is also a valid previous sample for a game-driven neighbour.
            p.last_progress_pos = s.moved(p.last_progress_pos);
        }
        st.origin = s.moved(st.origin);
    }

    /// One `path` record per agent (its corners, crossing and the nav
    /// handle it plans on, a registry handle and not an entity); the
    /// grids', navmeshes' and flow fields' edits and edit counts by what
    /// they name (a list of the entries so named, in the order made), and
    /// the nav origin, are global.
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
            let links: Vec<serde_json::Value> = p
                .links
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
                    .field("doors", Field::of(&p.doors))
                    .field("age", Field::of(&p.age))
                    .field("poly", Field::of(&p.poly))
                    .field("status", Field::of(&p.status))
                    .field("links", Field::of(&links))
                    .field(
                        "traverse",
                        Field::of(&p.traverse.as_ref().map(traverse_json)),
                    )
                    .field("stuckTicks", Field::of(&p.stuck_ticks)),
            );
        }
        // Entries by what they name; equal ones made twice in one list.
        let mut global: BTreeMap<String, Vec<serde_json::Value>> = BTreeMap::new();
        for (h, costs) in &saved.grids {
            let down = saved.rows_down.contains(h);
            global
                .entry(format!("grid {}", named(*h)))
                .or_default()
                .push(json!({ "costs": costs, "rowsDown": down }));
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
            global
                .entry(format!("navmesh {}", named(*h)))
                .or_default()
                .push(json!({ "obstacles": obstacles, "areas": areas, "links": links }));
        }
        for (h, targets) in &saved.flows {
            global
                .entry(format!("flow {}", named(*h)))
                .or_default()
                .push(json!(targets));
        }
        for (k, list) in global {
            out.global.push((k, Field::of(&list)));
        }
        let mut versions: BTreeMap<String, Vec<u64>> = BTreeMap::new();
        for (h, v) in &saved.versions {
            versions.entry(named(*h)).or_default().push(*v);
        }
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
                    cells: None,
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

    /// Doors opened and shut while one who opens doors is still planning
    /// neither start its search over nor part a restored world from the
    /// first; one who opens none starts over.
    #[test]
    fn a_sliced_plan_through_doors_outlives_their_opening_and_a_restore() {
        let make_world = |opens_doors: bool| -> (World, NavSystem, Entity) {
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
            let door = |x: f32, z: f32| crate::nav::Link {
                start: Vec3::new(x - 0.75, 0.0, z),
                end: Vec3::new(x + 0.75, 0.0, z),
                kind: LinkKind::Door,
                bidirectional: true,
                cost: 0.0,
                open: false,
                duration: 0.0,
                game: false,
                area: 0,
            };
            let mesh = NavMesh::build_flat(params, Vec3::ZERO, 32, 32, |x, z| {
                x == 12 || (x == 22 && z > 6)
            })
            .with_links(vec![(1, door(6.25, 14.25)), (2, door(6.25, 1.25))]);
            assert!(mesh.link_ends(1).is_some() && mesh.link_ends(2).is_some());
            let mut navs = Navs::default();
            let nav = navs.insert(Nav::Mesh(Box::new(mesh)));
            let desc = NavDesc {
                plane: Plane::Xz,
                raycast: None,
                cells: None,
                plans_per_tick: PLANS_PER_TICK,
            };
            let sys = install(&mut w, Arc::new(Mutex::new(navs)), desc).unwrap();
            crate::nav::enable_filters(&mut w).unwrap();
            lock(&sys.state).node_budget = 4;
            let agent = NavAgent {
                nav,
                target: Vec3::new(14.5, 0.0, 14.5),
                seeking: true,
                speed: 4.0,
                repath_ticks: 0,
                ..Default::default()
            };
            let at = Transform {
                position: Vec3::new(1.5, 0.0, 1.5),
                ..Default::default()
            };
            let filter = NavFilter {
                opens_doors,
                ..Default::default()
            };
            let e = w.spawn((at, agent, filter)).unwrap();
            (w, sys, e)
        };
        let flip = |sys: &NavSystem, tick: u32| {
            for n in lock(&sys.navs).entries.values_mut() {
                if let Nav::Mesh(m) = n {
                    m.set_link_open(1, tick % 2 == 0);
                }
            }
        };
        let expanded = |sys: &NavSystem| {
            let st = lock(&sys.state);
            st.sliced.values().next().map(|(_, q)| q.expanded)
        };

        let (mut w, sys, e) = make_world(true);
        for tick in 0..3 {
            flip(&sys, tick);
            w.step().unwrap();
        }
        assert_eq!(expanded(&sys), Some(12), "the search went on");
        let snap = w.snapshot();
        let (mut again, sys_again, _) = make_world(true);
        again.restore(&snap).unwrap();
        for tick in 3..200 {
            for (w, sys) in [(&mut w, &sys), (&mut again, &sys_again)] {
                flip(sys, tick);
                w.step().unwrap();
            }
            assert_eq!(w.world_hash(), again.world_hash(), "tick {tick}");
        }
        assert_eq!(w.get::<NavAgent>(e).unwrap().plans, 1);

        let (mut w, sys, _) = make_world(false);
        for tick in 0..3 {
            flip(&sys, tick);
            w.step().unwrap();
        }
        assert_eq!(expanded(&sys), Some(4), "the search started over");
    }

    /// A grid made again names what the first did, whatever was made
    /// before it: the form holds equal grids under one name, in the order
    /// made, so a restart that makes its grid again reads it by that name.
    #[test]
    fn equal_grids_made_twice_name_the_same() {
        let grid = || Nav::Grid(Grid::new(4, 4, 1.0, Vec2::ZERO));
        let mut navs = Navs::default();
        let (a, b) = (navs.insert(grid()), navs.insert(grid()));
        assert_eq!(navs.name(a), navs.name(b));
        let mut w = World::new(&WorldDesc {
            tick_rate: 60,
            seed: 7,
        })
        .unwrap();
        let sys = install(
            &mut w,
            Arc::new(Mutex::new(navs)),
            NavDesc {
                plane: Plane::Xz,
                raycast: None,
                cells: None,
                plans_per_tick: PLANS_PER_TICK,
            },
        )
        .unwrap();
        let block = NavBlock(sys);
        let mut bytes = Vec::new();
        block.save(&mut bytes).unwrap();
        let BlockForm::Entities(form) = block.form(&bytes).unwrap() else {
            panic!("og.nav's form is by entity");
        };
        let grids: Vec<&(String, og_core::block_form::Field)> = form
            .global
            .iter()
            .filter(|(k, _)| k.starts_with("grid "))
            .collect();
        assert_eq!(grids.len(), 1, "{:?}", form.global);
        let og_core::block_form::Field::Value(list) = &grids[0].1 else {
            panic!("a grid record is a value");
        };
        assert_eq!(list.as_array().map(Vec::len), Some(2));
    }
}
