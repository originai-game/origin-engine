//! What the scenes stand in: the shared set dressing ([`kit`]), the
//! committed assets ([`assets`]), the places scenes are set in (the shrine
//! [`court`], the [`colonnade`], the old town's [`square`], the
//! [`island`], the materials' [`showroom`], the [`ruins`] about them, what they stand on:
//! [`ground`]), their lighting ([`light`]) and skies ([`sky`]), and the
//! pieces several scenes build from: procedural [`textures`], [`mesh`]
//! helpers, glTF [`models`], the plants the cook grows ([`plants`], native
//! only), the test font ([`text`]), 2D [`sprites`], the [`campfire`], the
//! crowds' [`walker`], the grading stack ([`grade`]) and the scene
//! [`clock`].

pub mod assets;
pub mod campfire;
pub mod clock;
pub mod colonnade;
pub mod court;
pub mod grade;
pub mod ground;
pub mod island;
pub mod kit;
pub mod light;
pub mod mesh;
pub mod models;
#[cfg(not(target_arch = "wasm32"))]
pub mod plants;
pub mod ruins;
pub mod showroom;
pub mod sky;
pub mod sprites;
pub mod square;
pub mod text;
pub mod textures;
pub mod walker;
