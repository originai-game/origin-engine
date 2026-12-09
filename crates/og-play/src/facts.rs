//! Unified `WorldFacts` typed blackboard and Valve-style specificity
//! `ResponseRules` matcher shared across gameplay, `og.story`, `og.ai`, and `og.mind`.

use og_core::bytes::{ByteReader, ByteWriter};
use og_core::glam::Vec3;
use og_core::{Error, ErrorKind, Result};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq)]
pub enum FactValue {
    Bool(bool),
    Num(f64),
    Text(String),
    Entity(u64),
    Vec3(Vec3),
}

impl FactValue {
    pub fn as_num(&self) -> Option<f64> {
        match *self {
            FactValue::Num(n) => Some(n),
            FactValue::Bool(b) => Some(if b { 1.0 } else { 0.0 }),
            _ => None,
        }
    }

    pub fn encode(&self, w: &mut ByteWriter<'_>) {
        match self {
            FactValue::Bool(b) => {
                w.u8(0);
                w.bool(*b);
            }
            FactValue::Num(n) => {
                w.u8(1);
                w.f64(*n);
            }
            FactValue::Text(s) => {
                w.u8(2);
                w.str(s);
            }
            FactValue::Entity(e) => {
                w.u8(3);
                w.u64(*e);
            }
            FactValue::Vec3(v) => {
                w.u8(4);
                w.vec3(*v);
            }
        }
    }

