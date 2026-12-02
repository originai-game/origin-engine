//! What the water is made of ([`WaterMedium`]): how much of each colour it
//! absorbs and scatters per metre ([`WaterOptics`]), the one optical model
//! of every body (Beer–Lambert along the light's path, single scattering
//! of the sun and the sky; water_optics.wgsl), and the fog it makes around
//! an eye under its surface.
//!
//! The presets' coefficients are per metre at about 600, 550 and 450 nm:
//! pure water's absorption (Pope & Fry 1997) with what each kind of water
//! carries on top, its dissolved organic matter (yellow substance, which
//! absorbs the blue), its algae and its sediment (which scatter); the
//! molecular scattering after Morel (1974).

use glam::Vec3;

/// What a body's water absorbs and scatters per metre (1/m, linear rgb).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WaterOptics {
    pub absorption: Vec3,
    pub scattering: Vec3,
}

/// The kinds of water.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum WaterMedium {
    /// The open ocean: the clearest water, deep blue.
    #[default]
    Ocean,
    /// Water near a coast: green with algae and dissolved matter, a little
    /// silt.
    Coastal,
    /// A temperate lake: clear, its dissolved matter turning the deep
    /// green-brown.
    Lake,
    /// A river: sediment and humus, opaque within a couple of metres.
    River,
    /// Glacial melt: rock flour scatters it a milky turquoise.
    Glacial,
    /// A swamp or a muddy pool.
    Murky,
}

impl WaterMedium {
    /// Its absorption and scattering.
    pub fn optics(self) -> WaterOptics {
        let (a, b) = match self {
            WaterMedium::Ocean => ([0.25, 0.065, 0.022], [0.004, 0.006, 0.012]),
            WaterMedium::Coastal => ([0.30, 0.09, 0.08], [0.05, 0.06, 0.06]),
            WaterMedium::Lake => ([0.35, 0.10, 0.12], [0.03, 0.035, 0.035]),
            WaterMedium::River => ([0.45, 0.20, 0.22], [0.10, 0.11, 0.10]),
            WaterMedium::Glacial => ([0.27, 0.07, 0.05], [0.18, 0.22, 0.26]),
            WaterMedium::Murky => ([0.80, 0.55, 0.50], [0.35, 0.32, 0.25]),
        };
        WaterOptics {
            absorption: Vec3::from(a),
            scattering: Vec3::from(b),
        }
    }
}

impl WaterOptics {
    /// How much light it takes out per metre (absorbed or scattered).
    pub fn extinction(&self) -> Vec3 {
        self.absorption + self.scattering
    }

    /// The fog around an eye under the surface: its colour (the share of
    /// the light a metre of it scatters rather than absorbs, the single
    /// scattering albedo, under a white light) and its density, the mean
    /// extinction per metre.
    pub fn underwater_fog(&self) -> (Vec3, f32) {
        let ext = self.extinction().max(Vec3::splat(1e-4));
        let albedo = self.scattering / ext;
        (albedo, (ext.x + ext.y + ext.z) / 3.0)
    }
}
