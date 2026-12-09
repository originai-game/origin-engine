//! Multi-slot Smart Object affordance registry (`SmartObjectStore`).
//!
//! Shared by players, behavior-tree AI agents, and LLM-driven `og.mind` NPCs:
//! any world entity can advertise typed affordance slots (bench seat, forge anvil,
//! lever, cover node) with local offset/forward pose, tag gating, and timed claims.

use crate::tags::TagStore;
use og_core::Result;
use og_core::bytes::{ByteReader, ByteWriter};
use og_core::glam::Vec3;
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq)]
pub struct SmartSlot {
    pub offset: Vec3,
    pub forward: Vec3,
    pub required_tags: Vec<String>,
    pub blocked_tags: Vec<String>,
    /// Entity currently claiming this slot (0 = free).
    pub claimed_by: u64,
    /// Remaining ticks until claim auto-expires (0 = permanent until released).
    pub remaining_ticks: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SmartObject {
    /// Semantic affordance tag (e.g. `"Affordance.Bench"`, `"Affordance.Forge"`).
    pub tag: String,
    pub slots: Vec<SmartSlot>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SmartMatch {
    pub object: u64,
    pub slot: u32,
    pub distance: f32,
    pub world_position: Vec3,
    pub forward: Vec3,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SmartObjectStore {
    objects: BTreeMap<u64, SmartObject>,
}

impl SmartObjectStore {
    pub fn register(&mut self, entity: u64, object: SmartObject) {
        self.objects.insert(entity, object);
    }

    pub fn unregister(&mut self, entity: u64) -> bool {
        self.objects.remove(&entity).is_some()
    }

    pub fn get(&self, entity: u64) -> Option<&SmartObject> {
        self.objects.get(&entity)
    }

    /// Returns true if `entity` is registered with a smart object whose tag matches
    /// `tag` (hierarchical prefix) and has at least one slot free or claimed by `actor`
    /// satisfying `actor`'s gameplay tags.
    pub fn is_available_for(&self, entity: u64, actor: u64, tag: &str, tags: &TagStore) -> bool {
        let Some(obj) = self.objects.get(&entity) else {
            return false;
        };
        if !crate::tags::matches_prefix(&obj.tag, tag) {
            return false;
        }
        obj.slots.iter().any(|s| {
            (s.claimed_by == 0 || s.claimed_by == actor)
                && tags.has_all(actor, &s.required_tags)
                && !tags.has_any(actor, &s.blocked_tags)
        })
    }

    /// Claims a specific slot (`Some(idx)`) or the first free compatible slot (`None`)
    /// on `object` for `user`. Returns the claimed slot index on success.
    pub fn claim(
        &mut self,
        object: u64,
        user: u64,
        slot_idx: Option<u32>,
        duration_ticks: u32,
        tags: &TagStore,
    ) -> Option<u32> {
        if user == 0 {
            return None;
        }
        let obj = self.objects.get_mut(&object)?;
        let eligible = |s: &SmartSlot| {
            (s.claimed_by == 0 || s.claimed_by == user)
                && tags.has_all(user, &s.required_tags)
                && !tags.has_any(user, &s.blocked_tags)
        };
        let chosen = match slot_idx {
            Some(i) => {
                let s = obj.slots.get_mut(i as usize)?;
                if !eligible(s) {
                    return None;
                }
                i
            }
            None => obj.slots.iter().position(eligible)? as u32,
        };
        let s = &mut obj.slots[chosen as usize];
        s.claimed_by = user;
        s.remaining_ticks = duration_ticks;
        Some(chosen)
    }

    /// Releases any slot claimed by `user` on `object` (or on ALL objects when `object == 0`).
    pub fn release(&mut self, object: u64, user: u64) -> u32 {
        let mut released = 0u32;
        if object != 0 {
            if let Some(obj) = self.objects.get_mut(&object) {
                for s in &mut obj.slots {
                    if s.claimed_by == user {
                        s.claimed_by = 0;
                        s.remaining_ticks = 0;
                        released += 1;
                    }
                }
            }
            return released;
        }
        for obj in self.objects.values_mut() {
            for s in &mut obj.slots {
                if s.claimed_by == user {
                    s.claimed_by = 0;
                    s.remaining_ticks = 0;
                    released += 1;
                }
            }
        }
        released
    }

    /// Advances timed claims by 1 moving tick, releasing expired claims.
    pub fn tick(&mut self) {
        for obj in self.objects.values_mut() {
            for s in &mut obj.slots {
                if s.claimed_by != 0 && s.remaining_ticks > 0 {
                    s.remaining_ticks -= 1;
                    if s.remaining_ticks == 0 {
                        s.claimed_by = 0;
                    }
                }
            }
        }
    }

    /// Finds all available matching smart-object slots within `radius` of `center`,
    /// sorted by `(distance, object, slot)`.
    pub fn find_available(
        &self,
        center: Vec3,
        radius: f32,
        tag_prefix: &str,
        user: u64,
        tags: &TagStore,
        mut position_of: impl FnMut(u64) -> Option<Vec3>,
    ) -> Vec<SmartMatch> {
        let r2 = radius.max(0.0) * radius.max(0.0);
        let mut out = Vec::new();
        for (&entity, obj) in &self.objects {
            if !tag_prefix.is_empty() && !crate::tags::matches_prefix(&obj.tag, tag_prefix) {
                continue;
            }
            let Some(base_pos) = position_of(entity) else {
                continue;
            };
            for (i, s) in obj.slots.iter().enumerate() {
                if s.claimed_by != 0 && s.claimed_by != user {
                    continue;
                }
                if user != 0
                    && (!tags.has_all(user, &s.required_tags)
                        || tags.has_any(user, &s.blocked_tags))
                {
                    continue;
                }
                let wp = base_pos + s.offset;
                let d2 = wp.distance_squared(center);
                if d2 <= r2 {
                    out.push(SmartMatch {
                        object: entity,
                        slot: i as u32,
                        distance: d2.sqrt(),
                        world_position: wp,
                        forward: s.forward,
                    });
                }
            }
        }
        out.sort_by(|a, b| {
            a.distance
                .total_cmp(&b.distance)
                .then_with(|| a.object.cmp(&b.object))
                .then_with(|| a.slot.cmp(&b.slot))
        });
        out
    }

    pub fn is_empty(&self) -> bool {
        self.objects.is_empty()
    }

    pub fn encode(&self, w: &mut ByteWriter<'_>) {
        w.u32(self.objects.len() as u32);
        for (&entity, obj) in &self.objects {
            w.u64(entity);
            encode_obj(obj, w);
        }
    }

    pub fn decode(r: &mut ByteReader<'_>) -> Result<Self> {
        let mut objects = BTreeMap::new();
        for _ in 0..r.u32()? {
            let entity = r.u64()?;
            objects.insert(entity, decode_obj(r)?);
        }
        Ok(Self { objects })
    }

    pub fn extract_entity(&self, entity: u64) -> Option<Vec<u8>> {
        let obj = self.objects.get(&entity)?;
        let mut buf = Vec::new();
        let mut w = ByteWriter::new(&mut buf);
        encode_obj(obj, &mut w);
        Some(buf)
    }

    pub fn restore_entity(&mut self, entity: u64, bytes: &[u8]) -> Result<()> {
        let mut r = ByteReader::new(bytes, "og.play smart object entity");
        let obj = decode_obj(&mut r)?;
        r.finish()?;
        self.objects.insert(entity, obj);
        Ok(())
    }
}

fn encode_obj(obj: &SmartObject, w: &mut ByteWriter<'_>) {
    w.str(&obj.tag);
    w.u32(obj.slots.len() as u32);
    for s in &obj.slots {
        w.vec3(s.offset);
        w.vec3(s.forward);
        w.u32(s.required_tags.len() as u32);
        for t in &s.required_tags {
            w.str(t);
        }
        w.u32(s.blocked_tags.len() as u32);
        for t in &s.blocked_tags {
            w.str(t);
        }
        w.u64(s.claimed_by);
        w.u32(s.remaining_ticks);
    }
}

fn decode_obj(r: &mut ByteReader<'_>) -> Result<SmartObject> {
    let tag = r.string()?;
    let n = r.u32()?;
    let mut slots = Vec::with_capacity(n.min(64) as usize);
    for _ in 0..n {
        let offset = r.vec3()?;
        let forward = r.vec3()?;
        let rn = r.u32()?;
        let mut required_tags = Vec::with_capacity(rn.min(32) as usize);
        for _ in 0..rn {
            required_tags.push(r.string()?);
        }
        let bn = r.u32()?;
        let mut blocked_tags = Vec::with_capacity(bn.min(32) as usize);
        for _ in 0..bn {
            blocked_tags.push(r.string()?);
        }
        let claimed_by = r.u64()?;
        let remaining_ticks = r.u32()?;
        slots.push(SmartSlot {
            offset,
            forward,
            required_tags,
            blocked_tags,
            claimed_by,
            remaining_ticks,
        });
    }
    Ok(SmartObject { tag, slots })
}
