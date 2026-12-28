//! The forms of cloud: what clouds_shape.wgsl `CloudKind` and `cirrus_at`
//! read for each layer's two forms (frame.wgsl CLOUD_LAYER, CLOUD_HIGH), as
//! numbers a scene writes ([`CloudForm`], [`CirrusForm`]), and the forms the
//! renderer names ([`CloudKind`], [`CirrusKind`]): presets that fill them.

/// The form of the clouds in a volumetric layer: the shape they take,
/// whatever their cover. Any form stands in either layer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CloudForm {
    /// Its base over the layer's, in metres.
    pub lift: f32,
    /// The tallest it stands, in metres (never past the layer's top).
    pub height: f32,
    /// How much a heap's vigour sets its height (0: all as tall, 1: from a
    /// quarter of `height` to all of it).
    pub vigour: f32,
    /// The share of its height over which its base becomes whole (a
    /// cumulus's 0.25, a tower's 0.07, a sheet's ragged 0.4).
    pub foot: f32,
    /// The power its top rounds off by: 2 a dome, more a tower with a flat
    /// top, 1 a sheet.
    pub crown: f32,
    /// The share of its height where it is widest.
    pub girth: f32,
    /// How much it narrows from there down to its base.
    pub taper: f32,
    /// How far a tower spreads into an anvil under the layer's top, in
    /// halves of the clouds' scale (0: no anvil). A form with an anvil
    /// stands its great heaps on the storm cells, some 12 km apart.
    pub anvil: f32,
    /// The weights of the fields that place it (clouds_noise.wgsl): the
    /// broad decks, the heaps, the rolls and the great heaps.
    pub decks: f32,
    pub heaps: f32,
    pub rolls: f32,
    pub towers: f32,
    /// How much of the field its side takes from its edge to its core.
    pub edge: f32,
    /// How deep the billows erode it (0 to 1).
    pub billows: f32,
    /// Its density, of the layer's.
    pub density: f32,
    /// The billows' frequency, of the scale's: a power of two, so the noise
    /// repeats with the field.
    pub billow_frequency: f32,
    /// How wispy its base is (0 to 1).
    pub wisps: f32,
    /// How much its billows are drawn into bands across the wind (0 to 1).
    pub waves: f32,
    /// The weight of the small cells (altocumulus' cloudlets).
    pub cloudlets: f32,
    /// How much its heaps live and die over the clouds' lifetime (0 to 1).
    pub life: f32,
}

impl CloudForm {
    /// Its numbers as the five rows clouds_shape.wgsl `cloud_kind` reads.
    pub(super) fn rows(&self) -> [[f32; 4]; 5] {
        [
            [self.lift, self.height, self.vigour, self.foot],
            [self.crown, self.girth, self.taper, self.anvil],
            [self.decks, self.heaps, self.rolls, self.towers],
            [self.edge, self.billows, self.density, self.billow_frequency],
            [self.wisps, self.waves, self.cloudlets, self.life],
        ]
    }

    /// This form turned towards `to` by `share`, every number on its way.
    /// The billows' frequency has to divide the field, so it changes at
    /// once, halfway, where the billows have sunk into the cloud.
    pub fn turned(&self, to: &CloudForm, share: f32) -> CloudForm {
        let share = share.clamp(0.0, 1.0);
        let (a, b) = (self.rows(), to.rows());
        let mut r: [[f32; 4]; 5] =
            std::array::from_fn(|i| std::array::from_fn(|k| a[i][k] + (b[i][k] - a[i][k]) * share));
        if self.billow_frequency != to.billow_frequency {
            r[3][1] *= ((share - 0.5).abs() / 0.25).min(1.0);
            r[3][3] = if share < 0.5 { a[3][3] } else { b[3][3] };
        }
        form(r[0], r[1], r[2], r[3], r[4])
    }

