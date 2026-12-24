//! Sensing: what an agent sees and hears. The `og.Perception` and
//! `og.Perceivable` records, and the seams the host fills: a physics ray
//! for sight ([`SightRay`]) and the tick's sounds ([`Hearing`]).

use crate::nav::system::Transform;
use og_core::glam::Vec3;
use og_core::{Reflect, Result};
use og_ecs::{Entity, SystemContext};
use std::sync::Arc;

/// What an agent sees and hears, and how.
#[derive(Clone, Copy, Debug, PartialEq, Reflect)]
#[reflect(name = "og.Perception")]
pub struct Perception {
    /// How far it sees.
    #[reflect(min = 0, max = 500, default = 8, unit = "m", tunable)]
    pub sight: f32,
    /// The width of its view cone (360: all round).
    #[reflect(min = 0, max = 360, default = 120, unit = "deg", tunable)]
    pub fov: f32,
    /// Its eyes are this far above its position (+y).
    #[reflect(name = "eyeHeight", min = -10, max = 10, unit = "m")]
    pub eye_height: f32,
    /// Colliders hide what is behind them.
    #[reflect(default = 1)]
    pub occlude: bool,
    /// Collision layers that block sight (0: every layer).
    #[reflect(name = "occluderMask")]
    pub occluder_mask: u32,
    /// How far it hears a sound of loudness 1.
    #[reflect(min = 0, max = 500, default = 6, unit = "m", tunable)]
    pub hearing: f32,
    /// How long a lost target stays its target.
    #[reflect(min = 0, max = 600, default = 3, unit = "s", tunable)]
    pub memory: f32,
    /// Its team: it perceives og.Perceivable entities of other teams.
    pub team: u32,
    /// Where it looks; zero: the way it last moved (before it moves, the way its Transform faces: +Z in 3D, +X in 2D).
    pub forward: Vec3,
    /// What it sees or remembers seeing (written by og.ai).
    pub target: u64,
    /// It sees the target now (written by og.ai).
    pub sees: bool,
    /// Where it last saw the target (written by og.ai).
    #[reflect(name = "lastSeen")]
    pub last_seen: Vec3,
    /// Seconds since it last saw a target (written by og.ai).
    #[reflect(name = "sinceSeen")]
    pub since_seen: f32,
    /// It heard something this tick (written by og.ai).
    pub heard: bool,
    /// Where it last heard something (written by og.ai).
    #[reflect(name = "heardAt")]
    pub heard_at: Vec3,
    /// Vertical view cone (deg); 0 uses horizontal `fov`.
    #[reflect(name = "verticalFov", min = 0, max = 360, unit = "deg", tunable)]
    pub vertical_fov: f32,
    /// Stealth awareness buildup rate (1/s); 0 gives instant detection.
    #[reflect(name = "awarenessRate", min = 0, max = 100, tunable)]
    pub awareness_rate: f32,
    /// Hearing loudness multiplier through occluded walls (0..1; 1 ignores walls).
    #[reflect(name = "wallAttenuation", min = 0, max = 1, default = 0.5, tunable)]
    pub wall_attenuation: f32,
    /// Current awareness of a spotted target, 0..1 (written by og.ai).
    pub awareness: f32,
    /// Seconds since it last heard something (written by og.ai).
    #[reflect(name = "sinceHeard")]
    pub since_heard: f32,
}

impl Default for Perception {
    fn default() -> Self {
        Perception {
            sight: 8.0,
            fov: 120.0,
            eye_height: 0.0,
            occlude: true,
            occluder_mask: 0,
            hearing: 6.0,
            memory: 3.0,
            team: 0,
            forward: Vec3::ZERO,
            target: 0,
            sees: false,
            last_seen: Vec3::ZERO,
            since_seen: NEVER,
            heard: false,
            heard_at: Vec3::ZERO,
            vertical_fov: 0.0,
            awareness_rate: 0.0,
            wall_attenuation: 0.5,
            awareness: 0.0,
            since_heard: NEVER,
        }
    }
}

/// `sinceSeen` and `sinceHeard` before the first time.
pub const NEVER: f32 = 1.0e6;

/// Something agents of other teams can see.
#[derive(Clone, Copy, Debug, PartialEq, Reflect)]
#[reflect(name = "og.Perceivable")]
pub struct Perceivable {
    /// Its team (agents of the same team ignore it).
    #[reflect(default = 1)]
    pub team: u32,
    /// What agents look at is this far above its position (+y).
    #[reflect(name = "eyeHeight", min = -10, max = 10, unit = "m")]
    pub eye_height: f32,
}

impl Default for Perceivable {
    fn default() -> Self {
        Perceivable {
            team: 1,
            eye_height: 0.0,
        }
    }
}

/// `og.Parent`, og-ecs's: a sound made by an agent's child is the
/// agent's own.
pub use og_ecs::transform::Parent;

/// A physics ray for sight: (origin, direction, max distance, layer mask,
/// entity to ignore) → the first hit's distance, and the entities it is of:
/// its collider's and that collider's body's (the same without a body). A
/// character is seen, and heard, through any collider of its body.
pub type SightRay =
    Arc<dyn Fn(Vec3, Vec3, f32, u32, Entity) -> Option<(f32, [Entity; 2])> + Send + Sync>;

/// Where `og.ai` hears the world's sounds from. og-ai links no audio:
/// the host reads its own sound records and answers with what carries.
#[derive(Clone)]
pub struct Hearing {
    /// The records `sounds` reads, declared as `og.ai`'s reads (registered
    /// by the host before [`install`]).
    pub reads: Vec<String>,
    /// The sounds that started this tick and carry in space: the entity
    /// that made each and its loudness (1 a normal sound, clamped to
    /// 0..4). One whose entity is gone or has no og.Transform is not heard.
    pub sounds: HeardSounds,
}

