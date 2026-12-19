//! A `file.move`: where a weapon goes tick by tick, solved on the skeleton
//! of each model that names it (`animation.moves`) into a clip of that
//! model. Its tracks are read by the sampler glTF channels are, at
//! `tick / 60` seconds; `og_anim::solve_move_tick` turns the limbs.
use super::*;
use crate::cook::source_schemas::media::clips as input;
use og_anim::{MOVE_RATE, MoveGoal, MoveMiss, MoveRig, Trs};
use og_core::glam::{Quat, Vec3};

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
        let interpolation = match interpolation {
            None | Some(input::MoveInterpolation::Linear) => interpolation::LINEAR,
            Some(input::MoveInterpolation::Step) => interpolation::STEP,
            Some(input::MoveInterpolation::CubicSpline) => interpolation::CUBICSPLINE,
        };
        let cubic = interpolation == interpolation::CUBICSPLINE;
        let stride = if cubic { 3 * lanes } else { lanes };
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
            let value = &key.values[if cubic { lanes } else { 0 }..][..lanes];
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

/// A checked move, not yet on a skeleton.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Move {
    pub(crate) name: String,
    ticks: u32,
    stance: Option<String>,
    /// The weapon's node, where it is, how it is turned and its arm's pole.
    weapon: (String, Track, Track, Option<Track>),
    /// The other hand's node, what it holds, how it is turned and its pole.
    off: Option<(String, Vec3, Quat, Option<Track>)>,
    feet: [Option<Track>; 2],
    /// A node, whether the keys turn it (else move it), and the keys.
    body: Vec<(String, bool, Track)>,
    cues: Vec<(u32, String)>,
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
        let weapon = (
            d.weapon.node.clone(),
            track("weapon.position", &d.weapon.position, 3)?,
            track("weapon.rotation", &d.weapon.rotation, 4)?,
            pole("weapon.pole", &d.weapon.pole)?,
        );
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
        if off.as_ref().is_some_and(|o| o.0 == weapon.0) {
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
        let (weapon, position, rotation, weapon_pole) = &self.weapon;
        let off = match &self.off {
            Some((name, at, turned, _)) => Some((node(name)?, *at, *turned)),
            None => None,
        };
        let rig = MoveRig::humanoid(skeleton, map, node(weapon)?, off)?;
        let off_pole = self.off.as_ref().and_then(|o| o.3.as_ref());
        let body: Vec<(usize, bool, &Track)> = self
            .body
            .iter()
            .map(|(name, turns, keys)| Ok((node(name)? as usize, *turns, keys)))
            .collect::<Result<_, String>>()?;
        for side in 0..2 {
            if self.feet[side].is_some() && rig.legs[side].is_none() {
                return Err(format!(
                    "feet.{}: the skeleton has no such leg of two bones",
                    ["left", "right"][side]
                ));
            }
        }
        let mut worst = [(0.0f32, 0u32); 4];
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
            let goal = MoveGoal {
                weapon: (position.point(tick), rotation.turn(tick)),
                poles: [weapon_pole.as_ref(), off_pole].map(|p| p.map(|p| p.point(tick))),
                feet: [0, 1].map(|side| self.feet[side].as_ref().map(|f| f.point(tick))),
            };
            let MoveMiss { weapon, off, feet } =
                og_anim::solve_move_tick(skeleton, &rig, &mut pose, &goal);
            for (slot, miss) in worst.iter_mut().zip([weapon, off, feet[0], feet[1]]) {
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
        let missed: Vec<String> = ["weapon", "off hand", "left foot", "right foot"]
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
