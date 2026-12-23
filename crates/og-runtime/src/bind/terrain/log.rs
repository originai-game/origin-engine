//! The edit log, its streaming, and its place in saves and checkpoints.

use super::*;
use glam::DVec2;
use og_core::bytes::{ByteReader, ByteWriter};
use og_render::terrain_edit::Brush;

/// Whose edits: a terrain alone in its ground keeps them under its asset
/// id and they go with it; those of a ground the game named
/// (TerrainCreateDesc.ground) stay until og.terrain.clearEdits.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum GroundId {
    Terrain(String),
    Named(String),
}

fn write_rect(w: &mut ByteWriter<'_>, r: &Rect) {
    r.start.iter().for_each(|&v| w.i32(v));
    r.size.iter().for_each(|&v| w.u32(v));
}

fn read_rect(r: &mut ByteReader<'_>) -> og_core::Result<Rect> {
    Ok(Rect {
        start: [r.i32()?, r.i32()?],
        size: [r.u32()?, r.u32()?],
    })
}

/// Little-endian, a tag then the fields in order; floats by their bits, so
/// a replay reads the numbers the edit was made with.
fn write_edit(w: &mut ByteWriter<'_>, e: &Edit) {
    match e {
        Edit::Brush(b) => {
            w.u8(0);
            w.u8(b.mode as u8);
            w.f64(b.center.x);
            w.f64(b.center.y);
            for v in [b.height, b.radius, b.falloff, b.strength] {
                w.f32(v);
            }
            w.u32(b.layer as u32);
        }
        Edit::Stamp { hole, rect, values } => {
            w.u8(if *hole { 2 } else { 1 });
            write_rect(w, rect);
            w.length(values.len());
            for v in values.iter() {
                if *hole {
                    w.u8(u8::from(*v == 1.0));
                } else {
                    w.f32(*v);
                }
            }
        }
        Edit::Holes { rect, cells } => {
            w.u8(3);
            write_rect(w, rect);
            w.sized(cells);
        }
    }
}

fn read_edit(r: &mut ByteReader<'_>) -> og_core::Result<Edit> {
    let fits = |r: &ByteReader<'_>, rect: &Rect, n: usize| {
        let [w, h] = rect.size;
        if n as u64 == u64::from(w) * u64::from(h) {
            return Ok(());
        }
        Err(r.error(format!("an edit of {w} x {h} points holds {n}")))
    };
    Ok(match r.u8()? {
        0 => {
            let mode = u32::from(r.u8()?);
            if mode as usize >= crate::host::wire::TerrainBrushMode::ALL.len() {
                return Err(r.error(format!("brush mode {mode}")));
            }
            Edit::Brush(Brush {
                mode,
                center: DVec2::new(r.f64()?, r.f64()?),
                height: r.f32()?,
                radius: r.f32()?,
                falloff: r.f32()?,
                strength: r.f32()?,
                layer: r.u32()? as usize,
            })
        }
        kind @ (1 | 2) => {
            let hole = kind == 2;
            let rect = read_rect(r)?;
            let n = r.count(if hole { 1 } else { 4 })?;
            fits(r, &rect, n)?;
            let values = (0..n)
                .map(|_| if hole { r.u8().map(f32::from) } else { r.f32() })
                .collect::<og_core::Result<_>>()?;
            Edit::Stamp { hole, rect, values }
        }
        3 => {
            let rect = read_rect(r)?;
            let cells: Arc<[u8]> = Arc::from(r.sized()?);
            fits(r, &rect, cells.len())?;
            Edit::Holes { rect, cells }
        }
        tag => return Err(r.error(format!("edit tag {tag}"))),
    })
}

/// The edits made since the world began, by ground, numbered in the order
/// made over all of them. `replay`: a restore changed them, and the
/// terrains must be rebuilt from their cook.
#[derive(Default)]
pub(crate) struct EditLog {
    pub grounds: BTreeMap<GroundId, Edits>,
    /// The number the last edit was made under.
    pub last: u32,
    pub replay: bool,
}