/// [`Hearing::sounds`].
pub type HeardSounds = Arc<dyn Fn(&SystemContext<'_>) -> Result<Vec<(Entity, f32)>> + Send + Sync>;

/// A noise a game made (`og.ai.noise`), heard next tick.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Noise {
    pub position: Vec3,
    pub loudness: f32,
    /// The entity making it (0: none): it, and the agents it is a child
    /// of, do not hear it.
    pub source: u64,
    /// Optional game stimulus tag (0: untagged).
    pub tag: u32,
}

/// An entity's position in the world: its og.Transform composed down its
/// og.Parent chain.
pub(crate) fn world_position(ctx: &SystemContext<'_>, e: Entity) -> Vec3 {
    let Ok(t) = ctx.get::<Transform>(e) else {
        return Vec3::ZERO;
    };
    let mut p = t.position;
    let mut at = e;
    for _ in 0..32 {
        let Ok(parent) = ctx.get::<Parent>(at) else {
            break;
        };
        at = Entity::from_bits(parent.entity);
        if !ctx.is_alive(at) {
            break;
        }
        let Ok(pt) = ctx.get::<Transform>(at) else {
            break;
        };
        p = pt.position + pt.quaternion.normalize() * (pt.scale * p);
    }
    p
}

/// `e` and the entities above it by og.Parent (none for 0).
pub(crate) fn lineage(ctx: &SystemContext<'_>, e: u64) -> Vec<u64> {
    let mut out = Vec::new();
    let mut at = e;
    while at != 0 && out.len() < 32 && !out.contains(&at) {
        out.push(at);
        let ent = Entity::from_bits(at);
        if !ctx.is_alive(ent) {
            break;
        }
        at = ctx.get::<Parent>(ent).map_or(0, |p| p.entity);
    }
    out
}

pub(crate) struct Seen {
    pub(crate) e: Entity,
    pub(crate) pos: Vec3,
    pub(crate) team: u32,
}

/// One entry in an agent's multi-target [`ThreatTable`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ThreatEntry {
    pub entity: u64,
    pub threat: f32,
    pub last_tick: u64,
}

/// Deterministic bounded multi-target threat table for an agent.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ThreatTable {
    entries: Vec<ThreatEntry>,
    max_entries: usize,
}

impl ThreatTable {
    /// Default maximum tracked threats per agent.
    pub const DEFAULT_MAX: usize = 16;

    pub fn new(max_entries: usize) -> Self {
        Self {
            entries: Vec::new(),
            max_entries: max_entries.max(1),
        }
    }

    fn cap(&self) -> usize {
        if self.max_entries == 0 {
            Self::DEFAULT_MAX
        } else {
            self.max_entries
        }
    }

    fn sort_and_trim(&mut self) {
        self.entries.sort_by(|a, b| {
            b.threat
                .total_cmp(&a.threat)
                .then_with(|| a.entity.cmp(&b.entity))
        });
        let cap = self.cap();
        if self.entries.len() > cap {
            self.entries.truncate(cap);
        }
    }

    /// Adds `amount` threat for `entity` at `tick` (clamped non-negative).
    pub fn add_threat(&mut self, entity: u64, amount: f32, tick: u64) {
        if entity == 0 || !amount.is_finite() {
            return;
        }
        if let Some(e) = self.entries.iter_mut().find(|e| e.entity == entity) {
            e.threat = (e.threat + amount).max(0.0);
            e.last_tick = tick;
        } else if amount > 0.0 {
            self.entries.push(ThreatEntry {
                entity,
                threat: amount,
                last_tick: tick,
            });
        }
        self.entries.retain(|e| e.threat > 0.0);
        self.sort_and_trim();
    }

    /// Decays all threat entries by `rate * dt`, dropping entries that reach 0.
    pub fn decay(&mut self, dt: f32, rate: f32) {
        if !dt.is_finite() || !rate.is_finite() || dt <= 0.0 || rate <= 0.0 {
            return;
        }
        let drop = rate * dt;
        for e in &mut self.entries {
            e.threat = (e.threat - drop).max(0.0);
        }
        self.entries.retain(|e| e.threat > 0.0);
        self.sort_and_trim();
    }

    pub fn remove(&mut self, entity: u64) {
        self.entries.retain(|e| e.entity != entity);
    }

    /// Retains only entries whose target entity satisfies `keep`.
    pub fn retain_targets(&mut self, mut keep: impl FnMut(u64) -> bool) {
        self.entries.retain(|e| keep(e.entity));
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    pub fn top(&self) -> Option<ThreatEntry> {
        self.entries.first().copied()
    }

    pub fn entries(&self) -> &[ThreatEntry] {
        &self.entries
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// Shared key-value blackboard keyed by squad id (`u32`) for coordinated AI.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SquadBlackboard {
    pub squads: std::collections::BTreeMap<
        u32,
        std::collections::BTreeMap<String, crate::decide::asset::Value>,
    >,
}

impl SquadBlackboard {
    pub fn set(
        &mut self,
        squad_id: u32,
        key: impl Into<String>,
        value: crate::decide::asset::Value,
    ) {
        self.squads
            .entry(squad_id)
            .or_default()
            .insert(key.into(), value);
    }

    pub fn get(&self, squad_id: u32, key: &str) -> Option<crate::decide::asset::Value> {
        self.squads.get(&squad_id)?.get(key).cloned()
    }

    pub fn clear_squad(&mut self, squad_id: u32) {
        self.squads.remove(&squad_id);
    }

    pub fn clear(&mut self) {
        self.squads.clear();
    }

    pub fn is_empty(&self) -> bool {
        self.squads.is_empty()
    }
}
