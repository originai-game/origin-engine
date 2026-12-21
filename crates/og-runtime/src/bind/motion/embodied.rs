//! Physics bodies for family agents (og.motion.embody): an `og-embodied/2`
//! policy and the body it was trained on (its metadata `body`), parsed and
//! checked once per engine ([`Bodies`]). What an agent was given is world
//! state ([`Family::policy`]); the presentation simulates it
//! (`present::embodied`).

use super::*;
use og_anim::motion::ogm::{Handoff, Policy, Skill};
use og_physics::articulation::{Articulation, ArticulationDesc};

/// A policy with the body it acts on.
pub(crate) struct Embodied {
    pub policy: Policy,
    pub body: ArticulationDesc,
    /// The body's forward in its root's frame (the body's `forward`, +Z
    /// without it): where the agent's heading points it.
    pub forward: Vec3,
    /// Physics steps between two actions.
    pub substeps: u32,
}

/// The policies and skills the engine has parsed, by asset id.
#[derive(Clone, Default)]
pub(crate) struct Bodies {
    policies: Arc<Mutex<BTreeMap<String, Arc<Embodied>>>>,
    skills: Arc<Mutex<BTreeMap<String, Arc<Skill>>>>,
    handoffs: Arc<Mutex<BTreeMap<String, Arc<Handoff>>>>,
    models: Arc<Mutex<BTreeMap<String, Arc<og_mujoco::Model>>>>,
}

fn motion_bytes(eng: &Engine, id: &str) -> Result<Vec<u8>, String> {
    let assets = eng.assets.borrow();
    let (bytes, bundle) = assets.blob(id)?;
    bundle
        .motion_file(id, bytes.bytes())
        .map_err(|e| e.to_string())
}

/// The skill at `path` (an asset id), parsed once per engine.
pub(crate) fn skill(eng: &Engine, path: &str) -> Result<Arc<Skill>, String> {
    let id = og_bundle::runtime::asset_id(path).to_string();
    let cache = eng.modules.motion.1.1.skills.clone();
    if let Some(k) = lock(&cache).get(&id) {
        return Ok(k.clone());
    }
    let k = Arc::new(Skill::parse(&motion_bytes(eng, &id)?).map_err(|e| format!("{id}: {e}"))?);
    lock(&cache).insert(id, k.clone());
    Ok(k)
}

/// The handoff gate at `path` (an asset id), parsed once per engine.
pub(crate) fn handoff(eng: &Engine, path: &str) -> Result<Arc<Handoff>, String> {
    let id = og_bundle::runtime::asset_id(path).to_string();
    let cache = eng.modules.motion.1.1.handoffs.clone();
    if let Some(h) = lock(&cache).get(&id) {
        return Ok(h.clone());
    }
    let h = Arc::new(Handoff::parse(&motion_bytes(eng, &id)?).map_err(|e| format!("{id}: {e}"))?);
    lock(&cache).insert(id, h.clone());
    Ok(h)
}

/// The MJCF at `path` (an asset id), compiled by MuJoCo once per engine.
pub(crate) fn mjcf(eng: &Engine, path: &str) -> Result<Arc<og_mujoco::Model>, String> {
    let id = og_bundle::runtime::asset_id(path).to_string();
    let cache = eng.modules.motion.1.1.models.clone();
    if let Some(m) = lock(&cache).get(&id) {
        return Ok(m.clone());
    }
    let m = Arc::new(
        og_mujoco::Model::from_xml(&motion_bytes(eng, &id)?).map_err(|e| format!("{id}: {e}"))?,
    );
    lock(&cache).insert(id, m.clone());
    Ok(m)
}

/// `path`'s skill, checked for the body: its family, a rate dividing the
/// body's.
fn skill_for(eng: &Engine, body: &Embodied, path: &str) -> Result<Arc<Skill>, String> {
    let k = skill(eng, path)?;
    if k.family != body.policy.family {
        return Err(format!(
            "{path} is a {} skill and the body a {}",
            k.family, body.policy.family
        ));
    }
    let hz = (1.0 / body.body.timestep).round() as u32;
    if !hz.is_multiple_of(k.control_hz) {
        return Err(format!(
            "{path} acts at {} Hz, which does not divide the body's {hz} Hz",
            k.control_hz
        ));
    }
    Ok(k)
}

