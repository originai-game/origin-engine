//! Origin Engine tweens: eased, delayed, looping, yoyo and grouped animation
//! of any reflected numeric component field, advanced by three write-bucketed
//! scheduled systems (`og.tween.transform`, `og.tween.visual`,
//! `og.tween.custom`) with one shared `og.tween` state block, so snapshots
//! restore running tweens and a replay animates the same bits.
//!
//! ```text
//! let tweens = og_tween::install(&mut world, &custom_components)?; // after the game's systems
//! let target = Target::resolve(world.schema(id)?, id.index(), entity.to_bits(), "position.y")?;
//! let h = tweens.start(Node::Leaf(Leaf::new(target, [2.0_f64]).duration(0.3).ease(Ease::BackOut)), false, 0)?;
//! world.step()?; // writes the field; og.TweenCompleted when it ends
//! ```
//!
//! Time: a tween advances by the world's scaled tick (`TimeScale`: slow
//! motion, hit stop) unless it is `unscaled`. A tween of a dead entity, or
//! of a component the entity lost, ends without an event.

mod buckets;
mod codec;
mod leaf;
pub mod presets;
mod run;
mod spring;
mod state;
mod timeline;

pub use buckets::{
    SYSTEM_CUSTOM, SYSTEM_TRANSFORM, SYSTEM_VISUAL, VISUAL_COMPONENTS, WriteBucket, grant_custom,
    is_builtin_bucket_component,
};
pub use leaf::{Lane, Leaf, Target, TweenVec};
pub use og_core::ease::{EASE_NAMES, EASES, Ease, StepPosition};
pub use spring::{Spring, SpringState};
pub use timeline::{Callbacks, Child, Item, Position, Stagger, StaggerFrom, Timeline};

use buckets::{Buckets, NodeBucket, bucket_from_mask};
use og_core::{Error, ErrorKind, Reflect, Result, Str64};
use og_ecs::{SystemDesc, World};
use state::{State, TweenState, lock};
use std::sync::{Arc, Mutex};

/// The state block's name (and prefix for the three write-bucket systems).
pub const SYSTEM_NAME: &str = "og.tween";

pub(crate) fn invalid(reason: String) -> Error {
    Error::new(ErrorKind::Invalid, reason)
}

/// Sent when a tween (or a group) started with [`TweenSystem::start`] ends
/// on its own (not when cancelled, nor when its target goes away). Read in
/// the next tick, like every event.
#[derive(Clone, Copy, Debug, Default, PartialEq, Reflect)]
#[reflect(name = "og.TweenCompleted")]
pub struct TweenCompleted {
    /// The handle `start` returned.
    pub tween: u64,
    /// The entity of its (first) target.
    pub entity: u64,
    /// The tag it was started with.
    pub tag: u32,
}

/// A timeline's callback (`onStart`, `onUpdate`, `onComplete`,
/// `onRepeat`, `.call`), by the name it was given: a system reads them as
/// any event, in the tick after.
#[derive(Clone, Copy, Debug, Default, PartialEq, Reflect)]
#[reflect(name = "og.TweenEvent")]
pub struct TweenEvent {
    /// The timeline's handle.
    pub tween: u64,
    /// The tween's target entity (0 for the timeline's own and a call's).
    pub entity: u64,
    /// The name the callback was given.
    pub name: Str64,
    /// How far through it is (its cycle), 0 to 1.
    pub progress: f32,
    /// The timeline's tag.
    pub tag: u32,
}

/// How a group runs its children.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroupKind {
    /// One after another; the time one leaves over goes to the next.
    Sequence,
    /// All at once; done when the last one is.
    Parallel,
}

/// A tween or a group of tweens.
#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    Leaf(Leaf),
    Group(Group),
    /// A GSAP-shaped timeline (`og.tween.timeline`).
    Timeline(Box<Timeline>),
}

