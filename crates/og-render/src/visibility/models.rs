//! A model comes into a display's picture whole: while the mesh of one of
//! its parts is not uploaded, or a pipeline a part draws with is not made,
//! no pass draws any of them ([`Models`]). A crate's boards would otherwise
//! come after its dark inside, a person's body after their clothes.
//!
//! A model is the instances, rigid and skinned, that share an entity
//! ([`crate::SceneObjects::instance_keys`]). Each waits for its own parts
//! alone, and one a frame drew is never held again. There is no time limit:
//! a driver may compile for ten seconds. Only when nothing is compiling and
//! no mesh waits for its upload is a part still not made given up: the rest
//! of its model is drawn, and the log names it.
//!
//! Only what is new to the list is asked about. A frame whose models were
//! all drawn before compares the skinned instances' names, no more.

use crate::{InstanceFx, SceneObjects, SkinnedInstance};
use rustc_hash::{FxHashMap, FxHashSet};

/// The frames in a row with nothing to compile or upload after which a part
/// not made is given up. A pipeline may be asked for only once another is
/// made, each a frame later.
const IDLE_FRAMES: u32 = 8;

/// Whether the camera is to see nothing of an instance: wholly faded out,
/// or kept from it (bit 2 of its sightlines).
pub(crate) fn unseen(fx: &InstanceFx) -> bool {
    fx.hidden_steps() >= 255 || fx.sightlines & 4 != 0
}

/// Which models the frames drew, and which they hold.
#[derive(Default)]
pub(crate) struct Models {
    /// Per submitted instance, the model it was last drawn of; none where it
    /// was not drawn, or has no name.
    rigid: Vec<Option<u64>>,
    /// The skinned instances last drawn, by name.
    skinned: Vec<(u64, u32)>,
    /// The models new to the picture with a skinned part not made, and
    /// which part.
    skinned_late: FxHashMap<u64, u32>,
    /// The models the last frame held, each with a part that is not made.
    held: FxHashMap<u64, u32>,
    /// Those whose skinned instances it left out.
    left_out: FxHashSet<u64>,
    idle: u32,
    given_up: FxHashSet<u64>,
}

impl Models {
    /// Before a frame sorts its instances: which skinned parts of models new
    /// to the picture are not `made`. `idle`: nothing is compiling or waiting
    /// for its upload.
    pub fn begin(
        &mut self,
        objects: &SceneObjects,
        same_scene: bool,
        idle: bool,
        made: impl Fn(&SkinnedInstance) -> bool,
    ) {
        if !same_scene {
            *self = Models::default();
        }
        self.idle = match idle && !self.held.is_empty() {
            true => self.idle + 1,
            false => 0,
        };
        if self.idle >= IDLE_FRAMES {
            for (&model, part) in &self.held {
                log::warn!(
                    "og-render: part {part} of entity {model} cannot be drawn: its mesh or a pipeline it draws with is not made, and nothing is left to compile or upload; the rest of its model is drawn without it"
                );
                self.given_up.insert(model);
            }
        }
        self.skinned_late.clear();
        if self.held.is_empty() && self.skinned == objects.skinned_keys {
            return;
        }
        let drawn: FxHashSet<u64> = self.skinned.iter().map(|k| k.0).collect();
        for (s, &(model, part)) in objects.skinned_instances.iter().zip(&objects.skinned_keys) {
            if !drawn.contains(&model)
                && !self.given_up.contains(&model)
                && !unseen(&s.fx)
                && !self.skinned_late.contains_key(&model)
                && !made(s)
            {
                self.skinned_late.insert(model, part);
            }
        }
    }

    /// Whether the rigid instance at `i` was last drawn of `model`.
    pub fn drew(&self, i: usize, model: u64) -> bool {
        self.rigid.get(i) == Some(&Some(model))
    }

    /// The models rigid instances were last drawn of.
    pub fn drawn(&self) -> FxHashSet<u64> {
        self.rigid.iter().flatten().copied().collect()
    }

    /// A part `model` waits for: a skinned one, else the one `rigid` finds.
    pub fn late(&self, model: u64, rigid: impl FnOnce() -> Option<u32>) -> Option<u32> {
        if self.given_up.contains(&model) {
            return None;
        }
        self.skinned_late.get(&model).copied().or_else(rigid)
    }

    /// The frame has `n` rigid instances, those of `visited` drawn of the
    /// model `of` answers; the others as they were.
    pub fn note(
        &mut self,
        n: usize,
        visited: impl Iterator<Item = usize>,
        of: impl Fn(usize) -> Option<u64>,
    ) {
        self.rigid.resize(n, None);
        for i in visited {
            self.rigid[i] = of(i);
        }
    }

    /// The frame holds the models of `rigid`, whose instances it left out,
    /// and those with a skinned part not made.
    pub fn hold(&mut self, objects: &SceneObjects, rigid: FxHashMap<u64, u32>) {
        self.held = rigid;
        self.held.extend(self.skinned_late.drain());
        self.left_out.clear();
        if self.held.is_empty() && self.skinned == objects.skinned_keys {
            return;
        }
        let drawn: FxHashSet<u64> = self.skinned.iter().map(|k| k.0).collect();
        self.skinned.clear();
        for (s, k) in objects.skinned_instances.iter().zip(&objects.skinned_keys) {
            if self.held.contains_key(&k.0) && !drawn.contains(&k.0) {
                self.left_out.insert(k.0);
            } else if !unseen(&s.fx) {
                self.skinned.push(*k);
            }
        }
    }

    /// Whether the frame leaves out the skinned instance at `i`.
    pub fn leaves_out(&self, objects: &SceneObjects, i: usize) -> bool {
        !self.left_out.is_empty()
            && (objects.skinned_keys.get(i)).is_some_and(|k| self.left_out.contains(&k.0))
    }
}