    /// How far apart two forms stand, 1 a change just too small to see from
    /// one frame to the next: 50 m of height, 0.06 of any other number (the
    /// billows' frequency by how deep they stand: [`CloudForm::turned`]
    /// changes it where they are gone).
    pub(super) fn apart(&self, other: &CloudForm) -> f32 {
        let (mut a, mut b) = (self.rows(), other.rows());
        let billows = a[3][1].max(b[3][1]);
        a[3][3] *= billows;
        b[3][3] *= billows;
        let mut most = 0.0f32;
        for (i, (a, b)) in a.iter().flatten().zip(b.iter().flatten()).enumerate() {
            let unit = if i < 2 { 50.0 } else { 0.06 };
            most = most.max((a - b).abs() / unit);
        }
        most
    }

    /// How far over the layer's base its tallest clouds' tops stand in a
    /// layer `room` metres tall.
    pub fn top(&self, room: f32) -> f32 {
        (self.lift + self.height).min(room.max(1.0))
    }
}

impl Default for CloudForm {
    /// Fair-weather cumulus.
    fn default() -> Self {
        CloudKind::Cumulus.form()
    }
}

/// The form of the cloud in the high sheet: the weights of what it is drawn
/// from (clouds_shape.wgsl `cirrus_at`) and its halo (sky.wgsl
/// `cirrus_phase`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CirrusForm {
    /// Fibres drawn out along the wind.
    pub fibres: f32,
    /// An even veil.
    pub veil: f32,
    /// Small grains in rows across the wind.
    pub ripples: f32,
    /// How bright its ice's halo stands round the sun, 22° out (0: none).
    pub halo: f32,
}

impl CirrusForm {
    /// Its numbers as the row clouds_shape.wgsl `cirrus_at` reads.
    pub(super) fn row(&self) -> [f32; 4] {
        [self.fibres, self.veil, self.ripples, self.halo]
    }
}

impl Default for CirrusForm {
    /// Cirrus.
    fn default() -> Self {
        CirrusKind::Cirrus.form()
    }
}

/// The forms of cloud the renderer names for a volumetric layer: each a
/// preset of [`CloudForm`] ([`CloudKind::form`]). The low ones belong low
/// and the alto- kinds in the middle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CloudKind {
    /// Fair-weather heaps on a level, billowed base, their tops domes of billows,
    /// standing apart at a low cover; each lives some minutes.
    #[default]
    Cumulus,
    /// Towering heaps, kilometres tall, in turrets.
    Congestus,
    /// A low sheet of rolls and patches with gaps between them, dark cores
    /// and light seams under it.
    Stratocumulus,
    /// A flat, even sheet low in the layer: a grey overcast, or a sea of
    /// cloud seen from above.
    Stratus,
    /// A thick, dark, ragged deck that rain falls from, kilometres deep.
    Nimbostratus,
    /// Storm towers through the whole layer, the strongest spreading into
    /// an anvil under its top, blown downwind: give the layer 8 to 12 km.
    Cumulonimbus,
    /// Small cloudlets in rows and waves (a mackerel sky), in the middle.
    Altocumulus,
    /// A grey veil some kilometre deep, in the middle, the sun dim through it.
    Altostratus,
}

/// The forms of cloud the renderer names for the high sheet: each a preset
/// of [`CirrusForm`] ([`CirrusKind::form`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CirrusKind {
    /// Fibres drawn out along the wind.
    #[default]
    Cirrus,
    /// An even veil, a halo round the sun 22° out.
    Cirrostratus,
    /// Small grains in rows across the wind.
    Cirrocumulus,
}

/// A [`CloudForm`] from its five rows, in [`CloudForm::rows`]' order.
const fn form(
    shape: [f32; 4],
    dome: [f32; 4],
    place: [f32; 4],
    erode: [f32; 4],
    more: [f32; 4],
) -> CloudForm {
    CloudForm {
        lift: shape[0],
        height: shape[1],
        vigour: shape[2],
        foot: shape[3],
        crown: dome[0],
        girth: dome[1],
        taper: dome[2],
        anvil: dome[3],
        decks: place[0],
        heaps: place[1],
        rolls: place[2],
        towers: place[3],
        edge: erode[0],
        billows: erode[1],
        density: erode[2],
        billow_frequency: erode[3],
        wisps: more[0],
        waves: more[1],
        cloudlets: more[2],
        life: more[3],
    }
}

