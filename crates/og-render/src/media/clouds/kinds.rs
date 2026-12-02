//! The kinds of cloud and their numbers: what clouds_shape.wgsl
//! `CloudKind` and `cirrus_at` read for each layer's two kinds (frame.wgsl
//! CLOUD_LAYER, CLOUD_HIGH).

/// The kind of cloud in a volumetric layer: the shape its clouds take,
/// whatever their cover. Any kind stands in either layer; the low ones
/// belong low and the alto- kinds in the middle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CloudKind {
    /// Fair-weather heaps on a flat base, their tops domes of billows,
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

/// The kind of cloud in the high sheet.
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

/// A [`CloudKind`]'s numbers, five rows (clouds_shape.wgsl `CloudKind`).
#[derive(Clone, Copy)]
pub(super) struct KindShape {
    /// Its base over the layer's (m), the tallest it stands (m), how much a
    /// heap's vigour sets its height, the share of its height over which its
    /// base becomes whole.
    pub shape: [f32; 4],
    /// The power its top rounds off by (2 a dome, more a tower with a flat
    /// top, 1 a sheet), the share of its height where it is widest, how much
    /// it narrows from there to its base, how far a tower spreads into an
    /// anvil under the layer's top.
    pub dome: [f32; 4],
    /// The weights of the fields that place it (clouds_noise.wgsl): the
    /// broad decks, the heaps, the rolls, the great heaps (for a kind that
    /// spreads an anvil, the storm cells, some 12 km apart).
    pub place: [f32; 4],
    /// How much of the field its side takes from its edge to its core, how
    /// deep the billows erode it, its density (of the layer's), the
    /// billows' frequency (of the scale's: a power of two, so the noise
    /// repeats with the field).
    pub erode: [f32; 4],
    /// How wispy its base is, its waves, the weight of the small cells, how
    /// much its heaps live and die.
    pub more: [f32; 4],
}

impl KindShape {
    /// Its rows, in the order clouds_shape.wgsl `cloud_kind` reads them.
    pub fn rows(&self) -> [[f32; 4]; 5] {
        [self.shape, self.dome, self.place, self.erode, self.more]
    }

    /// How far over the layer's base its tallest clouds' tops stand in a
    /// layer `room` metres tall.
    pub fn top(&self, room: f32) -> f32 {
        (self.shape[0] + self.shape[1]).min(room.max(1.0))
    }
}

impl CloudKind {
    pub(super) fn shape(self) -> KindShape {
        match self {
            // (A heap is widest just over its base and its sides lean from
            // there: by a dome's power, 2, they stood upright over the
            // base for a sixth of the cloud's height, a skirt under every
            // dome.)
            CloudKind::Cumulus => KindShape {
                shape: [0.0, 1200.0, 0.8, 0.05],
                dome: [1.8, 0.05, 0.35, 0.0],
                place: [0.0, 1.0, 0.0, 0.0],
                erode: [0.8, 0.9, 1.0, 2.0],
                more: [0.2, 0.0, 0.0, 1.0],
            },
            // (A tower's billows are deep and wide, so they bulge its sides
            // by hundreds of metres: shallow, they only roughened a smooth
            // wall.)
            CloudKind::Congestus => KindShape {
                shape: [0.0, 4000.0, 0.6, 0.05],
                dome: [2.6, 0.1, 0.5, 0.0],
                place: [0.0, 0.35, 0.0, 0.65],
                erode: [0.35, 0.9, 1.1, 1.0],
                more: [0.15, 0.0, 0.0, 1.0],
            },
            CloudKind::Stratocumulus => KindShape {
                shape: [0.0, 700.0, 0.8, 0.3],
                dome: [1.5, 0.35, 0.5, 0.0],
                place: [0.15, 0.0, 1.0, 0.0],
                erode: [0.6, 0.9, 0.9, 2.0],
                more: [0.4, 0.25, 0.0, 0.3],
            },
            // (A sheet's relief is its tops' erosion and its waves: the
            // profile falls from the widest height all the way up (power
            // 1) and the noise erodes nearly all of it, so the billows
            // stand some 80 m out of a sheet 450 m deep, on swells across
            // the wind a quarter of its depth.)
            CloudKind::Stratus => KindShape {
                shape: [0.0, 450.0, 0.6, 0.35],
                dome: [1.0, 0.3, 0.3, 0.0],
                place: [0.6, 0.0, 0.0, 0.4],
                erode: [0.6, 0.9, 0.8, 1.0],
                more: [0.6, 0.6, 0.0, 0.0],
            },
            CloudKind::Nimbostratus => KindShape {
                shape: [0.0, 3000.0, 0.3, 0.4],
                dome: [1.2, 0.3, 0.2, 0.0],
                place: [1.0, 0.0, 0.0, 0.3],
                erode: [0.6, 0.6, 1.2, 0.5],
                more: [0.9, 0.0, 0.0, 0.2],
            },
            // (A tower's crown rounds over its top third and its billows
            // bulge its sides by up to a kilometre: by a power of 5 and an
            // edge of a quarter, it stood as an upright prism the billows
            // only roughened. It stands on the storm cells alone: on the
            // broad decks as well, a stormy sky was one mass of towers.)
            CloudKind::Cumulonimbus => KindShape {
                shape: [0.0, 11000.0, 0.25, 0.04],
                dome: [3.0, 0.1, 0.5, 1.4],
                place: [0.0, 0.0, 0.0, 1.0],
                erode: [0.4, 1.0, 1.4, 0.5],
                more: [0.2, 0.0, 0.0, 0.3],
            },
            CloudKind::Altocumulus => KindShape {
                shape: [0.0, 280.0, 0.5, 0.2],
                dome: [1.6, 0.3, 0.5, 0.0],
                place: [0.0, 0.0, 0.0, 1.0],
                erode: [0.5, 0.8, 0.6, 2.0],
                more: [0.3, 0.6, 1.0, 0.3],
            },
            CloudKind::Altostratus => KindShape {
                shape: [0.0, 1000.0, 0.3, 0.45],
                dome: [1.0, 0.4, 0.2, 0.0],
                place: [0.4, 0.0, 0.0, 0.6],
                erode: [0.8, 0.6, 0.45, 0.5],
                more: [0.8, 0.2, 0.0, 0.0],
            },
        }
    }
}

impl CirrusKind {
    /// Its weights of fibres, veil and ripples, and its halo (clouds_shape.wgsl
    /// `cirrus_at`, sky.wgsl `cirrus_phase`).
    pub(super) fn shape(self) -> [f32; 4] {
        match self {
            CirrusKind::Cirrus => [1.0, 0.0, 0.0, 0.0],
            CirrusKind::Cirrostratus => [0.25, 1.0, 0.0, 1.0],
            CirrusKind::Cirrocumulus => [0.0, 0.0, 1.0, 0.0],
        }
    }
}
