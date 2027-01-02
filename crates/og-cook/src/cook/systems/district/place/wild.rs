//! Wild land: a [`desert`] or an [`island`], with no building of its own, for
//! others to lie on.

use super::*;
use crate::cook::systems::district::terrain::Relief;

/// A wild land laid out.
pub(crate) trait Wild: Sync {
    /// The content ID of its ground.
    fn terrain(&self) -> &str;
    /// The textures of its land, by the suffix of each and what `file.surface`
    /// makes it of.
    fn surfaces(&self, seed: u32) -> Vec<(&'static str, Value)>;
    /// Its ground, as `file.terrain` takes it.
    fn land(&self, rel: &str, seed: u32) -> Value;
    /// All that grows and lies on `relief`, the ground its terrain leaves it,
    /// but on the ground others have `built` on.
    fn build(
        &self,
        rel: &str,
        d: &PlaceInput,
        relief: &Relief,
        built: &[Vec<DVec2>],
    ) -> Result<Output, String>;
}

/// The wild land `rel` laid out as `d` says; none when `d` asks for none.
pub(crate) fn plan(rel: &str, d: &PlaceInput) -> Result<Option<Box<dyn Wild>>, String> {
    Ok(Some(match d.r#use {
        Use::Desert => Box::new(desert::plan(rel, d)?),
        Use::Island => Box::new(island::plan(rel, d)?),
        _ => return Ok(None),
    }))
}

/// Refuses what a building has and wild land has not.
pub(super) fn unsaid(d: &PlaceInput) -> Result<(), String> {
    for (said, what) in [
        (d.size.is_some(), "size (its land has one: land.size)"),
        (d.storeys.is_some(), "storeys"),
        (d.rooms.is_some(), "rooms"),
        (d.make.is_some(), "make"),
        (d.materials.is_some(), "materials"),
        (d.plan.is_some(), "plan"),
        (!d.models.is_empty(), "models"),
    ] {
        if said {
            let of = if d.r#use == Use::Desert {
                "a desert"
            } else {
                "an island"
            };
            return Err(format!("{of} has no {what}"));
        }
    }
    Ok(())
}
