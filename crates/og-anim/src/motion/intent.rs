//! The intent API: game code says what each
//! character should reach next, as a [`Goal`] (one to four target poses
//! placed in the world), and [`Motion`] fills in the motion from the frames
//! each character last generated, a span at a time, many characters in one
//! batch, chained.
//!
//! ```ignore
//! let mut motion = Motion::default();
//! let hero = motion.add(standing);                                  // its last four frames
//! motion.push(hero, Goal::placed(&walk_pose, [3.0, 4.0], 1.57));     // a pose, where, facing
//! motion.generate(&model, 30);                                       // or generate_gpu(&mut gpu, 30)
//! while let Some(frame) = motion.pop(hero) { /* 30 Hz frames: a pose and its foot contacts */ }
//! ```
//!
//! Poses are presentation (§2.4): the simulation moves the character, the
//! goals follow it, and nothing here feeds back into a tick.

use std::collections::VecDeque;

use crate::motion::Model;
use crate::motion::contract::{
    FRAMES, LEFT_LEG, MOTION_CONTACTS, MOTION_FEATURES, Pose, RIGHT_LEG, Request, encode, heading,
    mat_mul, mat_vec, rot_y, valid_frames,
};
use crate::motion::gpu::{Gpu, GpuError};
use crate::motion::{Alignment, Generation, Inputs, decode_frame};

/// What a character reaches next: one to four consecutive target poses (30
/// Hz) in the world, and the token counts the generation may take (empty
/// for the model's default, 8 to 14: 1 to 1.7 s).
#[derive(Clone, Debug, PartialEq)]
pub struct Goal {
    pub targets: Vec<Pose>,
    pub token_counts: Vec<usize>,
    /// The caller's own mark, carried to every frame generated toward it
    /// ([`Frame::tag`]): which library pose it asked for, say.
    pub tag: u32,
}

impl Goal {
    /// `poses` (one to four consecutive frames, anywhere: a library's pose)
    /// moved so that the first frame's hips stand over `at` (world x, z)
    /// and it faces `heading` (radians; 0 is +Z, π/2 is +X).
    pub fn placed(poses: &[Pose], at: [f32; 2], heading_to: f32) -> Goal {
        assert!(
            (1..=4).contains(&poses.len()),
            "a goal has one to four target poses"
        );
        let first = &poses[0];
        let from = heading(first.positions[RIGHT_LEG], first.positions[LEFT_LEG]);
        let turn = rot_y(heading_to - from);
        let ground = [first.positions[0][0], 0.0, first.positions[0][2]];
        let targets = poses
            .iter()
            .map(|p| Pose {
                positions: p.positions.map(|q| {
                    let v = mat_vec(&turn, [q[0] - ground[0], q[1], q[2] - ground[2]]);
                    [v[0] + at[0], v[1], v[2] + at[1]]
                }),
                rotations: p.rotations.map(|r| mat_mul(&turn, &r)),
            })
            .collect();
        Goal {
            targets,
            token_counts: Vec::new(),
            tag: 0,
        }
    }

    /// [`Goal::placed`] reached in passing: each later frame's hips stand
    /// `velocity` (world x, z, m/s) further on, a frame apart (30 Hz). The
    /// library's gait frames step in place, and the model reads the speed
    /// it should arrive at from the travel between a goal's frames: placed
    /// as they are, it is asked to stop in mid-stride at every goal, and
    /// lunges and brakes its way along instead of walking.
    pub fn travelling(poses: &[Pose], at: [f32; 2], heading_to: f32, velocity: [f32; 2]) -> Goal {
        let mut goal = Goal::placed(poses, at, heading_to);
        for (k, t) in goal.targets.iter_mut().enumerate() {
            let s = k as f32 / crate::motion::contract::SAMPLE_RATE;
            let (dx, dz) = (
                at[0] + velocity[0] * s - t.positions[0][0],
                at[1] + velocity[1] * s - t.positions[0][2],
            );
            for q in &mut t.positions {
                q[0] += dx;
                q[2] += dz;
            }
        }
        goal
    }
}

/// One generated frame of a character: its world pose and the model's foot
/// contacts (left heel, left toe, right heel, right toe; above 0.5 is on
/// the ground).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub pose: Pose,
    pub contacts: [f32; 4],
    /// The [`Goal::tag`] of the goal it was generated toward.
    pub tag: u32,
    /// Its place among that goal's frames, from 0 (30 Hz).
    pub index: u32,
}

#[derive(Clone, Debug)]
struct Character {
    /// The last four frames generated: the next generation starts from them.
    context: [Pose; 4],
    goals: VecDeque<Goal>,
    frames: VecDeque<Frame>,
    revision: u64,
}

/// The characters a model animates, their goals and their generated frames.
#[derive(Clone, Debug, Default)]
pub struct Motion {
    characters: Vec<Character>,
}