/// The policy at `path` (an asset id) with its body, checked: the body
/// builds, has one actuator per action and steps a whole number of times
/// between actions.
pub(crate) fn embodied(eng: &Engine, path: &str) -> Result<Arc<Embodied>, String> {
    let id = og_bundle::runtime::asset_id(path).to_string();
    let cache = eng.modules.motion.1.1.policies.clone();
    if let Some(e) = lock(&cache).get(&id) {
        return Ok(e.clone());
    }
    let bytes = motion_bytes(eng, &id)?;
    let policy = Policy::parse(&bytes).map_err(|e| format!("{id}: {e}"))?;
    let text = policy.body.as_deref().ok_or_else(|| {
        format!("{id} carries no body (metadata `body`): a policy moves the body it was trained on")
    })?;
    let value: Value =
        serde_json::from_str(text).map_err(|e| format!("{id}: its body is not JSON: {e}"))?;
    let forward = match value.get("forward") {
        None => Vec3::Z,
        Some(f) => serde_json::from_value::<[f32; 3]>(f.clone())
            .ok()
            .map(Vec3::from)
            .filter(|f| f.is_finite() && f.length() > 0.0)
            .ok_or_else(|| format!("{id}: the body's forward is not three numbers"))?
            .normalize(),
    };
    let body: ArticulationDesc =
        serde_json::from_value(value).map_err(|e| format!("{id}: the body: {e}"))?;
    if body.actuators.len() != policy.actions() {
        return Err(format!(
            "{id}: the body has {} actuators and the policy {} actions",
            body.actuators.len(),
            policy.actions()
        ));
    }
    let built = Articulation::new(&body).map_err(|e| format!("{id}: the body: {e}"))?;
    let hz = (1.0 / built.timestep()).round() as u32;
    let substeps = policy.substeps(hz).ok_or_else(|| {
        format!(
            "{id}: the policy acts at {} Hz, which does not divide the body's {hz} Hz",
            policy.control_hz
        )
    })?;
    let e = Arc::new(Embodied {
        policy,
        body,
        forward,
        substeps,
    });
    lock(&cache).insert(id, e.clone());
    Ok(e)
}

pub fn og_motion_embody(world: u32, entity: f64, desc: Option<&[u8]>) -> Result<(), String> {
    (|| {
        let eng = engine(world)?;
        let e = Entity::from_bits(entity as u64);
        agent_of(&eng, e)?;
        let d: wire::EmbodyDesc = wire::decode(desc, "desc")?;
        agent_family(&eng, e)?;
        let id = |p: &str| og_bundle::runtime::asset_id(p).to_string();
        if !d.body.is_empty()
            && !(d.policy.is_empty() && d.stand.is_empty() && d.handoff.is_empty())
        {
            return Err("a MuJoCo `body` is in place of `policy`, `stand` and `handoff`".into());
        }
        let body = if d.body.is_empty() {
            String::new()
        } else {
            mjcf(&eng, &d.body)?;
            id(&d.body)
        };
        let (policy, stand, gate) = if d.policy.is_empty() {
            (String::new(), String::new(), String::new())
        } else {
            let body = embodied(&eng, &d.policy)?;
            if !d.stand.is_empty() && skill_for(&eng, &body, &d.stand)?.feedback.is_none() {
                return Err(format!(
                    "{} has no feedback: a stand holds the body up",
                    d.stand
                ));
            }
            if !d.handoff.is_empty() {
                if d.stand.is_empty() {
                    return Err("a handoff hands over to a stand: give one".into());
                }
                handoff(&eng, &d.handoff)?;
            }
            let opt = |p: &str| if p.is_empty() { String::new() } else { id(p) };
            (id(&d.policy), opt(&d.stand), opt(&d.handoff))
        };
        let sh = shared(&eng);
        let mut goals = lock(&sh);
        let f = goals
            .agents
            .get_mut(&e.to_bits())
            .and_then(|a| a.family.as_mut())
            .expect("checked above");
        if policy != f.policy || body != f.body {
            f.skill.clear();
        }
        f.policy = policy;
        f.body = body;
        f.stand = stand;
        f.handoff = gate;
        Ok(())
    })()
}

pub fn og_motion_perform(world: u32, entity: f64, desc: Option<&[u8]>) -> Result<(), String> {
    (|| {
        let eng = engine(world)?;
        let e = Entity::from_bits(entity as u64);
        agent_of(&eng, e)?;
        let d: wire::PerformDesc = wire::decode(desc, "desc")?;
        let family = agent_family(&eng, e)?;
        if family.policy.is_empty() {
            return Err(format!(
                "entity {} has no policy to perform with: embody it with og.motion.embody's `policy`",
                e.to_bits()
            ));
        }
        let id = if d.skill.is_empty() {
            String::new()
        } else {
            skill_for(&eng, &*embodied(&eng, &family.policy)?, &d.skill)?;
            og_bundle::runtime::asset_id(&d.skill).to_string()
        };
        let sh = shared(&eng);
        let mut goals = lock(&sh);
        let f = goals
            .agents
            .get_mut(&e.to_bits())
            .and_then(|a| a.family.as_mut())
            .expect("checked above");
        f.skill = id;
        f.skill_serial = f.skill_serial.wrapping_add(1);
        Ok(())
    })()
}
