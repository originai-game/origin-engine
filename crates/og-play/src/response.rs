//! What a game answers a contact with ([`ContactResponse`]): which contacts
//! an answer is for and how the force of one becomes loudness, pitch, size.
//! The engine brings no sound and no look of its own.

use og_core::Reflect;
use og_core::glam::Vec2;

/// og.ContactResponse: one answer to the contacts of a kind between surfaces.
#[derive(Clone, Copy, Debug, PartialEq, Reflect)]
#[reflect(name = "og.ContactResponse")]
pub struct ContactResponse {
    /// The contacts it answers.
    #[reflect(variants = ["impact", "splash", "strike", "step"])]
    pub kind: u32,
    /// A surface tag one side has (0: any).
    #[reflect(name = "surfaceTag")]
    pub surface_tag: u32,
    /// A surface tag the other side has (0: any).
    #[reflect(name = "otherSurfaceTag")]
    pub other_surface_tag: u32,
    /// The least water over the contact.
    #[reflect(name = "waterDepth", min = 0, tunable)]
    pub water_depth: f32,
    /// What its force is.
    #[reflect(variants = ["impulse", "approach", "slip"])]
    pub by: u32,
    /// The least force it answers.
    #[reflect(min = 0, tunable)]
    pub weakest: f32,
    /// The force it answers in full.
    #[reflect(min = 0, default = 1, tunable)]
    pub strongest: f32,
    /// The power the share between the two is raised to.
    #[reflect(min = 0.01, max = 16, default = 1, tunable)]
    pub curve: f32,
    /// Its og.AudioEvent's gain, weakest and strongest.
    pub volume: Vec2,
    /// Its og.AudioEvent's playback rate, weakest and strongest.
    #[reflect(name = "playbackRate")]
    pub playback_rate: Vec2,
    /// The effect it plays.
    pub vfx: u64,
    /// The effect's size, weakest and strongest.
    pub scale: Vec2,
    /// The share of the effect's particles born, weakest and strongest.
    pub emission: Vec2,
    /// The effect's og.Vfx.priority.
    pub priority: i32,
    /// How loud agents hear it, weakest and strongest.
    pub loudness: Vec2,
    /// Contacts answered (written).
    pub answered: u32,
    /// Effects played (written).
    pub effects: u32,
}

impl Default for ContactResponse {
    fn default() -> Self {
        ContactResponse {
            kind: 0,
            surface_tag: 0,
            other_surface_tag: 0,
            water_depth: 0.0,
            by: BY_IMPULSE,
            weakest: 0.0,
            strongest: 1.0,
            curve: 1.0,
            volume: Vec2::ONE,
            playback_rate: Vec2::ONE,
            vfx: 0,
            scale: Vec2::ONE,
            emission: Vec2::ONE,
            priority: 0,
            loudness: Vec2::ZERO,
            answered: 0,
            effects: 0,
        }
    }
}

/// `ContactResponse.by`.
pub const BY_IMPULSE: u32 = 0;
pub const BY_APPROACH: u32 = 1;
pub const BY_SLIP: u32 = 2;

/// A contact as an answer sees it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Touch {
    pub kind: u32,
    pub tags: [u32; 2],
    pub water_depth: f32,
    pub impulse: f32,
    pub approach: f32,
    pub slip: f32,
}

impl ContactResponse {
    /// How closely it names the contact: first the water it asks for, then
    /// the surfaces, whichever side they are on (2 for both, 1 for one, 0 for
    /// any); `None` when it is not for it.
    fn names(&self, touch: &Touch) -> Option<(f32, u32)> {
        let water = self.water_depth.max(0.0);
        if self.kind != touch.kind || touch.water_depth < water {
            return None;
        }
        let fits = |own: u32, tag: u32| own == 0 || own == tag;
        let (a, b) = (self.surface_tag, self.other_surface_tag);
        let [s, t] = touch.tags;
        ((fits(a, s) && fits(b, t)) || (fits(a, t) && fits(b, s)))
            .then(|| (water, u32::from(a != 0) + u32::from(b != 0)))
    }