/// The characters of one generation and their requests, encoded.
#[derive(Clone, Debug)]
pub struct Batch {
    pub characters: Vec<usize>,
    pub inputs: Inputs,
    pub alignments: Vec<Alignment>,
    revisions: Vec<u64>,
}

impl Batch {
    /// The revision recorded for `character` when this batch was built, if present.
    pub fn revision_of(&self, character: usize) -> Option<u64> {
        self.characters
            .iter()
            .position(|&c| c == character)
            .map(|i| self.revisions[i])
    }
}

impl Motion {
    /// A character standing in its four most recent frames (30 Hz, oldest
    /// first); answers its index.
    pub fn add(&mut self, recent: [Pose; 4]) -> usize {
        self.characters.push(Character {
            context: recent,
            goals: VecDeque::new(),
            frames: VecDeque::new(),
            revision: 0,
        });
        self.characters.len() - 1
    }

    /// Queues a goal after the character's others: each generation takes
    /// one, and a character with none holds its last frame.
    pub fn push(&mut self, character: usize, goal: Goal) {
        self.characters[character].goals.push_back(goal);
    }

    /// Drops queued goals and cancels their in-flight generation. Frames
    /// already accepted stay; a stale completion cannot consume a new goal.
    pub fn clear_goals(&mut self, character: usize) {
        let ch = &mut self.characters[character];
        ch.goals.clear();
        ch.revision = ch.revision.wrapping_add(1);
    }

    /// Drops the character's queued frames and goals and cancels their
    /// in-flight generation: its next generation starts from `recent`, its
    /// four most recent frames (oldest first), say the last ones it keeps
    /// of its queue. For a plan the queued frames no longer follow (a jump
    /// that starts before they end).
    pub fn restart(&mut self, character: usize, recent: [Pose; 4]) {
        let ch = &mut self.characters[character];
        ch.frames.clear();
        ch.context = recent;
        self.clear_goals(character);
    }

    /// Keeps at most `keep` queued frames of `character`, dropping later ones
    /// and any pending or in-flight goals: the next generation continues from
    /// the last four kept frames (back-filled from `recent` when fewer than
    /// four remain). Returns the last kept frame's tag, if any.
    pub fn trim(&mut self, character: usize, keep: usize, recent: &[Pose]) -> Option<u32> {
        let ch = &mut self.characters[character];
        if ch.frames.len() > keep {
            ch.frames.truncate(keep);
            let mut tail: Vec<Pose> = recent.to_vec();
            tail.extend(ch.frames.iter().map(|f| f.pose));
            if !tail.is_empty() {
                let n = tail.len();
                ch.context = std::array::from_fn(|i| tail[(n + i).saturating_sub(4).min(n - 1)]);
            }
        }
        let last_tag = ch.frames.back().map(|f| f.tag);
        self.clear_goals(character);
        last_tag
    }

    /// Goals the character has not started.
    pub fn goals(&self, character: usize) -> usize {
        self.characters[character].goals.len()
    }

    /// The last four frames of `character` that its next generation starts
    /// from (oldest first, 30 Hz).
    pub fn context(&self, character: usize) -> &[Pose; 4] {
        &self.characters[character].context
    }

    /// Generated frames the character has not shown.
    pub fn queued(&self, character: usize) -> usize {
        self.characters[character].frames.len()
    }

    /// The character's next frame to show.
    pub fn pop(&mut self, character: usize) -> Option<Frame> {
        self.characters[character].frames.pop_front()
    }

    /// The characters it holds.
    pub fn len(&self) -> usize {
        self.characters.len()
    }

    /// Whether it holds none.
    pub fn is_empty(&self) -> bool {
        self.characters.is_empty()
    }

    /// The next generation: every character with a goal and fewer than
    /// `lookahead` frames queued, `None` when there is none.
    pub fn batch(&self, lookahead: usize) -> Option<Batch> {
        self.batch_where(lookahead, |_| true)
    }

    /// [`Motion::batch`] of the characters `keep` keeps.
    pub fn batch_where(&self, lookahead: usize, keep: impl Fn(usize) -> bool) -> Option<Batch> {
        let characters: Vec<usize> = (0..self.characters.len())
            .filter(|&c| {
                let ch = &self.characters[c];
                keep(c) && !ch.goals.is_empty() && ch.frames.len() < lookahead
            })
            .collect();
        if characters.is_empty() {
            return None;
        }
        let requests: Vec<Request> = characters
            .iter()
            .map(|&c| {
                let ch = &self.characters[c];
                let goal = &ch.goals[0];
                Request {
                    context: &ch.context,
                    targets: &goal.targets,
                    token_counts: &goal.token_counts,
                }
            })
            .collect();
        let (inputs, alignments) = encode(&requests);
        Some(Batch {
            revisions: characters
                .iter()
                .map(|&c| self.characters[c].revision)
                .collect(),
            characters,
            inputs,
            alignments,
        })
    }

