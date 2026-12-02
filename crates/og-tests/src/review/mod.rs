//! The reviewed scenes, one module per subsystem: each declares its
//! scenes ([`crate::registry::SceneDef`]) beside their builders, the
//! scenes every target draws in `SCENES` and those whose content the cook
//! makes (native only) in `NATIVE`.

use crate::registry::SceneDef;

pub mod aa;
pub mod assets;
pub mod characters;
pub mod clouds;
pub mod fx;
pub mod geometry;
pub mod gi;
pub mod ibl;
pub mod lights;
pub mod materials;
pub mod meshlet;
pub mod post;
pub mod reflect;
pub mod shadows;
pub mod showcase;
pub mod sim;
pub mod sky;
pub mod stylise;
pub mod terrain;
pub mod two_d;
pub mod ui;
pub mod vegetation;
pub mod views;
pub mod water;
pub mod weather;

/// Every target's scenes, by subsystem.
pub const SCENES: &[&[SceneDef]] = &[
    showcase::SCENES,
    aa::SCENES,
    post::SCENES,
    shadows::SCENES,
    lights::SCENES,
    gi::SCENES,
    reflect::SCENES,
    ibl::SCENES,
    materials::SCENES,
    views::SCENES,
    characters::SCENES,
    sky::SCENES,
    clouds::SCENES,
    weather::SCENES,
    water::SCENES,
    terrain::SCENES,
    vegetation::SCENES,
    fx::SCENES,
    sim::SCENES,
    two_d::SCENES,
    ui::SCENES,
    stylise::SCENES,
    geometry::SCENES,
];

/// The scenes whose content the cook makes.
#[cfg(not(target_arch = "wasm32"))]
pub const NATIVE: &[&[SceneDef]] = &[
    gi::NATIVE,
    reflect::NATIVE,
    clouds::NATIVE,
    vegetation::NATIVE,
    meshlet::NATIVE,
    two_d::NATIVE,
    ui::NATIVE,
    geometry::NATIVE,
    assets::NATIVE,
];

#[cfg(target_arch = "wasm32")]
pub const NATIVE: &[&[SceneDef]] = &[];
