//! Skeleton families: og-motion-train's files an agent is drawn from in
//! place of the humanoid model (og.motion.setFamily), the clips it plays
//! (og.motion.play), what its model is asked (og.motion.steer) and what a
//! file holds (og.motion.info). The files are bundle content, parsed once
//! per engine ([`Files`]); what an agent was given is world state
//! ([`Family`]), read by the presentation (`present::family`).

use super::*;
use og_anim::motion::ogm::{self, File};

/// The motion files the engine has parsed, by asset id: bundle content,
/// the same everywhere, so a call checks them the same way on every host.
#[derive(Clone, Default)]
pub(crate) struct Files(
    Arc<Mutex<BTreeMap<String, Arc<File>>>>,
    pub(crate) super::embodied::Bodies,
);

/// The parsed motion file at `path` (an asset id, `assets/` optional).
pub(crate) fn file(eng: &Engine, path: &str) -> Result<Arc<File>, String> {
    let id = og_bundle::runtime::asset_id(path).to_string();
    let files = &eng.modules.motion.1;
    if let Some(f) = lock(&files.0).get(&id) {
        return Ok(f.clone());
    }
    let bytes = {
        let assets = eng.assets.borrow();
        let (bytes, bundle) = assets.blob(&id)?;
        bundle
            .motion_file(&id, bytes.bytes())
            .map_err(|e| e.to_string())?
    };
    let parsed = Arc::new(File::parse(&bytes).map_err(|e| format!("{id}: {e}"))?);
    lock(&files.0).insert(id, parsed.clone());
    Ok(parsed)
}

/// The skeleton an agent's family is drawn on: its model's, else its rig's.
pub(crate) fn skeleton_of(eng: &Engine, f: &Family) -> Result<Arc<File>, String> {
    file(eng, skeleton_id(f))
}

/// The asset id of the file whose skeleton a family is drawn on.
pub(crate) fn skeleton_id(f: &Family) -> &str {
    if f.model.is_empty() { &f.rig } else { &f.model }
}

/// The clip `id` on the skeleton of the file `onto`: the clip itself when
/// it is on that skeleton, else put on it by joint names
/// ([`ogm::retarget::clip_onto`]), once per engine.
pub(crate) fn clip_on(eng: &Engine, id: &str, onto: &str) -> Result<Arc<File>, String> {
    let clip = file(eng, id)?;
    let File::Clip(c) = &*clip else {
        return Err(format!("{id} is {}, not og-motion-clip/1", clip.format()));
    };
    let target = file(eng, onto)?;
    if same_skeleton(&clip, &target) {
        return Ok(clip);
    }
    let key = format!(
        "{}\u{0}{}",
        og_bundle::runtime::asset_id(id),
        og_bundle::runtime::asset_id(onto)
    );
    let files = &eng.modules.motion.1;
    if let Some(f) = lock(&files.0).get(&key) {
        return Ok(f.clone());
    }
    let put = ogm::retarget::clip_onto(c, target.family(), target.rig(), target.skeleton())
        .map_err(|e| format!("{id}: {e}"))?;
    let put = Arc::new(File::Clip(put));
    lock(&files.0).insert(key, put.clone());
    Ok(put)
}

fn same_skeleton(a: &File, b: &File) -> bool {
    a.skeleton() == b.skeleton() && a.rig().contact_joints == b.rig().contact_joints
}

/// Heading of a rotation that is `rest` at heading 0 (+Z): where it turns
/// +Z after undoing the rest.
pub(crate) fn heading_of(q: Quat, rest: Quat) -> f32 {
    let f = (q * rest.conjugate()) * Vec3::Z;
    atan2(f.x, f.z)
}

/// A clip's travel and turn: its root's ground displacement in the frame
/// of its first frame (x, z) and the turn from its first frame to its last.
pub(crate) fn clip_travel(c: &ogm::Clip) -> (Vec3, f32) {
    let rest = ogm::retarget::quat(&c.skeleton.rest[0]);
    let at = |t: usize| {
        let q = Quat::from_array(c.frame(t)[0]).normalize();
        (Vec3::from_array(c.root[t]), heading_of(q, rest))
    };
    let (p0, h0) = at(0);
    let (p1, h1) = at(c.frames - 1);
    let d = facing::from_heading(-h0) * Vec3::new(p1.x - p0.x, 0.0, p1.z - p0.z);
    (d, wrap(h1 - h0))
}