    /// Takes a batch's generation: each character's frames after its
    /// context are queued, its goal is done, and its next generation starts
    /// from the last four.
    pub fn accept(&mut self, batch: &Batch, generation: &Generation) {
        let per = FRAMES * MOTION_FEATURES;
        for i in 0..batch.characters.len() {
            let motion = &generation.motion[i * per..(i + 1) * per];
            self.accept_character(batch, i, generation.counts[i], motion);
        }
    }

    /// The current revision of `character`, incremented on goal reset/restart.
    pub fn revision(&self, character: usize) -> u64 {
        self.characters[character].revision
    }

    /// Whether the batch's character `i` still asks for what the batch
    /// generates: no [`Motion::clear_goals`] or [`Motion::restart`] since.
    pub fn is_current(&self, batch: &Batch, i: usize) -> bool {
        self.characters[batch.characters[i]].revision == batch.revisions[i]
    }

    /// [`Motion::accept`] for the batch's character `i` alone: its token
    /// count and its `[64,366]` motion (`glue::finish_character`).
    pub fn accept_character(&mut self, batch: &Batch, i: usize, count: u32, motion: &[f32]) {
        let ch = &mut self.characters[batch.characters[i]];
        if ch.revision != batch.revisions[i] {
            return;
        }
        let tag = ch.goals.pop_front().map_or(0, |g| g.tag);
        let valid = valid_frames(count as usize);
        // The first valid frame is the context's last, already shown.
        let mut recent: Vec<Pose> = ch.context.to_vec();
        for (index, f) in (valid.start + 1..valid.end).enumerate() {
            let frame = &motion[f * MOTION_FEATURES..(f + 1) * MOTION_FEATURES];
            let pose = decode_frame(frame, &batch.alignments[i]);
            ch.frames.push_back(Frame {
                pose,
                contacts: std::array::from_fn(|k| frame[MOTION_CONTACTS.start + k]),
                tag,
                index: index as u32,
            });
            recent.push(pose);
        }
        ch.context = std::array::from_fn(|k| recent[recent.len() - 4 + k]);
    }

    /// One generation on the CPU ([`Motion::batch`], then
    /// [`Motion::accept`]); answers how many characters it moved.
    pub fn generate(&mut self, model: &Model, lookahead: usize) -> usize {
        let Some(batch) = self.batch(lookahead) else {
            return 0;
        };
        let generation = model.generate(&batch.inputs);
        self.accept(&batch, &generation);
        batch.characters.len()
    }

    /// One generation on the GPU.
    pub async fn generate_gpu(
        &mut self,
        gpu: &mut Gpu,
        lookahead: usize,
    ) -> Result<usize, GpuError> {
        let Some(batch) = self.batch(lookahead) else {
            return Ok(0);
        };
        let generation = gpu.generate(&batch.inputs).await?;
        self.accept(&batch, &generation);
        Ok(batch.characters.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::motion::contract::JOINTS;

    fn pose(x: f32) -> Pose {
        Pose {
            positions: [[x, 0.9, 0.0]; JOINTS],
            rotations: [[[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]; JOINTS],
        }
    }

    #[test]
    fn a_travelling_goal_moves_on_at_its_velocity() {
        // A gait's library frames step in place, 0.3 m to the side.
        let frames = [pose(0.3), pose(0.3), pose(0.3)];
        let goal = Goal::travelling(&frames, [2.0, 5.0], 0.0, [0.6, 1.5]);
        for (k, t) in goal.targets.iter().enumerate() {
            let s = k as f32 / 30.0;
            let hips = t.positions[0];
            assert!(
                (hips[0] - (2.0 + 0.6 * s)).abs() < 1e-5
                    && (hips[2] - (5.0 + 1.5 * s)).abs() < 1e-5,
                "frame {k} stands at {hips:?}"
            );
            assert_eq!(hips[1], 0.9, "its height is the pose's");
        }
    }

    #[test]
    fn trim_keeps_tail_updates_context_and_cancels_stale_goals() {
        let mut motion = Motion::default();
        let ch = motion.add([pose(0.0); 4]);
        for i in 1..=10 {
            motion.characters[ch].frames.push_back(Frame {
                pose: pose(i as f32),
                contacts: [0.0; 4],
                tag: if i <= 5 { 1 } else { 2 },
                index: i as u32,
            });
        }
        motion.push(ch, Goal::placed(&[pose(10.0)], [0.0, 0.0], 0.0));
        let rev_before = motion.revision(ch);

        let last_tag = motion.trim(ch, 5, &[pose(-1.0)]);

        assert_eq!(motion.queued(ch), 5);
        assert_eq!(motion.goals(ch), 0);
        assert_eq!(last_tag, Some(1));
        assert_ne!(motion.revision(ch), rev_before);
        let ctx_x: Vec<f32> = motion.characters[ch]
            .context
            .iter()
            .map(|p| p.positions[0][0])
            .collect();
        assert_eq!(ctx_x, vec![2.0, 3.0, 4.0, 5.0]);
    }
}