impl EditLog {
    fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        let mut w = ByteWriter::new(&mut out);
        w.u32(self.last);
        w.length(self.grounds.len());
        for (id, edits) in &self.grounds {
            let (named, name) = match id {
                GroundId::Terrain(n) => (false, n),
                GroundId::Named(n) => (true, n),
            };
            w.bool(named);
            w.str(name);
            w.vec2(edits.cell);
            w.length(edits.layers);
            w.length(edits.iter().count());
            for (number, edit) in edits.iter() {
                w.u32(number);
                write_edit(&mut w, edit);
            }
        }
        out
    }

    fn decode(bytes: &[u8]) -> og_core::Result<EditLog> {
        let mut r = ByteReader::new(bytes, "the terrain edit log");
        let last = r.u32()?;
        let mut grounds = BTreeMap::new();
        // A ground is at least its flag, name's length, spacing, layers and
        // count.
        for _ in 0..r.count(21)? {
            let named = r.bool()?;
            let name = r.string()?;
            let mut edits = Edits::new(r.vec2()?, r.u32()? as usize);
            // An edit is at least its number and its tag.
            for _ in 0..r.count(5)? {
                let number = r.u32()?;
                edits.insert(number, read_edit(&mut r)?);
            }
            let id = if named {
                GroundId::Named(name)
            } else {
                GroundId::Terrain(name)
            };
            grounds.insert(id, edits);
        }
        r.finish()?;
        Ok(EditLog {
            grounds,
            last,
            replay: true,
        })
    }
}

pub(crate) type SharedLog = Arc<std::sync::Mutex<EditLog>>;

/// og.terrain on one engine: its edit log (its worlds' og.terrain blocks
/// share it).
#[derive(Default)]
pub(crate) struct ModuleState(SharedLog);

/// An engine's edit log.
pub(crate) fn log_of(eng: &Engine) -> SharedLog {
    eng.modules.terrain.0.clone()
}

/// The probe's `terrain_stream:<stream|resident>[:<MiB>]`: `resident`
/// decodes and shows every tile the view wants each frame, `stream` (the
/// default) streams them; the MiB are each terrain's tile budget on the GPU
/// (0 or none: its lod's).
pub(crate) fn set_streaming(engine_id: u32, args: &[String]) -> Result<(), String> {
    const USAGE: &str = "write terrain_stream:<stream|resident>[:<MiB>], such as terrain_stream:resident or terrain_stream:stream:4";
    let resident = match args.first().map(String::as_str) {
        Some("resident") => true,
        Some("stream") => false,
        _ => return Err(USAGE.into()),
    };
    let budget = match args.get(1).filter(|a| !a.is_empty()) {
        None => 0,
        Some(m) => match m.parse::<f64>() {
            Ok(mib) if mib.is_finite() && mib >= 0.0 => (mib * 1048576.0) as u64,
            _ => {
                return Err(format!(
                    "terrain_stream: '{m}' is not a number of MiB; {USAGE}"
                ));
            }
        },
    };
    let eng = engine(engine_id)?;
    let mut rs = eng
        .render
        .try_borrow_mut()
        .map_err(|_| "terrain_stream: the renderer is busy".to_string())?;
    rs.terrain.resident = resident;
    rs.terrain.budget = budget;
    Ok(())
}

