//! Default pack slot class definitions (`Component.slot[.variant]`), one
//! file per area.

/// The slots a pack dresses (`variants` keys), each with what it is and
/// the default pack's own dressing. The default pack declares each, so a
/// component's `packClass` on one resolves under every pack; a slot no
/// layer names stays an unknown class. A HUD plate's default is a nearly
/// opaque ground with its ink, so its text reads over any scene: a
/// component's translucent or cleared fill under it is overruled. A row
/// and a table head are opaque grounds with their inks for the same
/// reason: the lists, tables and feeds that sit over the scene.
mod controls;
mod feedback;
mod hud;
mod surfaces;
mod tools;

/// The slots, by area.
pub const SLOTS: &[&[(&str, &str, &str)]] = &[
    controls::SLOTS,
    surfaces::SLOTS,
    feedback::SLOTS,
    hud::SLOTS,
    tools::SLOTS,
];
