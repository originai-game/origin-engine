//! A `file.move`: hand, foot and pelvis paths, solved on the skeleton
//! of each model that names it (`animation.moves`) into a clip of that
//! model. Its tracks are read by the sampler glTF channels are, at
//! `tick / 60` seconds, a `smooth` track as the cubic spline [`smooth`]
//! makes of its keys; `og_anim::solve_move_tick` turns the limbs and the
//! twist bones the move does not key.
use super::*;
use crate::cook::source_schemas::media::clips as input;
use og_anim::{MOVE_RATE, MoveGoal, MoveMiss, MoveRig, Trs};
use og_core::glam::{Quat, Vec3};
use og_core::math::quat_from_axis_angle as turn;

/// Keys on ticks.
#[derive(Clone, Debug, PartialEq)]
struct Track {
    interpolation: u32,
    lanes: usize,
    times: Vec<f32>,
    values: Vec<f32>,
}

impl Track {
    fn from_input(
        what: &str,
        interpolation: Option<input::MoveInterpolation>,
        keys: &[input::MoveKey],
        lanes: usize,
        ticks: u32,
    ) -> Result<Track, String> {
        let mode = interpolation.unwrap_or(input::MoveInterpolation::Smooth);
        let interpolation = match mode {
            input::MoveInterpolation::Step => interpolation::STEP,
            input::MoveInterpolation::Linear => interpolation::LINEAR,
            input::MoveInterpolation::Smooth | input::MoveInterpolation::CubicSpline => {
                interpolation::CUBICSPLINE
            }
        };
        let tangents = matches!(mode, input::MoveInterpolation::CubicSpline);
        let stride = if tangents { 3 * lanes } else { lanes };
        let mut track = Track {
            interpolation,
            lanes,
            times: Vec::new(),
            values: Vec::new(),
        };
        let mut last = None;
        for key in keys {
            if last.is_some_and(|t| key.tick <= t) || key.tick > ticks {
                return Err(format!(
                    "{what}: key ticks must increase and end by tick {ticks}"
                ));
            }
            if key.values.len() != stride || !key.values.iter().all(|v| v.is_finite()) {
                return Err(format!(
                    "{what}: the key at tick {} needs {stride} finite numbers",
                    key.tick
                ));
            }
            let value = &key.values[if tangents { lanes } else { 0 }..][..lanes];
            if lanes == 4 && value.iter().map(|v| v * v).sum::<f32>() < 1e-12 {
                return Err(format!(
                    "{what}: the key at tick {} is not a rotation",
                    key.tick
                ));
            }
            last = Some(key.tick);
            track.times.push(key.tick as f32 / MOVE_RATE);
            track.values.extend_from_slice(&key.values);
        }
        if matches!(mode, input::MoveInterpolation::Smooth) {
            track.values = smooth(&track.times, &track.values, lanes);
        }
        Ok(track)
    }

    fn at(&self, tick: u32) -> Vec<f32> {
        evaluate(
            self.interpolation,
            &self.times,
            &self.values,
            self.lanes,
            self.lanes == 4,
            f64::from(tick) / f64::from(MOVE_RATE),
        )
        .into_iter()
        .map(|v| v as f32)
        .collect()
    }

    fn point(&self, tick: u32) -> Vec3 {
        Vec3::from_slice(&self.at(tick))
    }

    fn turn(&self, tick: u32) -> Quat {
        Quat::from_slice(&self.at(tick))
    }
}

