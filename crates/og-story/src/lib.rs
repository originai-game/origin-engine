//! Origin Engine stories: native dialogues and quests from checked TS
//! declarations or explicit Yarn imports, their
//! expressions, and the story a world keeps. Pure logic over og-core: the
//! runtime's og.story module mounts it on a world, saves it as a state
//! block and sends its events. Deterministic: a story draws only from its
//! own og.Rng stream (og.Rng's fork "story"), counts timers in ticks and
//! does arithmetic in IEEE `f64` alone.
//!
//! | Module | What it holds |
//! |---|---|
//! | [`expr`] | [`Expr`], [`Val`]: conditions and values |
//! | [`asset`] | [`Dialogue`], [`Quest`]: native codec and validation |
//! | [`story`] | [`Story`], [`Library`]: conversations, quests, variables, event-counted objectives |
//! | [`bark`] | barks and ambient lines: requests, cooldowns, priority |
//! | [`graph`] | [`Dialogue::graph`]: its nodes and where each may lead |
//! | [`save`] | [`Story::save`], [`Story::load`] |

pub mod asset;
pub mod bark;
pub mod expr;
pub mod graph;
pub mod save;
pub mod story;
pub mod yarn;

pub use asset::{
    Bark, Check, Choice, Dialogue, Line, NARRATOR, Node, Objective, Quest, QuestOp, Reward,
    Speaker, Stage, Step, Text, VarDecl,
};
pub use bark::{Ambient, Request, Said};
pub use expr::{Expr, Val};
pub use story::{
    Conv, DYNAMIC_NODE, Event, Library, QuestState, Read, Roll, Say, Shown, Story, Wait,
};
