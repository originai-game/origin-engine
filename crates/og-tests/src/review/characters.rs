//! Characters: skinning, per-instance effects, skinned culling, crowds.

use crate::registry::{SceneDef, Tier};

mod crowds;
pub(crate) mod kraken;

pub const SCENES: &[SceneDef] = &[
    SceneDef::new("characters-fx", kraken::characters_fx),
    SceneDef::new("characters-culling", crowds::characters_culling),
    SceneDef::new("characters-crowd", crowds::characters_crowd).tiers(&[Tier::Compat]),
];