impl CloudKind {
    /// The form of this name.
    pub const fn form(self) -> CloudForm {
        match self {
            // (A heap is widest just over its base and its sides lean from
            // there: by a dome's power, 2, they stood upright over the
            // base for a sixth of the cloud's height, a skirt under every
            // dome.)
            CloudKind::Cumulus => form(
                [0.0, 1200.0, 0.8, 0.25],
                [1.8, 0.05, 0.35, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.8, 0.9, 1.0, 2.0],
                [0.2, 0.0, 0.0, 1.0],
            ),
            // (A tower's billows are deep and wide, so they bulge its sides
            // by hundreds of metres: shallow, they only roughened a smooth
            // wall.)
            CloudKind::Congestus => form(
                [0.0, 4000.0, 0.6, 0.07],
                [2.6, 0.1, 0.5, 0.0],
                [0.0, 0.35, 0.0, 0.65],
                [0.35, 0.9, 1.1, 1.0],
                [0.15, 0.0, 0.0, 1.0],
            ),
            CloudKind::Stratocumulus => form(
                [0.0, 700.0, 0.8, 0.3],
                [1.5, 0.35, 0.5, 0.0],
                [0.15, 0.0, 1.0, 0.0],
                [0.6, 0.9, 0.9, 2.0],
                [0.4, 0.25, 0.0, 0.3],
            ),
            // (A sheet's relief is its tops' erosion and its waves: the
            // profile falls from the widest height all the way up (power
            // 1) and the noise erodes nearly all of it, so the billows
            // stand some 80 m out of a sheet 450 m deep, on swells across
            // the wind a quarter of its depth.)
            CloudKind::Stratus => form(
                [0.0, 450.0, 0.6, 0.35],
                [1.0, 0.3, 0.3, 0.0],
                [0.6, 0.0, 0.0, 0.4],
                [0.6, 0.9, 0.8, 1.0],
                [0.6, 0.6, 0.0, 0.0],
            ),
            CloudKind::Nimbostratus => form(
                [0.0, 3000.0, 0.3, 0.4],
                [1.2, 0.3, 0.2, 0.0],
                [1.0, 0.0, 0.0, 0.3],
                [0.6, 0.6, 1.2, 0.5],
                [0.9, 0.0, 0.0, 0.2],
            ),
            // (A tower's crown rounds over its top third and its billows
            // bulge its sides by up to a kilometre: by a power of 5 and an
            // edge of a quarter, it stood as an upright prism the billows
            // only roughened. It stands on the storm cells alone: on the
            // broad decks as well, a stormy sky was one mass of towers.)
            CloudKind::Cumulonimbus => form(
                [0.0, 11000.0, 0.25, 0.04],
                [3.0, 0.1, 0.5, 1.4],
                [0.0, 0.0, 0.0, 1.0],
                [0.4, 1.0, 1.4, 0.5],
                [0.2, 0.0, 0.0, 0.3],
            ),
            CloudKind::Altocumulus => form(
                [0.0, 280.0, 0.5, 0.2],
                [1.6, 0.3, 0.5, 0.0],
                [0.0, 0.0, 0.0, 1.0],
                [0.5, 0.8, 0.6, 2.0],
                [0.3, 0.6, 1.0, 0.3],
            ),
            CloudKind::Altostratus => form(
                [0.0, 1000.0, 0.3, 0.45],
                [1.0, 0.4, 0.2, 0.0],
                [0.4, 0.0, 0.0, 0.6],
                [0.8, 0.6, 0.45, 0.5],
                [0.8, 0.2, 0.0, 0.0],
            ),
        }
    }
}

impl CirrusKind {
    /// The form of this name.
    pub const fn form(self) -> CirrusForm {
        let [fibres, veil, ripples, halo] = match self {
            CirrusKind::Cirrus => [1.0, 0.0, 0.0, 0.0],
            CirrusKind::Cirrostratus => [0.25, 1.0, 0.0, 1.0],
            CirrusKind::Cirrocumulus => [0.0, 0.0, 1.0, 0.0],
        };
        CirrusForm {
            fibres,
            veil,
            ripples,
            halo,
        }
    }
}