/// Tweens run one after another or together, the whole repeated `loops` times.
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub kind: GroupKind,
    pub children: Vec<Leaf>,
    /// Extra runs of the whole group: 0 once, -1 forever.
    pub loops: i32,
    /// Running: the sequence's current child and the runs completed.
    pub(crate) current: u32,
    pub(crate) runs: u32,
    /// Ephemeral intra-tick abort flag for mixed-bucket groups.
    pub(crate) aborted: bool,
    /// Ephemeral intra-tick leftover dt carried across bucket passes in mixed sequences.
    pub(crate) carry_dt: f32,
}

impl Node {
    /// A group of `children` (each with its own delay, duration and loops).
    pub fn group(kind: GroupKind, children: Vec<Leaf>, loops: i32) -> Node {
        Node::Group(Group {
            kind,
            children,
            loops,
            current: 0,
            runs: 0,
            aborted: false,
            carry_dt: 0.0,
        })
    }

    pub(crate) fn entity(&self) -> u64 {
        match self {
            Node::Leaf(l) => l.target.entity,
            Node::Group(g) => g.children.first().map_or(0, |c| c.target.entity),
            Node::Timeline(t) => t.entity(),
        }
    }

    pub(crate) fn visit_leaves(&self, f: &mut impl FnMut(&Leaf)) {
        match self {
            Node::Leaf(l) => f(l),
            Node::Group(g) => {
                for l in &g.children {
                    f(l);
                }
            }
            Node::Timeline(t) => t.visit_leaves(f),
        }
    }

    pub(crate) fn visit_leaves_mut(&mut self, f: &mut impl FnMut(&mut Leaf)) {
        match self {
            Node::Leaf(l) => f(l),
            Node::Group(g) => {
                for l in &mut g.children {
                    f(l);
                }
            }
            Node::Timeline(t) => t.visit_leaves_mut(f),
        }
    }

    pub(crate) fn bucket(&self, buckets: &Buckets) -> NodeBucket {
        match self {
            Node::Leaf(l) => NodeBucket::Single(buckets.of(l.target.component)),
            Node::Group(g) => {
                let mut mask = 0u8;
                for c in &g.children {
                    mask |= buckets.of(c.target.component).bit();
                }
                bucket_from_mask(mask)
            }
            Node::Timeline(t) => bucket_from_mask(t.bucket_mask(buckets)),
        }
    }
}

/// A started tween: its node, how it advances, and its tag.
#[derive(Clone, Debug, PartialEq)]
pub struct Running {
    pub node: Node,
    /// Advance by `Time::dt`, ignoring slow motion and hit stop.
    pub unscaled: bool,
    pub tag: u32,
}

/// Starts, cancels and inspects the tweens of one world.
#[derive(Clone)]
pub struct TweenSystem {
    shared: Arc<Mutex<State>>,
    buckets: Arc<Mutex<Buckets>>,
}

