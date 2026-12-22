//! The edit log, its streaming, and its place in saves and checkpoints.

use super::*;
use og_core::bytes::{ByteReader, ByteWriter};

/// One logged change to a terrain, as a save holds it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum TerrainEditOp {
    /// og.terrain.edit's brush, with the terrain's pose as it was.
    Brush(TerrainBrush),
    /// og.terrain.stamp's patch under the stamp's id; `None`: the stamp
    /// was taken back (og.terrain.unstamp), and its id stays taken.
    Stamp {
        id: u32,
        patch: Option<stamp::Patch>,
    },
    /// og.terrain.setHoles' map, a byte per cell.
    SetHoles(Arc<[u8]>),
}

impl TerrainEditOp {
    /// Its stamp's id, if it is a stamp's (or a removed one's).
    pub(super) fn stamp_id(&self) -> Option<u32> {
        match self {
            Self::Stamp { id, .. } => Some(*id),
            _ => None,
        }
    }

    /// Little-endian, a tag then the fields in order; floats by their bits,
    /// so a replay reads the numbers the edit was made with.
    fn write(&self, w: &mut ByteWriter<'_>) {
        match self {
            Self::Brush(b) => {
                w.u8(0);
                w.u8(b.mode as u8);
                w.vec3(b.origin);
                w.quat(b.quaternion);
                w.vec3(b.scale);
                w.vec3(b.center);
                w.f32(b.radius);
                w.f32(b.strength);
                w.f32(b.falloff);
                w.u32(b.layer);
            }
            Self::Stamp { id, patch } => {
                w.u8(1);
                w.u32(*id);
                let Some(p) = patch else {
                    w.u8(0);
                    return;
                };
                w.u8(if p.hole { 2 } else { 1 });
                for v in p.rect {
                    w.u32(v);
                }
                w.length(p.values.len());
                for v in &p.values {
                    if p.hole {
                        w.u8(u8::from(*v == 1.0));
                    } else {
                        w.f32(*v);
                    }
                }
            }
            Self::SetHoles(holes) => {
                w.u8(2);
                w.sized(holes);
            }
        }
    }

    fn read(r: &mut ByteReader<'_>) -> og_core::Result<Self> {
        Ok(match r.u8()? {
            0 => {
                let mode = r.u8()? as usize;
                let mode = *crate::host::wire::TerrainBrushMode::ALL
                    .get(mode)
                    .ok_or_else(|| r.error(format!("brush mode {mode}")))?;
                Self::Brush(TerrainBrush {
                    mode,
                    origin: r.vec3()?,
                    quaternion: r.quat()?,
                    scale: r.vec3()?,
                    center: r.vec3()?,
                    radius: r.f32()?,
                    strength: r.f32()?,
                    falloff: r.f32()?,
                    layer: r.u32()?,
                })
            }
            1 => {
                let id = r.u32()?;
                let hole = match r.u8()? {
                    0 => return Ok(Self::Stamp { id, patch: None }),
                    1 => false,
                    2 => true,
                    k => return Err(r.error(format!("stamp kind {k}"))),
                };
                let rect = [r.u32()?, r.u32()?, r.u32()?, r.u32()?];
                let n = r.count(if hole { 1 } else { 4 })?;
                if n as u64 != u64::from(rect[2]) * u64::from(rect[3]) {
                    return Err(r.error(format!(
                        "a stamp of {} x {} points holds {n}",
                        rect[2], rect[3]
                    )));
                }
                let mut values = Vec::with_capacity(n);
                for _ in 0..n {
                    values.push(if hole { f32::from(r.u8()?) } else { r.f32()? });
                }
                Self::Stamp {
                    id,
                    patch: Some(stamp::Patch { hole, rect, values }),
                }
            }
            2 => Self::SetHoles(Arc::from(r.sized()?)),
            tag => return Err(r.error(format!("edit tag {tag}"))),
        })
    }
}

/// The edits made since the world began, in order, each with the asset id
/// of its terrain. `replay`: a restore changed them, and the terrains must
/// be rebuilt from their cook.
#[derive(Default)]
pub(crate) struct EditLog {
    pub edits: Vec<(String, TerrainEditOp)>,
    pub replay: bool,
}

impl EditLog {
    fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        let mut w = ByteWriter::new(&mut out);
        w.length(self.edits.len());
        for (id, op) in &self.edits {
            w.str(id);
            op.write(&mut w);
        }
        out
    }

    fn decode(bytes: &[u8]) -> og_core::Result<Vec<(String, TerrainEditOp)>> {
        let mut r = ByteReader::new(bytes, "the terrain edit log");
        // An edit is at least its terrain's id's length and its tag.
        let n = r.count(5)?;
        let mut edits = Vec::with_capacity(n);
        for _ in 0..n {
            let id = r.string()?;
            edits.push((id, TerrainEditOp::read(&mut r)?));
        }
        r.finish()?;
        Ok(edits)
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
        let edits = decoded
            .and_then(|d| d.downcast::<Vec<(String, TerrainEditOp)>>().ok())
            .map(|b| *b)
            .unwrap_or_default();
        let mut log = self.0.lock().expect("the edit log");
        log.edits = edits;
        log.replay = true;
    }

    /// Edits by terrain asset id: no entity id.
    fn form(&self, bytes: &[u8]) -> og_core::Result<og_core::block_form::BlockForm> {
        self.decode(bytes)?;
        Ok(og_core::block_form::BlockForm::Global)
    }

    /// Each logged brush carries its terrain's pose with its centre, as
    /// they were when it was applied: a replay applies it where it was in
    /// the terrain, whatever the world's zero is now. Left as logged, so a
    /// replay after a shift touches the same samples, bit for bit.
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