pub(super) fn agent_family(eng: &Engine, e: Entity) -> Result<Family, String> {
    lock(&shared(eng))
        .agents
        .get(&e.to_bits())
        .and_then(|a| a.family.clone())
        .ok_or_else(|| {
            format!(
                "entity {} has no skeleton family: give it one with og.motion.setFamily",
                e.to_bits()
            )
        })
}

pub fn og_motion_set_family(world: u32, entity: f64, desc: Option<&[u8]>) -> Result<(), String> {
    (|| {
        let eng = engine(world)?;
        let e = Entity::from_bits(entity as u64);
        agent_of(&eng, e)?;
        let d: wire::MotionFamilyDesc = wire::decode(desc, "desc")?;
        let family = if d.model.is_empty() && d.rig.is_empty() {
            None
        } else {
            let model = (!d.model.is_empty())
                .then(|| file(&eng, &d.model))
                .transpose()?;
            let rig = (!d.rig.is_empty())
                .then(|| file(&eng, &d.rig))
                .transpose()?;
            if let Some(m) = &model
                && !matches!(**m, File::Model(_))
            {
                return Err(format!("{} is {}, not og-lmm/1", d.model, m.format()));
            }
            if let Some(r) = &rig
                && !matches!(**r, File::Rig(_))
            {
                return Err(format!("{} is {}, not og-rig/1", d.rig, r.format()));
            }
            if let (Some(m), Some(r)) = (&model, &rig)
                && !same_skeleton(m, r)
            {
                return Err(format!(
                    "{} is not on the skeleton of {} ({} {} and {} {})",
                    d.rig,
                    d.model,
                    r.family(),
                    r.rig().name,
                    m.family(),
                    m.rig().name
                ));
            }
            let skeleton = model
                .as_ref()
                .or(rig.as_ref())
                .expect("one is given")
                .clone();
            let mut bones = Vec::with_capacity(d.bones.len());
            for pair in &d.bones {
                let (joint, bone) = pair
                    .split_once('=')
                    .filter(|(j, b)| !j.is_empty() && !b.is_empty())
                    .ok_or_else(|| format!("bones pair '{pair}' is not written joint=bone"))?;
                if skeleton.skeleton().joint(joint).is_none() {
                    return Err(format!(
                        "bones pair '{pair}': '{joint}' is not a joint of the {} skeleton",
                        skeleton.family()
                    ));
                }
                bones.push((joint.to_string(), bone.to_string()));
            }
            Some((d.model, d.rig, bones, d.preview))
        };
        let sh = shared(&eng);
        let mut goals = lock(&sh);
        let a = goals.agents.entry(e.to_bits()).or_default();
        let serial = a.family.as_ref().map_or(0, |f| f.serial.wrapping_add(1));
        let in_use = a
            .queue
            .iter()
            .chain(a.current.as_ref().map(|c| &c.goal))
            .any(|g| g.kind == Kind::Play);
        a.family = match family {
            None if in_use => {
                return Err(
                    "the agent's play goals need its family: og.motion.clear them first".into(),
                );
            }
            None => None,
            Some((model, rig, bones, preview)) => {
                let old = a.family.take().unwrap_or_default();
                Some(Family {
                    model,
                    rig,
                    bones,
                    preview,
                    // Queued clips stay named; a new skeleton refuses
                    // them when they play ([`present::family`] draws none).
                    clips: old.clips,
                    styles: Vec::new(),
                    trajectory: Vec::new(),
                    gait: ogm::live::Gait::Auto,
                    crouch: false,
                    jump_serial: 0,
                    jump_target: None,
                    serial,
                    layers: old.layers,
                    // A new family is drawn from its model until embodied again.
                    policy: String::new(),
                    skill: String::new(),
                    skill_serial: old.skill_serial,
                    stand: String::new(),
                    handoff: String::new(),
                    body: String::new(),
                    reference: String::new(),
                })
            }
        };
        Ok(())
    })()
}