/// Registers `og.TweenCompleted` and `og.TweenEvent` and schedules the three
/// write-bucketed tween systems (`og.tween.transform`, `og.tween.visual`,
/// `og.tween.custom`) with one shared `og.tween` state block.
///
/// Only custom (non-Transform, non-visual) components passed in
/// `custom_components` are declared on `og.tween.custom`; built-in visual
/// components and `og.Transform` are routed to their dedicated buckets.
pub fn install(world: &mut World, custom_components: &[String]) -> Result<TweenSystem> {
    world.register::<TweenCompleted>()?;
    world.register::<TweenEvent>()?;
    let shared = Arc::new(Mutex::new(State::default()));

    let mut transform_writes = Vec::new();
    let transform = if let Ok(id) = world.id_by_name("og.Transform") {
        transform_writes.push("og.Transform".to_string());
        Some(id.index())
    } else {
        None
    };

    let mut visual_writes = Vec::new();
    let mut visual = Vec::new();
    for &name in VISUAL_COMPONENTS {
        if let Ok(id) = world.id_by_name(name) {
            visual_writes.push(name.to_string());
            visual.push(id.index());
        }
    }

    let mut custom_writes = Vec::new();
    let mut custom = Vec::new();
    for name in custom_components {
        if !is_builtin_bucket_component(name)
            && let Ok(id) = world.id_by_name(name)
            && !custom_writes.iter().any(|existing| existing == name)
        {
            custom_writes.push(name.clone());
            custom.push(id.index());
        }
    }

    let buckets = Arc::new(Mutex::new(Buckets {
        transform,
        visual,
        custom,
        pending: Default::default(),
    }));

    for (sys_name, bucket, mut writes) in [
        (SYSTEM_TRANSFORM, WriteBucket::Transform, transform_writes),
        (SYSTEM_VISUAL, WriteBucket::Visual, visual_writes),
        (SYSTEM_CUSTOM, WriteBucket::Custom, custom_writes),
    ] {
        writes.push(TweenCompleted::NAME.to_string());
        writes.push(TweenEvent::NAME.to_string());
        let mut desc = SystemDesc::new(sys_name);
        desc.writes = writes;
        let s = shared.clone();
        let b = buckets.clone();
        world.add_system(desc, move |ctx| run::run(ctx, &s, &b, bucket))?;
    }

    world.add_state_block(SYSTEM_NAME, Box::new(TweenState(shared.clone())))?;
    Ok(TweenSystem { shared, buckets })
}

impl TweenSystem {
    /// Whether this world's tween systems already hold write access to
    /// component schema index `component`.
    pub fn has_access(&self, component: u32) -> bool {
        self.buckets
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .has_access(component)
    }

    /// Marks `component` as waiting on a tick-boundary grant so running
    /// tweens targeting it wait for the next tick rather than failing or
    /// terminating in the current tick.
    pub fn defer_grant(&self, component: u32) {
        let mut b = self.buckets.lock().unwrap_or_else(|e| e.into_inner());
        if !b.has_access(component) {
            b.pending.insert(component);
        }
    }

    /// Grants write access for `component` to its owning tween bucket system
    /// and clears any deferred-grant hold for it.
    pub fn grant(&self, world: &mut World, component: &str) -> Result<()> {
        let id = world.id_by_name(component)?;
        let idx = id.index();
        {
            let mut b = self.buckets.lock().unwrap_or_else(|e| e.into_inner());
            if b.has_access(idx) {
                b.pending.remove(&idx);
                return Ok(());
            }
        }
        grant_custom(world, component)?;
        let mut b = self.buckets.lock().unwrap_or_else(|e| e.into_inner());
        if component == "og.Transform" {
            b.transform = Some(idx);
        } else if VISUAL_COMPONENTS.contains(&component) {
            if !b.visual.contains(&idx) {
                b.visual.push(idx);
            }
        } else if !b.custom.contains(&idx) {
            b.custom.push(idx);
        }
        b.pending.remove(&idx);
        Ok(())
    }
    /// Starts a tween or a group; the handle (never 0) names it in
    /// [`TweenCompleted`], [`Self::cancel`] and [`Self::is_active`]. It
    /// first moves in the next run of `og.tween` (this tick, when started by
    /// a system before it).
    pub fn start(&self, mut node: Node, unscaled: bool, tag: u32) -> Result<u64> {
        let mut check_err = None;
        node.visit_leaves(&mut |l| {
            if check_err.is_none()
                && let Err(e) = l.check()
            {
                check_err = Some(e);
            }
        });
        if let Some(e) = check_err {
            return Err(e);
        }
        if let Node::Group(g) = &node {
            if g.children.is_empty() {
                return Err(invalid("a group needs at least one tween".into()));
            }
            if g.loops < -1 {
                return Err(invalid("loops is -1 (forever), 0 (once) or more".into()));
            }
        }
        if let Node::Timeline(t) = &mut node {
            t.refresh_primary_entity();
        }
        let mut st = lock(&self.shared);
        st.next += 1;
        let handle = st.next | (1u64 << 32);
        st.running.insert(
            handle,
            Running {
                node,
                unscaled,
                tag,
            },
        );
        Ok(handle)
    }