/// The terrain streamer for `dump_stream`: its mode, the tile budget asked
/// for (0: each terrain's own), and its last frame's tiles.
pub(crate) fn stream_json(engine_id: u32) -> Value {
    let Ok(eng) = engine(engine_id) else {
        return Value::Null;
    };
    let Ok(rs) = eng.render.try_borrow() else {
        return Value::Null;
    };
    let t = &rs.terrain;
    let s = t.streamer.stats;
    json!({
        "mode": if t.resident { "resident" } else { "stream" },
        "budget": t.budget as f64,
        "terrains": t.loaded.iter().count(),
        // The whole fields held on the CPU (collision and edits), in bytes.
        "fieldBytes": t
            .loaded
            .iter()
            .filter_map(|(_, l)| l.field.as_ref())
            .map(|f| (f.heights.len() * 4 + f.holes.as_ref().map_or(0, |h| h.len())) as f64)
            .sum::<f64>(),
        // The level-0 tiles the edits in the log reach, over every terrain.
        "editedTiles": t.loaded.iter().map(|(_, l)| l.dirty_tiles.len()).sum::<usize>(),
        "resident": s.resident,
        "waiting": s.waiting,
        "inFlight": s.in_flight,
        "cached": s.cached,
        "cachedBytes": s.cached_bytes as f64,
        "decoded": s.decoded as f64,
        "handed": s.handed,
        "worstFrameMs": (s.worst_frame_ms * 1000.0).round() / 1000.0,
    })
}

/// The edit log as world state.
struct TerrainBlock(SharedLog);

impl og_ecs::StateBlock for TerrainBlock {
    fn scope(&self) -> og_core::StateScope {
        og_core::StateScope::Sim
    }

    fn save(&self, writer: &mut dyn std::io::Write) -> og_core::Result<()> {
        let buf = self.0.lock().expect("the edit log").encode();
        writer
            .write_all(&buf)
            .map_err(|e| og_core::Error::new(og_core::ErrorKind::Invalid, e.to_string()))
    }

    fn decode(&self, bytes: &[u8]) -> og_core::Result<Box<dyn std::any::Any + Send>> {
        Ok(Box::new(EditLog::decode(bytes)?))
    }

    fn apply(&mut self, decoded: Option<Box<dyn std::any::Any + Send>>) {
        *self.0.lock().expect("the edit log") = decoded
            .and_then(|d| d.downcast::<EditLog>().ok())
            .map_or_else(
                || EditLog {
                    replay: true,
                    ..EditLog::default()
                },
                |log| *log,
            );
    }

    /// Edits by ground: no entity id.
    fn form(&self, bytes: &[u8]) -> og_core::Result<og_core::block_form::BlockForm> {
        self.decode(bytes)?;
        Ok(og_core::block_form::BlockForm::Global)
    }

    /// Edits lie on their ground's own grid, which no shift of the world's
    /// zero moves.
    fn shift(&mut self, _: &og_ecs::Shift) {}
}

const TERRAIN_SYSTEM: &str = "og.terrain";

/// The og.terrain system (front: before physics steps) and the edit log's
/// state block.
pub(crate) fn mount(world: &mut World, mount: crate::engine::Mount<'_>) -> Result<(), String> {
    let (engine_id, log) = (mount.id, mount.modules.terrain.0.clone());
    world
        .add_state_block(TERRAIN_SYSTEM, Box::new(TerrainBlock(log)))
        .map_err(|e| e.reason().to_string())?;
    world
        .add_system(og_ecs::SystemDesc::new(TERRAIN_SYSTEM), move |_ctx| {
            if let Ok(eng) = engine(engine_id) {
                replay_if_restored(&eng)
                    .map_err(|e| og_core::Error::new(og_core::ErrorKind::Invalid, e))?;
            }
            Ok(())
        })
        .map_err(|e| e.reason().to_string())
}

/// After a restore: every terrain back as cooked, then the restored edits.
pub(crate) fn replay_if_restored(eng: &Engine) -> Result<(), String> {
    {
        let shared = log_of(eng);
        let mut log = shared.lock().expect("the edit log");
        if !log.replay {
            return Ok(());
        }
        log.replay = false;
    }
    replay(eng, None, None)
}

