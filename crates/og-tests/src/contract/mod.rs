//! Scenes built only for tests to assert on, never reviewed by eye: the
//! particle determinism fixture ([`particles`]), the GI room the
//! presentation tests capture ([`room`]), the dim scene the exposure test
//! meters ([`exposure`]), and the browser's checks of scatter copies and
//! TAAU under motion ([`scatter`], [`taau`]).

pub mod exposure;
pub mod particles;
pub mod room;
pub mod scatter;
pub mod taau;