/// Plain keys as cubic spline keys (in-tangent, value, out-tangent) of the
/// curve `smooth` draws through them. Rotations turn to unit length on the
/// side of the key before them first, so the curve takes the shorter way.
fn smooth(times: &[f32], values: &[f32], lanes: usize) -> Vec<f32> {
    let n = times.len();
    let mut keys: Vec<Vec<f64>> = values
        .chunks(lanes)
        .map(|k| k.iter().map(|&v| f64::from(v)).collect())
        .collect();
    if lanes == 4 {
        for k in 0..n {
            let length = keys[k].iter().map(|v| v * v).sum::<f64>().sqrt();
            let away = k > 0 && (0..4).map(|i| keys[k][i] * keys[k - 1][i]).sum::<f64>() < 0.0;
            let scale = if away { -1.0 } else { 1.0 } / length;
            keys[k].iter_mut().for_each(|v| *v *= scale);
        }
    }
    let times: Vec<f64> = times.iter().map(|&t| f64::from(t)).collect();
    let slopes: Vec<Vec<f64>> = (0..lanes)
        .map(|lane| {
            let lane: Vec<f64> = keys.iter().map(|k| k[lane]).collect();
            smooth_slopes(&times, &lane)
        })
        .collect();
    let mut out = Vec::with_capacity(3 * values.len());
    for k in 0..n {
        let slope = (0..lanes).map(|lane| slopes[lane][k] as f32);
        out.extend(slope.clone());
        out.extend(keys[k].iter().map(|&v| v as f32));
        out.extend(slope);
    }
    out
}

/// The slope at each key of one lane of a `smooth` track: that of the
/// parabola through the key and its neighbours, flat where the keys turn
/// back and no steeper than keeps the curve between each two keys
/// (Fritsch and Carlson's bound), so equal keys hold and no key is passed.
fn smooth_slopes(times: &[f64], values: &[f64]) -> Vec<f64> {
    let n = times.len();
    if n < 2 {
        return vec![0.0; n];
    }
    let step: Vec<f64> = times.windows(2).map(|t| t[1] - t[0]).collect();
    let rise: Vec<f64> = (0..n - 1)
        .map(|i| (values[i + 1] - values[i]) / step[i])
        .collect();
    if n == 2 {
        return vec![rise[0]; 2];
    }
    // The end's slope of the parabola through the end's three keys, the
    // end's interval `a` first.
    let end = |a: usize, b: usize| {
        let slope = ((2.0 * step[a] + step[b]) * rise[a] - step[a] * rise[b]) / (step[a] + step[b]);
        if slope * rise[a] <= 0.0 {
            0.0
        } else if rise[a] * rise[b] <= 0.0 && slope.abs() > 3.0 * rise[a].abs() {
            3.0 * rise[a]
        } else {
            slope
        }
    };
    let mut slopes = vec![end(0, 1)];
    for i in 1..n - 1 {
        let (before, after) = (rise[i - 1], rise[i]);
        slopes.push(if before * after <= 0.0 {
            0.0
        } else {
            let slope = (step[i] * before + step[i - 1] * after) / (step[i - 1] + step[i]);
            let bound = 3.0 * before.abs().min(after.abs());
            slope.clamp(-bound, bound)
        });
    }
    slopes.push(end(n - 2, n - 3));
    slopes
}

/// Read the model's own declared grip, including its interpolation. This
/// reference is author data and is never appended to shipping clips.
pub fn authored_grip(
    root: &Path,
    model: &str,
    clip: &str,
) -> Result<Option<(String, Vec<Quat>)>, String> {
    use crate::cook::{
        source_content::Evaluator, source_index::Index, source_project::Project,
        source_schemas::world::import::ImportInput,
    };
    if !root.join("project.ts").is_file() {
        return Ok(None);
    }
    let project = Project::open(root).map_err(|e| e.to_string())?;
    let index = Index::open(root, &project).map_err(|e| e.to_string())?;
    let Some(entry) = index.entries.get(model).filter(|e| e.factory == "import") else {
        return Ok(None);
    };
    let mut evaluator = Evaluator::default();
    let mut read = |entry| {
        evaluator
            .evaluate(root, &project, entry, &Default::default(), None)
            .map_err(|e| e.to_string())
    };
    let ImportInput::Model(input) = read(entry)?.data().decode_file_value()? else {
        return Ok(None);
    };
    let Some(animation) = input.options.animation else {
        return Ok(None);
    };
    for id in animation.moves {
        let entry = index
            .entries
            .get(&id.id)
            .ok_or_else(|| format!("unknown move '{}'", id.id))?;
        let d: input::Move = read(entry)?.data().decode_file_value()?;
        if d.name == clip {
            return Ok(Move::from_input(&d)?.weapon.map(|(node, _, rotation, _)| {
                (
                    node,
                    (0..=d.ticks).map(|tick| rotation.turn(tick)).collect(),
                )
            }));
        }
    }
    Ok(None)
}

