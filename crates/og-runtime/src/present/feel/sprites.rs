//! The og.sprite system and its state block.

use super::*;
use og_core::block_form::{self as bf, BlockForm, Field, Record};

/// How a sprite whose x and y axes are these is drawn: its rotation in its
/// plane and its flips (bit 0: x, 1: y), `flip` the ones it asks for. In the
/// world's xy plane one seen from behind shows its other side, mirrored; a
/// billboard has no other side, and only its roll turns it, whichever way its
/// parent faces. One along a direction has that in its facing.
pub(super) fn turned(
    x: Vec3,
    y: Vec3,
    z: Vec3,
    facing: og_render::SpriteFacing,
    flip: u8,
) -> (f32, u8) {
    if matches!(facing, og_render::SpriteFacing::Along(_)) {
        return (0.0, flip);
    }
    let plane = facing == og_render::SpriteFacing::None;
    let mirrored = if plane {
        x.x * y.y - x.y * y.x < 0.0
    } else {
        x.cross(y).dot(z) < 0.0
    };
    let x = if mirrored { -x } else { x };
    let rotation = if plane {
        og_core::math::atan2(x.y, x.x)
    } else {
        let (across, up) = (x.normalize_or_zero().y, y.normalize_or_zero().y);
        // Lying flat, it has no roll.
        if across.abs().max(up.abs()) < 1e-3 {
            0.0
        } else {
            og_core::math::atan2(across, up)
        }
    };
    (rotation, flip ^ u8::from(mirrored))
}

pub(super) fn sprite_system(
    ctx: &mut SystemContext<'_>,
    shared: &Mutex<FeelShared>,
    r: &Records,
) -> og_core::Result<()> {
    let tick = ctx.time().tick;
    let mut rows = Vec::new();
    for a in ctx.query(0)? {
        rows.extend_from_slice(a.entities());
    }
    let mut sh = lock(shared);
    let mut seen = BTreeSet::new();
    for e in rows {
        let key = e.to_bits();
        seen.insert(key);
        let row: record::Afterimage = r
            .afterimage
            .1
            .read(&ctx.get_bytes(e, r.afterimage.0)?)
            .map_err(invalid)?;
        let s: record::Sprite = r
            .sprite
            .1
            .read(&ctx.get_bytes(e, r.sprite.0)?)
            .map_err(invalid)?;
        let t: record::Transform = r
            .transform
            .1
            .read(&ctx.get_bytes(e, r.transform.0)?)
            .map_err(invalid)?;
        let count = row.count.min(16) as usize;
        let interval = u64::from(row.interval_ticks).max(1);
        let list = sh.ghosts.entry(key).or_default();
        // Ghosts older than the whole trail have faded out.
        let span = interval * count as u64;
        list.retain(|g| tick.saturating_sub(g.tick) < span.max(1));
        if row.active && tick.is_multiple_of(interval) && count > 0 {
            let (sheet, clip, frame) = if ctx.components_of(e)?.contains(&r.flipbook.0) {
                let fb: record::Flipbook = r
                    .flipbook
                    .1
                    .read(&ctx.get_bytes(e, r.flipbook.0)?)
                    .map_err(|e| Error::new(ErrorKind::Invalid, e))?;
                (fb.sheet, fb.clip, fb.frame)
            } else {
                (0, 0, 0)
            };
            let m = Mat3::from_quat(t.quaternion);
            let x = m.x_axis * t.scale.x;
            let (rotation, flip) = turned(
                x,
                m.y_axis * t.scale.y,
                m.z_axis * t.scale.z,
                draw::facing_named(Some(s.facing.as_str()), x),
                s.flip_x as u8 | (s.flip_y as u8) << 1,
            );
            list.insert(
                0,
                Ghost {
                    position: t.position,
                    rotation,
                    scale: Vec2::new(t.scale.x.abs(), t.scale.y.abs()),
                    sheet,
                    clip,
                    frame,
                    flip,
                    tick,
                },
            );
            list.truncate(count);
        }
    }
    sh.ghosts.retain(|k, v| seen.contains(k) && !v.is_empty());
    Ok(())
}

pub(super) struct SpriteBlock(pub(super) Arc<Mutex<FeelShared>>);

impl StateBlock for SpriteBlock {
    fn scope(&self) -> og_core::StateScope {
        og_core::StateScope::Sim
    }

