//! The weather a frame draws, from the weather drawn in the tick
//! (`og_env::weather::DrawnWeather`, its physical facts): what a weather is
//! made of (`preset`: its deck of cloud, the towers its lightning builds,
//! the stuff of its air and what falls in it, as numbers a scene writes;
//! the engine's named weathers are presets of them), the facts
//! turned into clouds, fog and the sun through its air (`drive`), what
//! falls as particles (`precipitation`), what it leaves on the lit surfaces
//! (`surface`), its lightning (`lightning`) and where a roof keeps it off
//! (`shelter`). The runtime places the particles over the camera each
//! frame; they are simulated by the renderer from the tick like every
//! particle system.

mod drive;
mod lightning;
mod precipitation;
mod preset;
mod shelter;
mod surface;

pub use drive::*;
pub use lightning::*;
pub use og_env::weather::{DrawnWeather, WeatherFacts, WeatherForm, WeatherKind};
pub use precipitation::Precipitation;
pub use preset::{Air, Deck, Fall, WeatherBody};
pub(crate) use shelter::*;
pub use surface::*;