/// A checked move, not yet on a skeleton.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Move {
    pub(crate) name: String,
    ticks: u32,
    stance: Option<String>,
    /// The weapon's node, where it is, how it is turned and its arm's pole.
    weapon: Option<(String, Track, Track, Option<Track>)>,
    hands: [Option<Track>; 2],
    center: Option<Track>,
    assist: Assist,
    limits: bool,
    /// The other hand's node, what it holds, how it is turned and its pole.
    off: Option<(String, Vec3, Quat, Option<Track>)>,
    feet: [Option<Track>; 2],
    /// A node, whether the keys turn it (else move it), and the keys.
    body: Vec<(String, bool, Track)>,
    cues: Vec<(u32, String)>,
}

#[derive(Clone, Debug, PartialEq)]
struct Assist {
    balance: f32,
    torso: f32,
    stabilize: f32,
    timing: f32,
    oppose: bool,
    fingers: f32,
}

/// Captured before model preparation, as a rig is.
pub(crate) struct PreparedMove {
    pub(crate) decl: Move,
    pub(crate) hash: u64,
    pub(crate) diagnostic: String,
}

impl Move {
    pub(crate) fn from_input(d: &input::Move) -> Result<Move, String> {
        let track = |what: &str, t: &input::MoveTrack, lanes: usize| {
            Track::from_input(what, t.interpolation, &t.keys, lanes, d.ticks)
        };
        let pole = |what: &str, t: &Option<input::MoveTrack>| {
            t.as_ref().map(|t| track(what, t, 3)).transpose()
        };
        if d.weapon.is_some() && d.hands.is_some() {
            return Err("use hands or weapon, not both".into());
        }
        if d.weapon.is_none() && d.off_hand.is_some() {
            return Err("offHand requires weapon".into());
        }
        let weapon = d
            .weapon
            .as_ref()
            .map(|w| {
                Ok::<_, String>((
                    w.node.clone(),
                    track("weapon.position", &w.position, 3)?,
                    track("weapon.rotation", &w.rotation, 4)?,
                    pole("weapon.pole", &w.pole)?,
                ))
            })
            .transpose()?;
        let hands = match &d.hands {
            None => [None, None],
            Some(h) => [pole("hands.left", &h.left)?, pole("hands.right", &h.right)?],
        };
        let a = d.assist.as_ref();
        let assist = Assist {
            balance: a.and_then(|a| a.balance).unwrap_or(1.),
            torso: a.and_then(|a| a.torso).unwrap_or(1.),
            stabilize: a.and_then(|a| a.stabilize).unwrap_or(1.),
            timing: a.and_then(|a| a.timing).unwrap_or(1.),
            oppose: a.and_then(|a| a.oppose).unwrap_or(true),
            fingers: a.and_then(|a| a.fingers).unwrap_or(1.),
        };
        let off = d
            .off_hand
            .as_ref()
            .map(|o| {
                let turned = Quat::from_array(o.rotation.unwrap_or([0.0, 0.0, 0.0, 1.0]));
                if !(turned.length_squared() > 1e-12 && turned.is_finite()) {
                    return Err("offHand.rotation is not a rotation".to_string());
                }
                Ok((
                    o.node.clone(),
                    Vec3::from(o.at),
                    turned.normalize(),
                    pole("offHand.pole", &o.pole)?,
                ))
            })
            .transpose()?;
        if off
            .as_ref()
            .zip(weapon.as_ref())
            .is_some_and(|(o, w)| o.0 == w.0)
        {
            return Err("offHand.node is the weapon's node".into());
        }
        let feet = match &d.feet {
            None => [None, None],
            Some(f) => [pole("feet.left", &f.left)?, pole("feet.right", &f.right)?],
        };
        let mut body: Vec<(String, bool, Track)> = Vec::new();
        for c in &d.body {
            let turns = matches!(c.path, input::MovePath::Rotation);
            if body.iter().any(|(n, t, _)| n == &c.node && *t == turns) {
                return Err(format!("body: '{}' has two channels of one path", c.node));
            }
            let what = format!("body '{}'", c.node);
            let lanes = if turns { 4 } else { 3 };
            let keys = Track::from_input(&what, c.interpolation, &c.keys, lanes, d.ticks)?;
            body.push((c.node.clone(), turns, keys));
        }
        let mut cues = Vec::new();
        for c in &d.cues {
            if c.tick > d.ticks {
                return Err(format!(
                    "cue '{}' is after the last tick {}",
                    c.name, d.ticks
                ));
            }
            cues.push((c.tick, c.name.clone()));
        }
        cues.sort();
        Ok(Move {
            name: d.name.clone(),
            ticks: d.ticks,
            stance: d.stance.clone(),
            weapon,
            hands,
            center: pole("center", &d.center)?,
            assist,
            limits: d.limits.unwrap_or(true),
            off,
            feet,
            body,
            cues,
        })
    }

