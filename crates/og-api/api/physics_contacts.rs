#![og::part(physics)]

/// How two surfaces met (SurfaceContact.kind).
pub enum SurfaceContactKind {
    /// Two solid surfaces struck each other.
    impact,
    /// Something crossed the surface of water, going in or coming out.
    splash,
    /// An og.HitVolume struck a target (og.HitEvent): a blade on stone, a fist on a body.
    strike,
    /// A foot came down on the ground: one of an og.Gait as it lands, or an og.CharacterController at each stepLength and as it lands from the air. Where an og.Gait walks in a controller the strides are its feet's, and the controller tells only its landing from the air.
    step,
}

/// A SurfaceContactKind field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = SurfaceContactKind)]
pub struct SurfaceContactKind;

/// Where in its course a contact is (SurfaceContact.phase).
pub enum SurfaceContactPhase {
    /// It began this tick.
    began,
}

/// A SurfaceContactPhase field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = SurfaceContactPhase)]
pub struct SurfaceContactPhase;

/// Two surfaces met during the tick: what sounds and particles answer, whichever system found the contact. Read it for how a contact looks and sounds; read og.CollisionStarted, og.Splash, og.HitEvent and og.CharacterEvent for what it means to the rules of the game (they are never merged or dropped). Sent once when a contact begins, so slow motion, a hit stop, a replay and a restored save neither repeat nor lose one. An impact begins in the tick the solver first holds the two apart, so its impulse is what stopped them; og.CollisionStarted is sent once they are near enough to be watched, which slow motion shows as ticks earlier and with impulse 0. Two that close no faster than og.Physics.restSpeed come to rest on each other and send none. A tick's contacts are thinned: those of one pair fold into the hardest, and past og.SurfaceContacts.limit of a kind the softest fold into the nearest kept one between the same two materials, or are dropped where there is none. Which are kept depends on the world's state alone. Registered with og.SurfaceContacts when a game first names either; a world that names neither sends none. Read in the tick after, like every event.
#[og::aliases(
    "impact sound, footstep sound, contact sound, hit particles, impact effect, sparks, dust, physical material, surface type, Unreal Physical Surface, collision sound"
)]
#[og::event]
pub struct SurfaceContact {
    /// How they met.
    pub kind: SurfaceContactKind,
    /// Where in its course the contact is.
    pub phase: SurfaceContactPhase,
    /// Who met the other: the dynamic body of the two, else the lower id; for a splash what crossed the water, for a strike the og.HitVolume's owner, for a step the og.Gait or og.CharacterController.
    pub entity: Entity,
    /// What it met; for a splash the water, for a strike og.HitEvent.target, for a step the ground's body.
    pub other: Entity,
    /// Which part of `entity` met it (0: the whole); for an og.Gait's step which foot, from 1 in the order a query finds its og.GaitLeg.
    pub part: u32,
    /// Where they met.
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub point: Vector3,
    /// The unit normal there, out of `other` towards `entity`.
    pub normal: Vector3,
    /// How fast they closed along the normal; negative for what leaves water. A foot comes down faster the faster it goes: an og.Gait's as it does, an og.CharacterController's, which has none, at 0.55 of its speed over the ground, and at its fall as it lands from the air.
    #[og::unit(mps)]
    pub approach: f32,
    /// `entity`'s velocity along the surface, relative to `other`: a scrape's direction and speed. For an og.CharacterController's step, how fast it walks.
    #[og::unit(mps)]
    pub slip: Vector3,
    /// How hard they met: the solver's normal impulse, for a splash the mass that crossed times its speed through the surface, always 0 for a strike and a step (neither a hit volume nor a foot has a mass, so answer those by `approach`). This contact's own, never a sum with those `merged` into it.
    #[og::min(0)]
    #[og::unit(newtonSecond)]
    pub impulse: f32,
    /// `entity`'s surface tag at the point (Collider.surfaceTag, or a terrain layer's; for a strike that of the hit volume's own collider; 0 = default).
    pub surfaceTag: u32,
    /// `other`'s surface tag at the point (0 = default, and for water).
    pub otherSurfaceTag: u32,
    /// Metres of water over the point (0: dry, and for a splash).
    #[og::min(0)]
    #[og::unit(m)]
    pub waterDepth: f32,
    /// How many other contacts were folded into this one.
    pub merged: u32,
}

/// How many og.SurfaceContact a tick may send, and how many contacts it folded together or left out.
#[og::resource]
pub struct SurfaceContacts {
    /// The most events of each kind a tick.
    #[og::default(64)]
    #[og::min(0)]
    #[og::max(1024)]
    pub limit: u32,
    /// The tick `merged` and `dropped` are of: the last that had any.
    #[og::unit(ticks)]
    #[og::readonly]
    pub tick: u32,
    /// Contacts folded into others that tick.
    #[og::readonly]
    pub merged: u32,
    /// Contacts no event tells of that tick.
    #[og::readonly]
    pub dropped: u32,
    /// Contacts folded into others since the world began.
    #[og::readonly]
    pub totalMerged: u32,
    /// Contacts no event tells of since the world began.
    #[og::readonly]
    pub totalDropped: u32,
}