/// Builds terrains again from what they were made with and their ground's
/// edits: `only`, or after a restore every one that has edits or had them.
/// `region` is the rectangle of the ground that can have changed. Publishes
/// no intermediate fields: sharing their arrays would force a copy on every
/// following brush.
pub(super) fn replay(
    eng: &Engine,
    only: Option<&BTreeSet<usize>>,
    region: Option<Rect>,
) -> Result<(), String> {
    let mut fields = Vec::new();
    {
        let shared = log_of(eng);
        let log = shared.lock().expect("the edit log");
        let mut rs = eng.render.borrow_mut();
        let kept = only.is_none() && std::mem::take(&mut rs.terrain.traced);
        let work: Vec<usize> = rs
            .terrain
            .loaded
            .iter()
            .filter(|(i, t)| match only {
                Some(only) => only.contains(i),
                None => t.edited || !log.over(t).is_empty(),
            })
            .map(|(i, _)| i)
            .collect();
        for i in work {
            let t = &mut rs.terrain.loaded[i];
            let region = region.map(|r| t.local(&r));
            let place = region.map(|(lo, hi)| t.place(lo, hi));
            if t.edited {
                t.field = match &t.cooked {
                    Some(cooked) if t.collision => {
                        Some(cooked.height_field().map_err(|e| e.to_string())?)
                    }
                    Some(_) => None,
                    None => t.initial.clone(),
                };
                t.edited = false;
                t.dirty_tiles.clear();
            }
            for edit in log.over(t) {
                apply_edit(t, edit)?;
            }
            // Drawn from its cook again, none of its tiles is an edited one.
            let within = place.filter(|_| t.edited || t.cooked.is_none());
            t.generation = next_generation();
            let render = t.render;
            if t.collision {
                fields.push((i, t.field.clone().expect("collision field"), region));
            }
            let traced = rs.scene.traced_terrain(render).filter(|_| kept).cloned();
            let t = &rs.terrain.loaded[i];
            if !t.edited
                && let Some(cooked) = &t.cooked
            {
                let (layout, range) = (cooked.layout, cooked.range);
                rs.scene.set_terrain_stream(render, layout, range);
            } else {
                let field = t.field.clone().expect("resident field");
                if let Some((lo, hi)) = region {
                    rs.scene.edit_terrain(render, field, lo, hi);
                } else {
                    rs.scene.set_terrain(render, field);
                }
            }
            if let Some(traced) = traced {
                rs.scene.restore_traced(render, traced);
            }
            let RenderState { scene, terrain, .. } = &mut *rs;
            terrain
                .streamer
                .edited(i, scene.terrain_tiles(render), within);
        }
    }
    for (i, field, region) in fields {
        if let Some((lo, hi)) = region {
            edit_heightfield(eng, GEOMETRY_BASE + i as u64, &field, lo, hi)?;
        } else {
            set_heightfield(eng, GEOMETRY_BASE + i as u64, &field)?;
        }
    }
    Ok(())
}

impl EditLog {
    /// The edits of `t`'s ground that touch it, in the order made.
    pub(super) fn over(&self, t: &LoadedTerrain) -> Vec<&Edit> {
        self.grounds
            .get(&t.ground)
            .map_or_else(Vec::new, |e| e.over(t.rect()))
    }
}

/// `og.terrain.clearEdits`.
pub fn og_terrain_clear_edits(world: u32, ground: String) -> Result<(), String> {
    let eng = engine(world)?;
    if ground.is_empty() {
        return Err("og.terrain.clearEdits: name the ground (TerrainCreateDesc.ground); a terrain made without one loses its edits with og.terrain.destroy".into());
    }
    replay_if_restored(&eng)?;
    let id = GroundId::Named(ground);
    log_of(&eng)
        .lock()
        .expect("the edit log")
        .grounds
        .remove(&id);
    let edited = eng
        .render
        .borrow()
        .terrain
        .loaded
        .iter()
        .filter(|(_, t)| t.edited && t.ground == id)
        .map(|(i, _)| i)
        .collect();
    replay(&eng, Some(&edited), None)
}

/// The streamed terrains' presentation state, for a presentation
/// checkpoint: the streamer's, the tiles the renderer holds of each and what
/// the light traces them as.
#[derive(Clone, Default)]
pub(crate) struct TerrainCheckpoint {
    stream: crate::bind::terrain_stream::StreamCheckpoint,
    held: Vec<(
        og_render::TerrainHandle,
        og_core::IdMap<u32, std::sync::Arc<og_render::TerrainTile>>,
    )>,
    traced: Vec<(og_render::TerrainHandle, og_render::Traced)>,
}

