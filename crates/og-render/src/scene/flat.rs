//! The flat look: what a 2D project draws with in place of the defaults (a
//! 3D project's, [`crate::PostEffects`]). og-runtime starts a 2D world's
//! settings at it and resolves a 2D project's [`crate::Antialias::Tier`] to
//! [`crate::Antialias::FLAT`]; its `default_look` test holds the two equal.

use super::*;

impl crate::Antialias {
    /// What [`crate::Antialias::Tier`] is in a 2D project: 4x MSAA, sharp
    /// sprites and text without TAA's jitter and history, which soften
    /// nearest-sampled pixel art.
    pub const FLAT: crate::Antialias = crate::Antialias::Msaa4;
}

impl Background {
    /// What a camera shows where no sky is drawn until it is given its own
    /// colour (the API's Camera.background): a blue so dark it reads as
    /// black.
    pub const BLANK: Background = Background::Color(Vec3::new(0.00699, 0.00803, 0.01096));
}

impl RenderScene {
    /// The flat look over the defaults: sprite and text colours come out as
    /// authored. No sky (the background is [`Background::BLANK`] until the
    /// caller sets its own), a fixed exposure of 0 EV, no tone curve, and no
    /// bloom, ambient occlusion, screen-space reflections or global
    /// illumination. Sets the camera's exposure, so call it once the camera
    /// is placed.
    pub fn flat(&mut self) {
        let post = &mut self.look.post;
        post.bloom = None;
        post.tonemap = Tonemap::None;
        post.ao = None;
        post.ssr = None;
        post.gi = None;
        post.gi_probes = None;
        self.frame.camera.exposure = Exposure::Manual { ev: 0.0 };
        self.lighting.environment.background = Background::BLANK;
    }
}