    /// The clip of this move on `skeleton`, and each goal the solve left
    /// out of reach with its largest miss and that miss's tick. `clip` finds
    /// the stance among the model's clips.
    pub(crate) fn solve<'a>(
        &self,
        skeleton: &og_anim::SkeletonAsset,
        map: &og_anim::HumanoidMap,
        clip: &dyn Fn(&str) -> Option<&'a og_anim::ClipAsset>,
    ) -> Result<(og_anim::ClipAsset, Vec<String>), String> {
        let node = |name: &str| {
            let found: Vec<_> = (0..skeleton.nodes.len())
                .filter(|&i| skeleton.nodes[i].name == name)
                .collect();
            match found[..] {
                [i] => Ok(i as u32),
                _ => Err(format!(
                    "node '{name}' must resolve uniquely in the model ({} matches)",
                    found.len()
                )),
            }
        };
        let mut stance = og_anim::Pose::rest(skeleton);
        if let Some(name) = &self.stance {
            let from =
                clip(name).ok_or_else(|| format!("the model has no stance clip '{name}'"))?;
            let binding = og_anim::bind(skeleton, from);
            og_anim::sample(skeleton, from, &binding, 0.0, og_anim::NONE, &mut stance);
        }
        let mut targets = [None; 2];
        if let Some((name, ..)) = &self.weapon {
            targets = [
                Some(node(name)?),
                self.off.as_ref().map(|o| node(&o.0)).transpose()?,
            ];
        } else {
            for (i, name) in ["leftHand", "rightHand"].into_iter().enumerate() {
                if self.hands[i].is_some() {
                    targets[i] = Some(
                        map.node(name)
                            .ok_or_else(|| format!("the skeleton has no {name}"))?,
                    );
                }
            }
        }
        let mut rig = MoveRig::humanoid(skeleton, map, targets)?;
        let base = skeleton.model_space(&stance.nodes);
        let anatomy = rig.limits.clone();
        if !self.limits {
            rig.limits.clear();
        }
        let hands = |t| {
            if let Some((_, pos, rot, _)) = &self.weapon {
                let (p, q) = (pos.point(t), rot.turn(t));
                [
                    Some((p, Some(q))),
                    self.off
                        .as_ref()
                        .map(|(_, at, r, _)| (p + q * *at, Some(q * *r))),
                ]
            } else {
                [0, 1].map(|i| self.hands[i].as_ref().map(|h| (h.point(t), None)))
            }
        };
        let body: Vec<(usize, bool, &Track)> = self
            .body
            .iter()
            .map(|(name, turns, keys)| Ok((node(name)? as usize, *turns, keys)))
            .collect::<Result<_, String>>()?;
        for &(n, turns, _) in &body {
            if turns {
                rig.twists.keep(n as u32);
            }
        }
        for side in 0..2 {
            if self.feet[side].is_some() && rig.legs[side].is_none() {
                return Err(format!(
                    "feet.{}: the skeleton has no such leg of two bones",
                    ["left", "right"][side]
                ));
            }
        }
        let mut worst = [(0.0f32, 0u32); 4];
        let mut swivel = [0.; 2];
        let mut poses: Vec<Vec<Trs>> = Vec::with_capacity(self.ticks as usize + 1);
        for tick in 0..=self.ticks {
            let mut pose = stance.nodes.clone();
            for &(n, turns, keys) in &body {
                if turns {
                    pose[n].rotation = keys.turn(tick);
                } else {
                    pose[n].translation = keys.point(tick);
                }
            }
            let mut goal = MoveGoal {
                hands: hands(tick),
                swivel: [None; 2],
                poles: [
                    self.weapon.as_ref().and_then(|w| w.3.as_ref()),
                    self.off.as_ref().and_then(|o| o.3.as_ref()),
                ]
                .map(|p| p.map(|p| p.point(tick))),
                feet: [0, 1].map(|side| {
                    rig.legs[side].and_then(|leg| {
                        let foot = base[leg[2] as usize];
                        self.feet[side]
                            .as_ref()
                            .map(|f| (f.point(tick), foot.rotation))
                    })
                }),
                knees: [None; 2],
            };
            let keyed = |n: u32, rotation: bool| {
                body.iter()
                    .any(|&(b, r, _)| b == n as usize && r == rotation)
            };
            let ahead = hands((tick + 3).min(self.ticks));
            let behind = hands(tick.saturating_sub(2));
            let a = &self.assist;
            let at = |n: u32| base[n as usize].translation;
            let mut low = 0f32;
            let mut yaw = 0f32;
            let mut wind = [0.; 2];
            let mut raised_hand = None;
            let mut lean = 0f32;
            let mut shift = Vec3::ZERO;
            for i in 0..2 {
                let (Some(([upper, elbow, hand], _)), Some((p, rot))) =
                    (rig.arms[i], goal.hands[i])
                else {
                    continue;
                };
                let left = map.node("leftHand") == Some(hand);
                let sign = if left { 1. } else { -1. };
                let reach =
                    (at(upper).distance(at(elbow)) + at(elbow).distance(at(hand))).max(1e-4);
                let lead = p.lerp(ahead[i].unwrap().0, a.timing);
                let delta = (lead - at(upper)) / reach;
                // The shoulder anticipates the wrist, but the pelvis must
                // still keep the current grip reachable on the way up.
                low = low.max((at(upper).y - p.y - 0.9 * reach).max(0.));
                lean = lean.max((delta.z - 0.45).max(0.) * 0.4);
                yaw -= sign * delta.z.clamp(0., 1.) * 0.24;
                shift += (lead - at(upper)).with_y(0.) * 0.08;
                let out = Vec3::X * sign;
                // A lateral sweep transfers through the trunk before the
                // grip arrives. Measure travel over a short window in arm
                // lengths and add the displacement from the starting grip.
                let mut elbow_lead = Vec3::ZERO;
                let mut shoulder = 0.;
                let raised = if rot.is_none() && goal.hands[1 - i].is_none() {
                    ((p.y - at(upper).y) / reach * 1.6 + 0.35).clamp(0., 1.) * a.timing
                } else {
                    0.
                };
                if let Some((_, path, _, _)) = &self.weapon
                    && i == 0
                {
                    let sweep = |lead: u32| {
                        let t = tick + lead;
                        let dx = path.point((t + 6).min(self.ticks)).x
                            - path.point(t.saturating_sub(6).min(self.ticks)).x;
                        let travel = path.point(t.min(self.ticks)).x - path.point(0).x;
                        ((0.5 * dx + 0.8 * travel) / reach).clamp(-1., 1.)
                    };
                    let now = sweep(0);
                    let drive = |lead| now + (sweep(lead) - now) * a.timing;
                    wind = [drive(8), drive(6)];
                    shoulder = drive(3) * 0.07 * a.timing;
                    // Counter the advancing shoulder when the grip passes
                    // close to it, keeping room for the folded elbow.
                    let close = (1. - at(upper).distance(p) / reach).max(0.);
                    shift.z += sign * wind[1] * a.torso * close * reach * 0.24;
                    elbow_lead = (path.point((tick + 1).min(self.ticks)) - p) * a.timing;
                }
                if rot.is_some() && goal.poles[i].is_none() && a.timing > 0. {
                    goal.swivel[i] = Some(swivel[i]);
                }
                goal.poles[i].get_or_insert(
                    at(upper)
                        + reach * (out * (0.52 - 0.42 * raised) - Vec3::Y - Vec3::Z * 0.45)
                        + elbow_lead,
                );
                if let Some(n) = map.node(if left {
                    "leftShoulder"
                } else {
                    "rightShoulder"
                }) && !keyed(n, true)
                {
                    let q = base[n as usize].rotation;
                    pose[n as usize].rotation *= q.conjugate()
                        * turn(
                            Vec3::Z,
                            sign * (delta.y + 0.8).clamp(0., 1.5) * 0.16 * a.timing,
                        )
                        * turn(
                            Vec3::Y,
                            shoulder - sign * delta.z.clamp(0., 1.) * 0.18 * a.timing,
                        )
                        * q;
                }
                // Opposed free hands can carry a common object. Align their
                // palms to the line between the wrists without requiring a
                // socket, mesh dimensions or a prescribed grip width.
                if a.oppose
                    && rot.is_none()
                    && !keyed(hand, true)
                    && let Some((other, _)) = goal.hands[1 - i]
                {
                    let side = if left { "left" } else { "right" };
                    let digit = |finger: &str| map.node(&format!("{side}{finger}Proximal")).map(at);
                    if let (Some(m), Some(index), Some(little), Some(inward)) = (
                        digit("Middle"),
                        digit("Index"),
                        digit("Little"),
                        (other - p).try_normalize(),
                    ) {
                        let along = (m - at(hand)).normalize_or_zero();
                        let palm = along.cross(index - little).normalize_or_zero() * sign;
                        let forward = (Vec3::Z - inward * inward.z).normalize_or_zero();
                        if palm != Vec3::ZERO && forward != Vec3::ZERO {
                            let align = og_anim::rotation_arc(palm, inward);
                            let q = og_anim::rotation_arc(align * along, forward)
                                * align
                                * base[hand as usize].rotation;
                            goal.hands[i] = Some((p, Some(q)));
                        }
                    }
                } else if rot.is_none() && !keyed(hand, true) {
                    // A relaxed, bent wrist taken from idle folds the fingers
                    // inwards as the forearm rises. Ease toward neutral before
                    // adding drag. Keep the wrist target and explicit keys.
                    let j = hand as usize;
                    pose[j].rotation = pose[j]
                        .rotation
                        .lerp(skeleton.nodes[j].rest.rotation, raised);
                    if raised > 0.
                        && let Some(finger) = map.node(if left {
                            "leftMiddleProximal"
                        } else {
                            "rightMiddleProximal"
                        })
                    {
                        raised_hand = Some((j, finger as usize, raised));
                    }
                    let drag = (behind[i].unwrap().0 - p) / reach;
                    let axis = (p - at(upper)).cross(drag);
                    if let Some(dir) = axis.try_normalize() {
                        let q = base[hand as usize].rotation;
                        pose[hand as usize].rotation *=
                            turn(q.conjugate() * dir, axis.length().min(0.35) * a.timing);
                    }
                }
                for (name, &n) in og_anim::HUMAN_BONES.iter().zip(&map.nodes) {
                    if !name.starts_with(if left { "left" } else { "right" })
                        || !["Proximal", "Intermediate", "Distal"]
                            .iter()
                            .any(|&s| name.ends_with(s))
                        || keyed(n, true)
                    {
                        continue;
                    }
                    if let Some(l) = anatomy.get(&n) {
                        let rest = skeleton.nodes[n as usize].rest.rotation;
                        let bend = if self.weapon.is_some() {
                            1.15
                        } else if a.oppose && goal.hands[1 - i].is_some() {
                            0.08
                        } else {
                            0.32
                        };
                        let curl = rest
                            * turn(
                                l.axis,
                                if name.contains("Thumb") {
                                    bend * 0.5
                                } else {
                                    bend
                                },
                            );
                        pose[n as usize].rotation = pose[n as usize].rotation.lerp(curl, a.fingers);
                    }
                }
            }
            if let Some(hips) = map.node("hips")
                && (self.center.is_some()
                    || targets.iter().any(Option::is_some)
                    || self.feet.iter().any(Option::is_some))
            {
                let h = hips as usize;
                let height = at(hips).y.max(0.1);
                let pitch = (low / height * 1.55 + lean).min(0.95) * a.torso;
                let twist = yaw * a.torso;
                let pelvis = -0.5 * twist - 0.21 * wind[0] * a.torso;
                let chest = twist + 0.23 * wind[1] * a.torso;
                let orient = |n: u32, q: Quat, pose: &mut [Trs]| {
                    if !keyed(n, true) {
                        let r = base[n as usize].rotation;
                        pose[n as usize].rotation *= r.conjugate() * q * r;
                    }
                };
                orient(
                    hips,
                    turn(Vec3::Y, pelvis) * turn(Vec3::X, pitch * 0.55),
                    &mut pose,
                );
                if let Some(n) = map.node("spine") {
                    orient(
                        n,
                        turn(Vec3::Y, chest - pelvis) * turn(Vec3::X, pitch * 0.45),
                        &mut pose,
                    );
                }
                if let Some(n) = map.node("neck").or_else(|| map.node("head")) {
                    let q = skeleton.model_space(&pose)[n as usize].rotation;
                    pose[n as usize].rotation *= if keyed(n, true) {
                        Quat::IDENTITY
                    } else {
                        Quat::IDENTITY.lerp(q.conjugate() * base[n as usize].rotation, a.stabilize)
                    };
                }
                let model = skeleton.model_space(&pose);
                let mut center = self.center.as_ref().map_or_else(
                    || {
                        model[h].translation
                            + (shift - Vec3::Y * low * 0.92 - Vec3::Z * pitch * height * 0.15)
                                * a.balance
                    },
                    |c| c.point(tick),
                );
                // Intersect the vertical reach of both arms before lifting
                // the body. Leave a little elbow bend at full extension.
                if self.center.is_none() {
                    let band = 0.08 * height;
                    let mut lower = -band;
                    for (arm, target) in rig.arms.iter().zip(goal.hands) {
                        if let (Some(([u, e, h], _)), Some((p, _))) = (arm, target) {
                            let reach = (at(*u).distance(at(*e)) + at(*e).distance(at(*h))) * 0.98;
                            let d = model[*u as usize].translation + center
                                - model[hips as usize].translation
                                - p;
                            lower = lower.max(
                                d.y - (reach * reach - d.with_y(0.).length_squared())
                                    .max(0.)
                                    .sqrt(),
                            );
                        }
                    }
                    // Ease out of the reach constraint before the knees
                    // straighten, where a millimetre moves them most.
                    center.y -= if lower < band {
                        (lower + band).powi(2) / (4. * band)
                    } else {
                        lower.min(height * 0.4)
                    } * a.balance;
                }
                let mut support = Vec::new();
                for (i, leg) in rig.legs.iter().enumerate() {
                    let Some([hip, knee, foot]) = *leg else {
                        continue;
                    };
                    if a.balance > 0. {
                        let f = base[foot as usize];
                        let (p, _) = *goal.feet[i].get_or_insert((at(foot), f.rotation));
                        goal.knees[i] = Some(at(knee) + Vec3::Z * height);
                        if p.y <= f.translation.y + 0.035 * height {
                            support.push(p.with_y(0.));
                        }
                        let reach = at(hip).distance(at(knee)) + at(knee).distance(at(foot));
                        let d = model[hip as usize].translation - model[h].translation + center - p;
                        center.y -= (d.y
                            - (reach * reach - d.with_y(0.).length_squared())
                                .max(0.)
                                .sqrt())
                        .max(0.)
                            * a.balance;
                    }
                }
                if let [first, ..] = support.as_slice() {
                    let line = *support.last().unwrap() - *first;
                    let offset = center.with_y(0.) + Vec3::Z * pitch * height * 0.15 - *first;
                    let diff = offset
                        - line * (offset.dot(line) / line.length_squared().max(1e-8)).clamp(0., 1.);
                    center -= (diff - diff.clamp_length_max(0.09 * height)) * a.balance;
                }
                if !keyed(hips, false) {
                    let parent = skeleton.nodes[h].parent;
                    pose[h].translation = if parent == og_anim::NONE {
                        center
                    } else {
                        model[parent as usize].inverse_transform_point(center)
                    };
                }
            }
            for (&n, l) in &rig.limits {
                let j = n as usize;
                pose[j].rotation = l.clamp(skeleton.nodes[j].rest.rotation, pose[j].rotation);
            }
            let MoveMiss {
                hands: mut misses,
                feet,
                swivel: solved_swivel,
            } = og_anim::solve_move_tick(skeleton, &rig, &mut pose, &goal);
            swivel = solved_swivel;
            // Keep a raised, unkeyed palm from folding across the head.
            // Remove inward tilt, not the position the author asked for.
            if let Some((j, finger, strength)) = raised_hand
                && let Some(head) = map.node("head")
            {
                let model = skeleton.model_space(&pose);
                let wrist = model[j];
                let along = (model[finger].translation - wrist.translation).normalize_or_zero();
                let inward = (model[head as usize].translation - wrist.translation)
                    .with_y(0.)
                    .normalize_or_zero();
                let fold = along.dot(inward).max(0.);
                if along.y > 0. && fold > 0. {
                    let upright = (along - inward * fold + Vec3::Y * fold).normalize();
                    let q = wrist.rotation;
                    let adjust =
                        og_anim::rotation_arc(q.conjugate() * along, q.conjugate() * upright);
                    let local = pose[j].rotation
                        * Quat::IDENTITY.lerp(adjust, strength * (along.y * 4.).min(1.));
                    pose[j].rotation = rig
                        .limits
                        .get(&(j as u32))
                        .map_or(local, |l| l.clamp(skeleton.nodes[j].rest.rotation, local));
                }
            }
            // Beyond the wrist's range, the nearest legal twist can switch
            // sides at ±pi. Travel through the allowed arc instead of
            // switching between its endpoints in a single frame.
            if let Some(prev) = poses.last()
                && a.timing > 0.
            {
                for (i, arm) in rig.arms.iter().enumerate() {
                    let Some(([_, _, hand], node)) = *arm else {
                        continue;
                    };
                    let Some((p, Some(_))) = goal.hands[i] else {
                        continue;
                    };
                    let Some(l) = rig.limits.get(&hand) else {
                        continue;
                    };
                    let j = hand as usize;
                    let before = prev[j].rotation;
                    let after = pose[j].rotation;
                    let chord = (2. - 2. * before.dot(after).abs().min(1.)).sqrt();
                    // A chord of 0.12 on the unit quaternion is about 14°.
                    if chord > 0.12 {
                        pose[j].rotation = l.clamp(
                            skeleton.nodes[j].rest.rotation,
                            before.lerp(after, 1. - a.timing * (1. - 0.12 / chord)),
                        );
                        misses[i] = skeleton.model_space(&pose)[node as usize]
                            .translation
                            .distance(p);
                    }
                }
            }
            for (slot, miss) in worst
                .iter_mut()
                .zip([misses[0], misses[1], feet[0], feet[1]])
            {
                if miss > slot.0 {
                    *slot = (miss, tick);
                }
            }
            poses.push(pose);
        }
        let mut out = og_anim::move_clip(&self.name, skeleton, &poses);
        out.events = self
            .cues
            .iter()
            .map(|(tick, name)| og_anim::ClipEvent {
                name: name.clone(),
                time: (*tick as f32 / MOVE_RATE).min(out.duration),
            })
            .collect();
        out.validate().map_err(|e| e.reason().to_string())?;
        let names = if self.weapon.is_some() {
            ["weapon", "off hand", "left foot", "right foot"]
        } else {
            ["left hand", "right hand", "left foot", "right foot"]
        };
        let missed: Vec<String> = names
            .iter()
            .zip(worst)
            .filter(|(_, (miss, _))| *miss >= 5e-4)
            .map(|(what, (miss, tick))| format!("{what} {:.1} mm at tick {tick}", miss * 1e3))
            .collect();
        Ok((out, missed))
    }

    pub(crate) fn ticks(&self) -> u32 {
        self.ticks
    }
}