/// Removing a stamp only invalidates its own terrain. On restore, include
/// terrains whose edits disappeared from the log. Publish no intermediate
/// fields: sharing their arrays would force a copy on every following brush.
pub(super) fn replay(
    eng: &Engine,
    only: Option<usize>,
    region: Option<(Vec2, Vec2)>,
) -> Result<(), String> {
    let mut fields = Vec::new();
    {
        let shared = log_of(eng);
        let log = shared.lock().expect("the edit log");
        let mut rs = eng.render.borrow_mut();
        let mut work = BTreeMap::<usize, Vec<&TerrainEditOp>>::new();
        for (i, t) in rs.terrain.loaded.iter() {
            if t.edited && only.is_none_or(|k| k == i) {
                work.entry(i).or_default();
            }
        }
        for (id, op) in &log.edits {
            let Some(&i) = rs.terrain.by_id.get(id) else {
                continue;
            };
            if only.is_none_or(|k| k == i)
                && !matches!(op, TerrainEditOp::Stamp { patch: None, .. })
            {
                work.entry(i).or_default().push(op);
            }
        }
        for (i, ops) in work {
            let t = &mut rs.terrain.loaded[i];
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
            for op in ops {
                apply_op(t, op)?;
            }
            t.generation = next_generation();
            let render = t.render;
            if t.collision {
                fields.push((i, t.field.clone().expect("collision field")));
            }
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
            let RenderState { scene, terrain, .. } = &mut *rs;
            terrain.streamer.edited(i, scene.terrain_tiles(render));
        }
    }
    for (i, field) in fields {
        if let Some((lo, hi)) = region {
            edit_heightfield(eng, GEOMETRY_BASE + i as u64, &field, lo, hi)?;
        } else {
            set_heightfield(eng, GEOMETRY_BASE + i as u64, &field)?;
        }
    }
    Ok(())
}

/// The streamed terrains' presentation state, for a presentation
/// checkpoint: the streamer's and the tiles the renderer holds of each.
#[derive(Clone, Default)]
pub(crate) struct TerrainCheckpoint {
    stream: crate::bind::terrain_stream::StreamCheckpoint,
    held: Vec<(
        og_render::TerrainHandle,
        og_core::IdMap<u32, std::sync::Arc<og_render::TerrainTile>>,
    )>,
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
    }
}

pub(crate) fn restore(rs: &mut RenderState, c: &TerrainCheckpoint) {
    rs.terrain.streamer.restore(&c.stream);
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
    use crate::host::wire::TerrainBrushMode;
    use glam::{Quat, Vec3};

    /// What a save holds of the log is what a restore replays: every kind of
    /// edit comes back with the bits it was made with (a carve's NaN, the
    /// points its mesh does not cover, among them).
    #[test]
    fn the_log_a_save_holds_is_the_log_it_was_made_from() {
        let edits = vec![
            (
                "base/terrain/island".to_string(),
                TerrainEditOp::Brush(TerrainBrush {
                    mode: TerrainBrushMode::Flatten,
                    origin: Vec3::new(1.5, -0.0, 3.25),
                    quaternion: Quat::from_xyzw(0.0, 0.0, 0.0, 0.0),
                    scale: Vec3::new(1.0, 2.0, 1.0),
                    center: Vec3::new(0.1, 0.2, 0.3),
                    radius: 4.0,
                    strength: 0.5,
                    falloff: 0.25,
                    layer: 3,
                }),
            ),
            (
                "og.terrain.create#1".to_string(),
                TerrainEditOp::Stamp {
                    id: 7,
                    patch: Some(stamp::Patch {
                        hole: false,
                        rect: [2, 3, 2, 2],
                        values: vec![1.0, f32::NAN, -2.5, 0.0],
                    }),
                },
            ),
            (
                "og.terrain.create#1".to_string(),
                TerrainEditOp::Stamp {
                    id: 8,
                    patch: Some(stamp::Patch {
                        hole: true,
                        rect: [0, 0, 3, 1],
                        values: vec![1.0, 0.0, 1.0],
                    }),
                },
            ),
            (
                "og.terrain.create#1".to_string(),
                TerrainEditOp::Stamp { id: 7, patch: None },
            ),
            (
                "og.terrain.create#1".to_string(),
                TerrainEditOp::SetHoles(Arc::from(vec![0u8, 1, 0, 255])),
            ),
        ];
        let log = EditLog {
            edits,
            replay: false,
        };
        let bytes = log.encode();
        let back = EditLog {
            edits: EditLog::decode(&bytes).unwrap(),
            replay: false,
        };
        // Compared by their bytes: a NaN is not equal to itself.
        assert_eq!(back.encode(), bytes);
        assert_eq!(back.edits.len(), 5);
        assert_eq!(back.edits[3].1.stamp_id(), Some(7));
        // A log cut short, or with bytes after it, is refused whole.
        assert!(EditLog::decode(&bytes[..bytes.len() - 1]).is_err());
        let mut longer = bytes.clone();
        longer.push(0);
        assert!(EditLog::decode(&longer).is_err());
    }
}
