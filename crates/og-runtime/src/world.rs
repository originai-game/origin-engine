//! The world's content and its persistence: cooked and uncooked loads and
//! scene spawning ([`assets`], [`uncooked`], [`prefab`]), streaming
//! ([`stream`]), the tiles of a generated world ([`tiles`]), the moving origin ([`origin`]), the regions' shape
//! ([`region`]) and saves ([`save`]).

pub(crate) mod assets;
pub(crate) mod buildings;
pub(crate) mod builds;
pub(crate) mod data;
pub(crate) mod making;
pub(crate) mod origin;
pub(crate) mod prefab;
pub(crate) mod region;
pub(crate) mod save;
pub(crate) mod scenes;
pub(crate) mod stream;
pub(crate) mod tiles;
pub(crate) mod uncooked;
