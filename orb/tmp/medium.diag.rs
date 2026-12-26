//! What the water is made of ([`WaterMedium`]): how much of each colour it
//! absorbs and scatters per metre ([`WaterOptics`]), the one optical model
//! of every body (Beer–Lambert along the light's path, the sun's, the
//! sky's and the local lights' light scattered once and many times;
//! water_light.wgsl, water_optics.wgsl), and of the view under its
//! surface (underwater.rs).
//!
//! The presets' coefficients are per metre at about 600, 550 and 450 nm, of
//! waters measured. The sea's two are Jerlov's types IA and 1C (Solonenko &
//! Mobley 2015). The inland ones are pure water's (Pope & Fry 1997; Smith &
//! Baker 1981) with what each carries on top: its dissolved matter's
//! absorption at 440 nm, falling by 0.017 a nanometre, its particles', by
//! 0.011, and half a square metre of scattering a gram of them (Babin et al.
//! 2003), as the square root of the wavelength less.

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
        if let Some(tss) = std::env::var("OG_SKIP").ok().and_then(|s| s.strip_prefix("tss=").and_then(|s| s.parse::<f32>().ok())) {
            // dissolved matter, particles' absorption and scattering at the preset's own load, and that load as told
            let own = match self {
                WaterMedium::River => Some((0.26f32, 0.29f32, 4.8f32, 5.0f32)),
                WaterMedium::Glacial => Some((0.02, 0.05, 6.0, 6.0)),
                _ => None,
            };
            if let Some((g, n, load, told)) = own {
                let k = tss / told;
                let water = [(600.0f32, 0.2224f32, 0.0014f32), (550.0, 0.0565, 0.0019), (450.0, 0.00922, 0.0045)];
                return WaterOptics {
                    absorption: Vec3::from(water.map(|(l, a, _)| a + g * (-0.017 * (l - 440.0)).exp() + n * k * (-0.011 * (l - 440.0)).exp())),
                    scattering: Vec3::from(water.map(|(l, _, b)| b + 0.5 * load * k * (555.0 / l).sqrt())),
                };
            }
        }
        let (a, b) = match self {
            WaterMedium::Ocean => ([0.228, 0.0622, 0.0221], [0.0028, 0.0035, 0.0063]),
            WaterMedium::Coastal => ([0.236, 0.076, 0.105], [0.314, 0.365, 0.514]),
            // Dissolved matter as Lake Qiandaohu's (0.22 /m), particles as
            // Lake Taupo's (0.55 g/m³; Belzile et al. 2004).
            WaterMedium::Lake => ([0.247, 0.108, 0.249], [0.27, 0.28, 0.31]),
            // The rivers of southwest China (0.26 and 0.29 /m, 5 g/m³), the
            // clearest of 133.
            WaterMedium::River => ([0.290, 0.183, 0.488], [2.3, 2.4, 2.7]),
            // Melt off Spitsbergen's glaciers: 6 g/m³ of flour that absorbs
            // next to nothing.
            WaterMedium::Glacial => ([0.232, 0.075, 0.071], [2.9, 3.0, 3.3]),
            // A lake overgrown with algae (2.77 /m; Ficek et al. 2012), 20 g/m³.
            WaterMedium::Murky => ([0.61, 0.84, 3.4], [9.6, 10.0, 11.1]),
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

    /// Its extinction as the eye sees it: per metre, weighted by each
    /// colour's share of luminance (Rec. 709), the one figure for what
    /// takes a single rate (the light shafts' volume, how fast the
    /// caustics fade).
    pub fn seen_extinction(&self) -> f32 {
        self.extinction()
            .max(Vec3::ZERO)
            .dot(Vec3::new(0.2126, 0.7152, 0.0722))
    }
}