    fn save(&self, writer: &mut dyn std::io::Write) -> og_core::Result<()> {
        let mut buf = Vec::new();
        let write_into = |out: &mut Vec<u8>| {
            let sh = lock(&self.0);
            let u32_ = |out: &mut Vec<u8>, v: u32| out.extend_from_slice(&v.to_le_bytes());
            let f32_ = |out: &mut Vec<u8>, v: f32| out.extend_from_slice(&v.to_le_bytes());
            u32_(out, sh.ghosts.len() as u32);
            for (k, list) in &sh.ghosts {
                out.extend_from_slice(&k.to_le_bytes());
                u32_(out, list.len() as u32);
                for g in list {
                    for x in g.position.to_array() {
                        f32_(out, x);
                    }
                    f32_(out, g.rotation);
                    f32_(out, g.scale.x);
                    f32_(out, g.scale.y);
                    out.extend_from_slice(&g.sheet.to_le_bytes());
                    u32_(out, g.clip);
                    u32_(out, g.frame);
                    u32_(out, u32::from(g.flip));
                    out.extend_from_slice(&g.tick.to_le_bytes());
                }
            }
            for map in [&sh.squash, &sh.flash] {
                u32_(out, map.len() as u32);
                for (k, v) in map {
                    out.extend_from_slice(&k.to_le_bytes());
                    out.extend_from_slice(&v.to_le_bytes());
                }
            }
        };
        write_into(&mut buf);
        writer
            .write_all(&buf)
            .map_err(|e| og_core::Error::new(og_core::ErrorKind::Invalid, e.to_string()))
    }

    fn decode(&self, bytes: &[u8]) -> og_core::Result<Box<dyn Any + Send>> {
        let mut r = Reader::new(bytes, "og.sprite state block");
        let mut sh = FeelShared::default();
        let v3r = |r: &mut Reader<'_>| -> og_core::Result<Vec3> {
            Ok(Vec3::new(r.f32()?, r.f32()?, r.f32()?))
        };
        for _ in 0..r.u32()? {
            let k = r.u64()?;
            let mut list = Vec::new();
            for _ in 0..r.u32()? {
                list.push(Ghost {
                    position: v3r(&mut r)?,
                    rotation: r.f32()?,
                    scale: Vec2::new(r.f32()?, r.f32()?),
                    sheet: r.u64()?,
                    clip: r.u32()?,
                    frame: r.u32()?,
                    flip: r.u32()? as u8,
                    tick: r.u64()?,
                });
            }
            sh.ghosts.insert(k, list);
        }
        for i in 0..2 {
            let mut map = IdMap::new();
            for _ in 0..r.u32()? {
                map.insert(r.u64()?, r.u64()?);
            }
            if i == 0 {
                sh.squash = map;
            } else {
                sh.flash = map;
            }
        }
        r.finish()?;
        Ok(Box::new(sh))
    }

    fn apply(&mut self, decoded: Option<Box<dyn Any + Send>>) {
        let mut sh = lock(&self.0);
        *sh = decoded
            .map(|d| *d.downcast::<FeelShared>().expect("decoded by SpriteBlock"))
            .unwrap_or_default();
    }

    /// Per entity: its afterimages (`ghost`, by index, newest first) and
    /// whether a squash or a flash tween of its is live (the tween's
    /// handle is og.tween's own number: left out).
    fn form(&self, bytes: &[u8]) -> og_core::Result<BlockForm> {
        let sh = *self
            .decode(bytes)?
            .downcast::<FeelShared>()
            .expect("decoded by SpriteBlock");
        let mut out = bf::Records::default();
        for (&e, list) in &sh.ghosts {
            for (i, g) in list.iter().enumerate() {
                out.entities.push(
                    Record::new(e, "ghost")
                        .key(Field::of(&i))
                        .field("position", Field::of(&g.position.to_array()))
                        .field("rotation", Field::of(&g.rotation))
                        .field("scale", Field::of(&g.scale.to_array()))
                        .field("sheet", Field::of(&g.sheet))
                        .field("clip", Field::of(&g.clip))
                        .field("frame", Field::of(&g.frame))
                        .field("flip", Field::of(&g.flip))
                        .field("tick", Field::of(&g.tick)),
                );
            }
        }
        for (kind, map) in [("squash", &sh.squash), ("flash", &sh.flash)] {
            for (&e, _) in map {
                out.entities.push(Record::new(e, kind));
            }
        }
        Ok(BlockForm::Entities(out))
    }

    /// Afterimages are at places in the world.
    fn shift(&mut self, s: &og_ecs::Shift) {
        let mut sh = lock(&self.0);
        for list in sh.ghosts.values_mut() {
            for g in list {
                g.position = s.moved(g.position);
            }
        }
    }
}
