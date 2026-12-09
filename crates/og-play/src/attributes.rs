//! Compact per-entity attribute & modifier store (`AttributeStore`).
//!
//! Stores named attributes `(base, min, max, current)` and sourced/timed
//! modifiers (`Add`, `Percent`, `Multiply`, `Override`) without entity caps.
//! Evaluation order is deterministic:
//!   1. `Override` (if any present: largest value wins, bypassing Add/Percent/Multiply)
//!   2. `base` + sum of `Add` (sorted ascending)
//!   3. `× (1 + sum of Percent)` (sorted ascending)
//!   4. `× (1 + m)` for each `Multiply` (sorted ascending)
//!   5. Clamped to `[min, max]` when `min <= max`.

use og_core::bytes::{ByteReader, ByteWriter};
use og_core::{Error, ErrorKind, Result};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum AttrModifierOp {
    Add = 0,
    Percent = 1,
    Multiply = 2,
    Override = 3,
}

impl AttrModifierOp {
    pub fn from_u8(v: u8) -> Result<Self> {
        match v {
            0 => Ok(Self::Add),
            1 => Ok(Self::Percent),
            2 => Ok(Self::Multiply),
            3 => Ok(Self::Override),
            _ => Err(Error::new(
                ErrorKind::Parse,
                format!("og-play: invalid attribute modifier op {v}"),
            )),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct AttrModifier {
    /// Caller-supplied source identifier (e.g. equipment entity, status id, buff key).
    pub source: u64,
    pub op: AttrModifierOp,
    pub amount: f32,
    /// Remaining moving ticks; `0` means permanent until explicitly removed.
    pub remaining_ticks: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Attribute {
    pub base: f32,
    pub min: f32,
    pub max: f32,
    /// Current pool value (e.g. stamina/mana/health); clamped to `[min, computed]`.
    pub current: f32,
    pub modifiers: Vec<AttrModifier>,
}

impl Attribute {
    pub fn new(base: f32, min: f32, max: f32, current: f32) -> Self {
        let mut a = Self {
            base,
            min,
            max,
            current,
            modifiers: Vec::new(),
        };
        a.clamp_current();
        a
    }

    /// Computes the effective maximum / modified attribute value deterministically.
    pub fn value(&self) -> f32 {
        let mut override_val: Option<f32> = None;
        let mut adds = Vec::new();
        let mut percents = Vec::new();
        let mut mults = Vec::new();
        for m in &self.modifiers {
            match m.op {
                AttrModifierOp::Override => {
                    override_val = Some(match override_val {
                        Some(prev) => prev.max(m.amount),
                        None => m.amount,
                    });
                }
                AttrModifierOp::Add => adds.push(m.amount),
                AttrModifierOp::Percent => percents.push(m.amount),
                AttrModifierOp::Multiply => mults.push(m.amount),
            }
        }
        let mut v = if let Some(ov) = override_val {
            ov
        } else {
            adds.sort_by(f32::total_cmp);
            percents.sort_by(f32::total_cmp);
            mults.sort_by(f32::total_cmp);
            let mut acc = self.base;
            for x in adds {
                acc += x;
            }
            let mut pct = 0.0f32;
            for x in percents {
                pct += x;
            }
            acc *= 1.0 + pct;
            for x in mults {
                acc *= 1.0 + x;
            }
            acc
        };
        if self.min <= self.max {
            v = v.clamp(self.min, self.max);
        }
        v
    }

    pub fn clamp_current(&mut self) {
        let ceiling = self.value();
        let floor = if self.min <= self.max {
            self.min
        } else {
            f32::NEG_INFINITY
        };
        self.current = self.current.clamp(floor, ceiling.max(floor));
    }
}

/// Per-entity named attributes, deterministic across hosts.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AttributeStore {
    by_entity: BTreeMap<u64, BTreeMap<String, Attribute>>,
}

impl AttributeStore {
    pub fn define(&mut self, entity: u64, name: &str, base: f32, min: f32, max: f32) {
        if name.is_empty() {
            return;
        }
        let map = self.by_entity.entry(entity).or_default();
        map.insert(name.to_owned(), Attribute::new(base, min, max, base));
    }

    pub fn get(&self, entity: u64, name: &str) -> Option<&Attribute> {
        self.by_entity.get(&entity)?.get(name)
    }

    pub fn value(&self, entity: u64, name: &str) -> Option<f32> {
        self.get(entity, name).map(Attribute::value)
    }

    pub fn current(&self, entity: u64, name: &str) -> Option<f32> {
        self.get(entity, name).map(|a| a.current)
    }

    pub fn base(&self, entity: u64, name: &str) -> Option<f32> {
        self.get(entity, name).map(|a| a.base)
    }

    pub fn entity_values(&self, entity: u64) -> Vec<(String, f32)> {
        self.by_entity
            .get(&entity)
            .map(|m| m.iter().map(|(k, a)| (k.clone(), a.value())).collect())
            .unwrap_or_default()
    }

    pub fn set_base(&mut self, entity: u64, name: &str, base: f32) -> bool {
        let Some(attr) = self
            .by_entity
            .get_mut(&entity)
            .and_then(|m| m.get_mut(name))
        else {
            return false;
        };
        attr.base = base;
        attr.clamp_current();
        true
    }

    /// Spends `cost` from `current` pool if `current >= cost`. Returns true on success.
    pub fn spend(&mut self, entity: u64, name: &str, cost: f32) -> bool {
        if cost < 0.0 || !cost.is_finite() {
            return false;
        }
        let Some(attr) = self
            .by_entity
            .get_mut(&entity)
            .and_then(|m| m.get_mut(name))
        else {
            return false;
        };
        if attr.current + 1e-6 < cost {
            return false;
        }
        attr.current = (attr.current - cost).max(if attr.min <= attr.max { attr.min } else { 0.0 });
        true
    }

    /// Restores `amount` to `current` pool, clamped to the computed effective value.
    /// Returns the actual delta restored.
    pub fn restore_pool(&mut self, entity: u64, name: &str, amount: f32) -> f32 {
        if amount <= 0.0 || !amount.is_finite() {
            return 0.0;
        }
        let Some(attr) = self
            .by_entity
            .get_mut(&entity)
            .and_then(|m| m.get_mut(name))
        else {
            return 0.0;
        };
        let before = attr.current;
        attr.current += amount;
        attr.clamp_current();
        (attr.current - before).max(0.0)
    }

    /// Adds (or replaces same `(source, op)`) a modifier on `(entity, name)`.
    pub fn add_modifier(
        &mut self,
        entity: u64,
        name: &str,
        source: u64,
        op: AttrModifierOp,
        amount: f32,
        duration_ticks: u32,
    ) -> bool {
        let Some(attr) = self
            .by_entity
            .get_mut(&entity)
            .and_then(|m| m.get_mut(name))
        else {
            return false;
        };
        if source != 0
            && let Some(existing) = attr
                .modifiers
                .iter_mut()
                .find(|m| m.source == source && m.op == op)
        {
            existing.amount = amount;
            existing.remaining_ticks = duration_ticks;
        } else {
            attr.modifiers.push(AttrModifier {
                source,
                op,
                amount,
                remaining_ticks: duration_ticks,
            });
        }
        attr.clamp_current();
        true
    }

    /// Removes all modifiers from `source` on `(entity, name)` (or across all attributes if `name` is empty).
    pub fn remove_modifier(&mut self, entity: u64, name: &str, source: u64) -> u32 {
        let Some(map) = self.by_entity.get_mut(&entity) else {
            return 0;
        };
        let mut removed = 0u32;
        for (attr_name, attr) in map.iter_mut() {
            if !name.is_empty() && attr_name != name {
                continue;
            }
            let before = attr.modifiers.len();
            attr.modifiers.retain(|m| m.source != source);
            let diff = before - attr.modifiers.len();
            if diff > 0 {
                removed += diff as u32;
                attr.clamp_current();
            }
        }
        removed
    }

    /// Advances timed modifiers by 1 moving tick, expiring any that reach 0.
    pub fn tick(&mut self) {
        for map in self.by_entity.values_mut() {
            for attr in map.values_mut() {
                let mut changed = false;
                attr.modifiers.retain_mut(|m| {
                    if m.remaining_ticks == 0 {
                        return true;
                    }
                    m.remaining_ticks -= 1;
                    if m.remaining_ticks == 0 {
                        changed = true;
                        false
                    } else {
                        true
                    }
                });
                if changed {
                    attr.clamp_current();
                }
            }
        }
    }

    pub fn clear_entity(&mut self, entity: u64) {
        self.by_entity.remove(&entity);
    }

    pub fn is_empty(&self) -> bool {
        self.by_entity.is_empty()
    }

    pub fn encode(&self, w: &mut ByteWriter<'_>) {
        w.u32(self.by_entity.len() as u32);
        for (&entity, map) in &self.by_entity {
            w.u64(entity);
            encode_entity_map(map, w);
        }
    }

    pub fn decode(r: &mut ByteReader<'_>) -> Result<Self> {
        let mut by_entity = BTreeMap::new();
        for _ in 0..r.u32()? {
            let entity = r.u64()?;
            let map = decode_entity_map(r)?;
            if !map.is_empty() {
                by_entity.insert(entity, map);
            }
        }
        Ok(Self { by_entity })
    }

    pub fn extract_entity(&self, entity: u64) -> Option<Vec<u8>> {
        let map = self.by_entity.get(&entity)?;
        if map.is_empty() {
            return None;
        }
        let mut buf = Vec::new();
        let mut w = ByteWriter::new(&mut buf);
        encode_entity_map(map, &mut w);
        Some(buf)
    }

    pub fn restore_entity(&mut self, entity: u64, bytes: &[u8]) -> Result<()> {
        let mut r = ByteReader::new(bytes, "og.play attributes entity");
        let map = decode_entity_map(&mut r)?;
        r.finish()?;
        if !map.is_empty() {
            self.by_entity.insert(entity, map);
        }
        Ok(())
    }
}

fn encode_entity_map(map: &BTreeMap<String, Attribute>, w: &mut ByteWriter<'_>) {
    w.u32(map.len() as u32);
    for (name, a) in map {
        w.str(name);
        w.f32(a.base);
        w.f32(a.min);
        w.f32(a.max);
        w.f32(a.current);
        w.u32(a.modifiers.len() as u32);
        for m in &a.modifiers {
            w.u64(m.source);
            w.u8(m.op as u8);
            w.f32(m.amount);
            w.u32(m.remaining_ticks);
        }
    }
}

fn decode_entity_map(r: &mut ByteReader<'_>) -> Result<BTreeMap<String, Attribute>> {
    let mut map = BTreeMap::new();
    for _ in 0..r.u32()? {
        let name = r.string()?;
        let base = r.f32()?;
        let min = r.f32()?;
        let max = r.f32()?;
        let current = r.f32()?;
        let n = r.u32()?;
        let mut modifiers = Vec::with_capacity(n.min(256) as usize);
        for _ in 0..n {
            modifiers.push(AttrModifier {
                source: r.u64()?,
                op: AttrModifierOp::from_u8(r.u8()?)?,
                amount: r.f32()?,
                remaining_ticks: r.u32()?,
            });
        }
        map.insert(
            name,
            Attribute {
                base,
                min,
                max,
                current,
                modifiers,
            },
        );
    }
    Ok(map)
}