    /// The contact's force between `weakest` (0) and `strongest` (1),
    /// curved; `None` below `weakest`.
    fn share(&self, touch: &Touch) -> Option<f32> {
        let force = match self.by {
            BY_APPROACH => touch.approach.abs(),
            BY_SLIP => touch.slip,
            _ => touch.impulse,
        };
        if force.is_nan() || force < self.weakest {
            return None;
        }
        let range = self.strongest - self.weakest;
        if range <= 0.0 || force >= self.strongest {
            return Some(1.0);
        }
        Some(og_core::math::pow((force - self.weakest) / range, self.curve.max(0.01)).min(1.0))
    }
}

/// The value at `share` of the way from `ends.x` to `ends.y`, at least 0.
pub fn between(ends: Vec2, share: f32) -> f32 {
    (ends.x + (ends.y - ends.x) * share).max(0.0)
}

/// Which of `responses` answer `touch`, each with the force's share: those
/// that name its water and surfaces most closely, and of them those it is hard enough for.
pub fn answers(responses: &[ContactResponse], touch: &Touch) -> Vec<(usize, f32)> {
    let named: Vec<_> = responses.iter().map(|r| r.names(touch)).collect();
    let by_water = |a: &(f32, u32), b: &(f32, u32)| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1));
    let Some(closest) = named.iter().copied().flatten().max_by(by_water) else {
        return Vec::new();
    };
    (0..responses.len())
        .filter(|&i| named[i] == Some(closest))
        .filter_map(|i| Some((i, responses[i].share(touch)?)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn touch(tags: [u32; 2], impulse: f32) -> Touch {
        Touch {
            kind: 0,
            tags,
            water_depth: 0.0,
            impulse,
            approach: -3.0,
            slip: 0.5,
        }
    }

    #[test]
    fn the_closest_named_surfaces_answer_from_either_side_by_the_curve() {
        let of = |surface_tag, other_surface_tag| ContactResponse {
            surface_tag,
            other_surface_tag,
            weakest: 2.0,
            strongest: 10.0,
            curve: 2.0,
            ..ContactResponse::default()
        };
        // Any surface; stone (1); wood (2); wood on stone.
        let all = [of(0, 0), of(1, 0), of(0, 2), of(2, 1)];
        let who = |tags, impulse| -> Vec<usize> {
            let found = answers(&all, &touch(tags, impulse));
            found.iter().map(|a| a.0).collect()
        };
        assert_eq!(who([7, 8], 5.0), [0]);
        assert_eq!(who([7, 1], 5.0), [1]);
        assert_eq!(who([1, 2], 5.0), [3]);
        assert_eq!(who([2, 1], 5.0), [3]);
        // One of stone and one of wood both answer, the pair unnamed.
        let found = answers(&all[..3], &touch([1, 2], 6.0));
        assert_eq!(found, [(1, 0.25), (2, 0.25)]);
        // Too soft for the closest: nothing coarser speaks for it.
        assert!(who([1, 2], 1.9).is_empty());
        assert_eq!(answers(&all[..1], &touch([0, 0], 40.0)), [(0, 1.0)]);
        // A wood response needs wood, on one side, once.
        let twice = [of(2, 2)];
        assert!(answers(&twice, &touch([2, 1], 5.0)).is_empty());
        let other = ContactResponse {
            by: BY_APPROACH,
            ..of(0, 0)
        };
        let found = answers(&[other], &touch([0, 0], 0.0));
        assert_eq!(found, [(0, 1.0 / 64.0)]);
        assert_eq!(between(Vec2::new(0.2, 1.0), 0.25), 0.4);
    }

    #[test]
    fn water_over_a_contact_answers_before_the_ground_under_it() {
        let of = |surface_tag, water_depth| ContactResponse {
            surface_tag,
            water_depth,
            ..ContactResponse::default()
        };
        // Mud; a puddle and wading on any ground; a puddle on stone (1).
        let all = [of(2, 0.0), of(0, 0.01), of(0, 0.2), of(1, 0.01)];
        let who = |tag, water_depth| -> Vec<usize> {
            let wet = Touch {
                water_depth,
                ..touch([0, tag], 5.0)
            };
            answers(&all, &wet).iter().map(|a| a.0).collect()
        };
        assert_eq!(who(2, 0.0), [0]);
        assert_eq!(who(2, 0.009), [0]);
        assert_eq!(who(2, 0.01), [1]);
        assert_eq!(who(1, 0.1), [3]);
        assert_eq!(who(1, 0.2), [2]);
        assert!(who(1, 0.0).is_empty());
    }
}
