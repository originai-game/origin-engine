//! Shared running tween state and the `og.tween` [`StateBlock`] (snapshot,
//! restore, origin shift, and `BlockForm` inspection).

use crate::{GroupKind, Leaf, Node, Running, TweenVec, codec};
use og_core::{IdMap, Result};
use og_ecs::StateBlock;
use std::any::Any;
use std::sync::{Arc, Mutex, MutexGuard};

#[derive(Default, Clone, Debug, PartialEq)]
pub(crate) struct State {
    pub next: u64,
    pub running: IdMap<u64, Running>,
}

pub(crate) fn lock(m: &Mutex<State>) -> MutexGuard<'_, State> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

pub(crate) struct TweenState(pub(crate) Arc<Mutex<State>>);

impl StateBlock for TweenState {
    fn scope(&self) -> og_core::StateScope {
        og_core::StateScope::Sim
    }

    fn save(&self, writer: &mut dyn std::io::Write) -> og_core::Result<()> {
        let mut buf = Vec::new();
        let write_into = |out: &mut Vec<u8>| {
            codec::encode(&lock(&self.0), out);
        };
        write_into(&mut buf);
        writer
            .write_all(&buf)
            .map_err(|e| og_core::Error::new(og_core::ErrorKind::Invalid, e.to_string()))
    }

    fn decode(&self, bytes: &[u8]) -> Result<Box<dyn Any + Send>> {
        Ok(Box::new(codec::decode(bytes)?))
    }

    fn apply(&mut self, decoded: Option<Box<dyn Any + Send>>) {
        *lock(&self.0) = decoded
            .map(|d| {
                *d.downcast::<State>()
                    .expect("decoded by TweenState::decode")
            })
            .unwrap_or_default();
    }

    /// Every leaf that tweens a place in the world (a root's
    /// og.Transform.position, og.Camera.position) moves with it.
    fn shift(&mut self, s: &og_ecs::Shift) {
        for r in lock(&self.0).running.values_mut() {
            r.node.visit_leaves_mut(&mut |l| l.shift(s));
        }
    }

    /// One `tween` record per running tween, on the entity its first leaf
    /// targets, keyed by its place among that entity's tweens in handle
    /// order: how it runs, its node's fields (a leaf's own; a group's or a
    /// timeline's with every leaf in it) and every leaf's target entity in
    /// `targets`. The handles and the next one are og.tween's own count of
    /// the tweens the world started: left out.
    fn form(&self, bytes: &[u8]) -> Result<og_core::block_form::BlockForm> {
        use og_core::block_form::{BlockForm, Field, Record, Records};
        let state = codec::decode(bytes)?;
        let mut out = Records::default();
        let mut index: std::collections::BTreeMap<u64, u32> = Default::default();
        for r in state.running.values() {
            let entity = r.node.entity();
            let i = index.entry(entity).or_insert(0);
            let mut targets = Vec::new();
            r.node.visit_leaves(&mut |l| targets.push(l.target.entity));
            let mut rec = Record::new(entity, "tween")
                .key(Field::of(&*i))
                .field("unscaled", Field::of(&r.unscaled))
                .field("tag", Field::of(&r.tag));
            *i += 1;
            match &r.node {
                Node::Leaf(l) => {
                    rec = rec
                        .field("kind", Field::of(&"leaf"))
                        .field("target", Field::Entity(l.target.entity));
                    if let serde_json::Value::Object(m) = form::leaf(l) {
                        for (k, v) in m {
                            rec = rec.field(&k, Field::Value(v));
                        }
                    }
                }
                Node::Group(g) => {
                    let kind = match g.kind {
                        GroupKind::Sequence => "sequence",
                        GroupKind::Parallel => "parallel",
                    };
                    let children: Vec<_> = g.children.iter().map(form::leaf).collect();
                    rec = rec
                        .field("kind", Field::of(&kind))
                        .field("loops", Field::of(&g.loops))
                        .field("current", Field::of(&g.current))
                        .field("runs", Field::of(&g.runs))
                        .field("children", Field::of(&children))
                        .field("targets", Field::Entities(targets));
                }
                Node::Timeline(t) => {
                    rec = rec
                        .field("kind", Field::of(&"timeline"))
                        .field("timeline", Field::Value(form::timeline(t)))
                        .field("targets", Field::Entities(targets));
                }
            }
            out.entities.push(rec);
        }
        Ok(BlockForm::Entities(out))
    }
}

/// The tweens' fields as JSON for [`TweenState`]'s form, target entities
/// left out (the record names them as entities).
mod form {
    use super::{Leaf, TweenVec};
    use crate::timeline::{Callbacks, Item, Timeline};
    use serde_json::{Value, json};

    pub(super) fn leaf(l: &Leaf) -> Value {
        let t = &l.target;
        json!({
            "component": t.component, "offset": t.offset, "lane": format!("{:?}", t.lane),
            "lanes": t.lanes, "to": l.to.as_slice(),
            "from": l.from.as_ref().map(TweenVec::as_slice), "relative": l.relative,
            "duration": l.duration, "delay": l.delay, "ease": format!("{:?}", l.ease),
            "loops": l.loops, "yoyo": l.yoyo, "repeatDelay": l.repeat_delay,
            "elapsed": l.elapsed, "started": l.started,
            "start": l.start.as_slice(), "end": l.end.as_slice(),
        })
    }

    fn callbacks(c: &Callbacks) -> Value {
        json!({ "start": c.start, "update": c.update, "complete": c.complete, "repeat": c.repeat })
    }

    pub(super) fn timeline(t: &Timeline) -> Value {
        let children: Vec<Value> = t
            .children
            .iter()
            .map(|c| {
                let item = match &c.item {
                    Item::Tween(l) => json!({ "tween": leaf(l) }),
                    Item::Call(name) => json!({ "call": name }),
                    Item::Timeline(nested) => json!({ "timeline": timeline(nested) }),
                };
                json!({ "start": c.start, "immediate": c.immediate, "last": c.last,
                        "on": callbacks(&c.on), "item": item })
            })
            .collect();
        json!({
            "children": children, "labels": t.labels, "repeat": t.repeat, "yoyo": t.yoyo,
            "repeatDelay": t.repeat_delay, "timeScale": t.time_scale, "paused": t.paused,
            "reversed": t.reversed, "autoKill": t.auto_kill, "on": callbacks(&t.on),
            "total": t.total, "last": t.last, "lastLocal": t.last_local, "quiet": t.quiet,
            "dirty": t.dirty, "recent": t.recent,
        })
    }
}