pub(crate) fn checkpoint(rs: &RenderState) -> TerrainCheckpoint {
    TerrainCheckpoint {
        stream: rs.terrain.streamer.checkpoint(),
        held: rs
            .terrain
            .loaded
            .iter()
            .filter_map(|(_, t)| Some((t.render, rs.scene.terrain_tiles(t.render)?.clone())))
            .collect(),
        traced: (rs.terrain.loaded.iter())
            .filter_map(|(_, t)| Some((t.render, rs.scene.traced_terrain(t.render)?.clone())))
            .collect(),
    }
}

pub(crate) fn restore(rs: &mut RenderState, c: &TerrainCheckpoint) {
    rs.terrain.streamer.restore(&c.stream);
    for (handle, traced) in &c.traced {
        rs.scene.restore_traced(*handle, traced.clone());
    }
    rs.terrain.traced = true;
    for (handle, tiles) in &c.held {
        let now: Vec<u32> = rs
            .scene
            .terrain_tiles(*handle)
            .map(|t| t.keys().copied().collect())
            .unwrap_or_default();
        for t in now {
            if !tiles.contains_key(&t) {
                rs.scene.set_terrain_tile(*handle, t, None);
            }
        }
        for (&t, tile) in tiles.iter() {
            rs.scene.set_terrain_tile(*handle, t, Some(tile.clone()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a save holds of the log is what a restore replays: every kind of
    /// edit comes back with the bits it was made with (a carve's NaN, the
    /// points its mesh does not cover, among them).
    #[test]
    fn the_log_a_save_holds_is_the_log_it_was_made_from() {
        let rect = |x, z, w, h| Rect {
            start: [x, z],
            size: [w, h],
        };
        let brush = Brush {
            mode: 2,
            center: DVec2::new(-1.5, 3.25),
            height: -0.0,
            radius: 4.0,
            falloff: 0.25,
            strength: 0.5,
            layer: 3,
        };
        let mut island = Edits::new(Vec2::new(1.0, 2.0), 1);
        island.insert(1, Edit::Brush(brush));
        let mut valley = Edits::new(Vec2::splat(0.5), 4);
        for (number, hole, rect, values) in [
            (2, false, rect(-2, 3, 2, 2), vec![1.0, f32::NAN, -2.5, 0.0]),
            (5, true, rect(0, 0, 3, 1), vec![1.0, 0.0, 1.0]),
        ] {
            let values = values.into();
            valley.insert(number, Edit::Stamp { hole, rect, values });
        }
        let cells = Arc::from(vec![0u8, 1, 0, 255]);
        let rect = rect(-64, 7, 4, 1);
        valley.insert(6, Edit::Holes { rect, cells });
        let log = EditLog {
            grounds: [
                (GroundId::Terrain("base/terrain/island".into()), island),
                (GroundId::Named("valley".into()), valley),
            ]
            .into(),
            last: 7,
            replay: false,
        };
        let bytes = log.encode();
        let back = EditLog::decode(&bytes).unwrap();
        // Compared by their bytes: a NaN is not equal to itself.
        assert_eq!(back.encode(), bytes);
        assert_eq!(back.last, 7);
        // Found again by where they lie: the hole map alone is here.
        let valley = &back.grounds[&GroundId::Named("valley".into())];
        let there = Rect {
            start: [-64, 0],
            size: [9, 9],
        };
        assert!(matches!(valley.over(there)[..], [Edit::Holes { .. }]));
        // A log cut short, or with bytes after it, is refused whole.
        assert!(EditLog::decode(&bytes[..bytes.len() - 1]).is_err());
        let mut longer = bytes.clone();
        longer.push(0);
        assert!(EditLog::decode(&longer).is_err());
    }
}
