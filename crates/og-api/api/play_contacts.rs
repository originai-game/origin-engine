#![og::part(play)]

/// What a ContactResponse takes for a contact's force (ContactResponse.by).
pub enum ContactForce {
    /// SurfaceContact.impulse: heavier and faster hits are harder. A strike's and a step's are 0: take `approach` for those.
    impulse,
    /// SurfaceContact.approach, whichever way: how fast they closed, whatever they weigh.
    approach,
    /// The length of SurfaceContact.slip: how fast they scraped.
    slip,
}

/// A ContactForce field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = ContactForce)]
pub struct ContactForce;

/// What the contacts between two surfaces sound and look like: put one on an entity for each answer the game has (stone on stone, anything on mud, a splash). Every og.SurfaceContact of its `kind` that names its surfaces plays the og.AudioEvent on the same entity at the contact (its sounds, jitter, voice limit and bus are the game's; set AudioEvent.spatial to hear it from there) and its `vfx` there, and makes a noise for agents.
/// Of the responses that fit a contact, those that name it most closely answer: the deepest `waterDepth` first, then both tags before one, one before none. Several as close all answer, so a wood and a stone response both sound when wood hits stone, and a hard hit can add a layer with a higher `weakest`. One too soft for the closest is silent.
/// A contact's force, as `by` reads it, runs from `weakest` to `strongest`; each pair of values below is what the effect or sound has at the one and at the other. The engine has no sound or look of its own: without an og.ContactResponse a contact is silent.
/// The answers are world state, so slow motion, a restore and a rollback neither repeat nor lose one. Registered with og.SurfaceContact and og.Vfx when a game first names it.
#[og::aliases(
    "physical material, surface response, impact sounds, footstep sounds by surface, surface matrix, hit effect by material, collision sound volume, Unreal Physical Material, Wwise switch"
)]
#[og::component]
pub struct ContactResponse {
    /// The contacts it answers.
    pub kind: SurfaceContactKind,
    /// A surface tag (Collider.surfaceTag, TerrainLayerDesc.surfaceTag) either side has; 0: any.
    pub surfaceTag: u32,
    /// The surface tag the side across from `surfaceTag` has; 0: any.
    pub otherSurfaceTag: u32,
    /// The least water over the contact (SurfaceContact.waterDepth) it answers; 0: wet or dry. Of the responses that fit, those that ask for the most water come first, whatever surface they name, so a puddle's answers in place of the mud under it. Above 0 its sound and effect are on the water, the effect's +Y up. A splash has none: this is for steps and impacts on a bed.
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub waterDepth: f32,
    /// What a contact's force is.
    pub by: ContactForce,
    /// The least force it answers, in the unit of `by`.
    #[og::min(0)]
    #[og::tunable]
    pub weakest: f32,
    /// The force from which it answers in full.
    #[og::default(1)]
    #[og::min(0)]
    #[og::tunable]
    pub strongest: f32,
    /// The power the share between the two is raised to: 1 is even, 0.5 rises early, 2 late.
    #[og::default(1)]
    #[og::min(0.01)]
    #[og::max(16)]
    #[og::tunable]
    pub curve: f32,
    /// Multiplies AudioEvent.volume, and the effect's own sounds, at the weakest (x) and the strongest (y).
    #[og::default(1, 1)]
    pub volume: Vector2,
    /// Multiplies AudioEvent.playbackRate at the weakest (x) and the strongest (y).
    #[og::default(1, 1)]
    pub playbackRate: Vector2,
    /// The effect it plays (og.load.vfx), its +Y out of the surface and its +Z along the slip; 0 plays none. og.Vfx.source is the contact's `entity`, og.Vfx.surfaceTag its `otherSurfaceTag`.
    pub vfx: VfxAsset,
    /// The effect's og.Vfx.scale at the weakest (x) and the strongest (y).
    #[og::default(1, 1)]
    pub scale: Vector2,
    /// The effect's og.Vfx.emission at the weakest (x) and the strongest (y).
    #[og::default(1, 1)]
    pub emission: Vector2,
    /// The effect's og.Vfx.priority.
    pub priority: i32,
    /// How loud agents hear it (NoiseDesc.loudness, from the contact's `entity`) at the weakest (x) and the strongest (y); 0 is silent to them.
    #[og::default(0, 0)]
    pub loudness: Vector2,
    /// Contacts it answered so far (its sounds are AudioEvent.played).
    #[og::readonly]
    pub answered: u32,
    /// Effects it played so far.
    #[og::readonly]
    pub effects: u32,
}
