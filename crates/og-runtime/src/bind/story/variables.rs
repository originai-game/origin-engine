//! The story's variables and its saliency strategy.

use super::*;
use crate::host::wire::{self, WireValue};

pub fn og_story_set_saliency(world: u32, strategy: String) -> Result<(), String> {
    use og_story::yarn::saliency::Saliency;
    (|| {
        let strategy = match strategy.as_str() {
            "first" => Saliency::First,
            "best" => Saliency::Best,
            "bestLeastRecentlyViewed" => Saliency::BestLeastRecentlyViewed,
            "randomBestLeastRecentlyViewed" => Saliency::RandomBestLeastRecentlyViewed,
            "conditionalFirstWeighted" => Saliency::ConditionalFirstWeighted,
            _ => return Err(format!("unknown Yarn saliency strategy '{strategy}'")),
        };
        story(world, |_, s| s.saliency = strategy)
    })()
}

pub fn og_story_get(world: u32, name: String) -> Option<WireValue> {
    story_read(world, |lib, s| s.get(lib, &name))
        .ok()
        .flatten()
        .map(|v| match v {
            Val::Num(n) => WireValue::Number(n),
            Val::Bool(b) => WireValue::Bool(b),
            Val::Str(s) => WireValue::String(s),
        })
}

pub fn og_story_set(world: u32, name: String, value: &[u8]) -> Result<(), String> {
    (|| {
        let v = match wire::decode::<WireValue>(Some(value), "value")? {
            WireValue::Number(n) => Val::Num(n),
            WireValue::Bool(b) => Val::Bool(b),
            WireValue::String(s) => Val::Str(s),
            _ => return Err("a story variable is a number, a boolean or a string".into()),
        };
        story(world, |lib, s| s.set(lib, &name, v))
    })()
}

pub fn og_story_reset(world: u32) {
    let _ = story(world, |_, s| s.reset());
}