    /// Stops a tween where it is (no event). `false` when it is not running.
    pub fn cancel(&self, handle: u64) -> bool {
        lock(&self.shared).running.remove(&handle).is_some()
    }

    /// Stops every tween with a target on `entity` (no events); how many.
    /// A timeline loses its tweens of the entity and plays on.
    pub fn cancel_entity(&self, entity: u64) -> u32 {
        let mut st = lock(&self.shared);
        let mut n = 0;
        for r in st.running.values_mut() {
            if let Node::Timeline(t) = &mut r.node {
                n += t.drop_entity(entity);
            }
        }
        let before = st.running.len();
        st.running.retain(|_, r| {
            if matches!(r.node, Node::Timeline(_)) {
                return true;
            }
            let mut hits = false;
            r.node.visit_leaves(&mut |l| {
                if l.target.entity == entity {
                    hits = true;
                }
            });
            !hits
        });
        n + (before - st.running.len()) as u32
    }

    /// Runs `f` on running timeline `handle`; `None` when it is not one.
    /// What `f` changes is rendered in the next run of `og.tween`.
    pub fn with_timeline<R>(&self, handle: u64, f: impl FnOnce(&mut Timeline) -> R) -> Option<R> {
        match lock(&self.shared)
            .running
            .get_mut(&handle)
            .map(|r| &mut r.node)
        {
            Some(Node::Timeline(t)) => Some(f(t)),
            _ => None,
        }
    }

    /// Takes a running tween, group or timeline out to nest it in a
    /// timeline (`.add`): it stops running on its own, without an event.
    pub fn take(&self, handle: u64) -> Option<Node> {
        lock(&self.shared).running.remove(&handle).map(|r| r.node)
    }

    pub fn is_active(&self, handle: u64) -> bool {
        lock(&self.shared).running.contains_key(&handle)
    }

    /// Running tweens and groups.
    pub fn count(&self) -> usize {
        lock(&self.shared).running.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spring_converges_deterministically_and_settles() {
        let spring = Spring::default();
        let mut a = SpringState::default();
        let mut b = SpringState::default();
        for _ in 0..120 {
            a = spring.step(a, 10.0, 1.0 / 60.0);
            b = spring.step(b, 10.0, 1.0 / 60.0);
        }
        assert_eq!(
            a.value.to_bits(),
            b.value.to_bits(),
            "spring step must be bit-deterministic"
        );
        assert_eq!(a.velocity.to_bits(), b.velocity.to_bits());
        assert!(
            Spring::settled(a, 10.0),
            "critically damped spring should settle in 2s: {a:?}"
        );
        assert!((a.value - 10.0).abs() <= 1e-3);
    }

    #[test]
    fn ease_endpoints_and_target_resolution_enforce_contracts() {
        #[derive(Clone, Copy, Default, Reflect)]
        #[reflect(name = "TestMover")]
        struct Mover {
            position: og_core::glam::Vec3,
            active: bool,
        }
        for ease in [
            Ease::Linear,
            Ease::QuadIn,
            Ease::QuadOut,
            Ease::CubicInOut,
            Ease::BackOut,
        ] {
            assert!(
                (ease.sample(0.0, false) - 0.0).abs() < 1e-5,
                "{ease:?} at 0"
            );
            assert!(
                (ease.sample(1.0, false) - 1.0).abs() < 1e-5,
                "{ease:?} at 1"
            );
        }
        let schema = <Mover as og_core::Reflect>::schema();
        let y = Target::resolve(&schema, 0, 1, "position.y").expect("vec3 lane resolves");
        assert_eq!((y.offset, y.lanes, y.lane), (4, 1, Lane::F32));
        assert!(
            Target::resolve(&schema, 0, 1, "position.w").is_err(),
            "vec3 has no w lane"
        );
        assert!(
            Target::resolve(&schema, 0, 1, "active").is_err(),
            "bool is not tweenable"
        );
        assert!(Target::resolve(&schema, 0, 1, "missing").is_err());
    }
}