pub fn og_motion_play(world: u32, entity: f64, desc: Option<&[u8]>) -> Result<(), String> {
    (|| {
        let eng = engine(world)?;
        let e = Entity::from_bits(entity as u64);
        agent_of(&eng, e)?;
        let d: wire::PlayClipDesc = wire::decode(desc, "desc")?;
        let family = agent_family(&eng, e)?;
        let clip = clip_on(&eng, &d.clip, skeleton_id(&family))?;
        let File::Clip(c) = &*clip else {
            unreachable!("clip_on answers a clip")
        };
        if !(d.speed.is_finite() && d.speed > 0.0) || !(d.blend.is_finite() && d.blend >= 0.0) {
            return Err("speed is a positive number and blend a non-negative one".into());
        }
        let (travel, turn) = clip_travel(c);
        let id = og_bundle::runtime::asset_id(&d.clip).to_string();
        let sh = shared(&eng);
        let mut goals = lock(&sh);
        let a = goals.agents.entry(e.to_bits()).or_default();
        if d.interrupt {
            clear(a);
        }
        let f = a.family.as_mut().expect("checked above");
        let index = match f.clips.iter().position(|c| *c == id) {
            Some(i) => i,
            None => {
                f.clips.push(id);
                f.clips.len() - 1
            }
        };
        a.queue.push_back(Goal {
            kind: Kind::Play,
            pose: index as u32,
            target: travel,
            heading: turn,
            duration: c.duration() / d.speed,
            speed: d.speed,
            arrival_heading: None,
            facing_heading: None,
            deceleration: 0.0,
            acceleration: 0.0,
            height: 0.0,
            prepare: d.blend,
        });
        Ok(())
    })()
}

/// The most layers an agent plays at once.
const LAYERS: usize = 8;

pub fn og_motion_layer(world: u32, entity: f64, desc: Option<&[u8]>) -> Result<(), String> {
    (|| {
        let eng = engine(world)?;
        let e = Entity::from_bits(entity as u64);
        agent_of(&eng, e)?;
        let d: wire::LayerDesc = wire::decode(desc, "desc")?;
        if d.name.is_empty() {
            return Err("a layer needs a name".into());
        }
        let family = agent_family(&eng, e)?;
        let layer = if d.clip.is_empty() {
            None
        } else {
            let clip = clip_on(&eng, &d.clip, skeleton_id(&family))?;
            let File::Clip(c) = &*clip else {
                unreachable!("clip_on answers a clip")
            };
            ogm::Mask::new(&c.skeleton, &d.mask)?;
            let finite = [d.weight, d.speed, d.blend].iter().all(|v| v.is_finite());
            if !finite || !(0.0..=1.0).contains(&d.weight) || d.speed <= 0.0 || d.blend < 0.0 {
                return Err(
                    "weight is 0 to 1, speed a positive number and blend a non-negative one".into(),
                );
            }
            Some(Layer {
                name: d.name.clone(),
                clip: og_bundle::runtime::asset_id(&d.clip).to_string(),
                mask: d.mask,
                weight: d.weight,
                speed: d.speed,
                blend: d.blend,
                repeat: d.repeat,
                additive: d.additive,
                length: c.duration() / d.speed,
                elapsed: 0.0,
                release: None,
            })
        };
        let sh = shared(&eng);
        let mut goals = lock(&sh);
        let f = goals
            .agents
            .get_mut(&e.to_bits())
            .and_then(|a| a.family.as_mut())
            .expect("checked above");
        let at = f.layers.iter().position(|l| l.name == d.name);
        match (layer, at) {
            (Some(l), Some(i)) => f.layers[i] = l,
            (Some(l), None) if f.layers.len() < LAYERS => f.layers.push(l),
            (Some(_), None) => {
                return Err(format!(
                    "the agent plays {LAYERS} layers already: release one first"
                ));
            }
            (None, Some(i)) => {
                let l = &mut f.layers[i];
                if l.release.is_none() {
                    let w = if l.weight > 0.0 {
                        l.weight_now() / l.weight
                    } else {
                        0.0
                    };
                    l.blend = d.blend.max(0.0);
                    l.release = Some((l.elapsed, w));
                }
            }
            (None, None) => {}
        }
        Ok(())
    })()
}