    pub fn decode(r: &mut ByteReader<'_>) -> Result<Self> {
        Ok(match r.u8()? {
            0 => FactValue::Bool(r.bool()?),
            1 => FactValue::Num(r.f64()?),
            2 => FactValue::Text(r.string()?),
            3 => FactValue::Entity(r.u64()?),
            4 => FactValue::Vec3(r.vec3()?),
            tag => {
                return Err(Error::new(
                    ErrorKind::Parse,
                    format!("og-play: invalid fact value tag {tag}"),
                ));
            }
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum CriterionOp {
    Eq = 0,
    Neq = 1,
    Min = 2,
    Max = 3,
    Has = 4,
}

impl CriterionOp {
    pub fn from_u8(v: u8) -> Result<Self> {
        match v {
            0 => Ok(Self::Eq),
            1 => Ok(Self::Neq),
            2 => Ok(Self::Min),
            3 => Ok(Self::Max),
            4 => Ok(Self::Has),
            _ => Err(Error::new(
                ErrorKind::Parse,
                format!("og-play: invalid criterion op {v}"),
            )),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Criterion {
    pub key: String,
    pub op: CriterionOp,
    pub value: FactValue,
}

impl Criterion {
    pub fn matches(&self, facts: &WorldFacts, scope: u64) -> bool {
        let actual = facts.get_scoped(scope, &self.key);
        match self.op {
            CriterionOp::Has => actual.is_some(),
            CriterionOp::Eq => actual == Some(&self.value),
            CriterionOp::Neq => actual != Some(&self.value),
            CriterionOp::Min => {
                let (Some(a), Some(b)) = (actual.and_then(FactValue::as_num), self.value.as_num())
                else {
                    return false;
                };
                a >= b
            }
            CriterionOp::Max => {
                let (Some(a), Some(b)) = (actual.and_then(FactValue::as_num), self.value.as_num())
                else {
                    return false;
                };
                a <= b
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ResponseRule {
    pub id: String,
    pub concept: String,
    pub priority: i32,
    pub criteria: Vec<Criterion>,
    pub response: String,
}

/// Global (`scope == 0`) + per-entity (`scope == entity_bits`) typed facts + response rules.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WorldFacts {
    /// `(scope, key)` -> value (`scope == 0` is global).
    facts: BTreeMap<(u64, String), FactValue>,
    rules: Vec<ResponseRule>,
}

impl WorldFacts {
    pub fn set(&mut self, scope: u64, key: impl Into<String>, value: FactValue) {
        let key = key.into();
        if !key.is_empty() {
            self.facts.insert((scope, key), value);
        }
    }

    pub fn remove(&mut self, scope: u64, key: &str) -> bool {
        self.facts.remove(&(scope, key.to_owned())).is_some()
    }

    pub fn get(&self, scope: u64, key: &str) -> Option<&FactValue> {
        self.facts.get(&(scope, key.to_owned()))
    }

    /// Looks up `(scope, key)`, falling back to global `(0, key)` when `scope != 0`.
    pub fn get_scoped(&self, scope: u64, key: &str) -> Option<&FactValue> {
        if scope != 0
            && let Some(v) = self.facts.get(&(scope, key.to_owned()))
        {
            return Some(v);
        }
        self.facts.get(&(0, key.to_owned()))
    }

    /// Returns all visible facts for `scope` (global merged with entity overrides).
    pub fn iter_scoped(&self, scope: u64) -> BTreeMap<&str, &FactValue> {
        let mut out = BTreeMap::new();
        for ((s, k), v) in &self.facts {
            if *s == 0 {
                out.insert(k.as_str(), v);
            }
        }
        if scope != 0 {
            for ((s, k), v) in &self.facts {
                if *s == scope {
                    out.insert(k.as_str(), v);
                }
            }
        }
        out
    }

    pub fn add_rule(&mut self, rule: ResponseRule) {
        if let Some(existing) = self.rules.iter_mut().find(|r| r.id == rule.id) {
            *existing = rule;
        } else {
            self.rules.push(rule);
        }
    }

    /// Valve-style specificity matcher: returns the matching rule for `concept`
    /// with the most satisfied criteria (ties broken by highest `priority`, then insertion order).
    pub fn match_rule(&self, scope: u64, concept: &str) -> Option<&ResponseRule> {
        let mut best: Option<(usize, i32, &ResponseRule)> = None;
        for rule in &self.rules {
            if rule.concept != concept {
                continue;
            }
            if !rule.criteria.iter().all(|c| c.matches(self, scope)) {
                continue;
            }
            let spec = rule.criteria.len();
            let better = match best {
                None => true,
                Some((best_spec, best_prio, _)) => {
                    spec > best_spec || (spec == best_spec && rule.priority > best_prio)
                }
            };
            if better {
                best = Some((spec, rule.priority, rule));
            }
        }
        best.map(|(_, _, r)| r)
    }

    pub fn shift(&mut self, shift: impl Fn(Vec3) -> Vec3) {
        for v in self.facts.values_mut() {
            if let FactValue::Vec3(p) = v {
                *p = shift(*p);
            }
        }
    }

    pub fn is_empty(&self) -> bool {
        self.facts.is_empty() && self.rules.is_empty()
    }

    pub fn encode(&self, w: &mut ByteWriter<'_>) {
        w.u32(self.facts.len() as u32);
        for ((scope, key), val) in &self.facts {
            w.u64(*scope);
            w.str(key);
            val.encode(w);
        }
        w.u32(self.rules.len() as u32);
        for rule in &self.rules {
            w.str(&rule.id);
            w.str(&rule.concept);
            w.i32(rule.priority);
            w.u32(rule.criteria.len() as u32);
            for c in &rule.criteria {
                w.str(&c.key);
                w.u8(c.op as u8);
                c.value.encode(w);
            }
            w.str(&rule.response);
        }
    }

    pub fn decode(r: &mut ByteReader<'_>) -> Result<Self> {
        let mut facts = BTreeMap::new();
        for _ in 0..r.u32()? {
            let scope = r.u64()?;
            let key = r.string()?;
            let val = FactValue::decode(r)?;
            facts.insert((scope, key), val);
        }
        let rn = r.u32()?;
        let mut rules = Vec::with_capacity(rn.min(4096) as usize);
        for _ in 0..rn {
            let id = r.string()?;
            let concept = r.string()?;
            let priority = r.i32()?;
            let cn = r.u32()?;
            let mut criteria = Vec::with_capacity(cn.min(64) as usize);
            for _ in 0..cn {
                criteria.push(Criterion {
                    key: r.string()?,
                    op: CriterionOp::from_u8(r.u8()?)?,
                    value: FactValue::decode(r)?,
                });
            }
            let response = r.string()?;
            rules.push(ResponseRule {
                id,
                concept,
                priority,
                criteria,
                response,
            });
        }
        Ok(Self { facts, rules })
    }

    pub fn extract_entity(&self, entity: u64) -> Option<Vec<u8>> {
        if entity == 0 {
            return None;
        }
        let entries: Vec<(&str, &FactValue)> = self
            .facts
            .iter()
            .filter_map(|((scope, k), v)| (*scope == entity).then_some((k.as_str(), v)))
            .collect();
        if entries.is_empty() {
            return None;
        }
        let mut buf = Vec::new();
        let mut w = ByteWriter::new(&mut buf);
        w.u32(entries.len() as u32);
        for (k, v) in entries {
            w.str(k);
            v.encode(&mut w);
        }
        Some(buf)
    }

    pub fn restore_entity(&mut self, entity: u64, bytes: &[u8]) -> Result<()> {
        if entity == 0 {
            return Ok(());
        }
        let mut r = ByteReader::new(bytes, "og.play facts entity");
        for _ in 0..r.u32()? {
            let k = r.string()?;
            let v = FactValue::decode(&mut r)?;
            if !k.is_empty() {
                self.facts.insert((entity, k), v);
            }
        }
        r.finish()?;
        Ok(())
    }
}