pub fn og_motion_steer(world: u32, entity: f64, desc: Option<&[u8]>) -> Result<(), String> {
    (|| {
        let eng = engine(world)?;
        let e = Entity::from_bits(entity as u64);
        agent_of(&eng, e)?;
        let d: wire::SteerDesc = wire::decode(desc, "desc")?;
        let family = agent_family(&eng, e)?;
        let live = !family.reference.is_empty()
            && matches!(
                &*super::embodied::reference_of(&eng, &family.reference)?,
                ogm::live::Source::Live(_)
            );
        let target = (d.jump_height.is_some() || d.jump_distance.is_some()).then_some(
            ogm::live::JumpTarget {
                height: d.jump_height,
                distance: d.jump_distance,
            },
        );
        if let Some(t) = target {
            if !d.jump || !live {
                return Err("jumpHeight and jumpDistance require jump: true on a live body".into());
            }
            t.validate()?;
        }
        if family.model.is_empty() && !live {
            return Err("og.motion.steer steers a model: the agent's family has none".into());
        }
        let model = if live {
            None
        } else {
            Some(file(&eng, &family.model)?)
        };
        let names = model
            .as_ref()
            .map_or(&[][..], |m| m.rig().styles.as_slice());
        let styles = if !d.styles.is_empty() {
            if d.styles.len() != names.len() || d.styles.iter().any(|w| !w.is_finite()) {
                return Err(format!(
                    "styles holds {} weights: the model has {} styles ({})",
                    d.styles.len(),
                    names.len(),
                    names.join(", ")
                ));
            }
            d.styles
        } else if !d.style.is_empty() {
            let k = names.iter().position(|n| *n == d.style).ok_or_else(|| {
                format!(
                    "'{}' is not a style of the model: {}",
                    d.style,
                    names.join(", ")
                )
            })?;
            (0..names.len())
                .map(|i| if i == k { 1.0 } else { 0.0 })
                .collect()
        } else {
            Vec::new()
        };
        if !d.trajectory.is_empty()
            && (d.trajectory.len() != ogm::lmm::TRAJECTORY
                || d.trajectory.iter().any(|v| !v.is_finite()))
        {
            return Err(format!(
                "trajectory holds {} numbers: 12, finite",
                d.trajectory.len()
            ));
        }
        let sh = shared(&eng);
        let mut goals = lock(&sh);
        let f = goals
            .agents
            .get_mut(&e.to_bits())
            .and_then(|a| a.family.as_mut())
            .expect("checked above");
        f.styles = styles;
        f.trajectory = d.trajectory;
        f.gait = match d.gait {
            wire::MotionGait::Auto => ogm::live::Gait::Auto,
            wire::MotionGait::Walk => ogm::live::Gait::Walk,
            wire::MotionGait::Run => ogm::live::Gait::Run,
        };
        f.crouch = d.crouch;
        if d.jump && (!d.crouch || target.is_some()) {
            f.jump_serial = f.jump_serial.wrapping_add(1);
            f.jump_target = target;
        }
        Ok(())
    })()
}

pub fn og_motion_info(world: u32, path: String) -> Result<wire::MotionFileInfo, String> {
    (|| {
        let eng = engine(world)?;
        let f = file(&eng, &path)?;
        let (name, category, frames, fps, duration) = match &*f {
            File::Clip(c) => (
                c.name.clone(),
                c.category.clone(),
                c.frames as u32,
                c.fps,
                c.duration(),
            ),
            _ => (String::new(), String::new(), 0, 0.0, 0.0),
        };
        let rig = f.rig();
        Ok::<_, String>(wire::MotionFileInfo {
            format: f.format().into(),
            family: f.family().into(),
            rig: rig.name.clone(),
            joints: f.skeleton().names.clone(),
            parents: f.skeleton().parents.clone(),
            styles: rig.styles.clone(),
            contacts: rig.contact_joints.len() as u32,
            name,
            category,
            frames,
            fps,
            duration,
        })
    })()
}

pub fn og_motion_skeleton(world: u32, entity: f64) -> Result<wire::MotionSkeletonPose, String> {
    (|| {
        check_presentation_sim_guard(crate::engine::running(world).is_some())
            .map_err(|e| e.to_string())?;
        let eng = engine(world)?;
        let e = Entity::from_bits(entity as u64);
        agent_of(&eng, e)?;
        agent_family(&eng, e)?;
        present::family::pose(&eng, e.to_bits())
    })()
}
